#![windows_subsystem = "windows"]
mod catalog;
mod commands;
mod language;
#[cfg(feature = "pro")]
mod writes;
use language::tr;
mod portal;
mod tools;
thread_local! {static EXPORT:RefCell<Option<Vec<PathBuf>>>=const{RefCell::new(None)};}
mod classify;
mod exercise;
mod import;
mod model;
mod options;
mod organizer;
mod ui;
use organizer::Draft;
mod render;
use classify::*;
use model::*;
use render::*;
use std::{
    cell::RefCell,
    ffi::OsStr,
    fs,
    os::windows::ffi::OsStrExt,
    path::{Path, PathBuf},
    ptr::{null, null_mut},
    sync::mpsc,
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::{Com::*, LibraryLoader::*},
    UI::{HiDpi::*, Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
};

fn wide(s: impl AsRef<OsStr>) -> Vec<u16> {
    s.as_ref().encode_wide().chain(Some(0)).collect()
}
fn decode(s: &[u16]) -> String {
    String::from_utf16_lossy(s.split(|x| *x == 0).next().unwrap_or_default())
}
fn known(id: i32) -> Option<PathBuf> {
    unsafe {
        let mut b = [0; 260];
        (SHGetFolderPathW(null_mut(), id, null_mut(), 0, b.as_mut_ptr()) == 0)
            .then(|| PathBuf::from(decode(&b)))
    }
}

use notify::{RecommendedWatcher, RecursiveMode, Watcher};
use windows_sys::Win32::UI::Accessibility::*;
mod actions;
mod appearance;
#[cfg(feature = "pro")]
mod builtin;
mod desktop;
mod drawing;
#[cfg(feature = "pro")]
mod markdown;
#[cfg(feature = "pro")]
mod pro;
mod shell;
#[cfg(feature = "pro")]
mod widgets;
const NAME: &str = if cfg!(feature = "pro") {
    "RustFrames Pro"
} else {
    "RustFrames Lite"
};
const RETRY_WATCH: u32 = WM_APP + 20;
const READY: u32 = WM_APP + 1;
const DIRTY: u32 = WM_APP + 2;
const TRAY: u32 = WM_APP + 3;
const REFRESH: u32 = WM_APP + 4;
const REBUILD: u32 = WM_APP + 5;
const EDIT_DONE: u32 = WM_APP + 6;
const MENU: u32 = WM_APP + 7;
const CLI: u32 = WM_APP + 8;
const SHOW: u32 = WM_APP + 9;
const SEARCH: u32 = WM_APP + 10;
const DECORATE: u32 = WM_APP + 11;
const WM_MOUSELEAVE: u32 = 0x02A3;
const PANEL: u32 = WM_APP + 13;
const DESKTOP_ACTIVE: u32 = WM_APP + 14;

// Explorer can raise its desktop over bottom-layer windows on Win+D.
// Watch the foreground transition without hooking into the Explorer process.
unsafe extern "system" fn foreground_event(
    _: HWINEVENTHOOK,
    _: u32,
    h: HWND,
    _: i32,
    _: i32,
    _: u32,
    _: u32,
) {
    if h.is_null() {
        return;
    }
    let mut name = [0; 64];
    GetClassNameW(h, name.as_mut_ptr(), 64);
    if matches!(decode(&name).as_str(), "Progman" | "WorkerW") {
        APP.with(|slot| {
            if let Ok(s) = slot.try_borrow() {
                if let Some(a) = s.as_ref() {
                    post(a.hub, DESKTOP_ACTIVE, 0, 0)
                }
            }
        });
    }
}
const FCLASS: &str = "RustFrames.Frame";
const ECLASS: &str = "RustFrames.Editor";
const MCLASS: &str = "RustFrames.Controller";
fn title() -> Vec<u16> {
    wide(tools::name())
}
fn message(s: &str) {
    unsafe {
        MessageBoxW(
            null_mut(),
            wide(s).as_ptr(),
            title().as_ptr(),
            MB_OK | MB_ICONINFORMATION,
        );
    }
}
fn yes(s: &str) -> bool {
    unsafe {
        MessageBoxW(
            null_mut(),
            wide(s).as_ptr(),
            title().as_ptr(),
            MB_YESNO | MB_DEFBUTTON2 | MB_ICONQUESTION,
        ) == IDYES
    }
}
fn open(p: impl AsRef<OsStr>) {
    unsafe {
        if ShellExecuteW(
            null_mut(),
            wide("open").as_ptr(),
            wide(p).as_ptr(),
            null(),
            null(),
            SW_SHOWNORMAL,
        ) as usize
            <= 32
        {
            message("无法打开目标，请检查文件路径或默认程序。")
        }
    }
}
fn instance() -> HINSTANCE {
    unsafe { GetModuleHandleW(null()) }
}
fn post(h: HWND, m: u32, w: usize, l: isize) {
    unsafe {
        PostMessageW(h, m, w, l);
    }
}
fn rect_of(h: HWND) -> RECT {
    unsafe {
        let mut r = std::mem::zeroed();
        GetWindowRect(h, &mut r);
        r
    }
}
fn pointer() -> POINT {
    unsafe {
        let mut p = std::mem::zeroed();
        GetCursorPos(&mut p);
        p
    }
}
fn local(h: HWND) -> POINT {
    unsafe {
        let mut p = pointer();
        ScreenToClient(h, &mut p);
        p
    }
}
fn redraw(h: HWND) {
    unsafe {
        InvalidateRect(h, null(), 0);
    }
}
fn grid(h: HWND, l: &Layout) -> Grid {
    unsafe {
        let mut r = std::mem::zeroed();
        GetClientRect(h, &mut r);
        Grid::new(
            r.right,
            r.bottom,
            GetDpiForWindow(h).max(96) as f32 / 96.,
            l,
        )
    }
}
#[derive(Default)]
struct View {
    frame_name: String,
    drop_path: Option<PathBuf>,
    accepts_files: bool,
    pinned: bool,
    decoration: Option<(i32, i32, i32, u8)>,
    transition: Option<appearance::Transition>,
    hw: HWND,
    index: usize,
    canvas: Option<Canvas>,
    start: usize,
    selection: portal::Selection,
    hover: Option<usize>,
    control: Option<i32>,
    folded: bool,
    peek: u32,
    indices: Vec<usize>,
}
struct Editor {
    hw: HWND,
    edit: HWND,
    kind: u32,
    index: usize,
    path: PathBuf,
}
struct App {
    copied: Option<PathBuf>,
    stress: exercise::Stress,
    step: usize,
    exercise: bool,
    topology: String,
    guides: [HWND; 2],
    draft: Draft,
    page: usize,
    pages: usize,
    hub: HWND,
    s: Settings,
    g: Graphics,
    views: Vec<View>,
    items: Vec<Item>,
    undo: Vec<Settings>,
    watcher: Option<RecommendedWatcher>,
    tx: mpsc::Sender<(usize, Settings)>,
    rx: mpsc::Receiver<(usize, Vec<Item>, Vec<moves::Candidate>, bool)>,
    generation: usize,
    dot: HWND,
    drawing: drawing::Drawing,
    drag: Option<(usize, usize, POINT)>,
    editor: Option<Editor>,
    options: Option<options::Options>,
    scanned: bool,
    pending_moves: Vec<moves::Candidate>,
    query: String,
    hidden: bool,
    idle_alpha: Option<u8>,
    accent: u32,
    taskbar: u32,
    smoke: bool,
    painted: usize,
    failed: bool,
    shutdown: bool,
    #[cfg(feature = "pro")]
    pro: pro::Pro,
}
thread_local! {static APP:RefCell<Option<App>>=const{RefCell::new(None)};}
impl App {
    fn persistent_settings(&self) -> Settings {
        #[cfg(feature = "pro")]
        if let Some(previous) = &self.pro.previous {
            let mut s = self.s.clone();
            s.profiles.insert(self.pro.active.clone(), s.layout);
            s.layout = previous.clone();
            return s;
        }
        self.s.clone()
    }
    fn checkpoint(&mut self) {
        if self.undo.len() >= 24 {
            self.undo.remove(0);
        }
        self.undo.push(self.s.clone());
    }
    fn save(&self) {
        if !self.smoke {
            let snapshot = self.persistent_settings();
            if let Err(e) = model::save(&home(), &snapshot) {
                message(&format!("无法保存配置：{e}"))
            }
        }
    }
    fn changed(&mut self) {
        unsafe {
            self.configure_idle();
        }
        // Keep the current page for menu edits. Rebuild already handles the
        // case where a layout change removes that page.
        unsafe {
            self.update_drawing();
        }
        #[cfg(feature = "pro")]
        if !self.pro.active.is_empty() {
            self.s
                .profiles
                .insert(self.pro.active.clone(), self.s.layout.clone());
        }
        self.save();
        self.after_edit();
    }
    fn after_edit(&mut self) {
        self.watch();
        self.request();
        post(self.hub, REBUILD, 0, 0)
    }
    fn request(&mut self) {
        if self.smoke {
            return;
        }
        self.generation += 1;
        let _ = self.tx.send((self.generation, self.s.clone()));
    }
    fn watch(&mut self) {
        self.watcher = None;
        if self.smoke || !self.s.watch {
            return;
        }
        let hub = self.hub as usize;
        let Ok(mut watch) = notify::recommended_watcher(move |r: notify::Result<notify::Event>| {
            if !matches!(r,Ok(ref e) if e.kind.is_access()) {
                post(hub as _, DIRTY, 0, 0)
            }
        }) else {
            message("目录监听初始化失败，请手动刷新");
            return;
        };
        for p in roots(&self.s)
            .into_iter()
            .chain(self.s.layout.frames.iter().filter_map(|f| f.portal.clone()))
        {
            if watch.watch(&p, RecursiveMode::NonRecursive).is_err() && p.is_dir() {
                post(self.hub, RETRY_WATCH, 0, 0);
            }
        }
        self.watcher = Some(watch)
    }
    fn accept(&mut self, items: Vec<Item>) {
        tools::log(
            !self.smoke && self.s.diagnostics,
            "scan",
            self.s.layout.frames.len(),
            items.len(),
        );
        if self.drag.take().is_some() {
            unsafe {
                ReleaseCapture();
            }
        }
        self.scanned = true;
        self.items = items;
        self.filter();
        self.sync_icons();
        unsafe { self.scan_status() }
    }
    fn filter(&mut self) {
        for v in &mut self.views {
            let Some(f) = self.s.layout.frames.get(v.index) else {
                continue;
            };
            v.selection = Default::default();
            v.indices = self
                .items
                .iter()
                .enumerate()
                .filter(|(_, i)| {
                    options::included(&self.s, i)
                        && i.group == f.group()
                        && i.portal == f.portal.is_some()
                        && portal_accept(f, i)
                        && (!i.portal || i.path.parent() == f.portal.as_deref())
                        && i.title.to_lowercase().contains(&self.query)
                })
                .map(|(i, _)| i)
                .collect();
            if f.portal.is_some() {
                portal::sort(&mut v.indices, &self.items, f);
            }
            v.hover = None;
            v.control = None;
            v.start = 0;
            redraw(v.hw);
        }
    }
    fn tray(&self, action: u32) {
        unsafe {
            let mut data: NOTIFYICONDATAW = std::mem::zeroed();
            data.cbSize = std::mem::size_of_val(&data) as _;
            data.hWnd = self.hub;
            data.uID = 42;
            data.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
            data.uCallbackMessage = TRAY;
            data.hIcon = LoadIconW(null_mut(), IDI_APPLICATION);
            let remaining = self.views.iter().map(|v| v.peek).max().unwrap_or_default();
            let name = tools::name();
            let tip = if remaining > 0 {
                wide(format!("{name} · {remaining} 秒后恢复分区"))
            } else {
                wide(format!("{name} · 右键选项，双击显示或隐藏分区"))
            };
            data.szTip[..tip.len()].copy_from_slice(&tip);
            Shell_NotifyIconW(action, &data);
        }
    }
    unsafe fn configure_idle(&mut self) {
        self.set_idle(None);
        KillTimer(self.hub, 34);
        if !self.smoke && (self.s.hide_after != 0 || self.s.fade_after != 0) {
            SetTimer(self.hub, 34, 1000, None);
        }
    }
    unsafe fn set_idle(&mut self, alpha: Option<u8>) {
        let previous = self.idle_alpha;
        if previous == alpha {
            return;
        }
        self.idle_alpha = alpha;
        for v in &self.views {
            if alpha == Some(0) {
                ShowWindow(v.hw, SW_HIDE);
                continue;
            }
            if let Some((_, _, _, base)) = v.decoration {
                SetLayeredWindowAttributes(v.hw, 0, base.min(alpha.unwrap_or(255)), LWA_ALPHA);
            }
            if previous == Some(0) && !self.hidden && v.peek == 0 {
                ShowWindow(v.hw, SW_SHOWNOACTIVATE);
                redraw(v.hw);
            }
        }
    }
    unsafe fn idle_tick(&mut self) {
        let mut info = LASTINPUTINFO {
            cbSize: std::mem::size_of::<LASTINPUTINFO>() as _,
            dwTime: 0,
        };
        if self.hidden
            || self.editor.is_some()
            || self.options.is_some()
            || self.drag.is_some()
            || self.views.iter().any(|v| v.transition.is_some())
            || GetLastInputInfo(&mut info) == 0
        {
            self.set_idle(None);
            return;
        }
        let secs = windows_sys::Win32::System::SystemInformation::GetTickCount()
            .wrapping_sub(info.dwTime)
            / 1000;
        self.set_idle(self.s.idle_opacity(secs, self.g.prefs.solid));
    }
    fn toggle(&mut self) {
        self.hidden = !self.hidden;
        unsafe {
            self.set_idle(None);
        }
        self.sync_icons();
        for v in &mut self.views {
            v.peek = 0;
            if self.hidden {
                v.canvas = None;
            }
            unsafe {
                ShowWindow(
                    v.hw,
                    if self.hidden {
                        SW_HIDE
                    } else {
                        SW_SHOWNOACTIVATE
                    },
                );
                if !self.hidden {
                    redraw(v.hw);
                }
            }
        }
    }
    unsafe fn shutdown(&mut self) {
        self.shutdown = true;
        self.close_options();
        self.stop_drawing();
        self.update_restore_dot(false);
        self.clear_guides();
        if !self.smoke {
            let _ = shell::icons(false);
        }
        self.save();
        tools::log(
            !self.smoke && self.s.diagnostics,
            "exit",
            self.s.layout.frames.len(),
            self.items.len(),
        );
        self.tray(NIM_DELETE);
        for n in 1..=3 {
            UnregisterHotKey(self.hub, n);
        }
        for v in self.views.drain(..) {
            portal::revoke(v.hw);
            DestroyWindow(v.hw);
        }
        if let Some(e) = self.editor.take() {
            DestroyWindow(e.hw);
        }
        PostQuitMessage(if self.smoke && (self.painted == 0 || self.failed) {
            2
        } else {
            0
        });
    }
    unsafe fn hub_event(&mut self, m: u32, w: usize, l: isize) -> Option<isize> {
        #[cfg(feature = "pro")]
        if m == WM_COPYDATA {
            return Some(writes::receive(self, l));
        }
        if matches!(m, WM_SETTINGCHANGE | WM_SYSCOLORCHANGE) {
            ui::system_changed();
            self.refresh_panels();
        }
        match m {
            RETRY_WATCH => {
                SetTimer(self.hub, 29, 30000, None);
            }
            WM_TIMER if w == 29 => {
                KillTimer(self.hub, 29);
                self.watch();
                self.request()
            }
            READY => {
                while let Ok((g, items, proposed, pending)) = self.rx.try_recv() {
                    if g == self.generation {
                        self.accept(items);
                        if pending {
                            SetTimer(self.hub, 26, 5200, None);
                        }
                        if let Some(dir) = known(16) {
                            for c in proposed {
                                if let Err(err) = moves::auto_commit(c, &dir, &home()) {
                                    message(&format!("自动移动已跳过：{err}"))
                                }
                            }
                        }
                    }
                }
            }
            DIRTY => {
                SetTimer(self.hub, 20, 750, None);
            }
            REFRESH => self.request(),
            REBUILD => self.rebuild(),
            DESKTOP_ACTIVE => {
                if self.s.layout.pin_desktop && !self.hidden && self.idle_alpha != Some(0) {
                    let mut name = [0; 64];
                    GetClassNameW(GetForegroundWindow(), name.as_mut_ptr(), 64);
                    if matches!(decode(&name).as_str(), "Progman" | "WorkerW") {
                        for v in &self.views {
                            if v.peek != 0 {
                                continue;
                            }
                            SetWindowPos(
                                v.hw,
                                HWND_TOP,
                                0,
                                0,
                                0,
                                0,
                                SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW,
                            );
                        }
                    }
                }
            }
            PANEL => self.show_options(),
            SHOW => self.toggle(),
            SEARCH => self.search(),
            CLI => {
                #[cfg(feature = "pro")]
                return Some(self.cli(w, l) as _);
            }
            EDIT_DONE => self.finish(w != 0),
            MENU if w < self.s.layout.frames.len() => {
                self.menu(w, if l < 0 { None } else { Some(l as usize) })
            }
            WM_TIMER if matches!(w as u32, READY | DIRTY | REBUILD) => {
                KillTimer(self.hub, w);
                post(self.hub, w as u32, 0, 0);
            }
            WM_TIMER if w == 34 => self.idle_tick(),
            WM_TIMER if w == 32 => self.drawing_tick(),
            WM_TIMER if w == 26 => {
                KillTimer(self.hub, 26);
                self.request()
            }
            WM_TIMER if w == 20 => {
                KillTimer(self.hub, 20);
                self.request();
            }
            WM_TIMER if w == 21 => {
                KillTimer(self.hub, 21);
                let to = shell::topology();
                shell::switch(&mut self.s, &self.topology, &to);
                self.s.last_display = to.clone();
                self.topology = to;
                self.save();
                self.rebuild();
            }
            WM_TIMER if w == 22 => {
                #[cfg(feature = "pro")]
                self.tick();
            }
            WM_TIMER if w == 28 => self.stress_step(),
            WM_TIMER if w == 27 => self.exercise(),
            WM_TIMER if w == 24 => self.shutdown(),
            WM_TIMER if w == 23 => {
                if self.painted < 3 || self.views.len() != 3 {
                    self.failed = true
                }
                if self.s.layout.theme == 1 {
                    self.show_options();
                    if self.options.as_ref().is_none_or(|e| {
                        e.hw.is_null()
                            || IsWindowVisible(e.hw) == 0
                            || IsWindowVisible(GetDlgItem(e.hw, 360)) == 0
                    }) {
                        self.failed = true
                    }
                    self.toggle();
                    if self.views.iter().any(|v| v.canvas.is_some()) {
                        self.failed = true;
                    }
                    self.toggle();
                }
                if self.s.layout.theme == 2 {
                    self.close_options();
                }
                #[cfg(feature = "pro")]
                if self.s.layout.theme == 2 {
                    self.pro.sample();
                    if self.pro.meter.is_empty() {
                        self.failed = true
                    }
                }
                if self.s.layout.theme < 4 {
                    self.s.layout.theme += 1;
                    self.painted = 0;
                    self.rebuild();
                } else {
                    KillTimer(self.hub, 23);
                    self.shutdown();
                }
            }
            TRAY if l as u32 == WM_RBUTTONUP => self.menu(usize::MAX, None),
            TRAY if l as u32 == WM_LBUTTONDBLCLK => {
                if self.views.is_empty() {
                    self.show_options();
                } else {
                    self.toggle();
                }
            }
            WM_TIMER if w == 33 => {
                for v in &mut self.views {
                    if v.peek == 0 {
                        continue;
                    }
                    v.peek -= 1;
                    if v.peek == 0 && !self.hidden && self.idle_alpha != Some(0) {
                        ShowWindow(v.hw, SW_SHOWNOACTIVATE);
                        SetWindowPos(
                            v.hw,
                            if self.s.layout.pin_desktop && !self.smoke {
                                shell::anchor()
                            } else {
                                HWND_TOP
                            },
                            0,
                            0,
                            0,
                            0,
                            SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW | SWP_NOACTIVATE,
                        );
                        redraw(v.hw);
                    }
                }
                if self.views.iter().all(|v| v.peek == 0) {
                    KillTimer(self.hub, 33);
                    self.sync_icons();
                }
                if !self.smoke {
                    self.tray(NIM_MODIFY);
                }
            }
            WM_HOTKEY if w == 1 => self.toggle(),
            WM_HOTKEY if w == 2 => self.search(),
            WM_HOTKEY if w == 3 => self.show_options(),
            WM_SETTINGCHANGE | WM_SYSCOLORCHANGE
                if w == SPI_SETDESKWALLPAPER as usize
                    || self.g.prefs != desktop::DisplayPrefs::read() =>
            {
                self.g.wall = None;
                post(self.hub, REBUILD, 0, 0)
            }
            WM_DISPLAYCHANGE => {
                SetTimer(self.hub, 21, 600, None);
            }
            WM_ENDSESSION if w != 0 => self.shutdown(),
            WM_CLOSE => self.shutdown(),
            _ if !self.smoke && m == self.taskbar => {
                self.tray(NIM_ADD);
                SetTimer(self.hub, 21, 1000, None);
            }
            _ => return None,
        }
        Some(0)
    }
}

unsafe extern "system" fn proc(hwnd: HWND, m: u32, w: usize, l: isize) -> isize {
    if w == 0 && matches!(m, WM_MEASUREITEM | WM_DRAWITEM) && ui::menu_message(m, l) {
        return 1;
    }
    let result = APP.with(|cell| {
        let Ok(mut slot) = cell.try_borrow_mut() else {
            // A menu runs a nested message loop. Defer scan delivery until it closes.
            if matches!(m, READY | DIRTY | REBUILD) {
                // Preserve the reason. A scan arriving during a popup must not
                // become a layout change when the menu closes.
                SetTimer(hwnd, m as usize, 120, None);
            }
            return None;
        };
        let a = slot.as_mut()?;
        if a.shutdown {
            return None;
        }
        if hwnd == a.dot {
            return a.dot_event(m);
        }
        if hwnd == a.hub {
            a.hub_event(m, w, l)
        } else if a.options.as_ref().is_some_and(|o| o.hw == hwnd) {
            a.options_event(m, w)
        } else if a.editor.as_ref().is_some_and(|e| e.hw == hwnd) {
            a.editor_event(m, w)
        } else {
            let idx = a.views.iter().position(|v| v.hw == hwnd)?;
            a.frame_event(idx, m, w, l)
        }
    });
    if m == WM_MOUSEMOVE {
        let export = EXPORT.with(|e| e.take());
        if let Some(path) = export {
            if portal::export(hwnd, &path).is_err() {
                message("无法将该项目拖到资源管理器。")
            }
        }
    }
    result.unwrap_or_else(|| DefWindowProcW(hwnd, m, w, l))
}
unsafe fn start() -> Result<i32, String> {
    let mut args: Vec<String> = std::env::args().collect();
    tools::select(&mut args)?;

    if let Some(code) = commands::run(&args) {
        return Ok(code);
    }
    if args.get(1).is_some_and(|s| s == "--check-desktop") {
        CoInitializeEx(null(), COINIT_APARTMENTTHREADED as _);
        let mut s = Settings::default();
        let dirs = roots(&s);
        let readable = dirs.iter().filter(|d| fs::read_dir(d).is_ok()).count();
        let items = scan(&s, &mut Cache::default());
        let before = s.layout.frames.len();
        s.organize = true;

        let matched = items
            .iter()
            .filter(|i| {
                s.layout
                    .frames
                    .iter()
                    .filter(|f| f.group() == i.group && f.portal.is_some() == i.portal)
                    .count()
                    == 1
            })
            .count();
        let report = serde_json::json!({"roots":dirs.len(),"readable":readable,"items":items.len(),"directories":items.iter().filter(|x|x.dir).count(),"initial_frames":before,"organized_frames":s.layout.frames.len(),"assigned_once":matched,"explorer_list":shell::icon_list().is_some()});
        CoUninitialize();
        let file = std::env::current_exe()
            .map_err(|e| e.to_string())?
            .with_extension("desktop-check.json");
        atomic(&file, report.to_string().as_bytes()).map_err(|e| e.to_string())?;
        return Ok(
            if matched == 0 && readable > 0 && before == 0 && s.layout.frames.is_empty() {
                0
            } else {
                2
            },
        );
    }
    if args.get(1).is_some_and(|s| s == "--check-shell") {
        CoInitializeEx(null(), COINIT_APARTMENTTHREADED as _);
        let status = if shell::topology().is_empty() {
            3
        } else if shell::desktop_view()
            .and_then(|v| v.GetCurrentFolderFlags())
            .is_err()
        {
            4
        } else if shell::icon_list().is_none() {
            6
        } else if shell::anchor() == HWND_BOTTOM {
            5
        } else {
            0
        };
        CoUninitialize();
        return Ok(status);
    }
    if args.get(1).is_some_and(|a| a == "--icon-guard") {
        return Ok(args
            .get(2)
            .and_then(|p| p.parse().ok())
            .map_or(2, |pid| shell::guard_wait(pid)));
    }
    let long = args.get(1).is_some_and(|s| s == "--soak-test");
    let stress = long || args.get(1).is_some_and(|s| s == "--stress-test");
    let benchmark = args.get(1).is_some_and(|s| s == "--benchmark");
    let exercise = args.get(1).is_some_and(|s| s == "--exercise");
    let smoke = stress || benchmark || exercise || args.get(1).is_some_and(|s| s == "--smoke-test");
    if !smoke {
        let other = FindWindowW(wide(MCLASS).as_ptr(), title().as_ptr());
        #[cfg(feature = "pro")]
        if args.len() > 1 {
            return pro::command(other, &args);
        }
        if !other.is_null() {
            post(other, PANEL, 0, 0);
            return Ok(0);
        }
    }
    SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    windows::Win32::System::Ole::OleInitialize(None).map_err(|e| e.to_string())?;
    let path = home().join("settings.json");
    let mut s = if !smoke && path.exists() {
        load(&path).map_err(|e| format!("配置读取失败，原文件已保留\n{e}"))?
    } else {
        Settings::default()
    };
    if !tools::instance_name().is_empty() {
        s.hide_icons = false;
        if !path.exists() {
            s.hotkeys = false
        }
    }
    let setup =
        !smoke && (!s.setup_done || s.layout.frames.iter().all(|f| f.generated || f.hidden));
    if setup {
        s.setup_done = true;
    }
    if smoke {
        s.organize = true
    }
    language::init(s.english, smoke);
    ui::theme(s.interface_mode);
    let topology = shell::topology();
    let last = s.last_display.clone();
    if !last.is_empty() && last != topology {
        shell::switch(&mut s, &last, &topology)
    }
    s.last_display = topology.clone();
    for cls in [MCLASS, FCLASS, ECLASS] {
        let name = wide(cls);
        let wc = WNDCLASSW {
            hInstance: instance(),
            lpszClassName: name.as_ptr(),
            lpfnWndProc: Some(proc),
            style: CS_DBLCLKS | CS_HREDRAW | CS_VREDRAW,
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            hbrBackground: if cls == ECLASS {
                (COLOR_WINDOW + 1) as _
            } else {
                null_mut()
            },
            ..std::mem::zeroed()
        };
        if RegisterClassW(&wc) == 0 {
            return Err(std::io::Error::last_os_error().to_string());
        }
    }
    let hub = CreateWindowExW(
        WS_EX_TOOLWINDOW,
        wide(MCLASS).as_ptr(),
        if smoke {
            wide("RustFrames QA")
        } else {
            title()
        }
        .as_ptr(),
        WS_POPUP,
        0,
        0,
        0,
        0,
        null_mut(),
        null_mut(),
        instance(),
        null(),
    );
    if hub.is_null() {
        return Err("控制窗口创建失败".into());
    }
    let (tx, requests) = mpsc::channel::<(usize, Settings)>();
    let (answers, rx) = mpsc::channel();
    let id = hub as usize;
    std::thread::spawn(move || {
        CoInitializeEx(null(), COINIT_APARTMENTTHREADED as _);
        let mut cache = Cache::new();
        let mut auto = moves::Auto::default();
        while let Ok(mut job) = requests.recv() {
            while let Ok(newer) = requests.try_recv() {
                job = newer
            }
            let items = scan(&job.1, &mut cache);
            let (proposed, pending) = known(16)
                .map(|p| auto.observe(&p, &job.1, &items, now()))
                .unwrap_or_default();
            if answers.send((job.0, items, proposed, pending)).is_err() {
                break;
            }
            post(id as _, READY, 0, 0)
        }
        CoUninitialize()
    });
    let mut a = App {
        copied: None,
        stress: exercise::Stress {
            long,
            since: stress.then(std::time::Instant::now),
            ..Default::default()
        },
        step: 0,
        exercise,
        topology,
        guides: [null_mut(); 2],
        draft: Draft::default(),
        page: 0,
        pages: 1,
        hub,
        s,
        g: Graphics::new().map_err(|e| e.to_string())?,
        items: vec![],
        views: vec![],
        undo: vec![],
        generation: 0,
        watcher: None,
        tx,
        rx,
        editor: None,
        options: None,
        scanned: false,
        pending_moves: vec![],
        query: String::new(),
        dot: null_mut(),
        drawing: Default::default(),
        drag: None,
        hidden: false,
        idle_alpha: None,
        taskbar: RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()),
        accent: 0,
        smoke,
        painted: 0,
        failed: false,
        shutdown: false,
        #[cfg(feature = "pro")]
        pro: Default::default(),
    };
    if !smoke {
        tools::log(a.s.diagnostics, "startup", a.s.layout.frames.len(), 0);
        a.tray(NIM_ADD);
        a.save();
        if !a.s.hide_icons {
            let _ = shell::icons(false);
        }
        a.watch();
        a.request();
        a.register_keys();
        a.update_drawing();
        a.configure_idle();
        #[cfg(feature = "pro")]
        {
            a.pro.widgets.reload();
            SetTimer(hub, 22, 1000, None);
        }
    } else {
        a.s.layout.theme = if benchmark { 1 } else { 0 };
        let mut groups = DEFAULTS.to_vec();
        if stress || benchmark {
            groups.extend(["工具", "资料"]);
        }
        for group in groups {
            a.s.layout.ensure(group);
            if !stress && !benchmark && !exercise && group == "文件夹" {
                // Fixed system folders keep the preview independent of desktop data.
                if let Some(root) = known(0x24) {
                    for (title, name) in [
                        ("项目资料", "System32"),
                        ("设计稿", "Web"),
                        ("会议记录", "System"),
                        ("季度工作归档与交付", "Media"),
                    ] {
                        a.items.push(Item {
                            matched_rule: true,
                            title: title.into(),
                            group: group.into(),
                            path: root.join(name),
                            ..Default::default()
                        });
                    }
                    continue;
                }
            }
            for i in 0..if stress || benchmark { 20 } else { 1 } {
                a.items.push(Item {
                    matched_rule: true,
                    title: format!("示例 {i}"),
                    group: group.into(),
                    path: std::env::current_exe().unwrap(),
                    ..Default::default()
                });
            }
        }
        if stress {
            a.hidden = true;
            SetTimer(hub, 28, 30, None);
        } else if exercise {
            SetTimer(hub, 27, 800, None);
        } else if benchmark {
            SetTimer(hub, 24, 18000, None);
        } else {
            SetTimer(hub, 23, 1200, None);
        }
    }
    APP.with(|s| s.replace(Some(a)));
    let shell_hook = if smoke {
        null_mut()
    } else {
        SetWinEventHook(
            EVENT_SYSTEM_FOREGROUND,
            EVENT_SYSTEM_FOREGROUND,
            null_mut(),
            Some(foreground_event),
            0,
            0,
            WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
        )
    };
    post(hub, REBUILD, 0, 0);
    if setup {
        post(hub, PANEL, 0, 0);
    }
    let mut msg: MSG = std::mem::zeroed();
    while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
        if msg.message == WM_KEYDOWN && matches!(msg.wParam, 9 | 27) {
            let editor = APP.with(|a| {
                a.borrow()
                    .as_ref()
                    .and_then(|a| a.editor.as_ref().map(|e| e.hw))
            });
            if let Some(hw) = editor.filter(|hw| IsChild(*hw, msg.hwnd) != 0) {
                if msg.wParam == 27 {
                    post(hw, WM_CLOSE, 0, 0);
                    continue;
                }
                if IsDialogMessageW(hw, &msg) != 0 {
                    continue;
                }
            }
        }
        if options::keyboard(&msg) {
            continue;
        }
        if msg.message == WM_KEYDOWN && (msg.wParam == 27 || msg.wParam == 13) {
            let editor = APP.with(|c| {
                c.borrow()
                    .as_ref()
                    .and_then(|a| a.editor.as_ref().map(|e| (e.edit, e.kind)))
            });
            if let Some((edit, kind)) = editor {
                if edit == msg.hwnd
                    && (msg.wParam == 27
                        || !matches!(kind, 21 | 24 | 28 | 37 | 39 | 32 | 31)
                        || GetKeyState(VK_CONTROL as i32) < 0)
                {
                    post(hub, EDIT_DONE, (msg.wParam == 13) as _, 0);
                    continue;
                }
            }
        }
        TranslateMessage(&msg);
        DispatchMessageW(&msg);
    }
    if !shell_hook.is_null() {
        UnhookWinEvent(shell_hook);
    }
    APP.with(|s| s.replace(None));
    ui::shutdown();
    windows::Win32::System::Ole::OleUninitialize();
    Ok(msg.wParam as _)
}
fn main() {
    match unsafe { start() } {
        Ok(code) => std::process::exit(code),
        Err(e) => {
            if std::env::args().len() == 1 {
                message(&e)
            }
            std::process::exit(1)
        }
    }
}
mod evidence;
mod moves;
