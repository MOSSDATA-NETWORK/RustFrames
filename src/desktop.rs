use super::*;

#[derive(Default, Clone, Copy, PartialEq)]
pub struct DisplayPrefs {
    pub solid: bool,
    pub contrast: Option<(u32, u32)>,
}
impl DisplayPrefs {
    pub unsafe fn read() -> Self {
        use windows_sys::Win32::{
            System::Registry::*,
            UI::Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW},
        };
        let mut hc: HIGHCONTRASTW = std::mem::zeroed();
        hc.cbSize = std::mem::size_of_val(&hc) as u32;
        if SystemParametersInfoW(
            SPI_GETHIGHCONTRAST,
            hc.cbSize,
            (&mut hc as *mut HIGHCONTRASTW).cast(),
            0,
        ) != 0
            && hc.dwFlags & HCF_HIGHCONTRASTON != 0
        {
            let rgb = |idx| GetSysColor(idx).swap_bytes() >> 8;
            return Self {
                solid: true,
                contrast: Some((rgb(COLOR_WINDOW), rgb(COLOR_WINDOWTEXT))),
            };
        }
        let mut val = 1u32;
        let mut size = 4u32;
        let solid = RegGetValueW(
            HKEY_CURRENT_USER,
            wide(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize").as_ptr(),
            wide("EnableTransparency").as_ptr(),
            RRF_RT_REG_DWORD,
            null_mut(),
            (&mut val as *mut u32).cast(),
            &mut size,
        ) == 0
            && val == 0;
        Self {
            solid,
            contrast: None,
        }
    }
}
pub unsafe fn motion_enabled(l: &Layout) -> bool {
    if !l.animate || l.quiet {
        return false;
    }
    let mut enabled = 1i32;
    SystemParametersInfoW(
        SPI_GETCLIENTAREAANIMATION,
        0,
        (&mut enabled as *mut i32).cast(),
        0,
    );
    enabled != 0
}
pub unsafe fn work(r: &RECT) -> RECT {
    let mut mi: MONITORINFO = std::mem::zeroed();
    mi.cbSize = std::mem::size_of_val(&mi) as _;
    GetMonitorInfoW(MonitorFromRect(r, MONITOR_DEFAULTTONEAREST), &mut mi);
    mi.rcWork
}
fn constrain(p: [i32; 4], dock: u8) -> [i32; 4] {
    let [x, y, w, h] = p;
    let r = RECT {
        left: x,
        top: y,
        right: x.saturating_add(w),
        bottom: y.saturating_add(h),
    };
    let a = unsafe { work(&r) };
    let w = w.clamp(240, (a.right - a.left).max(240));
    let h = h.clamp(88, (a.bottom - a.top).max(88));
    [
        match dock {
            1 => a.left,
            2 => a.right - w,
            _ => x.clamp(a.left, (a.right - w).max(a.left)),
        },
        match dock {
            3 => a.top,
            4 => a.bottom - h,
            _ => y.clamp(a.top, (a.bottom - h).max(a.top)),
        },
        w,
        h,
    ]
}
unsafe fn decoration(h: HWND, l: &Layout, f: &Frame, solid: bool) -> (i32, i32, i32, u8) {
    let g = grid(h, l);
    let theme = f.theme.unwrap_or(l.theme);
    let r = g.px(crate::render::frame_radius(l, theme)) * 2;
    let alpha = match theme {
        0 => l.alpha.saturating_add(18),
        1 => l.alpha.saturating_sub(36),
        2 => l.alpha.saturating_sub(16),
        _ => l.alpha,
    };
    (g.w, g.h, r, if solid { 255 } else { alpha })
}
unsafe fn apply_shape(h: HWND, (w, hh, r, alpha): (i32, i32, i32, u8)) {
    if w < 1 || hh < 1 {
        return;
    }
    let region = CreateRoundRectRgn(0, 0, w + 1, hh + 1, r.max(1), r.max(1));
    if SetWindowRgn(h, region, 0) == 0 {
        DeleteObject(region);
    }
    SetLayeredWindowAttributes(h, 0, alpha, LWA_ALPHA);
}
impl App {
    pub unsafe fn rebuild(&mut self) {
        self.drag = None;
        self.clear_guides();
        self.g.prefs = DisplayPrefs::read();
        if !self.g.prefs.solid {
            self.g.load_wall(&self.s.layout, self.smoke);
        } else {
            self.g.wall = None;
        }
        // Preserve layered HWNDs and Direct2D targets across edits. Recreating
        // them would expose the desktop and restart the entrance transition.
        let mut previous: std::collections::HashMap<_, _> =
            self.views.drain(..).map(|v| (v.index, v)).collect();
        let l = &self.s.layout;
        let a = work(&RECT {
            left: 0,
            top: 0,
            right: 1,
            bottom: 1,
        });
        let scale = GetDpiForSystem() as f32 / 96.;
        let px = |v: i32| (v as f32 * scale) as i32;
        let gap = px(12);
        let mut x = a.left + gap;
        let mut y = a.top + gap;
        let width = px((4 * (l.icon + 2 * l.gap).max(86)).max(380));
        let height = Grid::height_for_rows(scale, l, 1);
        let mut col = 0;
        let mut page = 0;
        let mut occupied = Vec::<[i32; 4]>::new();
        for f in l.frames.iter().filter(|f| !f.hidden && !f.generated) {
            if let Some(pos) = f.pos {
                occupied.push(constrain(pos, f.dock));
            }
        }
        for (index, f) in l.frames.iter().enumerate() {
            if f.hidden || f.generated {
                continue;
            }
            let t = f.theme.unwrap_or(l.theme);
            let mut w = width;
            let mut h = if f.ordinary() || f.portal.is_some() {
                height
            } else {
                height.max(px(165))
            };
            if t == 3 && index > 0 {
                w = px(272);
                h = Grid::height_for_rows(scale, l, 2);
            }
            if f.ordinary() || f.portal.is_some() {
                let grid = Grid::new(w, h, scale, l).for_frame(f, l);
                h = h.max(grid.head + grid.row);
            }
            if f.widget.as_deref() == Some("月历") {
                h = px(276)
            }
            if t == 4 {
                w = px(48)
            }
            let folded = f.collapsed || f.rolls(l);
            let row = if folded { px(40) } else { h };
            if f.pos.is_none() {
                if t == 3
                    && index < 3
                    && a.right - a.left > px(540)
                    && a.bottom - a.top > height * 3 + gap * 3
                {
                    w = if index == 0 { px(496) + gap } else { px(248) };
                    x = a.left + gap + if index == 2 { px(248) + gap } else { 0 };
                    y = a.top + gap + if index > 0 { height + gap } else { 0 };
                }
                loop {
                    if y + row > a.bottom && y > a.top + gap {
                        x += col.max(w) + gap;
                        y = a.top + gap;
                        col = 0
                    }
                    if x + w > a.right && x > a.left + gap {
                        x = a.left + gap;
                        y = a.top + gap;
                        page += 1;
                        occupied.clear();
                        col = 0;
                    }
                    if let Some([xx, yy, ww, hh]) =
                        occupied.iter().copied().find(|&[xx, yy, ww, hh]| {
                            x < xx + ww && x + w > xx && y < yy + hh && y + row > yy
                        })
                    {
                        y = yy + hh + gap;
                        col = col.max(xx + ww - x);
                        continue;
                    }
                    break;
                }
                occupied.push([x, y, w, row]);
            }
            let bento = [x, y, w, h];
            let pos = constrain(f.pos.unwrap_or(bento), f.dock);
            if f.pos.is_none() {
                y += row + gap;
                col = col.max(w);
                if self.page != page {
                    continue;
                }
            } else if self.page != 0 {
                continue;
            }
            let [x0, y0, ww, hh] = pos;
            let retained = previous.remove(&index);
            let fresh = retained.is_none();
            let mut view = retained.unwrap_or_default();
            let caption = format!("{} · {}", NAME, f.label());
            let hwnd = if fresh {
                CreateWindowExW(
                    WS_EX_LAYERED | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW,
                    wide(FCLASS).as_ptr(),
                    wide(&caption).as_ptr(),
                    WS_POPUP | WS_CLIPCHILDREN,
                    x0,
                    y0,
                    ww,
                    hh,
                    null_mut(),
                    null_mut(),
                    instance(),
                    null(),
                )
            } else {
                view.hw
            };
            if hwnd.is_null() {
                self.failed = true;
                continue;
            }
            if !fresh {
                if view.transition.take().is_some() {
                    KillTimer(hwnd, 2);
                    view.decoration = None;
                }
                if view.frame_name != caption {
                    SetWindowTextW(hwnd, wide(&caption).as_ptr());
                    view.canvas = None;
                    view.peek = 0;
                }
            }
            let requested = f.portal.as_ref().filter(|_| f.shell_drop && !self.smoke);
            if view.drop_path.as_ref() != requested {
                if view.drop_path.take().is_some() {
                    portal::revoke(hwnd);
                }
                if let Some(path) = requested {
                    if portal::register(hwnd, path).is_ok() {
                        view.drop_path = Some(path.clone())
                    } else {
                        message("无法启用文件夹拖放。该映射仍为只读。")
                    }
                }
            }
            if view.accepts_files != f.ordinary() {
                DragAcceptFiles(hwnd, f.ordinary() as _);
            }
            let (ww, hh) = if folded {
                let g = grid(hwnd, l);
                (if t == 4 { g.px(48) } else { ww }, g.head)
            } else {
                (ww, hh)
            };
            let current = rect_of(hwnd);
            if (
                current.left,
                current.top,
                current.right - current.left,
                current.bottom - current.top,
            ) != (x0, y0, ww, hh)
            {
                SetWindowPos(
                    hwnd,
                    null_mut(),
                    x0,
                    y0,
                    ww,
                    hh,
                    SWP_NOZORDER | SWP_NOACTIVATE,
                );
                view.decoration = None;
            }
            let decor = decoration(hwnd, l, f, self.g.prefs.solid);
            if view.decoration != Some(decor) {
                apply_shape(hwnd, decor);
            }
            let restack = fresh || view.pinned != l.pin_desktop;
            view.hw = hwnd;
            view.index = index;
            view.folded = folded;
            view.pinned = l.pin_desktop;
            view.frame_name = caption;
            view.accepts_files = f.ordinary();
            view.decoration = Some(decor);
            let show = !self.hidden
                && self.idle_alpha != Some(0)
                && view.peek == 0
                && (restack || IsWindowVisible(hwnd) == 0);
            if let Some(alpha) = self.idle_alpha.filter(|a| *a > 0) {
                SetLayeredWindowAttributes(hwnd, 0, alpha.min(decor.3), LWA_ALPHA);
            }
            self.views.push(view);
            if show {
                if fresh && (!self.smoke || self.exercise) && motion_enabled(l) {
                    let r = rect_of(hwnd);
                    let mut alpha = 255;
                    GetLayeredWindowAttributes(hwnd, null_mut(), &mut alpha, null_mut());
                    self.views.last_mut().unwrap().transition = Some(appearance::Transition {
                        start: std::time::Instant::now(),
                        x: r.left,
                        y: r.top,
                        width: r.right - r.left,
                        height: r.bottom - r.top,
                        alpha,
                    });
                    SetLayeredWindowAttributes(hwnd, 0, 0, LWA_ALPHA);
                    SetTimer(hwnd, 2, 16, None);
                }
                SetWindowPos(
                    hwnd,
                    if l.pin_desktop && !self.smoke {
                        shell::anchor()
                    } else {
                        HWND_TOP
                    },
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW,
                );
            }
        }
        for (_, v) in previous {
            if v.drop_path.is_some() {
                portal::revoke(v.hw);
            }
            DestroyWindow(v.hw);
        }
        self.pages = page + 1;
        if self.page >= self.pages {
            self.page = 0;
            post(self.hub, REBUILD, 0, 0);
            return;
        }
        self.filter();
        self.sync_icons();
        self.scan_status();
    }
    fn launch(&mut self, idx: usize) {
        let Some(i) = self.items.get(idx) else { return };
        if i.portal && i.dir {
            if let Some(k) = self
                .s
                .layout
                .frames
                .iter()
                .position(|f| f.portal.is_some() && f.title == i.group)
            {
                self.navigate(k, i.path.clone());
                return;
            }
        }
        open(&i.path)
    }
    pub(super) fn navigate(&mut self, k: usize, path: PathBuf) {
        let Some(old) = self.s.layout.frames.get(k).and_then(|f| f.portal.clone()) else {
            return;
        };
        if path == old {
            return;
        }
        if !path.is_dir() {
            message("该目录已不可用。");
            return;
        }
        self.checkpoint();
        let f = &mut self.s.layout.frames[k];
        f.portal_home.get_or_insert(old);
        f.portal = Some(path);
        self.changed()
    }
    unsafe fn fold(&mut self, k: usize, folded: bool) {
        let v = &mut self.views[k];
        let h = v.hw;
        let l = &self.s.layout;
        let f = &l.frames[v.index];
        let g = grid(h, l).for_frame(f, l);
        if folded == v.folded {
            return;
        }
        v.folded = folded;
        let hnew = if folded {
            g.head
        } else {
            f.pos
                .map(|p| p[3])
                .unwrap_or(g.head + g.row * 2)
                .clamp(g.head + g.row, 4096)
        };
        let r = rect_of(h);
        let area = work(&r);
        let bottom = area.bottom;
        let w = if f.theme.unwrap_or(l.theme) == 4 {
            if folded {
                g.px(48)
            } else {
                f.pos
                    .map(|p| p[2])
                    .unwrap_or(g.px(388))
                    .clamp(g.px(252), 4096)
            }
        } else {
            g.w
        };
        SetWindowPos(
            h,
            if folded && l.pin_desktop {
                HWND_BOTTOM
            } else {
                HWND_TOP
            },
            r.left.min(area.right - w),
            r.top.min(bottom - hnew),
            w,
            hnew,
            SWP_NOACTIVATE,
        );
        let decor = decoration(h, l, f, self.g.prefs.solid);
        apply_shape(h, decor);
        self.views[k].decoration = Some(decor);
        redraw(h);
    }
    pub(super) unsafe fn render(&mut self, k: usize) {
        let v = &mut self.views[k];
        let h = v.hw;
        let mut ps = std::mem::zeroed();
        BeginPaint(h, &mut ps);
        let l = &self.s.layout;
        let gr = grid(h, l);
        if let Some(f) = l.frames.get(v.index).filter(|_| gr.w > 0 && gr.h > 0) {
            let gr = gr.for_frame(f, l);
            let items = v
                .indices
                .iter()
                .filter_map(|&n| self.items.get(n))
                .collect::<Vec<_>>();
            let body = f
                .note
                .as_deref()
                .unwrap_or("")
                .replace("**", "")
                .replace("# ", "");
            #[cfg(feature = "pro")]
            let body = if f.widget.is_some() {
                self.pro.widgets.value(v.index)
            } else if f.meter {
                self.pro.meter.clone()
            } else {
                body
            };
            if v.canvas.is_none() {
                v.canvas = self.g.surface(h, gr.w as _, gr.h as _).ok()
            }
            if let Some(canvas) = &mut v.canvas {
                if !self.g.prefs.solid && f.theme.unwrap_or(l.theme) == 2 {
                    canvas.glass(&self.g, h, l.blur);
                }
                match canvas.paint(
                    &self.g,
                    l,
                    f,
                    &gr,
                    &items,
                    v.start,
                    &v.selection.rows,
                    v.hover,
                    v.control,
                    &body,
                    self.accent,
                ) {
                    Ok(()) => {
                        self.painted += 1;
                        if self.smoke && !self.exercise && !v.folded && !canvas.has_icons() {
                            self.failed = true
                        }
                    }
                    Err(e) => {
                        v.canvas = None;
                        if e.code().0 as u32 == 0x8899000c {
                            post(h, DECORATE, 0, 0)
                        } else {
                            self.failed = true
                        }
                    }
                }
            } else {
                self.failed = true
            }
        }
        EndPaint(h, &ps);
    }
    unsafe fn drop_files(&mut self, k: usize, drop: HDROP) {
        let mut paths = vec![];
        for i in 0..DragQueryFileW(drop, u32::MAX, null_mut(), 0) {
            let mut path = vec![0; DragQueryFileW(drop, i, null_mut(), 0) as usize + 1];
            DragQueryFileW(drop, i, path.as_mut_ptr(), path.len() as _);
            paths.push(PathBuf::from(decode(&path)))
        }
        DragFinish(drop);
        let f = &self.s.layout.frames[self.views[k].index];
        if !f.ordinary() {
            message("请拖入普通分区，映射与组件只读。");
            return;
        }
        let group = f.group().to_string();
        self.checkpoint();
        for p in paths {
            if !self.s.layout.extra.contains(&p) {
                self.s.layout.extra.push(p.clone())
            }
            self.s.layout.manual.insert(p, group.clone());
        }
        self.changed()
    }
    unsafe fn end_drag(&mut self) {
        let Some((_, item, origin)) = self.drag.take() else {
            return;
        };
        ReleaseCapture();
        let pt = pointer();
        if (pt.x - origin.x).abs() + (pt.y - origin.y).abs() < 6 {
            if self.s.single_click {
                self.launch(item)
            }
            return;
        }
        let Some(k) = self.views.iter().position(|v| v.hw == WindowFromPoint(pt)) else {
            return;
        };
        let v = &self.views[k];
        let Some(f) = self.s.layout.frames.get(v.index) else {
            return;
        };
        if !f.ordinary() || self.items.get(item).is_none_or(|i| i.portal) {
            return;
        }
        let p = local(v.hw);
        let g = grid(v.hw, &self.s.layout).for_frame(f, &self.s.layout);
        let other = g
            .hit(p.x, p.y, v.start)
            .and_then(|n| v.indices.get(n))
            .copied();
        if other == Some(item) {
            return;
        }
        let group = f.group().to_string();
        self.checkpoint();
        let it = &self.items[item];
        let l = &mut self.s.layout;
        if !it.key.is_empty() {
            l.remembered.insert(it.key.clone(), group.clone());
        }
        l.manual.insert(it.path.clone(), group);
        let mut order: Vec<_> = self
            .items
            .iter()
            .filter(|i| !i.portal && i.path != it.path)
            .map(|i| i.path.clone())
            .collect();
        let j = other
            .and_then(|n| order.iter().position(|p| *p == self.items[n].path))
            .unwrap_or(order.len());
        order.insert(j, it.path.clone());
        l.order = order;
        self.changed();
    }
    pub unsafe fn frame_event(
        &mut self,
        k: usize,
        m: u32,
        w: usize,
        lparam: isize,
    ) -> Option<isize> {
        let v = &self.views[k];
        let h = v.hw;
        let idx = v.index;
        let l = &self.s.layout;
        let f = l.frames.get(idx)?;
        let g = grid(h, l).for_frame(f, l);
        let p = local(h);
        let hit = g.hit(p.x, p.y, v.start);
        let item = hit.and_then(|n| v.indices.get(n)).copied();
        let auto = f.rolls(l);
        match m {
            WM_NCHITTEST => {
                let x = lparam as i16 as i32;
                let y = (lparam >> 16) as i16 as i32;
                let r = rect_of(h);
                let edge = g.px(6);
                let left = x - r.left < edge;
                let top = y - r.top < edge;
                let right = r.right - x <= edge;
                let bottom = r.bottom - y <= edge;
                let mut zone = HTCLIENT;
                if !f.locked && !v.folded {
                    zone = match (left, right, top, bottom) {
                        (true, _, true, _) => HTTOPLEFT,
                        (_, true, true, _) => HTTOPRIGHT,
                        (true, _, _, true) => HTBOTTOMLEFT,
                        (_, true, _, true) => HTBOTTOMRIGHT,
                        (true, _, _, _) => HTLEFT,
                        (_, true, _, _) => HTRIGHT,
                        (_, _, true, _) => HTTOP,
                        (_, _, _, true) => HTBOTTOM,
                        _ => HTCLIENT,
                    };
                }
                if zone == HTCLIENT
                    && y - r.top < g.head
                    && x - r.left < g.w - 3 * g.head
                    && GetKeyState(VK_CONTROL as i32) >= 0
                    && !f.locked
                    && !v.folded
                {
                    zone = HTCAPTION
                }
                return Some(zone as _);
            }
            WM_SYSCOMMAND if w & 0xfff0 == SC_MINIMIZE as usize => {}
            WM_PAINT => self.render(k),
            WM_ERASEBKGND => return Some(1),
            WM_SIZE | DECORATE if v.transition.is_none() => {
                let decor = decoration(h, l, f, self.g.prefs.solid);
                apply_shape(h, decor);
                self.views[k].decoration = Some(decor);
                redraw(h);
            }
            WM_GETMINMAXINFO => {
                let mm = &mut *(lparam as *mut MINMAXINFO);
                mm.ptMinTrackSize = POINT {
                    x: g.px(246),
                    y: g.head + g.row,
                };
            }
            WM_DPICHANGED => {
                let r = *(lparam as *const RECT);
                SetWindowPos(
                    h,
                    null_mut(),
                    r.left,
                    r.top,
                    r.right - r.left,
                    r.bottom - r.top,
                    SWP_NOZORDER | SWP_NOACTIVATE,
                );
                post(h, DECORATE, 0, 0);
            }
            WM_MOVING if l.snap => {
                self.move_guides(h, &mut *(lparam as *mut RECT));
                return Some(1);
            }
            WM_EXITSIZEMOVE => {
                let r = rect_of(h);

                let pos = constrain([r.left, r.top, r.right - r.left, r.bottom - r.top], f.dock);
                self.clear_guides();
                self.checkpoint();
                self.s.layout.frames[idx].pos = Some(pos);
                self.save();
                SetWindowPos(
                    h,
                    if self.s.layout.pin_desktop && !self.smoke {
                        shell::anchor()
                    } else {
                        HWND_TOP
                    },
                    pos[0],
                    pos[1],
                    pos[2],
                    pos[3],
                    SWP_NOACTIVATE,
                );
                post(h, DECORATE, 0, 0);
            }
            WM_DROPFILES => self.drop_files(k, w as _),
            WM_CONTEXTMENU | WM_RBUTTONUP | WM_NCRBUTTONUP => {
                post(self.hub, MENU, idx, item.map_or(-1, |n| n as _))
            }
            WM_NCLBUTTONDBLCLK => {
                self.checkpoint();
                self.s.layout.frames[idx].collapsed = true;
                self.fold(k, true);
                self.save();
            }
            WM_LBUTTONDOWN if p.y < g.head => {
                if GetKeyState(VK_CONTROL as i32) < 0 && p.x < g.w - 3 * g.head {
                    self.edit(36, idx, None)
                } else if g.w <= g.px(60) && v.folded {
                    self.fold(k, false)
                } else if p.x >= g.w - g.head {
                    post(self.hub, MENU, idx, -1)
                } else if p.x >= g.w - 2 * g.head || v.folded {
                    let collapse = !v.folded;
                    self.checkpoint();
                    self.s.layout.frames[idx].collapsed = collapse;
                    self.fold(k, collapse);
                    self.save();
                } else if p.x >= g.w - 3 * g.head {
                    if f.note.is_some() {
                        self.edit(24, idx, None)
                    } else if let Some(p) = &f.portal {
                        if f.portal_home.as_ref().is_some_and(|root| p != root) {
                            if let Some(up) = p.parent() {
                                self.navigate(idx, up.to_owned())
                            }
                        } else {
                            open(p)
                        }
                    } else if f.widget.is_some() || f.meter {
                        post(self.hub, MENU, idx, -1)
                    } else if f.tabs.is_empty() {
                        self.edit(22, idx, None)
                    } else {
                        self.next(idx)
                    }
                }
            }
            #[cfg(feature = "pro")]
            WM_LBUTTONDOWN
                if f.widget
                    .as_ref()
                    .is_some_and(|key| self.s.disabled_plugins.contains(key)) => {}
            #[cfg(feature = "pro")]
            WM_LBUTTONDOWN
                if f.widget.as_deref() == Some("终端") && p.y >= g.head && !self.smoke =>
            {
                use std::os::windows::process::CommandExt;
                if let Some(dir) = known(0x25) {
                    if std::process::Command::new(dir.join("cmd.exe"))
                        .arg("/D")
                        .creation_flags(0x10)
                        .spawn()
                        .is_err()
                    {
                        message("无法启动 Windows 命令提示符。")
                    }
                }
            }
            #[cfg(feature = "pro")]
            WM_LBUTTONDOWN
                if matches!(f.widget.as_deref(), Some("计算器" | "图片轮播")) && p.y >= g.head =>
            {
                self.edit(42, idx, None)
            }
            #[cfg(feature = "pro")]
            WM_LBUTTONDOWN if f.note.is_some() => {
                if let Some(link) = v
                    .canvas
                    .as_ref()
                    .and_then(|c| c.note.as_ref())
                    .and_then(|n| {
                        n.link(
                            (p.x - g.px(14)) as _,
                            (p.y - g.head) as f32 + v.start as f32,
                        )
                    })
                {
                    if yes(&format!("打开链接？\n{link}")) {
                        open(link)
                    }
                }
            }
            WM_LBUTTONDOWN => {
                if f.portal.is_some() {
                    let ctrl = GetKeyState(VK_CONTROL as i32) < 0;
                    let shift = GetKeyState(VK_SHIFT as i32) < 0;
                    self.views[k]
                        .selection
                        .click(hit.filter(|_| item.is_some()), ctrl, shift);
                    redraw(h);
                    if ctrl || shift {
                        return Some(0);
                    }
                }
                if let Some(n) = item {
                    self.drag = Some((k, n, pointer()));
                    SetCapture(h);
                }
            }
            WM_LBUTTONUP => {
                if f.portal.is_some()
                    && self.drag.is_some_and(|(src, _, pt)| {
                        src == k && (pointer().x - pt.x).abs() + (pointer().y - pt.y).abs() < 6
                    })
                {
                    self.views[k].selection = Default::default();
                    self.views[k]
                        .selection
                        .click(hit.filter(|_| item.is_some()), false, false);
                    redraw(h);
                }
                self.end_drag()
            }
            WM_CAPTURECHANGED => self.drag = None,
            WM_LBUTTONDBLCLK => {
                if let Some(n) = item {
                    if !self.s.single_click
                        && (f.portal.is_none()
                            || (GetKeyState(VK_CONTROL as i32) >= 0
                                && GetKeyState(VK_SHIFT as i32) >= 0))
                    {
                        self.launch(n)
                    }
                } else if f.note.is_some() {
                    self.edit(24, idx, None)
                } else {
                    self.search()
                }
            }
            WM_MOUSEMOVE => {
                if let Some((src, n, origin)) = self.drag {
                    let pt = pointer();
                    if src == k
                        && !self.smoke
                        && (GetKeyState(VK_MENU as i32) < 0
                            || (f.portal.is_some() && WindowFromPoint(pt) != h)
                            || (GetKeyState(VK_CONTROL as i32) < 0
                                && !self.views.iter().any(|v| v.hw == WindowFromPoint(pt))))
                        && (pt.x - origin.x).abs() + (pt.y - origin.y).abs() >= 6
                    {
                        self.drag = None;
                        ReleaseCapture();
                        if let Some(i) = self.items.get(n) {
                            let paths = if i.portal && v.selection.rows.len() > 1 {
                                v.selection
                                    .rows
                                    .iter()
                                    .filter_map(|row| v.indices.get(*row))
                                    .filter_map(|&id| self.items.get(id))
                                    .filter(|it| {
                                        it.portal && it.path.parent() == f.portal.as_deref()
                                    })
                                    .map(|it| it.path.clone())
                                    .collect()
                            } else {
                                vec![i.path.clone()]
                            };
                            EXPORT.with(|e| e.replace(Some(paths)));
                        }
                        return Some(0);
                    }
                }
                let mut track = TRACKMOUSEEVENT {
                    cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as _,
                    dwFlags: TME_LEAVE,
                    hwndTrack: h,
                    dwHoverTime: 0,
                };
                TrackMouseEvent(&mut track);
                KillTimer(h, 1);
                if auto && v.folded && !f.collapsed {
                    self.fold(k, false)
                } else if v.hover != hit || v.control != g.control(p.x, p.y, v.folded) {
                    self.views[k].control = g.control(p.x, p.y, v.folded);
                    self.views[k].hover = hit;
                    redraw(h)
                }
            }
            WM_MOUSELEAVE => {
                self.views[k].hover = None;
                self.views[k].control = None;
                redraw(h);
                if auto {
                    SetTimer(h, 1, self.s.roll_delay.clamp(150, 300000), None);
                }
            }
            WM_TIMER if w == 2 => return self.animate(k),
            WM_TIMER if w == 1 => {
                if !auto {
                    KillTimer(h, 1);
                } else if WindowFromPoint(pointer()) != h && self.drag.is_none() {
                    KillTimer(h, 1);
                    self.fold(k, true)
                }
            }
            WM_MOUSEWHEEL if GetKeyState(VK_CONTROL as i32) < 0 => {
                if self.pages > 1 {
                    self.page = (self.page
                        + if (w >> 16) as i16 > 0 {
                            self.pages - 1
                        } else {
                            1
                        })
                        % self.pages;
                    post(self.hub, REBUILD, 0, 0)
                }
            }
            #[cfg(feature = "pro")]
            WM_MOUSEWHEEL if f.note.is_some() => {
                let max = v
                    .canvas
                    .as_ref()
                    .and_then(|c| c.note.as_ref())
                    .map_or(0, |n| {
                        (n.height as i32 - g.h + g.head + g.px(12)).max(0) as usize
                    });
                self.views[k].start = if (w >> 16) as i16 > 0 {
                    v.start.saturating_sub(g.px(42) as usize)
                } else {
                    (v.start + g.px(42) as usize).min(max)
                };
                redraw(h)
            }
            WM_MOUSEWHEEL => {
                let up = (w >> 16) as i16 > 0;
                let max = v.indices.len().div_ceil(g.cols).saturating_sub(g.rows) * g.cols;
                self.views[k].start = if up {
                    v.start.saturating_sub(g.cols)
                } else {
                    (v.start + g.cols).min(max)
                };
                redraw(h)
            }
            WM_CLOSE => {
                self.views[k].folded = true;
                ShowWindow(h, SW_HIDE);
            }
            _ => return None,
        }
        Some(0)
    }
    fn next(&mut self, index: usize) {
        let f = &mut self.s.layout.frames[index];
        f.active = (f.active + 1) % (f.tabs.len() + 1);
        let caption = format!("{} · {}", NAME, f.label());
        if let Some(v) = self.views.iter_mut().find(|v| v.index == index) {
            unsafe {
                SetWindowTextW(v.hw, wide(&caption).as_ptr());
            }
            v.frame_name = caption;
        }
        self.save();
        self.filter()
    }
}
