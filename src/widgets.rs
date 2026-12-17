use super::*;
use std::collections::BTreeMap;
use windows_sys::Win32::System::SystemInformation::GetLocalTime;
#[derive(serde::Deserialize, Clone)]
pub struct Plugin {
    pub title: String,
    #[serde(default)]
    pub template: String,
    #[serde(default)]
    pub rules: String,
    #[serde(default)]
    pub color: Option<u32>,
    #[serde(default)]
    pub every_seconds: u64,
}
pub fn plugins(dir: &Path) -> BTreeMap<String, Plugin> {
    let mut out = BTreeMap::new();
    for (name, template) in [
        ("数字时钟", "{date}   {weekday}\n{time}"),
        ("月历", "{calendar}"),
        ("倒计时", "{remaining}"),
        (
            "桌面概览",
            "当前共 {items} 个项目\n{games} 个游戏  ·  {folders} 个文件夹",
        ),
    ] {
        out.insert(
            name.into(),
            Plugin {
                title: name.into(),
                template: template.into(),
                rules: String::new(),
                color: None,
                every_seconds: 1,
            },
        );
    }
    let mut paths = files(dir);
    paths.sort();
    for p in paths
        .into_iter()
        .filter(|p| p.to_string_lossy().ends_with(".widget.json"))
        .take(64)
    {
        if !fs::symlink_metadata(&p).is_ok_and(|m| m.is_file() && m.len() <= 65536) {
            continue;
        }
        let Ok(data) = fs::read(&p) else { continue };
        let Ok(plugin) = serde_json::from_slice::<Plugin>(&data) else {
            continue;
        };
        if plugin.title.is_empty()
            || plugin.title.len() > 96
            || plugin.template.len() > 4096
            || parse_rules(&plugin.rules).is_err()
        {
            continue;
        }
        out.insert(
            p.file_name().unwrap().to_string_lossy().into_owned(),
            plugin,
        );
    }
    out
}
fn calendar(y: u16, m: u16, d: u16, day: u16) -> String {
    let days = match m {
        4 | 6 | 9 | 11 => 30,
        2 if y % 400 == 0 || y % 4 == 0 && y % 100 != 0 => 29,
        2 => 28,
        _ => 31,
    };
    let offset = (day as i32 - d as i32).rem_euclid(7);
    let mut s = format!(
        "{y} / {m:02}\n一   二   三   四   五   六   日\n{}",
        "      ".repeat(offset as _)
    );
    for n in 1..=days {
        if n == d {
            s.push_str(&format!("[{n:02}] "))
        } else {
            s.push_str(&format!("{n:02}    "))
        }
        if (n as i32 + offset) % 7 == 0 {
            s.push('\n')
        }
    }
    s
}
#[derive(Default)]
pub struct Widgets {
    pub entries: BTreeMap<String, Plugin>,
    values: BTreeMap<usize, (u64, String)>,
}
impl Widgets {
    pub fn reload(&mut self) {
        self.entries = plugins(&home().join("plugins"));
        self.values.clear()
    }
    pub fn value(&self, i: usize) -> String {
        self.values
            .get(&i)
            .map(|v| v.1.clone())
            .unwrap_or_else(|| "…".into())
    }
    pub fn refresh(&mut self, s: &Settings, items: &[Item], meter: &str) -> Vec<usize> {
        let mut changed = vec![];
        let mut t: SYSTEMTIME = unsafe { std::mem::zeroed() };
        unsafe { GetLocalTime(&mut t) };
        let dt = format!("{}-{:02}-{:02}", t.wYear, t.wMonth, t.wDay);
        let clock = format!("{:02}:{:02}:{:02}", t.wHour, t.wMinute, t.wSecond);
        for (j, f) in s.layout.frames.iter().enumerate() {
            let Some(key) = &f.widget else { continue };
            let Some(p) = self
                .entries
                .get(key)
                .filter(|_| !s.disabled_plugins.contains(key))
            else {
                if self
                    .values
                    .insert(j, (0, "组件已停用或缺失".into()))
                    .is_none()
                {
                    changed.push(j)
                }
                continue;
            };
            let record = self.values.entry(j).or_default();
            if record.0 > now() {
                continue;
            }
            let left = f.alarm.saturating_sub(now());
            let remaining = if f.alarm == 0 {
                "右键分区设置倒计时".into()
            } else {
                format!(
                    "{:02}:{:02}:{:02}",
                    left / 3600,
                    (left / 60) % 60,
                    left % 60
                )
            };
            let text = p
                .template
                .replace("{date}", &dt)
                .replace("{time}", &clock)
                .replace(
                    "{weekday}",
                    ["周日", "周一", "周二", "周三", "周四", "周五", "周六"][t.wDayOfWeek as usize],
                )
                .replace("{remaining}", &remaining)
                .replace(
                    "{calendar}",
                    &calendar(t.wYear, t.wMonth, t.wDay, t.wDayOfWeek),
                )
                .replace("{system}", meter)
                .replace("{items}", &items.len().to_string())
                .replace(
                    "{games}",
                    &items
                        .iter()
                        .filter(|i| i.group == "游戏")
                        .count()
                        .to_string(),
                )
                .replace(
                    "{folders}",
                    &items.iter().filter(|i| i.dir).count().to_string(),
                );
            record.0 = now() + p.every_seconds.clamp(1, 86400);
            if record.1 != text {
                record.1 = text;
                changed.push(j)
            }
        }
        changed
    }
}
impl App {
    pub unsafe fn widget_menu(&self, menu: HMENU) {
        let add = actions::sub(menu, "添加桌面组件");
        let plugins = actions::sub(menu, "启用或停用插件");
        for (n, (key, p)) in self.pro.widgets.entries.iter().enumerate() {
            let enabled = !self.s.disabled_plugins.contains(key);
            if !p.template.is_empty() && enabled {
                actions::add(add, 5000 + n, &p.title, false)
            }
            if key.ends_with(".json") {
                actions::add(plugins, 5100 + n, &p.title, enabled)
            }
        }
        actions::add(plugins, 5200, "重新加载插件", false);
    }
    pub fn widget_action(&mut self, id: usize) {
        if id == 5200 {
            self.pro.widgets.reload();
            self.changed();
            return;
        }
        let Some((key, p)) = self
            .pro
            .widgets
            .entries
            .iter()
            .nth(id % 100)
            .map(|(k, p)| (k.clone(), p.clone()))
        else {
            return;
        };
        self.checkpoint();
        if id >= 5100 {
            if self.s.disabled_plugins.contains(&key) {
                self.s.disabled_plugins.retain(|n| n != &key)
            } else {
                self.s.disabled_plugins.push(key)
            }
        } else {
            let mut f = Frame::new(&p.title);
            f.widget = Some(key);
            f.tint = p.color;
            self.s.layout.frames.push(f)
        }
        self.changed()
    }
}
#[test]
fn calendars() {
    assert!(calendar(2024, 2, 29, 4).contains("[29]"));
    assert!(!calendar(2025, 2, 28, 5).contains("29"))
}
#[test]
fn plugin_schema() {
    let s = serde_json::from_str::<Plugin>(include_str!("sample.widget.json")).unwrap();
    assert!(s.template.contains("{time}"));
    assert!(parse_rules(&s.rules).is_ok());
}
