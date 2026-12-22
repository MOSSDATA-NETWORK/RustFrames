use super::*;
use windows_sys::Win32::System::Registry::*;
pub(super) unsafe fn add(m: HMENU, id: usize, label: &str, on: bool) {
    AppendMenuW(
        m,
        MF_STRING | if on { MF_CHECKED } else { 0 },
        id,
        wide((if id < 1000 { tr(label) } else { label }).replace('&', "&&")).as_ptr(),
    );
}
pub(super) unsafe fn sub(m: HMENU, label: &str) -> HMENU {
    let h = CreatePopupMenu();
    AppendMenuW(m, MF_POPUP, h as _, wide(tr(label)).as_ptr());
    h
}
unsafe fn sep(m: HMENU) {
    AppendMenuW(m, MF_SEPARATOR, 0, null());
}
pub(super) fn startup(enable: Option<bool>) -> bool {
    unsafe {
        let mut k = null_mut();
        let key = wide(r"Software\Microsoft\Windows\CurrentVersion\Run");
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            key.as_ptr(),
            0,
            KEY_QUERY_VALUE | KEY_SET_VALUE,
            &mut k,
        ) != 0
        {
            return false;
        }
        let found = RegQueryValueExW(
            k,
            title().as_ptr(),
            null_mut(),
            null_mut(),
            null_mut(),
            null_mut(),
        ) == 0;
        if let Some(b) = enable {
            let val = wide(format!(
                "\"{}\"{}",
                std::env::current_exe().unwrap().display(),
                if tools::instance_name().is_empty() {
                    String::new()
                } else {
                    format!(" --instance {}", tools::instance_name())
                }
            ));
            let code = if b {
                RegSetValueExW(
                    k,
                    title().as_ptr(),
                    0,
                    REG_SZ,
                    val.as_ptr() as _,
                    (val.len() * 2) as _,
                )
            } else {
                RegDeleteValueW(k, title().as_ptr())
            };
            if code != 0 {
                message("无法更新开机启动设置。")
            }
        }
        RegCloseKey(k);
        found
    }
}
impl App {
    pub unsafe fn menu(&mut self, idx: usize, item: Option<usize>) {
        if let Some(e) = &self.editor {
            SetForegroundWindow(e.hw);
            return;
        }
        let main = CreatePopupMenu();
        let l = &self.s.layout;
        let f = l.frames.get(idx);
        if let Some(i) = item.and_then(|i| self.items.get(i)) {
            add(main, 1, &format!("{}  {}", tr("打开"), i.title), false);
            add(main, 2, "打开所在目录", false);
            let item_actions = sub(main, "项目操作");
            add(item_actions, 385, "复制项目", false);
            add(item_actions, 387, "属性与快捷方式编辑…", false);
            if i.portal {
                add(item_actions, 381, "移到回收站…", false);
            }
            if !i.portal {
                let sort = sub(main, "归类并记住");
                for (j, fr) in l
                    .frames
                    .iter()
                    .enumerate()
                    .take(1000)
                    .filter(|(_, a)| a.ordinary() && !a.generated)
                {
                    add(sort, 1000 + j, &fr.title, i.group == fr.title)
                }
                add(sort, 3, "恢复自动判断", false);
                if i.dir {
                    add(item_actions, 4, "映射此文件夹", false)
                }
                if i.path.parent() == known(16).as_deref() {
                    add(item_actions, 23, "实际移动到目录…", false)
                }
                if l.extra.contains(&i.path) {
                    add(item_actions, 5, "移除外部引用", false)
                }
            }
            sep(main);
        }
        add(main, 325, "选项（设置中心）…", false);
        add(main, 20, "新建数据分区…", false);
        add(main, 25, "新建映射分区…", false);
        add(main, 39, "设置匹配规则与目标分区…", false);
        sep(main);
        if self.pages > 1 {
            add(
                main,
                326,
                &format!(
                    "{}  {}/{}     Ctrl + {}",
                    tr("下一页"),
                    self.page + 1,
                    self.pages,
                    tr("滚轮")
                ),
                false,
            )
        }
        let search_label = format!(
            "搜索项目    {}",
            if self.s.hotkeys {
                self.s.bindings[1].as_str()
            } else {
                ""
            }
        );
        add(
            main,
            6,
            if self.query.is_empty() {
                &search_label
            } else {
                "清空搜索结果"
            },
            false,
        );
        add(main, 7, "刷新分类", false);

        if let Some(f) = f {
            let local = sub(main, &format!("{} · {}", tr("分区"), f.label()));
            add(local, 36, "重命名分区…    Ctrl + 单击标题", false);
            if let Some(p) = &f.portal {
                let mapped = sub(main, "映射文件夹");
                add(mapped, 365, "在资源管理器中打开", false);
                if f.portal_home.as_ref().is_some_and(|root| p != root) {
                    add(mapped, 366, "返回上一级", false);
                    add(mapped, 367, "返回根目录", false);
                }
                add(mapped, 368, "按扩展名筛选…", !f.portal_filter.is_empty());
                add(mapped, 369, "文件夹优先", f.folders_first);
                add(mapped, 370, "倒序显示", f.descending);
                add(mapped, 375, "详细信息视图", f.details);
                for (n, label) in ["按名称", "按大小", "按修改时间", "按类型"]
                    .iter()
                    .enumerate()
                {
                    add(mapped, 376 + n, label, f.portal_sort == n as u8)
                }
                add(
                    mapped,
                    380,
                    "允许资源管理器拖入真实文件（临时）",
                    f.shell_drop,
                );
            }
            let dock = sub(local, "屏幕停靠与标题");
            for (n, label) in ["自由放置", "靠左", "靠右", "靠上", "靠下"]
                .iter()
                .enumerate()
            {
                add(dock, 390 + n, label, f.dock == n as u8)
            }
            add(dock, 395, "标题居中", f.center_title);
            add(dock, 396, "显示项目数量", !f.hide_count);
            add(local, 8, "锁定位置", f.locked);
            let roll = sub(local, "自动折叠");
            for (i, label) in ["跟随全局", "开启", "关闭"].iter().enumerate() {
                add(
                    roll,
                    400 + i,
                    label,
                    f.auto_roll == [None, Some(true), Some(false)][i],
                );
            }
            add(local, 9, "折叠", f.collapsed);
            add(local, 10, "隐藏此分区", false);
            add(local, 373, "临时查看后方桌面（10 秒）", false);
            if f.ordinary() {
                if self.copied.is_some() {
                    add(main, 386, "粘贴项目为独立快捷方式", false)
                }
                add(local, 22, "新增或收纳标签…", false);
                if !f.tabs.is_empty() {
                    let tabs = sub(local, "切换与排列标签");
                    for (i, name) in std::iter::once(&f.title)
                        .chain(f.tabs.iter())
                        .take(1000)
                        .enumerate()
                    {
                        add(
                            tabs,
                            6000 + i,
                            if i == 0 {
                                f.caption.as_deref().unwrap_or(name)
                            } else {
                                f.tab_name(name)
                            },
                            f.active == i,
                        );
                    }
                    if f.active > 0 {
                        if f.active > 1 {
                            add(tabs, 440, "当前标签左移", false);
                        }
                        if f.active < f.tabs.len() {
                            add(tabs, 441, "当前标签右移", false);
                        }
                        add(tabs, 442, "重命名标签…", false);
                        add(tabs, 11, "拆出当前标签", false);
                    }
                }
            }
            if f.note.is_some() {
                add(local, 24, "编辑便签", false);
                add(local, 29, "倒计时与重复提醒…", false);
            }
            if f.widget.is_some() && cfg!(feature = "pro") {
                add(local, 29, "倒计时与重复提醒…", false);
            }
            if matches!(f.widget.as_deref(), Some("计算器" | "图片轮播")) {
                add(local, 384, "配置组件…", false)
            }
            if f.widget.as_deref() == Some("图片轮播") {
                let pictures = sub(local, "轮播设置");
                for (i, label) in ["完整显示", "居中裁剪", "拉伸填充"].iter().enumerate()
                {
                    add(pictures, 450 + i, label, f.slide_fit == i as u8);
                }
                add(
                    pictures,
                    453,
                    "自动重新扫描目录",
                    f.slide_rescan.unwrap_or(true),
                );
                add(pictures, 454, "切换间隔…", false);
            }
            let parent_menu = local;
            let local = sub(parent_menu, "分区外观");
            add(local, 12, "跟随全局主题", f.theme.is_none());
            for (i, t) in THEMES.iter().enumerate() {
                add(local, 110 + i, t, f.theme == Some(i))
            }
            add(local, 26, "自定义背景颜色…", false);
            add(local, 410, "标题加粗", f.style.bold);
            let sizes = sub(local, "标题字号");
            for (i, v) in ["默认", "小", "中", "大"].iter().enumerate() {
                add(
                    sizes,
                    411 + i,
                    v,
                    f.style.title_size == [None, Some(12), Some(15), Some(19)][i],
                );
            }
            add(local, 430, "标题颜色…", false);
            add(local, 431, "边框颜色…", false);
            let borders = sub(local, "边框宽度");
            for (i, v) in ["默认", "无", "1", "2", "3", "4", "5"].iter().enumerate() {
                add(
                    borders,
                    415 + i,
                    v,
                    f.style.border == (i as u8).checked_sub(1),
                );
            }
            if f.ordinary() || f.portal.is_some() {
                add(local, 432, "图标文字颜色…", false);
                let sizes = sub(local, "图标大小");
                for (i, v) in ["跟随全局", "微小", "小", "中", "大", "超大"]
                    .iter()
                    .enumerate()
                {
                    add(
                        sizes,
                        422 + i,
                        v,
                        f.style.icon == [None, Some(20), Some(32), Some(40), Some(64), Some(96)][i],
                    );
                }
                add(local, 433, "图标间距…", false);
            }
            add(local, 428, "恢复此分区默认外观", false);
            add(parent_menu, 13, "删除分区（保留文件）", false);
        }
        let themes = sub(main, "外观与主题");
        for (i, t) in THEMES.iter().enumerate() {
            add(themes, 100 + i, t, l.theme == i)
        }
        sep(themes);
        add(themes, 27, "尺寸、透明度和圆角…", false);
        add(themes, 357, "图标圆角底板", l.tile);
        add(themes, 301, "显示图标名称", l.captions);
        add(themes, 302, "移出自动折叠", l.auto_hide);
        add(themes, 303, "网格吸附", l.snap);
        let motion = sub(themes, "过渡动画");
        for (k, label) in ["关闭", "渐显", "滑入", "缩放", "回弹"].iter().enumerate() {
            add(
                motion,
                350 + k,
                label,
                k == if l.animate {
                    l.motion.max(1) as usize
                } else {
                    0
                },
            );
        }
        add(themes, 355, "低功耗模式", l.quiet);
        add(themes, 33, "液态玻璃折射强度…", false);
        add(themes, 34, "导入主题文件…", false);
        add(themes, 356, "导出当前主题", false);
        add(themes, 305, "置于桌面底层", l.pin_desktop);
        add(themes, 306, "保存自定义主题", false);
        add(themes, 307, "套用自定义主题", false);
        add(themes, 308, "重排到主屏幕", false);
        let groups = sub(main, "分区与标签");
        for (j, fr) in l
            .frames
            .iter()
            .enumerate()
            .take(1000)
            .filter(|(_, f)| !f.generated)
        {
            add(
                groups,
                2000 + j,
                &format!(
                    "{}{}",
                    fr.label(),
                    if fr.hidden {
                        " · 显示"
                    } else {
                        " · 隐藏"
                    }
                ),
                !fr.hidden,
            );
        }
        add(groups, 309, "恢复全部隐藏分区", false);
        let org = sub(main, "智能整理");
        add(org, 361, "按规则自动整理到已有分区", self.s.organize);
        if self.s.organize {
            add(org, 362, "停止规则整理，保留手动项目", false);
        }
        add(org, 310, "自动监听桌面和映射目录", self.s.watch);
        add(org, 39, "规则编辑与确认…", false);
        sep(org);
        add(org, 32, "移动目标目录…", !self.s.move_to.is_empty());
        add(org, 31, "整理已有文件和文件夹（预览）…", false);
        add(org, 364, "自动移动新增项目", self.s.auto_move);
        add(org, 21, "编辑分类规则…", false);
        add(org, 28, "预览分类清单…", false);
        add(org, 311, "撤销实际移动…", false);
        add(org, 312, "清空手动分类和记忆…", false);
        if cfg!(feature = "pro") {
            let pro = sub(main, "Pro 工作空间");
            #[cfg(feature = "pro")]
            self.widget_menu(pro);
            add(pro, 30, "保存当前布局…", false);
            for (k, p) in self.s.profiles.keys().enumerate().take(1000) {
                add(pro, 3000 + k, p, false)
            }
            add(pro, 37, "前台程序切换规则…", false);
            add(pro, 313, "扫描开始菜单程序", self.s.programs);
            add(pro, 314, "壁纸取色", l.wallpaper);
            add(pro, 24, "新建便签…", false);
            add(pro, 315, "添加系统监控", false);
            add(pro, 316, "打开规则插件目录", false);
        }
        let settings = sub(main, "设置与恢复");
        add(
            settings,
            330,
            "手动隐藏所有图标，包括此电脑（本次运行）",
            self.s.hide_icons,
        );
        add(themes, 331, "分区对齐辅助线", l.guides);
        add(settings, 317, "登录后启动", startup(None));
        add(settings, 318, "打开配置目录", false);
        add(settings, 319, "备份配置", false);
        add(settings, 320, "恢复手动备份…", false);
        add(settings, 35, "导入 DesktopFramesPlus 布局…", false);
        add(settings, 38, "导入 DesktopFramesPlus 规则…", false);
        let mut backups = files(&home());
        backups.sort();
        let backups: Vec<_> = backups
            .into_iter()
            .filter(|p| {
                p.file_name()
                    .unwrap()
                    .to_string_lossy()
                    .starts_with("daily-")
            })
            .collect();
        for (i, p) in backups.iter().enumerate().take(30) {
            add(
                settings,
                4000 + i,
                &format!(
                    "{} {}",
                    tr("恢复"),
                    p.file_stem().unwrap().to_string_lossy()
                ),
                false,
            )
        }
        add(settings, 321, "关于 RustFrames", false);
        sep(main);
        add(main, 322, "撤销上次设置或拖动", false);
        add(
            main,
            323,
            &format!(
                "{}    {}",
                tr("显示 / 隐藏"),
                if self.s.hotkeys {
                    self.s.bindings[0].as_str()
                } else {
                    ""
                }
            ),
            false,
        );
        add(main, 324, "退出", false);
        let pt = pointer();
        SetForegroundWindow(self.hub);
        let id = ui::popup(
            main,
            TPM_RETURNCMD | TPM_RIGHTBUTTON,
            pt.x,
            pt.y,
            0,
            self.hub,
            null(),
        ) as usize;
        DestroyMenu(main);
        post(self.hub, WM_NULL, 0, 0);
        self.command(id, idx, item, &backups)
    }
    pub(super) unsafe fn command(
        &mut self,
        id: usize,
        idx: usize,
        item: Option<usize>,
        backups: &[PathBuf],
    ) {
        let l = &self.s.layout;
        let f = l.frames.get(idx);
        match id {
            385 => {
                self.copied = item.and_then(|n| self.items.get(n)).map(|i| i.path.clone());
                return;
            }
            386 => {
                if let (Some(source), Some(frame)) =
                    (&self.copied, f.filter(|f| f.ordinary() && !self.smoke))
                {
                    let group = frame.group().to_owned();
                    match portal::copy_reference(source, &home()) {
                        Ok(p) => {
                            self.checkpoint();
                            self.s.layout.extra.push(p.clone());
                            self.s.layout.manual.insert(p, group);
                            self.changed()
                        }
                        Err(e) => message(&e),
                    }
                }
                return;
            }
            387 => {
                if let Some(i) = item.and_then(|n| self.items.get(n)).filter(|_| !self.smoke) {
                    if SHObjectProperties(
                        self.hub,
                        SHOP_FILEPATH as _,
                        wide(&i.path).as_ptr(),
                        null(),
                    ) == 0
                    {
                        message("无法打开系统属性。")
                    }
                    self.request()
                }
                return;
            }
            #[cfg(feature = "pro")]
            384 => {
                self.edit(42, idx, None);
                return;
            }
            381 => {
                if let Some(i) = item.and_then(|n| self.items.get(n)).filter(|i| {
                    i.portal
                        && !self.smoke
                        && i.path.parent() == f.and_then(|f| f.portal.as_deref())
                }) {
                    if yes(&format!(
                        "将真实项目移到回收站？\n{}\n若系统提示永久删除，可以取消。",
                        i.path.display()
                    )) {
                        match portal::recycle(self.hub, &i.path) {
                            Ok(true) => post(self.hub, DIRTY, 0, 0),
                            Ok(false) => {}
                            Err(e) => message(&format!("操作失败 {e}")),
                        }
                    }
                }
                return;
            }
            380 => {
                if let Some(f) = self
                    .s
                    .layout
                    .frames
                    .get_mut(idx)
                    .filter(|f| f.portal.is_some() && !self.smoke)
                {
                    let warning="允许通过资源管理器向此映射目录拖入真实文件？\n同盘拖放可能移动原文件，按住 Ctrl 可复制。重启后关闭。";
                    if f.shell_drop || yes(warning) {
                        f.shell_drop ^= true;
                        self.rebuild();
                    }
                }
                return;
            }
            373 => {
                if let Some(v) = self.views.iter_mut().find(|v| v.index == idx) {
                    v.peek = 10;
                    SetWindowPos(
                        v.hw,
                        null_mut(),
                        0,
                        0,
                        0,
                        0,
                        SWP_HIDEWINDOW | SWP_NOSIZE | SWP_NOMOVE | SWP_NOACTIVATE | SWP_NOZORDER,
                    );
                    if !self.smoke {
                        if let Err(e) = shell::icons(false) {
                            message(&e)
                        }
                        self.update_restore_dot(false);
                        self.tray(NIM_MODIFY);
                    }
                    SetTimer(self.hub, 33, 1000, None);
                }
                return;
            }
            365..=368 => {
                let Some(f) = f else {
                    return;
                };
                let Some(p) = &f.portal else { return };
                match id {
                    365 => open(p),
                    366 => {
                        if let Some(up) = p.parent() {
                            self.navigate(idx, up.to_owned())
                        }
                    }
                    367 => {
                        if let Some(root) = &f.portal_home {
                            self.navigate(idx, root.clone())
                        }
                    }
                    _ => self.edit(40, idx, None),
                }
                return;
            }
            360..=362 => {
                let on = id == 360 || id == 361 && !self.s.organize;
                if on && self.s.layout.targets().next().is_none() {
                    self.edit(20, usize::MAX, None)
                } else if on
                    && !effective_rules(&self.s, &self.s.rules)
                        .iter()
                        .any(|(_, g)| self.s.layout.accepts(g))
                {
                    self.organizer()
                } else {
                    self.organize_desktop(on)
                }
                return;
            }
            #[cfg(feature = "pro")]
            5000..=5200 => {
                self.widget_action(id);
                return;
            }
            0 => return,
            1 | 2 => {
                if let Some(i) = item.and_then(|n| self.items.get(n)) {
                    if id == 1 {
                        open(&i.path)
                    } else if let Some(p) = i.path.parent() {
                        open(p)
                    }
                }
                return;
            }
            6 => {
                if !self.query.is_empty() {
                    self.query.clear();
                    self.filter()
                } else {
                    self.search()
                }
                return;
            }
            7 => {
                self.request();
                return;
            }
            39 => {
                if self.s.layout.targets().next().is_none() {
                    self.edit(20, usize::MAX, None)
                } else {
                    self.organizer()
                }
                return;
            }
            356 => {
                match appearance::Theme::from(l).export() {
                    Ok(dir) => open(dir),
                    Err(err) => message(&err.to_string()),
                }
                return;
            }
            364 => {
                if self.s.move_to.is_empty() {
                    self.edit(32, usize::MAX, None);
                    return;
                }
                if self.s.auto_move
                    || yes("开启后，符合移动规则的新文件及文件夹将从个人桌面移动到指定目录。继续？")
                {
                    self.s.auto_move ^= true;
                    if self.s.auto_move {
                        self.s.watch = true;
                    }
                    self.changed();
                }
                return;
            }
            20..=38 | 430..=433 | 442 | 454 => {
                self.edit(
                    id as _,
                    if id == 24 && !f.is_some_and(|a| a.note.is_some()) {
                        usize::MAX
                    } else {
                        idx
                    },
                    item,
                );
                return;
            }
            311 => {
                if let Err(e) = moves::reverse() {
                    message(&e.to_string())
                }
                self.request();
                return;
            }
            316 => {
                let p = home().join("plugins");
                let _ = fs::create_dir_all(&p);
                if !p.join("sample.widget.json.example").exists() {
                    let _ = fs::write(
                        p.join("sample.widget.json.example"),
                        include_str!("sample.widget.json"),
                    );
                }
                open(p);
                return;
            }
            330 => {
                if !self.s.hide_icons && !yes("这会隐藏整张 Windows 桌面的图标，包括此电脑和回收站。按规则整理无需开启此功能。确认隐藏？"){return}
                self.s.hide_icons = !self.s.hide_icons;
                self.sync_icons();
                self.save();
                return;
            }
            317 => {
                startup(Some(!startup(None)));
                return;
            }
            318 => {
                self.save();
                open(home());
                return;
            }
            319 => {
                self.save();
                if let Err(e) = fs::copy(home().join("settings.json"), home().join("backup.json")) {
                    message(&e.to_string())
                } else {
                    message("备份已保存。")
                }
                return;
            }
            320 | 4000..=4029 => {
                let p = if id == 320 {
                    home().join("backup.json")
                } else {
                    backups[id - 4000].clone()
                };
                if yes("将用备份替换当前配置。继续？") {
                    match load(&p) {
                        Ok(s) => {
                            self.checkpoint();
                            let mut restored = s;
                            restored.move_to.clear();
                            restored.auto_move = false;
                            restored.hide_icons = false;
                            self.s = restored;
                            self.register_keys();
                            #[cfg(feature = "pro")]
                            {
                                self.pro.active.clear();
                                self.pro.previous = None
                            }
                            self.changed()
                        }
                        Err(e) => message(&e.to_string()),
                    }
                }
                return;
            }
            321 => {
                message(&format!("{NAME} {}\n\n基于 limbo666/DesktopFramesPlus 二次开发和 Rust 移植\nMIT · MOSSDATA-NETWORK\n\n拖动标题移动，拖边缩放，双击打开。右键管理，滚轮翻页。\n默认仅虚拟归类；实际移动由单独设置控制。",env!("CARGO_PKG_VERSION")));
                return;
            }
            322 => {
                if let Some(before) = self.undo.pop() {
                    let keys =
                        before.hotkeys != self.s.hotkeys || before.bindings != self.s.bindings;
                    let may_move = self.s.auto_move && self.s.move_to == before.move_to;
                    self.s = before;
                    self.s.hide_icons = false;
                    self.s.auto_move &= may_move;
                    if keys {
                        self.register_keys();
                    }
                    self.changed()
                } else {
                    message("没有可撤销的布局更改。")
                }
                return;
            }
            323 => {
                self.toggle();
                return;
            }
            324 => {
                post(self.hub, WM_CLOSE, 0, 0);
                return;
            }
            325 => {
                self.show_options();
                return;
            }
            326 => {
                self.page = (self.page + 1) % self.pages;
                post(self.hub, REBUILD, 0, 0);
                return;
            }
            _ => {}
        }
        self.checkpoint();
        let current = self
            .views
            .iter()
            .find(|v| v.index == idx)
            .map(|v| rect_of(v.hw));
        let l = &mut self.s.layout;
        match id {
            390..=394 => {
                let f = &mut l.frames[idx];
                f.dock = (id - 390) as u8;
                if let Some(r) = current.filter(|_| !f.collapsed) {
                    f.pos = Some([r.left, r.top, r.right - r.left, r.bottom - r.top])
                }
            }
            400..=402 => l.frames[idx].auto_roll = [None, Some(true), Some(false)][id - 400],
            410 => l.frames[idx].style.bold ^= true,
            411..=414 => {
                l.frames[idx].style.title_size = [None, Some(12), Some(15), Some(19)][id - 411]
            }
            415..=421 => l.frames[idx].style.border = ((id - 415) as u8).checked_sub(1),
            422..=427 => {
                l.frames[idx].style.icon =
                    [None, Some(20), Some(32), Some(40), Some(64), Some(96)][id - 422]
            }
            428 => {
                let f = &mut l.frames[idx];
                f.style = FrameStyle::default();
                f.tint = None;
                f.theme = None;
                f.center_title = false;
                f.hide_count = false;
            }
            6000..=6999 => {
                let f = &mut l.frames[idx];
                if id - 6000 <= f.tabs.len() {
                    f.active = id - 6000;
                }
            }
            440 | 441 => {
                let f = &mut l.frames[idx];
                let dst = if id == 440 {
                    f.active.saturating_sub(1)
                } else {
                    f.active + 1
                };
                if f.active > 0 && dst > 0 && dst <= f.tabs.len() {
                    f.tabs.swap(f.active - 1, dst - 1);
                    f.active = dst;
                }
            }
            450..=452 => l.frames[idx].slide_fit = (id - 450) as u8,
            453 => {
                let f = &mut l.frames[idx];
                f.slide_rescan = Some(!f.slide_rescan.unwrap_or(true));
            }
            395 => l.frames[idx].center_title ^= true,
            396 => l.frames[idx].hide_count ^= true,
            3..=5 | 1000..=1999 => {
                let Some(it) = item.and_then(|n| self.items.get(n)) else {
                    return;
                };
                match id {
                    3 => {
                        l.manual.remove(&it.path);
                        l.remembered.remove(&it.key);
                    }
                    4 => {
                        let path = it.path.clone();
                        self.portal(path)
                    }
                    5 => {
                        l.extra.retain(|p| p != &it.path);
                        l.aliases.remove(&it.path);
                        l.manual.remove(&it.path);
                    }
                    _ => {
                        let title = l.frames[id - 1000].title.clone();
                        l.manual.insert(it.path.clone(), title.clone());
                        if !it.key.is_empty() {
                            l.remembered.insert(it.key.clone(), title);
                        }
                    }
                }
            }
            369 => l.frames[idx].folders_first ^= true,
            370 => l.frames[idx].descending ^= true,
            375 => l.frames[idx].details ^= true,
            376..=379 => l.frames[idx].portal_sort = (id - 376) as u8,
            8 => l.frames[idx].locked ^= true,
            9 => l.frames[idx].collapsed ^= true,
            10 => l.frames[idx].hidden = true,
            11 => {
                let fr = &mut l.frames[idx];
                if fr.active > 0 {
                    let name = fr.tabs.remove(fr.active - 1);
                    let caption = fr.tab_labels.remove(&name);
                    fr.active = 0;
                    let mut frame = Frame::new(&name);
                    frame.caption = caption;
                    l.frames.push(frame)
                }
            }
            12 => l.frames[idx].theme = None,
            13 => {
                let fr = l.frames.remove(idx);
                self.s.ignored.push(fr.title);
            }
            100..=104 => {
                l.theme = id - 100;
                for f in &mut l.frames {
                    f.theme = None;
                    f.tint = None;
                }
            }
            110..=114 => l.frames[idx].theme = Some(id - 110),
            331 => l.guides ^= true,
            357 => l.tile ^= true,
            301 => l.captions ^= true,
            302 => l.auto_hide ^= true,
            303 => l.snap ^= true,
            350..=354 => {
                l.motion = (id - 350) as u8;
                l.animate = id > 350
            }
            355 => l.quiet ^= true,
            305 => l.pin_desktop ^= true,
            306 => {
                let mut t = Layout::default();
                let _ = appearance::Theme::from(l).apply(&mut t);
                self.s.startup_theme = Some(t)
            }
            307 => {
                if let Some(p) = &self.s.startup_theme {
                    let _ = appearance::Theme::from(p).apply(l);
                }
            }
            308 => {
                for f in &mut l.frames {
                    f.pos = None
                }
            }
            309 => {
                self.s.ignored.clear();
                for f in &mut l.frames {
                    f.hidden = false
                }
            }
            310 => self.s.watch ^= true,
            312 => {
                if yes("清除当前布局的手动归类与分类记忆？") {
                    l.manual.clear();
                    l.remembered.clear()
                }
            }
            313 => self.s.programs ^= true,
            314 => l.wallpaper ^= true,
            315 => {
                let mut f = Frame::new("系统状态");
                f.meter = true;
                l.frames.push(f)
            }
            2000..=2999 => l.frames[id - 2000].hidden ^= true,
            3000..=3999 => {
                if let Some(profile) = self.s.profiles.values().nth(id - 3000) {
                    #[cfg(feature = "pro")]
                    {
                        self.pro.active.clear();
                        self.pro.previous = None;
                    }
                    *l = profile.clone()
                }
            }
            _ => return,
        }
        self.changed()
    }
    fn portal(&mut self, path: PathBuf) {
        if !path.is_dir() {
            message("未找到目录。");
            return;
        }
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let mut t = format!("映射 · {name}");
        while self.s.layout.frames.iter().any(|f| f.title == t) {
            t.push('+')
        }
        let mut f = Frame::new(&t);
        f.details = self.s.portal_details;
        f.portal_home = Some(path.clone());
        f.portal = Some(path);
        self.s.layout.frames.push(f);
    }
    pub fn search(&mut self) {
        unsafe { self.edit(19, usize::MAX, None) }
    }
    pub unsafe fn edit(&mut self, kind: u32, index: usize, item: Option<usize>) {
        if let Some(e) = &self.editor {
            SetForegroundWindow(e.hw);
            return;
        }
        let l = &self.s.layout;
        let f = l.frames.get(index);
        let path = item
            .and_then(|i| self.items.get(i))
            .map(|i| i.path.clone())
            .unwrap_or_default();
        let (hint, value) = match kind {
            42 => (
                if f.and_then(|f| f.widget.as_deref()) == Some("计算器") {
                    "输入算式，支持加减乘除和括号"
                } else {
                    "输入本地图片目录。可在轮播设置中调整间隔和显示方式。"
                },
                f.map(|f| f.widget_input.clone()).unwrap_or_default(),
            ),
            442 => (
                "标签显示名称（保留规则的目标名称）",
                f.map(|f| f.label().to_owned()).unwrap_or_default(),
            ),
            454 => (
                "图片切换间隔（1–86400 秒）",
                f.map(|f| f.interval().to_string()).unwrap_or_default(),
            ),
            19 => (
                "搜索所有分区（留空清除）。确认后选择项目直接打开。",
                self.query.clone(),
            ),
            40 => (
                "扩展名筛选，例如 *.doc*;*.pdf。留空显示全部，始终保留文件夹。",
                f.map(|f| f.portal_filter.clone()).unwrap_or_default(),
            ),
            41 => ("布局快照名称（包含分区、标签和桌面位置）", String::new()),
            20 => (
                "创建数据分区。创建后选择「设置匹配规则与目标分区」",
                String::new(),
            ),
            36 => (
                "分区标题（不改变分类规则）",
                f.map(|f| f.caption.clone().unwrap_or_else(|| f.title.clone()))
                    .unwrap_or_default(),
            ),
            21 => (
                "每行一条，目标须已创建。例：category:游戏 => 休闲    ext:pdf => 阅读",
                self.s.rules.clone(),
            ),
            22 => (
                "输入标签名。填写已有普通分区名会将它收纳到当前分区。",
                String::new(),
            ),
            23 => (
                "输入已存在的同盘目标目录。此操作会移动磁盘上的实际项目。",
                String::new(),
            ),
            24 => (
                "便签 · 支持 # 标题与 **强调**，Ctrl+Enter 保存",
                f.and_then(|f| f.note.clone()).unwrap_or_default(),
            ),
            25 => ("输入要实时映射的文件夹绝对路径", String::new()),
            430..=432 => (
                [
                    "标题颜色 #RRGGBB，留空跟随主题",
                    "边框颜色 #RRGGBB，留空跟随主题",
                    "图标文字颜色 #RRGGBB，留空跟随主题",
                ][(kind - 430) as usize],
                f.and_then(|x| {
                    [
                        x.style.title_color,
                        x.style.border_color,
                        x.style.text_color,
                    ][(kind - 430) as usize]
                })
                .map(|c| format!("#{c:06X}"))
                .unwrap_or_default(),
            ),
            433 => (
                "图标间距 0–40，留空跟随全局",
                f.and_then(|x| x.style.spacing)
                    .map(|n| n.to_string())
                    .unwrap_or_default(),
            ),
            26 => (
                "背景颜色，例如 #263951。留空恢复主题颜色。",
                f.and_then(|f| f.tint)
                    .map(|n| format!("#{n:06x}"))
                    .unwrap_or_default(),
            ),
            27 => (
                "不透明度 75–255，图标 20–96，间距 4–40，圆角 0–48，字体 10–24",
                format!("{} {} {} {} {}", l.alpha, l.icon, l.gap, l.radius, l.font),
            ),
            28 => (
                "当前分类预览（只读） · 自动分类不会移动磁盘文件",
                self.items
                    .iter()
                    .map(|i| format!("{}    [{}]    {}", i.group, i.reason, i.path.display()))
                    .collect::<Vec<_>>()
                    .join("\r\n"),
            ),
            29 => (
                "分钟或 YYYY-MM-DD HH:MM，后接重复间隔分钟。0 0 取消。",
                "15 0".into(),
            ),
            33 => ("折射强度 0–20，0 关闭壁纸采样。", l.blur.to_string()),
            34 => ("输入导出的 .theme.json 文件路径", String::new()),
            31 => {
                if self.smoke {
                    return;
                }
                if self.s.move_to.is_empty() {
                    message("请先在「配置与规则」中设置移动目标目录。");
                    return;
                }
                let Some(d) = known(16) else {
                    message("个人桌面不可用");
                    return;
                };
                let (plans, result) = moves::preview_existing(&d, &self.s, &self.items);
                self.pending_moves = plans;
                ("已有项目移动预览。确认后还会询问，取消不移动文件。", result)
            }
            32 => (
                "每行 分区名称 => 同盘目标目录。保存后可预览已有项目。新增项目自动移动需另行启用。",
                self.s
                    .move_to
                    .iter()
                    .map(|(k, p)| format!("{k} => {}", p.display()))
                    .collect::<Vec<_>>()
                    .join("\r\n"),
            ),
            35 => (
                "输入 frames.json 或 fences.json 文件路径，将先统计可导入项。",
                String::new(),
            ),
            30 => ("输入布局名称，同名会更新。", String::new()),
            37 => (
                "每行一条前台程序规则。例：winword.exe => 工作",
                self.s.auto_profiles.clone(),
            ),
            38 => (
                "输入上游配置 auto_organize.json 的完整路径，导入为虚拟分类规则。",
                String::new(),
            ),
            _ => return,
        };
        let multi = matches!(kind, 31 | 32 | 21 | 24 | 28 | 37);
        let area = super::desktop::work(&rect_of(self.hub));
        let ww = 620;
        let hh = if kind == 27 {
            382
        } else if multi {
            442
        } else {
            194
        };
        let scale = (GetDpiForSystem() as f32 / 96.)
            .min((area.right - area.left - 24) as f32 / ww as f32)
            .min((area.bottom - area.top - 70) as f32 / hh as f32);
        let px = |v: i32| (v as f32 * scale).round() as i32;
        let [x, y, w, h] = ui::dialog_position(area, ww, hh, scale);
        let name = match kind {
            42 => "配置组件",
            19 => "搜索项目",
            20 => "新建数据分区",
            21 => "批量编辑规则",
            24 => "便签",
            25 => "映射文件夹",
            27 => "分区外观",
            31 => "移动预览",
            32 => "移动目录",
            35 => "导入布局",
            36 => "重命名分区",
            _ => "设置",
        };
        let hw = CreateWindowExW(
            WS_EX_APPWINDOW | WS_EX_COMPOSITED,
            wide(ECLASS).as_ptr(),
            wide(format!("{NAME}   ·   {name}")).as_ptr(),
            WS_CAPTION | WS_SYSMENU | WS_CLIPCHILDREN,
            x,
            y,
            w,
            h,
            null_mut(),
            null_mut(),
            instance(),
            null(),
        );
        if hw.is_null() {
            message("无法创建编辑窗口");
            return;
        }
        let custom = self.g.prefs.contrast.is_none();
        ui::attach(hw, ui::EDITOR, scale, custom);
        let font = ui::dialog_font(hw, scale);
        let ctrl = |class: &str, text: &str, style: u32, x, y, w, h, id: usize| {
            let handle = CreateWindowExW(
                0,
                wide(class).as_ptr(),
                wide(if class == "EDIT" { text } else { tr(text) }).as_ptr(),
                WS_CHILD | WS_VISIBLE | if custom { style & !WS_BORDER } else { style },
                px(x),
                px(y),
                px(w),
                px(h),
                hw,
                id as _,
                instance(),
                null(),
            );
            SendMessageW(handle, WM_SETFONT, font as _, 1);
            if custom && class == "BUTTON" {
                ui::button(handle, scale);
            }
            handle
        };
        ctrl(
            "STATIC",
            if kind == 27 {
                "调整分区样式，确定后应用到桌面。"
            } else {
                hint
            },
            0,
            25,
            19,
            570,
            47,
            0,
        );
        let edit = if kind == 27 {
            ui::sliders(hw, l, scale, custom)
        } else {
            ctrl(
                "EDIT",
                &value.replace("\r\n", "\n").replace('\n', "\r\n"),
                WS_BORDER
                    | WS_TABSTOP
                    | if multi {
                        WS_VSCROLL | (ES_MULTILINE | ES_AUTOVSCROLL | ES_WANTRETURN) as u32
                    } else {
                        ES_AUTOHSCROLL as u32
                    }
                    | if matches!(kind, 28 | 31) {
                        ES_READONLY as u32
                    } else {
                        0
                    },
                32,
                if multi { 74 } else { 78 },
                556,
                if multi { hh - 146 } else { 26 },
                3,
            )
        };
        ctrl("BUTTON", "取消", WS_TABSTOP, 378, hh - 53, 102, 34, 2);
        ctrl("BUTTON", "确定", WS_TABSTOP, 493, hh - 53, 102, 34, 1);
        self.editor = Some(Editor {
            hw,
            edit,
            kind,
            index,
            path,
        });
        ui::show(hw);
        SetFocus(edit);
        if kind != 27 {
            SendMessageW(edit, 0xb1, 0, -1);
        }
    }
    pub unsafe fn editor_event(&mut self, m: u32, w: usize) -> Option<isize> {
        match m {
            WM_HSCROLL if self.editor.as_ref().is_some_and(|e| e.kind == 27) => {
                ui::slider_values(self.editor.as_ref()?.hw);
            }
            WM_COMMAND
                if self.editor.as_ref().is_some_and(|e| e.kind == 39)
                    && matches!(w & 65535, 50 | 54 | 61..=68) =>
            {
                self.rule_event(w & 65535)
            }
            WM_COMMAND if matches!(w & 65535, 1 | 2) => {
                post(self.hub, EDIT_DONE, ((w & 65535) == 1) as _, 0)
            }
            WM_CLOSE => post(self.hub, EDIT_DONE, 0, 0),
            _ => return None,
        }
        Some(0)
    }
    pub unsafe fn finish(&mut self, ok: bool) {
        let Some(e) = self.editor.take() else { return };
        if e.kind == 31 {
            DestroyWindow(e.hw);
            let plans = std::mem::take(&mut self.pending_moves);
            if !ok || plans.is_empty() || self.smoke {
                return;
            }
            let Some(d) = known(16) else { return };
            if !yes(&format!(
                "确认实际移动预览中的 {} 项？文件夹包含全部内容。可从托盘逐项撤销。",
                plans.len()
            )) {
                return;
            }
            let mut done = 0;
            for plan in plans {
                if let Err(err) = moves::auto_commit(plan, &d, &home()) {
                    message(&format!("已移动 {done} 项，后续移动已停止。{err}"));
                    self.request();
                    return;
                }
                done += 1;
            }
            message(&format!("已移动 {done} 项。"));
            self.request();
            return;
        }
        if e.kind == 39 {
            DestroyWindow(e.hw);
            let draft = std::mem::take(&mut self.draft);
            if ok {
                self.checkpoint();
                let rules = draft.rules.join("\n");
                if rules != self.s.rules || !draft.overrides.is_empty() {
                    self.s.auto_move = false;
                }
                self.s.rules = rules;
                self.s.layout.manual.extend(draft.overrides);
                let active = effective_rules(&self.s, &self.s.rules)
                    .iter()
                    .any(|(_, g)| self.s.layout.accepts(g));
                self.set_organizing(active);
            }
            return;
        }
        let mut buf = vec![0; GetWindowTextLengthW(e.edit) as usize + 1];
        GetWindowTextW(e.edit, buf.as_mut_ptr(), buf.len() as _);
        let value = if e.kind == 27 {
            ui::slider_values(e.hw)
        } else {
            decode(&buf)
        };
        let s = value.trim();
        let j = e.index;
        if !ok || e.kind == 28 || e.kind == 0 {
            self.drawing.pending = None;
            DestroyWindow(e.hw);
            return;
        }
        if matches!(e.kind, 22 | 26 | 29 | 36 | 40 | 430..=433 | 442 | 454)
            || e.kind == 24 && j != usize::MAX
        {
            if j >= self.s.layout.frames.len() {
                DestroyWindow(e.hw);
                return;
            }
        }
        if e.kind == 19 {
            DestroyWindow(e.hw);
            self.query = s.to_lowercase();
            self.filter();
            if !s.is_empty() {
                let menu = CreatePopupMenu();
                let mut n = 0;
                for (i, it) in self
                    .items
                    .iter()
                    .enumerate()
                    .filter(|(_, i)| i.title.to_lowercase().contains(&self.query))
                    .take(100)
                {
                    n += 1;
                    add(
                        menu,
                        i + 1,
                        &format!("{}  ·  {}", it.title, it.group),
                        false,
                    )
                }
                if n == 0 {
                    message("没有找到匹配项。")
                } else {
                    let p = pointer();
                    SetForegroundWindow(self.hub);
                    let id = ui::popup(menu, TPM_RETURNCMD, p.x, p.y, 0, self.hub, null());
                    if id > 0 {
                        open(&self.items[id as usize - 1].path)
                    }
                }
                DestroyMenu(menu);
            }
            self.query.clear();
            self.filter();
            return;
        }
        if e.kind == 23 {
            DestroyWindow(e.hw);
            if let Err(err) = moves::transfer(&e.path, Path::new(s.trim_matches('"'))) {
                message(&err.to_string())
            }
            self.request();
            return;
        }
        let before = self.s.clone();
        match self.apply_edit(e.kind, j, s) {
            Err(err) => {
                self.s = before;
                message(&err);
                self.editor = Some(e);
            }
            Ok(()) => {
                DestroyWindow(e.hw);
                if self.undo.len() >= 24 {
                    self.undo.remove(0);
                }
                if let Some(pos) = self.drawing.pending.take() {
                    if self.s.layout.frames.len() > before.layout.frames.len() {
                        if let Some(f) = self.s.layout.frames.last_mut() {
                            f.pos = Some(pos);
                        }
                    }
                }
                self.undo.push(before);
                self.changed()
            }
        }
    }
    fn apply_edit(&mut self, kind: u32, j: usize, s: &str) -> Result<(), String> {
        let l = &mut self.s.layout;
        if s.is_empty() && !matches!(kind, 21 | 24 | 26 | 37 | 32 | 40 | 430..=433) {
            return Err("请输入内容".into());
        }
        match kind {
            #[cfg(feature = "pro")]
            42 => {
                let f = l.frames.get_mut(j).ok_or("分区不存在")?;
                match f.widget.as_deref() {
                    Some("计算器") if builtin::calc(s).is_some() => {}
                    Some("图片轮播")
                        if Path::new(s).is_absolute()
                            && !s.starts_with(r"\\")
                            && Path::new(s).is_dir() => {}
                    _ => return Err("算式或本地图片目录无效".into()),
                }
                f.widget_input = s.into();
                self.pro.widgets.reload()
            }
            41 => {
                if self.s.snapshots.contains_key(s) && !yes("已有同名快照，是否更新？")
                {
                    return Err("未更新快照".into());
                }
                self.s
                    .snapshots
                    .insert(s.into(), (l.clone(), self.s.organize));
            }
            40 => {
                l.frames[j].portal_filter = s.into();
            }
            36 => {
                l.frames[j].caption = Some(s.into());
            }
            20 => {
                l.ensure(s);
                if let Some(f) = l.frames.iter_mut().find(|f| f.title == s) {
                    f.generated = false;
                    f.hidden = false;
                }
                self.s.ignored.retain(|n| n != s);
            }
            33 => l.blur = s.parse::<u8>().map_err(|_| "请输入 0 到 20")?.min(20),
            34 => appearance::Theme::load(s, l)?,
            32 => {
                let desktop = known(16).ok_or("桌面不可用")?;
                let mut routes = std::collections::BTreeMap::new();
                for line in s.lines().filter(|l| !l.trim().is_empty()) {
                    let (group, dir) = line
                        .split_once("=>")
                        .ok_or("每行使用 分区名称 => 绝对路径")?;
                    let dest = PathBuf::from(dir.trim().trim_matches('"'));
                    moves::valid_target(&desktop, &dest).map_err(|e| e.to_string())?;
                    if group.trim().is_empty() {
                        return Err("分类不能为空".into());
                    }
                    routes.insert(group.trim().to_owned(), dest);
                }
                self.s.auto_move = false;
                self.s.move_to = routes;
            }
            21 => {
                parse_rules(s)?;
                self.s.auto_move = false;
                self.s.rules = s.into()
            }
            442 => {
                let f = &mut l.frames[j];
                if f.active == 0 {
                    return Err("请先选择标签".into());
                }
                let group = f.group().to_owned();
                f.tab_labels.insert(group, s.into());
            }
            22 => {
                if l.frames[j].title == s
                    || l.frames.iter().any(|f| {
                        f.tabs.iter().any(|t| t == s)
                            || f.title == s && (!f.ordinary() || !f.tabs.is_empty())
                    })
                {
                    return Err("名称已占用。只支持收纳无标签的普通分区。".into());
                }
                if let Some(caption) = l
                    .frames
                    .iter()
                    .find(|f| f.title == s)
                    .and_then(|f| f.caption.clone())
                {
                    l.frames[j].tab_labels.insert(s.into(), caption);
                }
                l.frames[j].tabs.push(s.into());
                l.frames[j].active = l.frames[j].tabs.len();
                l.frames.retain(|f| f.title != s);
            }
            24 => {
                if let Some(f) = l.frames.get_mut(j) {
                    f.note = Some(s.into())
                } else {
                    let mut f = Frame::new("便签");
                    f.note = Some(s.into());
                    l.frames.push(f)
                }
            }
            25 => {
                let p = PathBuf::from(s.trim_matches('"'));
                if !p.is_absolute() || !p.is_dir() {
                    return Err("请输入有效的目录绝对路径".into());
                }
                self.portal(p)
            }
            454 => {
                l.frames.get_mut(j).ok_or("分区不存在")?.slide_interval = Some(
                    s.parse::<u64>()
                        .ok()
                        .filter(|v| (1..=86400).contains(v))
                        .ok_or("间隔应在 1 到 86400 秒之间")?,
                );
            }
            433 => {
                l.frames.get_mut(j).ok_or("分区不存在")?.style.spacing = if s.is_empty() {
                    None
                } else {
                    Some(
                        s.parse::<i32>()
                            .ok()
                            .filter(|v| (0..=40).contains(v))
                            .ok_or("间距须在 0–40 之间")?,
                    )
                }
            }
            26 | 430..=432 => {
                let f = l.frames.get_mut(j).ok_or("分区不存在")?;
                let c = if s.is_empty() {
                    None
                } else {
                    let rgb = s.strip_prefix('#').unwrap_or(s);
                    if rgb.len() != 6 || !rgb.bytes().all(|b| b.is_ascii_hexdigit()) {
                        return Err("请输入六位十六进制颜色".into());
                    }
                    Some(u32::from_str_radix(rgb, 16).map_err(|_| "颜色格式无效")?)
                };
                match kind {
                    430 => f.style.title_color = c,
                    431 => f.style.border_color = c,
                    432 => f.style.text_color = c,
                    _ => f.tint = c,
                }
            }
            27 => {
                let v = s
                    .split_whitespace()
                    .map(str::parse::<i32>)
                    .collect::<Result<Vec<_>, _>>()
                    .map_err(|_| "请输入五个数字")?;
                let [a, i, g, r, f] = v[..] else {
                    return Err("需要五个数值，用空格分隔".into());
                };
                l.alpha = a.clamp(75, 255) as _;
                l.icon = i;
                l.gap = g;
                l.radius = r;
                l.font = f;
                l.normalize()
            }
            29 => {
                #[cfg(feature = "pro")]
                {
                    let (a, r) = pro::alarm(s)?;
                    l.frames[j].alarm = a;
                    l.frames[j].repeat = r;
                }
            }
            30 => {
                self.s.profiles.insert(s.into(), l.clone());
            }
            37 => {
                parse_rules(s)?;
                #[cfg(feature = "pro")]
                {
                    for (_, profile) in parse_rules(s)? {
                        if !self.s.profiles.contains_key(&profile) {
                            return Err(format!("工作空间不存在：{profile}"));
                        }
                    }
                    if s.is_empty() {
                        if let Some(previous) = self.pro.previous.take() {
                            *l = previous
                        }
                        self.pro.active.clear()
                    }
                }
                self.s.auto_profiles = s.into()
            }
            35 => {
                let (layout, skipped) = crate::import::read(Path::new(s.trim_matches('"')), l)?;
                if !yes(&format!("导入 {} 个分区和 {} 个本地引用，跳过 {skipped} 个不可用或不支持的项目。将替换当前布局，可撤销。继续？",layout.frames.len(),layout.extra.len())){return Err("未导入布局".into())}
                *l = layout;
            }
            38 => {
                self.s.auto_move = false;
                self.s.rules = import_rules(Path::new(s.trim_matches('"')))?
            }
            _ => {}
        }
        Ok(())
    }
}
fn import_rules(p: &Path) -> Result<String, String> {
    let value: serde_json::Value = serde_json::from_slice(&fs::read(p).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    let mut rules = vec![];
    let mut input = value
        .as_array()
        .or_else(|| value["Rules"].as_array())
        .ok_or("无法识别规则格式")?
        .clone();
    input.sort_by_key(|r| r["Priority"].as_i64().unwrap_or(0));
    for r in input {
        if r["IsEnabled"] == false {
            continue;
        }
        let to = r["Name"]
            .as_str()
            .filter(|n| !n.is_empty())
            .unwrap_or("导入");
        let name = r["NameContains"].as_str().unwrap_or("");
        let raw = r["Extensions"].as_str().unwrap_or("");
        for e in raw
            .split([',', ';', ' '])
            .filter(|e| raw.is_empty() || !e.is_empty())
        {
            let mut parts = vec![];
            if !e.is_empty() && !matches!(e, "*" | "*.*") {
                parts.push(format!("ext:{}", e.trim_start_matches(['*', '.'])))
            }
            if matches!(e, "*" | "*.*") {
                parts.push("ext:*".into());
            }
            if !name.is_empty() {
                parts.push(format!("name:{name}"))
            }
            if !parts.is_empty() {
                rules.push(format!("{} => {to}", parts.join(" & ")))
            }
        }
    }
    if rules.is_empty() {
        return Err("文件没有可导入的规则".into());
    }
    let result = rules.join("\n");
    parse_rules(&result)?;
    Ok(result)
}

#[test]
fn migration() {
    let p = std::env::temp_dir().join(format!("rf-import-{}-{}.json", std::process::id(), now()));
    fs::write(&p,r#"[{"Name":"办公资料","Priority":10,"Extensions":".doc, *.pdf","NameContains":"项目"},{"Name":"忽略","IsEnabled":false,"Extensions":".txt"},{"Name":"图片","Priority":2,"Extensions":"jpg"}]"#).unwrap();
    assert_eq!(
        import_rules(&p).unwrap(),
        "ext:jpg => 图片\next:doc & name:项目 => 办公资料\next:pdf & name:项目 => 办公资料"
    );
    fs::remove_file(&p).unwrap();
}
