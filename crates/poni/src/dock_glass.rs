//! GPU-composited host backdrop for the dock. It sits behind the existing
//! layered-window renderer, only over the rounded card. No screen capture,
//! frame timer or CPU-side blur is necessary.
use poni_core::geom::Color;
use poni_core::look::{self, Look};
use poni_core::settings::Theme;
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
use windows::UI::Composition::{CompositionRoundedRectangleGeometry, Compositor, SpriteVisual};

/// None keeps the independent dark dock when Follow theme is off.
#[derive(Clone, Copy, Default, PartialEq)]
pub struct Surface {
    theme: Option<Theme>,
    light: bool,
}

impl Surface {
    pub fn themed(theme: Theme, light: bool) -> Self {
        Self { theme: Some(theme), light: matches!(theme, Theme::Glass | Theme::Diorama) && light }
    }

    pub fn glass(self) -> bool { self.theme == Some(Theme::Glass) }

    pub fn look(self) -> &'static Look {
        match self.theme {
            None | Some(Theme::Glass) => look::glass(self.light),
            Some(Theme::Diorama) => look::diorama(!self.light),
            Some(theme) => look::of(theme),
        }
    }

    pub fn background(self, accent: Color) -> Color {
        match self.theme {
            None => Color::lerp(Color::hex(0x14151C), accent, 0.065),
            Some(Theme::Glass) => Color::lerp(self.look().ground, accent, 0.038),
            // Canvas maps black to the theme's ground. Passing Honey's grey
            // ground directly would tint it a second time.
            Some(_) => poni_core::geom::palette::ISLAND,
        }
    }

    pub fn border(self) -> Color {
        match self.theme {
            None | Some(Theme::Glass) => Color::white(0.16),
            Some(_) => self.look().border,
        }
    }

    pub fn tint(self, accent: Color, opacity: u32, menu: bool, blurred: bool) -> Color {
        let strength = opacity.clamp(30, 100) as f32 / 100.0;
        // Labels need more contrast than icons. Keep a smoked fallback if
        // Windows cannot supply the backdrop, even over a busy desktop.
        let alpha = if !self.glass() {
            if menu {
                0.99
            } else {
                strength
            }
        } else if !blurred {
            if menu {
                poni_core::glass::SMOKED_OPACITY
            } else {
                0.34 + 0.40 * strength
            }
        } else if menu {
            if self.light { 0.61 + 0.20 * strength } else { 0.41 + 0.28 * strength }
        } else {
            if self.light { 0.41 + 0.29 * strength } else { 0.19 + 0.33 * strength }
        };
        self.background(accent).with_alpha(alpha)
    }
}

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
    backdrop: SpriteVisual,
    opacity: f32,
    strength: f32,
    bounds: Option<(RECT, RECT, i32)>,
}

impl Glass {
    pub fn new() -> Result<Self> {
        Self::create(None, Self::effect_strength())
    }

    pub fn flyout(&self) -> Result<Self> {
        Self::create(Some(self.backdrop.Compositor()?), self.strength)
    }

    // Windows may substitute an opaque colour for its blur when transparency
    // effects are off. Let some desktop colour through even in that case.
    fn effect_strength() -> f32 {
        use windows::UI::ViewManagement::UISettings;
        if UISettings::new().and_then(|s| s.AdvancedEffectsEnabled()).unwrap_or(true) {
            1.0
        } else {
            0.45
        }
    }

    pub fn refresh_effects(&mut self) {
        let strength = Self::effect_strength();
        if self.strength != strength && self.backdrop.SetOpacity(self.opacity * strength).is_ok() {
            self.strength = strength;
        }
    }

    fn create(shared: Option<Compositor>, strength: f32) -> Result<Self> {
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
            let compositor = match shared {
                Some(c) => c,
                None => Compositor::new()?,
            };
            let interop: ICompositorDesktopInterop = compositor.cast()?;
            let target = unsafe { interop.CreateDesktopWindowTarget(hwnd, true) }?;
            let root = compositor.CreateContainerVisual()?;
            root.SetRelativeSizeAdjustment(Vector2 { X: 1.0, Y: 1.0 })?;
            let backdrop = compositor.CreateSpriteVisual()?;
            backdrop.SetRelativeSizeAdjustment(Vector2 { X: 1.0, Y: 1.0 })?;
            backdrop.SetBrush(&compositor.CreateHostBackdropBrush()?)?;
            backdrop.SetOpacity(strength)?;
            let geometry = compositor.CreateRoundedRectangleGeometry()?;
            root.SetClip(&compositor.CreateGeometricClipWithGeometry(&geometry)?)?;
            root.Children()?.InsertAtTop(&backdrop)?;
            target.SetRoot(&root)?;
            Ok(Self {
                hwnd,
                _target: target,
                geometry,
                backdrop,
                opacity: 1.0,
                strength,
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

    pub fn set_opacity(&mut self, opacity: f32) -> Result<()> {
        if self.opacity != opacity {
            self.backdrop.SetOpacity(opacity * self.strength)?;
            self.opacity = opacity;
        }
        Ok(())
    }

    pub fn show(&mut self, dock: HWND, rect: RECT, work: RECT, radius: i32) -> Result<()> {
        let visible = RECT {
            left: rect.left.max(work.left),
            top: rect.top.max(work.top),
            right: rect.right.min(work.right),
            bottom: rect.bottom.min(work.bottom),
        };
        if visible.left >= visible.right || visible.top >= visible.bottom {
            self.hide();
            return Ok(());
        }
        if self.bounds != Some((rect, visible, radius)) {
            let w = rect.right - rect.left;
            let h = rect.bottom - rect.top;
            self.geometry.SetSize(Vector2 { X: w as f32, Y: h as f32 })?;
            self.geometry.SetOffset(Vector2 {
                X: (rect.left - visible.left) as f32,
                Y: (rect.top - visible.top) as f32,
            })?;
            self.geometry.SetCornerRadius(Vector2 {
                X: radius as f32,
                Y: radius as f32,
            })?;
            unsafe {
                SetWindowPos(
                    self.hwnd,
                    dock,
                    visible.left,
                    visible.top,
                    visible.right - visible.left,
                    visible.bottom - visible.top,
                    if cfg!(test) {
                        SWP_NOACTIVATE
                    } else {
                        SWP_NOACTIVATE | SWP_SHOWWINDOW
                    },
                )?;
            }
            self.bounds = Some((rect, visible, radius));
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

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn glass_tint_tracks_opacity_and_preserves_text_contrast() {
        let accent = Color::hex(0x5B9CF6);
        for light in [false, true] {
            let surface = Surface::themed(Theme::Glass, light);
            for value in [30, 90, 100] {
                let bar = surface.tint(accent, value, false, true);
                let flyout = surface.tint(accent, value, true, true);
                assert!(bar.a < flyout.a && flyout.a < surface.tint(accent, value, true, false).a);
                assert_eq!(bar.with_alpha(flyout.a), flyout);
            }
            assert!(surface.tint(accent, 30, false, true).a < surface.tint(accent, 90, false, true).a);
        }
        assert_eq!(Surface::default().tint(accent, 90, false, true).a, 0.9);
    }
}
