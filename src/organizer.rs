use super::*;
#[derive(Default)]
pub struct Draft {
    pub rules: Vec<String>,
    pub items: Vec<Item>,
    pub overrides: std::collections::BTreeMap<PathBuf, String>,
}
unsafe fn value(h: HWND) -> String {
    let mut b = vec![0; GetWindowTextLengthW(h) as usize + 1];
    GetWindowTextW(h, b.as_mut_ptr(), b.len() as _);
    decode(&b).trim().into()
}
unsafe fn set(h: HWND, s: &str) {
    if matches!(GetDlgCtrlID(h), 53 | 55) {
        let n = SendMessageW(h, CB_FINDSTRINGEXACT, usize::MAX, wide(s).as_ptr() as _);
        SendMessageW(h, CB_SETCURSEL, n as usize, 0);
        redraw(h);
    } else {
        SetWindowTextW(h, wide(s).as_ptr());
    }
}
pub fn destination<'a>(s: &Settings, i: &'a Item) -> Option<&'a str> {
    if s.layout.accepts(&i.group)
        && (i.matched_rule
            || i.reason == "本次指定"
            || s.layout.manual.contains_key(&i.path)
            || s.layout.extra.contains(&i.path))
    {
        Some(&i.group)
    } else {
        None
    }
}
fn preview(
    items: &[Item],
    s: &Settings,
    rules: &[String],
    overrides: &std::collections::BTreeMap<PathBuf, String>,
) -> Vec<Item> {
    let parsed = effective_rules(s, &rules.join("\n"));
    items
        .iter()
        .map(|i| {
            let mut it = classify(&i.path, i.key.clone(), i.dir, &parsed, s);
            if let Some(g) = overrides.get(&it.path) {
                it.group = g.clone();
                it.reason = "本次指定".into();
                it.score = 100
            }
            it
        })
        .collect()
}
impl App {
    pub unsafe fn organizer(&mut self) {
        if let Some(e) = &self.editor {
            SetForegroundWindow(e.hw);
            return;
        }
        let area = desktop::work(&rect_of(self.hub));
        let scale = (GetDpiForSystem() as f32 / 96.)
            .min((area.right - area.left - 24) as f32 / 850.)
            .min((area.bottom - area.top - 70) as f32 / 553.);
        let px = |n: i32| (n as f32 * scale).round() as i32;
        let [x, y, w, hh] = ui::dialog_position(area, 850, 553, scale);
        let h = CreateWindowExW(
            WS_EX_APPWINDOW | WS_EX_COMPOSITED,
            wide(ECLASS).as_ptr(),
            wide(format!("{NAME}   ·   桌面整理规则与预览")).as_ptr(),
            WS_CAPTION | WS_SYSMENU | WS_CLIPCHILDREN,
            x,
            y,
            w,
            hh,
            null_mut(),
            null_mut(),
            instance(),
            null(),
        );
        if h.is_null() {
            message("无法创建规则窗口");
            return;
        }
        let custom = self.g.prefs.contrast.is_none();
        ui::attach(h, ui::RULES, scale, custom);
        let font = ui::dialog_font(h, scale);
        let control = |id: usize, class: &str, label: &str, style: u32, x, y, w, hh| {
            let (x, w) = if x < 400 {
                (x + 12, w - 16)
            } else {
                (x + 9, w)
            };
            let (x, y, w, hh) = if class == "EDIT" || class == "LISTBOX" {
                (x + 6, y + 4, w - 12, hh - 8)
            } else {
                (x, y, w, hh)
            };
            let (x, y) = if y >= 480 { (x, y + 18) } else { (x, y) };
            let c = CreateWindowExW(
                0,
                wide(class).as_ptr(),
                wide(if class == "EDIT" { label } else { tr(label) }).as_ptr(),
                WS_CHILD | WS_VISIBLE | if custom { style & !WS_BORDER } else { style },
                px(x),
                px(y),
                px(w),
                px(hh),
                h,
                id as _,
                instance(),
                null(),
            );
            SendMessageW(c, WM_SETFONT, font as _, 1);
            if custom && matches!(class, "BUTTON" | "COMBOBOX") {
                ui::button(c, scale);
            }
            c
        };
        let button = |id, label, x, y, w| control(id, "BUTTON", label, WS_TABSTOP, x, y, w, 34);
        let label = |text, x, y, w| {
            control(
                if y >= 480 {
                    0
                } else if y < 30 {
                    57
                } else {
                    59
                },
                "STATIC",
                text,
                0,
                x,
                if y < 30 { y + 5 } else { y },
                w,
                23,
            )
        };
        let entry = |id, x, y, w| {
            control(
                id,
                "EDIT",
                "",
                WS_BORDER | ES_AUTOHSCROLL as u32 | WS_TABSTOP,
                x,
                y,
                w,
                28,
            )
        };
        let list = |id, x, y, w, hh| {
            control(
                id,
                "LISTBOX",
                "",
                WS_BORDER | WS_VSCROLL | WS_TABSTOP | (LBS_NOTIFY | LBS_NOINTEGRALHEIGHT) as u32,
                x,
                y,
                w,
                hh,
            )
        };
        label("分类规则    ·    从上到下匹配", 18, 18, 370);
        list(50, 18, 48, 370, 180);
        button(61, "上移", 18, 237, 84);
        button(62, "下移", 112, 237, 84);
        button(63, "删除", 206, 237, 84);
        button(64, "清空输入", 300, 237, 88);
        label("条件类型", 18, 287, 115);
        label("匹配值（如 pdf、游戏、办公）", 155, 287, 233);
        let combo = control(
            51,
            "COMBOBOX",
            "",
            CBS_DROPDOWNLIST as u32 | WS_VSCROLL | WS_TABSTOP,
            18,
            311,
            125,
            200,
        );
        for key in [
            "名称包含",
            "扩展名",
            "文件夹名称",
            "程序目标",
            "所在路径",
            "识别分类",
            "组合表达式",
        ] {
            SendMessageW(combo, CB_ADDSTRING, 0, wide(key).as_ptr() as _);
        }
        SendMessageW(combo, CB_SETCURSEL, 0, 0);
        let input = entry(52, 155, 311, 233);
        label("目标分区", 18, 355, 370);
        let picker = |id, x, w| {
            let c = control(
                id,
                "COMBOBOX",
                "",
                CBS_DROPDOWNLIST as u32 | WS_VSCROLL | WS_TABSTOP,
                x,
                379,
                w,
                170,
            );
            for target in self.s.layout.targets() {
                SendMessageW(c, CB_ADDSTRING, 0, wide(target).as_ptr() as _);
            }
            SendMessageW(c, CB_SETCURSEL, 0, 0);
        };
        picker(53, 18, 370);
        button(65, "添加规则", 18, 418, 180);
        button(66, "更新选中规则", 208, 418, 180);
        label("预览    ·    匹配项目与保留项目", 412, 18, 404);
        list(54, 412, 48, 400, 298);
        label("修正选中项目的分类", 412, 355, 400);
        picker(55, 412, 400);
        button(67, "指定分区", 412, 418, 191);
        button(68, "撤销本次指定", 613, 418, 199);
        label("确认后按规则添加引用，不隐藏桌面图标。", 18, 490, 430);
        button(2, "取消", 520, 483, 128);
        button(1, "确认应用", 660, 483, 152);
        self.draft = Draft {
            rules: self
                .s
                .rules
                .lines()
                .filter(|s| !s.trim().is_empty())
                .map(String::from)
                .collect(),
            items: self.items.iter().filter(|i| !i.portal).cloned().collect(),
            ..Default::default()
        };
        self.editor = Some(Editor {
            hw: h,
            edit: input,
            index: 0,
            path: PathBuf::new(),
            kind: 39,
        });
        self.rule_event(0);
        ui::show(h);
    }
    pub unsafe fn rule_event(&mut self, id: usize) {
        let Some(e) = self.editor.as_ref().filter(|e| e.kind == 39) else {
            return;
        };
        let child = |i| GetDlgItem(e.hw, i);
        let sel = |i| SendMessageW(child(i), LB_GETCURSEL, 0, 0) as usize;
        let mut j = sel(50);
        let row = sel(54);
        let draft = &mut self.draft;
        let keys = ["name:", "ext:", "dir:", "target:", "path:", "category:", ""];
        match id {
            50 => {
                if let Some((k, v)) = draft.rules.get(j).and_then(|s| s.split_once("=>")) {
                    let n = if k.contains('&') {
                        6
                    } else {
                        keys.iter().position(|p| k.starts_with(p)).unwrap_or(6)
                    };
                    SendMessageW(child(51), CB_SETCURSEL, n, 0);
                    set(child(52), k[keys[n].len()..].trim());
                    set(child(53), v.trim())
                }
                return;
            }
            54 => {
                if let Some(i) = draft.items.get(row) {
                    set(child(55), &i.group)
                }
                return;
            }
            61 | 62 if j < draft.rules.len() => {
                let pos = if id == 61 {
                    j.saturating_sub(1)
                } else {
                    (j + 1).min(draft.rules.len() - 1)
                };
                draft.rules.swap(j, pos);
                j = pos
            }
            63 if j < draft.rules.len() => {
                draft.rules.remove(j);
            }
            64 => {
                for i in [52, 53] {
                    set(child(i), "")
                }
                return;
            }
            65 | 66 => {
                let k = SendMessageW(child(51), CB_GETCURSEL, 0, 0) as usize;
                let name = value(child(52));
                let dest = value(child(53));
                let text = format!("{}{} => {}", keys.get(k).unwrap_or(&""), name, dest);
                if name.is_empty()
                    || name.starts_with('#')
                    || !self.s.layout.accepts(&dest)
                    || name.contains("=>")
                    || parse_rules(&text).is_err()
                {
                    message("请填写匹配条件和目标分区。");
                    return;
                }
                if id == 65 {
                    draft.rules.push(text);
                    j = draft.rules.len() - 1
                } else if let Some(r) = draft.rules.get_mut(j) {
                    *r = text
                } else {
                    message("请先选择规则。");
                    return;
                }
            }
            67 | 68 => {
                if let Some(i) = draft.items.get(row) {
                    let group = value(child(55));
                    if id == 68 {
                        draft.overrides.remove(&i.path);
                    } else if self.s.layout.accepts(&group) {
                        draft.overrides.insert(i.path.clone(), group);
                    }
                }
            }
            _ => {}
        }
        draft.items = preview(&draft.items, &self.s, &draft.rules, &draft.overrides);
        for (id, index, entries) in [
            (50, j, draft.rules.clone()),
            (
                54,
                row,
                draft
                    .items
                    .iter()
                    .map(|i| match destination(&self.s, i) {
                        Some(target) => format!("{}   →   {}    [{}]", i.title, target, i.reason),
                        None if i.matched_rule => {
                            format!("{}   ·   保留原位（分区不存在）", i.title)
                        }
                        None => format!("{}   ·   保留原位（识别为{}）", i.title, i.group),
                    })
                    .collect(),
            ),
        ] {
            let c = child(id);
            SendMessageW(c, WM_SETREDRAW, 0, 0);
            SendMessageW(c, LB_RESETCONTENT, 0, 0);
            for text in entries {
                SendMessageW(c, LB_ADDSTRING, 0, wide(text).as_ptr() as _);
            }
            SendMessageW(c, LB_SETCURSEL, index, 0);
            SendMessageW(c, WM_SETREDRAW, 1, 0);
            redraw(c)
        }
    }
}
#[test]
fn rules_require_an_existing_target() {
    let mut s = Settings::default();
    s.organize = true;
    let input = [
        "幻兽帕鲁.lnk",
        "Microsoft Word.lnk",
        "逆战.lnk",
        "项目资料",
        "个人.pdf",
    ]
    .map(|name| Item {
        path: name.into(),
        dir: name == "项目资料",
        ..Default::default()
    });
    let rules = [
        "category:游戏 => 休闲",
        "category:办公 => 工作",
        "dir:* => 工作",
    ]
    .map(String::from);
    let items = preview(&input, &s, &rules, &Default::default());
    assert!(items.iter().all(|i| !options::included(&s, i)));
    assert!(s.layout.frames.is_empty());
    s.layout.ensure("休闲");
    s.layout.ensure("工作");
    s.layout.ensure("文档");
    let destinations = items.iter().map(|i| destination(&s, i)).collect::<Vec<_>>();
    assert_eq!(
        destinations,
        vec![Some("休闲"), Some("工作"), Some("休闲"), Some("工作"), None]
    );
    assert!(!options::included(&s, &items[4]));
    s.organize = false;
    assert!(items.iter().all(|i| !options::included(&s, i)));
}
#[test]
fn dry_run() {
    let s = Settings::default();
    let list = [classify(
        Path::new("项目.docx"),
        String::new(),
        false,
        &[],
        &s,
    )];
    let out = preview(&list, &s, &["ext:docx => 合同".into()], &Default::default());
    assert_eq!(out[0].group, "合同");
    assert_eq!(list[0].group, "文档")
}
