use super::*;
use gpui::{Keystroke, MouseButton, div};
use widgets::icon;

gpui::actions!(caffeine, [NextOption, PreviousOption]);

pub(super) fn init(cx: &mut App) {
    cx.bind_keys([
        gpui::KeyBinding::new("tab", NextOption, Some("CaffeinePopup")),
        gpui::KeyBinding::new("shift-tab", PreviousOption, Some("CaffeinePopup")),
    ]);
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Popup {
    More,
    Duration,
    Display,
    Scenes,
    Quit,
    LeaveEditor(Page),
    ReplaceProfile(u32),
    Reset(Limit),
    RuleProfiles,
    DeleteProfile(u32),
    DeleteRule(u32),
    StopAll,
    Protection(Protection),
}

impl Popup {
    pub(super) fn confirmation(self) -> bool {
        !matches!(
            self,
            Self::More | Self::Duration | Self::Display | Self::Scenes | Self::RuleProfiles
        )
    }

    pub(super) fn stale(self, previous: &Snapshot, next: &Snapshot) -> bool {
        match self {
            Self::StopAll => previous.sessions() != next.sessions(),
            Self::Protection(guard) => {
                previous.settings.protection != next.settings.protection
                    || previous.affected(guard) != next.affected(guard)
            }
            Self::Scenes | Self::ReplaceProfile(_)
                if previous.settings.profiles != next.settings.profiles =>
            {
                true
            }
            Self::Reset(_)
            | Self::ReplaceProfile(_)
            | Self::Duration
            | Self::Display
            | Self::Scenes => {
                let before = &previous.settings.manual;
                let after = &next.settings.manual;
                (before.generation, before.active) != (after.generation, after.active)
            }
            _ => false,
        }
    }
}

#[derive(Default)]
pub(super) struct MenuMotion {
    visible: Option<Popup>,
    fade: motion::Fade,
}

impl MenuMotion {
    fn frame(&mut self, popup: Option<Popup>, window: &Window, cx: &App) -> Option<(Popup, f32)> {
        if popup.is_some() && self.visible != popup {
            self.fade = motion::Fade::default();
            self.visible = popup;
        }
        let visible = self.visible?;
        let opacity = self.fade.update(
            popup.is_some(),
            cx.background_executor().now(),
            140,
            100,
            cx.reduce_motion() || (popup.is_none() && !window.is_window_active()),
        );
        if self.fade.running() {
            window.request_animation_frame();
        } else if popup.is_none() {
            self.visible = None;
            return None;
        }
        Some((visible, opacity))
    }
}

#[derive(Clone, Copy)]
enum Action {
    Go(Page),
    LeaveEditor(Page),
    Open(Popup),
    Duration(Limit),
    Display(bool),
    Extend,
    Stop,
    Reset(Limit),
    SelectProfile(u32),
    Profile(u32),
    Pick(u32),
    DeleteProfile(u32),
    DeleteRule(u32),
    StopAll,
    Protect(Protection),
    Quit,
    Cancel,
}

struct Item {
    label: String,
    symbol: &'static str,
    action: Action,
    selected: bool,
}

impl Item {
    fn new(label: impl Into<String>, symbol: &'static str, action: Action) -> Self {
        Self {
            label: label.into(),
            symbol,
            action,
            selected: false,
        }
    }
}

impl Panel {
    pub(super) fn show(&mut self, popup: Popup, window: &mut Window, cx: &mut Context<Self>) {
        if matches!(
            popup,
            Popup::Duration
                | Popup::Display
                | Popup::Scenes
                | Popup::ReplaceProfile(_)
                | Popup::Reset(_)
        ) {
            let manual = &self.state.settings.manual;
            self.editing_session = (manual.generation, manual.active);
        }
        self.cursor = None;
        self.opener = window.focused(cx).map(|handle| handle.downgrade());
        self.menu_scroll = gpui::ScrollHandle::new();
        self.popup = Some(popup);
        self.message = None;
        window.focus(&self.focus, cx);
        cx.notify();
    }

    pub(super) fn dismiss(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.cursor = None;
        self.popup = None;
        self.menu_dismissed = true;
        let opener = self.opener.take().and_then(|handle| handle.upgrade());
        window.focus(opener.as_ref().unwrap_or(&self.focus), cx);
        cx.notify();
    }

    fn items(&self, popup: Popup) -> Vec<Item> {
        let manual = &self.state.settings.manual;
        match popup {
            Popup::Scenes => {
                let current = self
                    .state
                    .settings
                    .current_profile()
                    .map(|profile| profile.id);
                let mut options = Vec::new();
                for profile in &self.state.settings.profiles {
                    let mut item = Item::new(
                        self.state.settings.profile_title(profile),
                        "play",
                        Action::SelectProfile(profile.id),
                    );
                    item.selected = current == Some(profile.id);
                    options.push(item);
                }
                options.push(Item::new(
                    tr::manage_profiles(),
                    "layers",
                    Action::Go(Page::Profiles),
                ));
                if manual.is_scene() {
                    options.push(Item::new(tr::end_scene(), "square", Action::Stop));
                }
                options
            }
            Popup::RuleProfiles => self
                .state
                .settings
                .profiles
                .iter()
                .map(|profile| {
                    let mut item = Item::new(
                        self.state.settings.profile_title(profile),
                        "",
                        Action::Pick(profile.id),
                    );
                    item.selected = profile.id == self.rules.profile;
                    item
                })
                .collect(),
            Popup::More => vec![
                Item::new(tr::manage_profiles(), "layers", Action::Go(Page::Profiles)),
                Item::new(tr::link_app(), "app-window", Action::Go(Page::Link)),
                Item::new(tr::session_list(), "list-checks", Action::Go(Page::Tasks)),
                Item::new(tr::rules(), "workflow", Action::Go(Page::Automation)),
                Item::new(tr::power_lid(), "battery-charging", Action::Go(Page::Power)),
                Item::new(tr::preferences(), "settings-2", Action::Go(Page::Settings)),
                Item::new(tr::quit_app(), "log-out", Action::Open(Popup::Quit)),
            ],
            Popup::Duration => {
                let mut options = Vec::new();
                if manual.active && manual.remaining.is_some() {
                    options.push(Item::new(tr::extend(), "plus", Action::Extend));
                }
                for limit in Limit::CHOICES {
                    let mut item = Item::new(limit.label(), "", Action::Duration(limit));
                    item.selected = manual.plan.limit == limit;
                    options.push(item);
                }
                let mut custom = Item::new(tr::custom(), "pencil", Action::Go(Page::Duration));
                custom.selected = !Limit::CHOICES.contains(&manual.plan.limit);
                options.push(custom);
                if manual.in_progress() {
                    options.push(Item::new(tr::end_awake(), "square", Action::Stop));
                }
                options
            }
            Popup::Display => [true, false]
                .into_iter()
                .map(|display| {
                    let mut item = Item::new(
                        if display {
                            tr::display_on()
                        } else {
                            tr::display_off()
                        },
                        if display { "monitor" } else { "moon" },
                        Action::Display(display),
                    );
                    item.selected = display == manual.plan.display;
                    item
                })
                .chain([Item::new(
                    tr::power_lid(),
                    "laptop",
                    Action::Go(Page::Power),
                )])
                .collect(),
            Popup::Quit => vec![
                Item::new(tr::cancel(), "arrow-left", Action::Cancel),
                Item::new(tr::quit_app(), "log-out", Action::Quit),
            ],
            Popup::LeaveEditor(page) => vec![
                Item::new(tr::cancel(), "arrow-left", Action::Cancel),
                Item::new(tr::leave_editor(), "arrow-left", Action::LeaveEditor(page)),
            ],
            Popup::ReplaceProfile(id) => vec![
                Item::new(tr::cancel(), "arrow-left", Action::Cancel),
                Item::new(
                    if self
                        .state
                        .settings
                        .current_profile()
                        .is_some_and(|profile| profile.id == id)
                    {
                        tr::restart_scene()
                    } else {
                        tr::replace()
                    },
                    "play",
                    Action::Profile(id),
                ),
            ],
            Popup::Reset(limit) => vec![
                Item::new(tr::cancel(), "arrow-left", Action::Cancel),
                Item::new(tr::apply(), "check", Action::Reset(limit)),
            ],
            Popup::StopAll => vec![
                Item::new(tr::cancel(), "arrow-left", Action::Cancel),
                Item::new(tr::confirm_stop(), "square", Action::StopAll),
            ],
            Popup::DeleteProfile(id) | Popup::DeleteRule(id) => vec![
                Item::new(tr::cancel(), "arrow-left", Action::Cancel),
                Item::new(
                    tr::confirm_delete(),
                    "",
                    if matches!(popup, Popup::DeleteProfile(_)) {
                        Action::DeleteProfile(id)
                    } else {
                        Action::DeleteRule(id)
                    },
                ),
            ],
            Popup::Protection(guard) => vec![
                Item::new(tr::cancel(), "arrow-left", Action::Cancel),
                Item::new(tr::apply(), "check", Action::Protect(guard)),
            ],
        }
    }

    pub(super) fn change_protection(
        &mut self,
        guard: Protection,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let affected = self.state.affected(guard);
        if affected.manual.is_some() || !affected.tasks.is_empty() {
            self.show(Popup::Protection(guard), window, cx);
        } else {
            self.apply_protection(guard);
        }
    }

    fn apply_protection(&mut self, updated: Protection) {
        self.send(Request::SetProtection {
            previous: self.state.settings.protection,
            updated,
            affected: self.state.affected(updated),
        });
    }

    pub(super) fn change_duration(&mut self, limit: Limit) {
        let (generation, active) = self.editing_session;
        self.submit(
            Request::SetDuration {
                limit,
                generation,
                active,
            },
            Page::Home,
        );
    }

    pub(super) fn select_profile(&mut self, id: u32, window: &mut Window, cx: &mut Context<Self>) {
        if self.state.settings.manual.in_progress() {
            self.show(Popup::ReplaceProfile(id), window, cx);
        } else {
            self.run_profile(id);
        }
    }

    fn run_profile(&mut self, id: u32) {
        let settings = &self.state.settings;
        match settings.profile(id) {
            Ok(profile) => self.submit(Request::profile(profile, &settings.manual), Page::Home),
            Err(message) => self.message = Some(message),
        }
    }

    fn choose(&mut self, action: Action, window: &mut Window, cx: &mut Context<Self>) {
        self.dismiss(window, cx);
        let manual = &self.state.settings.manual;
        if matches!(
            action,
            Action::Duration(_)
                | Action::Display(_)
                | Action::Reset(_)
                | Action::Extend
                | Action::Stop
                | Action::SelectProfile(_)
                | Action::Profile(_)
        ) && self.editing_session != (manual.generation, manual.active)
        {
            self.message = Some(tr::session_changed().into());
            return;
        }
        match action {
            Action::Go(page) => self.navigate(page, window, cx),
            Action::LeaveEditor(page) => {
                self.parents.clear();
                self.navigate(page, window, cx);
            }
            Action::Open(popup) => self.show(popup, window, cx),
            Action::Duration(limit) if manual.in_progress() => {
                self.show(Popup::Reset(limit), window, cx)
            }
            Action::Duration(limit) | Action::Reset(limit) => self.change_duration(limit),
            Action::Extend => self.send(Request::Extend(manual.generation)),
            Action::Stop => self.send(Request::Stop(manual.generation, manual.active)),
            Action::Display(value) => {
                self.send(Request::SetDisplay(value, manual.generation, manual.active))
            }
            Action::SelectProfile(id) => self.select_profile(id, window, cx),
            Action::Profile(id) => self.run_profile(id),
            Action::Pick(id) => self.rules.profile = id,
            Action::DeleteProfile(id) => self.submit(Request::DeleteProfile(id), Page::Profiles),
            Action::DeleteRule(id) => self.submit(Request::DeleteRule(id), Page::Automation),
            Action::StopAll => self.send(Request::StopAll(self.state.sessions())),
            Action::Protect(guard) => self.apply_protection(guard),
            Action::Quit => self.send(Request::Quit),
            Action::Cancel => {}
        }
    }

    pub(super) fn move_cursor(&mut self, reverse: bool, cx: &mut Context<Self>) {
        let Some(popup) = self.popup else { return };
        let count = self.items(popup).len();
        if count == 0 {
            return;
        }
        let index = if reverse {
            (self.cursor.unwrap_or(0) + count - 1) % count
        } else {
            (self.cursor.unwrap_or(count - 1) + 1) % count
        };
        self.cursor = Some(index);
        self.menu_scroll
            .scroll_to_item(if popup.confirmation() { 1 } else { index });
        cx.notify();
    }

    pub(super) fn menu_key(
        &mut self,
        key: &Keystroke,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(popup) = self.popup else {
            return false;
        };
        let items = self.items(popup);
        match key.key.as_str() {
            "escape" => self.dismiss(window, cx),
            "up" | "down" | "tab" | "left" | "right" => {
                if popup.confirmation() && key.key != "tab" && self.cursor.is_none() {
                    self.cursor = Some(0);
                }
                self.move_cursor(
                    matches!(key.key.as_str(), "up" | "left") || key.modifiers.shift,
                    cx,
                );
            }
            "enter" | "space" => {
                if let Some(item) = self.cursor.and_then(|index| items.get(index)) {
                    self.choose(item.action, window, cx);
                } else if popup.confirmation() {
                    self.dismiss(window, cx);
                }
            }
            _ => return false,
        }
        cx.notify();
        true
    }

    fn clear_menu_cursor<Event>(&mut self, _: &Event, _: &mut Window, cx: &mut Context<Self>) {
        if self.cursor.take().is_some() {
            cx.notify();
        }
    }

    pub(super) fn menu_overlay(
        &mut self,
        colors: Palette,
        window: &Window,
        cx: &Context<Self>,
    ) -> Option<Div> {
        let (popup, opacity) = self.menu_motion.frame(self.popup, window, cx)?;
        let closing = self.popup.is_none();
        let items = self.items(popup);
        let help = match popup {
            Popup::Quit => Some(tr::quit_help().to_owned()),
            Popup::LeaveEditor(page) => Some(tr::discard_draft(page.title())),
            Popup::StopAll => Some(tr::stop_all_help().to_owned()),
            Popup::DeleteProfile(id) => Some(tr::delete_profile(
                self.state
                    .settings
                    .profile(id)
                    .map(|profile| profile.label())
                    .unwrap_or_default(),
            )),
            Popup::DeleteRule(_) => Some(tr::delete_rule().to_owned()),
            Popup::Protection(guard) => {
                let affected = self.state.affected(guard);
                let mut lines = Vec::new();
                if affected.manual.is_some() {
                    lines.push(tr::pause_awake().to_owned());
                }
                if !affected.tasks.is_empty() {
                    lines.push(tr::interrupt_tasks(affected.tasks.len()));
                }
                Some(lines.join("\n"))
            }
            Popup::Reset(limit) => Some(self.state.settings.manual.reset_prompt(limit)),
            Popup::ReplaceProfile(id) => self.state.settings.scene_prompt(id),
            _ => None,
        };
        let compact = window.viewport_size().height < px(320.);
        let row_height = if compact && items.len() > 7 {
            28.
        } else if compact {
            30.
        } else {
            36.
        };
        let confirmation = popup.confirmation();
        let profiles = matches!(popup, Popup::RuleProfiles | Popup::Scenes);
        let width = if confirmation || profiles {
            px(340.).min(window.viewport_size().width - px(32.))
        } else {
            px(216.)
        };
        let more = popup == Popup::More;
        let mut options = column()
            .id("popup-items")
            .debug_selector(|| {
                if closing {
                    "popup-exit".into()
                } else {
                    "popup-items".into()
                }
            })
            .overflow_y_scroll()
            .on_scroll(cx.listener(Self::clear_menu_cursor))
            .track_scroll(&self.menu_scroll)
            .max_h(window.viewport_size().height - px(if more { 64. } else { 36. }))
            .gap_0()
            .when_some(help, |menu, text| {
                menu.child(div().flex_shrink_0().p(px(10.)).child(text))
            });
        let mut buttons = row().flex_shrink_0().flex_wrap().justify_end().p(px(6.));
        for (index, item) in items.into_iter().enumerate() {
            let action = item.action;
            let danger = matches!(
                action,
                Action::Stop
                    | Action::LeaveEditor(_)
                    | Action::Quit
                    | Action::StopAll
                    | Action::DeleteProfile(_)
                    | Action::DeleteRule(_)
                    | Action::Protect(_)
            );
            let pointed = window.last_input_was_keyboard() && self.cursor == Some(index);
            let detail = match action {
                Action::Go(Page::Tasks) => Some(
                    (self.state.tasks.len()
                        + usize::from(self.state.settings.manual.in_progress()))
                    .to_string(),
                ),
                Action::SelectProfile(id) => self
                    .state
                    .settings
                    .profile(id)
                    .ok()
                    .map(|profile| profile.plan.limit.label()),
                _ => None,
            };
            let label = match &detail {
                Some(detail) => format!("{} · {detail}", item.label),
                None => item.label.clone(),
            };
            let id = format!("option-{index}");
            let target = if closing {
                motion::Target::FadingMenu
            } else {
                motion::Target::Menu
            };
            let entry = if closing {
                row().id(id).min_w_0().flex_shrink_0().rounded(px(8.))
            } else {
                colors
                    .action(id, label, cx, move |panel, window, cx| {
                        if panel.popup == Some(popup) {
                            panel.choose(action, window, cx);
                        }
                    })
                    .tab_stop(false)
                    .when(pointed, |item| item.debug_selector(|| "menu-cursor".into()))
            };
            if confirmation {
                let cancel = matches!(action, Action::Cancel);
                let entry = entry
                    .h(px(34.))
                    .px(px(12.))
                    .max_w_full()
                    .justify_center()
                    .child(div().truncate().child(item.label));
                buttons = buttons.child(motion::respond(
                    entry,
                    colors,
                    target,
                    move |entry, feedback| {
                        let (fill, ink) = if cancel {
                            (
                                feedback.fill(colors.subtle, colors.pressed),
                                feedback.ink(colors),
                            )
                        } else {
                            let (base, text) = if danger {
                                (gpui::rgb(0xb43927), gpui::rgb(0xffffff))
                            } else {
                                (colors.accent, colors.on_accent)
                            };
                            (
                                base.blend(gpui::rgb(0xffffff).alpha(0.07 * feedback.hover))
                                    .blend(gpui::rgb(0).alpha(0.14 * feedback.press)),
                                text,
                            )
                        };
                        entry.bg(fill).text_color(ink).when(pointed, |button| {
                            motion::outline(button, if cancel { colors.accent } else { ink }, 8.)
                        })
                    },
                ));
                continue;
            }
            let entry = entry.px(px(10.)).h(px(row_height)).gap(px(10.));
            let entry = motion::respond(entry, colors, target, move |entry, feedback| {
                let highlight = if pointed {
                    1.
                } else {
                    feedback.hover.max(feedback.press)
                };
                let ink = if danger {
                    colors.text.blend(colors.warning.alpha(highlight))
                } else {
                    colors.text
                };
                let fill = if pointed {
                    colors.pressed
                } else if danger && feedback.press > 0. {
                    colors.warning.alpha(0.08 * feedback.press)
                } else {
                    feedback.fill(colors.hover, colors.pressed)
                };
                entry
                    .bg(fill)
                    .text_color(ink)
                    .when(!item.symbol.is_empty(), |entry| {
                        entry.child(icon(item.symbol, if danger { ink } else { colors.muted }))
                    })
                    .when(profiles && !closing, |entry| {
                        entry.child(
                            full_label(format!("pick-{index}"), item.label.clone())
                                .min_w_0()
                                .flex_1(),
                        )
                    })
                    .when(!profiles || closing, |entry| {
                        entry.child(div().min_w_0().flex_1().truncate().child(item.label))
                    })
                    .when(item.selected, |entry| {
                        entry.child(icon("check", colors.accent))
                    })
                    .when_some(detail, |entry, detail| entry.child(colors.small(detail)))
            });
            options = options.child(entry);
        }
        if confirmation {
            options = options.child(buttons);
        }
        let surface = column()
            .id(format!("popup-{popup:?}"))
            .w(width)
            .bg(colors.card)
            .border_1()
            .border_color(colors.line)
            .rounded(px(12.))
            .shadow_md()
            .p(px(5.))
            .occlude()
            .on_mouse_move(cx.listener(Self::clear_menu_cursor))
            .capture_any_mouse_down(cx.listener(Self::clear_menu_cursor))
            .child(options);
        Some(
            div()
                .absolute()
                .inset_0()
                .opacity(opacity)
                .occlude()
                .on_mouse_move(cx.listener(Self::clear_menu_cursor))
                .when(confirmation, |overlay| {
                    overlay
                        .flex()
                        .items_center()
                        .justify_center()
                        .bg(gpui::rgb(0).alpha(0.12))
                })
                .when(!closing, |layer| {
                    layer.child(div().absolute().inset_0().on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|panel, _, window, cx| {
                            cx.stop_propagation();
                            panel.dismiss(window, cx);
                        }),
                    ))
                })
                .child(
                    div()
                        .when(!confirmation, |menu| menu.absolute())
                        .when(more, |menu| menu.top(px(41.)).right(px(106.)))
                        .when(!more && !confirmation, |menu| {
                            menu.right(px(16.)).bottom(px(14.))
                        })
                        .child(
                            surface
                                .relative()
                                .top(px(if more { -6. } else { 6. }) * (1. - opacity)),
                        ),
                ),
        )
    }
}
