use super::*;
use gpui::{Entity, TestAppContext, VisualTestContext, WindowVisibility};
use std::time::Duration;

static PANEL_TEST: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn draw(view: &mut VisualTestContext, elapsed: u64) {
    view.executor()
        .advance_clock(Duration::from_millis(elapsed));
    view.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear(cx);
    });
}

fn click(view: &mut VisualTestContext, selector: &'static str) {
    draw(view, 200);
    let point = view.debug_bounds(selector).expect(selector).center();
    view.simulate_mouse_move(point, None, Default::default());
    view.simulate_click(point, Default::default());
    view.run_until_parked();
    draw(view, 0);
}

fn second_click(view: &mut VisualTestContext, selector: &'static str) {
    let position = view.debug_bounds(selector).unwrap().center();
    view.simulate_mouse_move(position, None, Default::default());
    view.simulate_event(gpui::MouseDownEvent {
        position,
        click_count: 2,
        button: gpui::MouseButton::Left,
        ..Default::default()
    });
    view.simulate_event(gpui::MouseUpEvent {
        position,
        click_count: 2,
        button: gpui::MouseButton::Left,
        ..Default::default()
    });
}

fn change_page(panel: &Entity<Panel>, view: &mut VisualTestContext, page: Page) {
    view.update(|window, cx| {
        panel.update(cx, |panel, cx| {
            panel.navigate(page, window, cx);
            cx.notify();
        })
    });
    draw(view, 0);
    draw(view, 200);
}

fn publish_state(
    updates: &async_channel::Sender<Snapshot>,
    snapshot: &Snapshot,
    view: &mut VisualTestContext,
) {
    updates.try_send(snapshot.clone()).unwrap();
    view.run_until_parked();
    draw(view, 0);
    draw(view, 200);
}

fn control_fill(view: &mut VisualTestContext, selector: &'static str) -> Option<gpui::Hsla> {
    let bounds = view.debug_bounds(selector).expect(selector);
    view.update(|window, _| {
        let bounds = window
            .pixel_snap_bounds(bounds)
            .scale(window.scale_factor());
        window.painted_quads().iter().find_map(|quad| {
            (quad.bounds == bounds)
                .then(|| quad.background.as_solid())
                .flatten()
                .filter(|color| color.a > 0.)
        })
    })
}

#[gpui::test]
fn pointer_feedback_and_keyboard_focus_stay_local(cx: &mut TestAppContext) {
    let _guard = PANEL_TEST.lock().unwrap();
    cx.update(gpui_component::init);
    cx.update(popup::init);
    let (commands, requests) = async_channel::bounded(64);
    let (publish, updates) = async_channel::bounded(1);
    let mut snapshot = Snapshot::default();
    let mut entity = None;
    let (_, view) = cx.add_window_view(|window, cx| {
        let panel = cx.new(|cx| Panel::new(snapshot.clone(), commands, updates, window, cx));
        entity = Some(panel.clone());
        Root::new(panel, window, cx)
    });
    let panel = entity.unwrap();
    view.simulate_resize(size(px(440.), px(300.)));
    view.update(|window, _| window.activate_window());
    view.run_until_parked();
    let outside = gpui::point(px(10.), px(54.));
    for (appearance, reduced) in [(Appearance::Dark, false), (Appearance::Light, true)] {
        snapshot.settings.appearance = appearance;
        snapshot.settings.reduce_motion = reduced;
        publish_state(&publish, &snapshot, view);
        view.update(|window, cx| {
            assert!(window.is_window_active());
            cx.set_reduce_motion(reduced);
        });
        if !cfg!(debug_assertions) {
            continue;
        }
        click(view, "display");
        draw(view, 200);
        let opener = panel.update(view, |panel, _| panel.opener.clone().unwrap());
        click(view, "option-1");
        assert_eq!(
            requests.try_recv().unwrap(),
            Request::SetDisplay(false, 0, false)
        );
        assert_eq!(view.debug_bounds("popup-exit").is_none(), reduced);
        view.simulate_mouse_move(outside, None, Default::default());
        draw(view, 0);
        draw(view, 200);
        assert!(view.debug_bounds("popup-exit").is_none());
        assert!(view.debug_bounds("keyboard-ring").is_none());
        assert!(view.update(|window, _| opener.upgrade().unwrap().is_focused(window)));
        for id in ["display", "duration"] {
            assert_eq!(control_fill(view, id), None, "{id}");
        }
        view.simulate_keystrokes("shift-tab");
        draw(view, 0);
        let duration = view.debug_bounds("duration").unwrap();
        let toggle = view.debug_bounds("toggle").unwrap();
        assert!(duration.size.width < px(180.), "{duration:?}");
        assert!(toggle.size.width < px(140.), "{toggle:?}");
        let ring = view.debug_bounds("keyboard-ring").expect("keyboard focus");
        assert!(
            ring.left() >= duration.left()
                && ring.right() <= duration.right() + px(8.)
                && ring.top() >= duration.top()
                && ring.bottom() <= duration.bottom(),
            "{ring:?} {duration:?}"
        );
        assert_eq!(control_fill(view, "duration"), None);
        view.simulate_keystrokes("tab");
        draw(view, 0);
        view.simulate_keystrokes("enter");
        view.simulate_event(gpui::KeyUpEvent {
            keystroke: gpui::Keystroke::parse("enter").unwrap(),
        });
        draw(view, 0);
        draw(view, 200);
        panel.update(view, |panel, _| {
            assert_eq!(panel.popup, Some(Popup::Display))
        });
        let first = view.debug_bounds("option-0").unwrap();
        view.simulate_mouse_move(first.center(), None, Default::default());
        draw(view, 0);
        draw(view, 120);
        let hover = control_fill(view, "option-0").expect("menu hover");
        assert!(hover.s < 0.001 && hover.a <= 0.051);
        view.simulate_keystrokes("down down");
        draw(view, 0);
        assert_eq!(control_fill(view, "option-0"), None);
        assert!(view.debug_bounds("menu-cursor").is_some());
        view.simulate_mouse_move(first.center(), None, Default::default());
        draw(view, 0);
        draw(view, 120);
        assert!(view.debug_bounds("menu-cursor").is_none());
        assert_eq!(control_fill(view, "option-1"), None);
        view.simulate_keystrokes("escape");
        draw(view, 0);
        let display = view.debug_bounds("display").unwrap();
        let ring = view.debug_bounds("keyboard-ring").unwrap();
        assert!(
            ring.left() >= display.left()
                && ring.right() <= display.right() + px(8.)
                && ring.top() >= display.top()
                && ring.bottom() <= display.bottom(),
            "{ring:?} {display:?}"
        );
        view.simulate_mouse_move(outside, None, Default::default());
        draw(view, 200);
        assert!(view.debug_bounds("keyboard-ring").is_none());
        let rest = view.debug_bounds("switch-knob").unwrap();
        let position = view.debug_bounds("toggle").unwrap().center();
        view.simulate_mouse_move(position, None, Default::default());
        view.simulate_event(gpui::MouseDownEvent {
            button: gpui::MouseButton::Left,
            position,
            click_count: 1,
            ..Default::default()
        });
        draw(view, 0);
        draw(view, 60);
        assert!(view.debug_bounds("switch-knob").unwrap().size.width > rest.size.width);
        view.simulate_event(gpui::MouseUpEvent {
            button: gpui::MouseButton::Left,
            position,
            click_count: 1,
            ..Default::default()
        });
        view.simulate_mouse_move(outside, None, Default::default());
        draw(view, 0);
        draw(view, 120);
        assert_eq!(view.debug_bounds("switch-knob").unwrap(), rest);
        assert_eq!(requests.try_recv().unwrap(), Request::SetActive(true, 0));
        assert!(requests.is_empty());
        click(view, "duration");
        draw(view, 200);
        second_click(view, "option-1");
        panel.update(view, |panel, _| {
            assert_eq!(panel.popup, Some(Popup::Duration))
        });
        assert!(requests.is_empty());
        view.simulate_keystrokes("escape");
        draw(view, 0);
        if !reduced {
            let overlap = view
                .debug_bounds("popup-exit")
                .unwrap()
                .intersect(&view.debug_bounds("toggle").unwrap());
            assert!(overlap.size.height > px(10.));
            view.simulate_click(overlap.center(), Default::default());
            assert!(requests.is_empty());
        }
        draw(view, 200);
        second_click(view, "toggle");
        assert!(requests.is_empty());
        click(view, "more");
        click(view, "option-4");
        panel.update(view, |panel, _| assert_eq!(panel.popup, Some(Popup::Quit)));
        draw(view, 200);
        assert!(view.debug_bounds("keyboard-ring").is_none());
        let cancel = view.debug_bounds("option-0").unwrap().center();
        view.simulate_keystrokes("down");
        view.simulate_mouse_move(cancel, None, Default::default());
        view.simulate_keystrokes("enter");
        panel.update(view, |panel, _| assert!(panel.popup.is_none()));
        assert!(requests.is_empty());
    }
    if cfg!(debug_assertions) {
        let position = view.debug_bounds("toggle").unwrap().center();
        view.simulate_event(gpui::MouseDownEvent {
            button: gpui::MouseButton::Left,
            position,
            click_count: 1,
            ..Default::default()
        });
        view.deactivate_window();
        draw(view, 0);
        view.update(|window, _| window.activate_window());
        view.run_until_parked();
        draw(view, 0);
        view.simulate_event(gpui::MouseUpEvent {
            button: gpui::MouseButton::Left,
            position,
            click_count: 1,
            ..Default::default()
        });
        assert!(requests.is_empty());
        let close = view.debug_bounds("window-close").unwrap().center();
        view.simulate_mouse_move(close, None, Default::default());
        draw(view, 0);
        draw(view, 120);
        assert!(control_fill(view, "window-close").is_some());
        view.deactivate_window();
        draw(view, 0);
        assert!(control_fill(view, "window-close").is_none());
        view.simulate_mouse_move(outside, None, Default::default());
        view.update(|window, _| window.activate_window());
        view.run_until_parked();
        draw(view, 0);
        draw(view, 140);
        assert!(control_fill(view, "window-close").is_none());
        click(view, "more");
        view.deactivate_window();
        draw(view, 0);
        assert!(view.debug_bounds("popup-items").is_none());
        assert!(view.debug_bounds("keyboard-ring").is_none());
        assert!(requests.is_empty());
    }
}

#[gpui::test]
fn list_rows_choices_and_validation_feedback(cx: &mut TestAppContext) {
    let _guard = PANEL_TEST.lock().unwrap();
    cx.update(gpui_component::init);
    cx.update(popup::init);
    let (commands, _requests) = async_channel::bounded(64);
    let (_publish, updates) = async_channel::bounded(1);
    let mut entity = None;
    let (_, view) = cx.add_window_view(|window, cx| {
        let panel = cx.new(|cx| Panel::new(Snapshot::default(), commands, updates, window, cx));
        entity = Some(panel.clone());
        Root::new(panel, window, cx)
    });
    let panel = entity.unwrap();
    view.simulate_resize(size(px(480.), px(720.)));
    view.update(|window, _| window.activate_window());
    view.run_until_parked();
    view.update(|_, cx| cx.set_reduce_motion(false));
    change_page(&panel, view, Page::Profiles);
    if cfg!(debug_assertions) {
        let edit = view.debug_bounds("edit-1").unwrap();
        let play = view.debug_bounds("run-1").unwrap();
        view.simulate_mouse_move(edit.center(), None, Default::default());
        draw(view, 0);
        draw(view, 120);
        assert!(control_fill(view, "edit-1").unwrap().a <= 0.051);
        assert_eq!(control_fill(view, "run-1"), None);
        view.simulate_mouse_move(play.center(), None, Default::default());
        draw(view, 0);
        draw(view, 120);
        assert_eq!(control_fill(view, "edit-1"), None);
        assert!(control_fill(view, "run-1").unwrap().a <= 0.041);
    }
    change_page(&panel, view, Page::Duration);
    let marker = |view: &mut VisualTestContext| {
        view.update(|window, _| {
            window
                .painted_quads()
                .iter()
                .filter(|quad| {
                    quad.bounds.size.height == px(2.).scale(window.scale_factor())
                        && quad.bounds.size.width.0 > 4.
                })
                .min_by(|first, second| first.bounds.top().0.total_cmp(&second.bounds.top().0))
                .expect("timing indicator")
                .bounds
                .left()
                .0
        })
    };
    let start = marker(view);
    panel.update(view, |panel, cx| {
        panel.editor.timing = Timing::Until;
        cx.notify();
    });
    draw(view, 0);
    draw(view, 55);
    let middle = marker(view);
    draw(view, 150);
    let end = marker(view);
    assert!(start < middle && middle < end, "{start} {middle} {end}");
    if cfg!(debug_assertions) {
        click(view, "countdown");
        draw(view, 200);
        assert_eq!(control_fill(view, "countdown"), None);
        assert_eq!(control_fill(view, "minutes-45"), None);
        view.simulate_keystrokes("right");
        draw(view, 0);
        panel.update(view, |panel, _| {
            assert!(panel.editor.timing == Timing::Until)
        });
        assert_eq!(
            view.debug_bounds("keyboard-ring"),
            view.debug_bounds("until")
        );
        view.simulate_keystrokes("left");
        draw(view, 0);
        panel.update(view, |panel, _| {
            assert!(panel.editor.timing == Timing::Countdown)
        });
        view.simulate_keystrokes("tab");
        draw(view, 0);
        assert!(view.debug_bounds("keyboard-ring").is_none());
        view.update(|window, cx| {
            panel.update(cx, |panel, cx| {
                panel.editor.duration.set("0".into(), window, cx)
            })
        });
        view.run_until_parked();
        click(view, "apply-duration");
        draw(view, 200);
        assert!(view.debug_bounds("invalid-input").is_some());
        assert!(view.debug_bounds("panel-error").is_some());
        click(view, "minutes-60");
        draw(view, 200);
        assert!(view.debug_bounds("invalid-input").is_none());
        assert!(view.debug_bounds("panel-error").is_none());
        change_page(&panel, view, Page::Settings);
        assert_eq!(control_fill(view, "theme-System"), None);
        assert_eq!(control_fill(view, "language-System"), None);
        draw(view, 200);
        let language = view.debug_bounds("language-System").unwrap();
        let theme = view.debug_bounds("theme-System").unwrap();
        let autostart_label = view.debug_bounds("autostart-label").unwrap();
        let notify_label = view.debug_bounds("notify-label").unwrap();
        assert_eq!(language.left(), theme.left());
        assert_eq!(autostart_label.left(), notify_label.left());
        click(view, "notify");
        draw(view, 100);
        change_page(&panel, view, Page::Power);
        view.update(|window, cx| {
            panel.update(cx, |panel, cx| {
                panel.threshold.set("101".into(), window, cx);
            })
        });
        view.run_until_parked();
        click(view, "apply-threshold");
        draw(view, 200);
        assert!(view.debug_bounds("invalid-input").is_some());
        click(view, "manual-lid");
        assert!(view.debug_bounds("invalid-input").is_some());
        click(view, "invalid-input");
        view.simulate_keystrokes("ctrl-a");
        view.simulate_input("10");
        view.run_until_parked();
        draw(view, 0);
        assert!(view.debug_bounds("invalid-input").is_none());
        change_page(&panel, view, Page::Automation);
        click(view, "new-rule");
        panel.update(view, |panel, cx| {
            let profiles = &mut panel.state.settings.profiles;
            for id in 10..40 {
                let mut profile = profiles[0].clone();
                profile.id = id;
                profiles.push(profile);
            }
            cx.notify();
        });
        click(view, "rule-profiles");
        draw(view, 200);
        let menu = view.debug_bounds("popup-items").unwrap();
        let picker = view.debug_bounds("rule-profiles").unwrap();
        assert!(menu.top() > picker.bottom() && menu.bottom() < px(720.));
        let position = menu.center();
        view.simulate_mouse_move(position, None, Default::default());
        view.simulate_keystrokes("down");
        draw(view, 0);
        panel.update(view, |panel, _| assert_eq!(panel.cursor, Some(0)));
        view.simulate_event(gpui::ScrollEvent {
            position,
            delta: gpui::ScrollDelta::Pixels(gpui::point(px(0.), px(-220.))),
            ..Default::default()
        });
        view.simulate_keystrokes("enter");
        panel.update(view, |panel, _| {
            assert_eq!(panel.cursor, None);
            assert_eq!(panel.popup, Some(Popup::RuleProfiles));
        });
    }
}

#[gpui::test]
fn rule_profile_menu_follows_picker(cx: &mut TestAppContext) {
    if !cfg!(debug_assertions) {
        return;
    }
    let _guard = PANEL_TEST.lock().unwrap();
    cx.update(gpui_component::init);
    cx.update(popup::init);
    let (commands, _requests) = async_channel::bounded(64);
    let (publish, updates) = async_channel::bounded(1);
    let mut entity = None;
    let (_, view) = cx.add_window_view(|window, cx| {
        let panel = cx.new(|cx| Panel::new(Snapshot::default(), commands, updates, window, cx));
        entity = Some(panel.clone());
        Root::new(panel, window, cx)
    });
    let panel = entity.unwrap();
    view.update(|window, _| window.activate_window());
    view.simulate_scale_factor_change(2.);
    view.simulate_resize(size(px(440.), px(504.)));
    view.run_until_parked();
    let mut snapshot = Snapshot::default();
    snapshot.settings.language = Language::Chinese;
    publish_state(&publish, &snapshot, view);
    change_page(&panel, view, Page::Automation);
    click(view, "new-rule");
    click(view, "rule-profiles");
    for (width, height, above) in [(440., 504., false), (900., 720., false), (360., 280., true)] {
        view.simulate_resize(size(px(width), px(height)));
        view.run_until_parked();
        draw(view, 200);
        let picker = view.debug_bounds("rule-profiles").unwrap();
        let menu = view.debug_bounds("popup-items").unwrap();
        let gap = if above {
            picker.top() - menu.bottom()
        } else {
            menu.top() - picker.bottom()
        };
        assert!((px(6.)..=px(14.)).contains(&gap), "{picker:?} {menu:?}");
        assert!((picker.right() - menu.right() - px(6.)).abs() <= px(1.));
        assert!(menu.top() > px(6.) && menu.bottom() < px(height - 6.));
    }
    click(view, "option-1");
    panel.update(view, |panel, _| {
        assert_eq!(panel.rules.profile, 2);
        assert!(panel.popup.is_none());
    });
    snapshot.settings.language = Language::English;
    publish_state(&publish, &snapshot, view);
    click(view, "on-schedule");
    draw(view, 200);
    let bottom = view.debug_bounds("rule-profiles").unwrap().bottom();
    assert!(bottom > px(280.));
    panel.update(view, |panel, _| {
        panel
            .content_scroll
            .set_offset(gpui::point(px(0.), px(260.) - bottom));
    });
    click(view, "rule-profiles");
    draw(view, 200);
    let picker = view.debug_bounds("rule-profiles").unwrap();
    let menu = view.debug_bounds("popup-items").unwrap();
    assert!((px(6.)..=px(14.)).contains(&(picker.top() - menu.bottom())));
    view.simulate_keystrokes("escape");
    panel.update(view, |panel, _| assert!(panel.popup.is_none()));
}

#[gpui::test]
fn confirmations_and_draft_changes(cx: &mut TestAppContext) {
    let _guard = PANEL_TEST.lock().unwrap();
    cx.update(gpui_component::init);
    cx.update(popup::init);
    let (commands, requests) = async_channel::bounded(64);
    let (publish, updates) = async_channel::bounded(1);
    let mut snapshot = Snapshot::default();
    snapshot.supply.ac = Some(false);
    snapshot.settings.reduce_motion = true;
    let mut task = crate::automation::Task {
        id: 90,
        label: "Working".into(),
        rule: None,
        session: Default::default(),
    };
    task.session.start(Plan::default()).unwrap();
    snapshot.tasks.push(task);
    let mut entity = None;
    let (_, view) = cx.add_window_view(|window, cx| {
        let panel = cx.new(|cx| Panel::new(snapshot.clone(), commands, updates, window, cx));
        entity = Some(panel.clone());
        Root::new(panel, window, cx)
    });
    let panel = entity.unwrap();
    view.simulate_resize(size(px(360.), px(280.)));
    view.run_until_parked();
    draw(view, 0);
    draw(view, 200);
    if cfg!(debug_assertions) {
        let detail = view.debug_bounds("task-detail").unwrap();
        assert!(detail.bottom() <= px(280.), "{detail:?}");
        snapshot.lid_pending = true;
        publish_state(&publish, &snapshot, view);
        let tasks = view.debug_bounds("task-detail").unwrap();
        let recovery = view.debug_bounds("power-detail").unwrap();
        assert!(tasks.bottom() <= recovery.top() && recovery.bottom() <= px(280.));
        click(view, "more");
        assert!(view.debug_bounds("option-5").is_none());
        view.simulate_keystrokes("escape");
        click(view, "task-detail");
        snapshot.lid_pending = false;
        panel.update(view, |panel, _| assert_eq!(panel.page, Page::Tasks));
        assert_eq!(
            requests.try_recv().unwrap(),
            Request::WatchTimers(TimerFeed::Tasks)
        );
        click(view, "stop-all");
        panel.update(view, |panel, _| {
            assert_eq!(panel.popup, Some(Popup::StopAll))
        });
        let dialog = view.debug_bounds("popup-items").unwrap();
        assert!((dialog.center().x - px(180.)).abs() < px(2.), "{dialog:?}");
        assert!((dialog.center().y - px(140.)).abs() < px(2.), "{dialog:?}");
        second_click(view, "option-1");
        assert!(requests.is_empty());
        panel.update(view, |panel, _| {
            assert_eq!(panel.popup, Some(Popup::StopAll))
        });
        view.simulate_keystrokes("enter");
        panel.update(view, |panel, _| assert!(panel.popup.is_none()));
        assert!(requests.is_empty());
        click(view, "stop-all");
        snapshot.tasks[0].id += 1;
        publish_state(&publish, &snapshot, view);
        panel.update(view, |panel, _| {
            assert!(panel.popup.is_none());
            assert!(panel.message.is_some());
        });
        assert!(requests.is_empty());
        click(view, "stop-all");
        view.simulate_keystrokes("down enter");
        assert_eq!(
            requests.try_recv().unwrap(),
            Request::StopAll(snapshot.sessions())
        );
        for id in 92..=102 {
            let mut task = snapshot.tasks[0].clone();
            task.id = id;
            snapshot.tasks.push(task);
        }
        publish_state(&publish, &snapshot, view);
        change_page(&panel, view, Page::Tasks);
        second_click(view, "stop-91");
        assert!(requests.is_empty());
        let mut reached_end = false;
        for _ in 0..22 {
            view.simulate_keystrokes("tab");
            draw(view, 40);
            if view
                .debug_bounds("stop-102")
                .is_some_and(|bounds| bounds.bottom() <= px(280.))
            {
                reached_end = true;
                break;
            }
        }
        assert!(reached_end, "last task must scroll into the viewport");
        panel.update(view, |panel, _| {
            panel.content_scroll.set_offset(Default::default());
        });
        draw(view, 40);
        assert!(
            view.debug_bounds("stop-102")
                .is_none_or(|bounds| bounds.top() > px(280.))
        );
        view.simulate_keystrokes("enter");
        view.simulate_event(gpui::KeyUpEvent {
            keystroke: gpui::Keystroke::parse("enter").unwrap(),
        });
        draw(view, 40);
        assert!(requests.is_empty());
        assert!(view.debug_bounds("stop-102").unwrap().bottom() <= px(280.));
        let end_offset = panel.update(view, |panel, _| panel.content_scroll.offset());
        view.simulate_keystrokes("tab");
        draw(view, 40);
        view.update(|window, cx| {
            panel.update(cx, |panel, cx| {
                assert!(!panel.content_focus.contains_focused(window, cx));
                assert_eq!(panel.content_scroll.offset(), end_offset);
            });
        });
        view.simulate_keystrokes("shift-tab");
        draw(view, 40);
        for _ in 0..12 {
            view.simulate_keystrokes("shift-tab");
            draw(view, 40);
        }
        let first = view.debug_bounds("stop-91").unwrap();
        assert!(
            first.top() >= px(52.) && first.bottom() <= px(280.),
            "{first:?}"
        );
        snapshot.tasks.truncate(1);
        publish_state(&publish, &snapshot, view);
    }
    view.simulate_resize(size(px(460.), px(720.)));
    view.run_until_parked();
    change_page(&panel, view, Page::Power);
    while requests.try_recv().is_ok() {}
    if cfg!(debug_assertions) {
        click(view, "only-ac");
        panel.update(view, |panel, _| {
            assert!(matches!(panel.popup, Some(Popup::Protection(_))))
        });
        assert!(requests.is_empty());
        click(view, "option-1");
        let updated = Protection {
            plugged_only: true,
            ..Protection::default()
        };
        assert_eq!(
            requests.try_recv().unwrap(),
            Request::SetProtection {
                previous: snapshot.settings.protection,
                updated,
                affected: snapshot.affected(updated)
            }
        );
    }
    change_page(&panel, view, Page::Profiles);
    view.update(|window, cx| {
        panel.update(cx, |panel, cx| {
            panel.edit_profile(1, window, cx);
            panel.editor.duration.set("invalid".into(), window, cx);
            panel.editor.until.set("bad".into(), window, cx);
            cx.notify();
        });
    });
    draw(view, 200);
    if cfg!(debug_assertions) {
        click(view, "later");
        panel.update(view, |panel, _| assert_eq!(panel.profile_position, 1));
        let delete = view.debug_bounds("delete").unwrap();
        let viewport = view.update(|window, _| window.viewport_size());
        assert!(
            delete.bottom() <= viewport.height && delete.right() <= viewport.width,
            "{delete:?} in {viewport:?}"
        );
        click(view, "delete");
        panel.update(view, |panel, _| {
            assert_eq!(panel.popup, Some(Popup::DeleteProfile(1)))
        });
        view.simulate_keystrokes("escape");
        draw(view, 0);
        view.simulate_event(gpui::KeyDownEvent {
            keystroke: gpui::Keystroke::parse("escape").unwrap(),
            is_held: true,
            prefer_character_input: false,
        });
        panel.update(view, |panel, _| assert_eq!(panel.profile_id, Some(1)));
        click(view, "cancel-edit");
        assert!(requests.is_empty());
        click(view, "edit-1");
        panel.update(view, |panel, _| assert_eq!(panel.profile_position, 0));
        view.simulate_resize(size(px(360.), px(280.)));
        view.run_until_parked();
        draw(view, 200);
        snapshot.error = Some("请检查场景名称。\nPlease check the scene name.\n".repeat(8));
        publish_state(&publish, &snapshot, view);
        let error = view.debug_bounds("panel-error").unwrap();
        assert!(
            error.top() >= px(52.) && error.bottom() <= px(120.),
            "{error:?}"
        );
        assert!(error.size.height > px(20.));
        snapshot.error = None;
        publish_state(&publish, &snapshot, view);
        view.simulate_resize(size(px(460.), px(720.)));
        view.run_until_parked();
    }
    change_page(&panel, view, Page::Duration);
    panel.update(view, |panel, cx| {
        assert_eq!(panel.editor.duration.text(cx), "45");
        assert_eq!(panel.editor.until.text(cx), "23:30");
    });
    snapshot.settings.manual.start(Plan::default()).unwrap();
    publish_state(&publish, &snapshot, view);
    if cfg!(debug_assertions) {
        click(view, "apply-duration");
        panel.update(view, |panel, _| {
            assert_eq!(panel.popup, Some(Popup::Reset(Limit::Countdown(2700))))
        });
        click(view, "option-1");
        assert_eq!(
            requests.try_recv().unwrap(),
            Request::SetDuration {
                limit: Limit::Countdown(2700),
                generation: snapshot.settings.manual.generation,
                active: true,
            }
        );
    }
    change_page(&panel, view, Page::Automation);
    if cfg!(debug_assertions) {
        click(view, "new-rule");
        click(view, "rule-profiles");
        click(view, "option-2");
        panel.update(view, |panel, _| assert_eq!(panel.rules.profile, 3));
        click(view, "cancel-edit");
        panel.update(view, |panel, _| assert!(panel.rules.id.is_none()));
    }
    snapshot.tasks.clear();
    snapshot.settings.manual.stop();
    publish_state(&publish, &snapshot, view);
    change_page(&panel, view, Page::Tasks);
    if cfg!(debug_assertions) {
        click(view, "link-app");
        view.simulate_keystrokes("escape");
        panel.update(view, |panel, _| assert_eq!(panel.page, Page::Tasks));
    }
}

#[gpui::test]
fn home_scene_picker_and_tray_destinations(cx: &mut TestAppContext) {
    let _guard = PANEL_TEST.lock().unwrap();
    cx.update(gpui_component::init);
    cx.update(popup::init);
    let (commands, requests) = async_channel::bounded(32);
    let (publish, updates) = async_channel::bounded(1);
    let mut snapshot = Snapshot {
        target: PanelTarget::Duration,
        ..Snapshot::default()
    };
    snapshot.settings.reduce_motion = true;
    let mut entity = None;
    let (_, view) = cx.add_window_view(|window, cx| {
        let panel = cx.new(|cx| Panel::new(snapshot.clone(), commands, updates, window, cx));
        entity = Some(panel.clone());
        Root::new(panel, window, cx)
    });
    let panel = entity.unwrap();
    view.simulate_resize(size(px(360.), px(280.)));
    view.run_until_parked();
    panel.update(view, |panel, _| assert_eq!(panel.page, Page::Duration));
    assert_eq!(
        requests.try_recv().unwrap(),
        Request::WatchTimers(TimerFeed::Off)
    );
    snapshot.activation += 1;
    snapshot.target = PanelTarget::Profiles;
    publish_state(&publish, &snapshot, view);
    panel.update(view, |panel, _| {
        assert_eq!(panel.popup, Some(Popup::LeaveEditor(Page::Profiles)));
    });
    view.simulate_keystrokes("escape");
    panel.update(view, |panel, _| assert_eq!(panel.page, Page::Duration));
    snapshot.activation += 1;
    publish_state(&publish, &snapshot, view);
    view.simulate_keystrokes("down enter");
    panel.update(view, |panel, _| assert_eq!(panel.page, Page::Profiles));
    change_page(&panel, view, Page::Home);
    assert_eq!(
        requests.try_recv().unwrap(),
        Request::WatchTimers(TimerFeed::Home)
    );
    if cfg!(debug_assertions) {
        click(view, "scene");
        panel.update(view, |panel, _| {
            assert_eq!(panel.popup, Some(Popup::Scenes))
        });
        click(view, "option-3");
        let scene = snapshot.settings.profiles[3].clone();
        assert_eq!(
            requests.try_recv().unwrap(),
            Request::profile(&scene, &snapshot.settings.manual)
        );
        snapshot
            .settings
            .manual
            .start_scene(scene.id, scene.plan)
            .unwrap();
        snapshot.processed = 3;
        snapshot.accepted = true;
        publish_state(&publish, &snapshot, view);
        panel.update(view, |panel, _| assert_eq!(panel.page, Page::Home));
        click(view, "scene");
        click(view, "option-1");
        panel.update(view, |panel, _| {
            assert_eq!(panel.popup, Some(Popup::ReplaceProfile(2)))
        });
        view.simulate_keystrokes("escape");
        assert!(requests.is_empty());
        click(view, "scene");
        click(view, "option-1");
        snapshot.settings.manual.extend().unwrap();
        publish_state(&publish, &snapshot, view);
        panel.update(view, |panel, _| {
            assert!(panel.popup.is_none() && panel.message.is_some())
        });
        assert!(requests.is_empty());
        let bounds = view.debug_bounds("scene").unwrap();
        assert!(bounds.bottom() <= px(280.), "{bounds:?}");
        click(view, "scene");
        click(view, "option-5");
        panel.update(view, |panel, _| assert_eq!(panel.page, Page::Profiles));
        assert_eq!(
            requests.try_recv().unwrap(),
            Request::WatchTimers(TimerFeed::Off)
        );
        click(view, "back");
        assert_eq!(
            requests.try_recv().unwrap(),
            Request::WatchTimers(TimerFeed::Home)
        );
        click(view, "scene");
        click(view, "option-4");
        assert_eq!(requests.try_recv().unwrap(), Request::Stop(2, true));
    }
    snapshot.target = PanelTarget::Tasks;
    snapshot.activation += 1;
    publish_state(&publish, &snapshot, view);
    panel.update(view, |panel, _| assert_eq!(panel.page, Page::Tasks));
    assert_eq!(
        requests.try_recv().unwrap(),
        Request::WatchTimers(TimerFeed::Tasks)
    );
}

#[gpui::test]
fn compact_panel_navigation_and_transitions(cx: &mut TestAppContext) {
    let _guard = PANEL_TEST.lock().unwrap();
    cx.update(gpui_component::init);
    cx.update(popup::init);
    let (commands, requests) = async_channel::bounded(64);
    let (publish, updates) = async_channel::bounded(1);
    let mut snapshot = Snapshot::default();
    snapshot.settings.profiles[0].builtin = None;
    snapshot.settings.profiles[0].name = "My 工作".into();
    let mut entity = None;
    let (_, view) = cx.add_window_view(|window, cx| {
        let panel = cx.new(|cx| Panel::new(snapshot.clone(), commands, updates, window, cx));
        entity = Some(panel.clone());
        Root::new(panel, window, cx)
    });
    let panel = entity.unwrap();
    view.simulate_resize(size(px(440.), px(300.)));
    view.run_until_parked();
    view.update(|_, cx| cx.set_reduce_motion(false));
    draw(view, 0);
    draw(view, 200);
    if cfg!(debug_assertions) {
        let start = view.debug_bounds("switch-knob").unwrap().origin.x;
        click(view, "toggle");
        assert_eq!(requests.try_recv().unwrap(), Request::SetActive(true, 0));
        snapshot.settings.manual.start(Plan::default()).unwrap();
        snapshot.processed = 1;
        publish.try_send(snapshot.clone()).unwrap();
        view.run_until_parked();
        draw(view, 0);
        draw(view, 36);
        let middle = view.debug_bounds("switch-knob").unwrap().origin.x;
        assert!(
            middle > start && middle < start + px(34.),
            "{start:?} {middle:?}"
        );
        snapshot.settings.manual.active = false;
        publish.try_send(snapshot.clone()).unwrap();
        view.run_until_parked();
        draw(view, 0);
        draw(view, 55);
        let reversed = view.debug_bounds("switch-knob").unwrap().origin.x;
        assert!(
            reversed > start && reversed < middle,
            "{start:?} {reversed:?} {middle:?}"
        );
        snapshot.settings.manual.active = true;
        publish.try_send(snapshot.clone()).unwrap();
        view.run_until_parked();
        draw(view, 0);
        draw(view, 200);
        assert_eq!(
            view.debug_bounds("switch-knob").unwrap().origin.x,
            start + px(34.)
        );
        assert!(view.debug_bounds("task-detail").is_none());
        click(view, "more");
        let opening = view.debug_bounds("popup-items").unwrap().top();
        draw(view, 45);
        let moving = view.debug_bounds("popup-items").unwrap().top();
        draw(view, 200);
        let settled = view.debug_bounds("popup-items").unwrap().top();
        assert!(
            opening < moving && moving < settled,
            "{opening:?} {moving:?} {settled:?}"
        );
        view.simulate_keystrokes("escape");
        draw(view, 0);
        for _ in 0..2 {
            change_page(&panel, view, Page::Settings);
            assert_eq!(
                requests.try_recv().unwrap(),
                Request::WatchTimers(TimerFeed::Off)
            );
            view.update(|window, cx| {
                panel.update(cx, |panel, cx| panel.back(window, cx));
            });
            assert_eq!(
                requests.try_recv().unwrap(),
                Request::WatchTimers(TimerFeed::Home)
            );
            draw(view, 0);
            let exiting = view.debug_bounds("home-status").unwrap().left();
            draw(view, 200);
            let settled = view.debug_bounds("home-status").unwrap().left();
            assert!(exiting < settled, "{exiting:?} {settled:?}");
        }
        snapshot.settings.reduce_motion = true;
        snapshot.settings.manual.stop();
        publish.try_send(snapshot.clone()).unwrap();
        view.run_until_parked();
        draw(view, 0);
        assert_eq!(view.debug_bounds("switch-knob").unwrap().origin.x, start);
        assert!(view.debug_bounds("task-detail").is_none());
        click(view, "more");
        assert_eq!(view.debug_bounds("popup-items").unwrap().top(), settled);
        panel.update(view, |panel, _| assert_eq!(panel.popup, Some(Popup::More)));
        view.simulate_keystrokes("tab tab shift-tab");
        panel.update(view, |panel, _| assert_eq!(panel.cursor, Some(0)));
        view.simulate_keystrokes("escape");
        click(view, "scene");
        view.simulate_keystrokes("up enter");
        panel.update(view, |panel, _| assert_eq!(panel.page, Page::Profiles));
        assert_eq!(
            requests.try_recv().unwrap(),
            Request::WatchTimers(TimerFeed::Off)
        );
        click(view, "edit-1");
        panel.update(view, |panel, _| assert_eq!(panel.profile_id, Some(1)));
        view.simulate_keystrokes("escape");
        panel.update(view, |panel, _| assert!(panel.profile_id.is_none()));
        click(view, "back");
        assert_eq!(
            requests.try_recv().unwrap(),
            Request::WatchTimers(TimerFeed::Home)
        );
        click(view, "duration");
        click(view, "option-2");
        assert_eq!(
            requests.try_recv().unwrap(),
            Request::SetDuration {
                limit: Limit::Countdown(1800),
                generation: 2,
                active: false
            }
        );
        snapshot.processed = 4;
        snapshot.accepted = true;
        snapshot
            .settings
            .manual
            .change_limit(Limit::Countdown(1800), 2, false)
            .unwrap();
        publish.try_send(snapshot.clone()).unwrap();
        view.run_until_parked();
        click(view, "display");
        view.simulate_keystrokes("escape");
        panel.update(view, |panel, _| assert!(panel.popup.is_none()));
        click(view, "more");
        view.simulate_click(gpui::point(px(30.), px(100.)), Default::default());
        panel.update(view, |panel, _| assert!(panel.popup.is_none()));
        assert!(requests.is_empty());
        for (keys, destination) in [
            ("tab enter", Page::Link),
            ("down down enter", Page::Automation),
            ("tab tab tab enter", Page::Power),
            ("shift-tab shift-tab enter", Page::Settings),
        ] {
            click(view, "more");
            view.simulate_keystrokes(keys);
            panel.update(view, |panel, _| assert_eq!(panel.page, destination));
            assert_eq!(
                requests.try_recv().unwrap(),
                Request::WatchTimers(TimerFeed::Off)
            );
            click(view, "back");
            assert_eq!(
                requests.try_recv().unwrap(),
                Request::WatchTimers(TimerFeed::Home)
            );
        }
    }
    view.simulate_visibility_change(WindowVisibility::Hidden);
    view.run_until_parked();
    assert_eq!(
        requests.try_recv().unwrap(),
        Request::WatchTimers(TimerFeed::Off)
    );
    view.simulate_visibility_change(WindowVisibility::Visible);
    view.run_until_parked();
    assert_eq!(
        requests.try_recv().unwrap(),
        Request::WatchTimers(TimerFeed::Home)
    );
    for (language, title, reading) in [
        (Language::Chinese, "Caffeine · 控制中心", "阅读"),
        (Language::English, "Caffeine · Control Center", "Reading"),
    ] {
        snapshot.settings.language = language;
        publish.try_send(snapshot.clone()).unwrap();
        view.run_until_parked();
        assert_eq!(view.window_title().as_deref(), Some(title));
        assert_eq!(snapshot.settings.profiles[0].label(), "My 工作");
        assert_eq!(snapshot.settings.profiles[1].label(), reading);
        for (width, height, scale) in [(360., 280., 1.), (440., 300., 1.5), (760., 540., 2.)] {
            view.simulate_scale_factor_change(scale);
            view.simulate_resize(size(px(width), px(height)));
            view.run_until_parked();
            for (page, selector) in [
                (Page::Home, "display"),
                (Page::Duration, "apply-duration"),
                (Page::Profiles, "run-1"),
                (Page::Automation, "new-rule"),
                (Page::Power, "manual-lid"),
                (Page::Settings, "language-English"),
                (Page::Tasks, "link-app"),
                (Page::Link, "search"),
            ] {
                change_page(&panel, view, page);
                if cfg!(debug_assertions) {
                    let control = view.debug_bounds(selector).expect(selector);
                    let close = view.debug_bounds("window-close").unwrap();
                    assert!(
                        control.left() >= px(0.) && control.right() <= px(width),
                        "{selector} {control:?}"
                    );
                    assert!(close.right() <= px(width));
                    let minimize = view.debug_bounds("window-minimize").unwrap();
                    assert!(view.debug_bounds("window-maximize").is_none());
                    assert!(view.debug_bounds("window-restore").is_none());
                    assert_eq!(minimize.top(), close.top());
                    assert_eq!(minimize.bottom(), close.bottom());
                    assert_eq!(minimize.right(), close.left());
                    if page == Page::Home {
                        assert!(control.bottom() <= px(height));
                        assert!(view.debug_bounds("scene").unwrap().bottom() <= px(height));
                        for popup in [
                            Popup::More,
                            Popup::Duration,
                            Popup::Display,
                            Popup::Scenes,
                            Popup::Quit,
                        ] {
                            view.update(|window, cx| {
                                panel.update(cx, |panel, cx| panel.show(popup, window, cx))
                            });
                            draw(view, 0);
                            draw(view, 200);
                            let menu = view.debug_bounds("popup-items").unwrap();
                            assert!(
                                menu.left() >= px(0.)
                                    && menu.right() <= px(width)
                                    && menu.top() >= px(0.)
                                    && menu.bottom() <= px(height),
                                "{popup:?} {menu:?}"
                            );
                            assert!(menu.size.height > px(40.));
                            if popup == Popup::More {
                                let options =
                                    ["option-0", "option-1", "option-2", "option-3", "option-4"]
                                        .map(|id| view.debug_bounds(id).unwrap());
                                assert!(view.debug_bounds("option-5").is_none());
                                assert!(options[4].bottom() <= menu.bottom());
                                for (index, pair) in options.windows(2).enumerate() {
                                    let gap = pair[1].top() - pair[0].bottom();
                                    assert_eq!(gap > px(0.), index == 1 || index == 3);
                                }
                            }
                            view.update(|window, cx| {
                                panel.update(cx, |panel, cx| panel.dismiss(window, cx))
                            });
                        }
                    }
                }
            }
        }
    }
    change_page(&panel, view, Page::Duration);
    snapshot.processed = panel.update(view, |panel, _| {
        panel.change_duration(Limit::Countdown(900));
        panel.sent
    });
    snapshot.accepted = false;
    publish.try_send(snapshot.clone()).unwrap();
    view.run_until_parked();
    panel.update(view, |panel, _| {
        assert_eq!(panel.page, Page::Duration);
        panel.change_duration(Limit::Countdown(900));
    });
    snapshot.processed += 1;
    snapshot.accepted = true;
    snapshot.error = Some(tr::process_error().into());
    publish.try_send(snapshot).unwrap();
    view.run_until_parked();
    panel.update(view, |panel, _| assert_eq!(panel.page, Page::Home));
}

#[gpui::test]
fn content_controls_share_one_alignment_grid(cx: &mut TestAppContext) {
    if !cfg!(debug_assertions) {
        return;
    }
    let _guard = PANEL_TEST.lock().unwrap();
    cx.update(gpui_component::init);
    cx.update(popup::init);
    let (commands, _requests) = async_channel::bounded(64);
    let (publish, updates) = async_channel::bounded(1);
    let mut snapshot = Snapshot::default();
    snapshot.settings.reduce_motion = true;
    snapshot.settings.rules.push(crate::automation::Rule {
        id: 7,
        trigger: crate::automation::Trigger::Connected,
        profile: 1,
        require_ac: false,
        enabled: true,
    });
    let mut task = crate::automation::Task {
        id: 90,
        label: "Working".into(),
        rule: None,
        session: Default::default(),
    };
    task.session.start(Plan::default()).unwrap();
    snapshot.tasks.push(task);
    let mut entity = None;
    let (_, view) = cx.add_window_view(|window, cx| {
        let panel = cx.new(|cx| Panel::new(snapshot.clone(), commands, updates, window, cx));
        entity = Some(panel.clone());
        Root::new(panel, window, cx)
    });
    let panel = entity.unwrap();
    view.simulate_resize(size(px(460.), px(720.)));
    view.update(|window, _| window.activate_window());
    view.run_until_parked();
    panel.update(view, |panel, cx| {
        panel.system_reduced = false;
        cx.notify();
    });
    publish_state(&publish, &snapshot, view);

    let left = px(25.);
    let right = px(435.);
    let bounds = |view: &mut VisualTestContext, selector: &'static str| {
        view.debug_bounds(selector)
            .unwrap_or_else(|| panic!("missing bounds for {selector}"))
    };

    assert_eq!(bounds(view, "home-status").left(), left);
    assert_eq!(bounds(view, "duration").right(), right);
    assert_eq!(bounds(view, "display").right(), right);
    assert_eq!(bounds(view, "scene").right(), right);
    assert_eq!(bounds(view, "toggle").right(), right);
    assert_eq!(bounds(view, "task-detail").left(), left);
    assert_eq!(bounds(view, "task-detail").right(), right);
    assert_eq!(bounds(view, "task-detail-text").left(), left + px(25.));

    change_page(&panel, view, Page::Settings);
    assert_eq!(bounds(view, "theme-System").left(), left);
    for (label, control) in [
        ("reduce-motion-label", "reduce-motion"),
        ("autostart-label", "autostart"),
        ("notify-label", "notify"),
    ] {
        assert_eq!(bounds(view, label).left(), left, "{label}");
        assert_eq!(bounds(view, control).right(), right, "{control}");
        assert_eq!(bounds(view, "switch-track").right(), right);
    }

    change_page(&panel, view, Page::Power);
    for (label, control) in [
        ("manual-lid-label", "manual-lid"),
        ("only-ac-label", "only-ac"),
    ] {
        assert_eq!(bounds(view, label).left(), left, "{label}");
        assert_eq!(bounds(view, control).right(), right, "{control}");
        assert_eq!(bounds(view, "switch-track").right(), right);
    }

    change_page(&panel, view, Page::Profiles);
    assert_eq!(bounds(view, "edit-1").left(), left - px(6.));
    assert_eq!(bounds(view, "run-1").right(), right);
    assert_eq!(bounds(view, "new-profile").left(), left);
    view.update(|window, cx| {
        panel.update(cx, |panel, cx| panel.edit_profile(1, window, cx));
    });
    draw(view, 200);
    for (label, control) in [
        ("draft-display-label", "draft-display"),
        ("draft-lid-label", "draft-lid"),
        ("pinned-label", "pinned"),
    ] {
        assert_eq!(bounds(view, label).left(), left, "{label}");
        assert_eq!(bounds(view, control).right(), right, "{control}");
        assert_eq!(bounds(view, "switch-track").right(), right);
    }
    assert_eq!(bounds(view, "save-profile").left(), left);

    change_page(&panel, view, Page::Automation);
    assert_eq!(bounds(view, "new-rule").right(), right);
    assert_eq!(bounds(view, "edit-rule-7").left(), left - px(6.));
    assert_eq!(bounds(view, "toggle-rule-7").right(), right + px(6.));
    assert_eq!(bounds(view, "switch-track").right(), right);

    click(view, "new-rule");
    click(view, "on-display");
    draw(view, 200);
    assert_eq!(bounds(view, "rule-profile-label").left(), left);
    for (label, control) in [
        ("require-ac-label", "require-ac"),
        ("rule-enabled-label", "rule-enabled"),
    ] {
        assert_eq!(bounds(view, label).left(), left, "{label}");
        assert_eq!(bounds(view, control).right(), right, "{control}");
        assert_eq!(bounds(view, "switch-track").right(), right);
    }
    assert_eq!(bounds(view, "rule-profiles").right(), right);
    assert_eq!(bounds(view, "save-rule").left(), left);
}
