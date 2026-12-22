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
        ("计算器", "单击输入算式"),
        ("终端", "单击打开 Windows 命令提示符"),
        ("图片轮播", "单击设置图片目录"),
        ("本机 IP", "IPv4"),
        ("音频电平", "输出峰值"),
        ("系统队列", "{system}"),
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
                every_seconds: match name {
                    "本机 IP" => 30,
                    "图片轮播" => 10,
                    _ => 1,
                },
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
    keys: BTreeMap<usize, (String, String, u64, bool)>,
    pictures: BTreeMap<usize, Vec<PathBuf>>,
}
impl Widgets {
    pub fn reload(&mut self) {
        self.entries = plugins(&home().join("plugins"));
        self.pictures.clear();
        self.keys.clear();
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
        let valid = |i: &usize| s.layout.frames.get(*i).is_some_and(|f| f.widget.is_some());
        self.keys.retain(|i, _| valid(i));
        self.pictures.retain(|i, _| valid(i));
        self.values.retain(|i, _| valid(i));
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
                self.pictures.remove(&j);
                self.keys.remove(&j);
                if self
                    .values
                    .get(&j)
                    .is_none_or(|v| v.1 != "组件已停用或缺失")
                {
                    self.values.insert(j, (0, "组件已停用或缺失".into()));
                    changed.push(j)
                }
                continue;
            };
            let signature = (
                key.clone(),
                f.widget_input.clone(),
                f.interval(),
                f.slide_rescan.unwrap_or(true),
            );
            if self.keys.get(&j) != Some(&signature) {
                self.pictures.remove(&j);
                self.keys.insert(j, signature);
                self.values.remove(&j);
            }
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
            let mut text = p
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
            let mut refresh = p.every_seconds.clamp(1, 86400);
            match key.as_str() {
                "计算器" => {
                    if let Some(x) = builtin::calc(&f.widget_input) {
                        text = format!("{}\n= {x}", f.widget_input)
                    }
                }
                "本机 IP" => text = builtin::addresses(),
                "音频电平" => text = builtin::level(),
                "系统队列" => text = meter.lines().last().unwrap_or("正在采样…").into(),
                "图片轮播" if !f.widget_input.is_empty() => {
                    let interval = f.interval();
                    refresh = interval - now() % interval;
                    if f.slide_rescan.unwrap_or(true) {
                        self.pictures.remove(&j);
                    }
                    let list = self
                        .pictures
                        .entry(j)
                        .or_insert_with(|| builtin::pictures(Path::new(&f.widget_input)));
                    text = if list.is_empty() {
                        "没有可显示的本地图片".into()
                    } else {
                        list[(now() / interval) as usize % list.len()]
                            .to_string_lossy()
                            .into_owned()
                    }
                }
                _ => {}
            }
            record.0 = now() + refresh;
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
                actions::add(
                    add,
                    5000 + n,
                    if key.ends_with(".json") {
                        &p.title
                    } else {
                        tr(&p.title)
                    },
                    false,
                )
            }
            actions::add(
                plugins,
                5100 + n,
                if key.ends_with(".json") {
                    &p.title
                } else {
                    tr(&p.title)
                },
                enabled,
            )
        }
        actions::add(plugins, 5200, tr("重新加载插件"), false);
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
fn disable_and_restore() {
    let mut s = Settings::default();
    let mut f = Frame::new("算式");
    f.widget = Some("计算器".into());
    f.widget_input = "3*7".into();
    s.layout.frames.push(f);
    let mut w = Widgets {
        entries: plugins(&PathBuf::new()),
        ..Default::default()
    };
    w.refresh(&s, &[], "");
    assert!(w.value(0).contains("21"));
    s.disabled_plugins.push("计算器".into());
    assert_eq!(w.refresh(&s, &[], ""), [0]);
    assert!(w.value(0).contains("停用"));
    s.disabled_plugins.clear();
    assert_eq!(w.refresh(&s, &[], ""), [0]);
    assert!(w.value(0).contains("21"));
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
