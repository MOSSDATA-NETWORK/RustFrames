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
fn number(v: &Value, k: &str, default: i32) -> i32 {
    v[k].as_f64()
        .or_else(|| v[k].as_str()?.parse::<f64>().ok())
        .map_or(default, |f| f.round() as i32)
}
fn entries(data: &Value, base: &Path, l: &mut Layout, group: &str) -> usize {
    let mut skipped = 0;
    for it in data.as_array().into_iter().flatten() {
        let file = it
            .as_str()
            .or_else(|| field(it, &["ShortcutPath", "TargetPath", "Path", "FilePath"]));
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
        if !l.extra.contains(&path) {
            l.extra.push(path.clone())
        }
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
        .or_else(|| v["Frames"].as_array())
        .ok_or("未识别 frames.json 布局")?;
    if list.is_empty() || list.len() > 256 {
        return Err("分区数量超出范围".into());
    }
    let mut layout = Layout::default();
    appearance::Theme::from(old).apply(&mut layout)?;
    layout.frames.clear();
    let mut skipped = 0;
    for obj in list {
        let mut name = field(obj, &["Title", "Name"])
            .unwrap_or("未命名")
            .to_owned();
        while layout.frames.iter().any(|f| f.title == name) {
            name.push('+')
        }
        let mut frame = Frame::new(&name);
        frame.pos = Some([
            number(obj, "X", 24),
            number(obj, "Y", 24),
            number(obj, "Width", 380),
            number(obj, "Height", 144),
        ]);
        frame.locked = obj["IsLocked"] == true || obj["IsLocked"] == "true";
        let typ = field(obj, &["ItemsType"]).unwrap_or("Data").to_lowercase();
        match typ.as_str() {
            "portal" => {
                let Some(p) = field(obj, &["Items", "PortalPath", "FolderPath"])
                    .and_then(|s| local(s, base))
                    .filter(|p| p.is_dir())
                else {
                    skipped += 1;
                    continue;
                };
                frame.portal = Some(p)
            }
            "note" if cfg!(feature = "pro") => {
                frame.note = Some(
                    field(obj, &["NoteText", "NoteContent", "Items", "Text"])
                        .unwrap_or("")
                        .into(),
                )
            }
            "note" | "plugin" => {
                skipped += 1;
                continue;
            }
            _ => {
                skipped += entries(&obj["Items"], base, &mut layout, &name);
                for tab in obj["Tabs"].as_array().into_iter().flatten() {
                    let n = field(tab, &["Name", "TabName", "Title"]).unwrap_or("标签");
                    let label = format!("{name} · {n}");
                    skipped += entries(&tab["Items"], base, &mut layout, &label);
                    frame.tabs.push(label);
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
