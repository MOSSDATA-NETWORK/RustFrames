use super::*;
use std::sync::OnceLock;
use windows_sys::Win32::Networking::WinHttp::*;
static INSTANCE: OnceLock<String> = OnceLock::new();
pub fn instance_name() -> &'static str {
    INSTANCE.get().map(String::as_str).unwrap_or("")
}
pub fn select(args: &mut Vec<String>) -> Result<(), String> {
    if args.get(1).is_some_and(|x| x == "--instance") {
        let name = args
            .get(2)
            .filter(|s| valid(s))
            .ok_or("实例名称应为 1–32 位字母、数字、下划线或短横线")?
            .to_lowercase();
        INSTANCE.set(name).map_err(|_| "实例已选定")?;
        args.drain(1..3);
    }
    Ok(())
}
fn valid(s: &str) -> bool {
    (1..=32).contains(&s.len())
        && s.bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
}
pub fn name() -> String {
    let id = instance_name();
    if id.is_empty() {
        NAME.into()
    } else {
        format!("{NAME} · {id}")
    }
}
pub fn log(enabled: bool, event: &str, frames: usize, items: usize) {
    use std::io::Write;
    if !enabled {
        return;
    }
    let dir = home();
    if fs::create_dir_all(&dir).is_err() {
        return;
    }
    let p = dir.join("diagnostics.log");
    if p.metadata().is_ok_and(|m| m.len() > 256 * 1024)
        && fs::rename(&p, dir.join("previous.log")).is_err()
    {
        return;
    }
    if let Ok(mut file) = fs::OpenOptions::new().create(true).append(true).open(p) {
        let _ = writeln!(
            file,
            "{} {} {} frames={} items={}",
            now(),
            env!("CARGO_PKG_VERSION"),
            event,
            frames,
            items
        );
    }
}
struct Http(*mut std::ffi::c_void);
impl Http {
    fn get(h: *mut std::ffi::c_void) -> Option<Self> {
        (!h.is_null()).then(|| Self(h))
    }
}
impl Drop for Http {
    fn drop(&mut self) {
        unsafe {
            WinHttpCloseHandle(self.0);
        }
    }
}
unsafe fn releases() -> Option<Vec<u8>> {
    let session = Http::get(WinHttpOpen(
        wide("RustFrames").as_ptr(),
        WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
        null(),
        null(),
        0,
    ))?;
    WinHttpSetTimeouts(session.0, 5000, 5000, 5000, 5000);
    let conn = Http::get(WinHttpConnect(
        session.0,
        wide("api.github.com").as_ptr(),
        443,
        0,
    ))?;
    let req = Http::get(WinHttpOpenRequest(
        conn.0,
        null(),
        wide("/repos/MOSSDATA-NETWORK/RustFrames/releases?per_page=10").as_ptr(),
        null(),
        null(),
        null(),
        WINHTTP_FLAG_SECURE,
    ))?;
    if WinHttpSendRequest(req.0, null(), 0, null(), 0, 0, 0) == 0
        || WinHttpReceiveResponse(req.0, null_mut()) == 0
    {
        return None;
    }
    let mut data = Vec::new();
    let mut buf = [0u8; 8192];
    while data.len() < 1024 * 1024 {
        let mut n = 0;
        if WinHttpReadData(req.0, buf.as_mut_ptr().cast(), 8192, &mut n) == 0 {
            return None;
        }
        if n == 0 {
            return Some(data);
        }
        data.extend_from_slice(&buf[..n as usize]);
    }
    None
}
fn latest(raw: &[u8]) -> Option<String> {
    let list: Vec<serde_json::Value> = serde_json::from_slice(raw).ok()?;
    if list.is_empty() {
        return Some("尚无公开发布版本".into());
    }
    let tag = list.iter().find(|v| v["draft"] == false)?["tag_name"].as_str()?;
    if tag.len() > 64
        || !tag
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'-' | b'_'))
    {
        return None;
    }
    Some(format!("最近发布  {tag}"))
}
pub fn check() {
    std::thread::spawn(|| {
        let info = unsafe { releases() }
            .and_then(|v| latest(&v))
            .unwrap_or_else(|| "未能获取版本信息，请检查网络或稍后重试。".into());
        if yes(&format!(
            "当前版本  {}\n{info}\n\n打开 GitHub 发布页面？",
            env!("CARGO_PKG_VERSION")
        )) {
            open("https://github.com/MOSSDATA-NETWORK/RustFrames/releases")
        }
    });
}
#[test]
fn names_and_versions() {
    for s in ["..", "D:", "a/b", "", "name with space"] {
        assert!(!valid(s))
    }
    assert!(valid("work-01"));
    assert_eq!(
        latest(br#"[{"draft":false,"tag_name":"v1.1"}]"#).unwrap(),
        "最近发布  v1.1"
    );
    assert!(latest(b"{}").is_none());
    assert!(latest(b"[]").is_some());
}
