//! Native dialog surfaces. Keep the original Win32 controls and notifications.
use super::*;
use std::cell::Cell;
use windows_sys::Win32::{Graphics::Dwm::DwmSetWindowAttribute, System::Registry::*};

#[derive(Clone, Copy)]
struct Palette {
    base: u32,
    side: u32,
    card: u32,
    ink: u32,
    muted: u32,
    blue: u32,
    edge: u32,
    soft: u32,
    track: u32,
    hover: u32,
}
const LIGHT: Palette = Palette {
    base: 0xf6f6f8,
    side: 0xe9ebf0,
    card: 0xffffff,
    ink: 0x1c1c1e,
    muted: 0x565962,
    blue: 0x0066d6,
    edge: 0xdedfe4,
    soft: 0xe3eeff,
    track: 0x898c95,
    hover: 0xe1e4eb,
};
const DARK: Palette = Palette {
    base: 0x1c1c1e,
    side: 0x252529,
    card: 0x303034,
    ink: 0xf6f6f8,
    muted: 0xb7bac5,
    blue: 0x0066d6,
    edge: 0x48484f,
    soft: 0x253953,
    track: 0x73757d,
    hover: 0x404046,
};
thread_local! {static MODE:Cell<u8>=const{Cell::new(0)};static NIGHT:Cell<bool>=const{Cell::new(false)};}
fn colors() -> Palette {
    if NIGHT.get() {
        DARK
    } else {
        LIGHT
    }
}
fn rgb(v: u32) -> u32 {
    v.swap_bytes() >> 8
}
pub unsafe fn theme(mode: u8) {
    MODE.set(mode);
    let mut light = 1u32;
    let mut size = 4;
    if mode == 0 {
        RegGetValueW(
            HKEY_CURRENT_USER,
            wide(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize").as_ptr(),
            wide("AppsUseLightTheme").as_ptr(),
            RRF_RT_REG_DWORD,
            null_mut(),
            (&mut light as *mut u32).cast(),
            &mut size,
        );
    }
    NIGHT.set(mode == 2 || mode == 0 && light == 0);
}
pub unsafe fn refresh(h: HWND) {
    if h.is_null() {
        return;
    }
    let dark = NIGHT.get() as i32;
    DwmSetWindowAttribute(h, 20, (&dark as *const i32).cast(), 4);
    RedrawWindow(
        h,
        null(),
        null_mut(),
        RDW_ERASE | RDW_INVALIDATE | RDW_ALLCHILDREN,
    );
}
pub unsafe fn system_changed() {
    theme(MODE.get())
}
pub unsafe fn font(scale: f32, size: i32, bold: bool, icon: bool) -> HFONT {
    CreateFontW(
        -(size as f32 * scale).round() as i32,
        0,
        0,
        0,
        if bold { 600 } else { 400 },
        0,
        0,
        0,
        1,
        0,
        0,
        5,
        0,
        wide(if icon {
            "Segoe MDL2 Assets"
        } else {
            "Microsoft YaHei UI"
        })
        .as_ptr(),
    )
}
unsafe fn box_at(dc: HDC, mut r: RECT, radius: i32, c: u32) {
    if radius > 0 && corners::fill(dc, r, radius, c) {
        return;
    }
    let brush = GetStockObject(DC_BRUSH);
    let old = SelectObject(dc, brush);
    let pen = SelectObject(dc, GetStockObject(NULL_PEN));
    SetDCBrushColor(dc, rgb(c));
    if radius <= 0 {
        FillRect(dc, &r, brush);
    } else {
        r.right += 1;
        r.bottom += 1;
        RoundRect(dc, r.left, r.top, r.right, r.bottom, radius * 2, radius * 2);
    }
    SelectObject(dc, pen);
    SelectObject(dc, old);
}
fn rect(x: i32, y: i32, w: i32, h: i32) -> RECT {
    RECT {
        left: x,
        top: y,
        right: x + w,
        bottom: y + h,
    }
}
unsafe fn label(dc: HDC, mut r: RECT, txt: &str, c: u32, alignment: u32) {
    SetTextColor(dc, rgb(c));
    SetBkMode(dc, TRANSPARENT as _);
    DrawTextW(
        dc,
        wide(txt).as_mut_ptr(),
        -1,
        &mut r,
        alignment | DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS | DT_NOPREFIX,
    );
}
unsafe fn glyph(dc: HDC, r: RECT, s: f32, size: i32, ch: &str, c: u32) {
    let f = font(s, size, false, true);
    let prev = SelectObject(dc, f);
    label(dc, r, ch, c, DT_CENTER);
    SelectObject(dc, prev);
    DeleteObject(f);
}
unsafe fn client(h: HWND) -> RECT {
    let mut r = std::mem::zeroed();
    GetClientRect(h, &mut r);
    r
}
unsafe fn field(dc: HDC, r: RECT, s: f32, c: u32, stroke: u32) {
    let mut inner = r;
    box_at(dc, r, (9. * s) as _, stroke);
    InflateRect(&mut inner, -1, -1);
    box_at(dc, inner, (9. * s) as _, c);
}
pub const OPTIONS: usize = 1;
pub const RULES: usize = 2;
pub const EDITOR: usize = 3;
pub unsafe fn attach(h: HWND, role: usize, s: f32, custom: bool) {
    if !custom || h.is_null() {
        return;
    }
    SetWindowSubclass(h, Some(surface), role, s.to_bits() as _);
    refresh(h);
}
pub unsafe fn button(h: HWND, s: f32) {
    SetWindowSubclass(h, Some(paint_button), 1, s.to_bits() as _);
}

pub const CENTER_LABEL: u32 = 0x200; // SS_CENTERIMAGE

// A row group shares one surface and internal hairlines. Keep the native
// buttons as independent focus and accessibility targets.
pub fn groups(page: usize) -> &'static [(i32, i32)] {
    match page {
        0 => &[(0, 2), (4, 5)],
        1 => &[(0, 2), (3, 6), (7, 8)],
        2 => &[(0, 4), (5, 6), (7, 8)],
        3 => &[(0, 0), (1, 5), (6, 7)],
        4 => &[(0, 1), (6, 8)],
        5 if cfg!(feature = "pro") => &[(2, 4), (5, 6), (7, 8)],
        5 => &[(2, 4)],
        6 => &[(0, 0)],
        7 if cfg!(feature = "pro") => &[(1, 2), (3, 3)],
        7 => &[(1, 1), (3, 3)],
        8 => &[(0, 2), (3, 4)],
        9 => &[(1, 3), (4, 6)],
        _ => &[],
    }
}
pub unsafe fn search_field(h: HWND) {
    SetWindowSubclass(h, Some(search_cue), 1, 0);
}
unsafe extern "system" fn search_cue(
    h: HWND,
    m: u32,
    w: usize,
    l: isize,
    id: usize,
    _: usize,
) -> isize {
    if m == WM_NCDESTROY {
        RemoveWindowSubclass(h, Some(search_cue), id);
    }
    let result = DefSubclassProc(h, m, w, l);
    if matches!(m, WM_SETFOCUS | WM_KILLFOCUS) {
        InvalidateRect(h, null(), 1);
    }
    if matches!(m, WM_PAINT | WM_PRINTCLIENT) && GetFocus() != h && GetWindowTextLengthW(h) == 0 {
        let dc = if m == WM_PAINT { GetDC(h) } else { w as HDC };
        if !dc.is_null() {
            let save = SaveDC(dc);
            SelectObject(dc, SendMessageW(h, WM_GETFONT, 0, 0) as _);
            label(dc, client(h), tr("查找选项"), colors().muted, DT_LEFT);
            RestoreDC(dc, save);
            if m == WM_PAINT {
                ReleaseDC(h, dc);
            }
        }
    }
    result
}

unsafe fn background(h: HWND, dc: HDC, kind: usize, s: f32) {
    let p = colors();
    let px = |x: i32| (x as f32 * s).round() as i32;
    let area = client(h);
    box_at(dc, area, 0, p.base);
    if kind == OPTIONS {
        box_at(dc, rect(0, 0, px(205), area.bottom), 0, p.side);
        box_at(dc, rect(px(205), 0, 1, area.bottom), 0, p.edge);
        let edge = if GetFocus() == GetDlgItem(h, 10) {
            p.blue
        } else {
            p.edge
        };
        field(dc, rect(px(14), px(17), px(177), px(34)), s, p.card, edge);

        box_at(dc, rect(px(229), px(493), px(509), 1), 0, p.edge);
        let page = GetWindowLongPtrW(h, GWLP_USERDATA);
        for &(first, last) in groups(page as usize) {
            let top = px(88 + 44 * first);
            let bottom = px(128 + 44 * last);
            field(
                dc,
                rect(px(228), top, px(510), bottom - top),
                s,
                p.card,
                p.edge,
            );
            for row in first..last {
                box_at(dc, rect(px(244), px(130 + 44 * row), px(478), 1), 0, p.edge);
            }
        }
    }
    if kind == RULES {
        for (x, width) in [(16, 380), (407, 427)] {
            field(
                dc,
                rect(px(x), px(16), px(width), px(453)),
                s,
                p.card,
                p.edge,
            );
        }
        box_at(dc, rect(px(24), px(484), px(802), 1), 0, p.edge);
    }
    let mut child = GetWindow(h, GW_CHILD);
    while !child.is_null() {
        if GetWindowLongPtrW(child, GWL_STYLE) as u32 & WS_VISIBLE != 0 {
            let id = GetDlgCtrlID(child);
            if (kind == EDITOR && id == 3)
                || (kind == RULES && matches!(id, 50 | 52 | 54))
                || (kind == OPTIONS && matches!(id, 212 | 220..=222 | 230..=232))
            {
                let mut r = rect_of(child);
                MapWindowPoints(null_mut(), h, (&mut r as *mut RECT).cast(), 2);
                InflateRect(&mut r, px(6), px(4));
                field(
                    dc,
                    r,
                    s,
                    if kind == RULES { p.base } else { p.card },
                    if child == GetFocus() { p.blue } else { p.edge },
                );
            }
        }
        child = GetWindow(child, GW_HWNDNEXT);
    }
}
unsafe extern "system" fn surface(
    h: HWND,
    m: u32,
    w: usize,
    l: isize,
    role: usize,
    bits: usize,
) -> isize {
    let p = colors();
    match m {
        WM_ERASEBKGND | WM_PRINTCLIENT if w != 0 => {
            background(h, w as _, role, f32::from_bits(bits as _));
            return 1;
        }
        WM_CTLCOLORSTATIC | WM_CTLCOLOREDIT | WM_CTLCOLORLISTBOX | WM_CTLCOLORBTN if w != 0 => {
            let dc = w as HDC;
            let id = GetDlgCtrlID(l as _);
            let surface = if role == OPTIONS && id == 10 {
                p.card
            } else if role == OPTIONS && id == 14 {
                p.side
            } else if role == RULES && matches!(id, 51 | 53 | 55 | 57 | 58 | 59 | 60) {
                p.card
            } else if m == WM_CTLCOLOREDIT || (role == EDITOR && id == 3) {
                if role == RULES {
                    p.base
                } else {
                    p.card
                }
            } else {
                p.base
            };
            let ink = if m == WM_CTLCOLORSTATIC && matches!(id, 0 | 13 | 14 | 59 | 60) {
                p.muted
            } else {
                p.ink
            };
            SetTextColor(dc, rgb(ink));
            SetBkColor(dc, rgb(surface));
            SetDCBrushColor(dc, rgb(surface));
            return GetStockObject(DC_BRUSH) as _;
        }
        WM_COMMAND if role == RULES && matches!(w & 65535, 51 | 53 | 55) => {
            redraw(GetDlgItem(h, (w & 65535) as i32));
        }
        WM_COMMAND if matches!((w >> 16) as u32, EN_SETFOCUS | EN_KILLFOCUS) => {
            InvalidateRect(h, null(), 1);
        }
        WM_NCDESTROY => {
            RemoveWindowSubclass(h, Some(surface), role);
        }
        _ => {}
    }
    DefSubclassProc(h, m, w, l)
}

unsafe extern "system" fn paint_button(
    h: HWND,
    m: u32,
    w: usize,
    l: isize,
    id: usize,
    bits: usize,
) -> isize {
    match m {
        WM_LBUTTONDOWN => {
            // Mouse selection has its own highlight. Keep keyboard focus cues
            // available when the user next navigates via Tab.
            SendMessageW(GetParent(h), WM_CHANGEUISTATE, (1 << 16) | 1, 0);
        }
        WM_PAINT | WM_PRINTCLIENT => {
            let mut ps: PAINTSTRUCT = std::mem::zeroed();
            let dc = if m == WM_PAINT {
                BeginPaint(h, &mut ps)
            } else {
                w as HDC
            };
            if !dc.is_null() {
                let area = client(h);
                let mem = CreateCompatibleDC(dc);
                let bmp = CreateCompatibleBitmap(dc, area.right, area.bottom);
                let old = SelectObject(mem, bmp);
                button_face(h, mem, area, f32::from_bits(bits as u32));
                BitBlt(dc, 0, 0, area.right, area.bottom, mem, 0, 0, SRCCOPY);
                SelectObject(mem, old);
                DeleteObject(bmp);
                DeleteDC(mem);
            }
            if m == WM_PAINT {
                EndPaint(h, &ps);
            }
            return 0;
        }
        WM_ERASEBKGND => return 1,
        WM_TIMER if w == 871 => {
            let from = GetPropW(h, wide("rf.start").as_ptr()) as usize;
            let now = windows_sys::Win32::System::SystemInformation::GetTickCount64() as usize;
            if from == 0 || now.saturating_sub(from) >= 145 {
                KillTimer(h, 871);
                RemovePropW(h, wide("rf.start").as_ptr());
            }
            redraw(h);
            return 0;
        }
        WM_LBUTTONUP | WM_KEYUP
            if GetWindowLongPtrW(h, GWL_STYLE) as u32 & 15 == BS_AUTOCHECKBOX as u32
                && !matches!(GetDlgCtrlID(h), 51 | 53 | 55) =>
        {
            let old = SendMessageW(h, BM_GETCHECK, 0, 0);
            let result = DefSubclassProc(h, m, w, l);
            if IsWindow(h) != 0 && old != SendMessageW(h, BM_GETCHECK, 0, 0) {
                let mut enabled = 1i32;
                SystemParametersInfoW(
                    SPI_GETCLIENTAREAANIMATION,
                    0,
                    (&mut enabled as *mut i32).cast(),
                    0,
                );
                if enabled != 0 {
                    let tick = windows_sys::Win32::System::SystemInformation::GetTickCount64();
                    SetPropW(h, wide("rf.start").as_ptr(), tick as usize as _);
                    SetTimer(h, 871, 16, None);
                }
            }
            return result;
        }
        WM_MOUSEMOVE if GetPropW(h, wide("rf.hover").as_ptr()).is_null() => {
            let mut track = TRACKMOUSEEVENT {
                cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as _,
                dwFlags: TME_LEAVE,
                hwndTrack: h,
                dwHoverTime: 0,
            };
            TrackMouseEvent(&mut track);
            SetPropW(h, wide("rf.hover").as_ptr(), 1usize as _);
            redraw(h)
        }
        WM_MOUSELEAVE | WM_NCDESTROY => {
            RemovePropW(h, wide("rf.hover").as_ptr());
            if m == WM_NCDESTROY {
                KillTimer(h, 871);
                RemovePropW(h, wide("rf.start").as_ptr());
                RemoveWindowSubclass(h, Some(paint_button), id);
            } else {
                redraw(h)
            }
        }
        CB_SETCURSEL | WM_KEYUP | BM_SETCHECK | BM_SETSTATE | WM_SETFOCUS | WM_KILLFOCUS
        | WM_ENABLE | WM_SETTEXT => {
            let r = DefSubclassProc(h, m, w, l);
            redraw(h);
            return r;
        }
        _ => {}
    }
    DefSubclassProc(h, m, w, l)
}
unsafe fn button_face(h: HWND, dc: HDC, r: RECT, s: f32) {
    let px = |v: i32| (s * v as f32).round() as i32;
    let p = colors();
    let id = GetDlgCtrlID(h);
    let mut buf = [0u16; 512];
    GetWindowTextW(h, buf.as_mut_ptr(), 512);
    let title = decode(&buf);
    let style = GetWindowLongPtrW(h, GWL_STYLE) as u32 & 15;
    let check = style == BS_AUTOCHECKBOX as u32;
    let choice = style == BS_RADIOBUTTON as u32;
    let nav = (100..110).contains(&id);
    let on = if nav {
        GetWindowLongPtrW(h, GWLP_USERDATA) != 0
    } else {
        SendMessageW(h, BM_GETCHECK, 0, 0) == 1
    };
    let pressed = SendMessageW(h, BM_GETSTATE, 0, 0) & 4 != 0;
    let hot = !GetPropW(h, wide("rf.hover").as_ptr()).is_null();
    let focus = h == GetFocus();
    let width = r.right;
    let height = r.bottom;
    let inset = px(2);
    let card = !nav && GetWindowLongPtrW(h, GWLP_USERDATA) == 2;
    let bg = if matches!(id, 51 | 53 | 55) {
        p.card
    } else if id == 11 {
        p.card
    } else if nav {
        p.side
    } else if card || (61..=68).contains(&id) {
        p.card
    } else {
        p.base
    };
    box_at(dc, r, 0, bg);
    if id >= 1200 {
        let mut surround = r;
        if id != 1200 {
            surround.left -= px(12);
        }
        if id != 1202 {
            surround.right += px(12);
        }
        box_at(dc, surround, px(9), p.edge);
    }
    let bold = nav && on || id == 1 || id == 360;
    let f = font(s, if id == 11 || id >= 1200 { 13 } else { 14 }, bold, false);
    let old = SelectObject(dc, f);
    let mut body = r;
    InflateRect(&mut body, -inset, -inset);
    if matches!(id, 51 | 53 | 55) {
        field(dc, r, s, p.base, if focus { p.blue } else { p.edge });
        label(
            dc,
            rect(px(6), 0, width - px(25), height),
            &title,
            p.ink,
            DT_LEFT,
        );
        glyph(
            dc,
            rect(width - px(21), 0, px(19), height),
            s,
            10,
            "\u{e70d}",
            p.muted,
        );
    } else if id == 11 {
        box_at(dc, r, 0, p.card);
        glyph(dc, r, s, 14, "\u{e721}", if hot { p.blue } else { p.muted });
    } else if nav {
        let n = (id - 100) as usize;
        let icons = [
            "\u{e713}", "\u{e7f8}", "\u{e790}", "\u{e945}", "\u{e8a9}", "\u{e9d5}", "\u{e765}",
            "\u{e72e}", "\u{e896}", "\u{e9d9}",
        ];
        let hues = [
            0x70798b, 0x1675e3, 0x9256dc, 0xc24f9d, 0x387ecf, 0x168770, 0x677388, 0x2576ba,
            0xd16a15, 0xc64151,
        ];
        if on || pressed || hot {
            box_at(
                dc,
                body,
                px(9),
                if on {
                    p.blue
                } else if pressed {
                    p.edge
                } else {
                    p.hover
                },
            );
        }
        let icon = rect(px(11), (height - px(23)) / 2, px(23), px(23));
        box_at(dc, icon, px(6), if on { 0x3687df } else { hues[n] });
        glyph(dc, icon, s, 14, icons[n], 0xffffff);
        label(
            dc,
            rect(px(44), 0, width - px(50), height),
            &title,
            if on { 0xffffff } else { p.ink },
            DT_LEFT,
        );
    } else if id >= 1200 {
        if on || pressed || hot {
            box_at(dc, body, px(7), if on { p.card } else { p.hover });
        }
        label(dc, body, &title, p.ink, DT_CENTER);
    } else if check || choice {
        if pressed || hot {
            box_at(dc, body, px(7), p.hover);
        }
        label(
            dc,
            rect(px(10), 0, width - px(69), height),
            &title,
            p.ink,
            DT_LEFT,
        );
        if check {
            let track = rect(width - px(48), (height - px(21)) / 2, px(37), px(21));
            box_at(dc, track, px(11), if on { p.blue } else { p.track });
            let start = GetPropW(h, wide("rf.start").as_ptr()) as usize;
            let progress = if start == 0 {
                1.
            } else {
                let dt = (windows_sys::Win32::System::SystemInformation::GetTickCount64() as usize)
                    .saturating_sub(start);
                1. - (1. - (dt as f32 / 145.).min(1.)).powi(3)
            };
            let x = track.left
                + px(2)
                + ((track.right - track.left - px(21)) as f32
                    * if on { progress } else { 1. - progress })
                .round() as i32;
            box_at(
                dc,
                rect(x, track.top + px(2), px(17), px(17)),
                px(9),
                0xffffff,
            );
        } else if on {
            glyph(
                dc,
                rect(width - px(39), 0, px(24), height),
                s,
                16,
                "\u{e73e}",
                if NIGHT.get() { 0x69b6ff } else { p.blue },
            );
        }
    } else if card {
        if pressed || hot {
            box_at(dc, body, px(7), if pressed { p.edge } else { p.soft });
        }
        label(
            dc,
            rect(px(10), 0, width - px(48), height),
            &title,
            p.ink,
            DT_LEFT,
        );
        glyph(
            dc,
            rect(width - px(39), 0, px(24), height),
            s,
            11,
            "\u{e76c}",
            p.muted,
        );
    } else {
        let primary = id == 1 || id == 360 || on;
        let bg = if pressed && primary {
            0x054c9c
        } else if pressed {
            p.edge
        } else if primary {
            if hot {
                0x0058ba
            } else {
                p.blue
            }
        } else if hot {
            p.hover
        } else if id == 362 {
            p.soft
        } else if (61..=68).contains(&id) {
            p.base
        } else {
            p.card
        };
        let ink = if primary {
            0xffffff
        } else if id == 63 {
            if NIGHT.get() {
                0xff8585
            } else {
                0xb51d24
            }
        } else {
            p.ink
        };
        if primary {
            box_at(dc, body, px(9), bg)
        } else {
            field(dc, body, s, bg, p.edge)
        }
        if id == 360 {
            glyph(dc, rect(px(13), 0, px(26), height), s, 16, "\u{e8a9}", ink);
            label(dc, body, &title, ink, DT_CENTER);
        } else if id > 10 && width > px(260) {
            label(
                dc,
                rect(px(14), 0, width - px(44), height),
                &title,
                ink,
                DT_LEFT,
            );
            glyph(
                dc,
                rect(width - px(30), 0, px(21), height),
                s,
                11,
                "\u{e76c}",
                p.muted,
            );
        } else {
            label(dc, body, &title, ink, DT_CENTER);
        }
    }
    if !GetPropW(h, wide("rf.match").as_ptr()).is_null() {
        box_at(
            dc,
            RECT {
                left: r.left + px(1),
                right: r.left + px(5),
                top: r.top + px(5),
                bottom: r.bottom - px(5),
            },
            px(2),
            p.blue,
        );
    }
    if focus && SendMessageW(h, WM_QUERYUISTATE, 0, 0) & 1 == 0 {
        let mut outline = body;
        InflateRect(&mut outline, -px(3), -px(3));
        let stroke = if (nav && on) || matches!(id, 1 | 360) {
            0xffffff
        } else if NIGHT.get() {
            0x69b6ff
        } else {
            p.blue
        };
        let pen = CreatePen(PS_SOLID, px(1).max(1), rgb(stroke));
        let prev = SelectObject(dc, pen);
        let brush = SelectObject(dc, GetStockObject(HOLLOW_BRUSH));
        RoundRect(
            dc,
            outline.left,
            outline.top,
            outline.right,
            outline.bottom,
            px(11),
            px(11),
        );
        SelectObject(dc, brush);
        SelectObject(dc, prev);
        DeleteObject(pen);
    }
    SelectObject(dc, old);
    DeleteObject(f);
}

// Each dialog owns one font for its native text fields and headings.
pub unsafe fn dialog_font(h: HWND, s: f32) -> HFONT {
    let f = font(s, 14, false, false);
    if SetWindowSubclass(h, Some(font_lifetime), 9, f as _) == 0 {
        DeleteObject(f);
        return GetStockObject(DEFAULT_GUI_FONT);
    }
    f
}
unsafe extern "system" fn font_lifetime(
    h: HWND,
    m: u32,
    w: usize,
    l: isize,
    id: usize,
    data: usize,
) -> isize {
    if m == WM_NCDESTROY {
        RemoveWindowSubclass(h, Some(font_lifetime), id);
        DeleteObject(data as _);
    }
    DefSubclassProc(h, m, w, l)
}
pub unsafe fn show(h: HWND) {
    ShowWindow(h, SW_SHOW);
    if IsWindowVisible(h) == 0 || IsIconic(h) != 0 {
        ShowWindow(h, SW_RESTORE);
    }
    SetForegroundWindow(h);
}
pub unsafe fn dialog_position(area: RECT, ww: i32, hh: i32, scale: f32) -> [i32; 4] {
    let mut r = rect(
        0,
        0,
        (ww as f32 * scale).round() as _,
        (hh as f32 * scale).round() as _,
    );
    AdjustWindowRectEx(&mut r, WS_CAPTION | WS_SYSMENU, 0, WS_EX_APPWINDOW);
    let w = r.right - r.left;
    let h = r.bottom - r.top;
    [
        (area.left + area.right - w) / 2,
        (area.top + area.bottom - h) / 2,
        w,
        h,
    ]
}
use windows_sys::Win32::UI::Controls::{
    InitCommonControlsEx, ICC_BAR_CLASSES, INITCOMMONCONTROLSEX, TBM_GETRANGEMAX, TBM_GETRANGEMIN,
    TBM_SETPOS, TBM_SETRANGE,
};
const TBM_GETPOS: u32 = WM_USER;
pub unsafe fn sliders(hw: HWND, l: &Layout, s: f32, custom: bool) -> HWND {
    let init = INITCOMMONCONTROLSEX {
        dwSize: std::mem::size_of::<INITCOMMONCONTROLSEX>() as _,
        dwICC: ICC_BAR_CLASSES,
    };
    InitCommonControlsEx(&init);
    let font = dialog_font(hw, s);
    let px = |x: i32| (x as f32 * s).round() as i32;
    for (i, (name, min, max, val)) in [
        ("不透明度", 75, 255, l.alpha as i32),
        ("图标大小", 20, 96, l.icon),
        ("图标间距", 4, 40, l.gap),
        ("分区圆角", 0, 48, l.radius),
        ("文字大小", 10, 24, l.font),
    ]
    .into_iter()
    .enumerate()
    {
        let y = 64 + 51 * i as i32;
        for (class, caption, x, width, id) in [
            ("STATIC", name, 25, 104, 0),
            ("msctls_trackbar32", "", 138, 362, 400 + i),
            ("STATIC", "", 516, 82, 410 + i),
        ] {
            let c = CreateWindowExW(
                0,
                wide(class).as_ptr(),
                wide(caption).as_ptr(),
                WS_CHILD | WS_VISIBLE | if x == 138 { WS_TABSTOP | 16 } else { 0 },
                px(x),
                px(y),
                px(width),
                px(30),
                hw,
                id as _,
                instance(),
                null(),
            );
            SendMessageW(c, WM_SETFONT, font as _, 1);
            if x == 138 {
                SendMessageW(c, TBM_SETRANGE, 1, (min | (max << 16)) as _);
                SendMessageW(c, TBM_SETPOS, 1, val as _);
                if custom {
                    SetWindowSubclass(c, Some(slider), 3, s.to_bits() as _);
                }
            }
        }
    }
    slider_values(hw);
    GetDlgItem(hw, 400)
}
pub unsafe fn slider_values(hw: HWND) -> String {
    let mut values = vec![];
    for i in 0..5 {
        let bar = GetDlgItem(hw, 400 + i);
        if bar.is_null() {
            return String::new();
        }
        let n = SendMessageW(bar, TBM_GETPOS, 0, 0);
        let caption = if i == 0 {
            format!("{} %", (100 * n + 127) / 255)
        } else {
            format!("{n} px")
        };
        SetWindowTextW(GetDlgItem(hw, 410 + i), wide(caption).as_ptr());
        redraw(bar);
        values.push(n.to_string());
    }
    values.join(" ")
}
unsafe extern "system" fn slider(
    h: HWND,
    m: u32,
    w: usize,
    l: isize,
    id: usize,
    bits: usize,
) -> isize {
    if m == WM_NCDESTROY {
        RemoveWindowSubclass(h, Some(slider), id);
    }
    if m == WM_PAINT || m == WM_PRINTCLIENT {
        let mut ps = std::mem::zeroed();
        let dc = if m == WM_PAINT {
            BeginPaint(h, &mut ps)
        } else {
            w as HDC
        };
        let p = colors();
        let r = client(h);
        let low = SendMessageW(h, TBM_GETRANGEMIN, 0, 0);
        let high = SendMessageW(h, TBM_GETRANGEMAX, 0, 0);
        let n = SendMessageW(h, TBM_GETPOS, 0, 0);
        let s = f32::from_bits(bits as u32);
        let px = |v: i32| (s * v as f32).round() as i32;
        let x = px(10) + ((r.right - px(20)) as isize * (n - low) / (high - low).max(1)) as i32;
        let y = r.bottom / 2;
        box_at(dc, r, 0, p.base);
        box_at(
            dc,
            rect(px(10), y - px(2), r.right - px(20), px(4)),
            px(2),
            p.edge,
        );
        box_at(
            dc,
            rect(px(10), y - px(2), x - px(10), px(4)),
            px(2),
            p.blue,
        );
        field(
            dc,
            rect(x - px(9), y - px(9), px(18), px(18)),
            s,
            0xffffff,
            p.track,
        );
        if GetFocus() == h {
            DrawFocusRect(dc, &r);
        }
        if m == WM_PAINT {
            EndPaint(h, &ps);
        }
        return 0;
    }
    DefSubclassProc(h, m, w, l)
}

// The HMENU owns command routing, keyboard navigation, submenus and dismissal.
// Use numeric cookies rather than pointers across the nested popup message loop.
use std::cell::RefCell;
use windows_sys::Win32::UI::Controls::{
    DRAWITEMSTRUCT, MEASUREITEMSTRUCT, ODS_DISABLED, ODS_GRAYED, ODS_SELECTED, ODT_MENU,
};
struct MenuRow {
    icon: Option<&'static str>,
    title: String,
    checked: bool,
    separator: bool,
    scale: f32,
    width: u32,
}
thread_local! {static ROWS:RefCell<Vec<MenuRow>>=const{RefCell::new(Vec::new())};}
const COOKIE: usize = 0x52460000;
unsafe fn style_menu(menu: HMENU, scale: f32, dc: HDC, rows: &mut Vec<MenuRow>, brush: HBRUSH) {
    let mut info: MENUINFO = std::mem::zeroed();
    info.cbSize = std::mem::size_of_val(&info) as _;
    info.fMask = MIM_BACKGROUND | MIM_STYLE;
    info.hbrBack = brush;
    info.dwStyle = MNS_NOCHECK;
    SetMenuInfo(menu, &info);
    for i in 0..GetMenuItemCount(menu) {
        let mut buffer = [0u16; 1024];
        let mut item: MENUITEMINFOW = std::mem::zeroed();
        item.cbSize = std::mem::size_of_val(&item) as _;
        item.fMask = MIIM_FTYPE | MIIM_STRING | MIIM_STATE | MIIM_SUBMENU;
        item.dwTypeData = buffer.as_mut_ptr();
        item.cch = 1023;
        if GetMenuItemInfoW(menu, i as _, 1, &mut item) == 0 {
            continue;
        }
        if !item.hSubMenu.is_null() {
            style_menu(item.hSubMenu, scale, dc, rows, brush);
        }
        let title = decode(&buffer).replace("&&", "&");
        let icon = match GetMenuItemID(menu, i) {
            325 => Some("\u{e713}"),
            20 => Some("\u{e710}"),
            25 => Some("\u{e8b7}"),
            39 => Some("\u{e8fd}"),
            6 => Some("\u{e721}"),
            7 => Some("\u{e72c}"),
            322 => Some("\u{e7a7}"),
            323 => Some("\u{e7b3}"),
            324 => Some("\u{e8bb}"),
            385 => Some("\u{e8c8}"),
            387 => Some("\u{e946}"),
            381 => Some("\u{e74d}"),
            _ => None,
        };
        let separator = item.fType & MFT_SEPARATOR != 0;
        let mut bounds = rect(0, 0, 0, 0);
        DrawTextW(
            dc,
            wide(&title).as_mut_ptr(),
            -1,
            &mut bounds,
            DT_CALCRECT | DT_SINGLELINE | DT_NOPREFIX,
        );
        let width = (bounds.right as f32 + 52. * scale).clamp(165. * scale, 430. * scale) as u32;
        item.dwItemData = COOKIE + rows.len();
        item.fMask = MIIM_FTYPE | MIIM_DATA;
        item.fType |= MFT_OWNERDRAW;
        if SetMenuItemInfoW(menu, i as _, 1, &item) != 0 {
            rows.push(MenuRow {
                icon,
                title,
                checked: item.fState & MFS_CHECKED != 0,
                separator,
                scale,
                width,
            });
        }
    }
}
pub unsafe fn popup(
    menu: HMENU,
    flags: u32,
    x: i32,
    y: i32,
    reserved: i32,
    owner: HWND,
    exclude: *const RECT,
) -> i32 {
    let flags = flags | TPM_NOANIMATION;
    if desktop::DisplayPrefs::read().contrast.is_some() {
        return TrackPopupMenu(menu, flags, x, y, reserved, owner, exclude);
    }
    let s = GetDpiForWindow(owner).max(96) as f32 / 96.;
    let dc = GetDC(owner);
    let face = font(s, 14, false, false);
    let old = SelectObject(dc, face);
    let mut rows = vec![];
    let brush = CreateSolidBrush(rgb(colors().card));
    style_menu(menu, s, dc, &mut rows, brush);
    SelectObject(dc, old);
    DeleteObject(face);
    ReleaseDC(owner, dc);
    let prev = ROWS.replace(rows);
    let result = TrackPopupMenu(menu, flags, x, y, reserved, owner, exclude);
    ROWS.replace(prev);
    DeleteObject(brush);
    result
}
pub unsafe fn menu_message(m: u32, l: isize) -> bool {
    if l == 0 {
        return false;
    }
    ROWS.with(|rows| {
        let rows = rows.borrow();
        if rows.is_empty() {
            return false;
        }
        if m == WM_MEASUREITEM {
            let data = &mut *(l as *mut MEASUREITEMSTRUCT);
            if data.CtlType != ODT_MENU {
                return false;
            }
            let Some(row) = rows.get(data.itemData.wrapping_sub(COOKIE)) else {
                return false;
            };
            data.itemHeight = ((if row.separator { 9. } else { 30. }) * row.scale).round() as _;
            data.itemWidth = row.width;
            return true;
        }
        let d = &*(l as *const DRAWITEMSTRUCT);
        if d.CtlType != ODT_MENU {
            return false;
        }
        let Some(row) = rows.get(d.itemData.wrapping_sub(COOKIE)) else {
            return false;
        };
        // WM_DRAWITEM points at the live popup. Compose the full row before
        // replacing its previous highlight, text and checkmark in one blit.
        let r = d.rcItem;
        let (w, h) = (r.right - r.left, r.bottom - r.top);
        if w <= 0 || h <= 0 {
            return true;
        }
        let mem = CreateCompatibleDC(d.hDC);
        let bmp = CreateCompatibleBitmap(d.hDC, w, h);
        if mem.is_null() || bmp.is_null() {
            draw_menu_row(d.hDC, r, row, d.itemState);
        } else {
            let old = SelectObject(mem, bmp);
            draw_menu_row(mem, rect(0, 0, w, h), row, d.itemState);
            BitBlt(d.hDC, r.left, r.top, w, h, mem, 0, 0, SRCCOPY);
            SelectObject(mem, old);
        }
        if !bmp.is_null() {
            DeleteObject(bmp);
        }
        if !mem.is_null() {
            DeleteDC(mem);
        }
        true
    })
}
unsafe fn draw_menu_row(dc: HDC, mut r: RECT, row: &MenuRow, state: u32) {
    let px = |v: i32| (v as f32 * row.scale).round() as i32;
    let p = colors();
    let restore = SaveDC(dc);
    box_at(dc, r, 0, p.card);
    if row.separator {
        let y = (r.top + r.bottom) / 2;
        box_at(
            dc,
            rect(r.left + px(12), y, r.right - r.left - px(24), 1),
            0,
            p.edge,
        );
    } else {
        let selected = state & ODS_SELECTED != 0;
        let disabled = state & (ODS_DISABLED | ODS_GRAYED) != 0;
        let ink = if disabled {
            p.muted
        } else if selected {
            0xffffff
        } else {
            p.ink
        };
        InflateRect(&mut r, -px(4), -1);
        if selected {
            box_at(dc, r, px(6), p.blue);
        }
        if row.checked || row.icon.is_some() {
            glyph(
                dc,
                rect(r.left, r.top, px(24), r.bottom - r.top),
                row.scale,
                13,
                if row.checked {
                    "\u{e73e}"
                } else {
                    row.icon.unwrap_or("")
                },
                if row.checked || selected {
                    ink
                } else {
                    p.muted
                },
            );
        }
        r.left += px(25);
        r.right -= px(15);
        let f = font(row.scale, 14, false, false);
        let old = SelectObject(dc, f);
        label(dc, r, &row.title, ink, DT_LEFT);
        SelectObject(dc, old);
        DeleteObject(f);
    }
    RestoreDC(dc, restore);
}

// Antialiased corners on Win32 dialog DCs. Desktop frames continue to use
// Direct2D. Initialize GDI+ only after a dialog or a popup actually needs it.
mod corners {
    use super::*;
    use windows_sys::Win32::Graphics::GdiPlus::*;
    thread_local! {static TOKEN:Cell<usize>=const{Cell::new(0)};}
    pub unsafe fn stop() {
        let token = TOKEN.replace(0);
        if token != 0 {
            GdiplusShutdown(token);
        }
    }
    pub unsafe fn fill(dc: HDC, r: RECT, radius: i32, c: u32) -> bool {
        if TOKEN.get() == 0 {
            let mut token = 0;
            let input = GdiplusStartupInput {
                GdiplusVersion: 1,
                DebugEventCallback: 0,
                SuppressBackgroundThread: 0,
                SuppressExternalCodecs: 1,
            };
            if GdiplusStartup(&mut token, &input, null_mut()) != 0 {
                return false;
            }
            TOKEN.set(token);
        }
        let d = (radius * 2).min(r.right - r.left).min(r.bottom - r.top);
        if d < 2 {
            return false;
        }
        let (mut ctx, mut path, mut brush) = (null_mut(), null_mut(), null_mut());
        let mut ok = false;
        if GdipCreateFromHDC(dc, &mut ctx) == 0 {
            GdipSetSmoothingMode(ctx, SmoothingModeAntiAlias);
            if GdipCreatePath(FillModeWinding, &mut path) == 0 {
                for (x, y, angle) in [
                    (r.left, r.top, 180.),
                    (r.right - d, r.top, 270.),
                    (r.right - d, r.bottom - d, 0.),
                    (r.left, r.bottom - d, 90.),
                ] {
                    GdipAddPathArc(
                        path,
                        x as f32 - 0.5,
                        y as f32 - 0.5,
                        d as f32,
                        d as f32,
                        angle,
                        90.,
                    );
                }
                GdipClosePathFigure(path);
                if GdipCreateSolidFill(c | 0xff000000, &mut brush) == 0 {
                    ok = GdipFillPath(ctx, brush.cast(), path) == 0;
                    GdipDeleteBrush(brush.cast());
                }
                GdipDeletePath(path);
            }
            GdipDeleteGraphics(ctx);
        }
        ok
    }
}
pub use corners::stop as shutdown;

#[cfg(test)]
mod tests {
    use super::*;
    fn luminance(c: u32) -> f64 {
        let channel = |v: u32| {
            let v = (v & 255) as f64 / 255.;
            if v <= 0.04045 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        channel(c >> 16) * 0.2126 + channel(c >> 8) * 0.7152 + channel(c) * 0.0722
    }
    #[test]
    fn dialog_contrast() {
        for p in [LIGHT, DARK] {
            let ratio = |a, b| {
                let a = luminance(a);
                let b = luminance(b);
                (a.max(b) + 0.05) / (a.min(b) + 0.05)
            };
            for bg in [p.base, p.side, p.card, p.soft, p.hover] {
                assert!(ratio(p.ink, bg) >= 4.5);
                assert!(ratio(p.muted, bg) >= 4.5);
            }
            assert!(ratio(0xffffff, p.blue) >= 4.5);
        }
    }
    #[test]
    fn native_menu_keeps_command_and_checkmark() {
        unsafe {
            let m = CreatePopupMenu();
            actions::add(m, 325, "选项 & 设置", true);
            let dc = GetDC(null_mut());
            let mut rows = vec![];
            style_menu(m, 1.5, dc, &mut rows, GetSysColorBrush(COLOR_MENU));
            assert_eq!(GetMenuItemID(m, 0), 325);
            assert_eq!(rows[0].title, "选项 & 设置");
            assert!(rows[0].checked);
            ROWS.replace(rows);
            let mut measure: MEASUREITEMSTRUCT = std::mem::zeroed();
            measure.CtlType = ODT_MENU;
            measure.itemData = COOKIE;
            assert!(menu_message(
                WM_MEASUREITEM,
                (&mut measure as *mut MEASUREITEMSTRUCT) as isize
            ));
            assert_eq!(measure.itemHeight, 45);
            ROWS.replace(vec![]);
            DestroyMenu(m);
            ReleaseDC(null_mut(), dc);
        }
    }
}
