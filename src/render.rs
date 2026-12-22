use crate::{classify::Item, model::*, wide};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
};
use windows::{
    core::{w, Result},
    Win32::{
        Foundation::*,
        Graphics::{
            Direct2D::{Common::*, *},
            DirectWrite::*,
            Imaging::*,
        },
        System::Com::*,
        UI::WindowsAndMessaging::HICON,
    },
};
use windows_sys::Win32::UI::{Shell::*, WindowsAndMessaging::DestroyIcon};

pub struct Graphics {
    pub prefs: crate::desktop::DisplayPrefs,
    pub wall: Option<Vec<u8>>,
    d2: ID2D1Factory,
    dw: IDWriteFactory,
    wic: IWICImagingFactory,
}
impl Graphics {
    pub unsafe fn new() -> Result<Self> {
        Ok(Self {
            prefs: Default::default(),
            wall: None,
            d2: D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?,
            dw: DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?,
            wic: CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?,
        })
    }
    pub unsafe fn surface(
        &self,
        hwnd: windows_sys::Win32::Foundation::HWND,
        width: u32,
        height: u32,
    ) -> Result<Canvas> {
        let t = self.d2.CreateHwndRenderTarget(
            &D2D1_RENDER_TARGET_PROPERTIES {
                r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
                dpiX: 96.,
                dpiY: 96.,
                ..Default::default()
            },
            &D2D1_HWND_RENDER_TARGET_PROPERTIES {
                hwnd: HWND(hwnd),
                pixelSize: D2D_SIZE_U { width, height },
                ..Default::default()
            },
        )?;
        let b = t.CreateSolidColorBrush(&color(0, 1.), None)?;
        Ok(Canvas {
            glass_bitmap: None,
            #[cfg(feature = "pro")]
            note: None,
            #[cfg(feature = "pro")]
            slide: None,
            t,
            b,
            icons: HashMap::new(),
            fonts: HashMap::new(),
        })
    }
}
pub struct Canvas {
    glass_bitmap: Option<([i32; 4], ID2D1Bitmap)>,
    #[cfg(feature = "pro")]
    pub note: Option<crate::markdown::Note>,
    #[cfg(feature = "pro")]
    slide: Option<(PathBuf, ID2D1Bitmap)>,
    t: ID2D1HwndRenderTarget,
    b: ID2D1SolidColorBrush,
    icons: HashMap<PathBuf, ID2D1Bitmap>,
    fonts: HashMap<(i32, bool, bool, bool), IDWriteTextFormat>,
}
fn color(rgb: u32, a: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F {
        r: ((rgb >> 16) & 255) as f32 / 255.,
        g: ((rgb >> 8) & 255) as f32 / 255.,
        b: (rgb & 255) as f32 / 255.,
        a,
    }
}
fn rect(x: i32, y: i32, w: i32, h: i32) -> D2D_RECT_F {
    D2D_RECT_F {
        left: x as _,
        top: y as _,
        right: (x + w) as _,
        bottom: (y + h) as _,
    }
}
pub struct Grid {
    pub w: i32,
    pub h: i32,
    pub head: i32,
    pub cell: i32,
    pub row: i32,
    pub cols: usize,
    pub rows: usize,
    pub scale: f32,
}
fn luminance(rgb: u32) -> f32 {
    let linear = |v: u32| {
        let c = (v & 255) as f32 / 255.;
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * linear(rgb >> 16) + 0.7152 * linear(rgb >> 8) + 0.0722 * linear(rgb)
}
fn ink_for(rgb: u32) -> u32 {
    if luminance(rgb) > 0.1791288 {
        0
    } else {
        0xffffff
    }
}
pub fn frame_radius(l: &Layout, t: usize) -> i32 {
    match t {
        2 => l.radius + 6,
        0 => l.radius * 3 / 4,
        _ => l.radius,
    }
}
impl Grid {
    pub fn for_frame(mut self, f: &Frame, l: &Layout) -> Self {
        if f.style.icon.is_some() || f.style.spacing.is_some() {
            let (icon, gap) = f.metrics(l);
            self.row = self.px(icon + gap + if l.captions { l.font + 14 } else { 6 });
            self.cols = (self.w / self.px((icon + 2 * gap).max(82))).max(1) as usize;
            self.cell = (self.w / self.cols as i32).max(1);
            self.rows = ((self.h - self.head) / self.row).max(1) as usize;
        }
        if f.portal.is_some() && f.details {
            self.cols = 1;
            self.cell = self.w.max(1);
            self.row = self.px((l.font + 16).max(32));
            self.rows = ((self.h - self.head) / self.row).max(1) as usize;
        }
        self
    }
    pub fn height_for_rows(scale: f32, l: &Layout, rows: i32) -> i32 {
        let grid = Self::new(1, 1, scale, l);
        grid.head + grid.row * rows
    }
    pub fn control(&self, x: i32, y: i32, folded: bool) -> Option<i32> {
        if x < 0 || x >= self.w || y < 0 || y >= self.head || (folded && self.w <= self.px(60)) {
            return None;
        }
        let slot = 1 + (self.w - 1 - x) / self.head;
        (slot <= if folded { 2 } else { 3 }).then_some(slot)
    }
    pub fn new(w: i32, h: i32, scale: f32, l: &Layout) -> Self {
        let px = |n: i32| (n as f32 * scale).round() as i32;
        let head = px(40);
        let row = px(l.icon + l.gap + if l.captions { l.font + 14 } else { 6 });
        let cols = (w / px((l.icon + 2 * l.gap).max(82))).max(1);
        Self {
            w,
            h,
            head,
            cell: w / cols,
            row,
            cols: cols as usize,
            rows: ((h - head) / row).max(1) as usize,
            scale,
        }
    }
    pub fn px(&self, n: i32) -> i32 {
        (n as f32 * self.scale).round() as i32
    }
    pub fn hit(&self, x: i32, y: i32, start: usize) -> Option<usize> {
        if x < 0 || y < self.head || x >= self.w || y >= self.h {
            return None;
        }
        let (r, c) = (
            ((y - self.head) / self.row) as usize,
            (x / self.cell) as usize,
        );
        (r < self.rows && c < self.cols).then_some(start + r * self.cols + c)
    }
}
unsafe fn icon(g: &Graphics, t: &ID2D1HwndRenderTarget, path: &Path) -> Option<ID2D1Bitmap> {
    let mut info: SHFILEINFOW = std::mem::zeroed();
    let name = wide(path);
    if SHGetFileInfoW(
        name.as_ptr(),
        0,
        &mut info,
        std::mem::size_of_val(&info) as _,
        SHGFI_ICON | SHGFI_LARGEICON,
    ) == 0
    {
        return None;
    }
    let src = g.wic.CreateBitmapFromHICON(HICON(info.hIcon));
    DestroyIcon(info.hIcon);
    let conv = g.wic.CreateFormatConverter().ok()?;
    conv.Initialize(
        &src.ok()?,
        &GUID_WICPixelFormat32bppPBGRA,
        WICBitmapDitherTypeNone,
        None,
        0.,
        WICBitmapPaletteTypeCustom,
    )
    .ok()?;
    t.CreateBitmapFromWicBitmap(&conv, None).ok()
}
impl Canvas {
    unsafe fn text(
        &mut self,
        g: &Graphics,
        text: &str,
        r: D2D_RECT_F,
        size: i32,
        center: bool,
        c: u32,
    ) -> Result<()> {
        self.styled_text(g, text, r, size, center, c, false)
    }
    unsafe fn styled_text(
        &mut self,
        g: &Graphics,
        text: &str,
        r: D2D_RECT_F,
        size: i32,
        center: bool,
        c: u32,
        bold: bool,
    ) -> Result<()> {
        if let std::collections::hash_map::Entry::Vacant(e) =
            self.fonts.entry((size, center, text.contains('\n'), bold))
        {
            let f = g.dw.CreateTextFormat(
                w!("Microsoft YaHei UI"),
                None,
                if bold {
                    DWRITE_FONT_WEIGHT_BOLD
                } else if center {
                    DWRITE_FONT_WEIGHT_NORMAL
                } else {
                    DWRITE_FONT_WEIGHT_SEMI_BOLD
                },
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                size as _,
                w!("zh-CN"),
            )?;
            f.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
            f.SetWordWrapping(if text.contains('\n') {
                DWRITE_WORD_WRAPPING_WRAP
            } else {
                DWRITE_WORD_WRAPPING_NO_WRAP
            })?;
            if center {
                f.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER)?
            }
            if !text.contains('\n') {
                let mark = g.dw.CreateEllipsisTrimmingSign(&f)?;
                f.SetTrimming(
                    &DWRITE_TRIMMING {
                        granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER,
                        ..Default::default()
                    },
                    &mark,
                )?;
            }
            e.insert(f);
        }
        self.b.SetColor(&color(c, 1.));
        self.t.DrawText(
            &text.encode_utf16().collect::<Vec<_>>(),
            &self.fonts[&(size, center, text.contains('\n'), bold)],
            &r,
            &self.b,
            D2D1_DRAW_TEXT_OPTIONS_CLIP,
            DWRITE_MEASURING_MODE_NATURAL,
        );
        Ok(())
    }
    unsafe fn badge(&self, group: &str, x: f32, y: f32, d: f32, c: u32) {
        self.b.SetColor(&color(c, 1.0));
        let point = |a: f32, b: f32| D2D_POINT_2F {
            x: x + a * d,
            y: y + b * d,
        };
        let line = |a, b, e, f| {
            self.t
                .DrawLine(point(a, b), point(e, f), &self.b, d * 0.082, None)
        };
        let box_line = |l: f32, t: f32, r: f32, b: f32, radius: f32| {
            self.t.DrawRoundedRectangle(
                &D2D1_ROUNDED_RECT {
                    rect: D2D_RECT_F {
                        left: x + d * l,
                        top: y + d * t,
                        right: x + r * d,
                        bottom: y + b * d,
                    },
                    radiusX: d * radius,
                    radiusY: d * radius,
                },
                &self.b,
                d * 0.08,
                None,
            )
        };
        if group.contains("游戏") {
            box_line(0.03, 0.18, 0.97, 0.82, 0.26);
            line(0.20, 0.5, 0.44, 0.5);
            line(0.32, 0.38, 0.32, 0.62);
            for (a, b) in [(0.65, 0.55), (0.79, 0.41)] {
                self.t.FillEllipse(
                    &D2D1_ELLIPSE {
                        point: point(a, b),
                        radiusX: d * 0.063,
                        radiusY: d * 0.063,
                    },
                    &self.b,
                )
            }
        } else if group.contains("办公") {
            box_line(0.3, 0.08, 0.7, 0.26, 0.065);
            box_line(0.04, 0.26, 0.96, 0.9, 0.09);
            line(0.04, 0.52, 0.96, 0.52);
            line(0.5, 0.5, 0.5, 0.68)
        } else if group.contains("文件夹") || group.contains("映射") {
            box_line(0.05, 0.27, 0.95, 0.89, 0.1);
            line(0.06, 0.29, 0.06, 0.13);
            line(0.03, 0.13, 0.37, 0.13);
            line(0.34, 0.12, 0.53, 0.29)
        } else {
            for row in [0., 0.52] {
                for col in [0., 0.52] {
                    box_line(col + 0.05, row + 0.05, col + 0.43, row + 0.43, 0.065)
                }
            }
        }
    }
    unsafe fn pill(&self, r: D2D_RECT_F, radius: i32, c: u32, a: f32) {
        self.b.SetColor(&color(c, a));
        self.t.FillRoundedRectangle(
            &D2D1_ROUNDED_RECT {
                rect: r,
                radiusX: radius as _,
                radiusY: radius as _,
            },
            &self.b,
        )
    }
    pub fn has_icons(&self) -> bool {
        !self.icons.is_empty()
    }
    pub unsafe fn paint(
        &mut self,
        g: &Graphics,
        l: &Layout,
        f: &Frame,
        grid: &Grid,
        items: &[&Item],
        start: usize,
        selected: &std::collections::BTreeSet<usize>,
        hover: Option<usize>,
        control: Option<i32>,
        body: &str,
        accent: u32,
    ) -> Result<()> {
        let (w, h, b) = (grid.w, grid.h, grid.head);
        if w <= 0 || h <= 0 {
            return Ok(());
        }
        let px = |n| grid.px(n);
        let t = f.theme.unwrap_or(l.theme);
        let (bg, mut fg, mut hi) = match t {
            0 => (0xf5f5f7, 0x1d1d1f, 0x0066cc),
            2 => (0x142337, 0xffffff, 0xb8e2ff),
            3 => (0x1c1c1e, 0xffffff, 0x9fd3ff),
            4 => (0x101b2b, 0xf4ffff, 0x42d5fc),
            _ => (0x202126, 0xfafafa, 0xc5ddff),
        };
        let mut bg = f.tint.unwrap_or(if l.wallpaper && accent != 0 {
            accent
        } else {
            bg
        });
        if f.tint.is_some() || l.wallpaper && accent != 0 {
            fg = ink_for(bg);
            hi = fg;
        }
        if let Some((surface, ink)) = g.prefs.contrast {
            bg = surface;
            fg = ink;
            hi = ink;
        }
        let (icon, gap) = f.metrics(l);
        let custom = |c: Option<u32>| {
            if g.prefs.contrast.is_some() {
                fg
            } else {
                c.unwrap_or(fg)
            }
        };
        let current = self.t.GetPixelSize();
        if current.width != w as u32 || current.height != h as u32 {
            self.t.Resize(&D2D_SIZE_U {
                width: w as _,
                height: h as _,
            })?
        }
        self.t.BeginDraw();
        self.t.Clear(Some(&color(bg, 1.)));
        let out = (|| -> Result<()> {
            if w <= px(60) && h <= b + 1 {
                self.badge(
                    f.group(),
                    (w - px(20)) as f32 / 2.,
                    (b - px(20)) as f32 / 2.,
                    px(20) as f32,
                    hi,
                );
                return Ok(());
            }
            let folded = h <= b + 1;
            let radius = px(frame_radius(l, t)).min(w / 2).min(h / 2);
            if t == 2 && !g.prefs.solid {
                self.t
                    .PushAxisAlignedClip(&rect(0, 0, w, b), D2D1_ANTIALIAS_MODE_ALIASED);
                if let Some((_, image)) = &self.glass_bitmap {
                    self.t.DrawBitmap(
                        image,
                        Some(&rect(0, 0, w, h)),
                        0.30,
                        D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                        None,
                    );
                }
                self.t.PopAxisAlignedClip();
                // Concentrate specular light at the rim, away from captions.
                let depth = px(18).min(h);
                for y in 0..depth {
                    let falloff = 1.0 - y as f32 / depth as f32;
                    self.pill(rect(0, y, w, 1), 0, 0xffffff, 0.14 * falloff * falloff);
                }
            }
            self.b.SetColor(&color(
                if t == 0 { fg } else { 0xffffff },
                match t {
                    2 => 0.46,
                    0 => 0.10,
                    _ => 0.16,
                },
            ));
            let stroke = if g.prefs.contrast.is_some() {
                self.b.SetColor(&color(fg, 1.));
                1
            } else {
                if let Some(c) = f.style.border_color {
                    self.b.SetColor(&color(c, 1.));
                }
                f.style.border.map_or(1, |v| px(v.min(5) as i32))
            };
            if stroke > 0 {
                let inset = (stroke + 1) / 2;
                self.t.DrawRoundedRectangle(
                    &D2D1_ROUNDED_RECT {
                        rect: rect(inset, inset, w - inset * 2, h - inset * 2),
                        radiusX: (radius - 1).max(0) as _,
                        radiusY: (radius - 1).max(0) as _,
                    },
                    &self.b,
                    stroke as _,
                    None,
                );
            }
            if !folded && t != 3 && t != 4 {
                self.pill(rect(px(14), b - 1, w - px(28), 1), 0, fg, 0.11);
            }
            if w - 3 * b >= px(42) {
                let badge_color = if f.group().contains("游戏") {
                    0x7951d5
                } else if f.group().contains("办公") {
                    0xc04b2b
                } else if f.group().contains("文件夹") || f.portal.is_some() {
                    0x087ace
                } else if f.note.is_some() {
                    0xb87905
                } else if f.widget.is_some() || f.meter {
                    0x00826a
                } else {
                    0x4265cd
                };
                let monochrome = t == 1 || t == 4 || g.prefs.contrast.is_some();
                self.pill(
                    rect(px(12), (b - px(26)) / 2, px(26), px(26)),
                    px(8),
                    if monochrome { hi } else { badge_color },
                    if monochrome { 0.14 } else { 1. },
                );
                self.badge(
                    f.group(),
                    px(17) as _,
                    (b - px(16)) as f32 / 2.,
                    px(16) as _,
                    if monochrome { hi } else { 0xffffff },
                );
            }
            let label = f.label();
            let available = w - 3 * b - px(50);
            let mut title_width = available;
            if (f.ordinary() || f.portal.is_some()) && !folded && !f.hide_count {
                let count = items.len().to_string();
                let width = px(16 + 7 * count.len() as i32);
                if available >= width + px(58) {
                    title_width -= width + px(6);
                    let r = rect(w - 3 * b - width - px(4), (b - px(20)) / 2, width, px(20));
                    self.pill(r, px(10), fg, 0.085);
                    self.text(g, &count, r, px(12), true, fg)?;
                }
            }
            if title_width > 0 {
                self.styled_text(
                    g,
                    label,
                    rect(px(46), 0, title_width, b),
                    px(f.style.title_size.unwrap_or(15).clamp(11, 22)),
                    f.center_title,
                    custom(f.style.title_color),
                    f.style.bold,
                )?;
            }
            for k in 1..=3 {
                if k == 3 && folded {
                    continue;
                }
                let x = w - b * k + b / 2;
                if x < px(14) {
                    continue;
                }
                let y = b / 2;
                let hot = control == Some(k);
                if hot {
                    self.pill(
                        rect(x - px(14), y - px(14), px(28), px(28)),
                        px(14),
                        fg,
                        0.13,
                    );
                }
                let ink = if hot { hi } else { fg };
                self.b.SetColor(&color(ink, if hot { 1. } else { 0.83 }));
                let line = |a: i32, c: i32, d: i32, e: i32| {
                    self.t.DrawLine(
                        D2D_POINT_2F {
                            x: (x + px(a)) as _,
                            y: (y + px(c)) as _,
                        },
                        D2D_POINT_2F {
                            x: (x + px(d)) as _,
                            y: (y + px(e)) as _,
                        },
                        &self.b,
                        grid.scale * 1.65,
                        None,
                    )
                };
                match k {
                    1 => {
                        for dx in [-5, 0, 5] {
                            self.t.FillEllipse(
                                &D2D1_ELLIPSE {
                                    point: D2D_POINT_2F {
                                        x: (x + px(dx)) as _,
                                        y: y as _,
                                    },
                                    radiusX: 1.5 * grid.scale,
                                    radiusY: 1.5 * grid.scale,
                                },
                                &self.b,
                            );
                        }
                    }
                    2 => {
                        let dy = if folded { -2 } else { 2 };
                        line(-5, dy, 0, -dy);
                        line(0, -dy, 5, dy);
                    }
                    _ if f.note.is_some() || f.widget.is_some() || f.meter => {
                        self.text(
                            g,
                            if f.note.is_some() { "✎" } else { "⚙" },
                            rect(w - b * k, 0, b, b),
                            px(16),
                            true,
                            ink,
                        )?;
                    }
                    _ if f.portal.is_some() => {
                        line(-5, 5, 5, -5);
                        line(-4, -5, 5, -5);
                        line(5, -5, 5, 4);
                    }
                    _ if f.tabs.is_empty() => {
                        line(-6, 0, 6, 0);
                        line(0, -6, 0, 6);
                    }
                    _ => {
                        line(-6, -3, 6, -3);
                        line(6, -3, 3, -6);
                        line(6, 3, -6, 3);
                        line(-6, 3, -3, 6);
                    }
                }
            }
            if h <= b + 1 {
                return Ok(());
            }
            #[cfg(feature = "pro")]
            if let Some(src) = &f.note {
                let note = crate::markdown::Note::create(
                    &g.dw,
                    src,
                    px(l.font + 1) as _,
                    (w - px(28)) as _,
                )?;
                let clip = rect(px(14), b, w - px(28), h - b - px(6));
                self.t
                    .PushAxisAlignedClip(&clip, D2D1_ANTIALIAS_MODE_ALIASED);
                self.b.SetColor(&color(fg, 1.));
                self.t.DrawTextLayout(
                    D2D_POINT_2F {
                        x: clip.left,
                        y: clip.top - start as f32,
                    },
                    &note.text,
                    &self.b,
                    D2D1_DRAW_TEXT_OPTIONS_NONE,
                );
                self.t.PopAxisAlignedClip();
                self.note = Some(note);
                return Ok(());
            }
            #[cfg(feature = "pro")]
            if f.widget.as_deref() == Some("图片轮播")
                && Path::new(body).is_absolute()
                && !body.starts_with(r"\\")
                && h > b
            {
                let path = Path::new(body);
                if self.slide.as_ref().is_none_or(|(p, _)| p != path) {
                    self.slide = g
                        .photo(&self.t, path, w, h - b)
                        .ok()
                        .map(|img| (path.to_owned(), img));
                }
                if let Some((_, img)) = &self.slide {
                    let size = img.GetSize();
                    let (sx, sy) = (w as f32 / size.width, (h - b) as f32 / size.height);
                    let scale = sx.min(sy);
                    let (iw, ih) = if matches!(f.slide_fit, 1 | 2) {
                        (w, h - b)
                    } else {
                        (
                            (size.width * scale).round() as i32,
                            (size.height * scale).round() as i32,
                        )
                    };
                    let crop = (f.slide_fit == 1).then(|| {
                        let width = w as f32 / sx.max(sy);
                        let height = (h - b) as f32 / sx.max(sy);
                        D2D_RECT_F {
                            left: (size.width - width) / 2.,
                            right: (size.width + width) / 2.,
                            top: (size.height - height) / 2.,
                            bottom: (size.height + height) / 2.,
                        }
                    });
                    self.t.DrawBitmap(
                        img,
                        Some(&rect((w - iw) / 2, b + (h - b - ih) / 2, iw, ih)),
                        1.,
                        D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                        crop.as_ref().map(|c| c as *const _),
                    );
                } else {
                    self.text(g, "无法加载图片", rect(0, b, w, h - b), px(14), true, fg)?
                }
                return Ok(());
            }
            if !body.is_empty() {
                self.text(
                    g,
                    body,
                    rect(px(14), b, w - px(28), h - b - px(6)),
                    px(l.font + 1),
                    false,
                    fg,
                )?;
                return Ok(());
            }
            if f.portal.is_some() && l.portal_watermark && g.prefs.contrast.is_none() {
                let side = px(74).min(h - b - px(10)).min(w / 3);
                if side > px(24) {
                    self.pill(
                        rect(w - side - px(12), h - side - px(8), side / 2, side / 4),
                        px(5),
                        fg,
                        0.055,
                    );
                    self.pill(
                        rect(
                            w - side - px(12),
                            h - side * 3 / 4 - px(10),
                            side,
                            side * 3 / 4,
                        ),
                        px(7),
                        fg,
                        0.055,
                    );
                }
            }
            if items.is_empty() {
                self.text(
                    g,
                    "拖入文件或右键设置",
                    rect(0, b, w, h - b),
                    px(13),
                    true,
                    hi,
                )?;
            }
            if self.icons.len() > 192 {
                self.icons.clear()
            }
            for (n, it) in items
                .iter()
                .skip(start)
                .take(grid.cols * grid.rows)
                .enumerate()
            {
                let x = (n % grid.cols) as i32 * grid.cell;
                let y = b + (n / grid.cols) as i32 * grid.row;
                if f.portal.is_some() && f.details {
                    let font = px(l.font);
                    let size = if w >= px(230) { px(85) } else { 0 };
                    let date = if w >= px(435) { px(151) } else { 0 };
                    if hover == Some(n + start) || selected.contains(&(n + start)) {
                        self.pill(
                            rect(px(4), y, w - px(8), grid.row),
                            px(7),
                            hi,
                            if selected.contains(&(n + start)) {
                                0.32
                            } else {
                                0.17
                            },
                        )
                    }
                    let name = it.path.file_name().unwrap_or_default().to_string_lossy();
                    self.text(
                        g,
                        &name,
                        rect(px(12), y, (w - size - date - px(20)).max(1), grid.row),
                        font,
                        false,
                        fg,
                    )?;
                    if size > 0 {
                        self.text(
                            g,
                            &crate::portal::size(it),
                            rect(w - size - date, y, size, grid.row),
                            font,
                            false,
                            fg,
                        )?;
                    }
                    if date > 0 {
                        self.text(
                            g,
                            &crate::portal::date(it.modified),
                            rect(w - date, y, date, grid.row),
                            font,
                            false,
                            fg,
                        )?;
                    }
                    continue;
                }
                if selected.contains(&(n + start)) || hover == Some(n + start) || t == 3 || l.tile {
                    self.pill(
                        rect(x + px(4), y + px(3), grid.cell - px(8), grid.row - px(6)),
                        px(13),
                        hi,
                        if selected.contains(&(n + start)) {
                            0.32
                        } else if hover == Some(n + start) {
                            0.17
                        } else {
                            0.075
                        },
                    )
                }
                if !self.icons.contains_key(&it.path) {
                    if let Some(img) = self::icon(g, &self.t, &it.path) {
                        self.icons.insert(it.path.clone(), img);
                    }
                }
                let d = px(icon
                    + if hover == Some(n + start) && crate::desktop::motion_enabled(l) {
                        2
                    } else {
                        0
                    });
                let r = rect(
                    x + (grid.cell - d) / 2,
                    y + px(gap / 2 + 3) - (d - px(icon)) / 2,
                    d,
                    d,
                );
                if let Some(img) = self.icons.get(&it.path) {
                    self.t.DrawBitmap(
                        img,
                        Some(&r),
                        1.,
                        D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                        None,
                    )
                } else {
                    self.pill(r, px(8), hi, 0.45);
                }
                if l.captions {
                    self.text(
                        g,
                        &it.title,
                        rect(
                            x + px(6),
                            y + px(gap / 2 + 5 + icon),
                            grid.cell - px(12),
                            px(l.font + 8),
                        ),
                        px(l.font),
                        true,
                        custom(f.style.text_color),
                    )?;
                }
            }
            if !l.hide_scrollbars && items.len() > grid.cols * grid.rows {
                let len = items.len().div_ceil(grid.cols);
                let pos = start / grid.cols;
                self.pill(
                    rect(
                        w - 5,
                        b + (h - b) * pos as i32 / len as i32,
                        3,
                        ((h - b) * grid.rows as i32 / len as i32).max(6),
                    ),
                    2,
                    hi,
                    0.8,
                )
            }
            Ok(())
        })();
        self.t.EndDraw(None, None)?;
        out
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn custom_colors_choose_readable_ink() {
        for rgb in (0..=0xffffff).step_by(997) {
            let bg = luminance(rgb);
            let fg = luminance(ink_for(rgb));
            assert!((bg.max(fg) + 0.05) / (bg.min(fg) + 0.05) >= 4.5);
        }
    }
    #[test]
    fn bento_rows_survive_fractional_scaling() {
        for scale in [1., 1.25, 1.5, 1.75, 2.] {
            for font in [10, 13, 24] {
                let l = Layout {
                    font,
                    ..Default::default()
                };
                let h = Grid::height_for_rows(scale, &l, 2);
                let grid = Grid::new((248. * scale) as i32, h, scale, &l);
                assert_eq!(grid.rows, 2);
                assert_eq!(grid.hit(1, h - 1, 0), Some(grid.cols));
            }
        }
    }
    #[test]
    fn toolbar_targets() {
        for scale in [1., 1.25, 1.5, 2.] {
            let g = Grid::new(820, 440, scale, &Layout::default());
            for i in 1..=3 {
                assert_eq!(g.control(g.w - g.head * i, 1, false), Some(i));
            }
            assert_eq!(g.control(g.w - 3 * g.head, 1, true), None);
            assert_eq!(g.control(g.w - 1, g.head, false), None);
            assert_eq!(g.control(g.w, 1, false), None);
        }
    }
    #[test]
    fn frame_metrics_match_hits() {
        let l = Layout::default();
        let mut f = Frame::new("测试");
        f.style.icon = Some(64);
        f.style.spacing = Some(20);
        for scale in [1.0, 1.25, 1.5, 2.0] {
            let g = Grid::new(800, 600, scale, &l).for_frame(&f, &l);
            assert_eq!(g.cols, (800 / g.px(104)) as usize);
            assert_eq!(g.hit(g.cell + 1, g.head + g.row + 1, 0), Some(g.cols + 1));
            assert_eq!(g.row, g.px(64 + 20 + l.font + 14));
        }
    }
    #[test]
    fn grid_hits() {
        let g = Grid::new(405, 240, 1., &Layout::default());
        assert_eq!(g.hit(5, 5, 0), None);
        assert_eq!(g.hit(5, 45, 8), Some(8));
        assert_eq!(g.hit(405, 80, 0), None);
    }
}

#[cfg(feature = "pro")]
impl Graphics {
    unsafe fn photo(
        &self,
        t: &ID2D1HwndRenderTarget,
        path: &Path,
        w: i32,
        h: i32,
    ) -> Result<ID2D1Bitmap> {
        let src = self
            .wic
            .CreateDecoderFromFilename(
                windows::core::PCWSTR(wide(path).as_ptr()),
                None,
                GENERIC_READ,
                WICDecodeMetadataCacheOnDemand,
            )?
            .GetFrame(0)?;
        let (mut x, mut y) = (0, 0);
        src.GetSize(&mut x, &mut y)?;
        if x == 0 || y == 0 || u64::from(x) * u64::from(y) > 80000000 {
            return Err(windows::Win32::Foundation::E_INVALIDARG.into());
        }
        let scale = (w as f64 / x as f64).min(h as f64 / y as f64).min(1.);
        let small = self.wic.CreateBitmapScaler()?;
        small.Initialize(
            &src,
            ((x as f64 * scale) as u32).max(1),
            ((y as f64 * scale) as u32).max(1),
            WICBitmapInterpolationModeFant,
        )?;
        let conv = self.wic.CreateFormatConverter()?;
        conv.Initialize(
            &small,
            &GUID_WICPixelFormat32bppPBGRA,
            WICBitmapDitherTypeNone,
            None,
            0.,
            WICBitmapPaletteTypeCustom,
        )?;
        t.CreateBitmapFromWicBitmap(&conv, None)
    }
    pub unsafe fn accent(&self, p: &Path) -> Result<u32> {
        let src = self
            .wic
            .CreateDecoderFromFilename(
                windows::core::PCWSTR(wide(p).as_ptr()),
                None,
                GENERIC_READ,
                WICDecodeMetadataCacheOnDemand,
            )?
            .GetFrame(0)?;
        let small = self.wic.CreateBitmapScaler()?;
        small.Initialize(&src, 1, 1, WICBitmapInterpolationModeFant)?;
        let conv = self.wic.CreateFormatConverter()?;
        conv.Initialize(
            &small,
            &GUID_WICPixelFormat32bppBGRA,
            WICBitmapDitherTypeNone,
            None,
            0.,
            WICBitmapPaletteTypeCustom,
        )?;
        let mut b = [0u8; 4];
        conv.CopyPixels(std::ptr::null(), 4, &mut b)?;
        Ok(((b[2] as u32 / 2) << 16) | ((b[1] as u32 / 2) << 8) | (b[0] as u32 / 2))
    }
}

const TEX: u32 = 512;
impl Graphics {
    pub unsafe fn load_wall(&mut self, l: &Layout, isolated: bool) {
        if l.quiet || l.blur == 0 || !l.frames.iter().any(|f| f.theme.unwrap_or(l.theme) == 2) {
            self.wall = None;
            return;
        }
        if self.wall.is_some() {
            return;
        }
        if isolated {
            self.wall = Some(
                (0..TEX * TEX)
                    .flat_map(|n| [(n % TEX / 2) as u8, 112, 45, 255])
                    .collect(),
            );
            return;
        }
        use windows_sys::Win32::UI::WindowsAndMessaging::*;
        let mut path = [0u16; 1024];
        SystemParametersInfoW(SPI_GETDESKWALLPAPER, 1024, path.as_mut_ptr() as _, 0);
        if !crate::evidence::local_path(Path::new(&crate::decode(&path))) {
            return;
        }
        self.wall = (|| -> Result<Vec<u8>> {
            let frame = self
                .wic
                .CreateDecoderFromFilename(
                    windows::core::PCWSTR(path.as_ptr()),
                    None,
                    GENERIC_READ,
                    WICDecodeMetadataCacheOnDemand,
                )?
                .GetFrame(0)?;
            let scaler = self.wic.CreateBitmapScaler()?;
            scaler.Initialize(&frame, TEX, TEX, WICBitmapInterpolationModeFant)?;
            let converter = self.wic.CreateFormatConverter()?;
            converter.Initialize(
                &scaler,
                &GUID_WICPixelFormat32bppBGRA,
                WICBitmapDitherTypeNone,
                None,
                0.,
                WICBitmapPaletteTypeCustom,
            )?;
            let mut data = vec![0; (TEX * TEX * 4) as usize];
            converter.CopyPixels(std::ptr::null(), 4 * TEX, &mut data)?;
            Ok(data)
        })()
        .ok();
    }
}
impl Canvas {
    pub unsafe fn glass(
        &mut self,
        g: &Graphics,
        hwnd: windows_sys::Win32::Foundation::HWND,
        strength: u8,
    ) {
        let Some(src) = &g.wall else {
            self.glass_bitmap = None;
            return;
        };
        let r = crate::rect_of(hwnd);
        let screen = crate::desktop::work(&r);
        let w = r.right - r.left;
        let h = r.bottom - r.top;
        let key = [r.left, r.top, w, h];
        if self.glass_bitmap.as_ref().is_some_and(|(k, _)| key == *k) || w <= 0 || h <= 0 {
            return;
        }
        let (nx, ny) = (w.min(420), h.min(256));
        let mut data = Vec::with_capacity((nx * ny * 4) as usize);
        let warp = |pos: i32, total: i32, extent: i32| {
            let f = (pos as f32 + 0.5) / total as f32;
            let edge = (f * 2. - 1.).powi(9);
            f * extent as f32 + edge * strength as f32 * 1.6
        };
        let sample = |p: f32, total: i32| {
            ((p / total.max(1) as f32 * TEX as f32) as i32).clamp(0, TEX as i32 - 1) as usize
        };
        for j in 0..ny {
            let y = sample(
                (r.top - screen.top) as f32 + warp(j, ny, h),
                screen.bottom - screen.top,
            );
            for i in 0..nx {
                let x = sample(
                    (r.left - screen.left) as f32 + warp(i, nx, w),
                    screen.right - screen.left,
                );
                let k = (y * TEX as usize + x) * 4;
                data.extend_from_slice(&src[k..k + 4])
            }
        }
        let props = D2D1_BITMAP_PROPERTIES {
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_IGNORE,
            },
            dpiX: 96.,
            dpiY: 96.,
        };
        self.glass_bitmap = self
            .t
            .CreateBitmap(
                D2D_SIZE_U {
                    width: nx as _,
                    height: ny as _,
                },
                Some(data.as_ptr() as _),
                nx as u32 * 4,
                &props,
            )
            .ok()
            .map(|b| (key, b))
    }
}
