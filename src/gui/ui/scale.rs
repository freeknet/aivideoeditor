// ============================================================================
// Module:       gui::ui::scale
// Description:  The interface size: a zoom factor chosen by the user, or Auto,
//               which follows the display the window is on.
//
// Dependencies: egui (Context::zoom_factor, ViewportInfo)
// ============================================================================

//! How big the interface is drawn.
//!
//! The operating system's display scaling already makes a point the same
//! physical size on a dense and a coarse screen. What it does not do is
//! fit the *amount* of interface to the screen: the tokens in
//! [`super::theme`] were measured for a 1080-line display, so a 1440-line
//! monitor at 100 % shows a workspace that is dense to the point of being
//! hard to read, and a 768-line laptop shows one that does not fit.
//!
//! **Auto** picks a zoom factor from the display's height in the system's
//! own logical points ([`auto`]): 100 % at 1080 lines, larger above, a
//! little smaller below. The user can override it in Settings or with
//! `Ctrl+=` / `Ctrl+-` (`Ctrl+0` goes back to Auto); the choice is a
//! preference, saved in the config.
//!
//! egui's own `Ctrl+=` zoom is switched off ([`install`]): it would not be
//! saved, and under the Final Cut preset those keys belong to the music
//! view's zoom.

/// The sizes `Ctrl+=` and `Ctrl+-` step through, and Settings offers.
pub const STEPS: [f32; 9] = [0.75, 0.8, 0.9, 1.0, 1.1, 1.25, 1.5, 1.75, 2.0];

/// The display height, in the system's logical points, that the tokens
/// were measured for: Auto is 100 % there.
const REFERENCE_HEIGHT: f32 = 1080.0;

/// The smallest and largest size Auto picks.
const AUTO_RANGE: std::ops::RangeInclusive<f32> = 0.9..=1.5;

/// The zoom factor Auto picks for a display `height` logical points tall:
/// 100 % at 1080, growing by half again for every further 1080 (1440 is
/// 115 %, 2160 is 150 %), and no smaller than 90 % on a short laptop
/// screen. Snapped to 5 %, so a monitor a few lines off a common height
/// gets the same size as it.
#[must_use]
pub fn auto(height: Option<f32>) -> f32 {
    let Some(height) = height.filter(|h| h.is_finite() && *h > 0.0) else {
        return 1.0;
    };
    let raw = 1.0 + (height - REFERENCE_HEIGHT) / (2.0 * REFERENCE_HEIGHT);
    let snapped = (raw * 20.0).round() / 20.0;
    snapped.clamp(*AUTO_RANGE.start(), *AUTO_RANGE.end())
}

/// The next size up from `current` in [`STEPS`] (the largest stays).
#[must_use]
pub fn bigger(current: f32) -> f32 {
    STEPS
        .iter()
        .copied()
        .find(|step| *step > current + 0.01)
        .unwrap_or(STEPS[STEPS.len() - 1])
}

/// The next size down from `current` in [`STEPS`] (the smallest stays).
#[must_use]
pub fn smaller(current: f32) -> f32 {
    STEPS
        .iter()
        .rev()
        .copied()
        .find(|step| *step < current - 0.01)
        .unwrap_or(STEPS[0])
}

/// A size as Settings prints it: `110%`.
#[must_use]
pub fn percent(scale: f32) -> String {
    format!("{:.0}%", scale * 100.0)
}

/// Switches egui's own keyboard zoom off; see the module docs.
pub fn install(ctx: &egui::Context) {
    ctx.options_mut(|options| options.zoom_with_keyboard = false);
}

/// Keeps the window's zoom factor on the chosen size, frame by frame.
///
/// The display is measured in egui points, which depend on the zoom in
/// force when the frame's input was gathered. For the one frame after a
/// change, that input was measured under the old zoom while the context
/// already reports the new one, so the measurement is skipped then;
/// otherwise Auto could read its own change as a different display and
/// flip back and forth.
#[derive(Clone, Debug, Default)]
pub struct Scaler {
    /// Whether a new zoom factor was asked for last frame.
    pending: bool,
    /// The display's height in the system's logical points, when known.
    display_height: Option<f32>,
}

impl Scaler {
    /// The size Auto would pick for the display the window is on now.
    #[must_use]
    pub fn auto(&self) -> f32 {
        auto(self.display_height)
    }

    /// Measures the display and sets the zoom factor to `chosen`, or to
    /// Auto's size when `chosen` is `None`. Call once per frame, before
    /// anything is laid out.
    pub fn frame(&mut self, ctx: &egui::Context, chosen: Option<f32>) {
        let zoom = ctx.zoom_factor();
        if std::mem::take(&mut self.pending) {
            return;
        }
        let monitor = ctx.input(|input| input.viewport().monitor_size);
        if let Some(size) = monitor.filter(|s| s.y.is_finite() && s.y > 0.0) {
            self.display_height = Some(size.y * zoom);
        }
        let want = chosen.unwrap_or_else(|| self.auto());
        if (want - zoom).abs() > 0.001 {
            ctx.set_zoom_factor(want);
            self.pending = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auto_is_full_size_on_a_1080_line_display_and_grows_above_it() {
        assert!((auto(Some(1080.0)) - 1.0).abs() < 1e-6, "1080 is 100 %");
        assert!((auto(Some(1440.0)) - 1.15).abs() < 1e-6, "1440 is 115 %");
        assert!((auto(Some(2160.0)) - 1.5).abs() < 1e-6, "2160 is 150 %");
        assert!(
            (auto(Some(768.0)) - 0.9).abs() < 1e-6,
            "short screens floor"
        );
        assert!((auto(Some(9000.0)) - 1.5).abs() < 1e-6, "huge screens cap");
        assert!((auto(None) - 1.0).abs() < 1e-6, "unknown display");
        assert!(
            (auto(Some(f32::NAN)) - 1.0).abs() < 1e-6,
            "nonsense display"
        );
    }

    #[test]
    fn stepping_moves_through_the_steps_and_stops_at_the_ends() {
        assert!((bigger(1.0) - 1.1).abs() < 1e-6, "up from 100 %");
        assert!((smaller(1.0) - 0.9).abs() < 1e-6, "down from 100 %");
        assert!((bigger(1.15) - 1.25).abs() < 1e-6, "from between two steps");
        assert!((smaller(1.15) - 1.1).abs() < 1e-6, "down from between");
        assert!((bigger(2.0) - 2.0).abs() < 1e-6, "the largest stays");
        assert!((smaller(0.75) - 0.75).abs() < 1e-6, "the smallest stays");
    }

    #[test]
    fn every_step_is_a_size_the_config_keeps() {
        for step in STEPS {
            assert!(
                crate::config::UI_SCALE_RANGE.contains(&step),
                "{step} would be dropped on the next start"
            );
        }
    }

    #[test]
    fn a_chosen_size_is_applied_and_auto_is_used_without_one() {
        let ctx = egui::Context::default();
        let mut scaler = Scaler::default();
        let pass = |ctx: &egui::Context, scaler: &mut Scaler, chosen| {
            ctx.run_pass(egui::RawInput::default(), |ctx| scaler.frame(ctx, chosen))
                .drop_without_applying_deltas();
        };
        for _ in 0..3 {
            pass(&ctx, &mut scaler, Some(1.25));
        }
        assert!((ctx.zoom_factor() - 1.25).abs() < 1e-6, "chosen size");
        for _ in 0..3 {
            pass(&ctx, &mut scaler, None);
        }
        assert!(
            (ctx.zoom_factor() - 1.0).abs() < 1e-6,
            "auto, with no display known, is 100 %"
        );
    }
}
