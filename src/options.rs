//! DesktopFramesPlus OptionsFormManager navigation and staged settings, hosted by Win32.
use super::*;
const PAGES: [&str; 10] = [
    "常规",
    "桌面与布局",
    "外观",
    "效果",
    "分区行为",
    "配置与规则",
    "快捷键",
    "集成与隐私",
    "备份与工具",
    "诊断",
];
pub struct Options {
    pub hw: HWND,
    font: HFONT,
    heading: HFONT,
    custom: bool,
    controls: Vec<(usize, HWND, String)>,
    page: usize,
    scale: f32,
    initial_start: bool,
}
pub fn included(s: &Settings, i: &Item) -> bool {
    i.portal
        || s.layout.manual.contains_key(&i.path)
        || s.layout.extra.contains(&i.path)
        || (s.organize && i.matched_rule && s.layout.accepts(&i.group))
}
unsafe fn text(h: HWND) -> String {
    let mut buf = vec![0; GetWindowTextLengthW(h) as usize + 1];
    GetWindowTextW(h, buf.as_mut_ptr(), buf.len() as _);
    decode(&buf)
}
pub unsafe fn keyboard(msg: &MSG) -> bool {
    let hw = APP.with(|a| {
        a.borrow()
            .as_ref()
            .and_then(|a| a.options.as_ref().map(|o| o.hw))
    });
    let Some(hw) = hw else { return false };
    if msg.hwnd != hw && IsChild(hw, msg.hwnd) == 0 {
        return false;
    }
    if msg.message == WM_KEYDOWN {
        match msg.wParam {
            70 if GetKeyState(VK_CONTROL as i32) < 0 => {
                let e = GetDlgItem(hw, 10);
                SetFocus(e);
                SendMessageW(e, 0xb1, 0, -1);
                return true;
            }
            27 => {
                post(hw, WM_CLOSE, 0, 0);
                return true;
            }
            13 if msg.hwnd == GetDlgItem(hw, 10) => {
                post(hw, WM_COMMAND, 11, 0);
                return true;
            }
            _ => {}
        }
    }
    IsDialogMessageW(hw, msg) != 0
}
impl Options {
    unsafe fn control(
        &mut self,
        page: usize,
        id: i32,
        kind: &str,
        label: &str,
        style: u32,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
    ) -> HWND {
        let px = |n: i32| (n as f32 * self.scale).round() as i32;
        let style = if self.custom && kind == "EDIT" {
            style & !WS_BORDER
        } else {
            style
        };
        let (x, y, w, h) = if self.custom && kind == "EDIT" && id != 10 {
            (x + 6, y + 4, w - 12, h - 8)
        } else {
            (x, y, w, h)
        };
        let (x, y, w, h) = if self.custom && kind == "BUTTON" && (100..110).contains(&id) {
            (12, y, 181, 40)
        } else {
            (x, y, w, h)
        };
        let grouped = self.custom
            && kind == "BUTTON"
            && ui::groups(page)
                .iter()
                .any(|&(a, b)| (a..=b).contains(&((y - 86) / 44)));
        let (x, y, w, h) = if self.custom && kind == "BUTTON" && x == 224 {
            if grouped {
                (234, y + 5, 498, h)
            } else if page == 5 && matches!(id, 32 | 39) {
                (226, y + 3, 362, 38)
            } else {
                (226, y + 3, 514, 38)
            }
        } else if self.custom && page == 5 && matches!(id, 21 | 364) {
            (593, y + 3, 147, 38)
        } else {
            (x, y, w, h)
        };
        let c = CreateWindowExW(
            0,
            wide(kind).as_ptr(),
            wide(if kind == "EDIT" { label } else { tr(label) }).as_ptr(),
            WS_CHILD
                | style
                | if page == 99 { WS_VISIBLE } else { 0 }
                | if kind != "STATIC" { WS_TABSTOP } else { 0 },
            px(x),
            px(y),
            px(w),
            px(h),
            self.hw,
            id as _,
            instance(),
            null(),
        );
        SendMessageW(
            c,
            WM_SETFONT,
            if id == 12 { self.heading } else { self.font } as _,
            1,
        );
        if self.custom && kind == "BUTTON" {
            if grouped {
                SetWindowLongPtrW(c, GWLP_USERDATA, 2);
            }
            ui::button(c, self.scale);
        }
        if page != 99 {
            self.controls.push((page, c, tr(label).into()));
        }
        c
    }
    unsafe fn choice(&mut self, page: usize, y: i32, id: i32, label: &str, selected: bool) {
        self.control(
            page,
            id,
            "BUTTON",
            label,
            BS_RADIOBUTTON as u32,
            224,
            86 + 44 * y,
            400,
            34,
        );
        self.mark(id, selected)
    }
    unsafe fn row(&mut self, page: usize, y: i32, id: i32, label: &str, on: Option<bool>) {
        let chk = on.is_some();
        let c = self.control(
            page,
            id,
            if id == 0 { "STATIC" } else { "BUTTON" },
            label,
            if chk {
                BS_AUTOCHECKBOX as _
            } else if id == 0 {
                ui::CENTER_LABEL
            } else {
                0
            },
            if id == 0 { 234 } else { 224 },
            86 + 44 * y,
            if chk || id == 0 { 500 } else { 355 },
            34,
        );
        if on == Some(true) {
            SendMessageW(c, BM_SETCHECK, 1, 0);
        }
    }
    unsafe fn check(&self, id: i32) -> bool {
        SendMessageW(GetDlgItem(self.hw, id), BM_GETCHECK, 0, 0) == 1
    }
    unsafe fn mark(&self, id: i32, on: bool) {
        SendMessageW(GetDlgItem(self.hw, id), BM_SETCHECK, on as _, 0);
    }
    unsafe fn page(&mut self, page: usize) {
        let old = std::mem::replace(&mut self.page, page);
        let key = wide("rf.match");
        let mut changes = Vec::new();
        for &(p, c, _) in &self.controls {
            if !RemovePropW(c, key.as_ptr()).is_null() {
                redraw(c)
            }
            let visible = GetWindowLongPtrW(c, GWL_STYLE) as u32 & WS_VISIBLE != 0;
            if visible != (p == page) {
                changes.push((c, p == page));
            }
        }
        if old != page || !changes.is_empty() {
            SetWindowLongPtrW(self.hw, GWLP_USERDATA, page as _);
            // Swap the two sets of controls without exposing an empty page.
            let mut batch = BeginDeferWindowPos(changes.len() as _);
            for &(c, show) in &changes {
                if batch.is_null() {
                    break;
                }
                let flags = SWP_NOMOVE
                    | SWP_NOSIZE
                    | SWP_NOACTIVATE
                    | SWP_NOZORDER
                    | SWP_NOREDRAW
                    | if show { SWP_SHOWWINDOW } else { SWP_HIDEWINDOW };
                batch = DeferWindowPos(batch, c, null_mut(), 0, 0, 0, 0, flags);
            }
            if batch.is_null() || EndDeferWindowPos(batch) == 0 {
                for &(c, show) in &changes {
                    ShowWindow(c, if show { SW_SHOWNOACTIVATE } else { SW_HIDE });
                }
            }
            for n in [old, page] {
                let button = GetDlgItem(self.hw, 100 + n as i32);
                SetWindowLongPtrW(button, GWLP_USERDATA, (n == page) as _);
                redraw(button);
            }
            let px = |v: i32| (v as f32 * self.scale).round() as i32;
            let body = RECT {
                left: px(208),
                top: px(80),
                right: px(759),
                bottom: px(490),
            };
            RedrawWindow(
                self.hw,
                &body,
                null_mut(),
                RDW_INVALIDATE | RDW_ERASE | RDW_ALLCHILDREN,
            );
        }
        let heading = GetDlgItem(self.hw, 12);
        if text(heading) != tr(PAGES[page]) {
            SetWindowTextW(heading, wide(tr(PAGES[page])).as_ptr());
        }
    }
    unsafe fn find(&mut self, next: bool) {
        let q = text(GetDlgItem(self.hw, 10)).trim().to_lowercase();
        if q.is_empty() {
            self.page(0);
            return;
        }
        let matches: Vec<_> = self
            .controls
            .iter()
            .filter(|(_, _, label)| label.to_lowercase().contains(&q))
            .map(|(p, c, _)| (*p, *c))
            .collect();
        if !matches.is_empty() {
            let pos = if next {
                matches
                    .iter()
                    .position(|(_, c)| !GetPropW(*c, wide("rf.match").as_ptr()).is_null())
                    .map_or(0, |n| (n + 1) % matches.len())
            } else {
                0
            };
            let (p, c) = matches[pos];
            self.page(p);
            SetPropW(c, wide("rf.match").as_ptr(), 1usize as _);
            redraw(c);
            SetWindowTextW(
                GetDlgItem(self.hw, 12),
                wide(format!("{}  {}/{}", tr(PAGES[p]), pos + 1, matches.len())).as_ptr(),
            );
            return;
        }
        if let Some(p) = PAGES
            .iter()
            .position(|name| tr(name).to_lowercase().contains(&q))
        {
            self.page(p);
            return;
        }
        self.page(self.page);
        SetWindowTextW(GetDlgItem(self.hw, 12), wide(tr("没有匹配的选项")).as_ptr());
    }
}
impl App {
    pub fn sync_icons(&mut self) {
        if self.smoke {
            return;
        }
        let hide = self.views.iter().all(|v| v.peek == 0)
            && self.scanned
            && !self.hidden
            && self.s.hide_icons
            && self
                .views
                .iter()
                .any(|v| !v.indices.is_empty() && !v.hw.is_null());
        if let Err(e) = unsafe { shell::icons(hide) } {
            if hide {
                self.s.hide_icons = false;
            }
            message(&format!(
                "无法切换 Windows 桌面图标。请检查资源管理器。\n{e}"
            ))
        }
        unsafe {
            self.update_restore_dot(hide && self.s.hide_icons);
        }
    }
    pub unsafe fn register_keys(&self) {
        if self.smoke {
            return;
        }
        for i in 1..=3 {
            UnregisterHotKey(self.hub, i);
        }
        if self.s.hotkeys {
            for (i, binding) in self.s.bindings.iter().enumerate() {
                if let Some((mods, key)) = shortcut_key(binding) {
                    if RegisterHotKey(self.hub, i as i32 + 1, mods, key) == 0 {
                        message(&format!("{binding} 已被占用，请在「选项 → 快捷键」更改。"));
                    }
                }
            }
        }
    }
    pub unsafe fn organize_desktop(&mut self, on: bool) {
        self.checkpoint();
        self.set_organizing(on)
    }
    pub unsafe fn set_organizing(&mut self, on: bool) {
        self.s.setup_done = true;
        self.s.organize = on;
        self.s.hide_icons = false;
        if !on {
            self.s.auto_move = false;
        }
        if on {
            self.hidden = false;
            self.query.clear();
            self.s.watch = true;
        }
        self.changed();
        self.sync_icons();
        self.scan_status();
        if let Some(o) = &self.options {
            o.mark(201, self.s.watch);
            o.mark(202, on);
        }
    }
    pub unsafe fn refresh_panels(&self) {
        if let Some(o) = &self.options {
            if o.custom {
                ui::refresh(o.hw);
            }
        }
        if let Some(e) = &self.editor {
            ui::refresh(e.hw);
        }
    }
    pub unsafe fn close_options(&mut self) {
        if let Some(o) = self.options.take() {
            DestroyWindow(o.hw);
            DeleteObject(o.font);
            DeleteObject(o.heading);
            ui::theme(self.s.interface_mode);
            self.refresh_panels();
        }
    }
    pub unsafe fn scan_status(&self) {
        if let Some(o) = &self.options {
            SetWindowTextW(
                GetDlgItem(o.hw, 364),
                wide(tr(if self.s.auto_move {
                    "停止自动移动"
                } else {
                    "启用自动移动"
                }))
                .as_ptr(),
            );
            let n = self.items.iter().filter(|i| !i.portal).count();
            let status = if self.smoke {
                format!("示例数据    ·    {n} 个项目    ·    未访问实际桌面")
            } else if !self.scanned {
                "正在扫描桌面…".into()
            } else {
                format!(
                    "扫描到 {n} 项    ·    {} 个分区    ·    {}",
                    self.s
                        .layout
                        .frames
                        .iter()
                        .filter(|f| !f.hidden && !f.generated)
                        .count(),
                    if self.s.organize {
                        "自动整理已启用"
                    } else {
                        "手动管理"
                    }
                )
            };
            SetWindowTextW(GetDlgItem(o.hw, 13), wide(status).as_ptr());
        }
    }
    pub unsafe fn show_options(&mut self) {
        if let Some(o) = &self.options {
            ShowWindow(o.hw, SW_RESTORE);
            SetForegroundWindow(o.hw);
            return;
        }
        let r = desktop::work(&rect_of(self.hub));
        let scale = (GetDpiForSystem() as f32 / 96.)
            .min((r.right - r.left) as f32 / 790.)
            .min((r.bottom - r.top - 44) as f32 / 580.);
        let px = |v: i32| (v as f32 * scale).round() as i32;
        let mut bounds = RECT {
            left: 0,
            top: 0,
            right: px(762),
            bottom: px(566),
        };
        let style = WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_CLIPCHILDREN;
        AdjustWindowRectEx(&mut bounds, style, 0, WS_EX_APPWINDOW);
        let w = bounds.right - bounds.left;
        let h = bounds.bottom - bounds.top;
        let hw = CreateWindowExW(
            WS_EX_APPWINDOW | WS_EX_COMPOSITED,
            wide(ECLASS).as_ptr(),
            wide(format!("{}   ·   {}", tools::name(), tr("选项"))).as_ptr(),
            style,
            (r.left + r.right - w) / 2,
            (r.top + r.bottom - h) / 2,
            w,
            h,
            null_mut(),
            null_mut(),
            instance(),
            null(),
        );
        if hw.is_null() {
            message("选项窗口创建失败");
            return;
        }
        ui::theme(self.s.interface_mode);
        ui::attach(hw, ui::OPTIONS, scale, self.g.prefs.contrast.is_none());
        let font = CreateFontW(
            -px(14),
            0,
            0,
            0,
            400,
            0,
            0,
            0,
            1,
            0,
            0,
            5,
            0,
            wide("Microsoft YaHei UI").as_ptr(),
        );
        let mut o = Options {
            hw,
            font,
            heading: CreateFontW(
                -px(21),
                0,
                0,
                0,
                600,
                0,
                0,
                0,
                1,
                0,
                0,
                5,
                0,
                wide("Microsoft YaHei UI").as_ptr(),
            ),
            custom: self.g.prefs.contrast.is_none(),
            scale,
            controls: vec![],
            page: 0,
            initial_start: !self.smoke && actions::startup(None),
        };
        let search = o.control(
            99,
            10,
            "EDIT",
            "",
            WS_BORDER | ES_AUTOHSCROLL as u32,
            43,
            23,
            139,
            22,
        );
        if o.custom {
            ui::search_field(search);
        } else {
            SendMessageW(search, 5377, 1, wide(tr("查找选项")).as_ptr() as _);
        }
        o.control(99, 11, "BUTTON", "查找", 0, 18, 21, 25, 26);
        for (n, label) in PAGES.iter().enumerate() {
            o.control(
                99,
                100 + n as i32,
                "BUTTON",
                label,
                BS_FLAT as u32,
                18,
                61 + n as i32 * 43,
                183,
                39,
            );
        }
        o.control(99, 12, "STATIC", "", ui::CENTER_LABEL, 232, 15, 254, 35);
        o.control(99, 13, "STATIC", "", ui::CENTER_LABEL, 232, 51, 507, 25);
        o.control(99, 14, "STATIC", "Ctrl + F   查找选项", 0, 24, 521, 167, 26);
        for (i, title) in ["跟随系统", "浅色", "深色"].iter().enumerate() {
            o.control(
                99,
                1200 + i as i32,
                "BUTTON",
                title,
                BS_RADIOBUTTON as _,
                493 + 82 * i as i32,
                15,
                82,
                35,
            );
            o.mark(1200 + i as i32, self.s.interface_mode as usize == i);
        }
        for (i, (id, title)) in [(3, "应用"), (1, "保存"), (2, "取消")].iter().enumerate() {
            o.control(
                99,
                *id,
                "BUTTON",
                title,
                0,
                407 + 113 * i as i32,
                514,
                104,
                36,
            );
        }

        let s = &self.s;
        let l = &s.layout;
        o.row(0, 0, 200, "登录 Windows 时启动", Some(o.initial_start));
        o.row(0, 1, 201, "监听桌面与映射文件夹的变化", Some(s.watch));
        o.row(0, 2, 202, "按规则自动整理到已有分区", Some(s.organize));
        o.row(0, 3, 0, "按规则添加引用，保留桌面图标和文件位置。", None);
        o.row(0, 4, 20, "1   新建数据分区…", None);
        o.row(0, 5, 397, "2   设置匹配规则与目标分区…", None);
        o.row(0, 6, 360, "按规则整理到已有分区", None);
        o.row(0, 7, 362, "停止规则整理，保留手动项目", None);
        o.row(0, 8, 25, "新建映射分区…", None);
        o.row(1, 0, 204, "固定在桌面层", Some(l.pin_desktop));
        o.row(1, 1, 205, "分区自动吸附", Some(l.snap));
        o.row(1, 2, 206, "拖动时显示对齐辅助线", Some(l.guides));
        o.row(1, 3, 308, "重排分区到主屏幕", None);
        o.row(1, 4, 309, "显示全部隐藏分区", None);
        o.row(1, 5, 371, "保存命名布局快照…", None);
        o.row(1, 6, 372, "恢复布局快照…", None);
        o.row(
            1,
            8,
            216,
            "在桌面按 Ctrl + Shift 拖动绘制分区",
            Some(s.draw_frames),
        );
        o.row(
            1,
            7,
            217,
            "隐藏桌面图标时，在桌面右下角显示恢复圆点",
            Some(s.show_dot),
        );
        for (i, n) in THEMES.iter().enumerate() {
            o.choice(2, i as i32, 1000 + i as i32, n, l.theme == i);
        }
        o.row(2, 5, 207, "显示图标名称", Some(l.captions));
        o.row(2, 6, 208, "图标卡片背景", Some(l.tile));
        o.row(2, 7, 27, "透明度、图标大小、间距、圆角和字体…", None);
        o.row(2, 8, 34, "导入主题…", None);
        o.row(3, 0, 209, "低功耗模式（关闭过渡和折射）", Some(l.quiet));
        for (i, t) in ["关闭动画", "淡入", "滑入", "缩放", "回弹"]
            .iter()
            .enumerate()
        {
            o.choice(
                3,
                i as i32 + 1,
                1100 + i as i32,
                t,
                i == if l.animate {
                    l.motion.max(1) as usize
                } else {
                    0
                },
            );
        }
        o.row(3, 6, 33, "玻璃折射强度…", None);
        o.row(3, 7, 356, "导出当前主题", None);
        o.row(4, 0, 210, "单击打开项目", Some(s.single_click));
        o.row(4, 1, 211, "鼠标离开后自动折叠", Some(l.auto_hide));
        for (i, (id, label, value)) in [
            (212, "折叠延迟（150–300000 毫秒）", s.roll_delay),
            (230, "空闲后淡化（0–300 秒，0 关闭）", s.fade_after),
            (231, "淡化后不透明度（1–100%）", s.fade_percent),
            (232, "空闲后隐藏分区（0–300 秒，0 关闭）", s.hide_after),
        ]
        .into_iter()
        .enumerate()
        {
            let y = 178 + 44 * i as i32;
            o.control(4, 0, "STATIC", label, ui::CENTER_LABEL, 234, y, 380, 34);
            o.control(
                4,
                id,
                "EDIT",
                &value.to_string(),
                WS_BORDER | ES_NUMBER as u32,
                622,
                y,
                110,
                32,
            );
        }
        o.row(4, 6, 233, "隐藏分区滚动条", Some(l.hide_scrollbars));
        o.row(
            4,
            7,
            234,
            "新建映射默认使用详细列表",
            Some(s.portal_details),
        );
        o.row(
            4,
            8,
            235,
            "映射分区显示文件夹水印",
            Some(l.portal_watermark),
        );
        o.row(5, 0, 39, "桌面整理规则与分类预览…", None);
        o.row(5, 1, 32, "设置各分类的实际移动目录…", None);
        o.row(5, 2, 311, "撤销上一次实际移动…", None);
        o.row(5, 3, 38, "导入 DesktopFramesPlus 整理规则…", None);
        o.row(5, 4, 31, "预览并移动已有文件和文件夹…", None);
        o.control(
            5,
            364,
            "BUTTON",
            if s.auto_move {
                "停止自动移动"
            } else {
                "启用自动移动"
            },
            0,
            593,
            130,
            144,
            34,
        );
        o.control(5, 21, "BUTTON", "批量编辑规则…", 0, 593, 86, 144, 34);
        if cfg!(feature = "pro") {
            o.row(5, 5, 30, "保存工作空间…", None);
            o.row(5, 6, 37, "前台程序切换规则…", None);
            o.row(5, 7, 213, "扫描开始菜单程序", Some(s.programs));
            o.row(5, 8, 214, "从壁纸取色", Some(l.wallpaper));
        }
        o.row(6, 0, 215, "启用全局快捷键", Some(s.hotkeys));
        for (i, name) in ["显示或隐藏桌面分区", "搜索项目", "打开选项"]
            .iter()
            .enumerate()
        {
            let y = 130 + i as i32 * 48;
            o.control(6, 0, "STATIC", name, 0, 224, y + 4, 184, 28);
            o.control(
                6,
                220 + i as i32,
                "EDIT",
                &s.bindings[i],
                WS_BORDER | ES_AUTOHSCROLL as u32,
                418,
                y,
                230,
                32,
            );
        }
        o.row(6, 5, 0, "组合键需包含 Ctrl 或 Alt，可搭配 Shift。", None);
        o.row(
            6,
            6,
            0,
            "支持字母、数字或 F1 至 F24（系统保留 F12）。",
            None,
        );
        o.row(6, 7, 0, "Ctrl + F     在此窗口中查找选项", None);
        o.row(
            7,
            0,
            0,
            "分类规则、路径和布局保存在本机，未启用使用统计。",
            None,
        );
        o.row(7, 1, 318, "查看本地配置目录", None);
        if cfg!(feature = "pro") {
            o.row(7, 2, 316, "打开规则插件目录", None);
        }
        o.row(
            7,
            3,
            219,
            "English UI · 重启后生效 / Restart required",
            Some(s.english),
        );
        o.row(8, 6, 388, "检查失效的外部引用…", None);
        o.row(8, 0, 319, "备份当前配置", None);
        o.row(8, 1, 320, "从备份恢复配置…", None);
        o.row(8, 2, 35, "导入 DesktopFramesPlus 分区…", None);
        o.row(8, 3, 322, "撤销上一次布局更改", None);
        o.row(8, 4, 318, "打开备份与配置目录", None);
        o.row(8, 5, 0, "备份包含布局和规则，不包含桌面文件。", None);
        o.row(
            9,
            0,
            0,
            &format!("{NAME}  {}", env!("CARGO_PKG_VERSION")),
            None,
        );
        o.row(9, 1, 7, "重新扫描桌面", None);
        o.row(9, 2, 363, "检查 Explorer、显示器与扫描路径", None);
        o.row(9, 3, 321, "关于 RustFrames", None);
        o.row(
            9,
            4,
            218,
            "记录本地诊断日志（仅事件和数量）",
            Some(s.diagnostics),
        );
        o.row(9, 5, 382, "查看诊断日志", None);
        o.row(9, 6, 383, "检查更新（连接 GitHub）", None);

        o.page(0);
        self.options = Some(o);
        self.scan_status();
        // STARTF_USESHOWWINDOW can override the first ShowWindow request.
        ShowWindow(hw, SW_SHOW);
        if IsWindowVisible(hw) == 0 || IsIconic(hw) != 0 {
            ShowWindow(hw, SW_RESTORE);
        }
        SetForegroundWindow(hw);
    }
    unsafe fn apply_options(&mut self) -> bool {
        let Some(o) = &self.options else { return false };
        let Ok(delay) = text(GetDlgItem(o.hw, 212))
            .parse::<u32>()
            .map_err(|_| ())
            .and_then(|n| {
                if (150..=300000).contains(&n) {
                    Ok(n)
                } else {
                    Err(())
                }
            })
        else {
            message("折叠延迟应为 150 至 300000 毫秒。");
            return false;
        };
        let mut next = self.s.clone();
        next.setup_done = true;
        if let Some(n) = (0..=2).find(|n| o.check(1200 + n)) {
            next.interface_mode = n as u8;
        }
        next.roll_delay = delay;
        let number = |id| text(GetDlgItem(o.hw, id)).trim().parse::<u32>().ok();
        let (Some(fade @ 0..=300), Some(percent @ 1..=100), Some(hide @ 0..=300)) =
            (number(230), number(231), number(232))
        else {
            message("空闲延迟应为 0 至 300 秒，不透明度应为 1 至 100%。");
            return false;
        };
        next.fade_after = fade;
        next.fade_percent = percent;
        next.hide_after = hide;
        next.layout.hide_scrollbars = o.check(233);
        next.portal_details = o.check(234);
        next.layout.portal_watermark = o.check(235);
        next.english = o.check(219);
        next.diagnostics = o.check(218);
        next.watch = o.check(201);
        if !next.watch {
            next.auto_move = false;
        }
        next.organize = o.check(202);
        if next.organize
            && !self.s.organize
            && !effective_rules(&next, &next.rules)
                .iter()
                .any(|(_, g)| next.layout.accepts(g))
        {
            message("请先新建数据分区，再为它设置匹配规则。");
            return false;
        }
        if !next.organize && self.s.organize {
            next.auto_move = false;
        }
        next.hide_icons = false;
        next.single_click = o.check(210);
        next.show_dot = o.check(217);
        next.hotkeys = o.check(215);
        let mut assigned = std::collections::HashSet::new();
        for (i, binding) in next.bindings.iter_mut().enumerate() {
            *binding = text(GetDlgItem(o.hw, 220 + i as i32)).trim().to_string();
            if !shortcut_key(binding).is_some_and(|k| assigned.insert(k)) {
                message("快捷键不能重复，请使用 Ctrl+Alt+F 等有效组合。");
                return false;
            }
        }
        next.draw_frames = o.check(216);
        if cfg!(feature = "pro") {
            next.programs = o.check(213);
            next.layout.wallpaper = o.check(214);
        }
        next.layout.pin_desktop = o.check(204);
        next.layout.snap = o.check(205);
        next.layout.guides = o.check(206);
        next.layout.captions = o.check(207);
        next.layout.tile = o.check(208);
        next.layout.quiet = o.check(209);
        next.layout.auto_hide = o.check(211);
        if let Some(theme) = (0..5).find(|i| o.check(1000 + i)) {
            if next.layout.theme != theme as usize {
                next.layout.theme = theme as usize;
                for f in &mut next.layout.frames {
                    f.theme = None;
                    f.tint = None;
                }
            }
        }
        if let Some(motion) = (0..5).find(|i| o.check(1100 + i)) {
            next.layout.animate = motion != 0;
            next.layout.motion = motion as u8;
        }
        let start = o.check(200);
        if !self.smoke && start != o.initial_start {
            actions::startup(Some(start));
            if actions::startup(None) != start {
                message("无法更新 Windows 登录启动项。");
                return false;
            }
            self.options.as_mut().unwrap().initial_start = start;
        }
        if next.organize && !self.s.organize {
            self.hidden = false;
            self.query.clear();
        }
        let keys = next.hotkeys != self.s.hotkeys || next.bindings != self.s.bindings;
        self.checkpoint();
        self.s = next;

        if keys {
            self.register_keys();
        }
        self.changed();
        self.scan_status();
        true
    }
    pub unsafe fn options_event(&mut self, m: u32, w: usize) -> Option<isize> {
        match m {
            WM_CLOSE => self.close_options(),
            WM_COMMAND => {
                let id = w & 65535;
                let o = self.options.as_mut()?;
                match id {
                    10 if w >> 16 == EN_CHANGE as usize => o.find(false),
                    11 => {
                        SetFocus(GetDlgItem(o.hw, 10));
                        o.find(true)
                    }
                    1200..=1202 => {
                        for n in 1200..=1202 {
                            o.mark(n, n == id as i32);
                        }
                        ui::theme((id - 1200) as _);
                        self.refresh_panels();
                    }
                    1000..=1004 | 1100..=1104 => {
                        let base = if id < 1100 { 1000 } else { 1100 };
                        for n in base..base + 5 {
                            o.mark(n, n == id as i32);
                        }
                    }
                    100..=109 => o.page(id - 100),
                    1 | 3 => {
                        if self.apply_options() && id == 1 {
                            self.close_options();
                        }
                    }
                    2 => self.close_options(),
                    202 => {
                        let on = o.check(202);

                        if on {
                            o.mark(201, true)
                        }
                    }
                    397 => self.command(39, usize::MAX, None, &[]),
                    360 | 362 => self.command(id, usize::MAX, None, &[]),
                    371 => self.edit(41, usize::MAX, None),
                    372 => self.restore_snapshot(),
                    388 if !self.smoke => {
                        let missing = self
                            .s
                            .layout
                            .extra
                            .iter()
                            .filter(|p| matches!(p.try_exists(), Ok(false)))
                            .cloned()
                            .collect::<std::collections::HashSet<_>>();
                        if missing.is_empty() {
                            message("没有发现已失效的外部引用。")
                        } else if yes(&format!(
                            "发现 {} 个不存在的路径。仅移除这些引用？可撤销布局更改。\n{}",
                            missing.len(),
                            missing
                                .iter()
                                .take(8)
                                .map(|p| p.display().to_string())
                                .collect::<Vec<_>>()
                                .join("\n")
                        )) {
                            self.checkpoint();
                            self.s.layout.extra.retain(|p| !missing.contains(p));
                            self.s.layout.manual.retain(|p, _| !missing.contains(p));
                            self.s.layout.aliases.retain(|p, _| !missing.contains(p));
                            self.s.layout.order.retain(|p| !missing.contains(p));
                            self.changed()
                        }
                    }
                    382 => {
                        let p = home().join("diagnostics.log");
                        if p.is_file() {
                            open(p)
                        } else {
                            message("尚无日志。开启记录并保存后，重新扫描桌面即可生成。")
                        }
                    }
                    383 if !self.smoke => tools::check(),
                    363 => message(&format!(
                        "Explorer 连接{}\n显示器布局 {}\n扫描目录\n{}",
                        if shell::desktop_view().is_ok() {
                            "正常"
                        } else {
                            "失败"
                        },
                        shell::topology(),
                        roots(&self.s)
                            .iter()
                            .map(|p| p.display().to_string())
                            .collect::<Vec<_>>()
                            .join("\n")
                    )),
                    7
                    | 20
                    | 21
                    | 25
                    | 27
                    | 30
                    | 31..=35
                    | 37..=39
                    | 308
                    | 309
                    | 311
                    | 316
                    | 318..=322
                    | 356
                    | 364 => {
                        let cmd = id;
                        self.command(cmd, usize::MAX, None, &[]);
                        self.scan_status();
                        if let Some(o) = &self.options {
                            if cmd == 364 {
                                o.mark(201, self.s.watch);
                            }
                        }
                        if matches!(cmd, 320 | 322) {
                            self.close_options();
                        }
                    }
                    _ => {}
                }
            }
            _ => return None,
        }
        Some(0)
    }
}
impl App {
    pub unsafe fn exercise_options(&mut self) -> bool {
        self.s = Settings::default();
        self.scanned = true;
        self.rebuild();
        if !self.views.is_empty() {
            return false;
        }
        self.show_options();
        let Some(o) = self.options.as_mut() else {
            return false;
        };
        let hw = o.hw;
        for page in (0..PAGES.len()).chain((0..PAGES.len()).rev()) {
            o.page(page);
            o.page(page);
            if o.controls
                .iter()
                .any(|(p, h, _)| (*p == page) != (IsWindowVisible(*h) != 0))
            {
                return false;
            }
            if !o
                .controls
                .iter()
                .any(|(n, h, _)| *n == page && IsWindowVisible(*h) != 0)
            {
                return false;
            }
        }
        SetWindowTextW(GetDlgItem(hw, 10), wide("快捷键").as_ptr());
        o.find(false);
        if o.page != 6 || GetPropW(GetDlgItem(hw, 215), wide("rf.match").as_ptr()).is_null() {
            return false;
        }
        o.mark(219, true);
        o.mark(218, true);
        o.mark(210, true);
        self.options_event(WM_COMMAND, 1202);
        self.options_event(WM_COMMAND, 1003);
        self.options_event(WM_COMMAND, 2);
        if self.s.english
            || self.s.diagnostics
            || self.s.interface_mode != 0
            || self.s.single_click
            || self.options.is_some()
            || self.s.layout.theme != 1
        {
            return false;
        }
        self.show_options();
        let o = self.options.as_ref().unwrap();
        o.mark(210, true);
        o.mark(233, true);
        o.mark(234, true);
        o.mark(235, true);
        SetWindowTextW(GetDlgItem(o.hw, 230), wide("25").as_ptr());
        self.options_event(WM_COMMAND, 1201);
        self.options_event(WM_COMMAND, 1000);
        self.options_event(WM_COMMAND, 3);
        if !self.s.single_click
            || !self.s.layout.hide_scrollbars
            || !self.s.portal_details
            || !self.s.layout.portal_watermark
            || self.s.fade_after != 25
            || self.options.is_none()
            || self.s.layout.theme != 0
            || self.s.interface_mode != 1
        {
            return false;
        }
        self.s.layout.ensure("自建分区");
        self.s.rules = "name:示例 => 自建分区".into();
        self.items[0].group = "自建分区".into();
        self.items[0].matched_rule = true;
        self.options_event(WM_COMMAND, 360);
        self.rebuild();
        let good = !self.s.hide_icons
            && self.s.organize
            && self.views.len() == 1
            && self.views[0].indices == vec![0];
        self.options_event(WM_COMMAND, 362);
        self.rebuild();
        self.options_event(WM_COMMAND, 1);
        good && self.views.len() == 1
            && self.views[0].indices.is_empty()
            && !self.s.hide_icons
            && !self.s.organize
            && self.options.is_none()
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn opt_in_groups_and_restore() {
        let mut s = Settings::default();
        s.organize = true;
        let mut i = Item {
            path: "work".into(),
            group: "文件夹".into(),
            matched_rule: true,
            ..Default::default()
        };
        assert!(!included(&s, &i));
        assert!(s.layout.frames.is_empty());
        s.layout.ensure("工作");
        assert!(!included(&s, &i));
        s.layout.frames[0].tabs.push("文件夹".into());
        assert!(included(&s, &i));
        s.layout.frames[0].generated = true;
        assert!(!included(&s, &i));
        s.layout.frames[0].generated = false;
        i.matched_rule = false;
        assert!(!included(&s, &i));
        s.organize = false;
        i.matched_rule = true;
        assert!(!included(&s, &i));
        s.layout.manual.insert(i.path.clone(), "文件夹".into());
        assert!(included(&s, &i));
    }
}

// Ctrl/Alt, optional Shift and a single letter, digit or function key.
pub fn shortcut_key(input: &str) -> Option<(u32, u32)> {
    let upper = input.to_ascii_uppercase();
    let mut pieces = upper.split('+').map(str::trim);
    let key = pieces.next_back()?;
    let mut modifiers = 0;
    for word in pieces {
        let v = match word {
            "CTRL" => MOD_CONTROL,
            "ALT" => MOD_ALT,
            "SHIFT" => MOD_SHIFT,
            _ => return None,
        };
        if modifiers & v != 0 {
            return None;
        }
        modifiers |= v;
    }
    if modifiers & (MOD_CONTROL | MOD_ALT) == 0 {
        return None;
    }
    let code = if key.len() == 1 && key.as_bytes()[0].is_ascii_alphanumeric() {
        key.as_bytes()[0] as u32
    } else {
        let n = key.strip_prefix('F')?.parse::<u32>().ok()?;
        if !(1..=24).contains(&n) || n == 12 {
            return None;
        }
        VK_F1 as u32 + n - 1
    };
    Some((modifiers | MOD_NOREPEAT, code))
}
#[test]
fn keyboard_choices() {
    assert_eq!(
        shortcut_key("ctrl+Alt + F"),
        Some((MOD_CONTROL | MOD_ALT | MOD_NOREPEAT, 70))
    );
    assert_eq!(
        shortcut_key("Shift+Ctrl+F3"),
        Some((MOD_CONTROL | MOD_SHIFT | MOD_NOREPEAT, VK_F3 as u32))
    );
    for bad in ["A", "Shift+A", "Alt+Alt+Q", "CTRL+F12", "Ctrl+F25"] {
        assert!(shortcut_key(bad).is_none());
    }
}
impl App {
    unsafe fn restore_snapshot(&mut self) {
        if self.s.snapshots.is_empty() {
            message("尚未保存布局快照。");
            return;
        }
        let menu = CreatePopupMenu();
        for (i, k) in self.s.snapshots.keys().enumerate() {
            actions::add(menu, i + 1, &k.replace('&', "&&"), false);
        }
        let p = pointer();
        let id = ui::popup(
            menu,
            TPM_RETURNCMD | TPM_RIGHTBUTTON,
            p.x,
            p.y,
            0,
            self.options.as_ref().unwrap().hw,
            null(),
        );
        DestroyMenu(menu);
        if id <= 0 {
            return;
        }
        let Some((layout, organized)) = self.s.snapshots.values().nth(id as usize - 1).cloned()
        else {
            return;
        };
        if !yes("恢复此快照的布局？窗口内未应用的选项会被放弃。不会移动磁盘文件。")
        {
            return;
        }
        self.checkpoint();
        self.s.layout = layout;
        self.s.organize = organized;
        self.s.hide_icons = false;
        self.s.auto_move = false;
        self.close_options();
        self.changed();
    }
}
