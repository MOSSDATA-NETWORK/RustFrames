use super::*;
use std::{io, os::windows::fs::MetadataExt};
use windows_sys::Win32::Storage::FileSystem::MoveFileExW;
#[derive(serde::Serialize, serde::Deserialize)]
struct Record {
    from: PathBuf,
    to: PathBuf,
    birth: u64,
    dir: bool,
}
fn move_one(r: &Record, undo: bool) -> io::Result<()> {
    let (src, dst) = if undo {
        (&r.to, &r.from)
    } else {
        (&r.from, &r.to)
    };
    let m = fs::symlink_metadata(src)?;
    if m.creation_time() != r.birth || m.is_dir() != r.dir || m.file_attributes() & 1024 != 0 {
        return Err(io::Error::other("项目已更改或为目录联接，停止操作"));
    }
    if dst.try_exists()? {
        return Err(io::Error::other("目标已存在，未覆盖"));
    }
    if unsafe { MoveFileExW(wide(src).as_ptr(), wide(dst).as_ptr(), 0) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}
fn plan(src: &Path, dir: &Path) -> io::Result<Record> {
    let meta = fs::symlink_metadata(src)?;
    let target = dir.canonicalize()?;
    if !target.is_dir()
        || meta.file_attributes() & 1024 != 0
        || !dir.is_absolute()
        || target.starts_with(src.canonicalize()?)
        || home()
            .canonicalize()
            .is_ok_and(|p| p.starts_with(src.canonicalize().unwrap_or_default()))
    {
        return Err(io::Error::other("不允许循环、联接或移动程序数据目录"));
    }
    if !meta.is_dir()
        && src
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("exe"))
    {
        return Err(io::Error::other("不移动程序本体"));
    }
    let to = dir.join(src.file_name().ok_or(io::Error::other("路径无效"))?);
    if to.try_exists()? {
        return Err(io::Error::other("目标同名，已跳过"));
    }
    Ok(Record {
        from: src.into(),
        to,
        birth: meta.creation_time(),
        dir: meta.is_dir(),
    })
}
pub fn transfer(src: &Path, dir: &Path) -> io::Result<()> {
    if src.parent() != known(16).as_deref() {
        return Err(io::Error::other("只允许移动个人桌面顶层项目"));
    }
    if src.is_dir() {
        fingerprint(src)?;
    }
    let r = plan(src, dir)?;
    if !yes(&format!("确认实际移动？整个文件夹及其内容会一起移动。请先确认复制已完成，且不是程序安装目录。\n\n{}\n→ {}",src.display(),r.to.display())){return Ok(())}
    commit(&r, &home())
}
fn commit(r: &Record, root: &Path) -> io::Result<()> {
    let log = root.join("moves");
    fs::create_dir_all(&log)?;
    let p = log.join(format!(
        "{}.json",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos()
    ));
    atomic(&p, &serde_json::to_vec(r)?)?;
    if let Err(e) = move_one(r, false) {
        let _ = fs::remove_file(p);
        return Err(e);
    }
    Ok(())
}
pub fn reverse() -> io::Result<()> {
    let Some(p) = files(&home().join("moves"))
        .into_iter()
        .filter(|p| p.extension().is_some_and(|e| e == "json"))
        .max()
    else {
        return Err(io::Error::other("没有可撤销的移动"));
    };
    let r: Record = serde_json::from_slice(&fs::read(&p)?)?;
    if r.from.parent() != known(16).as_deref() || r.from.file_name() != r.to.file_name() {
        return Err(io::Error::other("无效的移动记录"));
    }
    if yes(&format!(
        "撤销移动？\n{}\n→ {}",
        r.to.display(),
        r.from.display()
    )) {
        move_one(&r, true)?;
        if let Ok(mut state) = exempt().lock() {
            state.insert(r.from.clone());
        }
        fs::remove_file(p)?;
    }
    Ok(())
}
#[test]
fn move_checks() {
    let d = std::env::temp_dir().join(format!("rf-move-{}-{}", std::process::id(), now()));
    let src = d.join("abc");
    let dest = d.join("dest");
    fs::create_dir_all(&dest).unwrap();
    fs::create_dir(&src).unwrap();
    fs::write(src.join("keep"), "abc").unwrap();
    assert!(plan(&src, &src).is_err());
    let r = plan(&src, &dest).unwrap();
    move_one(&r, false).unwrap();
    fs::create_dir(&src).unwrap();
    assert!(move_one(&r, true).is_err());
    fs::remove_dir(&src).unwrap();
    move_one(&r, true).unwrap();
    assert_eq!(fs::read(src.join("keep")).unwrap(), b"abc");
}

use std::{
    collections::{HashMap, HashSet},
    hash::{Hash, Hasher},
    os::windows::fs::OpenOptionsExt,
    sync::{Mutex, OnceLock},
};
fn exempt() -> &'static Mutex<HashSet<PathBuf>> {
    static UNDO: OnceLock<Mutex<HashSet<PathBuf>>> = OnceLock::new();
    UNDO.get_or_init(Default::default)
}
// The worker only proposes operations. Commit on the UI thread after checking generation.
#[derive(Default)]
pub struct Auto {
    routes: std::collections::BTreeMap<String, PathBuf>,
    prior: HashSet<PathBuf>,
    pending: HashMap<PathBuf, (u64, u64, u64)>,
}
#[derive(Debug)]
pub struct Candidate {
    from: PathBuf,
    to: PathBuf,
    fingerprint: u64,
}
fn fingerprint(root: &Path) -> io::Result<u64> {
    let mut hash = std::hash::DefaultHasher::new();
    let mut todo = vec![root.to_owned()];
    let mut count = 0;
    while let Some(p) = todo.pop() {
        count += 1;
        let m = fs::symlink_metadata(&p)?;
        if count > 2048
            || m.file_attributes() & (0x400 | 0x1000 | 0x40000 | 0x400000 | 6) != 0
            || p.file_name()
                .is_some_and(|n| n.to_string_lossy().starts_with('.'))
        {
            return Err(io::Error::other("系统、云端、隐藏、链接或过大目录"));
        }
        p.hash(&mut hash);
        m.creation_time().hash(&mut hash);
        m.last_write_time().hash(&mut hash);
        m.file_size().hash(&mut hash);
        if m.is_dir() {
            let mut paths = Vec::new();
            for e in fs::read_dir(&p)? {
                if paths.len() + count + todo.len() >= 2048 {
                    return Err(io::Error::other("目录过大"));
                }
                paths.push(e?.path())
            }
            paths.sort();
            todo.extend(paths);
        } else {
            let ext = p
                .extension()
                .unwrap_or_default()
                .to_string_lossy()
                .to_ascii_lowercase();
            if matches!(
                ext.as_str(),
                "exe"
                    | "dll"
                    | "com"
                    | "sys"
                    | "bat"
                    | "cmd"
                    | "ps1"
                    | "vbs"
                    | "msi"
                    | "url"
                    | "lnk"
                    | "part"
                    | "tmp"
                    | "download"
                    | "crdownload"
                    | "appref-ms"
                    | "jar"
                    | "pif"
                    | "scr"
                    | "js"
                    | "hta"
            ) {
                return Err(io::Error::other("程序、脚本、快捷方式或临时文件"));
            }
            let _read = fs::OpenOptions::new().read(true).share_mode(0).open(p)?;
        }
    }
    Ok(hash.finish())
}
pub fn valid_target(desktop: &Path, dest: &Path) -> io::Result<()> {
    let a = desktop.canonicalize()?;
    let b = dest.canonicalize()?;
    if !dest.is_absolute()
        || !dest.is_dir()
        || !crate::evidence::local_path(dest)
        || b.starts_with(&a)
        || a.starts_with(&b)
        || b.components().next() != a.components().next()
        || fs::symlink_metadata(dest)?.file_attributes() & 0x1406 != 0
    {
        return Err(io::Error::other(
            "目标必须是同一固定磁盘、已存在、位于桌面以外的独立普通目录",
        ));
    }
    Ok(())
}
impl Auto {
    pub fn observe(
        &mut self,
        desktop: &Path,
        s: &Settings,
        items: &[Item],
        when: u64,
    ) -> (Vec<Candidate>, bool) {
        if !s.watch || !s.auto_move || s.move_to.is_empty() || !crate::evidence::local_path(desktop)
        {
            *self = Self::default();
            return (vec![], false);
        }
        let current: HashSet<_> = items
            .iter()
            .filter(|i| !i.portal && i.path.parent() == Some(desktop))
            .map(|i| i.path.clone())
            .collect();
        if self.routes != s.move_to {
            self.routes = s.move_to.clone();
            self.pending.clear();
            self.prior = current;
            return (vec![], false);
        }
        self.pending.retain(|p, _| current.contains(p));
        let mut out = vec![];
        for item in items
            .iter()
            .filter(|i| !i.portal && i.path.parent() == Some(desktop))
        {
            let p = &item.path;
            if exempt().lock().is_ok_and(|mut e| e.remove(p)) {
                self.pending.remove(p);
                continue;
            }
            if !self.prior.contains(p) {
                self.pending.insert(p.clone(), (when, when, 0));
            }
            let Some(&(first, last, old)) = self.pending.get(p) else {
                continue;
            };
            let Some(to) = self
                .routes
                .get(&item.group)
                .filter(|_| eligible(item) && item.matched_rule && s.layout.accepts(&item.group))
            else {
                self.pending.remove(p);
                continue;
            };
            if when.saturating_sub(first) > 180 {
                self.pending.remove(p);
                continue;
            }
            if when.saturating_sub(last) < 5 {
                continue;
            }
            if let Ok(fingerprint) = fingerprint(p) {
                if old != 0 && old == fingerprint && when.saturating_sub(last) >= 15 {
                    out.push(Candidate {
                        from: p.clone(),
                        to: to.clone(),
                        fingerprint,
                    });
                    self.pending.remove(p);
                } else if old != fingerprint {
                    self.pending.insert(p.clone(), (first, when, fingerprint));
                }
            } else {
                self.pending.insert(p.clone(), (first, when, 0));
            }
        }
        self.prior = current;
        (out, !self.pending.is_empty())
    }
}
pub fn auto_commit(c: Candidate, desktop: &Path, root: &Path) -> io::Result<()> {
    valid_target(desktop, &c.to)?;
    if c.from.parent() != Some(desktop) || fingerprint(&c.from)? != c.fingerprint {
        return Err(io::Error::other("来源发生变化"));
    }
    let r = plan(&c.from, &c.to)?;
    commit(&r, root)
}
#[test]
fn stable_auto() {
    let base = std::env::temp_dir().join(format!("rf-auto-{}-{}", now(), std::process::id()));
    let desk = base.join("desktop");
    let target = base.join("dst");
    fs::create_dir_all(&desk).unwrap();
    fs::create_dir_all(&target).unwrap();
    let mut s = Settings::default();
    s.auto_move = true;
    s.move_to.insert("文件夹".into(), target.clone());
    let path = desk.join("资料");
    s.layout.ensure("文件夹");
    let i = classify(
        &path,
        String::new(),
        true,
        &parse_rules("dir:* => 文件夹").unwrap(),
        &s,
    );
    let mut a = Auto::default();
    a.observe(&desk, &s, &[], 0);
    fs::create_dir(&path).unwrap();
    let items = [i];
    a.observe(&desk, &s, &items, 1);
    a.observe(&desk, &s, &items, 6);
    fs::write(path.join("doc.txt"), "test").unwrap();
    assert!(a.observe(&desk, &s, &items, 21).0.is_empty());
    let c = a.observe(&desk, &s, &items, 36).0.pop().unwrap();
    auto_commit(c, &desk, &base).unwrap();
    assert!(target.join("资料/doc.txt").is_file());
    fs::write(target.join("资料/install.exe"), "").unwrap();
    assert!(fingerprint(&target.join("资料")).is_err());
    assert!(valid_target(&desk, &desk).is_err());
}

// DesktopFramesPlus AutoOrganizeManager.Preview, with the same scope checks
// for existing items as for new arrivals. Opening the preview never moves data.
fn eligible(i: &Item) -> bool {
    i.score >= 85
        && !matches!(
            i.group.as_str(),
            "游戏" | "办公" | "游戏平台" | "安装包" | "疑似游戏" | "待整理"
        )
}
pub fn preview_existing(desktop: &Path, s: &Settings, items: &[Item]) -> (Vec<Candidate>, String) {
    let mut candidates = vec![];
    let mut lines = vec![];
    for it in items
        .iter()
        .filter(|it| !it.portal && it.path.parent() == Some(desktop))
    {
        let Some(dir) = s.move_to.get(&it.group) else {
            continue;
        };
        let result = (|| -> io::Result<_> {
            if !eligible(it) || !it.matched_rule || !s.layout.accepts(&it.group) {
                return Err(io::Error::other("未命中已有分区规则，或属于受保护分类"));
            }
            valid_target(desktop, dir)?;
            let record = plan(&it.path, dir)?;
            let stamp = fingerprint(&it.path)?;
            Ok((record, stamp))
        })();
        match result {
            Ok((record, stamp)) => {
                lines.push(format!(
                    "移动  {}\n    → {}",
                    record.from.display(),
                    record.to.display()
                ));
                candidates.push(Candidate {
                    from: record.from,
                    to: dir.clone(),
                    fingerprint: stamp,
                });
            }
            Err(err) => lines.push(format!("跳过  {}    {}", it.path.display(), err)),
        }
    }
    let summary = format!(
        "拟移动 {} 项，跳过 {} 项。未匹配规则的项目保留。\n\n{}",
        candidates.len(),
        lines.len() - candidates.len(),
        lines.join("\n")
    );
    (candidates, summary)
}
#[test]
fn existing_preview_does_not_move_or_overwrite() {
    let root = std::env::temp_dir().join(format!("rf-existing-{}-{}", now(), std::process::id()));
    let desk = root.join("desktop");
    let dest = root.join("archived");
    fs::create_dir_all(&desk).unwrap();
    fs::create_dir_all(&dest).unwrap();
    let mut s = Settings::default();
    s.layout.ensure("资料");
    s.move_to.insert("资料".into(), dest.clone());
    let items: Vec<_> = ["report.txt", "conflict.txt", "tool.lnk"]
        .iter()
        .map(|k| {
            let path = desk.join(k);
            fs::write(&path, "test").unwrap();
            Item {
                path,
                score: 100,
                group: "资料".into(),
                matched_rule: true,
                ..Default::default()
            }
        })
        .collect();
    fs::write(dest.join("conflict.txt"), "original").unwrap();
    let (mut plan, _) = preview_existing(&desk, &s, &items);
    assert_eq!(plan.len(), 1);
    assert!(desk.join("report.txt").exists());
    fs::write(desk.join("report.txt"), "content changed").unwrap();
    assert!(auto_commit(plan.pop().unwrap(), &desk, &root).is_err());
    assert_eq!(
        fs::read_to_string(dest.join("conflict.txt")).unwrap(),
        "original"
    );
}
