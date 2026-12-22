use super::*;
use windows_sys::Win32::System::{Performance::*, Power::*, SystemInformation::*, Threading::*};
#[derive(Default)]
pub struct Pro {
    pub widgets: widgets::Widgets,
    pub meter: String,
    query: isize,
    counters: [isize; 6],
    pub active: String,
    pub previous: Option<Layout>,
    wallpaper: PathBuf,
}
impl Drop for Pro {
    fn drop(&mut self) {
        unsafe {
            if self.query != 0 {
                PdhCloseQuery(self.query);
            }
        }
    }
}
unsafe fn foreground() -> String {
    let mut pid = 0;
    GetWindowThreadProcessId(GetForegroundWindow(), &mut pid);
    let proc = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
    if proc.is_null() {
        return String::new();
    }
    let mut buf = [0; 2048];
    let mut len = buf.len() as u32;
    QueryFullProcessImageNameW(proc, 0, buf.as_mut_ptr(), &mut len);
    CloseHandle(proc);
    decode(&buf)
        .rsplit('\\')
        .next()
        .unwrap_or("")
        .to_lowercase()
}
unsafe fn read_array(counter: isize, sum: bool) -> Option<f64> {
    let mut bytes = 0;
    let mut count = 0;
    PdhGetFormattedCounterArrayW(counter, PDH_FMT_DOUBLE, &mut bytes, &mut count, null_mut());
    if bytes == 0 || bytes > 8_000_000 {
        return None;
    }
    let mut storage = vec![0u64; (bytes as usize).div_ceil(8)];
    let base = storage.as_mut_ptr() as *mut PDH_FMT_COUNTERVALUE_ITEM_W;
    if PdhGetFormattedCounterArrayW(counter, PDH_FMT_DOUBLE, &mut bytes, &mut count, base) != 0 {
        return None;
    }
    let mut result = None;
    for it in std::slice::from_raw_parts(base, count as usize) {
        if it.FmtValue.CStatus <= 1 {
            let val = it.FmtValue.Anonymous.doubleValue;
            result = Some(if sum {
                result.unwrap_or(0.) + val
            } else {
                val.max(result.unwrap_or(0.))
            })
        }
    }
    result
}
impl Pro {
    pub unsafe fn sample(&mut self) {
        if self.query == 0 && PdhOpenQueryW(null(), 0, &mut self.query) == 0 {
            for (idx, p) in [
                r"\Processor(_Total)\% Processor Time",
                r"\PhysicalDisk(_Total)\Disk Bytes/sec",
                r"\Network Interface(*)\Bytes Total/sec",
                r"\GPU Engine(*)\Utilization Percentage",
                r"\System\Processor Queue Length",
                r"\PhysicalDisk(_Total)\Current Disk Queue Length",
            ]
            .iter()
            .enumerate()
            {
                PdhAddEnglishCounterW(self.query, wide(p).as_ptr(), 0, &mut self.counters[idx]);
            }
        }
        PdhCollectQueryData(self.query);
        let get = |idx: usize, unit: f64| {
            let counter = self.counters[idx];
            let mut value: PDH_FMT_COUNTERVALUE = std::mem::zeroed();
            let v = if matches!(idx, 2 | 3) {
                read_array(counter, idx == 2)
            } else if PdhGetFormattedCounterValue(counter, PDH_FMT_DOUBLE, null_mut(), &mut value)
                == 0
                && value.CStatus <= 1
            {
                Some(value.Anonymous.doubleValue)
            } else {
                None
            };
            v.map(|v| format!("{:.1}", v / unit)).unwrap_or("—".into())
        };
        let mut ram: MEMORYSTATUSEX = std::mem::zeroed();
        ram.dwLength = std::mem::size_of_val(&ram) as _;
        GlobalMemoryStatusEx(&mut ram);
        let mut power: SYSTEM_POWER_STATUS = std::mem::zeroed();
        GetSystemPowerStatus(&mut power);
        let battery = if power.BatteryLifePercent <= 100 {
            format!("   电池 {}%", power.BatteryLifePercent)
        } else {
            String::new()
        };
        let mut st: SYSTEMTIME = std::mem::zeroed();
        GetLocalTime(&mut st);
        self.meter=format!("{:02}:{:02}     CPU {}%    RAM {}%{}\nGPU 单引擎峰值 {}%\n磁盘 {} MiB/s     网络 {} KiB/s\nCPU 排队 {}    磁盘排队 {}",st.wHour,st.wMinute,get(0,1.),ram.dwMemoryLoad,battery,get(3,1.),get(1,1048576.),get(2,1024.),get(4,1.),get(5,1.));
    }
}
impl App {
    pub unsafe fn tick(&mut self) {
        if self.editor.is_some() || self.drag.is_some() {
            return;
        }
        if self.s.layout.wallpaper {
            let mut buf = [0u16; 1024];
            SystemParametersInfoW(SPI_GETDESKWALLPAPER, 1024, buf.as_mut_ptr() as _, 0);
            let path = PathBuf::from(decode(&buf));
            if path != self.pro.wallpaper {
                self.accent = self.g.accent(&path).unwrap_or(0);
                self.pro.wallpaper = path;
                for v in &self.views {
                    redraw(v.hw)
                }
            }
        }
        if !self.s.auto_profiles.trim().is_empty() {
            let app = foreground();
            if !app.is_empty() && !app.contains("rustframes") {
                let dst = parse_rules(&self.s.auto_profiles)
                    .unwrap_or_default()
                    .into_iter()
                    .find(|(k, _)| *k == app)
                    .map(|t| t.1)
                    .unwrap_or_default();
                if dst != self.pro.active {
                    let layout = if dst.is_empty() {
                        self.pro.previous.take()
                    } else {
                        self.s.profiles.get(&dst).cloned()
                    };
                    if let Some(l) = layout {
                        if self.pro.active.is_empty() {
                            self.pro.previous = Some(self.s.layout.clone())
                        }
                        self.pro.active = dst;
                        self.s.layout = l;
                        self.changed();
                        return;
                    }
                }
            }
        }
        let mut mode = 0;
        let _ = SHQueryUserNotificationState(&mut mode);
        let pause = matches!(
            mode,
            QUNS_RUNNING_D3D_FULL_SCREEN | QUNS_PRESENTATION_MODE | QUNS_BUSY
        ) || self.s.layout.quiet;
        if !pause && !self.hidden && self.s.layout.frames.iter().any(|f| f.widget.is_some()) {
            let changed = self
                .pro
                .widgets
                .refresh(&self.s, &self.items, &self.pro.meter);
            for v in &self.views {
                if changed.contains(&v.index) {
                    redraw(v.hw)
                }
            }
        }
        if !pause
            && !self.hidden
            && self.views.iter().any(|v| {
                !v.folded
                    && self.s.layout.frames.get(v.index).is_some_and(|f| {
                        f.meter
                            || f.widget
                                .as_ref()
                                .and_then(|k| self.pro.widgets.entries.get(k))
                                .is_some_and(|p| p.template.contains("{system}"))
                    })
            })
        {
            self.pro.sample();
            for v in &self.views {
                if self.s.layout.frames.get(v.index).is_some_and(|f| f.meter) {
                    redraw(v.hw)
                }
            }
        }
        let mut alarms = vec![];
        for f in &mut self.s.layout.frames {
            if f.alarm != 0 && f.alarm <= now() {
                f.alarm = if f.repeat > 0 {
                    now().saturating_add(f.repeat)
                } else {
                    0
                };
                alarms.push(f.note.clone().unwrap_or_else(|| f.title.clone()))
            }
        }
        if !alarms.is_empty() {
            self.save();
            message(&format!("提醒\n{}", alarms.join("\n")))
        }
    }
    pub unsafe fn cli(&mut self, w: usize, l: isize) -> bool {
        if self.smoke || self.editor.is_some() || self.options.is_some() {
            return false;
        }
        if (7..=15).contains(&w) || (1000..=1999).contains(&w) {
            if l < 0 || self.s.layout.frames.get(l as usize).is_none() {
                return false;
            }
            let f = &self.s.layout.frames[l as usize];
            if w >= 1000 && (!f.ordinary() || w - 1000 > f.tabs.len()) {
                return false;
            }
            self.checkpoint();
            let f = &mut self.s.layout.frames[l as usize];
            match w {
                7 | 8 => f.hidden = w == 8,
                9 | 10 => f.locked = w == 9,
                11 | 12 => f.collapsed = w == 11,
                13..=15 => f.auto_roll = [Some(true), Some(false), None][w - 13],
                _ => f.active = w - 1000,
            }
            self.changed();
            return true;
        }
        match w {
            1 if self.hidden => self.toggle(),
            2 if !self.hidden => self.toggle(),
            3 => self.request(),
            4 => self.search(),
            5 if (0..5).contains(&l) => {
                self.checkpoint();
                self.s.layout.theme = l as _;
                for f in &mut self.s.layout.frames {
                    f.theme = None
                }
                self.changed()
            }
            6 if l >= 0 => {
                if let Some(s) = self.s.profiles.values().nth(l as _).cloned() {
                    self.checkpoint();
                    self.pro.previous = None;
                    self.pro.active.clear();
                    self.s.layout = s;
                    self.changed()
                }
            }
            _ => {}
        }
        true
    }
}
pub unsafe fn command(h: HWND, args: &[String]) -> Result<i32, String> {
    if h.is_null() {
        return Ok(2);
    }
    let arg = args.get(2).map(|s| s.as_str()).unwrap_or_default();
    let (w, l) = match args[1].as_str() {
        "frame" if args.len() == 5 && arg == "auto-roll" => {
            let w = match args[3].as_str() {
                "enable" => 13,
                "disable" => 14,
                "inherit" => 15,
                _ => return Ok(3),
            };
            let Ok(i @ 1..) = args[4].parse::<isize>() else {
                return Ok(3);
            };
            (w, i - 1)
        }
        "tab" if args.len() == 5 && arg == "select" => {
            let Ok(i @ 1..) = args[3].parse::<isize>() else {
                return Ok(3);
            };
            let Ok(index @ 0..=999) = args[4].parse::<usize>() else {
                return Ok(3);
            };
            (1000 + index, i - 1)
        }
        "frame" if args.len() == 4 => {
            let Some(n) = ["show", "hide", "lock", "unlock", "roll", "unroll"]
                .iter()
                .position(|v| *v == arg)
            else {
                return Ok(3);
            };
            let Some(i) = args[3].parse::<isize>().ok().filter(|i| *i > 0) else {
                return Ok(3);
            };
            (7 + n, i - 1)
        }
        "show" => (1, 0),
        "hide" => (2, 0),
        "refresh" => (3, 0),
        "search" => (4, 0),
        "theme" => match arg.parse::<isize>() {
            Ok(i @ 1..=5) => (5, i - 1),
            _ => return Ok(3),
        },
        "profile" => {
            let s = load(&home().join("settings.json")).map_err(|e| e.to_string())?;
            if let Some(i) = s.profiles.keys().position(|p| p == arg) {
                (6, i as isize)
            } else {
                return Ok(3);
            }
        }
        _ => return Ok(3),
    };
    let mut result = 0;
    Ok(
        if SendMessageTimeoutW(
            h,
            CLI,
            w,
            l,
            SMTO_ABORTIFHUNG | SMTO_BLOCK,
            5000,
            &mut result,
        ) == 0
            || result == 0
        {
            4
        } else {
            0
        },
    )
}

pub fn alarm(text: &str) -> Result<(u64, u64), String> {
    use windows_sys::Win32::System::Time::*;
    let mut words = text.split_whitespace();
    let first = words.next().ok_or("请填写提醒时间")?;
    let when = if first.contains('-') {
        let time = words.next().ok_or("请填写时分")?;
        let parts = first
            .split('-')
            .chain(time.split(':'))
            .map(str::parse::<u16>)
            .collect::<Result<Vec<_>, _>>()
            .map_err(|_| "时间格式应为 YYYY-MM-DD HH:MM")?;
        let [year, month, day, hour, minute] = parts[..] else {
            return Err("时间格式应为 YYYY-MM-DD HH:MM".into());
        };
        let local = SYSTEMTIME {
            wYear: year,
            wMonth: month,
            wDay: day,
            wHour: hour,
            wMinute: minute,
            wSecond: 0,
            wMilliseconds: 0,
            wDayOfWeek: 0,
        };
        let mut utc = local;
        let mut file = FILETIME {
            dwLowDateTime: 0,
            dwHighDateTime: 0,
        };
        if unsafe {
            TzSpecificLocalTimeToSystemTime(null(), &local, &mut utc) == 0
                || SystemTimeToFileTime(&utc, &mut file) == 0
        } {
            return Err("无效的本地日期或时间".into());
        }
        let seconds = ((file.dwHighDateTime as u64) << 32 | file.dwLowDateTime as u64) / 10_000_000;
        let value = seconds.saturating_sub(11644473600);
        if value <= now() {
            return Err("时间已经过去".into());
        }
        value
    } else {
        let n = first.parse::<u32>().map_err(|_| "分钟数无效")?;
        if n == 0 {
            0
        } else {
            now() + n as u64 * 60
        }
    };
    let repeat = words
        .next()
        .unwrap_or("0")
        .parse::<u32>()
        .map_err(|_| "间隔应为分钟数")? as u64
        * 60;
    if words.next().is_some() {
        return Err("多余参数".into());
    }
    Ok((when, repeat))
}
#[test]
fn schedule() {
    assert!(alarm("2100-02-29 10:30").is_err());
    assert_eq!(alarm("2099-12-01 12:00 30").unwrap().1, 1800);
    assert_eq!(alarm("0 0").unwrap(), (0, 0));
    assert!(alarm("15 0").unwrap().0 > now());
}
