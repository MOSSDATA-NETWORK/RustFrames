use crate::{classify::Item, model::*, wide};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
};
use windows::{
    core::{w, Result},
    Win32::{
        Foundation::*,
        Graphics::{
            Direct2D::{Common::*, *},
            DirectWrite::*,
            Imaging::*,
        },
        System::Com::*,
        UI::WindowsAndMessaging::HICON,
    },
};
use windows_sys::Win32::UI::{Shell::*, WindowsAndMessaging::DestroyIcon};

pub struct Graphics {
    pub wall: Option<Vec<u8>>,
    d2: ID2D1Factory,
    dw: IDWriteFactory,
    wic: IWICImagingFactory,
}
impl Graphics {
    pub unsafe fn new() -> Result<Self> {
        Ok(Self {
            wall: None,
            d2: D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?,
            dw: DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?,
            wic: CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?,
        })
    }
    pub unsafe fn surface(
        &self,
        hwnd: windows_sys::Win32::Foundation::HWND,
        width: u32,
        height: u32,
    ) -> Result<Canvas> {
        let t = self.d2.CreateHwndRenderTarget(
            &D2D1_RENDER_TARGET_PROPERTIES {
                r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
                dpiX: 96.,
                dpiY: 96.,
                ..Default::default()
            },
            &D2D1_HWND_RENDER_TARGET_PROPERTIES {
                hwnd: HWND(hwnd),
                pixelSize: D2D_SIZE_U { width, height },
                ..Default::default()
            },
        )?;
        let b = t.CreateSolidColorBrush(&color(0, 1.), None)?;
        Ok(Canvas {
            glass_bitmap: None,
            #[cfg(feature = "pro")]
            note: None,
            t,
            b,
            icons: HashMap::new(),
            fonts: HashMap::new(),
        })
    }
}
pub struct Canvas {
    glass_bitmap: Option<([i32; 4], ID2D1Bitmap)>,
    #[cfg(feature = "pro")]
    pub note: Option<crate::markdown::Note>,
    t: ID2D1HwndRenderTarget,
    b: ID2D1SolidColorBrush,
    icons: HashMap<PathBuf, ID2D1Bitmap>,
    fonts: HashMap<(i32, bool), IDWriteTextFormat>,
}
fn color(rgb: u32, a: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F {
        r: ((rgb >> 16) & 255) as f32 / 255.,
        g: ((rgb >> 8) & 255) as f32 / 255.,
        b: (rgb & 255) as f32 / 255.,
        a,
    }
}
fn rect(x: i32, y: i32, w: i32, h: i32) -> D2D_RECT_F {
    D2D_RECT_F {
        left: x as _,
        top: y as _,
        right: (x + w) as _,
        bottom: (y + h) as _,
    }
}
pub struct Grid {
    pub w: i32,
    pub h: i32,
    pub head: i32,
    pub cell: i32,
    pub row: i32,
    pub cols: usize,
    pub rows: usize,
    pub scale: f32,
}
impl Grid {
    pub fn new(w: i32, h: i32, scale: f32, l: &Layout) -> Self {
        let px = |n: i32| (n as f32 * scale).round() as i32;
        let head = px(40);
        let row = px(l.icon + l.gap + if l.captions { l.font + 14 } else { 6 });
        let cols = (w / px((l.icon + 2 * l.gap).max(82))).max(1);
        Self {
            w,
            h,
            head,
            cell: w / cols,
            row,
            cols: cols as usize,
            rows: ((h - head) / row).max(1) as usize,
            scale,
        }
    }
    pub fn px(&self, n: i32) -> i32 {
        (n as f32 * self.scale).round() as i32
    }
    pub fn hit(&self, x: i32, y: i32, start: usize) -> Option<usize> {
        if x < 0 || y < self.head || x >= self.w || y >= self.h {
            return None;
        }
        let (r, c) = (
            ((y - self.head) / self.row) as usize,
            (x / self.cell) as usize,
        );
        (r < self.rows && c < self.cols).then_some(start + r * self.cols + c)
    }
}
unsafe fn icon(g: &Graphics, t: &ID2D1HwndRenderTarget, path: &Path) -> Option<ID2D1Bitmap> {
    let mut info: SHFILEINFOW = std::mem::zeroed();
    let name = wide(path);
    if SHGetFileInfoW(
        name.as_ptr(),
        0,
        &mut info,
        std::mem::size_of_val(&info) as _,
        SHGFI_ICON | SHGFI_LARGEICON,
    ) == 0
    {
        return None;
    }
    let src = g.wic.CreateBitmapFromHICON(HICON(info.hIcon));
    DestroyIcon(info.hIcon);
    let conv = g.wic.CreateFormatConverter().ok()?;
    conv.Initialize(
        &src.ok()?,
        &GUID_WICPixelFormat32bppPBGRA,
        WICBitmapDitherTypeNone,
        None,
        0.,
        WICBitmapPaletteTypeCustom,
    )
    .ok()?;
    t.CreateBitmapFromWicBitmap(&conv, None).ok()
}
impl Canvas {
    unsafe fn text(
        &mut self,
        g: &Graphics,
        text: &str,
        r: D2D_RECT_F,
        size: i32,
        center: bool,
        c: u32,
    ) -> Result<()> {
        if let std::collections::hash_map::Entry::Vacant(e) = self.fonts.entry((size, center)) {
            let f = g.dw.CreateTextFormat(
                w!("Microsoft YaHei UI"),
                None,
                if center {
                    DWRITE_FONT_WEIGHT_NORMAL
                } else {
                    DWRITE_FONT_WEIGHT_SEMI_BOLD
                },
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                size as _,
                w!("zh-CN"),
            )?;
            f.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
            f.SetWordWrapping(if text.contains('\n') {
                DWRITE_WORD_WRAPPING_WRAP
            } else {
                DWRITE_WORD_WRAPPING_NO_WRAP
            })?;
            if center {
                f.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER)?
            }
            e.insert(f);
        }
        self.b.SetColor(&color(c, 1.));
        self.t.DrawText(
            &text.encode_utf16().collect::<Vec<_>>(),
            &self.fonts[&(size, center)],
            &r,
            &self.b,
            D2D1_DRAW_TEXT_OPTIONS_CLIP,
            DWRITE_MEASURING_MODE_NATURAL,
        );
        Ok(())
    }
    unsafe fn badge(&self, group: &str, x: f32, y: f32, d: f32, c: u32) {
        self.b.SetColor(&color(c, 1.0));
        let point = |a: f32, b: f32| D2D_POINT_2F {
            x: x + a * d,
            y: y + b * d,
        };
        let line = |a, b, e, f| {
            self.t
                .DrawLine(point(a, b), point(e, f), &self.b, d * 0.082, None)
        };
        let box_line = |l: f32, t: f32, r: f32, b: f32, radius: f32| {
            self.t.DrawRoundedRectangle(
                &D2D1_ROUNDED_RECT {
                    rect: D2D_RECT_F {
                        left: x + d * l,
                        top: y + d * t,
                        right: x + r * d,
                        bottom: y + b * d,
                    },
                    radiusX: d * radius,
                    radiusY: d * radius,
                },
                &self.b,
                d * 0.08,
                None,
            )
        };
        if group.contains("游戏") {
            box_line(0.03, 0.18, 0.97, 0.82, 0.26);
            line(0.20, 0.5, 0.44, 0.5);
            line(0.32, 0.38, 0.32, 0.62);
            for (a, b) in [(0.65, 0.55), (0.79, 0.41)] {
                self.t.FillEllipse(
                    &D2D1_ELLIPSE {
                        point: point(a, b),
                        radiusX: d * 0.063,
                        radiusY: d * 0.063,
                    },
                    &self.b,
                )
            }
        } else if group.contains("办公") {
            box_line(0.3, 0.08, 0.7, 0.26, 0.065);
            box_line(0.04, 0.26, 0.96, 0.9, 0.09);
            line(0.04, 0.52, 0.96, 0.52);
            line(0.5, 0.5, 0.5, 0.68)
        } else if group.contains("文件夹") || group.contains("映射") {
            box_line(0.05, 0.27, 0.95, 0.89, 0.1);
            line(0.06, 0.29, 0.06, 0.13);
            line(0.03, 0.13, 0.37, 0.13);
            line(0.34, 0.12, 0.53, 0.29)
        } else {
            for row in [0., 0.52] {
                for col in [0., 0.52] {
                    box_line(col + 0.05, row + 0.05, col + 0.43, row + 0.43, 0.065)
                }
            }
        }
    }
    unsafe fn pill(&self, r: D2D_RECT_F, radius: i32, c: u32, a: f32) {
        self.b.SetColor(&color(c, a));
        self.t.FillRoundedRectangle(
            &D2D1_ROUNDED_RECT {
                rect: r,
                radiusX: radius as _,
                radiusY: radius as _,
            },
            &self.b,
        )
    }
    pub fn has_icons(&self) -> bool {
        !self.icons.is_empty()
    }
    pub unsafe fn paint(
        &mut self,
        g: &Graphics,
        l: &Layout,
        f: &Frame,
        grid: &Grid,
        items: &[&Item],
        start: usize,
        hover: Option<usize>,
        body: &str,
        accent: u32,
    ) -> Result<()> {
        let (w, h, b) = (grid.w, grid.h, grid.head);
        if w <= 0 || h <= 0 {
            return Ok(());
        }
        let px = |n| grid.px(n);
        let t = f.theme.unwrap_or(l.theme);
        let (bg, mut fg, mut hi) = match t {
            0 => (0xeef4fd, 0x16253e, 0x135dcc),
            2 => (0x284568, 0xffffff, 0x95ecff),
            3 => (0x192338, 0xffffff, 0x75e6c6),
            4 => (0x101b2b, 0xf4ffff, 0x42d5fc),
            _ => (0x1a3047, 0xf4f8ff, 0xbddcff),
        };
        let bg = f.tint.unwrap_or(if l.wallpaper && accent != 0 {
            accent
        } else {
            bg
        });
        if f.tint.is_some() || l.wallpaper && accent != 0 {
            let bright =
                (((bg >> 16) & 255) * 299 + ((bg >> 8) & 255) * 587 + (bg & 255) * 114) > 148000;
            fg = if bright { 0x0e2137 } else { 0xf8fbff };
            hi = if bright { 0x164666 } else { 0xcef5ff }
        }
        let current = self.t.GetPixelSize();
        if current.width != w as u32 || current.height != h as u32 {
            self.t.Resize(&D2D_SIZE_U {
                width: w as _,
                height: h as _,
            })?
        }
        self.t.BeginDraw();
        self.t.Clear(Some(&color(bg, 1.)));
        let out = (|| -> Result<()> {
            if w <= px(60) && h <= b + 1 {
                self.badge(
                    f.group(),
                    (w - px(20)) as f32 / 2.,
                    (b - px(20)) as f32 / 2.,
                    px(20) as f32,
                    hi,
                );
                return Ok(());
            }
            if t == 2 {
                if let Some((_, image)) = &self.glass_bitmap {
                    self.t.DrawBitmap(
                        image,
                        Some(&rect(0, 0, w, h)),
                        0.74,
                        D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                        None,
                    )
                }
                for y in 0..h.min(100) {
                    self.pill(rect(0, y, w, 1), 0, 0xd1f4ff, 0.26 * (1. - y as f32 / 100.))
                }
                for i in 1..4 {
                    self.b.SetColor(&color(0xeeffff, 0.65 / i as f32));
                    self.t.DrawRoundedRectangle(
                        &D2D1_ROUNDED_RECT {
                            rect: rect(i, i, w - i * 2, h - i * 2),
                            radiusX: px(l.radius) as _,
                            radiusY: px(l.radius) as _,
                        },
                        &self.b,
                        1.,
                        None,
                    )
                }
            }
            if t == 0 || t == 3 {
                self.pill(rect(10, b - 2, w - 20, 1), 0, hi, 0.25)
            }
            self.badge(
                f.group(),
                px(13) as _,
                (b - px(19)) as f32 / 2.,
                px(19) as _,
                hi,
            );
            let label = if f.ordinary() || f.portal.is_some() {
                format!("{}   ·   {}", f.group(), items.len())
            } else {
                f.title.clone()
            };
            self.text(
                g,
                &label,
                rect(px(42), 0, w - 3 * b - px(42), b),
                px(15),
                false,
                fg,
            )?;
            for (k, s) in [
                (1, "•••"),
                (2, if h <= b + 1 { "＋" } else { "−" }),
                (
                    3,
                    if f.note.is_some() {
                        "✎"
                    } else if f.portal.is_some() {
                        "↗"
                    } else if f.meter || f.widget.is_some() {
                        "⚙"
                    } else if f.tabs.is_empty() {
                        "＋"
                    } else {
                        "⇄"
                    },
                ),
            ] {
                self.text(g, s, rect(w - b * k, 0, b, b), px(16), true, hi)?
            }
            if h <= b + 1 {
                return Ok(());
            }
            #[cfg(feature = "pro")]
            if let Some(src) = &f.note {
                let note = crate::markdown::Note::create(
                    &g.dw,
                    src,
                    px(l.font + 1) as _,
                    (w - px(28)) as _,
                )?;
                let clip = rect(px(14), b, w - px(28), h - b - px(6));
                self.t
                    .PushAxisAlignedClip(&clip, D2D1_ANTIALIAS_MODE_ALIASED);
                self.b.SetColor(&color(fg, 1.));
                self.t.DrawTextLayout(
                    D2D_POINT_2F {
                        x: clip.left,
                        y: clip.top - start as f32,
                    },
                    &note.text,
                    &self.b,
                    D2D1_DRAW_TEXT_OPTIONS_NONE,
                );
                self.t.PopAxisAlignedClip();
                self.note = Some(note);
                return Ok(());
            }
            if !body.is_empty() {
                self.text(
                    g,
                    body,
                    rect(px(14), b, w - px(28), h - b - px(6)),
                    px(l.font + 1),
                    false,
                    fg,
                )?;
                return Ok(());
            }
            if items.is_empty() {
                self.text(
                    g,
                    "拖入文件或右键设置",
                    rect(0, b, w, h - b),
                    px(13),
                    true,
                    hi,
                )?;
            }
            if self.icons.len() > 192 {
                self.icons.clear()
            }
            for (n, it) in items
                .iter()
                .skip(start)
                .take(grid.cols * grid.rows)
                .enumerate()
            {
                let x = (n % grid.cols) as i32 * grid.cell;
                let y = b + (n / grid.cols) as i32 * grid.row;
                if hover == Some(n + start) || t == 3 || l.tile {
                    self.pill(
                        rect(x + 4, y + 2, grid.cell - 8, grid.row - 4),
                        px(9),
                        hi,
                        if hover == Some(n + start) { 0.22 } else { 0.07 },
                    )
                }
                if !self.icons.contains_key(&it.path) {
                    if let Some(img) = icon(g, &self.t, &it.path) {
                        self.icons.insert(it.path.clone(), img);
                    }
                }
                let d = px(l.icon
                    + if hover == Some(n + start) && !l.quiet {
                        3
                    } else {
                        0
                    });
                let r = rect(x + (grid.cell - d) / 2, y + px(l.gap / 2 + 2), d, d);
                if let Some(img) = self.icons.get(&it.path) {
                    self.t.DrawBitmap(
                        img,
                        Some(&r),
                        1.,
                        D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                        None,
                    )
                } else {
                    self.pill(r, px(8), hi, 0.45);
                }
                if l.captions {
                    self.text(
                        g,
                        &it.title,
                        rect(x + 2, r.bottom as i32 + 2, grid.cell - 4, px(l.font + 10)),
                        px(l.font),
                        true,
                        fg,
                    )?;
                }
            }
            if items.len() > grid.cols * grid.rows {
                let len = items.len().div_ceil(grid.cols);
                let pos = start / grid.cols;
                self.pill(
                    rect(
                        w - 5,
                        b + (h - b) * pos as i32 / len as i32,
                        3,
                        ((h - b) * grid.rows as i32 / len as i32).max(6),
                    ),
                    2,
                    hi,
                    0.8,
                )
            }
            Ok(())
        })();
        self.t.EndDraw(None, None)?;
        out
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn grid_hits() {
        let g = Grid::new(405, 240, 1., &Layout::default());
        assert_eq!(g.hit(5, 5, 0), None);
        assert_eq!(g.hit(5, 45, 8), Some(8));
        assert_eq!(g.hit(405, 80, 0), None);
    }
}

#[cfg(feature = "pro")]
impl Graphics {
    pub unsafe fn accent(&self, p: &Path) -> Result<u32> {
        let src = self
            .wic
            .CreateDecoderFromFilename(
                windows::core::PCWSTR(wide(p).as_ptr()),
                None,
                GENERIC_READ,
                WICDecodeMetadataCacheOnDemand,
            )?
            .GetFrame(0)?;
        let small = self.wic.CreateBitmapScaler()?;
        small.Initialize(&src, 1, 1, WICBitmapInterpolationModeFant)?;
        let conv = self.wic.CreateFormatConverter()?;
        conv.Initialize(
            &small,
            &GUID_WICPixelFormat32bppBGRA,
            WICBitmapDitherTypeNone,
            None,
            0.,
            WICBitmapPaletteTypeCustom,
        )?;
        let mut b = [0u8; 4];
        conv.CopyPixels(std::ptr::null(), 4, &mut b)?;
        Ok(((b[2] as u32 / 2) << 16) | ((b[1] as u32 / 2) << 8) | (b[0] as u32 / 2))
    }
}

const TEX: u32 = 512;
impl Graphics {
    pub unsafe fn load_wall(&mut self, l: &Layout, isolated: bool) {
        if l.quiet || l.blur == 0 || !l.frames.iter().any(|f| f.theme.unwrap_or(l.theme) == 2) {
            self.wall = None;
            return;
        }
        if self.wall.is_some() {
            return;
        }
        if isolated {
            self.wall = Some(
                (0..TEX * TEX)
                    .flat_map(|n| [(n % TEX / 2) as u8, 112, 45, 255])
                    .collect(),
            );
            return;
        }
        use windows_sys::Win32::UI::WindowsAndMessaging::*;
        let mut path = [0u16; 1024];
        SystemParametersInfoW(SPI_GETDESKWALLPAPER, 1024, path.as_mut_ptr() as _, 0);
        if !crate::evidence::local_path(Path::new(&crate::decode(&path))) {
            return;
        }
        self.wall = (|| -> Result<Vec<u8>> {
            let frame = self
                .wic
                .CreateDecoderFromFilename(
                    windows::core::PCWSTR(path.as_ptr()),
                    None,
                    GENERIC_READ,
                    WICDecodeMetadataCacheOnDemand,
                )?
                .GetFrame(0)?;
            let scaler = self.wic.CreateBitmapScaler()?;
            scaler.Initialize(&frame, TEX, TEX, WICBitmapInterpolationModeFant)?;
            let converter = self.wic.CreateFormatConverter()?;
            converter.Initialize(
                &scaler,
                &GUID_WICPixelFormat32bppBGRA,
                WICBitmapDitherTypeNone,
                None,
                0.,
                WICBitmapPaletteTypeCustom,
            )?;
            let mut data = vec![0; (TEX * TEX * 4) as usize];
            converter.CopyPixels(std::ptr::null(), 4 * TEX, &mut data)?;
            Ok(data)
        })()
        .ok();
    }
}
impl Canvas {
    pub unsafe fn glass(
        &mut self,
        g: &Graphics,
        hwnd: windows_sys::Win32::Foundation::HWND,
        strength: u8,
    ) {
        let Some(src) = &g.wall else {
            self.glass_bitmap = None;
            return;
        };
        let r = crate::rect_of(hwnd);
        let screen = crate::desktop::work(&r);
        let w = r.right - r.left;
        let h = r.bottom - r.top;
        let key = [r.left, r.top, w, h];
        if self.glass_bitmap.as_ref().is_some_and(|(k, _)| key == *k) || w <= 0 || h <= 0 {
            return;
        }
        let (nx, ny) = (w.min(420), h.min(256));
        let mut data = Vec::with_capacity((nx * ny * 4) as usize);
        let warp = |pos: i32, total: i32, extent: i32| {
            let f = (pos as f32 + 0.5) / total as f32;
            let edge = (f * 2. - 1.).powi(9);
            f * extent as f32 + edge * strength as f32 * 1.6
        };
        let sample = |p: f32, total: i32| {
            ((p / total.max(1) as f32 * TEX as f32) as i32).clamp(0, TEX as i32 - 1) as usize
        };
        for j in 0..ny {
            let y = sample(
                (r.top - screen.top) as f32 + warp(j, ny, h),
                screen.bottom - screen.top,
            );
            for i in 0..nx {
                let x = sample(
                    (r.left - screen.left) as f32 + warp(i, nx, w),
                    screen.right - screen.left,
                );
                let k = (y * TEX as usize + x) * 4;
                data.extend_from_slice(&src[k..k + 4])
            }
        }
        let props = D2D1_BITMAP_PROPERTIES {
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_IGNORE,
            },
            dpiX: 96.,
            dpiY: 96.,
        };
        self.glass_bitmap = self
            .t
            .CreateBitmap(
                D2D_SIZE_U {
                    width: nx as _,
                    height: ny as _,
                },
                Some(data.as_ptr() as _),
                nx as u32 * 4,
                &props,
            )
            .ok()
            .map(|b| (key, b))
    }
}
