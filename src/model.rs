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
    pub generated: bool,
    pub caption: Option<String>,
    pub title: String,
    pub tabs: Vec<String>,
    pub tab_labels: BTreeMap<String, String>,
    pub active: usize,
    pub pos: Option<[i32; 4]>,
    pub portal: Option<PathBuf>,
    pub portal_home: Option<PathBuf>,
    pub portal_filter: String,
    pub folders_first: bool,
    pub details: bool,
    pub portal_sort: u8,
    #[serde(skip)]
    pub shell_drop: bool,
    pub descending: bool,
    pub dock: u8,
    pub center_title: bool,
    pub auto_roll: Option<bool>,
    pub style: FrameStyle,
    pub hide_count: bool,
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
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub widget_input: String,
    pub slide_interval: Option<u64>,
    pub slide_fit: u8,
    pub slide_rescan: Option<bool>,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct FrameStyle {
    pub bold: bool,
    pub title_size: Option<i32>,
    pub title_color: Option<u32>,
    pub text_color: Option<u32>,
    pub border_color: Option<u32>,
    pub border: Option<u8>,
    pub icon: Option<i32>,
    pub spacing: Option<i32>,
}
impl Frame {
    pub fn interval(&self) -> u64 {
        self.slide_interval.unwrap_or(10).clamp(1, 86400)
    }
    pub fn rolls(&self, l: &Layout) -> bool {
        self.theme.unwrap_or(l.theme) == 4 || self.auto_roll.unwrap_or(l.auto_hide)
    }
    pub fn metrics(&self, l: &Layout) -> (i32, i32) {
        (
            self.style.icon.unwrap_or(l.icon).clamp(20, 96),
            self.style.spacing.unwrap_or(l.gap).clamp(0, 40),
        )
    }
    pub fn new(title: &str) -> Self {
        Self {
            title: title.into(),
            ..Default::default()
        }
    }
    pub fn label(&self) -> &str {
        if let (Some(dir), Some(root)) = (&self.portal, &self.portal_home) {
            if dir != root {
                if let Some(name) = dir.file_name().and_then(|n| n.to_str()) {
                    return name;
                }
            }
        }
        if self.active == 0 {
            self.caption.as_deref().unwrap_or(&self.title)
        } else {
            self.tab_name(self.group())
        }
    }
    pub fn tab_name<'a>(&'a self, group: &'a str) -> &'a str {
        self.tab_labels
            .get(group)
            .map(String::as_str)
            .unwrap_or(group)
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
    pub hide_scrollbars: bool,
    pub portal_watermark: bool,
    pub tile: bool,
    pub wallpaper: bool,
    pub manual: BTreeMap<PathBuf, String>,
    pub aliases: BTreeMap<PathBuf, String>,
    pub order: Vec<PathBuf>,
    pub remembered: BTreeMap<String, String>,
    pub extra: Vec<PathBuf>,
}
impl Default for Layout {
    fn default() -> Self {
        Self {
            frames: Vec::new(),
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
            hide_scrollbars: false,
            portal_watermark: false,
            tile: false,
            wallpaper: false,
            manual: Default::default(),
            aliases: Default::default(),
            order: vec![],
            remembered: Default::default(),
            extra: vec![],
        }
    }
}
impl Layout {
    pub fn targets(&self) -> impl Iterator<Item = &str> {
        self.frames
            .iter()
            .filter(|f| f.ordinary() && !f.generated)
            .flat_map(|f| {
                std::iter::once(f.title.as_str()).chain(f.tabs.iter().map(String::as_str))
            })
    }
    pub fn accepts(&self, group: &str) -> bool {
        self.targets().any(|name| name == group)
    }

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
    pub english: bool,
    pub diagnostics: bool,
    pub interface_mode: u8,
    pub draw_frames: bool,
    pub setup_done: bool,
    pub organize: bool,
    pub single_click: bool,
    pub hotkeys: bool,
    pub bindings: [String; 3],
    pub snapshots: BTreeMap<String, (Layout, bool)>,
    pub roll_delay: u32,
    pub portal_details: bool,
    pub fade_after: u32,
    pub fade_percent: u32,
    pub hide_after: u32,
    pub layout: Layout,
    pub watch: bool,
    pub auto_move: bool,
    pub move_to: BTreeMap<String, PathBuf>,
    // Explicit, session-only tray command. Ignore the old organizer's persisted flag.
    #[serde(skip)]
    pub hide_icons: bool,
    pub show_dot: bool,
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
impl Settings {
    pub fn idle_opacity(&self, seconds: u32, solid: bool) -> Option<u8> {
        if self.hide_after != 0 && seconds >= self.hide_after {
            Some(0)
        } else if !solid && self.fade_after != 0 && seconds >= self.fade_after {
            Some(((self.fade_percent.clamp(1, 100) * 255 + 50) / 100) as u8)
        } else {
            None
        }
    }
}
#[test]
fn idle_boundaries() {
    let mut s = Settings::default();
    assert_eq!(s.idle_opacity(999, false), None);
    s.fade_after = 10;
    s.hide_after = 20;
    assert_eq!(s.idle_opacity(9, false), None);
    assert_eq!(s.idle_opacity(10, false), Some(102));
    assert_eq!(s.idle_opacity(11, true), None);
    assert_eq!(s.idle_opacity(20, true), Some(0));
    assert_eq!(s.idle_opacity(0, false), None);
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            layout: Layout::default(),
            english: false,
            diagnostics: false,
            interface_mode: 0,
            draw_frames: false,
            setup_done: false,
            organize: false,
            single_click: false,
            hotkeys: true,
            bindings: [
                "Ctrl+Alt+F".into(),
                "Ctrl+Alt+S".into(),
                "Ctrl+Alt+O".into(),
            ],
            snapshots: Default::default(),
            roll_delay: 750,
            portal_details: false,
            fade_after: 0,
            fade_percent: 40,
            hide_after: 0,
            watch: true,
            auto_move: false,
            move_to: Default::default(),
            hide_icons: false,
            show_dot: false,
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
    let base = base.join(if cfg!(feature = "pro") {
        "RustFrames-Pro.data"
    } else {
        "RustFrames-Lite.data"
    });
    let id = crate::tools::instance_name();
    if id.is_empty() {
        base
    } else {
        base.join(format!("instance-{id}"))
    }
}
pub fn load(path: &Path) -> io::Result<Settings> {
    let raw: serde_json::Value = serde_json::from_slice(&fs::read(path)?)?;
    let legacy = raw.get("organize").is_none();
    let old_organizer = raw.get("hide_icons").is_some();
    let mut s: Settings = serde_json::from_value(raw)?;
    if legacy {
        // Keep old layouts intact. Empty, uncustomized RC2 starter groups
        // are generated frames, not user-authored frames.
        s.organize = false;
        for f in &mut s.layout.frames {
            if crate::classify::legacy_category(&f.title)
                && f.ordinary()
                && f.tabs.is_empty()
                && f.pos.is_none()
                && f.tint.is_none()
                && f.theme.is_none()
                && !f.locked
                && !s.layout.manual.values().any(|g| g == &f.title)
            {
                f.generated = true;
            }
        }
    }
    if old_organizer {
        s.auto_move = false;
        if s.layout.targets().next().is_none() || s.rules.trim().is_empty() {
            s.organize = false;
        }
    }
    for (l, _) in s.snapshots.values_mut() {
        l.normalize()
    }
    s.interface_mode = s.interface_mode.min(2);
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
        assert_eq!(t.layout.frames.len(), 1);
        assert_eq!(files(&d).len(), 2);
    }
    #[test]
    fn preserves_rc2_manual_data_without_starting_automation() {
        let file = std::env::temp_dir().join(format!("rf-old-{}.json", std::process::id()));
        fs::write(&file,r#"{"layout":{"frames":[{"title":"文件夹"},{"title":"办公","tabs":["工作"]},{"title":"资料"},{"title":"图片"}],"manual":{"item":"图片"}},"move_to":{"文档":"D:/archive"}}"#).unwrap();
        let s = load(&file).unwrap();
        assert!(!s.auto_move && !s.organize && !s.setup_done);
        assert!(s.layout.frames[0].generated);
        assert!(!s.layout.frames[1..].iter().any(|f| f.generated));
        assert_eq!(s.layout.manual.len(), 1);
        assert_eq!(s.move_to.len(), 1);
    }
    #[test]
    fn upgrade_does_not_hide_or_move() {
        let path =
            std::env::temp_dir().join(format!("rf-rc5-{}-{}.json", std::process::id(), now()));
        let previous = serde_json::json!({"hide_icons":true,"organize":true,"auto_move":true,"rules":"ext:pdf => 工作","layout":{"frames":[{"title":"游戏","generated":true},{"title":"工作"}]}});
        fs::write(&path, previous.to_string()).unwrap();
        let s = load(&path).unwrap();
        fs::remove_file(path).unwrap();
        assert!(!s.hide_icons && !s.auto_move);
        assert!(s.organize);
        assert_eq!(s.layout.targets().collect::<Vec<_>>(), vec!["工作"]);
        assert!(serde_json::to_value(&s)
            .unwrap()
            .get("hide_icons")
            .is_none());
    }
    #[test]
    fn bad_rule() {
        assert!(parse_rules(" => 测试").is_err());
        assert!(parse_rules("abc => ").is_err());
    }
}
