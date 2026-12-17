//! Read local installation hints without starting the target.
use super::*;
use windows_sys::Win32::Storage::FileSystem::*;
pub fn local_path(p: &Path) -> bool {
    const DRIVE_FIXED: u32 = 3;
    let s = p.as_os_str().to_string_lossy();
    s.as_bytes().get(1) == Some(&b':')
        && p.is_absolute()
        && unsafe { GetDriveTypeW(wide(&s[..3]).as_ptr()) == DRIVE_FIXED }
}
pub fn enrich(path: &str, args: &str) -> String {
    let mut key = format!("{path} {args}").trim().to_lowercase();
    let p = Path::new(path);
    if !path.to_lowercase().ends_with(".exe") || !local_path(p) {
        return key;
    }
    if let Some(dir) = p.parent() {
        if !matches!(
            p.file_stem()
                .unwrap_or_default()
                .to_string_lossy()
                .to_lowercase()
                .as_str(),
            "steam" | "launcher" | "setup" | "uninstall" | "wegame"
        ) {
            let data = dir.join(format!(
                "{}_Data",
                p.file_stem().unwrap_or_default().to_string_lossy()
            ));
            if (dir.join("UnityPlayer.dll").is_file() && data.is_dir())
                || p.with_extension("pck").is_file()
                || dir.join("renpy").is_dir()
                || dir.join("Content/Paks").is_dir()
                || dir.join("Game.rgss3a").is_file()
                || dir.join("www/js/rpg_core.js").is_file()
            {
                key.push_str(" [engine]");
            }
        }
    }
    // File version resources contain translated UTF-16 strings. Bound both the resource and the individual strings.
    unsafe {
        let w = wide(p);
        let bytes = GetFileVersionInfoSizeW(w.as_ptr(), null_mut());
        if bytes == 0 || bytes > 2_000_000 {
            return key;
        }
        let mut buf = vec![0u32; (bytes as usize).div_ceil(4)];
        let base = buf.as_mut_ptr() as *mut std::ffi::c_void;
        if GetFileVersionInfoW(w.as_ptr(), 0, bytes, base) == 0 {
            return key;
        }
        let mut v = null_mut();
        let mut len = 0;
        if VerQueryValueW(
            base,
            wide(r"\VarFileInfo\Translation").as_ptr(),
            &mut v,
            &mut len,
        ) == 0
            || len < 4
            || v.is_null()
        {
            return key;
        }
        let trans = std::ptr::read_unaligned(v as *const [u16; 2]);
        for field in [
            "ProductName",
            "FileDescription",
            "OriginalFilename",
            "CompanyName",
        ] {
            let sub = wide(format!(
                r"\StringFileInfo\{:04x}{:04x}\{field}",
                trans[0], trans[1]
            ));
            if VerQueryValueW(base, sub.as_ptr(), &mut v, &mut len) != 0
                && !v.is_null()
                && len > 0
                && len < 512
            {
                let s = decode(std::slice::from_raw_parts(v as *const u16, len as usize));
                key.push(' ');
                key.push_str(&s.to_lowercase());
            }
        }
    }
    key
}
pub fn game_dirs() -> Vec<String> {
    let mut dirs = vec![];
    if let Some(data) = std::env::var_os("ProgramData") {
        for p in files(&PathBuf::from(data).join("Epic/EpicGamesLauncher/Data/Manifests"))
            .into_iter()
            .filter(|p| p.extension().is_some_and(|e| e == "item"))
            .take(512)
        {
            if let Some(d) = fs::read(&p)
                .ok()
                .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
                .and_then(|j| j["InstallLocation"].as_str().map(str::to_owned))
            {
                if d.len() > 4 {
                    dirs.push(format!(
                        "{}\\",
                        d.replace('/', "\\").trim_end_matches('\\').to_lowercase()
                    ))
                }
            }
        }
    }
    dirs
}
#[test]
fn evidence() {
    assert!(!local_path(Path::new(r"\\server\share\unknown.exe")));
    assert_eq!(enrich("", "steam://run/123"), "steam://run/123");
}
