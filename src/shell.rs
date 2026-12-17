use super::*;
use windows::{
    core::{Interface, VARIANT},
    Win32::{
        System::Com::{CoCreateInstance, IServiceProvider, CLSCTX_LOCAL_SERVER},
        UI::Shell::{
            IFolderView2, IShellBrowser, IShellWindows, SID_STopLevelBrowser, ShellWindows,
            FWF_NOICONS, SWC_DESKTOP, SWFO_NEEDDISPATCH,
        },
    },
};
pub unsafe fn desktop_view() -> windows::core::Result<IFolderView2> {
    let shell: IShellWindows = CoCreateInstance(&ShellWindows, None, CLSCTX_LOCAL_SERVER)?;
    let empty = VARIANT::default();
    let mut hwnd = 0;
    let provider: IServiceProvider = shell
        .FindWindowSW(
            &VARIANT::from(0i32),
            &empty,
            SWC_DESKTOP,
            &mut hwnd,
            SWFO_NEEDDISPATCH,
        )?
        .cast()?;
    let browser: IShellBrowser = provider.QueryService(&SID_STopLevelBrowser)?;
    browser.QueryActiveShellView()?.cast()
}
// Only undo an icon state change that belongs to this running instance.
pub unsafe fn icons(hide: bool) -> Result<(), String> {
    let marker = home().join("restore-icons");
    if !hide && !marker.exists() {
        return Ok(());
    }
    let view = desktop_view().map_err(|e| e.to_string())?;
    let mask = FWF_NOICONS.0 as u32;
    let state = view.GetCurrentFolderFlags().map_err(|e| e.to_string())? & mask != 0;
    if hide && (!state || marker.exists()) {
        guard()?;
    }
    if hide && !state {
        atomic(&marker, b"visible").map_err(|e| e.to_string())?
    }
    if hide != state {
        view.SetCurrentFolderFlags(mask, if hide { mask } else { 0 })
            .map_err(|e| e.to_string())?;
    }
    if !hide {
        let _ = fs::remove_file(marker);
    }
    Ok(())
}
pub unsafe fn anchor() -> HWND {
    let mut window = GetTopWindow(null_mut());
    while !window.is_null() {
        let mut buf = [0; 64];
        GetClassNameW(window, buf.as_mut_ptr(), 64);
        if matches!(decode(&buf).as_str(), "Progman" | "WorkerW")
            && !FindWindowExW(
                window,
                null_mut(),
                wide("SHELLDLL_DefView").as_ptr(),
                null(),
            )
            .is_null()
        {
            let above = GetWindow(window, GW_HWNDPREV);
            return if above.is_null() { HWND_TOP } else { above };
        }
        window = GetWindow(window, GW_HWNDNEXT);
    }
    HWND_BOTTOM
}
unsafe extern "system" fn collect(mon: HMONITOR, _: HDC, _: *mut RECT, l: isize) -> i32 {
    let mut info: MONITORINFOEXW = std::mem::zeroed();
    info.monitorInfo.cbSize = std::mem::size_of_val(&info) as _;
    if GetMonitorInfoW(mon, &mut info.monitorInfo) != 0 {
        let r = info.monitorInfo.rcWork;
        let mut dpi = 0;
        GetDpiForMonitor(mon, MDT_EFFECTIVE_DPI, &mut dpi, &mut 0);
        (*(l as *mut Vec<String>)).push(format!(
            "{}:{}:{}:{}:{}:{}",
            decode(&info.szDevice),
            r.left,
            r.top,
            r.right,
            r.bottom,
            dpi
        ))
    }
    1
}
pub unsafe fn topology() -> String {
    let mut data = Vec::<String>::new();
    EnumDisplayMonitors(
        null_mut(),
        null(),
        Some(collect),
        &mut data as *mut _ as isize,
    );
    data.sort();
    data.join(";")
}
pub fn switch(s: &mut Settings, from: &str, to: &str) {
    if from == to || to.is_empty() {
        return;
    }
    if !from.is_empty() {
        s.displays.insert(
            from.into(),
            s.layout
                .frames
                .iter()
                .map(|f| (f.title.clone(), f.pos))
                .collect(),
        );
    }
    if let Some(saved) = s.displays.get(to) {
        let mut used = vec![false; saved.len()];
        for f in &mut s.layout.frames {
            if let Some((idx, (_, p))) = saved
                .iter()
                .enumerate()
                .find(|(i, (t, _))| !used[*i] && *t == f.title)
            {
                f.pos = *p;
                used[idx] = true
            }
        }
    }
}
pub unsafe fn guide_window() -> HWND {
    let h = CreateWindowExW(
        WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_TRANSPARENT | WS_EX_LAYERED,
        wide("STATIC").as_ptr(),
        null(),
        WS_POPUP | 0x00000006,
        0,
        0,
        1,
        1,
        null_mut(),
        null_mut(),
        instance(),
        null(),
    );
    SetLayeredWindowAttributes(h, 0, 192, LWA_ALPHA);
    h
}
pub fn snap(mut r: RECT, others: &[RECT], gap: i32) -> (RECT, Option<i32>, Option<i32>) {
    let mut dx = gap + 1;
    let mut dy = gap + 1;
    let mut cx = None;
    let mut cy = None;
    for a in others {
        for (src, dest) in [
            (r.left, a.left),
            (r.right, a.right),
            (r.left, a.right + gap),
            (r.right, a.left - gap),
        ] {
            let d = dest - src;
            if d.abs() < dx.abs() {
                dx = d;
                cx = Some(dest)
            }
        }
        for (src, dest) in [
            (r.top, a.top),
            (r.bottom, a.bottom),
            (r.top, a.bottom + gap),
            (r.bottom, a.top - gap),
        ] {
            let d = dest - src;
            if d.abs() < dy.abs() {
                dy = d;
                cy = Some(dest)
            }
        }
    }
    if cx.is_some() {
        r.left += dx;
        r.right += dx
    }
    if cy.is_some() {
        r.top += dy;
        r.bottom += dy
    }
    (r, cx, cy)
}
impl App {
    pub unsafe fn move_guides(&mut self, h: HWND, r: &mut RECT) {
        let mut others = vec![desktop::work(r)];
        others.extend(
            self.views
                .iter()
                .filter(|v| v.hw != h)
                .map(|v| rect_of(v.hw)),
        );
        let (new, x, y) = snap(*r, &others, 8);
        *r = new;
        if !self.s.layout.guides {
            return;
        }
        let a = others[0];
        for (k, p) in [x, y].iter().enumerate() {
            if let Some(p) = p {
                if self.guides[k].is_null() {
                    self.guides[k] = guide_window()
                }
                let rect = if k == 0 {
                    [*p, a.top, 2, a.bottom - a.top]
                } else {
                    [a.left, *p, a.right - a.left, 2]
                };
                SetWindowPos(
                    self.guides[k],
                    HWND_TOP,
                    rect[0],
                    rect[1],
                    rect[2],
                    rect[3],
                    SWP_NOACTIVATE | SWP_SHOWWINDOW,
                );
            } else if !self.guides[k].is_null() {
                ShowWindow(self.guides[k], SW_HIDE);
            }
        }
    }
    pub unsafe fn clear_guides(&mut self) {
        for h in &mut self.guides {
            if !h.is_null() {
                DestroyWindow(*h);
                *h = null_mut()
            }
        }
    }
}
#[test]
fn restore() {
    let mut s = Settings::default();
    s.layout.frames[0].pos = Some([2010, 0, 350, 100]);
    switch(&mut s, "two", "one");
    s.layout.frames[0].pos = None;
    switch(&mut s, "one", "two");
    assert_eq!(s.layout.frames[0].pos, Some([2010, 0, 350, 100]));
    let r = RECT {
        left: 4,
        top: 6,
        right: 100,
        bottom: 100,
    };
    let a = RECT {
        left: 0,
        top: 0,
        right: 500,
        bottom: 500,
    };
    let (n, _, _) = snap(r, &[a], 8);
    assert_eq!((n.left, n.top), (0, 0));
}

// A separate, idle guard can restore the shell view even if the main process crashes.
pub fn guard() -> Result<(), String> {
    static PID: OnceLock<Mutex<Option<std::process::Child>>> = OnceLock::new();
    use std::sync::{Mutex, OnceLock};
    let mut child = PID
        .get_or_init(Default::default)
        .lock()
        .map_err(|_| "图标保护不可用")?;
    if let Some(c) = child.as_mut() {
        if matches!(c.try_wait(), Ok(None)) {
            return Ok(());
        }
    }
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let c = std::process::Command::new(exe)
        .arg("--icon-guard")
        .arg(std::process::id().to_string())
        .spawn()
        .map_err(|e| e.to_string())?;
    *child = Some(c);
    Ok(())
}
pub unsafe fn guard_wait(pid: u32) -> i32 {
    use windows_sys::Win32::System::Threading::*;
    let h = OpenProcess(PROCESS_SYNCHRONIZE, 0, pid);
    if h.is_null() {
        return 2;
    }
    let r = WaitForSingleObject(h, INFINITE);
    CloseHandle(h);
    if r != WAIT_OBJECT_0 {
        return 3;
    }
    if !home().join("restore-icons").exists() {
        return 0;
    }
    CoInitializeEx(null(), COINIT_APARTMENTTHREADED as _);
    for _ in 0..6 {
        if icons(false).is_ok() {
            CoUninitialize();
            return 0;
        }
        std::thread::sleep(std::time::Duration::from_millis(700));
    }
    CoUninitialize();
    4
}
