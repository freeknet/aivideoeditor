// ============================================================================
// Module:       gui::a11y
// Description:  Keyboard and screen-reader tests for the whole editor: the
//               Tab order of each page, and a name on every focusable node.
//
// Dependencies: egui, egui_kittest (dev); crate::gui::app
// ============================================================================

//! Keyboard and screen-reader checks, driven through the real app in
//! egui_kittest's headless harness.

#[cfg(test)]
mod tests {
    use crate::analyze::segments::Segment;
    use crate::analyze::{ClipIndex, Sample};
    use crate::gui::app::{Action, App, Page};
    use crate::index::{Index, Scored};
    use crate::media::Probe;
    use egui::Key;
    use egui::accesskit::{Action as AkAction, Role};
    use egui_kittest::Harness;
    use egui_kittest::kittest::NodeT as _;

    type H = Harness<'static, Option<App>>;

    /// Clips A, B and C with a few scored shots each.
    fn index() -> Index {
        let probe = Probe {
            duration: 60.0,
            width: 1920,
            height: 1080,
            fps: [24000, 1001],
            vcodec: "h264".into(),
            has_audio: false,
            recorded_at: None,
            camera: None,
        };
        let mut clips = Vec::new();
        let mut segments = Vec::new();
        let mut q = 0.95;
        for (clip, n) in [("A", 3), ("B", 2), ("C", 1)] {
            clips.push(ClipIndex {
                id: clip.into(),
                path: format!("{clip}.mov"),
                stamp: (0, 0),
                probe: probe.clone(),
                samples: vec![Sample::default()],
                segments: Vec::new(),
                hist: Vec::new(),
                version: crate::analyze::ANALYSIS_VERSION,
            });
            for k in 0..n {
                let t = k as f32 * 10.0;
                segments.push(Scored {
                    id: format!("{clip}/{}", k + 1),
                    clip: clip.into(),
                    seg: Segment {
                        start: t,
                        end: t + 2.0 + k as f32 * 4.0,
                        cx: 0.5,
                        sharp: 1.0,
                        ..Segment::default()
                    },
                    subject: "fire".into(),
                    q,
                    ..Default::default()
                });
                q -= 0.1;
            }
        }
        Index {
            source: String::new(),
            sharp_ref: 1.0,
            clips,
            segments,
            ..Default::default()
        }
    }

    /// A night with a music map and two plans, `reel-a` and `reel-b`.
    fn night() -> anyhow::Result<(tempfile::TempDir, std::path::PathBuf)> {
        use crate::plan::{Aspect, Plan, Rules, Shot};
        let dir = tempfile::tempdir()?;
        let work = dir.path().join("2026-11-12").join("_ave");
        std::fs::create_dir_all(work.join("plans"))?;
        crate::beats::MusicMap {
            path: "m.wav".into(),
            duration: 60.0,
            bpm: 120.0,
            beats: (0..120).map(|i| i as f32 * 0.5).collect(),
            bars: (0..30)
                .map(|i| crate::beats::Bar {
                    t: i as f32 * 2.0,
                    rms: 1.0,
                    low: 1.0,
                })
                .collect(),
            ..crate::beats::MusicMap::default()
        }
        .save(&work)?;
        let shot = |clip: &str, t_in: f32, note: &str| Shot {
            clip: clip.into(),
            t_in,
            beats: 4,
            cx: 0.5,
            who: String::new(),
            seg: String::new(),
            note: note.into(),
        };
        let plan = |name: &str, shots: Vec<Shot>| Plan {
            name: name.into(),
            aspect: Aspect::Vertical,
            music: "m.wav".into(),
            start_bar: 0,
            drop_bar: 1,
            card_bar: 2,
            end_bar: 3,
            end_card: String::new(),
            rules: Rules::default(),
            finish: Default::default(),
            shots,
            comments: Vec::new(),
            accepted: Vec::new(),
        };
        plan(
            "reel-a",
            vec![shot("A", 1.0, "opener"), shot("B", 2.0, "the drop")],
        )
        .save(&work.join("plans").join("reel-a.toml"))?;
        plan("reel-b", vec![shot("C", 5.0, "closer")])
            .save(&work.join("plans").join("reel-b.toml"))?;
        Ok((dir, work))
    }

    /// The app on `page` of a night, or with no night when `work` is `None`.
    fn harness(work: Option<std::path::PathBuf>, page: Page) -> H {
        let mut harness = Harness::builder()
            .with_size(egui::vec2(1600.0, 900.0))
            .with_accessibility_check(false)
            .build_ui_state(
                move |ui, app: &mut Option<App>| {
                    let app = app.get_or_insert_with(|| {
                        let mut app =
                            App::new(ui.ctx(), crate::config::Config::default(), work.clone());
                        if let Some(project) = &mut app.project {
                            project.index = Some(index());
                        }
                        app.apply(ui.ctx(), Action::Go(page));
                        app
                    });
                    app.show(ui);
                },
                None,
            );
        harness.run_steps(6);
        harness
    }

    /// The name a screen reader says for a node: its label, or for a label
    /// (whose text is its value) the value.
    fn name_of(node: &egui_kittest::kittest::AccessKitNode<'_>) -> String {
        node.label()
            .filter(|label| !label.trim().is_empty())
            .or_else(|| (node.role() == Role::Label).then(|| node.value()).flatten())
            .unwrap_or_default()
    }

    /// The name of the node holding the keyboard focus, if any.
    fn focused(h: &H) -> Option<String> {
        h.root()
            .children_recursive()
            .map(|n| n.accesskit_node())
            .find(|n| n.is_focused())
            .map(|n| name_of(&n))
    }

    /// Presses Tab (Shift+Tab when `back`) and lets the frame settle.
    fn tab(h: &mut H, back: bool) {
        if back {
            h.key_press_modifiers(egui::Modifiers::SHIFT, Key::Tab);
        } else {
            h.key_press(Key::Tab);
        }
        h.run_steps(2);
    }

    /// The names Tab visits from where the focus is, once round (or at most
    /// `limit` presses). The search box's suggestions are not among them:
    /// they are reached with the arrow keys.
    fn tab_cycle(h: &mut H, back: bool, limit: usize) -> Vec<String> {
        let mut seen = Vec::new();
        let mut first: Option<String> = None;
        for _ in 0..limit {
            tab(h, back);
            let Some(name) = focused(h) else {
                seen.push(String::new());
                continue;
            };
            if first.as_deref() == Some(name.as_str()) {
                break;
            }
            if first.is_none() {
                first = Some(name.clone());
            }
            seen.push(name);
        }
        seen
    }

    /// The name and place of each control Tab visits from where the focus
    /// is, once round (or at most `limit` presses).
    fn tab_stops(h: &mut H, limit: usize) -> Vec<(String, egui::Rect)> {
        let mut seen: Vec<(String, egui::Rect)> = Vec::new();
        for _ in 0..limit {
            tab(h, false);
            let Some((name, rect)) = h
                .root()
                .children_recursive()
                .find(|n| n.accesskit_node().is_focused())
                .map(|n| (name_of(&n.accesskit_node()), n.rect()))
            else {
                continue;
            };
            if seen.first().is_some_and(|(first, _)| *first == name) {
                break;
            }
            seen.push((name, rect));
        }
        seen
    }

    /// Neighbouring Tab stops that sit side by side on one row of controls
    /// (the same centre line, neither taller than a header) but run right
    /// to left, described. A control inside the one before it (a tab's
    /// close button) is not beside it.
    fn backwards_in_a_row(stops: &[(String, egui::Rect)]) -> Vec<String> {
        stops
            .windows(2)
            .filter_map(|pair| {
                let [(a, ra), (b, rb)] = pair else {
                    return None;
                };
                let small = ra.height() <= 40.0 && rb.height() <= 40.0;
                let one_row = (ra.center().y - rb.center().y).abs() < 1.0;
                let inside = ra.contains_rect(*rb);
                (small && one_row && !inside && rb.center().x < ra.center().x)
                    .then(|| format!("{a:?} at {ra:?}, then {b:?} at {rb:?}"))
            })
            .collect()
    }

    /// Checks `names` come up in `seen` in this order (each found after the
    /// one before it).
    fn assert_in_order(seen: &[String], names: &[&str], what: &str) -> anyhow::Result<()> {
        let mut from = 0;
        for name in names {
            let Some(at) = seen
                .iter()
                .skip(from)
                .position(|s| s == name)
                .map(|k| k + from)
            else {
                anyhow::bail!("{what}: {name:?} not reached after position {from}: {seen:#?}");
            };
            from = at + 1;
        }
        Ok(())
    }

    /// Whether a name says nothing: empty, an icon codepoint, or a generic
    /// word.
    fn bad_name(name: &str) -> bool {
        let t = name.trim();
        t.is_empty()
            || t.chars()
                .all(|c| ('\u{e000}'..='\u{f8ff}').contains(&c) || c.is_whitespace())
            || matches!(
                t.to_lowercase().as_str(),
                "button" | "icon" | "toggle" | "item" | "menu" | "resize panel"
            )
    }

    /// Every visible node the keyboard can focus whose name says nothing,
    /// described. egui's panel splitters ("Resize panel") are the library's
    /// and left out.
    fn unnamed_focusable(h: &H) -> Vec<String> {
        h.root()
            .children_recursive()
            .map(|n| n.accesskit_node())
            .filter(|n| !n.is_hidden() && n.data().supports_action(AkAction::Focus))
            .filter(|n| n.role() != Role::Splitter)
            .filter(|n| bad_name(&name_of(n)))
            .map(|n| format!("{:?} {:?} at {:?}", n.role(), name_of(&n), n.raw_bounds()))
            .collect()
    }

    /// Gives `label` the keyboard focus. When more than one control has the
    /// label (Home shows its own "Settings" button on a machine with no
    /// local model, as CI is), the topmost one is taken: the top bar's.
    fn focus_on(h: &mut H, label: &str) {
        use egui_kittest::kittest::Queryable as _;
        let top = h
            .get_all_by_label(label)
            .min_by(|a, b| a.rect().min.y.total_cmp(&b.rect().min.y));
        if let Some(node) = top {
            node.focus();
        }
        h.run_steps(3);
    }

    fn app(h: &H) -> anyhow::Result<&App> {
        h.state()
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("the app was never built"))
    }

    #[test]
    fn the_top_bar_takes_tab_left_to_right() -> anyhow::Result<()> {
        let (_dir, work) = night()?;
        let mut h = harness(Some(work), Page::Review);
        let seen = tab_cycle(&mut h, false, 24);
        let want = [
            "Home: the project, its pipeline and recent projects",
            "Search shots, captions, moments",
            "Hide the chat",
            "Hide the browser",
            "Hide the timeline",
            "Hide the inspector",
            "View mode: Default",
            "Settings",
            "Export: renders and hand-off",
        ];
        let got: Vec<&str> = seen.iter().take(want.len()).map(String::as_str).collect();
        assert_eq!(got, want, "the top bar in reading order");
        Ok(())
    }

    #[test]
    fn the_regions_take_tab_in_reading_order() -> anyhow::Result<()> {
        let (_dir, work) = night()?;
        let mut h = harness(Some(work), Page::Review);
        let seen = tab_cycle(&mut h, false, 300);
        assert_in_order(
            &seen,
            &[
                "Settings",
                "Footage",
                "Chats",
                "Shots",
                "A/1",
                "Play",
                "Inspector",
                "V1: the cut's shots",
                "Findings",
            ],
            "top bar, guide, chat, browser, viewer, inspector, timeline",
        )?;
        let (_dir, work) = night()?;
        let mut h = harness(Some(work), Page::Deliver);
        let seen = tab_cycle(&mut h, false, 300);
        assert_in_order(
            &seen,
            &[
                "Chats",
                "Shots",
                "Play",
                "Inspector",
                "Close export",
                "Draft wide-30",
                "Render 1 cut",
                "V1: the cut's shots",
            ],
            "export docks after the inspector and before the timeline",
        )
    }

    #[test]
    fn shift_tab_runs_the_same_order_backwards() -> anyhow::Result<()> {
        let (_dir, work) = night()?;
        let mut h = harness(Some(work), Page::Review);
        let mut forward = tab_cycle(&mut h, false, 300);
        let (_dir, work) = night()?;
        let mut h = harness(Some(work), Page::Review);
        let back = tab_cycle(&mut h, true, 300);
        forward.reverse();
        let regions = [
            "Findings",
            "V1: the cut's shots",
            "Inspector",
            "Play",
            "Shots",
            "Chats",
        ];
        assert_in_order(&forward, &regions, "forward, reversed")?;
        assert_in_order(&back, &regions, "Shift+Tab")
    }

    #[test]
    fn each_page_keeps_its_controls_in_order() -> anyhow::Result<()> {
        let mut h = harness(None, Page::Night);
        let seen = tab_cycle(&mut h, false, 120);
        assert_in_order(
            &seen,
            &[
                "Home: the project, its pipeline and recent projects",
                "Search shots, captions, moments",
                "What are we making?",
                "Open footage folder…",
            ],
            "Home with no night",
        )?;
        let pages: [(Page, &[&str]); 5] = [
            (
                Page::Night,
                &[
                    "Footage",
                    "Choose footage…",
                    "Open editor",
                    "Run everything",
                    "Project name",
                ],
            ),
            (
                Page::Review,
                &[
                    "Shots",
                    "Fold the browser",
                    "Order",
                    "List view",
                    "A/1",
                    "C/1",
                ],
            ),
            (
                Page::People,
                &[
                    "People",
                    "Fold the browser",
                    "Search people",
                    "Order people by",
                    "Assign a clip range to a person (clip@from-to)",
                    "Home screen",
                ],
            ),
            (
                Page::Music,
                &[
                    "Music",
                    "Fold the browser",
                    "Tempo and grid",
                    "Downbeat one beat later",
                    "Music keys and gestures",
                ],
            ),
            (
                Page::Plan,
                &[
                    "reel-a",
                    "reel-b",
                    "V1: the cut's shots",
                    "Zoom to fit",
                    "Findings",
                ],
            ),
        ];
        for (page, names) in pages {
            let (_dir, work) = night()?;
            let mut h = harness(Some(work), page);
            let seen = tab_cycle(&mut h, false, 300);
            assert_in_order(&seen, names, &format!("{page:?}"))?;
        }
        Ok(())
    }

    #[test]
    fn every_focusable_control_has_a_name() -> anyhow::Result<()> {
        use egui_kittest::kittest::Queryable as _;
        let h = harness(None, Page::Night);
        let mut gaps: Vec<String> = unnamed_focusable(&h)
            .into_iter()
            .map(|g| format!("Home: {g}"))
            .collect();
        for page in Page::ALL {
            let (_dir, work) = night()?;
            let mut h = harness(Some(work), page);
            gaps.extend(
                unnamed_focusable(&h)
                    .into_iter()
                    .map(|g| format!("{page:?}: {g}")),
            );
            if page == Page::Review {
                h.get_by_label("List view").click();
                h.run_steps(4);
                h.get_by_label("Shot list").click();
                h.run_steps(4);
                gaps.extend(
                    unnamed_focusable(&h)
                        .into_iter()
                        .map(|g| format!("list view: {g}")),
                );
            }
            if page == Page::Plan {
                focus_on(&mut h, "V1: the cut's shots");
                h.key_press(Key::ArrowRight);
                h.run_steps(4);
                h.get_by_label("Storyboard: shot cards with their notes, by song section")
                    .click();
                h.run_steps(4);
                gaps.extend(
                    unnamed_focusable(&h)
                        .into_iter()
                        .map(|g| format!("plan, a shot selected: {g}")),
                );
            }
        }
        let (_dir, work) = night()?;
        let mut h = harness(Some(work), Page::Review);
        focus_on(&mut h, "Settings");
        h.key_press(Key::Enter);
        h.run_steps(4);
        gaps.extend(
            unnamed_focusable(&h)
                .into_iter()
                .map(|g| format!("settings: {g}")),
        );
        assert!(
            gaps.is_empty(),
            "focusable controls without a name: {gaps:#?}"
        );
        Ok(())
    }

    #[test]
    fn dialogs_take_the_focus_in_and_hand_it_back() -> anyhow::Result<()> {
        let (_dir, work) = night()?;
        let mut h = harness(Some(work), Page::Review);
        focus_on(&mut h, "Settings");
        h.key_press(Key::Enter);
        h.run_steps(4);
        assert_eq!(
            focused(&h).as_deref(),
            Some("Material Night"),
            "opening Settings puts the focus on its first control"
        );
        let inside = tab_cycle(&mut h, false, 40);
        assert!(
            !inside.iter().any(|n| n.starts_with("Home:")),
            "Tab stays inside the dialog: {inside:?}"
        );
        h.key_press(Key::Escape);
        h.run_steps(4);
        assert_eq!(
            focused(&h).as_deref(),
            Some("Settings"),
            "closing it hands the focus back to its button"
        );

        h.key_press_modifiers(egui::Modifiers::COMMAND, Key::K);
        h.run_steps(4);
        assert!(app(&h)?.commands.open, "Ctrl+K opens the palette");
        assert_eq!(focused(&h).as_deref(), Some("Command"), "typing goes to it");
        h.key_press(Key::Escape);
        h.run_steps(4);
        assert_eq!(
            focused(&h).as_deref(),
            Some("Settings"),
            "closing the palette hands the focus back"
        );
        Ok(())
    }

    #[test]
    fn menus_opened_from_the_keyboard_start_on_their_first_entry() -> anyhow::Result<()> {
        let (_dir, work) = night()?;
        let mut h = harness(Some(work), Page::Review);
        focus_on(&mut h, "View mode: Default");
        h.key_press(Key::Enter);
        h.run_steps(4);
        assert_eq!(focused(&h).as_deref(), Some("Default"), "the view menu");
        h.key_press(Key::Escape);
        h.run_steps(4);
        assert_eq!(
            focused(&h).as_deref(),
            Some("View mode: Default"),
            "back on its button"
        );

        for key in [Key::Menu, Key::F10] {
            focus_on(&mut h, "A/1");
            if key == Key::F10 {
                h.key_press_modifiers(egui::Modifiers::SHIFT, key);
            } else {
                h.key_press(key);
            }
            h.run_steps(4);
            assert_eq!(
                focused(&h).as_deref(),
                Some("Pick"),
                "{key:?} opens the card's menu on its first entry"
            );
            h.key_press(Key::Escape);
            h.run_steps(4);
            assert_eq!(focused(&h).as_deref(), Some("A/1"), "back on the card");
        }
        Ok(())
    }

    #[test]
    fn the_keyboard_works_the_timeline() -> anyhow::Result<()> {
        use crate::gui::ui::workspace::panel_focused;
        let (_dir, work) = night()?;
        let mut h = harness(Some(work), Page::Plan);
        focus_on(&mut h, "V1: the cut's shots");
        assert!(
            panel_focused(&h.ctx, "timeline"),
            "tabbing into the timeline makes it the focused panel"
        );
        let shots = |h: &H| -> anyhow::Result<Vec<usize>> {
            Ok(app(h)?
                .selection
                .iter()
                .filter_map(|r| {
                    use crate::refs::Target;
                    match &r.target {
                        Target::Shot { index, .. } => Some(*index),
                        Target::Segment { .. }
                        | Target::Range { .. }
                        | Target::Frame { .. }
                        | Target::Bars { .. }
                        | Target::Person { .. }
                        | Target::Plan { .. } => None,
                    }
                })
                .collect())
        };
        h.key_press(Key::ArrowRight);
        h.run_steps(3);
        assert_eq!(shots(&h)?, [1], "Right selects the first shot");
        h.key_press(Key::ArrowRight);
        h.run_steps(3);
        assert_eq!(shots(&h)?, [2], "and the next");
        assert_eq!(
            focused(&h).as_deref(),
            Some("V1: the cut's shots"),
            "the arrows stay on V1 rather than moving the focus"
        );
        h.key_press_modifiers(egui::Modifiers::ALT, Key::ArrowLeft);
        h.run_steps(3);
        assert_eq!(
            shots(&h)?,
            [1],
            "Alt+Left moved shot 2 first, still selected"
        );
        let said = h
            .root()
            .children_recursive()
            .map(|n| n.accesskit_node())
            .find(|n| n.label().as_deref() == Some("V1: the cut's shots"))
            .and_then(|n| n.value())
            .unwrap_or_default();
        assert_eq!(
            said, "shot 1 of 2 selected: B, the drop",
            "V1 reads out the moved shot, now first"
        );

        h.ctx
            .memory_mut(|m| m.surrender_focus(crate::gui::pages::plan::v1_id()));
        let ctx = h.ctx.clone();
        if let Some(app) = h.state_mut().as_mut() {
            app.apply(
                &ctx,
                Action::FocusRegion(crate::gui::ui::layout::Region::Browser),
            );
        }
        h.run_steps(2);
        assert!(
            panel_focused(&h.ctx, "browser"),
            "Shift+1 (focus the browser) makes it the focused panel"
        );
        Ok(())
    }

    #[test]
    fn tab_closes_a_menu_and_moves_on_from_its_button() -> anyhow::Result<()> {
        let (_dir, work) = night()?;
        let mut h = harness(Some(work), Page::Review);
        let open = |h: &mut H| {
            focus_on(h, "View mode: Default");
            h.key_press(Key::Enter);
            h.run_steps(4);
        };
        let menu_shown = |h: &H| {
            h.root()
                .children_recursive()
                .any(|n| name_of(&n.accesskit_node()) == "Vertical")
        };
        open(&mut h);
        assert_eq!(focused(&h).as_deref(), Some("Default"), "the view menu");
        tab(&mut h, false);
        assert!(!menu_shown(&h), "Tab closes the menu");
        assert_eq!(
            focused(&h).as_deref(),
            Some("Settings"),
            "and moves on to the control after its button"
        );
        open(&mut h);
        tab(&mut h, true);
        assert!(!menu_shown(&h), "Shift+Tab closes the menu");
        assert_eq!(
            focused(&h).as_deref(),
            Some("Hide the inspector"),
            "and moves back to the control before its button"
        );
        Ok(())
    }

    #[test]
    fn the_menu_key_opens_the_selected_shots_menu() -> anyhow::Result<()> {
        let (_dir, work) = night()?;
        let mut h = harness(Some(work), Page::Plan);
        focus_on(&mut h, "V1: the cut's shots");
        h.key_press(Key::ArrowRight);
        h.run_steps(3);
        h.key_press(Key::Menu);
        h.run_steps(4);
        let heading = h
            .root()
            .children_recursive()
            .any(|n| name_of(&n.accesskit_node()) == "Shot 1");
        assert!(heading, "the Menu key opens shot 1's menu");
        let now = focused(&h);
        assert!(
            now.is_some() && now.as_deref() != Some("V1: the cut's shots"),
            "on its first entry, not left on V1: {now:?}"
        );
        h.key_press(Key::Escape);
        h.run_steps(4);
        assert_eq!(
            focused(&h).as_deref(),
            Some("V1: the cut's shots"),
            "closing it hands the focus back to V1"
        );
        Ok(())
    }

    #[test]
    fn headers_and_toolbars_take_tab_left_to_right() -> anyhow::Result<()> {
        let (_dir, work) = night()?;
        let mut h = harness(Some(work), Page::Review);
        let seen = tab_cycle(&mut h, false, 300);
        assert_in_order(
            &seen,
            &[
                "Chats",
                "Find in chat",
                "History: applied proposals and versions of the cut",
                "Assistant settings: model key, local server, autonomy",
                "Shots",
                "Fold the browser",
                "Grid view",
                "List view",
            ],
            "the chat header, then the browser's header and toolbar",
        )?;
        let pages: [(Page, &[&str]); 3] = [
            (
                Page::People,
                &[
                    "Confirm queue: one doubtful clip at a time, Y / N / S",
                    "Assign a clip range to a person (clip@from-to)",
                ],
            ),
            (
                Page::Music,
                &[
                    "Show the beat grid",
                    "Re-analyse the beats (your fixes are kept)",
                    "Music keys and gestures",
                ],
            ),
            (
                Page::Plan,
                &[
                    "Storyboard: shot cards with their notes, by song section",
                    "Zoom to fit",
                ],
            ),
        ];
        for (page, names) in pages {
            let (_dir, work) = night()?;
            let mut h = harness(Some(work), page);
            let seen = tab_cycle(&mut h, false, 300);
            assert_in_order(&seen, names, &format!("{page:?}"))?;
        }
        let (_dir, work) = night()?;
        let mut h = harness(Some(work), Page::Night);
        let seen = tab_cycle(&mut h, false, 300);
        assert_in_order(
            &seen,
            &[
                "New project: pick the folder your clips are in",
                "Open a project's footage or _ave folder",
                "Rescan the projects",
            ],
            "Home's Projects header",
        )
    }

    #[test]
    fn tab_runs_left_to_right_along_every_row() -> anyhow::Result<()> {
        let mut problems: Vec<String> = Vec::new();
        let mut h = harness(None, Page::Night);
        problems.extend(
            backwards_in_a_row(&tab_stops(&mut h, 150))
                .into_iter()
                .map(|p| format!("Home: {p}")),
        );
        for page in [
            Page::Night,
            Page::Review,
            Page::People,
            Page::Music,
            Page::Plan,
            Page::Deliver,
        ] {
            let (_dir, work) = night()?;
            let mut h = harness(Some(work), page);
            problems.extend(
                backwards_in_a_row(&tab_stops(&mut h, 300))
                    .into_iter()
                    .map(|p| format!("{page:?}: {p}")),
            );
        }
        assert!(
            problems.is_empty(),
            "Tab runs right to left along a row: {problems:#?}"
        );
        Ok(())
    }
}
