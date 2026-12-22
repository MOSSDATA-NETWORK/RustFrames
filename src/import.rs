//! Import only non-executable frame data. Never evaluate commands from another profile.
use super::*;
use serde_json::Value;
fn field<'a>(v: &'a Value, keys: &[&str]) -> Option<&'a str> {
    keys.iter()
        .find_map(|k| v[*k].as_str().filter(|t| !t.trim().is_empty()))
}
fn local(raw: &str, base: &Path) -> Option<PathBuf> {
    if raw.starts_with(['\\', '/']) || raw.contains("://") {
        return None;
    }
    let p = base.join(raw);
    crate::evidence::local_path(&p).then_some(p)
}
fn flag(v: &Value, k: &str) -> Option<bool> {
    v[k].as_bool().or_else(
        || match v[k].as_str()?.trim().to_ascii_lowercase().as_str() {
            "true" | "1" => Some(true),
            "false" | "0" => Some(false),
            _ => None,
        },
    )
}
pub(crate) fn color(v: &Value) -> Option<u32> {
    let s = v.as_str()?.trim().to_ascii_lowercase();
    if let Some(c) = s.strip_prefix('#') {
        return (c.len() == 6)
            .then(|| u32::from_str_radix(c, 16).ok())
            .flatten();
    }
    Some(match s.as_str() {
        "gray" => 0x808080,
        "black" => 0,
        "white" => 0xffffff,
        "beige" => 0xf5f5dc,
        "green" => 0x008000,
        "purple" => 0x800080,
        "fuchsia" => 0xff00ff,
        "yellow" => 0xffff00,
        "orange" => 0xffa500,
        "red" => 0xff0000,
        "blue" => 0x0000ff,
        "teal" => 0x008080,
        "bismark" => 0x497183,
        _ => return None,
    })
}
fn style(v: &Value) -> FrameStyle {
    FrameStyle {
        bold: flag(v, "BoldTitleText").unwrap_or(false),
        title_size: match v["TitleTextSize"].as_str() {
            Some("Small") => Some(12),
            Some("Medium") => Some(15),
            Some("Large") => Some(19),
            _ => None,
        },
        title_color: color(&v["TitleTextColor"]),
        text_color: color(&v["TextColor"]),
        border_color: color(&v["FrameBorderColor"]),
        border: u8::try_from(number(v, "FrameBorderThickness", -1))
            .ok()
            .filter(|n| *n <= 5),
        icon: match v["IconSize"].as_str() {
            Some("Tiny") => Some(20),
            Some("Small") => Some(32),
            Some("Medium") => Some(40),
            Some("Large") => Some(64),
            Some("Huge") => Some(96),
            _ => None,
        },
        spacing: Some(number(v, "IconSpacing", -1)).filter(|n| (0..=40).contains(n)),
    }
}
fn number(v: &Value, k: &str, default: i32) -> i32 {
    v[k].as_f64()
        .or_else(|| v[k].as_str()?.parse::<f64>().ok())
        .map_or(default, |f| f.round() as i32)
}
fn entries(data: &Value, base: &Path, l: &mut Layout, group: &str) -> usize {
    let mut skipped = 0;
    for it in data.as_array().into_iter().flatten() {
        let file = it.as_str().or_else(|| {
            field(
                it,
                &["Filename", "ShortcutPath", "TargetPath", "Path", "FilePath"],
            )
        });
        let Some(path) = file.and_then(|f| local(f, base)).filter(|p| p.exists()) else {
            skipped += 1;
            continue;
        };
        if field(it, &["Arguments", "Command"]).is_some()
            && !path
                .extension()
                .is_some_and(|x| x.eq_ignore_ascii_case("lnk"))
        {
            skipped += 1;
            continue;
        }
        if l.manual.contains_key(&path) {
            skipped += 1;
            continue;
        }
        if let Some(alias) = field(it, &["DisplayName"]) {
            l.aliases.insert(path.clone(), alias.to_string());
        }
        l.order.push(path.clone());
        l.extra.push(path.clone());
        l.manual.insert(path, group.to_string());
    }
    skipped
}
pub fn read(file: &Path, old: &Layout) -> Result<(Layout, usize), String> {
    let base = file.parent().ok_or("缺少配置目录")?;
    if fs::metadata(file).map_err(|e| e.to_string())?.len() > 16 * 1024 * 1024 {
        return Err("配置过大".into());
    }
    let raw = fs::read_to_string(file).map_err(|e| e.to_string())?;
    let v: Value =
        serde_json::from_str(raw.trim_start_matches('\u{feff}')).map_err(|e| e.to_string())?;
    let list = v
        .as_array()
        .map(Vec::as_slice)
        .or_else(|| v["Frames"].as_array().map(Vec::as_slice))
        .or_else(|| {
            (v.is_object() && (v.get("Title").is_some() || v.get("ItemsType").is_some()))
                .then(|| std::slice::from_ref(&v))
        })
        .ok_or("未识别 frames.json 布局")?;
    if list.is_empty() || list.len() > 256 {
        return Err("分区数量超出范围".into());
    }
    let mut layout = Layout::default();
    appearance::Theme::from(old).apply(&mut layout)?;
    layout.frames.clear();
    let mut skipped = 0;
    let mut names = std::collections::HashSet::new();
    for obj in list {
        if !obj.is_object() {
            return Err("分区记录格式无效".into());
        }
        let mut name = field(obj, &["Title", "Name"])
            .unwrap_or("未命名")
            .to_owned();
        while !names.insert(name.clone()) {
            name.push('+')
        }
        let mut frame = Frame::new(&name);
        frame.collapsed = flag(obj, "IsRolled").unwrap_or(false);
        frame.hidden = flag(obj, "IsHidden").unwrap_or(false);
        frame.auto_roll = flag(obj, "AutoRoll");
        frame.tint = color(&obj["CustomColor"]);
        frame.style = style(obj);
        let height = if frame.collapsed {
            number(obj, "UnrolledHeight", 144)
        } else {
            number(obj, "Height", 144)
        };
        frame.pos = Some([
            number(obj, "X", 24).clamp(-100000, 100000),
            number(obj, "Y", 24).clamp(-100000, 100000),
            number(obj, "Width", 380).clamp(246, 16384),
            height.clamp(100, 16384),
        ]);
        frame.locked = flag(obj, "IsLocked").unwrap_or(false);
        let typ = field(obj, &["ItemsType"]).unwrap_or("Data").to_lowercase();
        match typ.as_str() {
            "portal" => {
                let Some(p) = field(obj, &["Items", "PortalPath", "FolderPath"])
                    .and_then(|s| local(s, base))
                    .filter(|p| p.is_dir())
                    .or_else(|| {
                        field(obj, &["PortalRelativePath"])
                            .and_then(|s| local(s, base))
                            .filter(|p| p.is_dir())
                    })
                else {
                    skipped += 1;
                    continue;
                };
                frame.portal_home = Some(p.clone());
                frame.portal = Some(p)
            }
            "note" if cfg!(feature = "pro") => {
                frame.note = Some(
                    field(obj, &["NoteText", "NoteContent", "Items", "Text"])
                        .unwrap_or("")
                        .into(),
                )
            }
            "plugin" if cfg!(feature = "pro") => match obj["PluginId"].as_str() {
                Some("SystemPerformancePlugin") => frame.meter = true,
                Some(id) => {
                    let key = match id {
                        "Calculator" => "计算器",
                        "PictureSlideshow" => "图片轮播",
                        "VuMeter" => "音频电平",
                        "IPInfo" => "本机 IP",
                        "SystemQueueSaturation" => "系统队列",
                        "CustomTerminal" => "终端",
                        _ => {
                            skipped += 1;
                            continue;
                        }
                    };
                    if id == "PictureSlideshow" {
                        let config = &obj["PluginSettings"];
                        frame.slide_interval =
                            Some(number(config, "IntervalSeconds", 30).clamp(1, 86400) as u64);
                        frame.slide_fit = match config["StretchMode"].as_str() {
                            Some("Uniform") => 0,
                            Some("Fill") => 2,
                            _ => 1,
                        };
                        frame.slide_rescan = Some(flag(config, "AutoRescan").unwrap_or(false));
                        if let Some(path) = field(&obj["PluginSettings"], &["Path"]) {
                            if let Some(dir) = local(path, base).filter(|p| p.is_dir()) {
                                frame.widget_input = dir.to_string_lossy().into_owned();
                            } else {
                                skipped += 1
                            }
                        }
                    }
                    frame.widget = Some(key.to_owned());
                }
                None => {
                    skipped += 1;
                    continue;
                }
            },
            "note" | "plugin" => {
                skipped += 1;
                continue;
            }
            _ => {
                skipped += entries(&obj["Items"], base, &mut layout, &name);
                for tab in obj["Tabs"].as_array().into_iter().flatten() {
                    let n = field(tab, &["Name", "TabName", "Title"]).unwrap_or("标签");
                    let mut label = format!("{name} · {n}");
                    while !names.insert(label.clone()) {
                        label.push('+');
                    }
                    skipped += entries(&tab["Items"], base, &mut layout, &label);
                    frame.tab_labels.insert(label.clone(), n.into());
                    frame.tabs.push(label);
                }
                if flag(obj, "TabsEnabled") == Some(true) && !frame.tabs.is_empty() {
                    frame.active = 1 + usize::try_from(number(obj, "CurrentTab", 0))
                        .ok()
                        .filter(|i| *i < frame.tabs.len())
                        .unwrap_or(0);
                }
            }
        }
        layout.frames.push(frame)
    }
    if layout.frames.is_empty() {
        return Err("没有可导入的分区".into());
    }
    Ok((layout, skipped))
}
#[test]
fn upstream_plugin_ids() {
    let file =
        std::env::temp_dir().join(format!("rf-plugins-{}-{}.json", std::process::id(), now()));
    let mut input = vec![serde_json::json!({"Title":"数据","ItemsType":"Data"})];
    for id in [
        "Calculator",
        "PictureSlideshow",
        "VuMeter",
        "IPInfo",
        "SystemQueueSaturation",
        "SystemPerformancePlugin",
        "CustomTerminal",
        "unknown",
    ] {
        input.push(serde_json::json!({"ItemsType":"Plugin","Title":id,"PluginId":id,"PluginSettings":{"Path":".","Command":"not imported"}}));
    }
    fs::write(&file, serde_json::to_vec(&input).unwrap()).unwrap();
    let (l, n) = read(&file, &Layout::default()).unwrap();
    fs::remove_file(file).unwrap();
    if cfg!(feature = "pro") {
        assert_eq!(n, 1);
        assert_eq!(l.frames.len(), 8);
        assert!(l.frames[6].meter);
        assert_eq!(l.frames[7].widget.as_deref(), Some("终端"));
        assert!(l.frames[7].widget_input.is_empty());
        assert!(!l.frames[2].widget_input.is_empty());
    } else {
        assert_eq!(n, 8);
        assert_eq!(l.frames.len(), 1);
    }
}
#[test]
fn migration() {
    let dir = std::env::temp_dir().join(format!("rf-migrate-{}-{}", std::process::id(), now()));
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("file.txt"), "test").unwrap();
    let p = dir.join("frames.json");
    fs::write(&p,r#"[{"Title":"项目","Width":"423","Items":[{"TargetPath":"file.txt"},{"TargetPath":"http://example.org"}],"Tabs":[{"Title":"资料"}]}]"#).unwrap();
    let (l, skipped) = read(&p, &Layout::default()).unwrap();
    assert_eq!(l.frames[0].pos.unwrap()[2], 423);
    assert_eq!(l.extra.len(), 1);
    assert_eq!(skipped, 1);
    assert_eq!(l.frames[0].tabs.len(), 1)
}
#[test]
fn upstream_single_frame() {
    let dir = std::env::temp_dir().join(format!("rf-import-{}-{}", std::process::id(), now()));
    fs::create_dir_all(dir.join("Shortcuts")).unwrap();
    let path = dir.join("Shortcuts").join("a.lnk");
    fs::write(&path, []).unwrap();
    let file = dir.join("frames.json");
    fs::write(&file,r##"{"Title":"项目","IsRolled":"True","UnrolledHeight":"375","Height":35,"IsLocked":true,"AutoRoll":"false","IsHidden":"TRUE","ItemsType":"Data","IconSize":"Large","FrameBorderThickness":"2","TitleTextColor":"#223355","TabsEnabled":"true","CurrentTab":"1","Tabs":[{"TabName":"工作"},{"TabName":"工作","Items":[{"Filename":"Shortcuts\\a.lnk","DisplayName":"文档"},{"Filename":"Shortcuts\\a.lnk"}]}]}"##).unwrap();
    let (l, n) = read(&file, &Layout::default()).unwrap();
    let f = &l.frames[0];
    assert!(f.collapsed && f.hidden && f.locked);
    assert_eq!(f.auto_roll, Some(false));
    assert_eq!(f.pos.unwrap()[3], 375);
    assert_eq!(f.active, 2);
    assert_eq!(f.label(), "工作");
    assert_ne!(f.tabs[0], f.tabs[1]);
    assert_eq!(l.manual[&path], f.group());
    assert_eq!(l.aliases[&path], "文档");
    assert_eq!(l.order, [path.clone()]);
    assert_eq!(n, 1);
    assert_eq!(f.style.title_color, Some(0x223355));
    assert_eq!(f.style.border, Some(2));
    assert_eq!(f.metrics(&l).0, 64);
    fs::remove_file(path).unwrap();
    fs::remove_file(file).unwrap();
    fs::remove_dir(dir.join("Shortcuts")).unwrap();
    fs::remove_dir(dir).unwrap();
}
