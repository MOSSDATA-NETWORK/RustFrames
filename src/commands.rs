//! Read the last persisted profile. Live commands are handled by the Pro controller.
use super::*;
use serde_json::{json, Value};
pub fn revision(s: &Settings) -> String {
    use std::hash::{DefaultHasher, Hasher};
    let mut hash = DefaultHasher::new();
    hash.write(&serde_json::to_vec(s).unwrap_or_default());
    format!("{:016x}", hash.finish())
}
const COMMANDS: &[&str] = &[
    "status",
    "capabilities",
    "profile list",
    "profile get NAME",
    "settings get",
    "settings schema",
    "frame list",
    "frame get ID",
    "frame verify",
    "frame auto-roll status ID",
    "frame appearance get ID",
    "frame appearance schema",
    "note read ID",
    "note alarm list",
    "note alarm status ID",
    "tab list ID",
    "item list ID",
    "item list ID TAB",
    "portal status ID",
    "portal list ID",
    "plugin list",
    "plugin get ID",
    "layout list",
    "layout preview NAME",
    "layout get NAME",
    "layout monitors",
    "appearance list",
    "appearance status",
    "organizer status",
    "organizer preview",
    "organizer rule list",
    "log status",
];
pub fn run(args: &[String]) -> Option<i32> {
    let cmd: Vec<_> = args.iter().skip(1).map(String::as_str).collect();
    #[cfg(feature = "pro")]
    if cmd.contains(&"--input") {
        return Some(writes::send(&cmd));
    }
    if cfg!(feature = "pro")
        && matches!(
            cmd.as_slice(),
            [
                "frame",
                "show" | "hide" | "lock" | "unlock" | "roll" | "unroll",
                _
            ] | ["frame", "auto-roll", "enable" | "disable" | "inherit", _]
                | ["tab", "select", _, _]
        )
    {
        return None;
    }
    if !matches!(
        cmd.first().copied(),
        Some(
            "status"
                | "capabilities"
                | "settings"
                | "frame"
                | "note"
                | "tab"
                | "item"
                | "portal"
                | "plugin"
                | "layout"
                | "appearance"
                | "organizer"
                | "log"
                | "--help"
                | "--version"
        )
    ) && !matches!(cmd.as_slice(), ["profile", "list"] | ["profile", "get", _])
    {
        return None;
    }
    unsafe {
        windows_sys::Win32::System::Console::AttachConsole(
            windows_sys::Win32::System::Console::ATTACH_PARENT_PROCESS,
        );
    }
    let p = home().join("settings.json");
    let result = if matches!(
        cmd.as_slice(),
        ["--version"] | ["--help"] | ["capabilities"]
    ) {
        query(&cmd, &Settings::default())
    } else {
        load(&p)
            .map_err(|_| "配置不存在或不可读取，请先启动并保存设置")
            .and_then(|s| query(&cmd, &s))
    };
    let ok = result.is_ok();
    let out = match result {
        Ok(data) => {
            json!({"ok":true,"source":"saved","instance":tools::instance_name(),"data":data})
        }
        Err(e) => json!({"ok":false,"error":e}),
    };
    use std::io::Write;
    let _ = writeln!(std::io::stdout().lock(), "{out}");
    Some(if ok { 0 } else { 3 })
}
fn query(cmd: &[&str], s: &Settings) -> Result<Value, &'static str> {
    let l = &s.layout;
    let frame = |id: &str| {
        id.parse::<usize>()
            .ok()
            .and_then(|i| i.checked_sub(1))
            .and_then(|i| l.frames.get(i))
            .ok_or("无此分区")
    };
    let alarm = |f: &Frame| json!({"alarm":f.alarm,"repeat":f.repeat});
    let items = |f: Option<&Frame>| {
        let initialized = unsafe { CoInitializeEx(null(), COINIT_APARTMENTTHREADED as _) >= 0 };
        let list = scan(s, &mut Cache::new());
        if initialized {
            unsafe {
                CoUninitialize();
            }
        }
        let mut indices = (0..list.len())
            .filter(|&id| {
                let i = &list[id];
                match f {
                    Some(f) => {
                        i.group == f.group()
                            && f.portal.is_some() == i.portal
                            && (!i.portal || i.path.parent() == f.portal.as_deref())
                            && portal_accept(f, i)
                            && options::included(s, i)
                    }
                    None => !i.portal,
                }
            })
            .collect::<Vec<_>>();
        if let Some(f) = f.filter(|f| f.portal.is_some()) {
            portal::sort(&mut indices, &list, f);
        }
        indices.into_iter().map(|id|&list[id])
            .map(|i| json!({"path":i.path,"name":i.title,"group":i.group,"score":i.score,"reason":i.reason,"destination":organizer::destination(s,&i)}))
            .collect::<Vec<_>>()
    };
    let live = if cfg!(feature = "pro") {
        vec![
            "show",
            "hide",
            "refresh",
            "search",
            "theme 1..5",
            "profile NAME",
            "frame show ID",
            "frame hide ID",
            "frame lock ID",
            "frame unlock ID",
            "frame roll ID",
            "frame unroll ID",
            "frame auto-roll enable ID",
            "frame auto-roll disable ID",
            "frame auto-roll inherit ID",
            "tab select ID INDEX",
        ]
    } else {
        vec![]
    };
    let response = match cmd {
        ["--version"] => json!(env!("CARGO_PKG_VERSION")),
        ["--help"] | ["capabilities"] => {
            #[cfg(feature = "pro")]
            let writes = writes::COMMANDS;
            #[cfg(not(feature = "pro"))]
            let writes: &[&str] = &[];
            json!({"queries":COMMANDS, "live":live,"writes":writes})
        }
        ["status"] => {
            json!({"name":NAME, "version":env!("CARGO_PKG_VERSION"), "frames":l.frames.len(), "organize":s.organize,"profile":tools::name(),"revision":revision(s)})
        }
        ["profile", "list"] => json!(s.profiles.keys().collect::<Vec<_>>()),
        ["profile", "get", name] => json!(s.profiles.get(*name).ok_or("无此工作空间")?),
        ["settings", "get"] => json!(s),
        ["settings", "schema"] => json!({
            "writable":cfg!(feature="pro"),"boolean":["SingleClickToLaunch","DisableFrameScrollbars","EnablePortalWatermark"],
            "DefaultPortalView":["Details","Icons"],"AutoRollTime":[1,300],"AutoHideTime":[0,300],"FadeOutTime":[0,300],"FadeOutAlpha":[1,100]
        }),
        ["frame", "appearance", "schema"] => json!({
            "writable":cfg!(feature="pro"),"boolean":["BoldTitleText"],"FrameBorderThickness":[0,5],"IconSpacing":[0,40],
            "IconSize":["Default","Tiny","Small","Medium","Large","Huge"],"TitleTextSize":["Default","Small","Medium","Large"],
            "colors":["CustomColor","FrameBorderColor","TitleTextColor","TextColor"]
        }),
        ["frame", "list"] => {
            let list=l.frames.iter().enumerate().map(|(i,f)|json!({
                "id":i+1, "title":f.title, "hidden":f.hidden, "locked":f.locked, "collapsed":f.collapsed
            })).collect::<Vec<_>>();
            json!(list)
        }
        ["frame", "get", id] => json!(frame(id)?),
        ["frame", "appearance", "get", id] => {
            let f = frame(id)?;
            let (icon, spacing) = f.metrics(l);
            json!({"style":f.style,"background":f.tint,"theme":f.theme.unwrap_or(l.theme)+1,"icon":icon,"spacing":spacing,"center_title":f.center_title,"show_count":!f.hide_count})
        }
        ["frame", "verify"] => {
            json!({"unavailable":l.extra.iter().filter(|p|!p.exists()).collect::<Vec<_>>()})
        }
        ["frame", "auto-roll", "status", id] => {
            let f = frame(id)?;
            json!({"enabled":f.rolls(l),"override":f.auto_roll, "delay":s.roll_delay})
        }
        ["note", "read", id] => {
            json!({"text":frame(id)?.note.as_ref().ok_or("无此便签")?,"profile":tools::name(),"revision":revision(s)})
        }
        ["note", "alarm", "list"] => {
            let list = l
                .frames
                .iter()
                .enumerate()
                .filter(|(_, f)| f.note.is_some() && f.alarm > 0)
                .map(|(i, f)| json!({"id":i+1, "alarm":alarm(f)}))
                .collect::<Vec<_>>();
            json!(list)
        }
        ["note", "alarm", "status", id] => alarm(frame(id)?),
        ["tab", "list", id] => {
            let f = frame(id)?;
            json!({"base":f.title, "tabs":f.tabs, "labels":f.tab_labels, "active":f.active})
        }
        ["portal", "status", id] => {
            let f = frame(id)?;
            json!({"path":f.portal.as_ref().ok_or("无此映射")?, "filter":f.portal_filter, "details":f.details})
        }
        ["item", "list", id, tab] => {
            let mut f = frame(id)?.clone();
            f.active = tab
                .parse()
                .ok()
                .filter(|n| *n <= f.tabs.len() && f.ordinary())
                .ok_or("无此标签")?;
            json!(items(Some(&f)))
        }
        ["portal", "list", id] | ["item", "list", id] => {
            let f = frame(id)?;
            if cmd[0] == "portal" && f.portal.is_none() {
                return Err("无此映射");
            }
            json!(items(Some(f)))
        }
        ["plugin", "get", id] => json!(frame(id)?.widget.as_ref().ok_or("无此组件")?),
        ["plugin", "list"] => json!(l
            .frames
            .iter()
            .filter_map(|f| f.widget.as_ref())
            .collect::<Vec<_>>()),
        ["layout", "list"] => json!(s.snapshots.keys().collect::<Vec<_>>()),
        ["layout", "preview" | "get", name] => json!(s.snapshots.get(*name).ok_or("无此快照")?),
        ["layout", "monitors"] => json!(unsafe { shell::topology() }),
        ["appearance", "list"] => json!(THEMES),
        ["appearance", "status"] => {
            json!({"theme":l.theme+1, "interface":s.interface_mode, "icon":l.icon, "alpha":l.alpha})
        }
        ["organizer", "status"] => {
            json!({"enabled":s.organize, "watch":s.watch, "auto_move":s.auto_move})
        }
        ["organizer", "rule", "list"] => json!(s.rules.lines().collect::<Vec<_>>()),
        ["organizer", "preview"] => json!(items(None)),
        ["log", "status"] => json!({"enabled":s.diagnostics}),
        _ => return Err("未知命令，请使用 --help"),
    };
    Ok(response)
}
#[test]
fn command_bounds() {
    let mut s = Settings::default();
    s.layout.frames.push(Frame::new("工作"));
    assert!(query(&["frame", "get", "0"], &s).is_err());
    assert!(query(&["note", "read", "1"], &s).is_err());
    assert_eq!(query(&["frame", "list"], &s).unwrap()[0]["title"], "工作");
    assert_eq!(query(&["frame", "get", "1"], &s).unwrap()["title"], "工作");
}
