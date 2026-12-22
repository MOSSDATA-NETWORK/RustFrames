//! Interactive-surface regression scenarios using only in-memory fixtures.
use super::*;
impl App {
    pub unsafe fn exercise(&mut self) {
        if (self.step <= 8 && self.views.len() != 3) || self.painted == 0 {
            self.failed = true;
            self.shutdown();
            return;
        }
        let step = self.step;
        let check = match step {
            0 => {
                let h = self.views[0].hw;
                SetWindowPos(
                    h,
                    null_mut(),
                    32,
                    32,
                    468,
                    176,
                    SWP_NOZORDER | SWP_NOACTIVATE,
                );
                self.frame_event(0, WM_EXITSIZEMOVE, 0, 0);
                let valid = self.s.layout.frames[0].pos.is_some_and(|p| p[2] == 468);
                self.s.layout.frames[0].pos = None;
                self.organizer();
                let dialog = self.editor.as_ref().map(|e| e.hw).unwrap_or_default();
                if dialog.is_null() {
                    false
                } else {
                    SetWindowTextW(GetDlgItem(dialog, 52), wide("示例").as_ptr());
                    SendMessageW(GetDlgItem(dialog, 53), CB_SETCURSEL, 0, 0);
                    self.rule_event(65);
                    let made =
                        self.draft.rules.len() == 1 && self.draft.rules[0].ends_with(DEFAULTS[0]);
                    self.finish(false);
                    valid && made && self.s.rules.is_empty()
                }
            }
            1 => {
                self.command(373, 0, None, &[]);
                if IsWindowVisible(self.views[0].hw) != 0 {
                    self.failed = true;
                }
                for _ in 0..10 {
                    self.hub_event(WM_TIMER, 33, 0);
                }
                if IsWindowVisible(self.views[0].hw) == 0 {
                    self.failed = true;
                }
                self.edit(20, 0, None);
                if let Some(e) = &self.editor {
                    SetWindowTextW(e.edit, wide("临时分区").as_ptr());
                    self.finish(true);
                    let added = self.s.layout.frames.iter().any(|f| f.title == "临时分区");
                    self.command(322, usize::MAX, None, &[]);
                    added && self.s.layout.frames.len() == 3
                } else {
                    false
                }
            }
            2 => {
                self.s.layout.frames[0].tabs.push("分组 B".into());
                self.s.layout.frames[0].tabs.push("分组 C".into());
                self.command(6001, 0, None, &[]);
                self.command(441, 0, None, &[]);
                self.command(401, 0, None, &[]);
                self.command(410, 0, None, &[]);
                self.command(426, 0, None, &[]);
                self.command(418, 0, None, &[]);
                let f = &self.s.layout.frames[0];
                let edited = f.active == 2
                    && f.group() == "分组 B"
                    && f.rolls(&self.s.layout)
                    && f.style.bold
                    && f.style.icon == Some(64)
                    && f.style.border == Some(2);
                self.command(400, 0, None, &[]);
                self.filter();
                let ok = self.views[0].indices.is_empty();
                self.command(6000, 0, None, &[]);
                self.filter();
                self.frame_event(0, WM_NCLBUTTONDBLCLK, 0, 0);
                let folded = self.views[0].folded;
                self.s.layout.frames[0].collapsed = false;
                self.s.layout.animate = true;
                self.s.layout.motion = 3;
                let handles: Vec<_> = self.views.iter().map(|v| v.hw).collect();
                self.command(8, 0, None, &[]);
                self.rebuild();
                let stable = self.views.iter().map(|v| v.hw).eq(handles)
                    && self.views.iter().all(|v| {
                        let mut alpha = 0;
                        v.transition.is_none()
                            && IsWindowVisible(v.hw) != 0
                            && GetLayeredWindowAttributes(v.hw, null_mut(), &mut alpha, null_mut())
                                != 0
                            && alpha != 0
                    });
                self.command(8, 0, None, &[]);
                self.set_idle(Some(61));
                let dimmed = self.views.iter().all(|v| {
                    let mut alpha = 0;
                    GetLayeredWindowAttributes(v.hw, null_mut(), &mut alpha, null_mut()) != 0
                        && alpha == 61
                });
                self.set_idle(Some(0));
                let hidden = self.views.iter().all(|v| IsWindowVisible(v.hw) == 0);
                self.set_idle(None);
                let restored = self.views.iter().all(|v| IsWindowVisible(v.hw) != 0);
                edited && folded && ok && stable && dimmed && hidden && restored
            }
            3 => {
                let ok = self.views.iter().all(|v| v.transition.is_none());
                self.s.layout.animate = false;
                #[cfg(feature = "pro")]
                {
                    self.s.layout.frames[0].note =
                        Some("# 示例\n**重点**  [主页](https://example.org)\n- [x] 测试".into());
                    self.s.layout.frames[1].widget = Some("数字时钟".into());
                    self.pro.widgets.entries = widgets::plugins(&PathBuf::new());
                    self.pro.widgets.refresh(&self.s, &self.items, "");
                }
                self.rebuild();
                ok
            }
            4 => {
                #[cfg(feature = "pro")]
                let ok = self.views[0]
                    .canvas
                    .as_ref()
                    .is_some_and(|c| c.note.is_some())
                    && self.pro.widgets.value(1).contains(':');
                #[cfg(not(feature = "pro"))]
                let ok = true;
                self.s = Settings::default();
                self.s.organize = true;
                for name in DEFAULTS {
                    self.s.layout.ensure(name);
                }
                self.rebuild();
                ok
            }
            5 => {
                self.edit(27, usize::MAX, None);
                self.editor
                    .as_ref()
                    .is_some_and(|e| IsWindowVisible(e.hw) != 0 && IsWindowVisible(e.edit) != 0)
            }
            6 => {
                let h = self.editor.as_ref().unwrap().hw;
                SendMessageW(
                    GetDlgItem(h, 401),
                    windows_sys::Win32::UI::Controls::TBM_SETPOS,
                    1,
                    52,
                );
                self.finish(true);
                let changed = self.s.layout.icon == 52;
                self.s.rules =
                    "dir:项目 => 文件夹\ncategory:办公 => 办公\ncategory:游戏 => 游戏".into();
                self.organizer();
                self.draft.items = [
                    "季度报告.pdf",
                    "项目资料",
                    "Microsoft Word.lnk",
                    "幻兽帕鲁.lnk",
                ]
                .into_iter()
                .map(|name| Item {
                    path: name.into(),
                    dir: name == "项目资料",
                    ..Default::default()
                })
                .collect();
                self.rule_event(0);
                changed
                    && !self.draft.items[0].matched_rule
                    && self.draft.items[1..]
                        .iter()
                        .all(|i| options::included(&self.s, i))
                    && self.draft.items.iter().map(|item| item.group.as_str()).eq([
                        "文档",
                        "文件夹",
                        "办公",
                        "游戏",
                    ])
            }
            7 => {
                let visible = self
                    .editor
                    .as_ref()
                    .is_some_and(|e| IsWindowVisible(e.hw) != 0);
                self.finish(false);
                self.edit(20, usize::MAX, None);
                visible
            }
            8 => {
                self.finish(false);
                portal::verify(self.hub) && self.exercise_options()
            }
            _ => {
                KillTimer(self.hub, 27);
                self.shutdown();
                return;
            }
        };
        if !check || self.failed {
            let _=fs::write(std::env::current_exe().unwrap().with_extension("exercise-failure.txt"),format!("step={step} check={check} failed={} views={} painted={} organize={} hide={} options={}",self.failed,self.views.len(),self.painted,self.s.organize,self.s.hide_icons,self.options.is_some()));
            self.failed = true;
            KillTimer(self.hub, 27);
            self.shutdown();
            PostQuitMessage(10 + step as i32);
            return;
        }
        self.step += 1;
    }
}
#[test]
fn watcher() {
    use std::sync::mpsc::channel;
    let root = std::env::temp_dir().join(format!("rf-notify-{}-{}", std::process::id(), now()));
    fs::create_dir_all(&root).unwrap();
    let (send, rx) = channel();
    let mut w = notify::recommended_watcher(move |event: notify::Result<notify::Event>| {
        if let Ok(e) = event {
            let _ = send.send(e);
        }
    })
    .unwrap();
    w.watch(&root, RecursiveMode::NonRecursive).unwrap();
    let folder = root.join("新建文件夹");
    fs::create_dir(&folder).unwrap();
    let e = rx.recv_timeout(std::time::Duration::from_secs(5)).unwrap();
    assert!(e.paths.iter().any(|p| p.ends_with("新建文件夹")));
    let renamed = root.join("项目001");
    fs::rename(&folder, &renamed).unwrap();
    let mut ok = false;
    for _ in 0..6 {
        let Ok(e) = rx.recv_timeout(std::time::Duration::from_secs(2)) else {
            break;
        };
        if e.paths.iter().any(|p| p.ends_with("项目001")) {
            ok = true;
            break;
        }
    }
    assert!(ok);
    drop(w);
    fs::remove_dir(renamed).unwrap();
    fs::remove_dir(root).unwrap()
}

#[derive(Default)]
pub struct Stress {
    pub long: bool,
    pub since: Option<std::time::Instant>,
    pub baseline: Option<[usize; 4]>,
}
impl Stress {
    pub unsafe fn sample() -> [usize; 4] {
        use windows_sys::Win32::System::{ProcessStatus::*, Threading::*};
        let h = GetCurrentProcess();
        let mut n = 0;
        GetProcessHandleCount(h, &mut n);
        let mut m: PROCESS_MEMORY_COUNTERS = std::mem::zeroed();
        m.cb = std::mem::size_of_val(&m) as _;
        let cb = m.cb;
        GetProcessMemoryInfo(h, &mut m, cb);
        [
            GetGuiResources(h, GR_GDIOBJECTS) as _,
            GetGuiResources(h, GR_USEROBJECTS) as _,
            n as _,
            m.PagefileUsage / 1024,
        ]
    }
}
impl App {
    pub unsafe fn stress_step(&mut self) {
        let Some(since) = self.stress.since else {
            return;
        };
        if self.step % 5 == 0 {
            let sample = Stress::sample();
            if self.step == 25 {
                self.stress.baseline = Some(sample)
            }
            if let Some(base) = self.stress.baseline {
                if sample[0] > base[0] + 6
                    || sample[1] > base[1] + 8
                    || sample[2] > base[2] + 48
                    || sample[3] > base[3] + 24 * 1024
                {
                    self.failed = true;
                }
            }
            let log = std::env::current_exe()
                .unwrap()
                .with_extension(if self.stress.long {
                    "soak.json"
                } else {
                    "stress.json"
                });
            let report = serde_json::json!({"cycles":self.step,"painted":self.painted,"elapsed_ms":since.elapsed().as_millis(),"baseline":self.stress.baseline,"gdi_user_handles_private_kib":sample,"failed":self.failed});
            let _ = atomic(&log, report.to_string().as_bytes());
            if self.failed
                || if self.stress.long {
                    since.elapsed().as_secs() >= 86400
                } else {
                    self.step >= 300
                }
            {
                KillTimer(self.hub, 28);
                self.shutdown();
                return;
            }
        }
        self.step += 1;
        self.s.layout.theme = self.step % 5;
        self.rebuild();
        for k in 0..self.views.len() {
            self.render(k);
            if self.views[k].canvas.is_none() {
                self.failed = true;
            }
        }
        if self.stress.long && self.step == 26 {
            SetTimer(self.hub, 28, 60000, None);
        }
    }
}
