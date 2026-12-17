use super::*;
use std::{collections::HashSet, sync::OnceLock};
use windows_sys::Win32::System::Registry::*;

fn simplify(name: &str) -> String {
    name.trim_end_matches(".exe")
        .trim_end_matches(" - 快捷方式")
        .chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}
pub fn exact(name: &str) -> bool {
    static GAMES: OnceLock<HashSet<String>> = OnceLock::new();
    GAMES
        .get_or_init(|| {
            include_str!("games.txt")
                .lines()
                .flat_map(|l| l.split('|'))
                .map(simplify)
                .filter(|k| !k.is_empty())
                .collect()
        })
        .contains(&simplify(name))
}
pub fn target_match(s: &str) -> bool {
    s.split_once(".exe")
        .is_some_and(|(p, _)| exact(p.rsplit(['\\', '/']).next().unwrap_or("").trim_matches('"')))
}
pub fn score(
    name: &str,
    key: &str,
    base: &str,
    dir: bool,
    ext: &str,
) -> (String, u8, &'static str) {
    if dir || !matches!(ext, "lnk" | "exe" | "url" | "appref-ms") {
        return (
            base.into(),
            if base == "待整理" { 0 } else { 100 },
            if dir { "目录" } else { "文件类型" },
        );
    }
    if base == "安装包"
        || base == "游戏工具"
        || [
            "unins",
            "卸载",
            "crashreport",
            "crashpad",
            "anticheat",
            "anti-cheat",
            "反作弊",
            "updater.exe",
        ]
        .iter()
        .any(|s| name.contains(s) || key.contains(s))
    {
        return (base.into(), 0, "排除安装及辅助项");
    }
    if matches!(base, "游戏" | "疑似游戏" | "待整理" | "网页" | "游戏平台") {
        if [
            "steam://run",
            " -applaunch ",
            "com.epicgames.launcher://apps/",
            "uplay://launch/",
            "battlenet://launch",
            "--launch-product=",
            "goggalaxy://launchgame/",
            "wegame://launch",
            "origin2://game/launch",
            "rockstar://launch",
            "wegame://startgame",
            "tencent://game",
            "minecraftuwp",
            "microsoft.minecraft",
            "microsoft.msdallas",
            "microsoft.624f8b84b80",
            "xbox://game",
            "battlenet://",
            "--exec=launch",
            "steam://launch/",
        ]
        .iter()
        .any(|p| key.contains(p))
        {
            return ("游戏".into(), 100, "启动协议");
        }
        if key.contains("[manifest]") {
            return ("游戏".into(), 98, "本机安装清单");
        }
        if target_match(key) {
            return ("游戏".into(), 95, "游戏程序名");
        }
        if exact(name) {
            return ("游戏".into(), 90, "名称库");
        }
        if base == "游戏平台" {
            return (base.into(), 90, "启动器");
        }
        let engine = key.contains("[engine]") || key.contains("-win64-shipping.exe");
        let root = [
            "\\games\\",
            "\\游戏\\",
            "\\网络游戏\\",
            "\\单机游戏\\",
            "\\steamapps\\common\\",
            "\\epic games\\",
            "\\wegameapps\\",
        ]
        .iter()
        .any(|p| key.contains(p));
        let known = base == "游戏";
        let points = (if known { 65 } else { 0 })
            + (if root { 30 } else { 0 })
            + (if engine { 55 } else { 0 });
        if points > 0 {
            return (
                if points >= 85 {
                    "游戏"
                } else if points >= 55 {
                    "疑似游戏"
                } else {
                    "待整理"
                }
                .into(),
                points.min(95),
                "名称、引擎及路径",
            );
        }
    }
    (
        base.into(),
        if base == "待整理" { 0 } else { 88 },
        "应用规则",
    )
}
fn reg(root: HKEY, key: &str, field: &str) -> Option<String> {
    unsafe {
        let mut data = [0u16; 4096];
        let mut size = 8192;
        (RegGetValueW(
            root,
            wide(key).as_ptr(),
            wide(field).as_ptr(),
            RRF_RT_REG_SZ,
            null_mut(),
            data.as_mut_ptr() as _,
            &mut size,
        ) == 0)
            .then(|| decode(&data))
    }
}
fn small(p: &Path) -> Option<String> {
    if fs::metadata(p).ok()?.len() > 2_000_000 {
        return None;
    }
    fs::read_to_string(p).ok()
}
fn vdf(s: &str, field: &str) -> Vec<String> {
    s.lines()
        .filter_map(|l| {
            let mut words = l.split('"');
            words.next()?;
            if !words.next()?.eq_ignore_ascii_case(field) {
                return None;
            }
            words.next()?;
            Some(words.next()?.replace("\\\\", "\\"))
        })
        .collect()
}
fn steam(root: &Path, paths: &mut Vec<String>) {
    let folders = small(&root.join("steamapps/libraryfolders.vdf")).unwrap_or_default();
    for lib in std::iter::once(root.to_owned())
        .chain(vdf(&folders, "path").into_iter().map(PathBuf::from))
        .filter(|p| crate::evidence::local_path(p))
        .take(48)
    {
        let apps = lib.join("steamapps");
        for p in files(&apps)
            .into_iter()
            .filter(|p| p.extension().is_some_and(|s| s == "acf"))
            .take(4096)
        {
            if let Some(dir) = small(&p).and_then(|s| vdf(&s, "installdir").pop()) {
                if Path::new(&dir).components().count() == 1 && !dir.starts_with('.') {
                    paths.push(
                        format!("{}\\", apps.join("common").join(dir).display()).to_lowercase(),
                    )
                }
            }
        }
    }
}
pub fn discover() -> Vec<String> {
    let mut paths = crate::evidence::game_dirs();
    if let Some(s) = reg(HKEY_CURRENT_USER, r"Software\Valve\Steam", "SteamPath").or_else(|| {
        reg(
            HKEY_LOCAL_MACHINE,
            r"SOFTWARE\WOW6432Node\Valve\Steam",
            "InstallPath",
        )
    }) {
        steam(Path::new(&s.replace('/', "\\")), &mut paths);
    }
    for root in [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE] {
        for branch in [
            r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall",
            r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall",
            r"SOFTWARE\WOW6432Node\GOG.com\Games",
            r"SOFTWARE\WOW6432Node\Ubisoft\Launcher\Installs",
        ] {
            unsafe {
                let mut h = null_mut();
                if RegOpenKeyExW(
                    root,
                    wide(branch).as_ptr(),
                    0,
                    KEY_ENUMERATE_SUB_KEYS,
                    &mut h,
                ) != 0
                {
                    continue;
                }
                for n in 0..8192 {
                    let mut key = [0; 512];
                    let mut len = 512;
                    if RegEnumKeyExW(
                        h,
                        n,
                        key.as_mut_ptr(),
                        &mut len,
                        null_mut(),
                        null_mut(),
                        null_mut(),
                        null_mut(),
                    ) != 0
                    {
                        break;
                    }
                    let key = format!("{}\\{}", branch, decode(&key));
                    if branch.ends_with("Uninstall")
                        && !reg(root, &key, "DisplayName").is_some_and(|s| exact(&s))
                    {
                        continue;
                    }
                    if let Some(p) = ["InstallLocation", "path", "InstallDir"]
                        .iter()
                        .find_map(|field| reg(root, &key, field))
                    {
                        if p.len() > 5 && crate::evidence::local_path(Path::new(&p)) {
                            paths.push(format!(
                                "{}\\",
                                p.replace('/', "\\").trim_end_matches('\\').to_lowercase()
                            ))
                        }
                    }
                }
                RegCloseKey(h);
            }
        }
    }
    paths.sort();
    paths.dedup();
    paths
}
#[test]
fn catalog() {
    assert!(include_str!("games.txt").lines().count() >= 350);
    for title in [
        "逆战",
        "幻兽帕鲁",
        "三角洲行动",
        "DAVE THE DIVER",
        "starrail",
        "Elden Ring",
    ] {
        assert!(exact(title))
    }
    assert_eq!(
        score("a", r"e:\games\test.exe [engine]", "疑似游戏", false, "lnk").0,
        "游戏"
    );
    assert_eq!(
        score("游戏", r"e:\games\test.exe", "疑似游戏", false, "lnk").0,
        "待整理"
    );
    assert_eq!(
        score("逆战", "uninstall.exe", "待整理", false, "lnk").0,
        "待整理"
    );
    assert_eq!(
        vdf("\"installdir\"  \"Palworld\"", "installdir"),
        ["Palworld"]
    );
}
