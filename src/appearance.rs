use super::*;
use serde::{Deserialize, Serialize};
#[derive(Serialize, Deserialize, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Theme {
    version: u8,
    preset: usize,
    alpha: u8,
    icon: i32,
    gap: i32,
    radius: i32,
    font: i32,
    labels: bool,
    #[serde(default)]
    tile: bool,
    auto_hide: bool,
    animation: u8,
    blur: u8,
    wallpaper: bool,
    guides: bool,
}
impl Theme {
    pub fn from(l: &Layout) -> Self {
        Self {
            version: 1,
            preset: l.theme,
            alpha: l.alpha,
            icon: l.icon,
            gap: l.gap,
            radius: l.radius,
            font: l.font,
            labels: l.captions,
            tile: l.tile,
            auto_hide: l.auto_hide,
            animation: if l.animate { l.motion.max(1) } else { 0 },
            blur: l.blur,
            wallpaper: l.wallpaper,
            guides: l.guides,
        }
    }
    pub fn apply(self, l: &mut Layout) -> Result<(), String> {
        if self.version != 1 || self.preset >= 5 || self.animation > 4 || self.blur > 20 {
            return Err("主题格式或版本无效".into());
        }
        l.theme = self.preset;
        l.alpha = self.alpha;
        l.icon = self.icon;
        l.gap = self.gap;
        l.radius = self.radius;
        l.font = self.font;
        l.captions = self.labels;
        l.tile = self.tile;
        l.auto_hide = self.auto_hide;
        l.animate = self.animation != 0;
        l.motion = self.animation;
        l.blur = self.blur;
        l.wallpaper = self.wallpaper;
        l.guides = self.guides;
        l.normalize();
        Ok(())
    }
    pub fn load(path: &str, l: &mut Layout) -> Result<(), String> {
        let p = Path::new(path.trim_matches('"'));
        if !fs::metadata(p).is_ok_and(|m| m.is_file() && m.len() < 16384) {
            return Err("主题路径无效或文件过大".into());
        }
        let v: Self = serde_json::from_slice(&fs::read(p).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?;
        v.apply(l)
    }
    pub fn export(&self) -> std::io::Result<PathBuf> {
        let d = home().join("themes");
        fs::create_dir_all(&d)?;
        let p = d.join(format!("RustFrames-{}.theme.json", now()));
        atomic(&p, &serde_json::to_vec_pretty(self)?)?;
        Ok(d)
    }
}
pub struct Transition {
    pub start: std::time::Instant,
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub alpha: u8,
}
impl App {
    pub unsafe fn animate(&mut self, k: usize) -> Option<isize> {
        let v = &mut self.views[k];
        let Some(a) = v.transition.as_ref() else {
            return Some(0);
        };
        let f = (a.start.elapsed().as_secs_f32() / 0.235).min(1.);
        let d = (1. - f).powi(3);
        let motion = self.s.layout.motion;
        let delta = match motion {
            3 => d * 0.18,
            4 => d * (f * 10.).cos() * 0.2,
            _ => 0.,
        };
        let dx = (delta * a.width as f32 * 0.5) as i32;
        let dy = (delta * a.height as f32 * 0.5) as i32;
        SetWindowPos(
            v.hw,
            null_mut(),
            a.x + dx,
            a.y + dy + if motion == 2 { (d * 52.) as i32 } else { 0 },
            a.width - 2 * dx,
            a.height - 2 * dy,
            SWP_NOACTIVATE | SWP_NOZORDER,
        );
        SetLayeredWindowAttributes(v.hw, 0, (a.alpha as f32 * (1. - d)) as _, LWA_ALPHA);
        if f >= 1. {
            KillTimer(v.hw, 2);
            v.transition = None;
            post(v.hw, DECORATE, 0, 0)
        }
        redraw(v.hw);
        Some(0)
    }
}
#[test]
fn no_private_theme_data() {
    let mut l = Layout::default();
    l.extra.push("secret".into());
    l.ensure("笔记");
    l.frames[0].note = Some("secret".into());
    let theme = Theme::from(&l);
    assert!(!serde_json::to_string(&theme).unwrap().contains("secret"));
    let mut other = Layout::default();
    theme.apply(&mut other).unwrap();
    assert!(other.extra.is_empty())
}
