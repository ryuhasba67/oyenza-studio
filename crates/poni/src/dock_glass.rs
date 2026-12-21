//! GPU-composited host backdrop for the dock. It sits behind the existing
//! layered-window renderer, only over the rounded card. No screen capture,
//! frame timer or CPU-side blur is necessary.
use std::cell::RefCell;
use windows::core::{w, Interface, Result};
use windows::Foundation::Numerics::Vector2;
use windows::System::DispatcherQueueController;
use windows::Win32::Foundation::{BOOL, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_USE_HOSTBACKDROPBRUSH};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::WinRT::Composition::ICompositorDesktopInterop;
use windows::Win32::System::WinRT::{CreateDispatcherQueueController, DispatcherQueueOptions, DQTAT_COM_STA, DQTYPE_THREAD_CURRENT};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows::UI::Composition::{CompositionRoundedRectangleGeometry, Compositor};

thread_local! {
    // DispatcherQueue belongs to the existing UI thread. Create once on first
    // use, and keep it for that thread; it has no repeating work of its own.
    static QUEUE: RefCell<Option<DispatcherQueueController>> = const { RefCell::new(None) };
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_NCHITTEST => LRESULT(HTTRANSPARENT as isize),
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        _ => unsafe { DefWindowProcW(hwnd, msg, wp, lp) },
    }
}

pub struct Glass {
    hwnd: HWND,
    _target: DesktopWindowTarget,
    geometry: CompositionRoundedRectangleGeometry,
    bounds: Option<(RECT, i32)>,
}

impl Glass {
    pub fn new() -> Result<Self> {
        QUEUE.with(|slot| -> Result<()> {
            if slot.borrow().is_none() {
                let queue = unsafe {
                    CreateDispatcherQueueController(DispatcherQueueOptions {
                        dwSize: std::mem::size_of::<DispatcherQueueOptions>() as u32,
                        threadType: DQTYPE_THREAD_CURRENT,
                        apartmentType: DQTAT_COM_STA,
                    })
                }?;
                *slot.borrow_mut() = Some(queue);
            }
            Ok(())
        })?;
        let instance = unsafe { GetModuleHandleW(None) }?;
        let name = w!("Studio.Dock.Glass");
        unsafe {
            let wc = WNDCLASSEXW {
                cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                lpfnWndProc: Some(wndproc),
                hInstance: instance.into(),
                lpszClassName: name,
                ..Default::default()
            };
            RegisterClassExW(&wc);
        }
        let hwnd = unsafe {
            CreateWindowExW(
                WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT | WS_EX_NOREDIRECTIONBITMAP,
                name,
                w!(""),
                WS_POPUP,
                0,
                0,
                1,
                1,
                None,
                None,
                instance,
                None,
            )
        }?;
        let result = (|| -> Result<Self> {
            let on = BOOL(1);
            unsafe {
                DwmSetWindowAttribute(
                    hwnd,
                    DWMWA_USE_HOSTBACKDROPBRUSH,
                    (&on as *const BOOL).cast(),
                    std::mem::size_of::<BOOL>() as u32,
                )
            }?;
            let compositor = Compositor::new()?;
            let interop: ICompositorDesktopInterop = compositor.cast()?;
            let target = unsafe { interop.CreateDesktopWindowTarget(hwnd, true) }?;
            let root = compositor.CreateContainerVisual()?;
            root.SetRelativeSizeAdjustment(Vector2 { X: 1.0, Y: 1.0 })?;
            let backdrop = compositor.CreateSpriteVisual()?;
            backdrop.SetRelativeSizeAdjustment(Vector2 { X: 1.0, Y: 1.0 })?;
            backdrop.SetBrush(&compositor.CreateHostBackdropBrush()?)?;
            let geometry = compositor.CreateRoundedRectangleGeometry()?;
            root.SetClip(&compositor.CreateGeometricClipWithGeometry(&geometry)?)?;
            root.Children()?.InsertAtTop(&backdrop)?;
            target.SetRoot(&root)?;
            Ok(Self {
                hwnd,
                _target: target,
                geometry,
                bounds: None,
            })
        })();
        if result.is_err() {
            unsafe {
                let _ = DestroyWindow(hwnd);
            }
        }
        result
    }

    pub fn show(&mut self, dock: HWND, rect: RECT, radius: i32) -> Result<()> {
        if self.bounds != Some((rect, radius)) {
            let w = rect.right - rect.left;
            let h = rect.bottom - rect.top;
            self.geometry.SetSize(Vector2 { X: w as f32, Y: h as f32 })?;
            self.geometry.SetCornerRadius(Vector2 {
                X: radius as f32,
                Y: radius as f32,
            })?;
            unsafe {
                SetWindowPos(self.hwnd, dock, rect.left, rect.top, w, h, SWP_NOACTIVATE | SWP_SHOWWINDOW)?;
            }
            self.bounds = Some((rect, radius));
        }
        Ok(())
    }

    pub fn hide(&mut self) {
        if self.bounds.take().is_some() {
            unsafe {
                let _ = ShowWindow(self.hwnd, SW_HIDE);
            }
        }
    }
}

impl Drop for Glass {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyWindow(self.hwnd);
        }
    }
}
