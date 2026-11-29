// ============================================================================
// Module:       gui::ui::motion
// Description:  The egui binding for crate::motion: the helpers that read and
//               advance an animation held in the Context.
//
// Dependencies: egui (the animation state lives in its Context); egui_material3
//               (the per-context reduce-motion flag); crate::motion
// ============================================================================

//! Animation, as egui holds it.
//!
//! [`crate::motion`] owns the curves and the four durations; this module is
//! the part that needs a `Context`. egui keeps a value per [`egui::Id`] and
//! advances it, which is what lets an animation survive an immediate-mode
//! redraw that has no memory of the previous frame. **Drawing code animates
//! only through here**, so no call site picks its own duration.
//!
//! ## Ids name the thing, not its position
//!
//! An id built from a loop index animates the *position*: remove the third
//! card and every card below inherits its neighbour's animation state.
//! Derive ids from an identity that survives reordering.
//!
//! ## Reduced motion
//!
//! [`set_reduced`] (from the Reduce motion preference, which starts from
//! Windows' "Animation effects") makes every helper here land on its end
//! state at once, for anyone who finds movement distracting. The flag is
//! egui-material3's, held per context, so the library's own menus,
//! tooltips, sheets and elevation tweens obey the same switch, and it sets
//! egui's `Style::animation_time` and scroll animation to match, which
//! covers egui's popup fades, collapsing headers and `scroll_to_*`.
//! Nothing here touches video playback: a playing clip is content, not
//! motion design.

pub use crate::motion::{ENTER, INSTANT, QUICK, SETTLE};

use egui::{Context, Id};
use egui_material3::MaterialTheme;
use egui_material3::tokens::motion as m3;

/// How long egui's own transitions take with motion on (a popup fading
/// in, a header opening): a disclosure, so [`QUICK`] rather than egui's
/// 0.2 s default.
const EGUI_ANIMATION: f32 = QUICK;

/// Switches animation off (or back on) for every helper in this module,
/// for egui-material3's widgets and for egui's own, in `ctx`. Cheap to call
/// every frame: the style is touched only when it disagrees.
pub fn set_reduced(ctx: &Context, reduced: bool) {
    if MaterialTheme::reduce_motion(ctx) != reduced {
        MaterialTheme::set_reduce_motion(ctx, reduced);
    }
    let (time, scroll) = if reduced {
        (0.0, egui::style::ScrollAnimation::none())
    } else {
        (EGUI_ANIMATION, egui::style::ScrollAnimation::default())
    };
    let style = ctx.global_style();
    let stale =
        style.animation_time.to_bits() != time.to_bits() || style.scroll_animation != scroll;
    if stale {
        ctx.all_styles_mut(|style| {
            style.animation_time = time;
            style.scroll_animation = scroll;
        });
    }
}

/// Whether animation is switched off in `ctx`.
#[must_use]
pub fn reduced(ctx: &Context) -> bool {
    MaterialTheme::reduce_motion(ctx)
}

/// How far a boolean animation has progressed, 0..=1, eased out.
#[must_use]
pub fn toggle(ctx: &Context, id: Id, on: bool, seconds: f32) -> f32 {
    crate::motion::ease_out(m3::animate_bool_with_time(ctx, id, on, seconds))
}

/// [`toggle`] with the symmetric curve, for a change no pointer is driving.
#[must_use]
pub fn transition(ctx: &Context, id: Id, on: bool, seconds: f32) -> f32 {
    crate::motion::ease_in_out(m3::animate_bool_with_time(ctx, id, on, seconds))
}

/// A continuous value that chases its target over [`SETTLE`].
///
/// egui returns the *target* on the first observation of an id, so a value
/// scrolling into view shows its real level at once rather than animating
/// up from zero.
#[must_use]
pub fn value(ctx: &Context, id: Id, target: f32) -> f32 {
    glide(ctx, id, target, SETTLE)
}

/// A value that travels to `target` over `seconds` when the target moves,
/// and jumps there when `seconds` is 0 (or motion is reduced): a view the
/// app scrolls glides, the same view under the pointer does not.
#[must_use]
pub fn glide(ctx: &Context, id: Id, target: f32, seconds: f32) -> f32 {
    // A non-finite target would be stored and compared against forever,
    // so the animation would never converge.
    let target = if target.is_finite() { target } else { 0.0 };
    m3::animate_value_with_time(ctx, id, target, seconds)
}

/// How far something keyed `key` has progressed since it arrived, 0..=1,
/// eased out over [`ENTER`]: a page fading in after a page change.
///
/// Unlike [`toggle`], this starts at 0 the first time `key` is seen under
/// `id` (egui's own animations return their target on first sight), and it
/// restarts whenever `key` changes.
#[must_use]
pub fn arrival(ctx: &Context, id: Id, key: Id) -> f32 {
    if reduced(ctx) {
        return 1.0;
    }
    let now = ctx.input(|input| input.time);
    let start = ctx.data_mut(|data| {
        let slot = data.get_temp_mut_or_insert_with(id, || (key, now));
        if slot.0 != key {
            *slot = (key, now);
        }
        slot.1
    });
    eased_since(ctx, now, start, ENTER)
}

/// How far something drawn under `id` has faded in since it last appeared,
/// 0..=1, eased out over [`QUICK`]: a panel unfolding. "Appeared" means it
/// was not drawn on the previous frame, so a panel folded and unfolded
/// fades in again, and one drawn every frame stays at 1.
#[must_use]
pub fn appearing(ctx: &Context, id: Id) -> f32 {
    if reduced(ctx) {
        return 1.0;
    }
    let now = ctx.input(|input| input.time);
    let frame = ctx.cumulative_frame_nr();
    let start = ctx.data_mut(|data| {
        let slot = data.get_temp_mut_or_insert_with(id, || (frame, now));
        if slot.0.saturating_add(1) < frame {
            slot.1 = now;
        }
        slot.0 = frame;
        slot.1
    });
    eased_since(ctx, now, start, QUICK)
}

/// Eased-out progress of a transition of `seconds` that started at
/// `start`; asks for another frame while it runs.
fn eased_since(ctx: &Context, now: f64, start: f64, seconds: f32) -> f32 {
    let t = ((now - start) as f32 / seconds).clamp(0.0, 1.0);
    if t < 1.0 {
        ctx.request_repaint();
    }
    crate::motion::ease_out(t)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_non_finite_target_settles_rather_than_getting_stuck() {
        let ctx = Context::default();
        let id = Id::unique("nonsense-target");
        assert!(value(&ctx, id, f32::NAN).is_finite());
        assert!(value(&ctx, id, f32::INFINITY).is_finite());
    }

    #[test]
    fn the_first_observation_of_a_value_is_its_target() {
        let ctx = Context::default();
        let landed = value(&ctx, Id::unique("real-target"), 42.0);
        assert!((landed - 42.0).abs() < f32::EPSILON, "got {landed}");
    }

    #[test]
    fn reduced_motion_lands_immediately() {
        let ctx = Context::default();
        set_reduced(&ctx, true);
        let id = Id::unique("reduced");
        let _ = toggle(&ctx, id, false, QUICK);
        let landed = toggle(&ctx, id, true, QUICK);
        assert!((landed - 1.0).abs() < f32::EPSILON, "got {landed}");
    }

    #[test]
    fn reduced_motion_is_per_context() {
        let calm = Context::default();
        let lively = Context::default();
        set_reduced(&calm, true);
        assert!(reduced(&calm), "the context it was set on");
        assert!(!reduced(&lively), "another context keeps its motion");
    }

    #[test]
    fn reduced_motion_stops_egui_and_the_library_too() {
        let ctx = Context::default();
        set_reduced(&ctx, true);
        assert!(
            MaterialTheme::reduce_motion(&ctx),
            "egui-material3's flag follows"
        );
        assert!(
            ctx.global_style().animation_time.abs() < f32::EPSILON,
            "egui's own transitions take no time"
        );
        set_reduced(&ctx, false);
        assert!(
            (ctx.global_style().animation_time - EGUI_ANIMATION).abs() < f32::EPSILON,
            "and come back short"
        );
    }

    #[test]
    fn a_glide_with_no_time_lands_at_once() {
        let ctx = Context::default();
        let id = Id::unique("glide");
        let _ = glide(&ctx, id, 0.0, QUICK);
        let landed = glide(&ctx, id, 10.0, 0.0);
        assert!((landed - 10.0).abs() < f32::EPSILON, "got {landed}");
    }

    #[test]
    fn reduced_motion_shows_an_appearing_panel_at_once() {
        let ctx = Context::default();
        set_reduced(&ctx, true);
        let shown = appearing(&ctx, Id::unique("appearing"));
        assert!((shown - 1.0).abs() < f32::EPSILON, "got {shown}");
    }
}
