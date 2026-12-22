use crate::model::*;
use std::{
    collections::{HashMap, HashSet},
    fs,
    io::Read,
    os::windows::fs::MetadataExt,
    path::{Path, PathBuf},
};
use windows::{
    core::{Interface, HSTRING},
    Win32::{System::Com::*, UI::Shell::*},
};

#[derive(Clone, Default, Debug)]
pub struct Item {
    pub path: PathBuf,
    pub title: String,
    pub key: String,
    pub group: String,
    pub score: u8,
    pub reason: String,
    pub dir: bool,
    pub portal: bool,
    pub matched_rule: bool,
    pub bytes: u64,
    pub modified: u64,
}

pub fn shortcut(p: &Path) -> String {
    unsafe {
        let Ok(link) = CoCreateInstance::<_, IShellLinkW>(&ShellLink, None, CLSCTX_INPROC_SERVER)
        else {
            return String::new();
        };
        let Ok(file) = link.cast::<IPersistFile>() else {
            return String::new();
        };
        if file.Load(&HSTRING::from(p.as_os_str()), STGM_READ).is_err() {
            return String::new();
        }
        let mut a = [0; 4096];
        let mut b = [0; 4096];
        let _ = link.GetPath(&mut a, std::ptr::null_mut(), SLGP_RAWPATH.0 as u32);
        let _ = link.GetArguments(&mut b);
        let mut key = crate::evidence::enrich(&crate::decode(&a), &crate::decode(&b));
        if let Ok(store) = link.cast::<PropertiesSystem::IPropertyStore>() {
            if let Ok(app) =
                store.GetValue(&windows::Win32::Storage::EnhancedStorage::PKEY_AppUserModel_ID)
            {
                if let Ok(appid) = windows::core::BSTR::try_from(&app) {
                    if !appid.is_empty() {
                        key.push(' ');
                        key.push_str(&appid.to_string().to_lowercase())
                    }
                }
            }
        }
        key
    }
}
fn url(p: &Path) -> String {
    let mut data = vec![];
    if let Ok(f) = fs::File::open(p) {
        let _ = f.take(16384).read_to_end(&mut data);
    }
    let s = if data.starts_with(&[255, 254]) {
        encoding_rs::UTF_16LE.decode(&data).0
    } else {
        encoding_rs::UTF_8.decode(&data).0
    };
    s.lines()
        .find_map(|l| {
            l.trim()
                .to_lowercase()
                .strip_prefix("url=")
                .map(str::to_owned)
        })
        .unwrap_or_default()
}
fn has(s: &str, choices: &str) -> bool {
    choices.split('|').any(|p| s.contains(p))
}
fn ext(p: &Path) -> String {
    p.extension()
        .unwrap_or_default()
        .to_string_lossy()
        .to_lowercase()
}
const GAME:&str="幻兽帕鲁|palworld|三角洲行动|三角洲|delta force|deltaforce|逆战|nzgame|穿越火线|crossfire|英雄联盟|league of legends|地下城与勇士|dnf.exe|qq飞车|永劫无间|naraka|梦幻西游|第五人格|燕云十六声|原神|genshin|yuanshen|崩坏|starrail|绝区零|zenlesszonezero|鸣潮|wuthering waves|幻塔|明日方舟|黑神话|black myth|b1-win64-shipping|cs2|counter-strike|dota 2|dota2|pubg|绝地求生|gta5|gta v|grand theft auto|荒野大镖客|red dead redemption|赛博朋克|cyberpunk|艾尔登法环|elden ring|eldenring|泰拉瑞亚|terraria|星露谷|stardew|空洞骑士|hollow knight|minecraft|我的世界|饥荒|don't starve|方舟生存|魔兽世界|暗黑破坏神|守望先锋|overwatch|valorant|无畏契约|apex legends|fortnite|堡垒之夜|战地|battlefield|使命召唤|call of duty|怪物猎人|monster hunter|暗区突围|剑网3|王者荣耀|坦克世界|world of tanks|warframe|星际战甲|forza horizon|极限竞速|文明vi|双人成行|it takes two|巫师3|witcher3|鬼泣|生化危机|resident evil|博德之门|baldur's gate";
const APPS:&[(&str,&str)]=&[
 ("游戏工具","加速器|uu accelerator|uu.exe|雷神网游|wemod|cheat engine|游戏修改器|雷电模拟器|mumu模拟器|pcsx2|rpcs3"),
 ("办公","winword|word.exe|microsoft word|excel|powerpnt|powerpoint|outlook|onenote|wps|\\et.exe |wpp.exe|kingsoft\\office|acrobat|acrord32|foxit|福昕|libreoffice|soffice|onlyoffice|xmind|visio|金山文档|腾讯文档|notion|石墨文档|钉钉|dingtalk|飞书|feishu|腾讯会议|企业微信|teams.exe|zoom.exe"),
 ("通讯","wechat|weixin|微信|qq.exe|腾讯qq|discord|telegram|slack|钉钉|飞书"),
 ("浏览器","chrome|msedge|microsoft edge|firefox|brave|vivaldi|opera|浏览器"),
 ("开发工具","code.exe|visual studio|vscode|idea64|intellij|pycharm|webstorm|jetbrains|android studio|git bash|git gui|github desktop|docker|cursor.exe|postman|rustrover|sublime|navicat|terminal|powershell"),
 ("设计","photoshop|illustrator|blender|autocad|figma|coreldraw|sketchup|indesign|cinema 4d"),
 ("影音","vlc|potplayer|spotify|音乐|bilibili|哔哩哔哩|剪映|capcut|premiere|obs64|obs studio|davinci|爱奇艺"),
 ("AI 工具","chatgpt|claude|ollama|deepseek|豆包|copilot|lm studio|comfyui|codex"),
 ("系统工具","7-zip|7zfm|winrar|bandizip|everything|snipaste|sharex|powertoys|teamviewer|向日葵|todesk|rustdesk|远程桌面|geek.exe")
];
pub fn legacy_category(name: &str) -> bool {
    APPS.iter().any(|(title, _)| name == *title)
        || DEFAULTS.contains(&name)
        || matches!(
            name,
            "图片"
                | "视频"
                | "音频"
                | "压缩包"
                | "文档"
                | "游戏平台"
                | "网页"
                | "待整理"
                | "安装包"
                | "疑似游戏"
        )
}
fn builtin(name: &str, target: &str, ext: &str, dir: bool) -> &'static str {
    if dir {
        return "文件夹";
    }
    match ext {
        "doc" | "docx" | "xlsx" | "xls" | "xlsm" | "ppt" | "pptx" | "pdf" | "txt" | "md"
        | "rtf" | "csv" | "odt" | "wps" | "epub" | "et" | "docm" => return "文档",
        "jpg" | "jpeg" | "gif" | "bmp" | "webp" | "tiff" | "heic" | "png" | "svg" | "psd"
        | "ico" | "avif" => return "图片",
        "mp4" | "mkv" | "mov" | "wmv" | "avi" | "webm" | "flv" | "m4v" => return "视频",
        "wav" | "flac" | "m4a" | "aac" | "mp3" | "ogg" => return "音频",
        "rar" | "zip" | "7z" | "gz" | "tar" | "bz2" | "xz" => return "压缩包",
        "msi" | "iso" | "msix" | "appx" => return "安装包",
        "exe" | "lnk" | "url" | "appref-ms" => {}
        _ => return "待整理",
    }
    let all = format!("{name} {target} ");
    if has(&all,"unins|卸载|uninstall|crashreport|crashpad|anticheat|anti-cheat|反作弊|updater.exe|辅助更新"){return "待整理"}
    if has(&all, "安装程序|setup.exe|installer.exe") {
        return "安装包";
    }
    if matches!(
        name,
        "word"
            | "wps office"
            | "office"
            | "office 365"
            | "microsoft 365"
            | "access"
            | "publisher"
            | "teams"
            | "wps 表格"
            | "onenote"
            | "钉钉"
            | "飞书"
            | "wps 文字"
    ) {
        return "办公";
    }
    if has(&all, APPS[0].1) {
        return "游戏工具";
    }
    if has(target,"[manifest]|steam://rungameid/|steam://run/|steam.exe\" -applaunch|steam.exe -applaunch|com.epicgames.launcher://apps/|uplay://launch/|battlenet://launch|--launch-product=")||has(&all,GAME){return "游戏"}
    if has(&all,"steam.exe|steam://|steam 客户端|epicgameslauncher|epic games launcher|wegame|战网|battle.net|ubisoft connect|gog galaxy|xbox.exe|米哈游启动器|hoyoplay")||matches!(name,"steam"|"xbox"){return "游戏平台"}
    for (group, pat) in &APPS[1..] {
        if has(&all, pat) {
            return group;
        }
    }
    if has(
        target,
        "\\steamapps\\common\\|\\epic games\\|\\wegamesapps\\|-win64-shipping.exe",
    ) {
        return "游戏";
    }
    if ext == "url" {
        return "网页";
    }
    if has(
        &all,
        "[engine]|\\games\\|\\游戏\\|\\单机游戏\\|\\网络游戏\\",
    ) {
        return "疑似游戏";
    }
    "待整理"
}
fn advanced_dir(p: &Path) -> &'static str {
    let mut counts = [0usize; 3];
    for entry in fs::read_dir(p).into_iter().flatten().flatten().take(48) {
        let file = entry.path();
        let n = entry.file_name().to_string_lossy().to_lowercase();
        if matches!(
            n.as_str(),
            ".git" | "package.json" | "cargo.toml" | "pyproject.toml" | "go.mod" | "pom.xml"
        ) || n.ends_with(".sln")
        {
            return "开发项目";
        }
        match builtin("", "", &ext(&file), false) {
            "图片" => counts[0] += 1,
            "视频" => counts[1] += 1,
            "文档" => counts[2] += 1,
            _ => {}
        }
    }
    if let Some((i, _)) = counts
        .iter()
        .enumerate()
        .max_by_key(|(_, v)| *v)
        .filter(|(_, n)| **n >= 3)
    {
        return ["图片文件夹", "视频文件夹", "工作资料"][i];
    }
    "文件夹"
}
pub fn portal_accept(f: &Frame, i: &Item) -> bool {
    if !i.portal || i.dir || f.portal_filter.trim().is_empty() {
        return true;
    }
    let e = ext(&i.path);
    f.portal_filter
        .split([',', ';', ' '])
        .filter(|x| !x.is_empty())
        .any(|x| {
            let pat = x.to_lowercase();
            let pat = pat
                .strip_prefix("*.")
                .unwrap_or(&pat)
                .trim_start_matches('.');
            extension_match(pat, &e)
        })
}
fn extension_match(pattern: &str, ext: &str) -> bool {
    let mut suffix = ext;
    let mut parts = pattern.split('*');
    let first = parts.next().unwrap_or("");
    if !pattern.contains('*') {
        return first == ext;
    }
    let Some(rest) = suffix.strip_prefix(first) else {
        return false;
    };
    suffix = rest;
    let last = parts.next_back().unwrap_or("");
    let Some(rest) = suffix.strip_suffix(last) else {
        return false;
    };
    suffix = rest;
    for part in parts {
        let Some((_, rest)) = suffix.split_once(part) else {
            return false;
        };
        suffix = rest;
    }
    true
}
#[test]
fn upstream_wildcard_extensions() {
    for (p, e, ok) in [
        ("doc*", "docx", true),
        ("doc*", "doc", true),
        ("doc", "docm", false),
        ("doc*", "adoc", false),
        ("*", "", true),
        ("p*t*", "pptx", true),
    ] {
        assert_eq!(extension_match(p, e), ok);
    }
}
pub fn classify(
    p: &Path,
    key: String,
    dir: bool,
    rules: &[(String, String)],
    s: &Settings,
) -> Item {
    let e = ext(p);
    let title = if !dir && matches!(e.as_str(), "lnk" | "url" | "exe") {
        p.file_stem()
    } else {
        p.file_name()
    }
    .unwrap_or_default()
    .to_string_lossy()
    .into_owned();
    let name = title.to_lowercase();
    let mut group = builtin(&name, &key, &e, dir).to_owned();
    let (ranked, mut score, mut reason) = crate::catalog::score(&name, &key, &group, dir, &e);
    group = ranked;
    if cfg!(feature = "pro")
        && dir
        && !s
            .layout
            .frames
            .iter()
            .any(|f| f.portal.as_deref() == p.parent())
        && !p.to_string_lossy().starts_with(r"\\")
        && fs::symlink_metadata(p).is_ok_and(|m| m.file_attributes() & 0x1440 == 0)
    {
        group = advanced_dir(p).into();
    }
    let category = group.to_lowercase();
    let mut matched_rule = false;
    if let Some(g) = s.layout.remembered.get(&key).filter(|_| !key.is_empty()) {
        group = g.clone();
        reason = "记忆"
    }
    for (pattern, g) in rules {
        let matched = pattern.split('&').all(|k| {
            let k = k.trim();
            if let Some(v) = k.strip_prefix("category:") {
                category == v || (v == "文件夹" && dir)
            } else if let Some(v) = k.strip_prefix("ext:") {
                !dir && extension_match(v.trim_start_matches('.'), &e)
            } else if let Some(v) = k.strip_prefix("dir:") {
                dir && (v == "*" || name.contains(v))
            } else if let Some(v) = k.strip_prefix("target:") {
                key.contains(v)
            } else if let Some(v) = k.strip_prefix("name:") {
                name.contains(v)
            } else if let Some(v) = k.strip_prefix("path:") {
                p.to_string_lossy().to_lowercase().contains(v)
            } else {
                name.contains(k) || key.contains(k)
            }
        });
        if matched {
            group = g.clone();
            matched_rule = true;
            reason = "规则";
            break;
        }
    }
    if let Some(g) = s.layout.manual.get(p) {
        group = g.clone();
        matched_rule = false;
        reason = "手动"
    }
    if matches!(reason, "规则" | "手动" | "记忆") {
        score = 100;
    }
    Item {
        path: p.into(),
        score,
        title,
        key,
        group,
        reason: reason.into(),
        dir,
        portal: false,
        matched_rule,
        bytes: 0,
        modified: 0,
    }
}
pub fn roots(s: &Settings) -> Vec<PathBuf> {
    let mut dirs = vec![];
    for id in [0x10, 0x19] {
        if let Some(p) = crate::known(id) {
            dirs.push(p)
        }
    }
    if cfg!(feature = "pro") && s.programs {
        for id in [2, 23] {
            if let Some(p) = crate::known(id) {
                dirs.push(p)
            }
        }
    }
    dirs
}
pub type Cache = HashMap<PathBuf, (u64, String)>;
pub fn scan(s: &Settings, cache: &mut Cache) -> Vec<Item> {
    scan_paths(s, cache, roots(s))
}
pub fn effective_rules(s: &Settings, raw: &str) -> Vec<(String, String)> {
    let mut rules = parse_rules(raw).unwrap_or_default();
    let _ = s;

    #[cfg(feature = "pro")]
    for (key, p) in crate::widgets::plugins(&home().join("plugins")) {
        if !s.disabled_plugins.contains(&key) {
            rules.extend(parse_rules(&p.rules).unwrap_or_default())
        }
    }
    if cfg!(feature = "pro") {
        let mut plugins = files(&home().join("plugins"));
        plugins.sort();
        for p in plugins
            .into_iter()
            .filter(|p| p.extension().is_some_and(|s| s == "rules"))
            .take(32)
        {
            if !fs::symlink_metadata(&p).is_ok_and(|m| m.is_file() && m.len() < 65536) {
                continue;
            }
            if let Ok(content) = fs::read_to_string(p) {
                rules.extend(parse_rules(&content).unwrap_or_default())
            }
        }
    }

    rules
}
fn scan_paths(s: &Settings, cache: &mut Cache, dirs: Vec<PathBuf>) -> Vec<Item> {
    let rules = effective_rules(s, &s.rules);
    static LIBS: std::sync::Mutex<Option<(u64, Vec<String>)>> = std::sync::Mutex::new(None);
    let mut libs = LIBS.lock().unwrap_or_else(|e| e.into_inner());
    if libs
        .as_ref()
        .is_none_or(|(ts, _)| now().saturating_sub(*ts) > 300)
    {
        *libs = Some((now(), crate::catalog::discover()))
    }
    let installs = libs.as_ref().unwrap().1.clone();
    drop(libs);
    let mut items = vec![];
    let mut seen = HashSet::new();
    let own_dir = home();
    let mut pending: Vec<_> = dirs
        .into_iter()
        .enumerate()
        .map(|(i, p)| (p, if i < 2 { 0 } else { 5 }, None))
        .collect();
    for f in &s.layout.frames {
        if let Some(root) = &f.portal {
            pending.push((root.clone(), 0, Some(f.title.clone())))
        }
    }
    let mut add = |p: PathBuf, depth: usize, portal: Option<String>| -> Option<PathBuf> {
        let m = fs::symlink_metadata(&p).ok()?;
        if m.file_attributes() & 6 != 0
            || p.file_name()?.to_string_lossy().starts_with("~$")
            || p == own_dir
        {
            return None;
        }
        if depth > 0 && m.is_dir() {
            return (depth > 1 && m.file_attributes() & 1024 == 0).then_some(p);
        }
        let e = ext(&p);
        if depth > 0 && !matches!(e.as_str(), "lnk" | "url" | "exe") {
            return None;
        }
        if portal.is_none() && !seen.insert(p.clone()) {
            return None;
        }
        let dir = m.is_dir();
        let stamp = m.last_write_time();
        let key = if dir || portal.is_some() {
            String::new()
        } else if let Some((_, v)) = cache.get(&p).filter(|(t, _)| *t == stamp) {
            v.clone()
        } else {
            let v = match e.as_str() {
                "lnk" => shortcut(&p),
                "url" => url(&p),
                "exe" => crate::evidence::enrich(&p.to_string_lossy(), ""),
                _ => String::new(),
            };
            cache.insert(p.clone(), (stamp, v.clone()));
            v
        };
        let key = if installs.iter().any(|prefix| key.starts_with(prefix)) {
            format!("{key} [manifest]")
        } else {
            key
        };
        let mut i = classify(&p, key, dir, &rules, s);
        if let Some(g) = portal {
            i.group = g;
            i.portal = true;
            i.bytes = m.len();
            i.modified = stamp;
            i.reason = "映射".into()
        } else if let Some(label) = s.layout.aliases.get(&p) {
            i.title.clone_from(label);
        }
        items.push(i);
        None
    };
    for p in &s.layout.extra {
        add(p.clone(), 0, None);
    }
    while let Some((root, depth, portal)) = pending.pop() {
        for p in files(&root) {
            if let Some(sub) = add(p, depth, portal.clone()) {
                pending.push((sub, depth - 1, None))
            }
        }
    }
    cache.retain(|p, _| seen.contains(p));
    let order: HashMap<_, _> = s
        .layout
        .order
        .iter()
        .enumerate()
        .map(|(i, p)| (p, i))
        .collect();
    items.sort_by_cached_key(|it| {
        (
            order.get(&it.path).copied().unwrap_or(usize::MAX),
            it.title.to_lowercase(),
        )
    });
    items
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn games() {
        for (name, t) in [
            ("三角洲行动", "wegame.exe"),
            ("逆战", ""),
            ("幻兽帕鲁", ""),
            ("abc", "steam://rungameid/1623730"),
            ("abc", "palworld-win64-shipping.exe"),
        ] {
            assert_eq!(builtin(name, t, "lnk", false), "游戏")
        }
        assert_eq!(builtin("steam", "steam.exe", "lnk", false), "游戏平台");
        assert_ne!(builtin("幻兽帕鲁", "uninstall.exe", "lnk", false), "游戏");
    }
    #[test]
    fn applications() {
        assert_eq!(
            builtin("写文章", "c:\\office\\winword.exe", "lnk", false),
            "办公"
        );
        assert_eq!(builtin("excel", "", "xlsx", false), "文档");
        assert_eq!(builtin("幻兽帕鲁", "", "", true), "文件夹");
    }
    #[test]
    fn precedence() {
        let p = Path::new("test.lnk");
        let mut s = Settings::default();
        let rules = parse_rules("ext:lnk & target:word => 财务").unwrap();
        assert_eq!(
            classify(p, "winword.exe".into(), false, &rules, &s).group,
            "财务"
        );
        s.layout.manual.insert(p.into(), "例外".into());
        assert_eq!(
            classify(p, "winword.exe".into(), false, &rules, &s).group,
            "例外"
        );
    }
}

#[cfg(test)]
mod integration {
    use super::*;
    #[test]
    fn real_shortcut() {
        unsafe {
            CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok().unwrap();
            let link: IShellLinkW =
                CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).unwrap();
            let exe = std::env::current_exe().unwrap();
            link.SetPath(&HSTRING::from(exe.as_os_str())).unwrap();
            link.SetArguments(&HSTRING::from("steam://rungameid/1623730"))
                .unwrap();
            let p = std::env::temp_dir().join(format!(
                "自定义名称-{}-{}.lnk",
                std::process::id(),
                now()
            ));
            let file: IPersistFile = link.cast().unwrap();
            file.Save(&HSTRING::from(p.as_os_str()), true).unwrap();
            let target = shortcut(&p);
            fs::remove_file(&p).unwrap();
            drop(file);
            drop(link);
            CoUninitialize();
            assert!(target.contains("steam://rungameid/1623730"));
            assert_eq!(
                classify(&p, target, false, &[], &Settings::default()).group,
                "游戏"
            );
        }
    }
    #[test]
    fn desktop_and_portal() {
        let dir = std::env::temp_dir().join(format!("rf-scan-{}-{}", std::process::id(), now()));
        fs::create_dir_all(dir.join("项目目录")).unwrap();
        fs::write(
            dir.join("快捷入口.url"),
            "[InternetShortcut]\r\nURL=steam://run/1",
        )
        .unwrap();
        fs::write(dir.join("合同.pdf"), b"test").unwrap();
        let mut settings = Settings::default();
        settings.rules = "dir:项目 => 开发项目".into();
        let mut f = Frame::new("映射");
        f.portal = Some(dir.clone());
        settings.layout.frames.push(f);
        let mut cache = Cache::default();
        let items = scan_paths(&settings, &mut cache, vec![dir.clone()]);
        assert_eq!(items.iter().filter(|i| i.portal).count(), 3);
        for group in ["开发项目", "游戏", "文档"] {
            assert!(items.iter().any(|i| i.group == group), "{group}");
        }
        fs::rename(dir.join("合同.pdf"), dir.join("照片.png")).unwrap();
        let items = scan_paths(&settings, &mut cache, vec![dir]);
        assert!(items.iter().any(|i| i.group == "图片"));
    }
}
