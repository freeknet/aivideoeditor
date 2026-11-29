// ============================================================================
// Module:       win::accessibility
// Description:  The Windows accessibility preferences the app follows: whether
//               the user has switched animation effects off.
//
// Dependencies: windows-sys (WindowsAndMessaging)
// ============================================================================

//! What the user asked Windows for, read once at start.
//!
//! Settings > Accessibility > Visual effects > "Animation effects" is the
//! system's reduced-motion switch (`SPI_GETCLIENTAREAANIMATION`). The app
//! starts from it until the user picks a side in its own preferences;
//! neither egui nor winit reads it.

use windows_sys::Win32::UI::WindowsAndMessaging as wm;

/// Whether the user has turned Windows' animation effects off. `false`
/// when the setting cannot be read: animating is the platform default.
#[must_use]
pub fn animations_off() -> bool {
    client_area_animation().is_some_and(|on| !on)
}

/// Reads `SPI_GETCLIENTAREAANIMATION`: `Some(true)` when animation effects
/// are on, `None` when the call fails.
fn client_area_animation() -> Option<bool> {
    let mut on: windows_sys::core::BOOL = 1;
    let pointer: *mut windows_sys::core::BOOL = &mut on;
    let action = wm::SPI_GETCLIENTAREAANIMATION;
    // SAFETY: SPI_GETCLIENTAREAANIMATION writes one BOOL through pvParam,
    // which points at `on`, a live local of that type for the whole call;
    // fWinIni 0 asks for no broadcast and no profile write.
    let ok = unsafe { wm::SystemParametersInfoW(action, 0, pointer.cast(), 0) };
    (ok != 0).then_some(on != 0)
}
