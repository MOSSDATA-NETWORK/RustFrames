use std::cell::RefCell;
use windows::{
    core::{w, Error, Result},
    Win32::{
        Foundation::*,
        Graphics::{Direct2D::Common::*, Direct2D::*, Gdi::*},
        System::LibraryLoader::GetModuleHandleW,
        UI::WindowsAndMessaging::*,
    },
};

// This first rendering probe owns one HWND on one UI thread.
thread_local! {
    static SURFACE: RefCell<Option<ID2D1HwndRenderTarget>> = const { RefCell::new(None) };
}

fn columns(width: u32) -> u32 {
    (width.saturating_sub(24) / 96).clamp(1, 12)
}

unsafe fn draw(hwnd: HWND) -> Result<()> {
    let mut rect = RECT::default();
    GetClientRect(hwnd, &mut rect)?;
    let width = rect.right as u32;
    let height = rect.bottom as u32;
    if width == 0 || height == 0 {
        return Ok(());
    }
    let size = D2D_SIZE_U { width, height };
    SURFACE.with(|slot| {
        let mut cache = slot.borrow_mut();
        if cache.is_none() {
            let factory: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            *cache = Some(factory.CreateHwndRenderTarget(
                &D2D1_RENDER_TARGET_PROPERTIES {
                    dpiX: 96.0,
                    dpiY: 96.0,
                    ..Default::default()
                },
                &D2D1_HWND_RENDER_TARGET_PROPERTIES {
                    hwnd,
                    pixelSize: size,
                    ..Default::default()
                },
            )?);
        }
        let target = cache.as_ref().unwrap();
        let current = target.GetPixelSize();
        if current.width != width || current.height != height {
            target.Resize(&size)?;
        }
        let brush = target.CreateSolidColorBrush(
            &D2D1_COLOR_F { r: 0.21, g: 0.39, b: 0.56, a: 1.0 }, None,
        )?;
        target.BeginDraw();
        target.Clear(Some(&D2D1_COLOR_F { r: 0.06, g: 0.12, b: 0.20, a: 1.0 }));
        let count = columns(width);
        for i in 0..12 {
            let x = 24.0 + (i % count) as f32 * 96.0;
            let y = 24.0 + (i / count) as f32 * 96.0;
            let tile = D2D1_ROUNDED_RECT {
                rect: D2D_RECT_F { left: x, top: y, right: x + 72.0, bottom: y + 72.0 },
                radiusX: 12.0,
                radiusY: 12.0,
            };
            target.FillRoundedRectangle(&tile, &brush);
        }
        target.EndDraw(None, None)
    })
}

unsafe extern "system" fn procedure(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let _ = BeginPaint(hwnd, &mut ps);
            let result = draw(hwnd);
            let _ = EndPaint(hwnd, &ps);
            if let Err(err) = result {
                SURFACE.with(|s| s.replace(None));
                eprintln!("Direct2D: {err}");
                if err.code() == D2DERR_RECREATE_TARGET {
                    let _ = InvalidateRect(hwnd, None, false);
                } else {
                    PostQuitMessage(1);
                }
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            SURFACE.with(|s| s.replace(None));
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

fn main() -> Result<()> {
    // All Win32 handles and Direct2D objects stay on this thread.
    unsafe {
        let instance: HINSTANCE = GetModuleHandleW(None)?.into();
        let class = w!("RustFramesProbe");
        let wc = WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW,
            hInstance: instance,
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            lpfnWndProc: Some(procedure),
            lpszClassName: class,
            ..Default::default()
        };
        if RegisterClassW(&wc) == 0 {
            return Err(Error::from_win32());
        }
        let title = if cfg!(feature = "pro") {
            w!("RustFrames Pro · Direct2D 渲染测试")
        } else {
            w!("RustFrames Lite · Direct2D 渲染测试")
        };
        let _window = CreateWindowExW(
            WS_EX_APPWINDOW, class, title, WS_OVERLAPPEDWINDOW | WS_VISIBLE,
            CW_USEDEFAULT, CW_USEDEFAULT, 456, 364, None, None, instance, None,
        )?;
        let mut msg = MSG::default();
        loop {
            match GetMessageW(&mut msg, None, 0, 0).0 {
                -1 => return Err(Error::from_win32()),
                0 => std::process::exit(msg.wParam.0 as i32),
                _ => {
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }
        }
    }
}

#[test]
fn columns_follow_available_width() {
    assert_eq!(columns(0), 1);
    assert_eq!(columns(407), 3);
    assert_eq!(columns(408), 4);
    assert_eq!(columns(4096), 12);
}
