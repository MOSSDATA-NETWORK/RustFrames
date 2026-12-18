//! Native desktop drawing gesture. Look only for the configured chord on
//! the Explorer desktop. No global hooks or input injection.
use super::*;
#[derive(Default)]
pub struct Drawing {
    start: Option<POINT>,
    overlay: HWND,
    down: bool,
    pub pending: Option<[i32; 4]>,
}
fn bounds(a: POINT, b: POINT) -> [i32; 4] {
    [
        a.x.min(b.x),
        a.y.min(b.y),
        (a.x - b.x).abs(),
        (a.y - b.y).abs(),
    ]
}
unsafe fn desktop_at(p: POINT) -> bool {
    let root = GetAncestor(WindowFromPoint(p), GA_ROOT);
    if root.is_null() {
        return false;
    }
    let mut buf = [0; 64];
    GetClassNameW(root, buf.as_mut_ptr(), 64);
    matches!(decode(&buf).as_str(), "WorkerW" | "Progman")
}
impl App {
    pub unsafe fn update_drawing(&mut self) {
        if self.smoke {
            return;
        }
        if self.s.draw_frames {
            SetTimer(self.hub, 32, 100, None);
        } else {
            self.stop_drawing();
        }
    }
    pub unsafe fn stop_drawing(&mut self) {
        KillTimer(self.hub, 32);
        self.drawing.start = None;
        if !self.drawing.overlay.is_null() {
            DestroyWindow(self.drawing.overlay);
            self.drawing.overlay = null_mut();
        }
    }
    pub unsafe fn drawing_tick(&mut self) {
        let chord =
            GetAsyncKeyState(VK_CONTROL as i32) < 0 && GetAsyncKeyState(VK_SHIFT as i32) < 0;
        let down = GetAsyncKeyState(VK_LBUTTON as i32) < 0;
        let press = down && !self.drawing.down;
        self.drawing.down = down;
        if self.smoke
            || !self.s.draw_frames
            || self.hidden
            || self.editor.is_some()
            || self.drag.is_some()
            || (!chord && down)
            || GetAsyncKeyState(VK_ESCAPE as i32) < 0
        {
            if self.drawing.start.is_some() {
                self.stop_drawing();
                self.update_drawing();
            }
            return;
        }
        if self.drawing.start.is_none() {
            if !chord || !press {
                return;
            }
            let p = pointer();
            if !desktop_at(p) {
                return;
            }
            self.drawing.start = Some(p);
            self.drawing.overlay = shell::guide_window();
            SetLayeredWindowAttributes(self.drawing.overlay, 0, 75, LWA_ALPHA);
            SetTimer(self.hub, 32, 16, None);
        }
        let Some(start) = self.drawing.start else {
            return;
        };
        let p = pointer();
        let [x, y, w, h] = bounds(start, p);
        if down {
            SetWindowPos(
                self.drawing.overlay,
                HWND_TOP,
                x,
                y,
                w,
                h,
                SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
            return;
        }
        self.stop_drawing();
        self.update_drawing();
        if w < 80 || h < 55 || !desktop_at(p) {
            return;
        }
        let menu = CreatePopupMenu();
        actions::add(menu, 20, "新建数据分区…", false);
        if cfg!(feature = "pro") {
            actions::add(menu, 24, "新建便签…", false);
        }
        SetForegroundWindow(self.hub);
        let id = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_RIGHTBUTTON,
            p.x,
            p.y,
            0,
            self.hub,
            null(),
        );
        DestroyMenu(menu);
        if matches!(id, 20 | 24) {
            self.drawing.pending = Some([x, y, w.max(246), h.max(128)]);
            self.edit(id as _, usize::MAX, None);
        }
    }
}
#[test]
fn backwards_on_secondary_display() {
    assert_eq!(
        bounds(POINT { x: 0, y: 450 }, POINT { x: -310, y: 10 }),
        [-310, 10, 310, 440]
    );
}
