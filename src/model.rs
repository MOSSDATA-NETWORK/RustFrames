use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs, io,
    path::{Path, PathBuf},
};

pub const THEMES: [&str; 5] = [
    "Fluent · 浅色",
    "Minimal · 极简玻璃",
    "Liquid · 液态玻璃",
    "Bento · 卡片",
    "Invisible · 隐形",
];
pub const DEFAULTS: [&str; 3] = ["游戏", "办公", "文件夹"];

#[derive(Clone, Serialize, Deserialize, Default, Debug)]
#[serde(default)]
pub struct Frame {
    pub title: String,
    pub tabs: Vec<String>,
    pub active: usize,
    pub pos: Option<[i32; 4]>,
    pub portal: Option<PathBuf>,
    pub theme: Option<usize>,
    pub collapsed: bool,
    pub locked: bool,
    pub hidden: bool,
    pub tint: Option<u32>,
    pub note: Option<String>,
    pub alarm: u64,
    pub repeat: u64,
    pub meter: bool,
    pub widget: Option<String>,
}
impl Frame {
    pub fn new(title: &str) -> Self {
        Self {
            title: title.into(),
            ..Default::default()
        }
    }
    pub fn group(&self) -> &str {
        self.tabs
            .get(self.active.wrapping_sub(1))
            .map_or(&self.title, String::as_str)
    }
    pub fn ordinary(&self) -> bool {
        self.portal.is_none() && self.note.is_none() && !self.meter && self.widget.is_none()
    }
}
#[derive(Clone, Serialize, Deserialize, Debug)]
#[serde(default)]
pub struct Layout {
    pub frames: Vec<Frame>,
    pub theme: usize,
    pub alpha: u8,
    pub icon: i32,
    pub gap: i32,
    pub radius: i32,
    pub font: i32,
    pub auto_hide: bool,
    pub animate: bool,
    pub motion: u8,
    pub blur: u8,
    pub guides: bool,
    pub quiet: bool,
    pub snap: bool,
    pub pin_desktop: bool,
    pub captions: bool,
    pub tile: bool,
    pub wallpaper: bool,
    pub manual: BTreeMap<PathBuf, String>,
    pub order: Vec<PathBuf>,
    pub remembered: BTreeMap<String, String>,
    pub extra: Vec<PathBuf>,
}
impl Default for Layout {
    fn default() -> Self {
        Self {
            frames: DEFAULTS.iter().map(|t| Frame::new(t)).collect(),
            theme: 1,
            alpha: 230,
            icon: 40,
            gap: 12,
            radius: 16,
            font: 13,
            auto_hide: false,
            animate: false,
            motion: 0,
            blur: 5,
            guides: true,
            quiet: false,
            snap: true,
            pin_desktop: true,
            captions: true,
            tile: false,
            wallpaper: false,
            manual: Default::default(),
            order: vec![],
            remembered: Default::default(),
            extra: vec![],
        }
    }
}
impl Layout {
    pub fn ensure(&mut self, t: &str) {
        if !self
            .frames
            .iter()
            .any(|f| f.title == t || f.tabs.iter().any(|tab| tab == t))
        {
            self.frames.push(Frame::new(t))
        }
    }
    pub fn normalize(&mut self) {
        self.theme = self.theme.min(4);
        self.motion = self.motion.min(4);
        self.blur = self.blur.min(20);
        self.icon = self.icon.clamp(20, 96);
        self.gap = self.gap.clamp(4, 40);
        self.radius = self.radius.clamp(0, 48);
        self.font = self.font.clamp(10, 24);
        self.alpha = self.alpha.max(75);
        for f in &mut self.frames {
            f.theme = f.theme.map(|i| i.min(4));
            f.active = f.active.min(f.tabs.len());
        }
    }
}
#[derive(Clone, Serialize, Deserialize, Debug)]
#[serde(default)]
pub struct Settings {
    pub layout: Layout,
    pub watch: bool,
    pub move_to: BTreeMap<String, PathBuf>,
    pub hide_icons: bool,
    pub last_display: String,
    pub displays: BTreeMap<String, Vec<(String, Option<[i32; 4]>)>>,
    pub disabled_plugins: Vec<String>,
    pub rules: String,
    pub profiles: BTreeMap<String, Layout>,
    pub auto_profiles: String,
    pub programs: bool,
    pub startup_theme: Option<Layout>,
    pub ignored: Vec<String>,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            layout: Layout::default(),
            watch: true,
            move_to: Default::default(),
            hide_icons: false,
            last_display: String::new(),
            displays: Default::default(),
            disabled_plugins: vec![],
            rules: String::new(),
            profiles: BTreeMap::new(),
            auto_profiles: String::new(),
            programs: false,
            startup_theme: None,
            ignored: vec![],
        }
    }
}
pub fn home() -> PathBuf {
    let base = std::env::current_exe()
        .unwrap()
        .parent()
        .unwrap()
        .to_owned();
    base.join(if cfg!(feature = "pro") {
        "RustFrames-Pro.data"
    } else {
        "RustFrames-Lite.data"
    })
}
pub fn load(path: &Path) -> io::Result<Settings> {
    let mut s: Settings = serde_json::from_slice(&fs::read(path)?)?;
    s.layout.normalize();
    for l in s.profiles.values_mut() {
        l.normalize()
    }
    Ok(s)
}
pub fn save(dir: &Path, s: &Settings) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    let dst = dir.join("settings.json");
    if dst.exists() {
        let day = now() / 86400;
        let bak = dir.join(format!("daily-{day}.json"));
        if !bak.exists() {
            fs::copy(&dst, &bak)?;
            for p in files(dir) {
                if let Some(n) = p
                    .file_stem()
                    .and_then(|t| t.to_str())
                    .and_then(|t| t.strip_prefix("daily-"))
                    .and_then(|t| t.parse::<u64>().ok())
                {
                    if p.extension().is_some_and(|e| e == "json") && day.saturating_sub(n) > 14 {
                        let _ = fs::remove_file(p);
                    }
                }
            }
        }
    }
    atomic(&dst, &serde_json::to_vec_pretty(s)?)
}
pub fn atomic(path: &Path, data: &[u8]) -> io::Result<()> {
    use io::Write;
    let tmp = path.with_extension("tmp");
    let mut fp = fs::File::create(&tmp)?;
    fp.write_all(data)?;
    fp.sync_all()?;
    drop(fp);
    fs::rename(tmp, path)
}
pub fn files(dir: &Path) -> Vec<PathBuf> {
    fs::read_dir(dir)
        .into_iter()
        .flatten()
        .filter_map(|e| e.ok().map(|x| x.path()))
        .collect()
}
pub fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

pub fn parse_rules(text: &str) -> Result<Vec<(String, String)>, String> {
    let mut result = vec![];
    for (i, line) in text.lines().enumerate() {
        let l = line.trim();
        if l.is_empty() || l.starts_with('#') {
            continue;
        }
        if let Some((from, to)) = l.split_once("=>") {
            if !to.trim().is_empty()
                && from
                    .split('&')
                    .all(|s| !s.trim().is_empty() && !s.trim().ends_with(':'))
            {
                result.push((from.trim().to_lowercase(), to.trim().into()));
                continue;
            }
        }
        return Err(format!("第 {} 行格式错误，请使用 关键词 => 分类", i + 1));
    }
    Ok(result)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn round_trip() {
        let mut s = Settings::default();
        s.layout.ensure("开发");
        s.layout.ensure("开发");
        s.layout.frames[0].tabs.push("平台".into());
        s.layout.ensure("平台");
        let d = std::env::temp_dir().join(format!("rf-layout-{}", std::process::id()));
        save(&d, &s).unwrap();
        save(&d, &s).unwrap();
        let t = load(&d.join("settings.json")).unwrap();
        assert_eq!(t.layout.frames.len(), 4);
        assert_eq!(files(&d).len(), 2);
    }
    #[test]
    fn bad_rule() {
        assert!(parse_rules(" => 测试").is_err());
        assert!(parse_rules("abc => ").is_err());
    }
}
