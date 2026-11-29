// ============================================================================
// Module:       gui::ui::workspace
// Description:  The editing workspace, laid out as Selects': chat full height on
//               the left; browser, viewer and inspector above the timeline;
//               every split a remembered fraction, every side panel foldable
//               to a labelled rail, four view modes.
//
// Dependencies: egui; super::{layout, topbar, chrome, widgets, theme};
//               crate::gui::{app, pages, assistant}
// ============================================================================

//! The workspace layout.
//!
//! One window, laid out the way Selects lays out its editor, because the
//! work moves between finding footage, watching it, talking about it and
//! placing it on the timeline without changing screens:
//!
//! ```text
//! ┌ top bar: home · night · [ search … ] · view ▾ · export · ▤▤▤▤ · ⚙ ─────┐
//! │ chat 22% │ browser 21% │       viewer 58%        │ inspector 21%       │
//! │          │ Shots       │                         │                     │
//! │          │ People      │                         │                     │
//! │          │ Music       │                         │                     │
//! │          ├─────────────┴─────────────────────────┴─────────────────────┤
//! │          │ timeline, 45% of the height                                 │
//! └──────────┴─────────────────────────────────────────────────────────────┘
//! ```
//!
//! **Splits are fractions** of the region they divide (see
//! [`super::layout`]), so the layout keeps its proportions when the window
//! is resized, and a drag updates the fraction, which the config keeps.
//! egui's panels remember sizes in pixels; to make them proportional each
//! panel's id carries its parent's size, so a new parent size starts the
//! panel afresh from its fraction.
//!
//! **Folded panels leave a rail** with their name on it; clicking the rail
//! unfolds the panel. The top bar's toggles and `Ctrl+J/B/I/T` fold and
//! unfold them too.
//!
//! **View modes** rearrange the same panels: Vertical makes the viewer a
//! 9:16 column between browser and inspector, Comment widens the viewer and
//! timeline and folds the browser, Preview folds everything but the viewer.
//!
//! The Home screen (pipeline, recent nights) replaces all of it when no
//! night is open or the home button is pressed; Export docks on the right.
//!
//! Selection is app-wide: whatever is selected in the browser, timeline or
//! inspector is a list of [`Reference`]s. `R` mentions it in the chat;
//! `Shift-R` asks which intent (keep, avoid, replace, more like, feature).

use super::layout::{self, Region, ViewMode};
use super::theme::{self, SPACE_XS, Surface};
use super::{icons, widgets};
use crate::gui::app::{Action, App, BrowserTab};
use crate::gui::pages::PageCtx;
use crate::refs::{Modifier, Reference};
use egui::{Align, Layout, Rangef, Ui};

/// Builds a [`PageCtx`] from the app's fields; used once per region.
macro_rules! page_ctx {
    ($app:expr, $actions:expr, $blocked:expr) => {
        PageCtx {
            theme: &$app.theme,
            project: &mut $app.project,
            jobs: &mut $app.jobs,
            thumbs: &mut $app.thumbs,
            player: &mut $app.player,
            config: &mut $app.config,
            refs: &mut $app.refs,
            selection: &mut $app.selection,
            search: &mut $app.search,
            chat_inbox: &mut $app.chat_inbox,
            actions: $actions,
            blocked: $blocked,
            keymap: $app.keymap,
            page: $app.page,
        }
    };
}

/// The width of the docked export panel.
const EXPORT_WIDTH: f32 = 380.0;

/// Which edge a split is attached to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Side {
    /// Attached to the left edge; sized by width.
    Left,
    /// Attached to the right edge; sized by width.
    Right,
    /// Attached to the foot; sized by height.
    Bottom,
}

/// Draws everything below the window frame.
pub fn draw(app: &mut App, ui: &mut Ui, actions: &mut Vec<Action>, blocked: bool) {
    super::topbar::draw(app, ui, actions);
    super::chrome::status_bar(app, ui);
    // Home's pipeline queue and Export's render queue advance every frame,
    // whether or not their page is on screen.
    crate::gui::pages::night::tick(&mut app.jobs, &mut app.pages.night);
    crate::gui::pages::deliver::tick(&mut app.jobs, &mut app.pages.deliver, ui.ctx());

    // The guide: where the project stands and the next step, on every
    // screen of an open project but the set-up wizard (which is its own
    // step-by-step).
    let in_wizard = app.home
        && app.pages.night.view == crate::gui::pages::night::View::Wizard
        && app.pages.night.wizard.is_some();
    if app.project.is_some() && !in_wizard {
        egui::Panel::top("guide")
            .resizable(false)
            .show_separator_line(true)
            .frame(
                egui::Frame::new()
                    .fill(theme::surface(ui.ctx(), Surface::Chrome))
                    .inner_margin(theme::margin_xy(theme::SPACE_SM, SPACE_XS)),
            )
            .show(ui, |ui| {
                let mut ctx = page_ctx!(app, actions, blocked);
                crate::gui::pages::night::guide::draw(&mut ctx, &mut app.pages.night, ui);
            });
    }

    if app.home || app.project.is_none() {
        app.shown = app.layout.folds();
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(theme::surface(ui.ctx(), Surface::Canvas)))
            .show(ui, |ui| {
                let mut ctx = page_ctx!(app, actions, blocked);
                crate::gui::pages::night::draw(&mut ctx, &mut app.pages.night, ui);
            });
        return;
    }

    // Separated panels each keep half a gutter around themselves; the other
    // half goes round the whole editor, so the window's edges get the same
    // gutter as the seams between panels.
    let half = app.panel_style.gutter() / 2.0;
    let area = ui.available_rect_before_wrap().shrink(half);
    ui.painter().rect_filled(
        ui.available_rect_before_wrap(),
        0.0,
        theme::surface(ui.ctx(), Surface::Canvas),
    );
    ui.scope_builder(egui::UiBuilder::new().max_rect(area), |ui| {
        editor(app, ui, actions, blocked);
    });
    ui.advance_cursor_after_rect(area);
    reference_popup(app, ui.ctx(), actions);
}

/// The editor: the chat, timeline, browser, inspector, export and viewer.
fn editor(app: &mut App, ui: &mut Ui, actions: &mut Vec<Action>, blocked: bool) {
    let mode = app.layout.mode;
    let mut sizes = app.layout.sizes();
    let egui_ctx = ui.ctx().clone();
    let gutter = app.panel_style.gutter();
    let wanted = app.layout.folds();
    let folds = if app.auto_fold {
        let room = ui.available_rect_before_wrap();
        layout::fit(
            wanted,
            layout::Room {
                width: room.width() + gutter,
                height: room.height() + gutter,
                docked: if app.export_open { EXPORT_WIDTH } else { 0.0 },
                gutter,
            },
            app.layout.last_opened,
        )
    } else {
        wanted
    };
    app.shown = folds;

    // The panels are laid out outside in (chat, timeline, export,
    // inspector, browser, viewer), as egui's panels must be, but filled in
    // reading order (chat, browser, viewer, inspector, export, timeline):
    // the keyboard's Tab order is the order widgets are drawn, so it then
    // runs down the window the way the eye does instead of jumping from the
    // chat to the timeline and back up.

    // The chat: full height, leftmost.
    let window = ui.available_rect_before_wrap().width();
    let mut chat = None;
    if folds.chat {
        let width = layout::span(sizes.chat, window, layout::MIN_CHAT);
        let (dragged, rect) = split(
            ui,
            Side::Left,
            ("chat", mode),
            window,
            width,
            limits(layout::MIN_CHAT, window),
            true,
            panel_frame(app, &egui_ctx, "chat"),
            "chat",
        );
        fill(ui, rect, "chat", |ui| {
            let mut ctx = page_ctx!(app, actions, blocked);
            crate::gui::assistant::panel(&mut ctx, &mut app.pages.assistant, ui);
        });
        if let Some(width) = dragged {
            sizes.chat = width / window;
        }
        chat = Some(rect);
    } else {
        let rect = rail_panel(app, ui, Region::Chat);
        rail_button(app, ui, rect, Region::Chat, actions);
    }

    // The timeline, under browser, viewer and inspector but not the chat.
    let editor = ui.available_rect_before_wrap();
    let timeline = if folds.timeline {
        let range = Rangef::new(
            layout::MIN_TIMELINE.min(editor.height()),
            (editor.height() * 0.7).max(layout::MIN_TIMELINE.min(editor.height())),
        );
        let height = (sizes.timeline * editor.height()).clamp(range.min, range.max);
        let (dragged, rect) = split(
            ui,
            Side::Bottom,
            ("timeline", mode),
            editor.height(),
            height,
            range,
            true,
            panel_frame(app, &egui_ctx, "timeline"),
            "timeline",
        );
        if let Some(height) = dragged {
            sizes.timeline = height / editor.height();
        }
        Body::Panel(rect)
    } else {
        Body::Rail(rail_panel(app, ui, Region::Timeline))
    };

    let export = app.export_open.then(|| {
        let shown = egui::Panel::right("export")
            .resizable(true)
            .default_size(EXPORT_WIDTH)
            .show_separator_line(gutter <= 0.0)
            .frame(panel_frame(app, &egui_ctx, "export"))
            .show(ui, |ui| {
                let rect = ui.max_rect();
                ui.advance_cursor_after_rect(rect);
                rect
            });
        claim_focus(&egui_ctx, "export", shown.response.rect);
        shown.inner
    });

    // The upper row: inspector right, browser left, viewer between. In the
    // Vertical view the sides are whatever leaves the viewer a 9:16 column.
    let upper = ui.available_rect_before_wrap();
    let vertical = mode == ViewMode::Vertical;
    let side = layout::vertical_sides(upper.width(), upper.height());
    let inspector = folds.inspector.then(|| {
        let width = if vertical {
            side
        } else {
            layout::span(sizes.inspector, editor.width(), layout::MIN_INSPECTOR)
        };
        let (dragged, rect) = split(
            ui,
            Side::Right,
            ("inspector", mode),
            editor.width(),
            width,
            limits(layout::MIN_INSPECTOR, editor.width()),
            !vertical,
            panel_frame(app, &egui_ctx, "inspector"),
            "inspector",
        );
        if let Some(width) = dragged.filter(|_| !vertical) {
            sizes.inspector = width / editor.width();
        }
        rect
    });
    let browser_rect = folds.browser.then(|| {
        let width = if vertical {
            side
        } else {
            layout::span(sizes.browser, editor.width(), layout::MIN_BROWSER)
        };
        let (dragged, rect) = split(
            ui,
            Side::Left,
            ("browser", mode),
            editor.width(),
            width,
            limits(layout::MIN_BROWSER, editor.width()),
            !vertical,
            panel_frame(app, &egui_ctx, "browser"),
            "browser",
        );
        if let Some(width) = dragged.filter(|_| !vertical) {
            sizes.browser = width / editor.width();
        }
        rect
    });
    let shown = egui::CentralPanel::default()
        .frame(panel_frame(app, &egui_ctx, "viewer"))
        .show(ui, |ui| {
            let rect = ui.max_rect();
            ui.advance_cursor_after_rect(rect);
            rect
        });
    claim_focus(&egui_ctx, "viewer", shown.response.rect);
    let viewer = shown.inner;

    // Now the contents, in reading order.
    if let Some(rect) = browser_rect {
        fill(ui, rect, "browser", |ui| browser(app, ui, actions, blocked));
    }
    let mut body = ui.new_child(
        egui::UiBuilder::new()
            .id_salt(("panel-body", "viewer"))
            .max_rect(viewer)
            .layout(Layout::top_down(Align::Min)),
    );
    body.shrink_clip_rect(viewer.expand(theme::PANEL_INSET));
    theme::on_surface(&mut body, Surface::Content, |ui| {
        let panel = ui.max_rect().expand(theme::PANEL_INSET);
        {
            let mut ctx = page_ctx!(app, actions, blocked);
            crate::gui::pages::viewer::draw(&mut ctx, &mut app.pages.viewer, ui);
        }
        // A folded browser or inspector leaves no rail: a glass button
        // floats in the viewer's top corner instead, as in Selects.
        let inset = theme::SPACE_XS + 2.0;
        let theme = app.theme.clone();
        if !folds.browser {
            let keys = command_keys(app, Region::Browser);
            if widgets::glass_button(
                ui,
                &theme,
                panel.left_top() + egui::vec2(inset, inset),
                icons::PANEL_LEFT,
                Region::Browser.label(),
                widgets::IconSide::Leading,
                &keys,
            )
            .clicked()
            {
                actions.push(Action::TogglePanel(Region::Browser));
            }
        }
        if !folds.inspector {
            let keys = command_keys(app, Region::Inspector);
            if widgets::glass_button(
                ui,
                &theme,
                panel.right_top() + egui::vec2(-inset, inset),
                icons::PANEL_RIGHT,
                Region::Inspector.label(),
                widgets::IconSide::Trailing,
                &keys,
            )
            .clicked()
            {
                actions.push(Action::TogglePanel(Region::Inspector));
            }
        }
    });
    if let Some(rect) = inspector {
        fill(ui, rect, "inspector", |ui| {
            let mut ctx = page_ctx!(app, actions, blocked);
            crate::gui::pages::inspector::draw(&mut ctx, &mut app.pages.inspector, ui);
        });
    }
    if let Some(rect) = export {
        fill(ui, rect, "export", |ui| {
            let theme = app.theme.clone();
            let keys = super::keymap::command("export")
                .map(|command| command.hint(app.keymap))
                .unwrap_or_default();
            widgets::panel_header(ui, &theme, "Export", |ui| {
                if widgets::icon_btn(ui, &theme, icons::X, "Close export", &keys).clicked() {
                    app.export_open = false;
                }
            });
            ui.add_space(SPACE_XS);
            let mut ctx = page_ctx!(app, actions, blocked);
            crate::gui::pages::deliver::draw(&mut ctx, &mut app.pages.deliver, ui);
        });
    }
    match timeline {
        Body::Panel(rect) => fill(ui, rect, "timeline", |ui| {
            let mut ctx = page_ctx!(app, actions, blocked);
            crate::gui::pages::plan::draw(&mut ctx, &mut app.pages.plan, ui);
        }),
        Body::Rail(rect) => rail_button(app, ui, rect, Region::Timeline, actions),
    }

    let mut panels = vec![("viewer", viewer)];
    panels.extend(chat.map(|rect| ("chat", rect)));
    panels.extend(browser_rect.map(|rect| ("browser", rect)));
    panels.extend(inspector.map(|rect| ("inspector", rect)));
    panels.extend(export.map(|rect| ("export", rect)));
    if let Body::Panel(rect) = timeline {
        panels.push(("timeline", rect));
    }
    follow_keyboard(&egui_ctx, &panels);
    if let Some(slot) = app.layout.sizes_mut()
        && sizes.is_valid()
    {
        *slot = sizes;
    }
}

/// The region a docked panel is painted as: the timeline its own level, the
/// viewer the content surface, every side panel the panel surface.
fn region_of(key: &str) -> Surface {
    match key {
        "timeline" => Surface::Timeline,
        "viewer" => Surface::Content,
        _ => Surface::Panel,
    }
}

/// The frame every docked panel (and the viewer) is drawn in: its
/// region's surface ([`region_of`]) and the [`theme::PANEL_INSET`]. Panels touch, with one
/// white-10 % separator line between them and no gap. The outline is 1 px,
/// transparent except on the focused panel, where it is `ring`
/// (`#737373`): the only focus cue a panel has, as in Selects. A
/// [`widgets::panel_header`] called first bleeds back across the inset.
///
/// In the Separated style the panel is instead a card: rounded corners and
/// half a [`theme::GUTTER`] of the window's background on every side, so
/// two neighbours sit a gutter apart and no separator line is needed. Its
/// resting outline is a hairline, so the card's edge holds on themes where
/// the panel and window colours are close.
fn panel_frame(app: &App, ctx: &egui::Context, key: &str) -> egui::Frame {
    let focused =
        ctx.data(|data| data.get_temp::<egui::Id>(focus_id())) == Some(egui::Id::unique(key));
    let separated = app.panel_style == layout::PanelStyle::Separated;
    let stroke = if focused {
        theme::panel_focus(&app.theme)
    } else if separated {
        egui::Stroke::new(1.0, theme::ink(&app.theme, theme::INK_05))
    } else {
        egui::Stroke::new(1.0, egui::Color32::TRANSPARENT)
    };
    surface_frame(app, theme::surface(ctx, region_of(key)))
        .stroke(stroke)
        .inner_margin(theme::margin(theme::PANEL_INSET - 1.0))
}

/// The frame every docked panel and rail shares: `fill`, and in the
/// Separated style rounded corners and half a gutter around it.
fn surface_frame(app: &App, fill: egui::Color32) -> egui::Frame {
    let frame = egui::Frame::new().fill(fill);
    match app.panel_style {
        layout::PanelStyle::Flush => frame,
        layout::PanelStyle::Separated => frame
            .corner_radius(egui::CornerRadius::same(theme::PANEL_RADIUS))
            .outer_margin(theme::margin(app.panel_style.gutter() / 2.0)),
    }
}

/// Where the focused panel's key is kept between frames.
fn focus_id() -> egui::Id {
    egui::Id::unique("workspace-focused-panel")
}

/// Whether the panel `key` (`"timeline"`, `"viewer"`, …) is the focused
/// one: the panel that last received a pointer-down, the keyboard focus
/// (Tab) or a Shift+1…4. Panels that paint a selection use it to pick
/// Selects' key colour (focused) or white, and a region whose keys would
/// otherwise wait for the pointer to hover it reads them while focused.
pub(crate) fn panel_focused(ctx: &egui::Context, key: &str) -> bool {
    ctx.data(|data| data.get_temp::<egui::Id>(focus_id())) == Some(egui::Id::unique(key))
}

/// Makes the panel `key` the focused one when a press lands in `rect`
/// (the panel that last received a pointer-down is the focused one).
fn claim_focus(ctx: &egui::Context, key: &str, rect: egui::Rect) {
    let pressed = ctx.input(|input| {
        input.pointer.any_pressed()
            && input
                .pointer
                .press_origin()
                .is_some_and(|pos| rect.contains(pos))
    });
    if pressed {
        focus_panel(ctx, key);
    }
}

/// The keys that fold or unfold `region`, under the preset in force.
fn command_keys(app: &App, region: Region) -> String {
    super::keymap::command(region.toggle_command())
        .map(|command| command.hint(app.keymap))
        .unwrap_or_default()
}

/// The size range of a side panel `min` wide at least, in a parent `total`.
fn limits(min: f32, total: f32) -> Rangef {
    let max = (total * layout::MAX_SHARE).max(min.min(total));
    Rangef::new(min.min(max), max)
}

/// Shows a resizable panel on `side`, `size` points across, and returns
/// its new size if the user dragged it this frame, with the rect its
/// contents go in ([`fill`] draws them, once every panel is laid out).
///
/// The id carries `total` (the parent's size), so a resized window starts
/// the panel afresh from `size`: that is what keeps the split a fraction.
#[expect(
    clippy::too_many_arguments,
    reason = "one call per panel; a struct for the arguments would only rename them"
)]
fn split(
    ui: &mut Ui,
    side: Side,
    salt: impl std::hash::Hash + std::fmt::Debug,
    total: f32,
    size: f32,
    range: Rangef,
    resizable: bool,
    frame: egui::Frame,
    key: &str,
) -> (Option<f32>, egui::Rect) {
    let id = (salt, total.round() as i64);
    let panel = match side {
        Side::Left => egui::Panel::left(id),
        Side::Right => egui::Panel::right(id),
        Side::Bottom => egui::Panel::bottom(id),
    };
    let panel = if resizable {
        panel.resizable(true).default_size(size).size_range(range)
    } else {
        panel.resizable(false).exact_size(size)
    };
    // A card with a gutter round it needs no line to tell it apart.
    let panel = panel.show_separator_line(frame.outer_margin.sum() == egui::Vec2::ZERO);
    // The panel holds nothing yet: egui grows a panel to fit whatever its
    // contents ask for, and a region that fills "all available height"
    // would otherwise ratchet its panel up to the maximum and be taken for
    // a drag. The contents go into a child fenced to this rect.
    let shown = panel.frame(frame).show(ui, |ui| {
        let rect = ui.max_rect();
        ui.advance_cursor_after_rect(rect);
        rect
    });
    claim_focus(ui.ctx(), key, shown.response.rect);
    let got = match side {
        Side::Left | Side::Right => shown.response.rect.width(),
        Side::Bottom => shown.response.rect.height(),
    };
    (
        ((got - size).abs() > 0.5 && got > 0.0).then_some(got),
        shown.inner,
    )
}

/// Draws a docked panel's contents into `rect`, the space [`split`] (or the
/// export panel) laid out for them.
fn fill(ui: &mut Ui, rect: egui::Rect, key: &str, add: impl FnOnce(&mut Ui)) {
    let mut fenced = ui.new_child(
        egui::UiBuilder::new()
            .id_salt(("panel-body", key))
            .max_rect(rect)
            .layout(Layout::top_down(Align::Min)),
    );
    // Clipped to the panel, inset included, so a panel header can
    // bleed across the inset to the panel's edges.
    fenced.shrink_clip_rect(rect.expand(theme::PANEL_INSET));
    // An unfolded panel's contents fade in rather than pop; the panel's
    // surface itself is there at once, so nothing slides or reflows.
    fenced.multiply_opacity(super::motion::appearing(
        fenced.ctx(),
        egui::Id::unique(("panel-in", key)),
    ));
    theme::on_surface(&mut fenced, region_of(key), add);
}

/// What the timeline's slot holds this frame.
#[derive(Clone, Copy)]
enum Body {
    /// The unfolded timeline, its contents to go in this rect.
    Panel(egui::Rect),
    /// The folded timeline's rail.
    Rail(egui::Rect),
}

/// Where the keyboard focus was last frame, to tell when it moves.
fn keyboard_id() -> egui::Id {
    egui::Id::unique("workspace-keyboard-focus")
}

/// Makes the panel the keyboard focus moved into the focused one, as a
/// press in it would: tabbing into the timeline wakes its keys just as a
/// click on it does.
fn follow_keyboard(ctx: &egui::Context, panels: &[(&str, egui::Rect)]) {
    let now = ctx.memory(egui::Memory::focused);
    let before = ctx.data(|data| data.get_temp::<egui::Id>(keyboard_id()));
    if now == before {
        return;
    }
    ctx.data_mut(|data| {
        if let Some(id) = now {
            data.insert_temp(keyboard_id(), id);
        } else {
            data.remove::<egui::Id>(keyboard_id());
        }
    });
    let Some(at) = now
        .and_then(|id| ctx.read_response(id))
        .map(|response| response.rect.center())
    else {
        return;
    };
    if let Some((key, _)) = panels.iter().find(|(_, rect)| rect.contains(at)) {
        focus_panel(ctx, key);
    }
}

/// Makes the panel `key` the focused one, whatever the pointer did.
pub(crate) fn focus_panel(ctx: &egui::Context, key: &str) {
    ctx.data_mut(|data| data.insert_temp(focus_id(), egui::Id::unique(key)));
    let serial = claims(ctx).wrapping_add(1);
    ctx.data_mut(|data| data.insert_temp(claims_id(), serial));
}

/// Where the count of focus changes is kept.
fn claims_id() -> egui::Id {
    egui::Id::unique("workspace-focus-claims")
}

/// How many times a panel has been made the focused one: a region that
/// keeps its own idea of whether its keys are on compares it with the
/// count it last saw, to follow every change, by pointer or keyboard.
pub(crate) fn claims(ctx: &egui::Context) -> u64 {
    ctx.data(|data| data.get_temp::<u64>(claims_id()))
        .unwrap_or_default()
}

/// A folded panel's rail, laid out: the rect its button goes in
/// ([`rail_button`]). In the Separated style the rail is a card like the
/// panels, a gutter wider so its button keeps its room.
fn rail_panel(app: &App, ui: &mut Ui, region: Region) -> egui::Rect {
    let id = ("rail", region.key());
    let panel = match region {
        Region::Chat | Region::Browser => egui::Panel::left(id),
        Region::Inspector => egui::Panel::right(id),
        Region::Timeline => egui::Panel::bottom(id),
    };
    let reserve = |ui: &mut Ui| {
        let rect = ui.max_rect();
        ui.advance_cursor_after_rect(rect);
        rect
    };
    let gutter = app.panel_style.gutter();
    let fill = theme::surface(ui.ctx(), Surface::Panel);
    if region == Region::Chat {
        // Selects' folded chat: a 44 px rail holding one 32 px icon
        // button, 8 px from the top; no label.
        return panel
            .exact_size(theme::CHAT_RAIL + gutter)
            .resizable(false)
            .show_separator_line(gutter <= 0.0)
            .frame(surface_frame(app, fill).inner_margin(egui::Margin {
                left: 0,
                right: 0,
                top: theme::as_margin(theme::SPACE_SM),
                bottom: 0,
            }))
            .show(ui, reserve)
            .inner;
    }
    panel
        .exact_size(layout::RAIL + gutter)
        .resizable(false)
        .show_separator_line(gutter <= 0.0)
        .frame(surface_frame(app, fill))
        .show(ui, reserve)
        .inner
}

/// A folded panel's rail button, in the rect [`rail_panel`] laid out: its
/// name, read down the rail (or across, for the timeline); a click
/// unfolds it.
fn rail_button(
    app: &App,
    ui: &mut Ui,
    rect: egui::Rect,
    region: Region,
    actions: &mut Vec<Action>,
) {
    let keys = super::keymap::command(region.toggle_command())
        .map(|command| command.hint(app.keymap))
        .unwrap_or_default();
    let mut ui = ui.new_child(
        egui::UiBuilder::new()
            .id_salt(("rail", region.key()))
            .max_rect(rect)
            .layout(Layout::top_down(Align::Min)),
    );
    if region == Region::Chat {
        ui.vertical_centered(|ui| {
            let open = widgets::icon_toggle_sized(
                ui,
                &app.theme,
                icons::MESSAGE_SQUARE,
                "Assistant",
                &keys,
                false,
                theme::SPACE_XL + theme::SPACE_SM,
            );
            if open.clicked() {
                actions.push(Action::TogglePanel(region));
            }
        });
        return;
    }
    let hint = if keys.is_empty() {
        format!("Show the {}", region.label().to_lowercase())
    } else {
        format!("Show the {} ({keys})", region.label().to_lowercase())
    };
    let side = match region {
        Region::Timeline => widgets::RailSide::Horizontal,
        Region::Chat | Region::Browser | Region::Inspector => widgets::RailSide::Vertical,
    };
    if widgets::rail(&mut ui, &app.theme, region.label(), &hint, side).clicked() {
        actions.push(Action::TogglePanel(region));
    }
}

// The browser: its tab strip with a fold button, then the open tab.
fn browser(app: &mut App, ui: &mut Ui, actions: &mut Vec<Action>, blocked: bool) {
    let theme = app.theme.clone();
    let tabs: Vec<(BrowserTab, &str)> = BrowserTab::ALL
        .into_iter()
        .map(|tab| (tab, tab.label()))
        .collect();
    let keys = super::keymap::command(Region::Browser.toggle_command())
        .map(|command| command.hint(app.keymap))
        .unwrap_or_default();
    let mut current = app.browser_tab;
    widgets::panel_bar(
        ui,
        &theme,
        |ui| {
            widgets::tab_strip(ui, &theme, &mut current, &tabs);
        },
        |ui| {
            let fold = widgets::icon_btn(
                ui,
                &theme,
                icons::PANEL_LEFT_CLOSE,
                "Fold the browser",
                &keys,
            );
            if fold.clicked() {
                actions.push(Action::TogglePanel(Region::Browser));
            }
        },
    );
    app.browser_tab = current;
    ui.add_space(SPACE_XS);
    // A tab change fades the new tab in, as a page change does.
    ui.multiply_opacity(super::motion::arrival(
        ui.ctx(),
        egui::Id::unique("browser-tab-in"),
        egui::Id::unique(app.browser_tab.label()),
    ));
    let mut ctx = page_ctx!(app, actions, blocked);
    match app.browser_tab {
        BrowserTab::Shots => crate::gui::pages::review::draw(&mut ctx, &mut app.pages.review, ui),
        BrowserTab::People => crate::gui::pages::people::draw(&mut ctx, &mut app.pages.people, ui),
        BrowserTab::Music => crate::gui::pages::music::draw(&mut ctx, &mut app.pages.music, ui),
    }
}

/// The "mention in chat as…" chooser (`Shift+R`).
fn reference_popup(app: &mut App, ctx: &egui::Context, actions: &mut Vec<Action>) {
    if !app.ref_popup {
        return;
    }
    // A Material menu centred in the window (it has no control to hang
    // from): the first intent is highlighted, so Enter takes it, the arrow
    // keys move, typing a word's first letter jumps to it, and Escape or a
    // click outside closes it.
    let mut open = true;
    let menu = Modifier::ALL.iter().fold(
        egui_material3::MaterialMenu::new(egui::Id::unique("mention-intent-menu"), &mut open)
            .default_focus(egui_material3::FocusState::FirstItem)
            .group(format!(
                "{} selected \u{b7} mention in chat as",
                app.selection.len()
            )),
        |menu, m| {
            let item = egui_material3::menu_item(m.label());
            menu.item(if m.prefix().is_empty() {
                item
            } else {
                item.trailing_text(m.prefix())
            })
        },
    );
    let shown = menu.show(ctx);
    // The group label is entry 0; the intents follow in order.
    if let Some(m) = shown
        .activated
        .and_then(|i| i.checked_sub(1))
        .and_then(|i| Modifier::ALL.get(i))
    {
        let picked: Vec<Reference> = app.selection.clone();
        actions.extend(widgets::mention_actions(&picked, *m));
        open = false;
    }
    app.ref_popup = open;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_side_panel_range_never_inverts() {
        for total in [0.0, 100.0, 400.0, 1800.0] {
            let range = limits(layout::MIN_BROWSER, total);
            assert!(range.min <= range.max, "{total}: {range:?}");
        }
    }
}
