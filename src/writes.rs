//! Pro commands use one revision for the persisted instance. Mutations are applied
//! on the window thread so checking a revision and committing cannot interleave.
use super::*;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use windows_sys::Win32::System::{DataExchange::COPYDATASTRUCT, Threading::*};
const TAG: usize = 0x52465731;
const LIMIT: usize = 65536;
pub const COMMANDS: &[&str] = &[
    "note append ID",
    "note replace ID",
    "note alarm set ID",
    "note alarm clear ID",
    "note alarm snooze ID",
    "note alarm postpone ID",
    "frame create",
    "frame rename ID",
    "frame move ID",
    "frame resize ID",
    "frame appearance set ID",
    "item rename ID",
    "item reorder ID",
    "item move",
    "item remove ID",
    "tab add ID",
    "tab rename ID",
    "tab move ID",
    "tab select ID",
    "tab remove ID",
    "portal view ID",
    "portal filter ID",
    "portal home ID",
    "portal navigate ID",
    "settings set",
    "layout save",
    "layout apply NAME",
    "profile create NAME",
    "profile rename OLD NEW",
    "profile switch NAME",
];
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    args: Vec<String>,
    input: Value,
}
fn label(v: &Value) -> Option<&str> {
    v.as_str().map(str::trim).filter(|s| {
        !s.is_empty() && s.len() <= 256 && !s.chars().any(char::is_control) && !s.contains("=>")
    })
}
fn index(v: &Value) -> Option<usize> {
    usize::try_from(v.as_u64()?).ok()
}
fn num(v: &Value, min: i32, max: i32) -> Option<i32> {
    i32::try_from(v.as_i64()?)
        .ok()
        .filter(|n| (min..=max).contains(n))
}
fn valid_name(name: &str) -> bool {
    label(&Value::String(name.into())) == Some(name)
}
fn apply(s: &mut Settings, cmd: &[&str], v: &Value) -> Option<()> {
    let l = &mut s.layout;
    match cmd {
        ["layout", "save"] => {
            let name = label(&v["name"])?;
            if s.snapshots.contains_key(name) && v["overwrite"] != true {
                return None;
            }
            s.snapshots.insert(name.into(), (l.clone(), s.organize));
        }
        ["layout", "apply", name] => {
            let (layout, organize) = s.snapshots.get(*name)?;
            *l = layout.clone();
            s.organize = *organize;
            s.auto_move = false;
        }
        ["profile", "create", name] if valid_name(name) && !s.profiles.contains_key(*name) => {
            s.profiles.insert(name.to_string(), l.clone());
        }
        ["profile", "rename", from, to] if valid_name(to) && !s.profiles.contains_key(*to) => {
            if parse_rules(&s.auto_profiles)
                .ok()?
                .iter()
                .any(|(_, x)| x == from)
            {
                return None;
            }
            let value = s.profiles.remove(*from)?;
            s.profiles.insert(to.to_string(), value);
        }
        ["profile", "switch", name] => {
            *l = s.profiles.get(*name)?.clone();
            s.auto_move = false;
        }
        ["settings", "set"] => {
            let fields = v["values"].as_object()?;
            if fields.is_empty() {
                return None;
            }
            for (key, value) in fields {
                match key.as_str() {
                    "SingleClickToLaunch" => s.single_click = value.as_bool()?,
                    "DisableFrameScrollbars" => l.hide_scrollbars = value.as_bool()?,
                    "EnablePortalWatermark" => l.portal_watermark = value.as_bool()?,
                    "DefaultPortalView" => {
                        s.portal_details = match value.as_str()? {
                            "Details" => true,
                            "Icons" => false,
                            _ => return None,
                        }
                    }
                    "AutoRollTime" => s.roll_delay = num(value, 1, 300)? as u32 * 1000,
                    "AutoHideTime" => s.hide_after = num(value, 0, 300)? as u32,
                    "FadeOutTime" => s.fade_after = num(value, 0, 300)? as u32,
                    "FadeOutAlpha" => s.fade_percent = num(value, 1, 100)? as u32,
                    _ => return None,
                }
            }
        }
        ["frame", "create"] => {
            let name = label(v.get("title").or_else(|| v.get("name"))?)?;
            if l.frames.len() >= 256
                || l.frames
                    .iter()
                    .any(|f| f.title == name || f.tabs.iter().any(|t| t == name))
            {
                return None;
            }
            let mut frame = Frame::new(name);
            match v.get("type").map_or(Some("Data"), Value::as_str)? {
                "Data" => {}
                "Note" => {
                    frame.note = Some(match v.get("text") {
                        Some(value) => value.as_str()?.into(),
                        None => String::new(),
                    })
                }
                _ => return None,
            }
            l.frames.push(frame);
        }
        [.., id] => {
            let i = id.parse::<usize>().ok()?.checked_sub(1)?;
            let name_taken = |name: &str| {
                l.frames
                    .iter()
                    .any(|f| f.title == name || f.tabs.iter().any(|t| t == name))
            };
            if matches!(cmd, ["tab", "add", _]) && name_taken(label(&v["name"])?) {
                return None;
            }
            let f = l.frames.get_mut(i)?;
            match cmd {
                ["note", op @ ("append" | "replace"), _] => {
                    let note = f.note.as_mut()?;
                    let text = v["text"].as_str()?;
                    if *op == "replace" {
                        note.clear()
                    }
                    if note.len() + text.len() > 1024 * 1024 {
                        return None;
                    }
                    note.push_str(text);
                }
                ["note", "alarm", action, _] if f.note.is_some() => match *action {
                    "set" => {
                        (f.alarm, f.repeat) = pro::alarm(v["schedule"].as_str()?).ok()?;
                    }
                    "clear" => {
                        f.alarm = 0;
                        f.repeat = 0;
                    }
                    "snooze" | "postpone" if f.alarm != 0 => {
                        let base = if *action == "snooze" {
                            now()
                        } else {
                            f.alarm.max(now())
                        };
                        f.alarm = base.checked_add(num(&v["minutes"], 1, 525600)? as u64 * 60)?;
                    }
                    _ => return None,
                },
                ["frame", "rename", _] => f.caption = Some(label(&v["name"])?.into()),
                ["frame", op @ ("move" | "resize"), _] if !f.locked && !f.collapsed => {
                    let mut pos = f.pos.unwrap_or([24, 24, 380, 200]);
                    if *op == "move" {
                        pos[0] = num(&v["x"], -100000, 100000)?;
                        pos[1] = num(&v["y"], -100000, 100000)?;
                        f.dock = 0;
                    } else {
                        pos[2] = num(&v["width"], 246, 16384)?;
                        pos[3] = num(&v["height"], 100, 16384)?;
                    }
                    f.pos = Some(pos);
                }
                ["frame", "appearance", "set", _] => {
                    let values = v["values"].as_object()?;
                    if values.is_empty() {
                        return None;
                    }
                    for (key, value) in values {
                        match key.as_str() {
                            "BoldTitleText" => f.style.bold = value.as_bool()?,
                            "FrameBorderThickness" => {
                                f.style.border = Some(num(value, 0, 5)? as u8)
                            }
                            "IconSpacing" => f.style.spacing = Some(num(value, 0, 40)?),
                            "IconSize" => {
                                f.style.icon = match value.as_str()? {
                                    "Tiny" => Some(20),
                                    "Small" => Some(32),
                                    "Medium" => Some(40),
                                    "Large" => Some(64),
                                    "Huge" => Some(96),
                                    "Default" => None,
                                    _ => return None,
                                }
                            }
                            "TitleTextSize" => {
                                f.style.title_size = match value.as_str()? {
                                    "Small" => Some(12),
                                    "Medium" => Some(15),
                                    "Large" => Some(19),
                                    "Default" => None,
                                    _ => return None,
                                }
                            }
                            "CustomColor" | "FrameBorderColor" | "TitleTextColor" | "TextColor" => {
                                let c = if value == "Default" {
                                    None
                                } else {
                                    Some(crate::import::color(value)?)
                                };
                                match key.as_str() {
                                    "CustomColor" => f.tint = c,
                                    "FrameBorderColor" => f.style.border_color = c,
                                    "TitleTextColor" => f.style.title_color = c,
                                    _ => f.style.text_color = c,
                                }
                            }
                            _ => return None,
                        }
                    }
                }
                ["portal", op, _] if f.portal.is_some() => match *op {
                    "view" => {
                        f.details = match v["view"].as_str()? {
                            "Details" => true,
                            "Icons" => false,
                            _ => return None,
                        }
                    }
                    "filter" => f.portal_filter = v["filter"].as_str()?.into(),
                    "home" => f.portal = Some(f.portal_home.clone()?),
                    "navigate" => {
                        let root = f.portal_home.as_ref().or(f.portal.as_ref())?.clone();
                        let child = Path::new(v["path"].as_str()?);
                        if !child
                            .components()
                            .all(|c| matches!(c, std::path::Component::Normal(_)))
                        {
                            return None;
                        }
                        let dir = root.join(child);
                        if !evidence::local_path(&dir)
                            || !dir.is_dir()
                            || !dir
                                .canonicalize()
                                .ok()?
                                .starts_with(root.canonicalize().ok()?)
                        {
                            return None;
                        }
                        f.portal_home = Some(root);
                        f.portal = Some(dir);
                    }
                    _ => return None,
                },
                ["tab", op, _] if f.ordinary() => {
                    if *op == "add" {
                        if f.tabs.len() >= 999 {
                            return None;
                        }
                        f.tabs.push(label(&v["name"])?.into());
                        f.active = f.tabs.len();
                        return Some(());
                    }
                    let row = index(&v["index"])?;
                    if row > f.tabs.len() {
                        return None;
                    }
                    if *op == "select" {
                        f.active = row;
                        return Some(());
                    }
                    let src = row.checked_sub(1)?;
                    let key = f.tabs[src].clone();
                    match *op {
                        "rename" => {
                            f.tab_labels.insert(key, label(&v["name"])?.into());
                        }
                        "move" => {
                            let dst = index(&v["to"])?.checked_sub(1)?;
                            if dst >= f.tabs.len() {
                                return None;
                            }
                            let active = f.group().to_string();
                            f.tabs.remove(src);
                            f.tabs.insert(dst, key);
                            f.active = f
                                .tabs
                                .iter()
                                .position(|n| *n == active)
                                .map_or(0, |n| n + 1);
                        }
                        "remove" => {
                            if f.locked || v["detach"] != true {
                                return None;
                            }
                            let mut new = Frame::new(&key);
                            new.caption = f.tab_labels.remove(&key);
                            f.tabs.remove(src);
                            if f.active == row {
                                f.active = 0
                            } else if f.active > row {
                                f.active -= 1
                            }
                            l.frames.push(new);
                        }
                        _ => return None,
                    }
                }
                _ => return None,
            }
        }
        _ => return None,
    }
    Some(())
}
fn edit_item(s: &mut Settings, cmd: &[&str], v: &Value, items: &[Item]) -> Option<()> {
    let (op, src) = match cmd {
        ["item", op @ ("rename" | "reorder" | "remove"), id] => (*op, id.parse::<usize>().ok()?),
        ["item", "move"] => ("move", index(&v["from"])?),
        _ => return None,
    };
    let source = s.layout.frames.get(src.checked_sub(1)?)?;
    if !source.ordinary() || source.locked || source.generated {
        return None;
    }
    let path = PathBuf::from(v["path"].as_str()?);
    let mut visible = items
        .iter()
        .filter(|i| !i.portal && i.group == source.group() && options::included(s, i))
        .map(|i| i.path.clone())
        .collect::<Vec<_>>();
    let at = visible.iter().position(|p| p == &path)?;
    let l = &mut s.layout;
    match op {
        "rename" => {
            l.aliases.insert(path, label(&v["name"])?.into());
        }
        "move" => {
            let dest = l.frames.get(index(&v["to"])?.checked_sub(1)?)?;
            if !dest.ordinary() || dest.locked || dest.generated {
                return None;
            }
            l.manual.insert(path, dest.group().to_string());
        }
        "reorder" => {
            let to = index(&v["to"])?;
            if to >= visible.len() {
                return None;
            }
            visible.remove(at);
            visible.insert(to, path);
            let affected = visible.iter().collect::<std::collections::HashSet<_>>();
            l.order.retain(|p| !affected.contains(p));
            l.order.extend(visible);
        }
        "remove" => {
            if !l.manual.contains_key(&path) && !l.extra.contains(&path) {
                return None;
            }
            l.manual.remove(&path);
            l.aliases.remove(&path);
            l.extra.retain(|p| p != &path);
            l.order.retain(|p| p != &path);
        }
        _ => return None,
    }
    Some(())
}
fn candidate(s: &Settings, r: &Request, items: &[Item]) -> Result<Settings, isize> {
    if r.input["profile"] != tools::name() || r.input["revision"] != commands::revision(s) {
        return Err(2);
    }
    let mut next = s.clone();
    let args = r.args.iter().map(String::as_str).collect::<Vec<_>>();
    if args.first() == Some(&"item") {
        edit_item(&mut next, &args, &r.input, items)
    } else {
        apply(&mut next, &args, &r.input)
    }
    .ok_or(3isize)?;
    Ok(next)
}
pub unsafe fn receive(app: &mut App, l: isize) -> isize {
    if l == 0
        || app.smoke
        || app.shutdown
        || app.options.is_some()
        || app.editor.is_some()
        || app.drag.is_some()
        || app.pro.previous.is_some()
    {
        return 4;
    }
    // WM_COPYDATA supplies a system-marshalled buffer valid only during this call.
    let packet = &*(l as *const COPYDATASTRUCT);
    if packet.dwData != TAG
        || packet.lpData.is_null()
        || !(1..=LIMIT).contains(&(packet.cbData as usize))
    {
        return 3;
    }
    let Ok(req) = serde_json::from_slice::<Request>(std::slice::from_raw_parts(
        packet.lpData.cast(),
        packet.cbData as usize,
    )) else {
        return 3;
    };
    let next = match candidate(&app.s, &req, &app.items) {
        Ok(s) => s,
        Err(e) => return e,
    };
    let dir = home();
    if !load(&dir.join("settings.json"))
        .is_ok_and(|disk| commands::revision(&disk) == commands::revision(&app.s))
    {
        return 2;
    }
    if model::save(&dir, &next).is_err() {
        return 5;
    }
    app.checkpoint();
    app.s = next;
    app.configure_idle();
    app.after_edit();
    1
}
unsafe fn same_binary(hwnd: HWND) -> bool {
    let mut pid = 0;
    GetWindowThreadProcessId(hwnd, &mut pid);
    let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
    if h.is_null() {
        return false;
    }
    let mut path = vec![0u16; 32768];
    let mut size = path.len() as u32;
    let ok = QueryFullProcessImageNameW(h, 0, path.as_mut_ptr(), &mut size);
    CloseHandle(h);
    ok != 0
        && std::env::current_exe()
            .is_ok_and(|exe| exe == Path::new(&String::from_utf16_lossy(&path[..size as usize])))
}
fn dispatch(cmd: &[&str]) -> Result<(), &'static str> {
    use std::io::Read;
    let [args @ .., "--input", path] = cmd else {
        return Err("需要在命令末尾指定 --input 文件或标准输入 -");
    };
    let mut bytes = Vec::new();
    let input: Box<dyn Read> = if *path == "-" {
        Box::new(std::io::stdin())
    } else {
        Box::new(fs::File::open(path).map_err(|_| "打不开输入文件")?)
    };
    input
        .take(LIMIT as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "读取失败")?;
    if bytes.len() > LIMIT {
        return Err("输入超出 64 KiB");
    }
    let req = Request {
        args: args.iter().map(|s| s.to_string()).collect(),
        input: serde_json::from_slice(bytes.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(&bytes))
            .map_err(|_| "需要 UTF-8 JSON")?,
    };
    let mut data = serde_json::to_vec(&req).map_err(|_| "输入无效")?;
    if data.len() > LIMIT {
        return Err("请求超出 64 KiB");
    }
    let packet = COPYDATASTRUCT {
        dwData: TAG,
        cbData: data.len() as u32,
        lpData: data.as_mut_ptr().cast(),
    };
    let mut result = 0;
    unsafe {
        let h = FindWindowW(wide(MCLASS).as_ptr(), title().as_ptr());
        if h.is_null() || !same_binary(h) {
            return Err("请先启动同一路径的 Pro 实例");
        }
        if SendMessageTimeoutW(
            h,
            WM_COPYDATA,
            0,
            &packet as *const _ as isize,
            SMTO_ABORTIFHUNG | SMTO_BLOCK,
            5000,
            &mut result,
        ) == 0
        {
            return Err("未收到保存结果，请先重新查询状态");
        }
    }
    match result {
        1 => Ok(()),
        2 => Err("配置版本冲突，请重新读取 profile 和 revision"),
        3 => Err("命令、参数或目标无效"),
        5 => Err("未能保存配置"),
        _ => Err("实例忙或自动工作空间已激活"),
    }
}
pub fn send(cmd: &[&str]) -> i32 {
    use std::io::Write;
    unsafe {
        windows_sys::Win32::System::Console::AttachConsole(
            windows_sys::Win32::System::Console::ATTACH_PARENT_PROCESS,
        );
    }
    let result = dispatch(cmd);
    let out = match result {
        Ok(()) => json!({"ok":true,"source":"live"}),
        Err(e) => json!({"ok":false,"error":e}),
    };
    let _ = writeln!(std::io::stdout().lock(), "{out}");
    if result.is_ok() {
        0
    } else {
        3
    }
}
#[test]
fn conflict_and_atomicity() {
    let mut s = Settings::default();
    s.layout.frames.push(Frame {
        note: Some("a".into()),
        ..Frame::new("Note")
    });
    let r = Request {
        args: vec!["note".into(), "append".into(), "1".into()],
        input: json!({"profile":tools::name(),"revision":commands::revision(&s),"text":"补充"}),
    };
    let next = candidate(&s, &r, &[]).unwrap();
    assert_eq!(next.layout.frames[0].note.as_deref(), Some("a补充"));
    assert_eq!(candidate(&next, &r, &[]).unwrap_err(), 2);
    let r = Request {
        args: vec!["settings".into(), "set".into()],
        input: json!({"profile":tools::name(),"revision":commands::revision(&s),"values":{"SingleClickToLaunch":true,"Unknown":true}}),
    };
    assert_eq!(candidate(&s, &r, &[]).unwrap_err(), 3);
    assert!(!s.single_click);
}
#[test]
fn item_edits_only_change_references() {
    let mut s = Settings::default();
    s.layout.frames = vec![Frame::new("A"), Frame::new("B")];
    let items = ["a.txt", "b.txt"].map(|name| Item {
        path: PathBuf::from(name),
        group: "A".into(),
        ..Default::default()
    });
    s.layout.extra = items.iter().map(|i| i.path.clone()).collect();
    edit_item(
        &mut s,
        &["item", "rename", "1"],
        &json!({"path":"a.txt","name":"label"}),
        &items,
    )
    .unwrap();
    assert_eq!(s.layout.aliases[Path::new("a.txt")], "label");
    edit_item(
        &mut s,
        &["item", "reorder", "1"],
        &json!({"path":"b.txt","to":0}),
        &items,
    )
    .unwrap();
    assert_eq!(s.layout.order[0], Path::new("b.txt"));
    assert!(edit_item(
        &mut s,
        &["item", "move"],
        &json!({"from":1,"to":2,"path":"unknown"}),
        &items
    )
    .is_none());
    edit_item(
        &mut s,
        &["item", "move"],
        &json!({"from":1,"to":2,"path":"a.txt"}),
        &items,
    )
    .unwrap();
    assert_eq!(s.layout.manual[Path::new("a.txt")], "B");
    edit_item(
        &mut s,
        &["item", "remove", "1"],
        &json!({"path":"b.txt"}),
        &items,
    )
    .unwrap();
    assert_eq!(s.layout.extra, [PathBuf::from("a.txt")]);
}
#[test]
fn guarded_tab_changes() {
    let mut s = Settings::default();
    s.layout.frames.push(Frame::new("A"));
    for name in ["B", "C"] {
        apply(&mut s, &["tab", "add", "1"], &json!({"name":name})).unwrap();
    }
    apply(&mut s, &["tab", "move", "1"], &json!({"index":1,"to":2})).unwrap();
    assert_eq!(s.layout.frames[0].group(), "C");
    assert!(apply(&mut s, &["tab", "remove", "1"], &json!({"index":1})).is_none());
    apply(
        &mut s,
        &["tab", "remove", "1"],
        &json!({"index":1,"detach":true}),
    )
    .unwrap();
    assert!(s.layout.accepts("C"));
    assert_eq!(s.layout.frames[1].title, "C");
}
