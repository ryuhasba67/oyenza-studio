//! The Dock (fork): a borderless layered window at the bottom of the screen
//! with the apps pinned to the Windows taskbar, drawn by a renderer of its
//! own (`Gfx`, the software one: it draws only when something changes, like
//! the Settings window). The pointer lifts an icon and names it; a click
//! opens it. Phase one of bringing PixelPerch's dock to the island's app.

use crate::gfx::{Gfx, Image, ImageData, TextStyle, Weight};
use poni_core::geom::{Color, Rect};
use windows::core::{w, Result, PCWSTR};
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Storage::FileSystem::FILE_FLAGS_AND_ATTRIBUTES;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Shell::{SHGetFileInfoW, SHFILEINFOW, SHGFI_ICON, SHGFI_LARGEICON};
use windows::Win32::UI::WindowsAndMessaging::*;

pub const CLASS: PCWSTR = w!("Studio.Dock");

/// DIPs: one icon tile, the gap between tiles, the card's padding, the room
/// above the card for the name of the icon under the pointer, and the room
/// below it.
const TILE: f32 = 48.0;
const GAP: f32 = 10.0;
const PAD: f32 = 14.0;
const LABEL_ZONE: f32 = 40.0;
const BOTTOM: f32 = 10.0;
const CARD_H: f32 = TILE + 2.0 * PAD;

struct Item {
    name: String,
    /// The pinned shortcut, which Explorer opens.
    path: String,
    icon: Option<Image>,
}

pub struct DockWindow {
    pub hwnd: HWND,
    gfx: Gfx,
    items: Vec<Item>,
    dpi: u32,
    at: (i32, i32),
    size: (f32, f32),
    pub hover: Option<usize>,
    pub tracking: bool,
}

impl Drop for DockWindow {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyWindow(self.hwnd);
        }
    }
}

pub fn register(wndproc: crate::window::WndProc) -> Result<()> {
    unsafe {
        let hinst = GetModuleHandleW(None)?;
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(wndproc),
            hInstance: hinst.into(),
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            lpszClassName: CLASS,
            ..Default::default()
        };
        if RegisterClassExW(&wc) == 0 {
            return Err(windows::core::Error::from_win32());
        }
    }
    Ok(())
}

/// The shortcuts the person pinned to the Windows taskbar, by name.
fn pinned() -> Vec<(String, String)> {
    let Some(base) = std::env::var_os("APPDATA") else { return Vec::new() };
    let dir = std::path::Path::new(&base).join("Microsoft").join("Internet Explorer").join("Quick Launch").join("User Pinned").join("TaskBar");
    let mut found: Vec<(String, String)> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("lnk")))
        .filter_map(|p| Some((p.file_stem()?.to_string_lossy().into_owned(), p.to_string_lossy().into_owned())))
        .collect();
    found.sort_by_key(|(name, _)| name.to_lowercase());
    found
}

/// A file's icon as an image (premultiplied BGRA), or `None`.
fn icon_of(path: &str) -> Option<Image> {
    let wide: Vec<u16> = path.encode_utf16().chain([0]).collect();
    // SAFETY: Plain shell and GDI calls on handles that are released below.
    unsafe {
        let mut info = SHFILEINFOW::default();
        let ok = SHGetFileInfoW(PCWSTR(wide.as_ptr()), FILE_FLAGS_AND_ATTRIBUTES(0), Some(&mut info), std::mem::size_of::<SHFILEINFOW>() as u32, SHGFI_ICON | SHGFI_LARGEICON);
        if ok == 0 || info.hIcon.is_invalid() {
            return None;
        }
        let mut icon = ICONINFO::default();
        let got = GetIconInfo(info.hIcon, &mut icon);
        let image = got.ok().and_then(|_| {
            let mut bmp = BITMAP::default();
            GetObjectW(icon.hbmColor, std::mem::size_of::<BITMAP>() as i32, Some(&mut bmp as *mut _ as *mut core::ffi::c_void));
            let (w, h) = (bmp.bmWidth, bmp.bmHeight);
            if w <= 0 || h <= 0 {
                return None;
            }
            let mut bi = BITMAPINFO::default();
            bi.bmiHeader = BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            };
            let mut px = vec![0u8; (w * h * 4) as usize];
            let dc = GetDC(None);
            let lines = GetDIBits(dc, icon.hbmColor, 0, h as u32, Some(px.as_mut_ptr().cast()), &mut bi, DIB_RGB_COLORS);
            ReleaseDC(None, dc);
            if lines == 0 {
                return None;
            }
            // Old icons carry no alpha: take them as opaque. Then premultiply.
            if px.chunks_exact(4).all(|p| p[3] == 0) {
                for p in px.chunks_exact_mut(4) {
                    p[3] = 255;
                }
            }
            for p in px.chunks_exact_mut(4) {
                let a = p[3] as u32;
                p[0] = (p[0] as u32 * a / 255) as u8;
                p[1] = (p[1] as u32 * a / 255) as u8;
                p[2] = (p[2] as u32 * a / 255) as u8;
            }
            Some(ImageData::new(w as u32, h as u32, px))
        });
        let _ = DeleteObject(icon.hbmColor);
        let _ = DeleteObject(icon.hbmMask);
        let _ = DestroyIcon(info.hIcon);
        image
    }
}

impl DockWindow {
    /// Make the window at the bottom centre of `work` (pixels) at `dpi`.
    /// `None` when there is nothing pinned to show.
    pub fn new(work: RECT, dpi: u32) -> Result<Option<Self>> {
        let items: Vec<Item> = pinned().into_iter().map(|(name, path)| Item { icon: icon_of(&path), name, path }).collect();
        if items.is_empty() {
            return Ok(None);
        }
        let scale = dpi as f32 / 96.0;
        let card_w = items.len() as f32 * TILE + (items.len() as f32 - 1.0) * GAP + 2.0 * PAD;
        let size = (card_w + 2.0 * 24.0, LABEL_ZONE + CARD_H + BOTTOM);
        let (w, h) = ((size.0 * scale).ceil() as i32, (size.1 * scale).ceil() as i32);
        let x = work.left + ((work.right - work.left) - w) / 2;
        let y = work.bottom - h;
        let hwnd = unsafe {
            CreateWindowExW(WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, CLASS, w!("Oyenza Studio Dock"), WS_POPUP, x, y, w, h, None, None, GetModuleHandleW(None)?, None)?
        };
        let gfx = match Gfx::new(dpi as f32, hwnd) {
            Ok(g) => g.software_only(),
            Err(e) => {
                unsafe {
                    let _ = DestroyWindow(hwnd);
                }
                return Err(e);
            }
        };
        Ok(Some(DockWindow { hwnd, gfx, items, dpi, at: (x, y), size, hover: None, tracking: false }))
    }

    fn scale(&self) -> f32 {
        self.dpi as f32 / 96.0
    }

    /// The card inside the window (DIPs).
    fn card(&self) -> Rect {
        Rect::new(24.0, LABEL_ZONE, self.size.0 - 48.0, CARD_H)
    }

    fn tile(&self, i: usize) -> Rect {
        let card = self.card();
        Rect::new(card.x + PAD + i as f32 * (TILE + GAP), card.y + PAD, TILE, TILE)
    }

    /// The icon under a pixel position, if any.
    pub fn item_at(&self, x: i32, y: i32) -> Option<usize> {
        let s = self.scale();
        let p = poni_core::geom::Point::new(x as f32 / s, y as f32 / s);
        let card = self.card();
        if p.y < card.y - 8.0 || p.y > card.bottom() {
            return None;
        }
        (0..self.items.len()).find(|&i| {
            let t = self.tile(i);
            p.x >= t.x - GAP / 2.0 && p.x <= t.right() + GAP / 2.0
        })
    }

    /// Open what is under the click.
    pub fn open(&self, i: usize) {
        if let Some(item) = self.items.get(i) {
            let _ = std::process::Command::new("explorer.exe").arg(&item.path).spawn();
        }
    }

    pub fn paint(&mut self) {
        let s = self.scale();
        let (w, h) = ((self.size.0 * s).ceil() as i32, (self.size.1 * s).ceil() as i32);
        if self.gfx.set_surface(w, h).is_err() {
            return;
        }
        self.gfx.set_look(poni_core::look::glass(false));
        let full = RECT { left: 0, top: 0, right: w, bottom: h };
        let card = self.card();
        let hover = self.hover;
        let tiles: Vec<Rect> = (0..self.items.len()).map(|i| self.tile(i)).collect();
        if let Ok(mut c) = self.gfx.begin(full) {
            c.fill_rrect(card, 24.0, Color::rgba(0.08, 0.08, 0.10, 0.80));
            c.stroke_rrect(card, 24.0, Color::white(0.12), 1.0);
            for (i, item) in self.items.iter().enumerate() {
                // The icon under the pointer lifts and grows; its neighbours lean in.
                let near = hover.map_or(0, |h| h.abs_diff(i));
                let (grow, lift) = match near {
                    0 if hover.is_some() => (10.0, 12.0),
                    1 => (4.0, 4.0),
                    _ => (0.0, 0.0),
                };
                let t = tiles[i];
                let r = Rect::new(t.x - grow / 2.0, t.y - lift - grow / 2.0, t.w + grow, t.h + grow);
                match item.icon.as_ref() {
                    Some(img) => c.image(img, r, 0.0),
                    None => c.fill_rrect(r, 10.0, Color::white(0.15)),
                }
                if Some(i) == hover {
                    let style = TextStyle::footnote().weight(Weight::Semibold);
                    let label = Rect::new((t.center().x - 90.0).max(4.0), card.y - 34.0, 180.0, 22.0);
                    c.fill_rrect(Rect::new(t.center().x - 3.0 * item.name.len().min(30) as f32 - 12.0, label.y, 6.0 * item.name.len().min(30) as f32 + 24.0, 22.0), 11.0, Color::rgba(0.08, 0.08, 0.10, 0.92));
                    c.text(&item.name, label, &style.center());
                }
            }
        }
        let _ = self.gfx.end();
        let _ = self.gfx.present(self.at.0, self.at.1);
        unsafe {
            if !IsWindowVisible(self.hwnd).as_bool() {
                let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
            }
        }
    }
}
