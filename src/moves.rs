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
    let r = plan(src, dir)?;
    if !yes(&format!("确认实际移动？整个文件夹及其内容会一起移动。请先确认复制已完成，且不是程序安装目录。\n\n{}\n→ {}",src.display(),r.to.display())){return Ok(())}
    let log = home().join("moves");
    fs::create_dir_all(&log)?;
    let p = log.join(format!(
        "{}.json",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos()
    ));
    atomic(&p, &serde_json::to_vec(&r)?)?;
    if let Err(e) = move_one(&r, false) {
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
