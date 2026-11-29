// ============================================================================
// Module:       gui::ui::widgets
// Description:  The app's own controls: panel headers, buttons, icon buttons,
//               tabs, segmented controls, badges, key chips, empty states,
//               fields, menus, switches, cards, meters and swatches, from
//               egui-material3's widgets where it has one, else painted from
//               the active palette.
//
// Dependencies: egui; egui_material3; super::{theme, motion, icons},
//               crate::theme::Palette
// ============================================================================

//! The app's controls: the design system's components.
//!
//! egui's built-in widgets follow the theme through `Visuals` (see
//! [`super::theme`]); the ones here are drawn by hand because they need
//! something `Visuals` cannot say: a hover that fades rather than switches,
//! Selects' button variants, a header that runs edge to edge.
//!
//! `docs/DESIGN.md` says which one to use for what. In short:
//!
//! | Need | Use |
//! |---|---|
//! | the row at the top of a panel | [`panel_header`] / [`panel_bar`] |
//! | an icon-only action | [`icon_btn`] / [`icon_toggle`] |
//! | a text action | [`ghost_button`], [`outline_button`], [`primary_button`], [`key_button`] ([`button_with`] for an icon and a variant) |
//! | views of one panel | [`tab_strip`] |
//! | a mode, an option set | [`segmented`] |
//! | a status, a count | [`pill`] |
//! | a shortcut | [`kbd`], or a tooltip via [`tip`] ([`rich_tip`] for a preview) |
//! | nothing to show | [`empty_state`] |
//! | a field | [`text_field`], [`input`]; [`number`] for a number |
//! | a menu | [`menu_item`], [`menu_heading`], [`menu_separator`] in `ui.menu_button` |
//!
//! Every colour comes from the [`Palette`] passed in. Every animation goes
//! through [`hover_t`], [`fade`] and [`level`], which are the only places
//! that know whether motion is compiled in.

use super::icons;
use super::theme::{self, SPACE_LG, SPACE_MD, SPACE_SM, SPACE_XS};
use crate::color::Rgb;
use crate::gui::ui::hint::Hint as _;
use crate::theme::Palette;
use egui::{Align, Align2, Color32, CornerRadius, Layout, Rect, Response, Sense, Stroke, Ui, Vec2};

/// How far a hover has progressed, 0..=1, for the control `id`.
#[must_use]
pub fn hover_t(ui: &Ui, id: egui::Id, hovered: bool) -> f32 {
    super::motion::toggle(ui.ctx(), id, hovered, super::motion::INSTANT)
}

/// How far a state change has progressed, 0..=1: a selection, a modal.
#[must_use]
pub fn fade(ctx: &egui::Context, id: egui::Id, on: bool) -> f32 {
    super::motion::toggle(ctx, id, on, super::motion::QUICK)
}

/// A value that settles on `target` rather than jumping to it.
#[must_use]
pub fn level(ctx: &egui::Context, id: egui::Id, target: f32) -> f32 {
    super::motion::value(ctx, id, target)
}

/// How far a page keyed `key` has arrived, 0..=1; restarts when `key`
/// changes. See `motion::arrival`.
#[must_use]
pub fn arrival(ctx: &egui::Context, id: egui::Id, key: egui::Id) -> f32 {
    super::motion::arrival(ctx, id, key)
}

/// Material's state layer on a clickable surface ave paints itself (a
/// card, a row, a tile, a header button): hover, focus and press fade in
/// the theme's ink on the library's own timings, and a press ripples out
/// from the pointer, as on egui-material3's buttons and list rows. Under
/// Reduce motion the layer lands at once and a press shows as a layer, with
/// no ripple. Paint it after the surface's fill and before its content.
///
/// A surface that is being dragged starts no ripple (one already running
/// fades out), so dragging a card never trails a ripple behind it.
pub fn state_layer(
    painter: &egui::Painter,
    theme: &Palette,
    response: &Response,
    rect: Rect,
    radius: impl Into<CornerRadius>,
) {
    let state = egui_material3::tokens::InteractionState::from_response(response);
    state_layer_in(painter, theme, response, rect, radius, state);
}

/// [`state_layer`] for `state` rather than the one `response` reports: a
/// surface whose hover covers controls laid over it (a header with a
/// button at its end), which take the pointer from it.
pub fn state_layer_in(
    painter: &egui::Painter,
    theme: &Palette,
    response: &Response,
    rect: Rect,
    radius: impl Into<CornerRadius>,
    mut state: egui_material3::tokens::InteractionState,
) {
    if response.dragged() {
        state.pressed = false;
    }
    egui_material3::paint::paint_state_layer_with_ripple(
        painter,
        response,
        rect,
        radius,
        theme::rgb(theme.text),
        state,
    );
}

/// [`state_layer`] without the ripple, for the surface `id` in `state`: a
/// drag target, or a part of a larger surface that has no response of its
/// own (a timeline clip). The layer still fades, and lands at once under
/// Reduce motion.
pub fn hover_layer(
    painter: &egui::Painter,
    theme: &Palette,
    id: egui::Id,
    rect: Rect,
    radius: impl Into<CornerRadius>,
    state: egui_material3::tokens::InteractionState,
) {
    egui_material3::paint::paint_state_layer_animated(
        painter,
        id,
        rect,
        radius,
        theme::rgb(theme.text),
        state,
    );
}

/// Only the pointer being over a surface, as a state for [`hover_layer`].
#[must_use]
pub fn hovered_state(hovered: bool) -> egui_material3::tokens::InteractionState {
    egui_material3::tokens::InteractionState {
        hovered,
        ..Default::default()
    }
}

/// Blends two palette colours by `t` and converts for painting.
#[must_use]
pub fn blend(rest: Rgb, lifted: Rgb, t: f32) -> Color32 {
    theme::rgb(rest.lerp(lifted, t))
}

/// What a hand-drawn control hands back: its response, where its icon goes,
/// and the colour that icon should be drawn in.
pub struct Slot {
    /// The control's interaction response.
    pub response: Response,
    /// The square reserved for the control's icon.
    pub icon: Rect,
    /// The colour the icon should take, matching the control's label.
    pub ink: Color32,
}

/// A sidebar destination. The caller paints the icon into [`Slot::icon`].
pub fn nav_item(ui: &mut Ui, theme: &Palette, label: &str, active: bool, compact: bool) -> Slot {
    let width = ui.available_width();
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(width, theme::CONTROL_HEIGHT), Sense::click());
    let response = if compact {
        response.hint(label)
    } else {
        response
    };
    let lift = hover_t(ui, response.id, response.hovered());
    let selected = fade(ui.ctx(), response.id.with("active"), active);

    // From the surface the sidebar sits on, so an idle item is invisible.
    let under = theme::current_surface(ui.ctx());
    let fill = Rgb::new(under.r(), under.g(), under.b()).lerp(theme.selection, selected);
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(theme::RADIUS), theme::rgb(fill));
    state_layer(
        painter,
        theme,
        &response,
        rect,
        CornerRadius::same(theme::RADIUS),
    );
    if selected > 0.0 {
        let bar = Rect::from_min_size(
            rect.left_top() + Vec2::new(0.0, SPACE_SM),
            Vec2::new(theme::SELECTION_BAR, (rect.height() - SPACE_MD) * selected),
        );
        painter.rect_filled(bar, CornerRadius::same(2), theme::rgb(theme.accent));
    }
    let ink = blend(theme.text_muted, theme.text, lift.max(selected));
    let icon = Rect::from_center_size(
        rect.left_center() + Vec2::new(SPACE_MD + super::icon_size() / 2.0, 0.0),
        Vec2::splat(super::icon_size()),
    );
    if !compact {
        painter.text(
            icon.right_center() + Vec2::new(SPACE_MD, 0.0),
            Align2::LEFT_CENTER,
            label,
            theme::font(theme::BODY_SIZE),
            ink,
        );
    }
    focus_ring(ui, theme, &response);
    Slot {
        response,
        icon,
        ink,
    }
}

/// A square, borderless button for the header. The caller paints the icon
/// into [`Slot::icon`]; `label` is its tooltip and accessible name.
pub fn icon_button(ui: &mut Ui, theme: &Palette, label: &str) -> Slot {
    toggle_button(ui, theme, label, false)
}

/// A square, borderless header button that shows whether what it toggles
/// is on: an ink fill and full-strength ink when on, muted when off. The
/// caller paints the icon into [`Slot::icon`].
pub fn toggle_button(ui: &mut Ui, theme: &Palette, label: &str, on: bool) -> Slot {
    let size = Vec2::splat(theme::CONTROL_HEIGHT);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let response = response.hint(label);
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, label));
    let lift = hover_t(ui, response.id, response.hovered());
    paint_ghost(ui, theme, rect, on, &response, theme::RADIUS_MD);
    focus_ring(ui, theme, &response);
    let rest = if on { theme.text } else { theme.text_muted };
    Slot {
        icon: rect.shrink((theme::CONTROL_HEIGHT - icons::SIZE) / 2.0),
        ink: blend(rest, theme.text, lift),
        response,
    }
}

/// A header control's fill: the selected fill (ink 12 %) when on, and
/// Material's state layer over it (see [`state_layer`]).
fn paint_ghost(ui: &Ui, theme: &Palette, rect: Rect, on: bool, response: &Response, radius: u8) {
    let painter = ui.painter();
    if on {
        painter.rect_filled(
            rect,
            CornerRadius::same(radius),
            theme::ink(theme, theme::INK_12),
        );
    }
    state_layer(painter, theme, response, rect, CornerRadius::same(radius));
}

/// A tab pill, as the titles in Selects' panel headers are: 28 px, 12 px
/// Medium, 10 px padding, 6 px corners; the open one filled with ink at
/// 12 % in the foreground colour, the others muted with an ink-8 % hover.
/// See [`tab_strip`] for the whole strip.
pub fn tab(ui: &mut Ui, theme: &Palette, label: &str, open: bool) -> Response {
    let font = theme::medium(ui.ctx(), theme::BODY_SIZE);
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_owned(), font, Color32::PLACEHOLDER);
    let size = Vec2::new(
        galley.size().x + (SPACE_SM + 2.0) * 2.0,
        theme::CONTROL_HEIGHT,
    );
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, open, label));
    let lift = hover_t(ui, response.id, response.hovered());
    paint_ghost(ui, theme, rect, open, &response, theme::RADIUS);
    let ink = if open {
        theme::rgb(theme.text)
    } else {
        blend(theme.text_muted, theme.text, lift)
    };
    ui.painter()
        .galley(rect.center() - galley.size() / 2.0, galley, ink);
    focus_ring(ui, theme, &response);
    super::hint::auto(&response, label);
    response
}

/// Which way a rail runs, and so which way its label reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RailSide {
    /// A tall rail at the left or right edge; the label reads downwards.
    Vertical,
    /// A short rail along the foot; the label reads across.
    Horizontal,
}

/// A folded panel's rail: the panel's name, a chevron, and a hover fill.
/// The whole rail is the button that unfolds it.
pub fn rail(ui: &mut Ui, theme: &Palette, label: &str, hint: &str, side: RailSide) -> Response {
    let rect = ui.max_rect();
    let response = ui
        .interact(rect, ui.scope_id().with(("rail", label)), Sense::click())
        .hint(hint);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
    let lift = hover_t(ui, response.id, response.hovered());
    let painter = ui.painter();
    state_layer(painter, theme, &response, rect, CornerRadius::ZERO);
    let ink = blend(theme.text_muted, theme.text, lift);
    let galley = painter.layout_no_wrap(
        label.to_owned(),
        theme::medium(ui.ctx(), theme::BODY_SIZE),
        ink,
    );
    match side {
        RailSide::Vertical => {
            // Rotated a quarter turn clockwise about its top-left corner,
            // the galley's height runs leftwards: start half a line right
            // of the centre so it lands centred.
            let x = rect.center().x + galley.size().y / 2.0;
            let glyph = Rect::from_center_size(
                egui::pos2(
                    rect.center().x,
                    rect.top() + theme::PANEL_HEADER_HEIGHT / 2.0,
                ),
                Vec2::splat(icons::SMALL),
            );
            icons::paint(painter, glyph, icons::CHEVRON_RIGHT, icons::SMALL, ink);
            let at = egui::pos2(x, rect.top() + theme::PANEL_HEADER_HEIGHT);
            painter.add(
                egui::epaint::TextShape::new(at, galley, ink)
                    .with_angle(std::f32::consts::FRAC_PI_2),
            );
        }
        RailSide::Horizontal => {
            let glyph = Rect::from_center_size(
                egui::pos2(rect.left() + SPACE_MD + SPACE_XS, rect.center().y),
                Vec2::splat(icons::SMALL),
            );
            icons::paint(painter, glyph, icons::CHEVRON_UP, icons::SMALL, ink);
            let at = egui::pos2(
                glyph.right() + SPACE_SM,
                rect.center().y - galley.size().y / 2.0,
            );
            painter.galley(at, galley, ink);
        }
    }
    focus_ring(ui, theme, &response);
    response
}

/// A small open chevron at `center`, pointing along `towards` (a unit
/// vector), drawn as two strokes so it needs no glyph from any font.
pub fn chevron(painter: &egui::Painter, center: egui::Pos2, towards: Vec2, color: Color32) {
    let size = 3.5;
    let across = towards.rot90();
    let tip = center + towards * size * 0.5;
    let back = center - towards * size * 0.5;
    let stroke = Stroke::new(1.5, color);
    painter.line_segment([back + across * size, tip], stroke);
    painter.line_segment([back - across * size, tip], stroke);
}

/// The "Mention in chat ▸ about / keep / avoid / replace / more like /
/// feature" submenu, for any region's context menu. Choosing an intent
/// pushes [`Action::AddRef`](crate::gui::app::Action::AddRef) with that
/// modifier, which stages the reference and opens the chat.
pub fn mention_menu(
    ui: &mut Ui,
    actions: &mut Vec<crate::gui::app::Action>,
    reference: &crate::refs::Reference,
) {
    mention_menu_many(ui, actions, std::slice::from_ref(reference));
}

/// [`mention_menu`] for several references at once (a multi-selection),
/// staged in the order given: pass timeline items in timeline order.
pub fn mention_menu_many(
    ui: &mut Ui,
    actions: &mut Vec<crate::gui::app::Action>,
    references: &[crate::refs::Reference],
) {
    if references.is_empty() {
        return;
    }
    submenu(ui, "Mention in chat", |ui| {
        for intent in crate::refs::Modifier::ALL {
            if ui.button(mention_label(intent)).clicked() {
                actions.extend(mention_actions(references, intent));
                ui.close();
            }
        }
    });
}

/// How an intent reads in the mention menu: its label, then its prefix.
#[must_use]
pub fn mention_label(intent: crate::refs::Modifier) -> String {
    let prefix = intent.prefix();
    if prefix.is_empty() {
        intent.label().to_owned()
    } else {
        format!("{}   {prefix}", intent.label())
    }
}

/// The actions that mention `references` with `intent`.
#[must_use]
pub fn mention_actions(
    references: &[crate::refs::Reference],
    intent: crate::refs::Modifier,
) -> Vec<crate::gui::app::Action> {
    references
        .iter()
        .map(|reference| {
            crate::gui::app::Action::AddRef(crate::refs::Reference {
                modifier: intent,
                ..reference.clone()
            })
        })
        .collect()
}

/// The emphasis a button carries.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Emphasis {
    /// The accent-filled action a view is for.
    Primary,
    /// Everything else: a quiet surface button.
    Secondary,
}

/// A text button: [`Emphasis::Primary`] is the key (lime) button the view
/// is for, [`Emphasis::Secondary`] an outline button. Prefer the named
/// variants ([`key_button`], [`outline_button`], …) in new code.
pub fn button(ui: &mut Ui, theme: &Palette, label: &str, emphasis: Emphasis) -> Response {
    let kind = match emphasis {
        Emphasis::Primary => ButtonKind::Key,
        Emphasis::Secondary => ButtonKind::Outline,
    };
    button_with(ui, theme, kind, None, label)
}

/// An on/off switch with its label to the left. Returns the response; the
/// value is flipped in place when clicked.
pub fn switch(ui: &mut Ui, theme: &Palette, on: &mut bool, label: &str) -> Response {
    // Material's dense switch (a 39 x 24 track in a 40 px touch target: a
    // primary track and an on-primary thumb when on, an outlined surface
    // track when off) at the right end of a full-width row, named for
    // screen readers by the row's label; a click on the label toggles it.
    use egui_material3::switch::{DENSE_TOUCH_TARGET, DENSE_TRACK_HEIGHT, DENSE_TRACK_WIDTH};
    let width = ui.available_width();
    let height = theme::CONTROL_HEIGHT.max(DENSE_TRACK_HEIGHT + SPACE_SM);
    // The row takes the pointer (a click on the label toggles), not the
    // keyboard: the switch itself is the one Tab stop.
    let (rect, mut response) = ui.allocate_exact_size(Vec2::new(width, height), Sense::CLICK);
    ui.painter().text(
        rect.left_center(),
        Align2::LEFT_CENTER,
        label,
        theme::font(theme::BODY_SIZE),
        theme::rgb(theme.text),
    );
    // The touch target is taller than the row; centred on it, it reaches
    // a little into the rows around, as Material's targets do.
    let slot = Rect::from_center_size(
        rect.right_center() - Vec2::new(DENSE_TRACK_WIDTH / 2.0, 0.0),
        Vec2::new(DENSE_TRACK_WIDTH, DENSE_TOUCH_TARGET),
    );
    let enabled = ui.is_enabled();
    let switch = ui.put(
        slot,
        egui_material3::MaterialSwitch::new(on)
            .dense(true)
            .accessible_label(label)
            .enabled(enabled),
    );
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }
    if switch.changed() {
        response.mark_changed();
    }
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, enabled, label));
    let response = response | switch;
    super::hint::auto(&response, label);
    response
}

/// A card: Material's outlined card, clickable, with its state layer under
/// the pointer and its selected look when `selected`. Click anywhere on it
/// to select it.
pub fn card(
    ui: &mut Ui,
    _theme: &Palette,
    id: egui::Id,
    selected: bool,
    add_contents: impl FnOnce(&mut Ui),
) -> Response {
    ui.push_id(id, |ui| {
        ui.add(
            egui_material3::MaterialCard2::outlined()
                .clickable(true)
                .selected(selected)
                .content(add_contents),
        )
    })
    .inner
}

/// Lays `count` cards out in as many equal columns of at least `minimum`
/// width as fit, wrapping onto new rows.
pub fn card_grid(ui: &mut Ui, minimum: f32, count: usize, mut card: impl FnMut(&mut Ui, usize)) {
    let (columns, width) = grid_layout(ui.available_width(), minimum, SPACE_MD, count);
    if columns == 0 {
        return;
    }
    let mut index = 0;
    while index < count {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = SPACE_MD;
            for _ in 0..columns {
                if index >= count {
                    break;
                }
                let column = egui::Layout::top_down(egui::Align::Min);
                ui.allocate_ui_with_layout(Vec2::new(width, 0.0), column, |ui| {
                    ui.set_width(width);
                    card(ui, index);
                });
                index += 1;
            }
        });
        ui.add_space(SPACE_XS);
    }
}

/// How many columns of at least `minimum` fit in `available` with `gap`
/// between them, and how wide each one is. Zero columns when nothing fits
/// or there is nothing to lay out.
#[must_use]
pub fn grid_layout(available: f32, minimum: f32, gap: f32, count: usize) -> (usize, f32) {
    if count == 0 || !available.is_finite() || available <= 0.0 || minimum <= 0.0 {
        return (0, 0.0);
    }
    let fit = ((available + gap) / (minimum + gap)).floor().max(1.0) as usize;
    let columns = fit.min(count);
    let width = (available - gap * (columns as f32 - 1.0)) / columns as f32;
    (columns, width.max(0.0))
}

/// A busy mark `size` across in `color`: Material's indeterminate circular
/// progress indicator, the stroke scaled to the size so a 10 px one in a
/// list row still reads. Add it with `ui.add` or place it with `ui.put`.
pub fn spinner(size: f32, color: Color32) -> egui_material3::MaterialProgress {
    egui_material3::MaterialProgress::circular()
        .indeterminate(true)
        .size(Vec2::splat(size))
        .stroke_width((size / 7.0).max(1.5))
        .active_color(color)
}

/// A dropdown of `options` with `selected` the chosen index: Material's
/// compact (32 px) outlined select, its menu scrolling past 300 px. The
/// response is marked changed when a new option is picked.
pub fn select<S: AsRef<str>>(
    ui: &mut Ui,
    id_salt: impl std::hash::Hash + std::fmt::Debug,
    selected: &mut usize,
    options: &[S],
    width: f32,
) -> Response {
    let mut pick = Some(*selected);
    let mut field = egui_material3::MaterialSelect::new(&mut pick)
        .id_salt(egui::IdSalt::new(id_salt))
        .variant(egui_material3::SelectVariant::Outlined)
        .compact(true)
        .width(width)
        .menu_max_height(300.0);
    for (index, option) in options.iter().enumerate() {
        field = field.option(index, option.as_ref());
    }
    let mut response = ui.add(field);
    if let Some(index) = pick
        && index != *selected
        && index < options.len()
    {
        *selected = index;
        response.mark_changed();
    }
    response
}

/// A horizontal meter, `fraction` full, that settles rather than jumps.
pub fn meter(ui: &mut Ui, theme: &Palette, id: egui::Id, fraction: f32, fill: Rgb) -> Response {
    // Material's linear progress indicator (active track, gap, inactive
    // track, stop dot), fed the settled value so it still glides.
    let width = ui.available_width();
    let shown = level(ui.ctx(), id, fraction.clamp(0.0, 1.0));
    ui.add(
        egui_material3::MaterialProgress::linear()
            .value(shown)
            .max(1.0)
            .width(width)
            .height(6.0)
            .active_color(theme::rgb(fill))
            .track_color(theme::rgb(theme.hover)),
    )
}

/// A colour swatch with a hairline, so a swatch matching its surface still
/// shows where it is.
pub fn swatch(ui: &mut Ui, theme: &Palette, color: Rgb, size: Vec2) -> Response {
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    ui.painter().rect(
        rect,
        CornerRadius::same(theme::RADIUS),
        theme::rgb(color),
        Stroke::new(1.0, theme::rgb(theme.border)),
        egui::StrokeKind::Inside,
    );
    response
}

/// The first letter of `label` in a rounded square: the stand-in for an
/// icon in a build without the icon set.
pub fn monogram(painter: &egui::Painter, rect: Rect, label: &str, color: Color32) {
    let letter: String = label.chars().take(1).collect();
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        letter,
        theme::font(rect.height() * 0.8),
        color,
    );
}

/// A label in the theme's title size, in Mona Sans Medium.
pub fn title(ui: &mut Ui, theme: &Palette, text: &str) -> Response {
    let font = theme::medium(ui.ctx(), theme::TITLE_SIZE);
    ui.label(
        egui::RichText::new(text)
            .font(font)
            .color(theme::rgb(theme.text)),
    )
}

/// Body text in the secondary colour, wrapping.
pub fn muted(ui: &mut Ui, theme: &Palette, text: &str) -> Response {
    ui.add(egui::Label::new(egui::RichText::new(text).color(theme::rgb(theme.text_muted))).wrap())
}

/// The keyboard focus ring, drawn only while the control has focus:
/// Material's focus indicator, a 2 px line in [`theme::focus_ink`] (which
/// clears 3:1 on every region) standing 2 px off the control, so a
/// focused control is found at a glance on any surface.
pub fn focus_ring(ui: &Ui, _theme: &Palette, response: &Response) {
    if response.has_focus() {
        ui.painter().rect_stroke(
            response.rect.expand(2.0),
            CornerRadius::same(theme::RADIUS_MD + 2),
            Stroke::new(2.0, theme::focus_ink(ui.ctx())),
            egui::StrokeKind::Outside,
        );
    }
}

/// Draws the focus ring around whichever control holds keyboard focus,
/// while the keyboard is in use: from a Tab press until the next pointer
/// press (the web's `:focus-visible` rule). Called once per frame after
/// everything else, so every hand-drawn clickable (a card, a row, a chip)
/// shows where Tab has got to without each drawing its own ring. Text
/// fields are left alone: their caret and outline already say it.
pub fn focus_visible(ctx: &egui::Context) {
    let key = egui::Id::unique("focus-visible-keyboard");
    let (tabbed, pointed) = ctx.input(|input| {
        let tabbed = input.events.iter().any(|event| {
            matches!(
                event,
                egui::Event::Key {
                    key: egui::Key::Tab,
                    pressed: true,
                    ..
                }
            )
        });
        (tabbed, input.pointer.any_pressed())
    });
    let was = ctx.data(|d| d.get_temp::<bool>(key)).unwrap_or(false);
    let on = (was || tabbed) && !pointed;
    if on != was {
        ctx.data_mut(|d| d.insert_temp(key, on));
    }
    if !on {
        return;
    }
    let Some(id) = ctx.memory(|m| m.focused()) else {
        return;
    };
    if egui::TextEdit::load_state(ctx, id).is_some() {
        return;
    }
    let Some(response) = ctx.read_response(id) else {
        return;
    };
    if !response.interact_rect.is_positive() {
        return;
    }
    ctx.layer_painter(response.layer_id).rect_stroke(
        response.rect.expand(2.0),
        CornerRadius::same(theme::RADIUS_MD + 2),
        Stroke::new(2.0, theme::focus_ink(ctx)),
        egui::StrokeKind::Outside,
    );
}

// ---------------------------------------------------------------------------
// The design system's components (see the module docs and docs/DESIGN.md).
// ---------------------------------------------------------------------------

/// The row at the top of a panel: `title` on the left, `right` flush with
/// the other end (written in the order its controls appear),
/// [`theme::PANEL_HEADER_HEIGHT`] tall with a hairline under it. Call it
/// first in the panel; see [`panel_bar`].
///
/// Selects has no bold panel titles: the title is the panel's one open tab,
/// a [`tab`] pill (12 px Medium on ink 12 %). A panel with several views
/// uses [`panel_bar`] with a [`tab_strip`] instead.
pub fn panel_header<R>(
    ui: &mut Ui,
    theme: &Palette,
    title: &str,
    right: impl FnOnce(&mut Ui) -> R,
) -> R {
    panel_bar(
        ui,
        theme,
        |ui| {
            title_pill(ui, theme, title);
        },
        right,
    )
}

/// A panel's title as an open, inert tab pill.
fn title_pill(ui: &mut Ui, theme: &Palette, title: &str) -> Response {
    let font = theme::medium(ui.ctx(), theme::PANEL_TITLE_SIZE);
    let galley = ui
        .painter()
        .layout_no_wrap(title.to_owned(), font, theme::rgb(theme.text));
    let size = Vec2::new(
        galley.size().x + (SPACE_SM + 2.0) * 2.0,
        theme::CONTROL_HEIGHT,
    );
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    ui.painter().rect_filled(
        rect,
        CornerRadius::same(theme::RADIUS),
        theme::selected_fill(theme),
    );
    ui.painter().galley(
        rect.center() - galley.size() / 2.0,
        galley,
        theme::rgb(theme.text),
    );
    response
}

/// A panel header with any content on the left (a [`tab_strip`], a menu)
/// and `right` flush with the other end: a [`Trailing`] group, laid out
/// left to right after `left`, so Tab meets the whole bar in the order it
/// reads. Write `right`'s controls in the order they appear.
///
/// Every docked panel's frame insets its contents by
/// [`theme::PANEL_INSET`]; called first in a panel, the bar bleeds back
/// across that inset (as far as the clip allows), so it sits flush with
/// the panel's top and its hairline runs edge to edge. Every panel's header
/// is therefore the same height and lines up across the workspace.
pub fn panel_bar<R>(
    ui: &mut Ui,
    theme: &Palette,
    left: impl FnOnce(&mut Ui),
    right: impl FnOnce(&mut Ui) -> R,
) -> R {
    let available = ui.available_rect_before_wrap();
    let clip = ui.clip_rect();
    let bleed = |gap: f32| gap.clamp(0.0, theme::PANEL_INSET);
    let top = available.top() - bleed(available.top() - clip.top());
    let outer = Rect::from_min_max(
        egui::pos2(
            available.left() - bleed(available.left() - clip.left()),
            top,
        ),
        egui::pos2(
            available.right() + bleed(clip.right() - available.right()),
            top + theme::PANEL_HEADER_HEIGHT,
        ),
    );
    let (_, _) = ui.allocate_exact_size(
        Vec2::new(
            available.width(),
            (outer.bottom() - available.top()).max(0.0),
        ),
        Sense::hover(),
    );
    ui.painter().hline(
        outer.x_range(),
        outer.bottom() - 0.5,
        theme::ink_line(theme),
    );
    // Selects' header: 6 px in from the panel's edges, 2 px between items.
    let pad = (SPACE_XS + 2.0).min(outer.width() / 2.0);
    let row = Rect::from_min_max(
        egui::pos2(outer.left() + pad, outer.top()),
        egui::pos2(outer.right() - pad, outer.bottom() - 1.0),
    );
    let mut bar = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(row)
            .layout(Layout::left_to_right(Align::Center)),
    );
    bar.spacing_mut().item_spacing.x = 2.0;
    left(&mut bar);
    let free = bar.available_rect_before_wrap();
    Trailing::new(ui.ctx(), bar.make_persistent_id("panel-bar-right"), free)
        .show(&mut bar, 2.0, right)
}

/// The button variants: Selects' `buttonVariants`, the ones this app uses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ButtonKind {
    /// No fill until hovered: toolbar actions, secondary actions in a
    /// header.
    Ghost,
    /// A hairline outline on a faint ink fill: the default action.
    Outline,
    /// A filled muted surface: an action that should read as a button
    /// without competing.
    Secondary,
    /// Near-white with dark text: the one main action of a dialog or bar
    /// (Export).
    Primary,
    /// The lime key colour with dark text: run, apply, send — the thing the
    /// view is for.
    Key,
    /// Red: delete, discard.
    Destructive,
}

/// A button: `kind`, an optional leading Lucide icon, and a label, drawn
/// by egui-material3's `MaterialButton` (Ghost is a text button, Outline
/// outlined, Secondary filled tonal, Primary and Key filled, Destructive
/// filled in the error colour). 28 px tall in panels, fully rounded, label
/// in Material's label-medium. An empty `label` with an icon makes a
/// square icon button.
pub fn button_with(
    ui: &mut Ui,
    theme: &Palette,
    kind: ButtonKind,
    icon: Option<char>,
    label: &str,
) -> Response {
    button_sized(ui, theme, kind, icon, label, theme::CONTROL_HEIGHT)
}

/// [`button_with`] at a given `height`: [`theme::BAR_CONTROL`] (36, the
/// top bar and dialogs), 32 (`sm`) or [`theme::CONTROL_HEIGHT`] (28,
/// `xs`, the default in panels).
pub fn button_sized(
    ui: &mut Ui,
    theme: &Palette,
    kind: ButtonKind,
    icon: Option<char>,
    label: &str,
    height: f32,
) -> Response {
    use egui_material3::MaterialButton;
    // The label is one layout job, ave's Lucide glyph and then the text in
    // Material's label-medium style, so the library's button keeps the
    // app's icons (it only knows Material Symbols by name) and lays the
    // pair out as one centred line in its own content colour.
    let mut job = egui::text::LayoutJob::default();
    let colour = Color32::PLACEHOLDER;
    if let Some(glyph) = icon {
        let size = if label.is_empty() {
            icons::SIZE
        } else {
            icons::SMALL
        };
        job.append(
            &glyph.to_string(),
            0.0,
            egui::TextFormat::simple(
                crate::gui::font::weight(ui.ctx(), crate::gui::font::ICONS, size),
                colour,
            ),
        );
    }
    if !label.is_empty() {
        let style = egui_material3::tokens::TypeRole::LabelMedium.style();
        let leading = if icon.is_some() { SPACE_SM } else { 0.0 };
        job.append(
            label,
            leading,
            egui::TextFormat {
                font_id: style.font_id(ui.ctx()),
                extra_letter_spacing: style.tracking,
                color: colour,
                ..egui::TextFormat::default()
            },
        );
    }
    let content_width = ui.painter().layout_job(job.clone()).size().x;
    let width = if label.is_empty() {
        height
    } else {
        content_width + SPACE_LG * 2.0
    };
    let button = match kind {
        ButtonKind::Ghost => MaterialButton::text(job),
        ButtonKind::Outline => MaterialButton::outlined(job),
        ButtonKind::Secondary => MaterialButton::filled_tonal(job),
        ButtonKind::Primary | ButtonKind::Key => MaterialButton::filled(job),
        ButtonKind::Destructive => MaterialButton::filled(job)
            .fill(theme::rgb(theme.danger))
            .text_color(theme::rgb(theme.text_on_danger)),
    };
    // `small` drops Material's 40 px minimum so the button fits the dense
    // rows (28 px in a panel header); the width keeps M3's 16 px sides.
    let response = ui.add(button.small().min_size(Vec2::new(width, height)));
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), label));
    super::hint::auto(&response, label);
    response
}

/// A square icon button in a filled variant (`kind`), `size` across, named
/// `label` for screen readers and its tooltip (with `keys`): the top bar's
/// Export, the composer's send. A ghost icon button is [`icon_btn`].
pub fn filled_icon_button(
    ui: &mut Ui,
    theme: &Palette,
    kind: ButtonKind,
    glyph: char,
    label: &str,
    keys: &str,
    size: f32,
) -> Response {
    let response = button_sized(ui, theme, kind, Some(glyph), "", size);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), label));
    tip(response, theme, label, keys)
}

/// A ghost button: no fill until hovered.
pub fn ghost_button(ui: &mut Ui, theme: &Palette, label: &str) -> Response {
    button_with(ui, theme, ButtonKind::Ghost, None, label)
}

/// An outline button: the default action.
pub fn outline_button(ui: &mut Ui, theme: &Palette, label: &str) -> Response {
    button_with(ui, theme, ButtonKind::Outline, None, label)
}

/// A primary button: near-white, the one main action of a bar or dialog.
pub fn primary_button(ui: &mut Ui, theme: &Palette, label: &str) -> Response {
    button_with(ui, theme, ButtonKind::Primary, None, label)
}

/// A key button: lime with dark text, the action the view is for.
pub fn key_button(ui: &mut Ui, theme: &Palette, label: &str) -> Response {
    button_with(ui, theme, ButtonKind::Key, None, label)
}

/// A ghost icon button: 28 px square, a tooltip naming it and its
/// shortcut (`keys` empty for none). Every icon-only control in the app is
/// one of these or an [`icon_toggle`].
pub fn icon_btn(ui: &mut Ui, theme: &Palette, glyph: char, label: &str, keys: &str) -> Response {
    material_icon_button(ui, theme, glyph, label, keys, None, theme::CONTROL_HEIGHT)
}

/// Gives `response` the name a screen reader says, in place of its visible
/// label: for a control whose label repeats down a list ("Draft" on every
/// row), so each says what it acts on.
pub fn accessible_name(response: &Response, name: &str) {
    if response.ctx.has_accesskit_node(response.id) {
        response
            .ctx
            .accesskit_node_builder(response.id, |node| node.set_label(name));
    }
}

/// An icon button whose tooltip is longer than its name: a help button
/// whose tooltip lists several keys. Screen readers hear the short `name`,
/// with `text` as its description, where [`icon_btn`] would read the whole
/// text out as the button's name.
pub fn help_btn(ui: &mut Ui, _theme: &Palette, glyph: char, name: &str, text: &str) -> Response {
    use egui_material3::iconbutton::{IconButtonShape, IconButtonSize, MaterialIconButton};
    let response = ui.add(
        MaterialIconButton::standard(lucide(glyph))
            .size(IconButtonSize::Custom(theme::CONTROL_HEIGHT))
            .shape(IconButtonShape::Square)
            .icon_size(icons::SIZE)
            .min_touch_target(false)
            .label(name)
            .enabled(ui.is_enabled()),
    );
    if response.hovered() {
        super::hint::set_for(&response, name, "");
    }
    if response.ctx.has_accesskit_node(response.id) {
        response.ctx.accesskit_node_builder(response.id, |node| {
            node.set_label(name);
            node.set_description(text);
        });
    }
    // Whether it showed changes nothing here: the response is returned
    // either way.
    let _ = egui_material3::MaterialTooltip::new(name).show_for_with(&response, |ui| {
        ui.label(text);
    });
    response
}

/// An icon button that shows whether what it toggles is on: Material's
/// standard toggle icon button, the icon in the primary colour when on.
/// It reports the toggled state to screen readers; the caller flips its
/// own state on `clicked`.
pub fn icon_toggle(
    ui: &mut Ui,
    theme: &Palette,
    glyph: char,
    label: &str,
    keys: &str,
    on: bool,
) -> Response {
    icon_toggle_sized(ui, theme, glyph, label, keys, on, theme::CONTROL_HEIGHT)
}

/// [`icon_toggle`] at a given square `size`: [`theme::BAR_CONTROL`] (36)
/// in the top bar and the transport, 32 in the chat header and rail.
pub fn icon_toggle_sized(
    ui: &mut Ui,
    theme: &Palette,
    glyph: char,
    label: &str,
    keys: &str,
    on: bool,
    size: f32,
) -> Response {
    material_icon_button(ui, theme, glyph, label, keys, Some(on), size)
}

/// A Lucide `glyph` as an egui-material3 icon, drawn from the app's icon
/// family.
#[must_use]
pub fn lucide(glyph: char) -> egui_material3::Icon {
    egui_material3::Icon::glyph(
        glyph,
        egui::FontFamily::Name(crate::gui::font::ICONS.into()),
    )
}

/// egui-material3's standard icon button, square-cornered, `size` across,
/// drawing the Lucide `glyph`: a toggle when `on` is given. ave's rows are
/// dense and pointer-driven, so the button takes exactly its square (no
/// 48 dp touch target overlapping its neighbours), and its glyph is the
/// app's 16 px Lucide size.
fn material_icon_button(
    ui: &mut Ui,
    theme: &Palette,
    glyph: char,
    label: &str,
    keys: &str,
    on: Option<bool>,
    size: f32,
) -> Response {
    use egui_material3::iconbutton::{IconButtonShape, IconButtonSize, MaterialIconButton};
    let enabled = ui.is_enabled();
    let mut selected = on.unwrap_or(false);
    let mut button = MaterialIconButton::standard(lucide(glyph))
        .size(IconButtonSize::Custom(size))
        .shape(IconButtonShape::Square)
        .icon_size(icons::SIZE.min(size))
        .min_touch_target(false)
        .label(label)
        .enabled(enabled);
    if on.is_some() {
        button = button.toggleable(&mut selected);
    }
    let response = ui.add(button);
    tip(response, theme, label, keys)
}

/// One button of a [`toggle_group`].
#[derive(Clone, Debug)]
pub struct GroupToggle<'a> {
    /// Its icon.
    pub glyph: char,
    /// What it does, for the tooltip and screen readers.
    pub label: &'a str,
    /// Its keys, as `kbd` chips in the tooltip (may be empty).
    pub keys: String,
    /// Whether it is on.
    pub on: bool,
}

/// Icon toggles that belong together (the top bar's panel switches) as one
/// control, `height` tall: a muted track, as [`segmented`]'s, with each
/// toggle that is on lit by a [`theme::selected_fill`] pill inside it, and
/// Material's state layer for hover and press. Unlike a row of
/// [`icon_toggle_sized`], neighbours that are both on stay two shapes.
/// Returns the index of the toggle clicked this frame, if any.
pub fn toggle_group(
    ui: &mut Ui,
    theme: &Palette,
    items: &[GroupToggle<'_>],
    height: f32,
) -> Option<usize> {
    let pad = 2.0;
    let cell = height - pad * 2.0;
    let count = items.len() as f32;
    let (track, _) = ui.allocate_exact_size(
        Vec2::new(cell * count + pad * (count + 1.0), height),
        Sense::hover(),
    );
    ui.painter().rect_filled(
        track,
        CornerRadius::same(theme::RADIUS_MD),
        theme::popover_fill(theme),
    );
    let mut clicked = None;
    for (index, item) in items.iter().enumerate() {
        let x = track.left() + pad + (cell + pad) * index as f32;
        let rect = Rect::from_min_size(egui::pos2(x, track.top() + pad), Vec2::splat(cell));
        let id = ui.scope_id().with(("toggle-group", item.label));
        let response = ui.interact(rect, id, Sense::click());
        response.widget_info(|| {
            egui::WidgetInfo::selected(egui::Role::Button, ui.is_enabled(), item.on, item.label)
        });
        let lift = hover_t(ui, id, response.hovered());
        let lit = fade(ui.ctx(), id.with("on"), item.on);
        let painter = ui.painter();
        let radius = CornerRadius::same(theme::RADIUS);
        // On: a lighter pill, so a row of open panels reads as lit, not as
        // a row of holes; off: the bare track.
        if lit > 0.0 {
            painter.rect_filled(
                rect,
                radius,
                theme::selected_fill(theme).gamma_multiply(lit),
            );
        }
        state_layer(painter, theme, &response, rect, radius);
        let rest = if item.on {
            theme.text
        } else {
            theme.text_muted
        };
        icons::paint(
            painter,
            rect,
            item.glyph,
            icons::SIZE,
            blend(rest, theme.text, lift),
        );
        focus_ring(ui, theme, &response);
        if tip(response, theme, item.label, &item.keys).clicked() {
            clicked = Some(index);
        }
    }
    clicked
}

/// A ghost dropdown trigger: `label` in 12 px Medium, muted until hovered
/// (or `open`), and a trailing chevron, 28 px tall, 8 px corners. Hand the
/// response to `egui::Popup::menu` for its menu. `tooltip` names it.
pub fn dropdown_button(
    ui: &mut Ui,
    theme: &Palette,
    label: &str,
    tooltip: &str,
    open: bool,
) -> Response {
    let font = theme::medium(ui.ctx(), theme::BODY_SIZE);
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_owned(), font, Color32::PLACEHOLDER);
    let width = galley.size().x + icons::SMALL + SPACE_XS + SPACE_SM * 2.0;
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(width, theme::CONTROL_HEIGHT), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, tooltip));
    let lift = hover_t(ui, response.id, response.hovered());
    paint_ghost(ui, theme, rect, open, &response, theme::RADIUS_MD);
    let ink = if open {
        theme::rgb(theme.text)
    } else {
        blend(theme.text_muted, theme.text, lift)
    };
    let text_pos = egui::pos2(
        rect.left() + SPACE_SM,
        rect.center().y - galley.size().y / 2.0,
    );
    ui.painter().galley(text_pos, galley, ink);
    let slot = Rect::from_center_size(
        egui::pos2(
            rect.right() - SPACE_SM - icons::SMALL / 2.0,
            rect.center().y,
        ),
        Vec2::splat(icons::SMALL),
    );
    icons::paint(ui.painter(), slot, icons::CHEVRON_DOWN, icons::SMALL, ink);
    focus_ring(ui, theme, &response);
    tip(response, theme, tooltip, "")
}

/// A borderless toolbar row under a panel header (Selects' Project
/// toolbar): `height` tall, 2 px between items. `right` sits flush with
/// the far end (a [`Trailing`] group, in the width it took last frame, so
/// it always fits); `left` gets what is left, left to right, clipped short
/// of it. Both sides are laid out left to right, `left` first, so the
/// keyboard's Tab meets the row in the order it reads: write `right`'s
/// controls in the order they appear. Both sides are handed `cx`, whatever
/// they both need to change.
pub fn toolbar_row<C>(
    ui: &mut Ui,
    height: f32,
    cx: &mut C,
    left: impl FnOnce(&mut Ui, &mut C),
    right: impl FnOnce(&mut Ui, &mut C),
) {
    let width = ui
        .available_width()
        .min(ui.clip_rect().right() - ui.cursor().left());
    let (row, slot) = ui.allocate_exact_size(Vec2::new(width.max(0.0), height), Sense::hover());
    let tail = Trailing::new(ui.ctx(), slot.id.with("toolbar-right-width"), row);
    let end = if tail.width() > 0.0 {
        tail.left() - SPACE_XS
    } else {
        row.right()
    };
    let head_rect = Rect::from_min_max(row.min, egui::pos2(end.max(row.left()), row.bottom()));
    let mut head = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(head_rect)
            .layout(Layout::left_to_right(Align::Center)),
    );
    head.set_clip_rect(head_rect.intersect(ui.clip_rect()));
    head.spacing_mut().item_spacing.x = 2.0;
    left(&mut head, cx);
    tail.show(ui, 2.0, |ui| right(ui, cx));
}

/// A group of controls flush with the right end of a row, laid out left to
/// right, so the keyboard's Tab meets them in the order they are read
/// (egui's Tab order is the order controls are drawn in, and a right-to-left
/// layout would draw the rightmost first). The group sits in the width it
/// took last frame, remembered under its id; when that changes, the frame
/// is laid out again before it is shown, so the group never visibly jumps.
///
/// Make one with [`Trailing::new`] before drawing what sits to its left
/// (which can stop short of [`Trailing::left`]), then draw the group with
/// [`Trailing::show`].
#[derive(Clone, Copy, Debug)]
pub struct Trailing {
    /// Where its width is remembered between frames.
    id: egui::Id,
    /// The row it ends.
    row: Rect,
    /// Its width last frame, at most the row's.
    width: f32,
}

impl Trailing {
    /// The right end of `row`, for a group whose width is remembered under
    /// `id`.
    pub fn new(ctx: &egui::Context, id: egui::Id, row: Rect) -> Self {
        let width = ctx
            .data(|d| d.get_temp::<f32>(id))
            .unwrap_or(0.0)
            .clamp(0.0, row.width().max(0.0));
        Self { id, row, width }
    }

    /// The group's width last frame (0 before it has been drawn, or when it
    /// held nothing).
    pub fn width(&self) -> f32 {
        self.width
    }

    /// Where the group starts: what sits to its left ends here.
    pub fn left(&self) -> f32 {
        self.row.right() - self.width
    }

    /// Draws the group: `add` lays its controls out left to right, in the
    /// order they appear, `gap` apart, centred on the row. The `Ui` it gets
    /// spans the whole row, so `ui.max_rect().width()` is the room the row
    /// has, for a group that drops what does not fit.
    pub fn show<R>(self, ui: &mut Ui, gap: f32, add: impl FnOnce(&mut Ui) -> R) -> R {
        self.show_aligned(ui, gap, Align::Center, add).0
    }

    /// [`show`](Self::show) with the controls aligned `cross` on the row;
    /// also returns the rect the group took.
    pub fn show_aligned<R>(
        self,
        ui: &mut Ui,
        gap: f32,
        cross: Align,
        add: impl FnOnce(&mut Ui) -> R,
    ) -> (R, Rect) {
        let mut group = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(self.row)
                .layout(Layout::left_to_right(cross)),
        );
        group.spacing_mut().item_spacing.x = gap;
        group.add_space(self.row.width() - self.width);
        let start = group.cursor().left();
        let inner = add(&mut group);
        let taken = group.min_rect();
        let used = (taken.right() - start).max(0.0);
        if (used - self.width).abs() > 0.5 {
            ui.ctx().data_mut(|d| d.insert_temp(self.id, used));
            ui.ctx()
                .request_discard("a right-aligned group changed width");
        }
        let rect = Rect::from_min_max(egui::pos2(start, taken.top()), taken.max);
        (inner, rect)
    }
}

/// Lays `add` out flush with the right end of the row `ui` is filling, a
/// [`Trailing`] group named `salt` among the row's groups: the drop-in for
/// `ui.with_layout(Layout::right_to_left(Align::Center), ..)` in a
/// horizontal row, with the controls written in the order they appear, so
/// Tab meets them that way. Like that layout, it takes the rest of the row.
pub fn trailing<R>(ui: &mut Ui, salt: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    trailing_aligned(ui, salt, Align::Center, add)
}

/// The rest of the row `ui` is filling, split: `lead` fills it from the
/// left, short of a [`Trailing`] group named `salt` that `trail` lays out
/// flush with the right end. Both are drawn left to right, `lead` first,
/// so Tab meets the row as it reads: the drop-in for a right-to-left group
/// with a left-to-right one inside it that takes what is left.
pub fn split_row<A, B>(
    ui: &mut Ui,
    salt: &str,
    lead: impl FnOnce(&mut Ui) -> A,
    trail: impl FnOnce(&mut Ui) -> B,
) -> (A, B) {
    let free = ui.available_rect_before_wrap();
    let gap = ui.spacing().item_spacing.x;
    let group = Trailing::new(ui.ctx(), ui.make_persistent_id(salt), free);
    let lead_rect = Rect::from_min_max(
        free.min,
        egui::pos2((group.left() - gap).max(free.left()), free.bottom()),
    );
    let a = ui
        .scope_builder(
            egui::UiBuilder::new()
                .max_rect(lead_rect)
                .layout(Layout::left_to_right(Align::Center)),
            lead,
        )
        .inner;
    let (b, taken) = group.show_aligned(ui, gap, Align::Center, trail);
    if taken.is_positive() {
        ui.advance_cursor_after_rect(taken);
    }
    (a, b)
}

/// [`trailing`] with the controls aligned `cross` on the row (`Align::Min`
/// to hang them from its top).
pub fn trailing_aligned<R>(
    ui: &mut Ui,
    salt: &str,
    cross: Align,
    add: impl FnOnce(&mut Ui) -> R,
) -> R {
    let free = ui.available_rect_before_wrap();
    let gap = ui.spacing().item_spacing.x;
    let group = Trailing::new(ui.ctx(), ui.make_persistent_id(salt), free);
    let (inner, taken) = group.show_aligned(ui, gap, cross, add);
    let rest = Rect::from_min_max(
        egui::pos2(free.left(), taken.top()),
        egui::pos2(free.right(), taken.bottom()),
    );
    if rest.is_positive() {
        ui.advance_cursor_after_rect(rest);
    }
    inner
}

/// The glass recipe as a frame, for anything floating over footage:
/// [`theme::glass_fill`], a white-10 % hairline, 12 px corners, 4 px inset
/// (Selects' glass island).
pub fn glass_frame(theme: &Palette) -> egui::Frame {
    egui::Frame::new()
        .fill(theme::glass_fill(theme))
        .stroke(theme::ink_line(theme))
        .corner_radius(CornerRadius::same(theme::RADIUS_ISLAND))
        .inner_margin(theme::margin(SPACE_XS))
}

/// Which side of a [`glass_button`] its icon sits on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IconSide {
    /// Icon, then label (a button in a left corner).
    Leading,
    /// Label, then icon (a button in a right corner).
    Trailing,
}

/// A floating glass button with an icon and a label, painted at `at`
/// (its top-left corner, or its top-right with [`IconSide::Trailing`]):
/// what stands in for a folded panel over the viewer. 14 px Medium,
/// 8 x 10 padding, 12 px corners, ink 10 % on hover.
pub fn glass_button(
    ui: &mut Ui,
    theme: &Palette,
    at: egui::Pos2,
    glyph: char,
    label: &str,
    side: IconSide,
    keys: &str,
) -> Response {
    let font = theme::medium(ui.ctx(), theme::LARGE_SIZE);
    let ink = theme::rgb(theme.text);
    let galley = ui.painter().layout_no_wrap(label.to_owned(), font, ink);
    let size = Vec2::new(
        galley.size().x + icons::SIZE + SPACE_SM + (SPACE_SM + 2.0) * 2.0,
        galley.size().y.max(icons::SIZE) + SPACE_SM * 2.0,
    );
    let rect = match side {
        IconSide::Leading => Rect::from_min_size(at, size),
        IconSide::Trailing => Rect::from_min_size(at - Vec2::new(size.x, 0.0), size),
    };
    let id = ui.scope_id().with(("glass", label));
    let response = ui.interact(rect, id, Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
    let painter = ui.painter();
    painter.rect(
        rect,
        CornerRadius::same(theme::RADIUS_ISLAND),
        theme::glass_fill(theme),
        theme::ink_line(theme),
        egui::StrokeKind::Inside,
    );
    state_layer(
        painter,
        theme,
        &response,
        rect,
        CornerRadius::same(theme::RADIUS_ISLAND),
    );
    let inner = rect.shrink2(Vec2::new(SPACE_SM + 2.0, 0.0));
    let (icon_x, text_x) = match side {
        IconSide::Leading => (inner.left(), inner.left() + icons::SIZE + SPACE_SM),
        IconSide::Trailing => (inner.right() - icons::SIZE, inner.left()),
    };
    let slot = Rect::from_min_size(
        egui::pos2(icon_x, rect.center().y - icons::SIZE / 2.0),
        Vec2::splat(icons::SIZE),
    );
    icons::paint(painter, slot, glyph, icons::SIZE, ink);
    painter.galley(
        egui::pos2(text_x, rect.center().y - galley.size().y / 2.0),
        galley,
        ink,
    );
    focus_ring(ui, theme, &response);
    tip(
        response,
        theme,
        &format!("Show the {}", label.to_lowercase()),
        keys,
    )
}

/// Says why a control is disabled: `reason` as its tooltip while it is
/// disabled (an enabled control keeps its own), and in the status bar's
/// hint while the pointer is over it. A greyed-out control with no reason
/// leaves the user guessing what to do first.
pub fn why_disabled(response: Response, reason: &str) -> Response {
    if !response.enabled() && response.contains_pointer() {
        super::hint::set_for(&response, reason, "");
    }
    response.on_disabled_hover_text(reason)
}

/// A tooltip on `response`: `label`, then `keys` as [`kbd`] chips when
/// there are any, in Material's plain tooltip. Put hints here, not in a
/// line of text under a control. The tooltip takes its colours from the
/// Material theme, so the palette is not read.
pub fn tip(response: Response, _theme: &Palette, label: &str, keys: &str) -> Response {
    if label.is_empty() {
        return response;
    }
    if response.hovered() {
        super::hint::set_for(&response, label, keys);
    }
    let name = if keys.is_empty() {
        label.to_owned()
    } else {
        format!("{label} ({keys})")
    };
    super::hint::name_for_screen_readers(&response, &name);
    // Whether it showed changes nothing here: the response is returned
    // either way.
    let _ = egui_material3::MaterialTooltip::new(name).show_for_with(&response, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = SPACE_SM;
            ui.label(label);
            if !keys.is_empty() {
                let ink = ui.visuals().text_color();
                kbd_in(ui, keys, ink);
            }
        });
    });
    response
}

/// A plain tooltip that follows the pointer across `response`, for wide
/// targets where what it says depends on where the pointer is (a
/// timeline, a transport): Material's plain tooltip anchored to the
/// pointer. `name` is what screen readers are told; `add_contents` lays
/// out the text, in the tooltip's own ink ([`egui::Visuals::text_color`]).
pub fn pointer_tip(response: &Response, name: &str, add_contents: impl FnOnce(&mut Ui)) {
    // Whether it showed changes nothing for the caller.
    let _ = egui_material3::MaterialTooltip::new(name)
        .anchor(egui_material3::TooltipAnchor::Pointer)
        .show_for_with(response, add_contents);
}
/// A rich tooltip on `response`: Material's rich tooltip (the raised
/// surface container) holding whatever `add_contents` lays out, for a
/// preview with several lines. `name` is what screen readers are told.
/// Like egui's tooltips it closes when the pointer leaves the control.
pub fn rich_tip(response: Response, name: &str, add_contents: impl FnOnce(&mut Ui)) -> Response {
    // Neither the tooltip's response nor the content's return value is
    // needed: it has no actions.
    let _ = egui_material3::RichTooltip::new(name)
        .persistent(false)
        .show_for_with(&response, add_contents);
    response
}

/// A keyboard shortcut as chips: `Ctrl+Shift+R` becomes three, one per
/// key; anything with a space in it (`Space / K`) stays one chip.
pub fn kbd(ui: &mut Ui, theme: &Palette, keys: &str) -> Response {
    kbd_in(ui, keys, theme::rgb(theme.text_muted))
}

/// [`kbd`] in `ink`, the chips tinted from it: on the inverse surface of a
/// tooltip the palette's muted ink would not show.
fn kbd_in(ui: &mut Ui, keys: &str, ink: Color32) -> Response {
    let parts: Vec<&str> = if keys.contains(' ') || keys.len() == 1 {
        vec![keys]
    } else {
        keys.split('+').filter(|part| !part.is_empty()).collect()
    };
    let font = theme::medium(ui.ctx(), theme::TINY_SIZE);
    let gap = 2.0;
    let galleys: Vec<_> = parts
        .into_iter()
        .map(|part| {
            ui.painter()
                .layout_no_wrap(part.to_owned(), font.clone(), ink)
        })
        .collect();
    let widths: Vec<f32> = galleys
        .iter()
        .map(|galley| (galley.size().x + SPACE_SM).max(SPACE_LG + 2.0))
        .collect();
    let total = widths.iter().sum::<f32>() + gap * widths.len().saturating_sub(1) as f32;
    // One allocation, chips painted left to right inside it: in a
    // right-to-left row, separate allocations would reverse the keys.
    let (rect, response) = ui.allocate_exact_size(Vec2::new(total, SPACE_LG + 2.0), Sense::hover());
    let mut x = rect.left();
    for (galley, width) in galleys.into_iter().zip(widths) {
        let chip = Rect::from_min_size(egui::pos2(x, rect.top()), Vec2::new(width, rect.height()));
        x += width + gap;
        ui.painter().rect(
            chip,
            CornerRadius::same(4),
            ink.gamma_multiply(0.12),
            Stroke::new(1.0, ink.gamma_multiply(0.2)),
            egui::StrokeKind::Inside,
        );
        ui.painter()
            .galley(chip.center() - galley.size() / 2.0, galley, ink);
    }
    response
}

/// Views of one panel (Shots / People / Music): Material secondary tabs,
/// the open one underlined in primary. Returns whether the choice changed.
pub fn tab_strip<T: PartialEq + Copy>(
    ui: &mut Ui,
    _theme: &Palette,
    current: &mut T,
    items: &[(T, &str)],
) -> bool {
    // Material's secondary tabs (an on-surface label and a primary
    // underline on the open one), each as wide as its label, on the
    // header's own fill and without the bar's divider (the header has its
    // hairline). Even in its content layout the library claims the whole
    // row, so it gets a box exactly as wide as its tabs, and the header
    // keeps its other controls.
    use egui_material3::tabs::{TAB_HORIZONTAL_PADDING, TabLayout};
    if items.is_empty() {
        return false;
    }
    let style = egui_material3::tokens::TypeRole::TitleSmall.style();
    let font = style.font_id(ui.ctx());
    let width: f32 = items
        .iter()
        .map(|&(_, label)| {
            ui.painter()
                .layout_no_wrap(label.to_owned(), font.clone(), Color32::PLACEHOLDER)
                .size()
                .x
                + TAB_HORIZONTAL_PADDING * 2.0
        })
        .sum();
    let height = theme::CONTROL_HEIGHT + SPACE_XS;
    let before = items.iter().position(|&(value, _)| value == *current);
    let mut index = before.unwrap_or(0);
    let salt = items
        .iter()
        .map(|&(_, label)| label)
        .collect::<Vec<_>>()
        .join("|");
    let tabs = items.iter().fold(
        egui_material3::MaterialTabs::secondary(&mut index)
            .id_salt(salt)
            .layout(TabLayout::Content)
            .transparent()
            .divider(false)
            .height(height),
        |tabs, &(_, label)| tabs.tab(label),
    );
    ui.allocate_ui(Vec2::new(width, height), |ui| {
        ui.set_width(width);
        ui.add(tabs)
    });
    match items.get(index) {
        Some(&(value, _)) if Some(index) != before => {
            *current = value;
            true
        }
        Some(_) | None => false,
    }
}

/// A segmented control: Material's segmented button at its densest (28 px,
/// the height of the controls around it), connected outlined segments with
/// the chosen one in the secondary container, no check mark. For a mode or
/// a small option set. Returns whether the choice changed.
pub fn segmented<T: PartialEq + Copy>(
    ui: &mut Ui,
    theme: &Palette,
    current: &mut T,
    items: &[(T, &str)],
) -> bool {
    segmented_gated(ui, theme, current, items, |_| None)
}

/// [`segmented`] with options that cannot be picked: `off` gives the reason
/// an option is unavailable (`None`: available). An unavailable option is
/// drawn faint, does not take a click, and says why on hover.
pub fn segmented_gated<T: PartialEq + Copy>(
    ui: &mut Ui,
    _theme: &Palette,
    current: &mut T,
    items: &[(T, &str)],
    off: impl Fn(T) -> Option<String>,
) -> bool {
    use egui_material3::{Segment, SegmentedButton};
    if items.is_empty() {
        return false;
    }
    let before = items.iter().position(|&(value, _)| value == *current);
    let mut index = before;
    let group = items
        .iter()
        .map(|&(_, label)| label)
        .collect::<Vec<_>>()
        .join(" / ");
    let reasons: Vec<Option<String>> = items.iter().map(|&(value, _)| off(value)).collect();
    let button = items.iter().zip(&reasons).fold(
        SegmentedButton::single_optional(&mut index)
            .id_salt(group.clone())
            .label(group.clone())
            .density(-3)
            .show_check(false),
        |button, (&(_, label), why)| {
            button.segment(match why {
                Some(why) => Segment::new(label).enabled(false).hover_text(why.clone()),
                None => Segment::new(label),
            })
        },
    );
    let shown = button.show(ui);
    // The status bar names what a segment does, or why it is off.
    for ((segment, &(_, label)), why) in shown.segments.iter().zip(items).zip(&reasons) {
        match why {
            Some(why) if segment.hovered() => super::hint::set(ui.ctx(), why, ""),
            Some(_) => {}
            None => super::hint::auto(segment, label),
        }
    }
    match index.and_then(|i| items.get(i)) {
        Some(&(value, _)) if index != before => {
            *current = value;
            true
        }
        Some(_) | None => false,
    }
}

/// The colour a [`pill`] takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    /// Ink: a count, a neutral status.
    Neutral,
    /// The key colour: new, on, the thing to notice.
    Key,
    /// Passed, ready.
    Success,
    /// Needs a look.
    Warning,
    /// Failed, blocked.
    Danger,
}

/// A badge: short text on its tone's container colour, drawn as
/// Material's labelled badge. Success and warning are egui-material3's
/// theme-harmonised extended colours, danger the error container, key the
/// primary container, neutral the highest surface container.
pub fn pill(ui: &mut Ui, _theme: &Palette, text: &str, tone: Tone) -> Response {
    use egui_material3::tokens::ColorRole;
    let scheme = egui_material3::MaterialTheme::of(ui.ctx());
    let roles = |fill: ColorRole, ink: ColorRole| (scheme.color(fill), scheme.color(ink));
    let (fill, ink) = match tone {
        Tone::Neutral => roles(
            ColorRole::SurfaceContainerHighest,
            ColorRole::OnSurfaceVariant,
        ),
        Tone::Key => roles(ColorRole::PrimaryContainer, ColorRole::OnPrimaryContainer),
        Tone::Success => {
            let group = scheme.success();
            (group.color_container, group.on_color_container)
        }
        Tone::Warning => {
            let group = scheme.warning();
            (group.color_container, group.on_color_container)
        }
        Tone::Danger => roles(ColorRole::ErrorContainer, ColorRole::OnErrorContainer),
    };
    // Material's labelled badge (16 px, label-small, fully rounded) in the
    // tone's tint, inline rather than pinned to a corner.
    let response = ui.add(
        egui_material3::MaterialBadge::new(text)
            .color(egui_material3::BadgeColor::Custom(fill, ink))
            .description(text),
    );
    // Name it as text, so a screen reader reads the status.
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, text));
    response
}

/// Nothing to show, as Selects says it: a quiet centred column (12 px
/// gaps, 24 px side padding) of a muted icon, the title in 12 px Medium
/// muted text, the hint under it at 70 %, and `actions` (buttons) below.
/// Use it for every empty list, panel and page instead of a line of muted
/// text; pass `""` for no hint and `|_| {}` for no action.
pub fn empty_state(
    ui: &mut Ui,
    theme: &Palette,
    glyph: char,
    title: &str,
    hint: &str,
    actions: impl FnOnce(&mut Ui),
) {
    let area = ui.available_rect_before_wrap();
    let id = ui.scope_id().with(("empty-state", title));
    // The content's height, measured last frame, centres it this frame.
    let last: f32 = ui.data(|data| data.get_temp(id)).unwrap_or(160.0);
    let top = area.top() + ((area.height() - last) / 2.0).max(SPACE_LG);
    let width = (area.width() - theme::SPACE_XL * 2.0).clamp(0.0, 320.0);
    let column = Rect::from_min_size(
        egui::pos2(area.center().x - width / 2.0, top),
        Vec2::new(width, area.height()),
    );
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(column)
            .layout(Layout::top_down(Align::Center)),
    );
    child.spacing_mut().item_spacing.y = SPACE_XS;
    let muted = theme::rgb(theme.text_muted);
    icons::icon(
        &mut child,
        glyph,
        icons::LARGE - 4.0,
        muted.gamma_multiply(0.7),
    );
    child.add_space(SPACE_SM);
    let title_font = theme::medium(child.ctx(), theme::BODY_SIZE);
    child.label(egui::RichText::new(title).font(title_font).color(muted));
    if !hint.is_empty() {
        child.add(
            egui::Label::new(
                egui::RichText::new(hint)
                    .line_height(Some(SPACE_LG + SPACE_XS))
                    .color(muted.gamma_multiply(0.7)),
            )
            .wrap()
            .halign(Align::Center),
        );
    }
    child.add_space(SPACE_SM);
    child.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = SPACE_SM;
        actions(ui);
    });
    let used = child.min_rect().height();
    ui.data_mut(|data| data.insert_temp(id, used));
    ui.advance_cursor_after_rect(area);
}

/// A single-line field filling the row: Material's outlined text field
/// at its densest (32 px, no floating label), `hint` as the placeholder.
pub fn text_field(ui: &mut Ui, _theme: &Palette, text: &mut String, hint: &str) -> Response {
    input(text)
        .placeholder(hint)
        .fill_width(true)
        .show(ui)
        .response
}

/// Material's outlined text field at its densest (32 px, no floating
/// label: a `label` becomes the placeholder unless one is set, and stays
/// the accessible name), for forms and dialogs. Finish it with `.show(ui)`.
pub fn input(text: &mut String) -> egui_material3::MaterialInput<'_> {
    egui_material3::MaterialInput::outlined(text).compact(true)
}

/// Material's outlined number field at its densest (32 px), named `label`
/// for screen readers: drag it sideways, step it with Up and Down, or type.
/// Finish it with `ui.add(..)`.
pub fn number<'a, N: egui::emath::Numeric>(
    value: &'a mut N,
    label: &str,
) -> egui_material3::MaterialNumberField<'a, N> {
    egui_material3::MaterialNumberField::new(value)
        .label(label)
        .compact(true)
}

/// Material's outlined text field `height` tall for a row too short for
/// [`input`]'s 32 px: the 28 and 24 dp desktop densities (or that height
/// exactly), with 14 px text in a field as tall as [`theme::BAR_CONTROL`]
/// and 12 px in a shorter one. A dense field paints no floating label: a
/// `label` becomes the placeholder and stays the accessible name. Finish
/// it with `.show(ui)`.
pub fn dense_input(text: &mut String, height: f32) -> egui_material3::MaterialInput<'_> {
    let field = egui_material3::MaterialInput::outlined(text);
    let field = if (height - egui_material3::input::DESKTOP_DENSITY_28).abs() < 0.5 {
        field.density(-4)
    } else if (height - egui_material3::input::DESKTOP_DENSITY_24).abs() < 0.5 {
        field.density(-5)
    } else {
        field.height(height)
    };
    let size = if height >= theme::BAR_CONTROL {
        theme::LARGE_SIZE
    } else {
        theme::BODY_SIZE
    };
    field.font(theme::font(size))
}

/// [`dense_input`] placed at `rect` (a 24 or 28 px header or toolbar row,
/// the top bar), `hint` as its placeholder and accessible name, optionally
/// led by a Lucide icon. Returns the text's response.
pub fn field_frame(
    ui: &mut Ui,
    _theme: &Palette,
    rect: Rect,
    text: &mut String,
    hint: &str,
    leading: Option<char>,
) -> Response {
    let mut field = dense_input(text, rect.height())
        .label(hint)
        .width(rect.width());
    if let Some(glyph) = leading {
        field = field.leading_icon(lucide(glyph));
    }
    ui.scope_builder(
        egui::UiBuilder::new()
            .max_rect(rect)
            .layout(Layout::left_to_right(Align::Center)),
        |ui| field.show(ui).response,
    )
    .inner
}
/// The id a [`menu`] anchored to `anchor` keeps its open state under,
/// unless it is given one with [`Menu::id`].
#[must_use]
pub fn menu_id(anchor: &Response) -> egui::Id {
    anchor.id.with("material-menu")
}

/// Whether the [`menu`] with this id is open (to draw its anchor pressed).
#[must_use]
pub fn menu_is_open(ctx: &egui::Context, id: egui::Id) -> bool {
    ctx.data(|d| d.get_temp::<bool>(id.with("open")))
        .unwrap_or(false)
}

/// Opens the [`menu`] with this id if it is closed, closes it if open.
pub fn toggle_menu(ctx: &egui::Context, id: egui::Id) {
    let open = menu_is_open(ctx, id);
    ctx.data_mut(|d| d.insert_temp(id.with("open"), !open));
}

/// A Material 3 menu anchored to a control: the drop-in for
/// `egui::Popup::menu`. A click on the anchor opens and closes it; it
/// closes on a click outside, on Escape, and (by default) when an entry
/// inside is clicked. Build its content with ave's rows ([`menu_item`],
/// [`menu_heading`], [`menu_separator`]) and nest submenus with
/// [`submenu`].
pub fn menu(anchor: &Response) -> Menu<'_> {
    Menu {
        anchor,
        id: menu_id(anchor),
        width: None,
        gap: SPACE_XS,
        above: false,
        end: false,
        close: egui::PopupCloseBehavior::CloseOnClick,
    }
}

/// A menu being built; see [`menu`].
#[must_use = "show it with `.show(...)`"]
pub struct Menu<'a> {
    /// The control it opens from.
    anchor: &'a Response,
    /// Where its open state lives.
    id: egui::Id,
    /// A fixed width, or the content's own within Material's 112–280.
    width: Option<f32>,
    /// The space between the anchor and the menu.
    gap: f32,
    /// Opens above the anchor rather than below.
    above: bool,
    /// Lines up with the anchor's end edge rather than its start.
    end: bool,
    /// What clicks close it.
    close: egui::PopupCloseBehavior,
}

impl Menu<'_> {
    /// Keeps the open state under `id` (read it with [`menu_is_open`]).
    pub fn id(mut self, id: egui::Id) -> Self {
        self.id = id;
        self
    }

    /// A fixed width.
    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    /// The space between the anchor and the menu.
    pub fn gap(mut self, gap: f32) -> Self {
        self.gap = gap;
        self
    }

    /// Where it opens: above the anchor (`egui::RectAlign::TOP_START` or
    /// `TOP_END`) or below it (any other), at the start or end edge.
    pub fn align(mut self, align: egui::RectAlign) -> Self {
        self.above = align == egui::RectAlign::TOP_START || align == egui::RectAlign::TOP_END;
        self.end = align == egui::RectAlign::TOP_END || align == egui::RectAlign::BOTTOM_END;
        self
    }

    /// What clicks close it (default: any click inside or outside).
    pub fn close_behavior(mut self, close: egui::PopupCloseBehavior) -> Self {
        self.close = close;
        self
    }

    /// Shows it while open; the content's value while it is.
    pub fn show<R>(self, add_contents: impl FnOnce(&mut Ui) -> R) -> Option<R> {
        use egui_material3::menu::{Corner, MenuStyle};
        let ctx = self.anchor.ctx.clone();
        let key = self.id.with("open");
        let mut open = ctx.data(|d| d.get_temp::<bool>(key)).unwrap_or(false);
        // Opened from the keyboard (Enter or Space on its button), the
        // library puts the focus on the first entry, and hands it back to
        // the button however the menu closes.
        if self.anchor.clicked() {
            open = !open;
        }
        let (anchor_corner, menu_corner) = match (self.above, self.end) {
            (false, false) => (Corner::BottomLeft, Corner::TopLeft),
            (false, true) => (Corner::BottomRight, Corner::TopRight),
            (true, false) => (Corner::TopLeft, Corner::BottomLeft),
            (true, true) => (Corner::TopRight, Corner::BottomRight),
        };
        let style = MenuStyle {
            background_color: Some(theme::surface(&ctx, theme::Surface::Overlay)),
            min_width: self.width,
            max_width: self.width,
            ..MenuStyle::default()
        };
        let shown = egui_material3::MaterialMenu::new(self.id, &mut open)
            .anchor_rect(self.anchor.rect)
            .anchor_corner(anchor_corner)
            .menu_corner(menu_corner)
            .y_offset(if self.above { -self.gap } else { self.gap })
            .close_behavior(self.close)
            .style(style)
            .show_with(&ctx, add_contents);
        ctx.data_mut(|d| d.insert_temp(key, open));
        shown.map(|inner| inner.inner)
    }
}

/// A Material 3 context menu on `response`, opened by a secondary click,
/// or by the Menu key or Shift+F10 while `response` has the focus: the
/// drop-in for `Response::context_menu`. Opened from the keyboard, the
/// library puts the focus on its first entry, so the arrows and Enter work
/// in it at once, and closing hands the focus back.
pub fn context_menu<R>(response: &Response, add_contents: impl FnOnce(&mut Ui) -> R) -> Option<R> {
    let style = egui_material3::menu::MenuStyle {
        background_color: Some(theme::surface(&response.ctx, theme::Surface::Overlay)),
        ..egui_material3::menu::MenuStyle::default()
    };
    egui_material3::MaterialMenu::context(context_menu_id(response))
        .style(style)
        .show_context_with(response, add_contents)
        .map(|inner| inner.inner)
}

/// Opens [`context_menu`] on `response` from code, its top-left corner at
/// `at`: for a control that decides from the keyboard what the menu is
/// about (the selected shot on a track) and opens it under that. It shows
/// when the control's `context_menu` is next drawn (this frame, when that
/// comes later in it); opened while the control has the focus, it starts
/// on its first entry and hands the focus back on closing.
pub fn open_context_menu(response: &Response, at: egui::Pos2) {
    egui_material3::MaterialMenu::open_context_at(&response.ctx, context_menu_id(response), at);
}

/// Where [`context_menu`] on `response` keeps its state.
fn context_menu_id(response: &Response) -> egui::Id {
    response.id.with("material-context")
}

/// A row in a menu that opens a nested Material 3 submenu (on hover, a
/// click, Enter or the Right arrow): the drop-in for `ui.menu_button`.
/// Returns the row's response.
pub fn submenu<R>(
    ui: &mut Ui,
    label: impl Into<String>,
    add_contents: impl FnOnce(&mut Ui) -> R,
) -> Response {
    egui_material3::MaterialMenu::submenu(ui, label, add_contents).0
}

/// The frame of a popover or a hand-built menu, on Material's menu tokens:
/// the overlay surface (`theme::Surface::Overlay`, in front of every
/// region), no outline, the extra-small shape, the level-2
/// key shadow, a 4 px inset.
pub fn popover_frame(theme: &Palette) -> egui::Frame {
    use egui_material3::tokens::{ColorRole, Elevation};
    let scheme = theme::material_scheme(theme);
    let [key, _ambient] = Elevation::Level2.shadows(scheme.get(ColorRole::Shadow));
    egui::Frame::new()
        .fill(theme::surface_of(theme, theme::Surface::Overlay))
        .corner_radius(CornerRadius::same(theme::RADIUS))
        .shadow(key)
        .inner_margin(theme::margin(SPACE_XS))
}

/// One entry in a menu or popover, on Material's menu-item tokens kept
/// dense (32 px tall rather than 48): label-large text, 12 px sides, an
/// optional Lucide icon, the shortcut right-aligned in muted text
/// (Material's trailing text), an on-surface state layer under the pointer, and a check when `checked`
/// (pass `false` for a plain action).
pub fn menu_item(
    ui: &mut Ui,
    theme: &Palette,
    icon: Option<char>,
    label: &str,
    keys: &str,
    checked: bool,
) -> Response {
    let width = ui.available_width().max(160.0);
    let (rect, response) = ui.allocate_exact_size(
        Vec2::new(width, theme::CONTROL_HEIGHT + SPACE_XS),
        Sense::click(),
    );
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::MenuItem, ui.is_enabled(), checked, label)
    });
    let lift = hover_t(ui, response.id, response.hovered());
    // Material's menu item: an on-surface state layer (8 % hovered, 10 %
    // pressed or focused) and the label in label-large.
    state_layer(
        ui.painter(),
        theme,
        &response,
        rect,
        CornerRadius::same(theme::RADIUS),
    );
    let painter = ui.painter();
    let mut x = rect.left() + SPACE_MD;
    let ink = theme::rgb(theme.text);
    if let Some(glyph) = icon {
        let slot = Rect::from_center_size(
            egui::pos2(x + icons::SMALL / 2.0, rect.center().y),
            Vec2::splat(icons::SMALL),
        );
        icons::paint(
            painter,
            slot,
            glyph,
            icons::SMALL,
            blend(theme.text_muted, theme.text, lift),
        );
        x += icons::SMALL + SPACE_SM;
    }
    painter.text(
        egui::pos2(x, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        egui_material3::tokens::TypeRole::LabelLarge
            .style()
            .font_id(ui.ctx()),
        ink,
    );
    let mut right = rect.right() - SPACE_MD;
    if checked {
        let slot = Rect::from_center_size(
            egui::pos2(right - icons::SMALL / 2.0, rect.center().y),
            Vec2::splat(icons::SMALL),
        );
        icons::paint(painter, slot, icons::CHECK, icons::SMALL, ink);
        right -= icons::SMALL + SPACE_SM;
    }
    if !keys.is_empty() {
        painter.text(
            egui::pos2(right, rect.center().y),
            Align2::RIGHT_CENTER,
            keys,
            theme::font(theme::SMALL_SIZE),
            theme::rgb(theme.text_muted),
        );
    }
    response
}

/// A menu section's label: 12 px Medium, muted.
pub fn menu_heading(ui: &mut Ui, theme: &Palette, text: &str) -> Response {
    let font = theme::medium(ui.ctx(), theme::BODY_SIZE);
    ui.add(
        egui::Label::new(
            egui::RichText::new(text)
                .font(font)
                .color(theme::rgb(theme.text_muted)),
        )
        .wrap_mode(egui::TextWrapMode::Truncate),
    )
}

/// The divider between groups in a menu: Material's divider (1 px in the
/// outline-variant colour) with 4 px of air above and below.
pub fn menu_separator(ui: &mut Ui, _theme: &Palette) {
    ui.add_space(SPACE_XS);
    ui.add(egui_material3::MaterialDivider::new());
    ui.add_space(SPACE_XS);
}

/// A vertical hairline between groups of controls in a bar.
pub fn bar_divider(ui: &mut Ui, theme: &Palette) {
    let (rect, _) = ui.allocate_exact_size(
        Vec2::new(SPACE_SM + 1.0, theme::COMPACT_HEIGHT),
        Sense::hover(),
    );
    let x = rect.center().x.round() + 0.5;
    ui.painter()
        .vline(x, rect.y_range().shrink(SPACE_XS), theme::ink_line(theme));
}

/// The side of a [`checkbox`] box.
pub const CHECKBOX_SIZE: f32 = 16.0;

/// Paints a tick box into `rect`: ticked is the primary fill with a check in
/// its text colour, unticked a 1.5 px outline in muted text (4.5:1 on any
/// surface), and either is knocked back when `enabled` is false. One
/// painter for every tick box, so a ticked box can never again read as an
/// unticked one (egui's own drew a grey check on a grey box).
pub fn paint_tick_box(
    painter: &egui::Painter,
    theme: &Palette,
    rect: Rect,
    on: bool,
    enabled: bool,
) {
    let fade = |c: Color32| if enabled { c } else { c.gamma_multiply(0.45) };
    let corners = CornerRadius::same(theme::RADIUS_XS + 2);
    if on {
        painter.rect_filled(rect, corners, fade(theme::rgb(theme::primary_fill(theme))));
        icons::paint(
            painter,
            rect,
            icons::CHECK,
            rect.height() - 4.0,
            fade(theme::primary_text(theme)),
        );
    } else {
        painter.rect_stroke(
            rect,
            corners,
            Stroke::new(1.5, fade(theme::rgb(theme.text_muted))),
            egui::StrokeKind::Inside,
        );
    }
}

/// A checkbox with a label, a drop-in for `ui.checkbox` that is readable:
/// see [`paint_tick_box`]. Clicking the box or the label toggles `on` and
/// marks the response changed; `label` may be empty.
pub fn checkbox(ui: &mut Ui, _theme: &Palette, on: &mut bool, label: &str) -> Response {
    // Material's checkbox: primary fill and an on-primary check when ticked,
    // an on-surface-variant outline when not, its own state layer. It
    // takes its colours from the scheme `theme::apply` installed.
    let enabled = ui.is_enabled();
    let response = ui.add(egui_material3::MaterialCheckbox::new(on, label).enabled(enabled));
    super::hint::auto(&response, label);
    response
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tick_boxes_read_in_every_built_in_theme() -> anyhow::Result<()> {
        for theme in crate::theme::Catalog::built_in().themes() {
            // The check is painted in the panel colour on the primary fill.
            let fill = theme::primary_fill(theme);
            let tick = fill.contrast(theme.panel);
            assert!(
                tick >= crate::theme::SECONDARY_CONTRAST,
                "{}: the tick is {tick:.2}:1 on its box",
                theme.id
            );
            for surface in theme.surfaces() {
                let outline = theme.text_muted.contrast(surface);
                assert!(
                    outline >= crate::theme::INDICATOR_CONTRAST,
                    "{}: an unticked box is {outline:.2}:1 on its surface",
                    theme.id
                );
                let filled = fill.contrast(surface);
                assert!(
                    filled >= crate::theme::INDICATOR_CONTRAST,
                    "{}: a ticked box is {filled:.2}:1 on its surface",
                    theme.id
                );
            }
        }
        Ok(())
    }

    /// egui's own checkbox paints a grey check on a grey box, so a ticked
    /// box reads as unticked; every checkbox goes through [`checkbox`].
    #[test]
    fn no_screen_uses_egui_s_unreadable_checkbox() -> anyhow::Result<()> {
        fn walk(dir: &std::path::Path, hits: &mut Vec<String>) -> anyhow::Result<()> {
            for entry in std::fs::read_dir(dir)? {
                let path = entry?.path();
                if path.is_dir() {
                    walk(&path, hits)?;
                } else if path.extension().is_some_and(|e| e == "rs") {
                    let text = std::fs::read_to_string(&path)?;
                    let banned = [concat!("ui.", "checkbox("), concat!("egui::", "Checkbox")];
                    for (n, line) in text.lines().enumerate() {
                        if banned.iter().any(|b| line.contains(b)) {
                            hits.push(format!("{}:{}", path.display(), n + 1));
                        }
                    }
                }
            }
            Ok(())
        }
        let mut hits = Vec::new();
        walk(
            &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
            &mut hits,
        )?;
        assert!(
            hits.is_empty(),
            "use widgets::checkbox instead at: {hits:?}"
        );
        Ok(())
    }

    #[test]
    fn a_mention_keeps_the_reference_and_takes_the_intent() {
        use crate::refs::{Modifier, Reference};
        let picked = [
            Reference::new(crate::refs::Target::Person {
                name: "ava".to_owned(),
            }),
            Reference::new(crate::refs::Target::Person {
                name: "bo".to_owned(),
            }),
        ];
        let actions = mention_actions(&picked, Modifier::Avoid);
        assert_eq!(actions.len(), 2, "one per reference, in order");
        for (action, original) in actions.iter().zip(&picked) {
            assert_eq!(
                action,
                &crate::gui::app::Action::AddRef(Reference {
                    modifier: Modifier::Avoid,
                    ..original.clone()
                }),
                "the target is kept, the intent replaced"
            );
        }
        assert_eq!(mention_label(Modifier::About), "about");
        assert_eq!(mention_label(Modifier::Keep), "keep   +");
    }

    #[test]
    fn the_grid_fits_as_many_columns_as_the_minimum_allows() {
        assert_eq!(grid_layout(1000.0, 240.0, 12.0, 6).0, 4);
        assert_eq!(
            grid_layout(1000.0, 240.0, 12.0, 2).0,
            2,
            "never more than cards"
        );
        assert_eq!(
            grid_layout(100.0, 240.0, 12.0, 6).0,
            1,
            "one column at worst"
        );
    }

    #[test]
    fn the_columns_and_gaps_fill_the_width_exactly() {
        let (columns, width) = grid_layout(1000.0, 240.0, 12.0, 6);
        let total = width * columns as f32 + 12.0 * (columns as f32 - 1.0);
        assert!((total - 1000.0).abs() < 0.01, "the grid covers {total}");
    }

    #[test]
    fn nothing_to_lay_out_is_zero_columns_not_a_division_by_zero() {
        assert_eq!(grid_layout(1000.0, 240.0, 12.0, 0), (0, 0.0));
        assert_eq!(grid_layout(f32::NAN, 240.0, 12.0, 3), (0, 0.0));
    }
}
