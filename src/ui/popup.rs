use super::*;
use gpui::{Anchor, Keystroke, MouseButton, anchored, div, point};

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

pub(super) struct MenuLayer {
    popup: Popup,
    motion: motion::PopupMotion,
    scroll: gpui::ScrollHandle,
    viewport: Size<Pixels>,
    picker: Option<Bounds<Pixels>>,
    cursor: Option<usize>,
    items: Vec<Item>,
    help: Option<String>,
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
    detail: Option<String>,
    symbol: Option<Icon>,
    action: Action,
    selected: bool,
    divider_before: bool,
}

impl Item {
    fn new(label: impl Into<String>, action: Action) -> Self {
        Self {
            label: label.into(),
            detail: None,
            symbol: None,
            action,
            selected: false,
            divider_before: false,
        }
    }

    fn with_icon(mut self, symbol: Icon) -> Self {
        self.symbol = Some(symbol);
        self
    }

    fn start_group(mut self) -> Self {
        self.divider_before = true;
        self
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
        self.menu_scroll = self
            .menu_layers
            .iter()
            .find(|layer| layer.popup == popup)
            .map(|layer| layer.scroll.clone())
            .unwrap_or_default();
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
                        Action::SelectProfile(profile.id),
                    )
                    .with_icon(Icon::scene(profile.builtin));
                    item.selected = current == Some(profile.id);
                    item.detail = Some(profile.plan.limit.label());
                    options.push(item);
                }
                if manual.is_scene() {
                    options.push(Item::new(tr::end_scene(), Action::Stop).with_icon(Icon::Stop));
                }
                options.push(
                    Item::new(tr::manage_profiles(), Action::Go(Page::Profiles))
                        .with_icon(Icon::Scenes)
                        .start_group(),
                );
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
                        Action::Pick(profile.id),
                    )
                    .with_icon(Icon::scene(profile.builtin));
                    item.selected = profile.id == self.rules.profile;
                    item
                })
                .collect(),
            Popup::More => vec![
                Item::new(tr::link_app(), Action::Go(Page::Link)).with_icon(Icon::App),
                Item::new(tr::rules(), Action::Go(Page::Automation)).with_icon(Icon::Rules),
                Item::new(tr::power_lid(), Action::Go(Page::Power))
                    .with_icon(Icon::Power)
                    .start_group(),
                Item::new(tr::preferences(), Action::Go(Page::Settings)).with_icon(Icon::Settings),
                Item::new(tr::quit_app(), Action::Open(Popup::Quit))
                    .with_icon(Icon::Quit)
                    .start_group(),
            ],
            Popup::Duration => {
                let mut options = Vec::new();
                if manual.active && manual.remaining.is_some() {
                    options.push(Item::new(tr::extend(), Action::Extend).with_icon(Icon::Add));
                }
                for limit in Limit::CHOICES {
                    let mut item = Item::new(limit.label(), Action::Duration(limit));
                    item.selected = manual.plan.limit == limit;
                    options.push(item);
                }
                let mut custom =
                    Item::new(tr::custom(), Action::Go(Page::Duration)).with_icon(Icon::Edit);
                custom.selected = !Limit::CHOICES.contains(&manual.plan.limit);
                options.push(custom);
                if manual.in_progress() {
                    options.push(Item::new(tr::end_awake(), Action::Stop).with_icon(Icon::Stop));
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
                        Action::Display(display),
                    )
                    .with_icon(if display {
                        Icon::Display
                    } else {
                        Icon::Sleep
                    });
                    item.selected = display == manual.plan.display;
                    item
                })
                .chain([Item::new(tr::power_lid(), Action::Go(Page::Power)).with_icon(Icon::Power)])
                .collect(),
            Popup::Quit => vec![
                Item::new(tr::cancel(), Action::Cancel),
                Item::new(tr::quit_app(), Action::Quit),
            ],
            Popup::LeaveEditor(page) => vec![
                Item::new(tr::cancel(), Action::Cancel),
                Item::new(tr::leave_editor(), Action::LeaveEditor(page)),
            ],
            Popup::ReplaceProfile(id) => vec![
                Item::new(tr::cancel(), Action::Cancel),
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
                    Action::Profile(id),
                ),
            ],
            Popup::Reset(limit) => vec![
                Item::new(tr::cancel(), Action::Cancel),
                Item::new(tr::apply(), Action::Reset(limit)),
            ],
            Popup::StopAll => vec![
                Item::new(tr::cancel(), Action::Cancel),
                Item::new(tr::confirm_stop(), Action::StopAll),
            ],
            Popup::DeleteProfile(id) | Popup::DeleteRule(id) => vec![
                Item::new(tr::cancel(), Action::Cancel),
                Item::new(
                    tr::confirm_delete(),
                    if matches!(popup, Popup::DeleteProfile(_)) {
                        Action::DeleteProfile(id)
                    } else {
                        Action::DeleteRule(id)
                    },
                ),
            ],
            Popup::Protection(guard) => vec![
                Item::new(tr::cancel(), Action::Cancel),
                Item::new(tr::apply(), Action::Protect(guard)),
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

    fn menu_help(&self, popup: Popup) -> Option<String> {
        match popup {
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
        }
    }

    pub(super) fn menu_overlays(
        &mut self,
        colors: Palette,
        window: &Window,
        cx: &Context<Self>,
    ) -> Vec<Div> {
        if let Some(popup) = self.popup {
            let motion = self
                .menu_layers
                .iter()
                .position(|layer| layer.popup == popup)
                .map(|index| self.menu_layers.remove(index).motion)
                .unwrap_or_default();
            self.menu_layers.push(MenuLayer {
                popup,
                motion,
                scroll: self.menu_scroll.clone(),
                viewport: window.viewport_size(),
                picker: (popup == Popup::RuleProfiles).then(|| self.rules.profile_bounds.get()),
                cursor: self.cursor.filter(|_| window.last_input_was_keyboard()),
                items: self.items(popup),
                help: self.menu_help(popup),
            });
        }
        let mut overlays = Vec::with_capacity(self.menu_layers.len());
        self.menu_layers.retain_mut(|layer| {
            let closing = self.popup != Some(layer.popup);
            let Some(frame) = layer.motion.frame(!closing, window, cx) else {
                return false;
            };
            overlays.push(layer.render(frame, closing, colors, window, cx));
            true
        });
        overlays
    }
}

impl MenuLayer {
    fn render(
        &self,
        frame: motion::PopupFrame,
        closing: bool,
        colors: Palette,
        window: &Window,
        cx: &Context<Panel>,
    ) -> Div {
        let popup = self.popup;
        let viewport = self.viewport;
        let compact = viewport.height < px(320.);
        let row_height = if compact && self.items.len() > 7 {
            28.
        } else if compact {
            30.
        } else {
            36.
        };
        let confirmation = popup.confirmation();
        let profiles = matches!(popup, Popup::RuleProfiles | Popup::Scenes);
        let width = if confirmation || profiles {
            px(340.).min(viewport.width - px(32.))
        } else {
            px(216.)
        };
        let more = popup == Popup::More;
        let picker = self.picker;
        let gap = px(4.);
        let max_height = if let Some(bounds) = picker {
            let space = bounds.top().max(viewport.height - bounds.bottom());
            space - gap - px(24.)
        } else {
            viewport.height - px(if more { 64. } else { 36. })
        };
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
            .when(!closing, |menu| {
                menu.on_scroll(cx.listener(Panel::clear_menu_cursor))
            })
            .track_scroll(&self.scroll)
            .max_h(max_height)
            .gap_0()
            .when_some(self.help.clone(), |menu, text| {
                menu.child(div().flex_shrink_0().p(px(10.)).child(text))
            });
        let mut buttons = row().flex_shrink_0().flex_wrap().justify_end().p(px(6.));
        for (index, item) in self.items.iter().enumerate() {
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
            let pointed = self.cursor == Some(index);
            let detail = item.detail.clone();
            let nested =
                matches!(popup, Popup::Display) && matches!(action, Action::Go(Page::Power));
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
                    .child(div().truncate().child(item.label.clone()));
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
                            if danger {
                                (
                                    colors.danger_button(feedback.hover, feedback.press),
                                    colors.on_danger,
                                )
                            } else {
                                (
                                    colors.primary_button(feedback.hover, feedback.press),
                                    colors.on_accent,
                                )
                            }
                        };
                        entry.bg(fill).text_color(ink).when(pointed, |button| {
                            motion::outline(button, if cancel { colors.accent } else { ink }, 8.)
                        })
                    },
                ));
                continue;
            }
            let entry = entry.px(px(10.)).h(px(row_height)).gap(px(10.));
            let text = item.label.clone();
            let symbol = item.symbol;
            let selected = item.selected;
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
                    .when_some(symbol, |entry, symbol| {
                        entry.child(symbol.view(if danger { ink } else { colors.muted }))
                    })
                    .when(profiles && !closing, |entry| {
                        entry.child(
                            full_label(format!("pick-{index}"), text.clone())
                                .min_w_0()
                                .flex_1(),
                        )
                    })
                    .when(!profiles || closing, |entry| {
                        entry.child(div().min_w_0().flex_1().truncate().child(text))
                    })
                    .when(nested, |entry| entry.child(Icon::Next.view(colors.muted)))
                    .when(selected, |entry| {
                        entry.child(Icon::Selected.view(colors.accent))
                    })
                    .when_some(detail, |entry, detail| entry.child(colors.small(detail)))
            });
            options = if item.divider_before && index > 0 {
                options.child(
                    column()
                        .flex_shrink_0()
                        .gap_0()
                        .child(div().h(px(1.)).mx(px(8.)).my(px(4.)).bg(colors.line))
                        .child(entry),
                )
            } else {
                options.child(entry)
            };
        }
        if confirmation {
            options = options.child(buttons);
        }
        let from_top =
            more || picker.is_some_and(|bounds| bounds.center().y <= viewport.height / 2.);
        let mut surface = column()
            .id(format!("popup-{popup:?}"))
            .debug_selector(|| {
                if closing {
                    "exiting-card".into()
                } else {
                    "popup-card".into()
                }
            })
            .relative()
            .top(if from_top {
                -frame.offset
            } else {
                frame.offset
            })
            .w(width)
            .bg(colors.card.alpha(frame.background))
            .border_1()
            .border_color(colors.line.alpha(frame.background))
            .rounded(px(12.))
            .shadow_md()
            .p(px(5.))
            .occlude()
            .when(!closing, |surface| {
                surface
                    .on_mouse_move(cx.listener(Panel::clear_menu_cursor))
                    .capture_any_mouse_down(cx.listener(Panel::clear_menu_cursor))
            })
            .child(options.opacity(frame.opacity));
        for shadow in surface.style().box_shadow.iter_mut().flatten() {
            shadow.color.a *= frame.shadow;
        }
        let menu = if let Some(bounds) = picker {
            anchored()
                .anchor(Anchor::TopRight)
                .attach(bounds, Anchor::BottomRight)
                .offset(point(px(0.), gap))
                .child(surface)
                .into_any_element()
        } else {
            div()
                .when(!confirmation, |menu| menu.absolute())
                .when(more, |menu| menu.top(px(41.)).right(px(106.)))
                .when(!more && !confirmation, |menu| {
                    menu.right(px(16.)).bottom(px(14.))
                })
                .child(surface)
                .into_any_element()
        };
        div()
            .absolute()
            .inset_0()
            .when(closing, |layer| {
                let current = window.viewport_size();
                layer
                    .right(current.width - viewport.width)
                    .bottom(current.height - viewport.height)
            })
            .occlude()
            .when(confirmation, |overlay| {
                overlay
                    .flex()
                    .items_center()
                    .justify_center()
                    .bg(colors.scrim.alpha(colors.scrim.a * frame.opacity))
            })
            .when(!closing, |layer| {
                layer
                    .on_mouse_move(cx.listener(Panel::clear_menu_cursor))
                    .child(div().absolute().inset_0().on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|panel, _, window, cx| {
                            cx.stop_propagation();
                            panel.dismiss(window, cx);
                        }),
                    ))
            })
            .child(menu)
    }
}
