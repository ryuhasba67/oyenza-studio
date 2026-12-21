//! Native live window thumbnails. The popup and every DWM subscription exist
//! only while the pointer is over an app or its preview.
use windows::core::{w, Result, PCWSTR};
use windows::Win32::Foundation::{BOOL, HWND, RECT};
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::{GetStockObject, BLACK_BRUSH, HBRUSH};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::*;

pub const CLASS: PCWSTR = w!("Studio.Dock.Preview");

pub fn register(wndproc: crate::window::WndProc) -> Result<()> {
    unsafe {
        let class = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(wndproc),
            hInstance: GetModuleHandleW(None)?.into(),
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            hbrBackground: HBRUSH(GetStockObject(BLACK_BRUSH).0),
            lpszClassName: CLASS,
            ..Default::default()
        };
        if RegisterClassExW(&class) == 0 {
            return Err(windows::core::Error::from_win32());
        }
    }
    Ok(())
}

struct Thumbnail {
    id: isize,
    source: HWND,
    bounds: RECT,
}
impl Drop for Thumbnail {
    fn drop(&mut self) {
        unsafe {
            let _ = DwmUnregisterThumbnail(self.id);
        }
    }
}

pub struct Preview {
    pub hwnd: HWND,
    pub bounds: RECT,
    thumbs: Vec<Thumbnail>,
    pub tracking: bool,
}

impl Drop for Preview {
    fn drop(&mut self) {
        self.thumbs.clear();
        unsafe {
            let _ = DestroyWindow(self.hwnd);
        }
    }
}

impl Preview {
    pub fn new(windows: &[HWND], anchor: RECT, work: RECT, edge: poni_core::settings::DockEdge, dpi: u32) -> Result<Option<Self>> {
        let valid: Vec<_> = windows
            .iter()
            .copied()
            .filter(|hwnd| unsafe { IsWindow(*hwnd).as_bool() })
            .take(6)
            .collect();
        if valid.is_empty() {
            return Ok(None);
        }
        let scale = dpi as f32 / 96.0;
        let pad = (8.0 * scale).round() as i32;
        let tile_h = (115.0 * scale).round() as i32;
        let tile_w = ((work.right - work.left - 2 * pad) / valid.len() as i32 - pad)
            .min((190.0 * scale).round() as i32)
            .max(20);
        let w = (tile_w + pad) * valid.len() as i32 + pad;
        let h = tile_h + 2 * pad;
        use poni_core::settings::DockEdge::*;
        let (x, y) = match edge {
            Auto | Bottom => ((anchor.left + anchor.right - w) / 2, anchor.top - h - pad),
            Top => ((anchor.left + anchor.right - w) / 2, anchor.bottom + pad),
            Left => (anchor.right + pad, (anchor.top + anchor.bottom - h) / 2),
            Right => (anchor.left - w - pad, (anchor.top + anchor.bottom - h) / 2),
        };
        let x = x.clamp(work.left, (work.right - w).max(work.left));
        let y = y.clamp(work.top, (work.bottom - h).max(work.top));
        let hwnd = unsafe {
            CreateWindowExW(
                WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                CLASS,
                w!("Window previews"),
                WS_POPUP,
                x,
                y,
                w,
                h,
                None,
                None,
                GetModuleHandleW(None)?,
                None,
            )?
        };
        let mut preview = Self {
            hwnd,
            bounds: RECT {
                left: x,
                top: y,
                right: x + w,
                bottom: y + h,
            },
            thumbs: Vec::new(),
            tracking: false,
        };
        for (i, source) in valid.into_iter().enumerate() {
            let Ok(id) = (unsafe { DwmRegisterThumbnail(hwnd, source) }) else {
                continue;
            };
            let left = pad + i as i32 * (tile_w + pad);
            let bounds = RECT {
                left,
                top: pad,
                right: left + tile_w,
                bottom: pad + tile_h,
            };
            let mut dest = bounds;
            if let Ok(size) = unsafe { DwmQueryThumbnailSourceSize(id) } {
                if size.cx > 0 && size.cy > 0 {
                    let ratio = (tile_w as f32 / size.cx as f32).min(tile_h as f32 / size.cy as f32);
                    let fitted_w = (size.cx as f32 * ratio).round() as i32;
                    let fitted_h = (size.cy as f32 * ratio).round() as i32;
                    dest.left += (tile_w - fitted_w) / 2;
                    dest.top += (tile_h - fitted_h) / 2;
                    dest.right = dest.left + fitted_w;
                    dest.bottom = dest.top + fitted_h;
                }
            }
            let thumb = Thumbnail { id, source, bounds };
            let props = DWM_THUMBNAIL_PROPERTIES {
                dwFlags: DWM_TNP_RECTDESTINATION | DWM_TNP_VISIBLE | DWM_TNP_OPACITY,
                rcDestination: dest,
                opacity: 255,
                fVisible: BOOL(1),
                ..Default::default()
            };
            if unsafe { DwmUpdateThumbnailProperties(id, &props) }.is_ok() {
                preview.thumbs.push(thumb);
            }
        }
        if preview.thumbs.is_empty() {
            return Ok(None);
        }
        unsafe {
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        }
        Ok(Some(preview))
    }

    pub fn select(&self, x: i32, y: i32, close: bool) {
        if let Some(t) = self
            .thumbs
            .iter()
            .find(|t| x >= t.bounds.left && x < t.bounds.right && y >= t.bounds.top && y < t.bounds.bottom)
        {
            unsafe {
                if close {
                    let _ = PostMessageW(
                        t.source,
                        WM_CLOSE,
                        windows::Win32::Foundation::WPARAM(0),
                        windows::Win32::Foundation::LPARAM(0),
                    );
                } else {
                    if IsIconic(t.source).as_bool() {
                        let _ = ShowWindow(t.source, SW_RESTORE);
                    }
                    let _ = SetForegroundWindow(t.source);
                }
            }
        }
    }
}
