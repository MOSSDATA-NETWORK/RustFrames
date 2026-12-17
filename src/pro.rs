use super::*;
use windows_sys::Win32::System::{Performance::*, Power::*, SystemInformation::*, Threading::*};
#[derive(Default)]
pub struct Pro {
    pub meter: String,
    query: isize,
    counters: [isize; 4],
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
            let v = if idx > 1 {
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
        self.meter=format!("{:02}:{:02}     CPU {}%    RAM {}%{}\nGPU 单引擎峰值 {}%\n磁盘 {} MiB/s     网络 {} KiB/s",st.wHour,st.wMinute,get(0,1.),ram.dwMemoryLoad,battery,get(3,1.),get(1,1048576.),get(2,1024.));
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
        if !self.hidden
            && self
                .views
                .iter()
                .any(|v| !v.folded && self.s.layout.frames.get(v.index).is_some_and(|f| f.meter))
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
                alarms.push(f.note.clone().unwrap_or_default())
            }
        }
        if !alarms.is_empty() {
            self.save();
            message(&format!("提醒\n{}", alarms.join("\n")))
        }
    }
    pub unsafe fn cli(&mut self, w: usize, l: isize) {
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
                    self.s.layout = s;
                    self.changed()
                }
            }
            _ => {}
        }
    }
}
pub unsafe fn command(h: HWND, args: &[String]) -> Result<i32, String> {
    if h.is_null() {
        return Ok(2);
    }
    let arg = args.get(2).map(|s| s.as_str()).unwrap_or_default();
    let (w, l) = match args[1].as_str() {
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
    Ok(if PostMessageW(h, CLI, w, l) == 0 {
        4
    } else {
        0
    })
}
