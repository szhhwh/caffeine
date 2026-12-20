use super::*;
use crate::mode::Session;
use chrono::{Local, TimeZone};
use gpui::{FontWeight, div};

fn end_label(deadline: Option<i64>) -> String {
    let now = Local::now();
    let end = deadline.and_then(|time| Local.timestamp_opt(time, 0).single());
    match end {
        Some(time) if time.date_naive() == now.date_naive() => tr::today_end(time.format("%H:%M")),
        Some(time) => tr::ends_at(time.format("%Y-%m-%d %H:%M")),
        None => tr::scheduled().into(),
    }
}

fn summary(manual: &Session, deadline: Option<i64>) -> String {
    match (manual.active, manual.remaining) {
        (true, Some(left)) if left < 60 => tr::last_minute().into(),
        (true, Some(_)) => end_label(deadline),
        (false, Some(_)) if deadline.is_some() => {
            format!("{} · {}", tr::paused(), end_label(deadline))
        }
        _ => manual.status(),
    }
}

impl Panel {
    pub(super) fn home(&self, colors: Palette, viewport: Size<Pixels>, cx: &Context<Self>) -> Div {
        let manual = &self.state.settings.manual;
        let plan = manual.plan;
        let active = manual.active;
        let request = Request::toggle(manual);
        let has_tasks = !self.state.tasks.is_empty();
        let guard = self
            .state
            .settings
            .protection
            .block(self.state.supply, plan);
        let power_detail = if self.state.release_pending {
            Some((tr::pending(), colors.warning))
        } else if self.state.needs_lid_restore() {
            Some((tr::lid_pending(), colors.warning))
        } else if has_tasks {
            None
        } else if let Some(reason) = guard {
            Some((reason, colors.warning))
        } else {
            plan.lid.then(|| (tr::lid(), colors.muted))
        };
        let detail_count = usize::from(has_tasks) + usize::from(power_detail.is_some());
        let (detail_height, min_row_height) = if detail_count == 2 && viewport.height < px(308.) {
            (28., 28.)
        } else {
            (34., 33.)
        };
        let compact = viewport.width < px(410.);
        let available = viewport.height - px(77. + detail_height * detail_count as f32);
        let row_height = ((available - px(68.)) / 3.).clamp(px(min_row_height), px(45.));
        let height = (available - row_height * 3.).clamp(px(64.), px(124.));
        let title = tr::keep_awake();
        let hint = if has_tasks
            && !active
            && let Some(reason) = guard
        {
            reason.to_owned()
        } else {
            summary(manual, self.state.manual_end)
        };
        let toggle = colors
            .action(
                "toggle",
                format!("{title} · {hint}"),
                cx,
                move |panel, _, _| {
                    panel.send(request.clone());
                },
            )
            .justify_center();
        let hero = row()
            .justify_between()
            .h(height)
            .child(
                column()
                    .flex_1()
                    .min_w_0()
                    .gap(px(if height < px(90.) { 2. } else { 6. }))
                    .child(
                        div()
                            .text_size(px(if compact { 24. } else { 30. }))
                            .line_height(px(if compact { 30. } else { 38. }))
                            .font_weight(FontWeight::BOLD)
                            .child(title),
                    )
                    .child(
                        div()
                            .debug_selector(|| "home-status".into())
                            .text_size(px(if compact { 13. } else { 15. }))
                            .line_height(px(19.))
                            .text_color(if has_tasks && guard.is_some() {
                                colors.warning
                            } else {
                                colors.muted
                            })
                            .truncate()
                            .child(hint),
                    ),
            )
            .child(colors.toggle(toggle, active, true));
        let display = if plan.display {
            tr::display_on()
        } else {
            tr::display_off()
        };
        let scene = self
            .state
            .settings
            .current_profile()
            .map(|profile| self.state.settings.profile_title(profile));
        let mut body = column()
            .gap_0()
            .child(hero)
            .child(div().h(px(1.)).my(px(6.)).bg(colors.line))
            .child(self.preference_row(
                colors,
                Popup::Duration,
                manual.current_limit().label(),
                false,
                row_height,
                cx,
            ))
            .child(self.preference_row(
                colors,
                Popup::Display,
                display.into(),
                false,
                row_height,
                cx,
            ))
            .child(self.preference_row(
                colors,
                Popup::Scenes,
                scene.clone().unwrap_or_else(|| tr::no_scene().into()),
                scene.is_none(),
                row_height,
                cx,
            ));
        let tasks = has_tasks.then(|| {
            (
                Page::Tasks,
                tr::other_running(self.state.tasks.len()),
                colors.muted,
            )
        });
        let power = power_detail.map(|(label, color)| (Page::Power, label.to_owned(), color));
        for (target, text, color) in tasks.into_iter().chain(power) {
            let (id, symbol) = if target == Page::Tasks {
                ("task-detail", Icon::Tasks)
            } else {
                ("power-detail", Icon::Power)
            };
            let detail = colors
                .action(id, text.clone(), cx, move |panel, window, cx| {
                    panel.navigate(target, window, cx)
                })
                .h(px(detail_height))
                .text_color(color)
                .text_size(px(13.))
                .child(symbol.view(color))
                .child(
                    full_label(format!("{id}-text"), text)
                        .debug_selector(move || format!("{id}-text"))
                        .flex_1()
                        .min_w_0(),
                );
            let detail = motion::respond(
                detail,
                colors,
                motion::Target::Control,
                move |row, feedback| {
                    row.child(Icon::Next.view(feedback.ink(colors)))
                        .opacity(1. - 0.2 * feedback.press)
                },
            );
            body = body.child(detail);
        }
        body
    }

    fn preference_row(
        &self,
        colors: Palette,
        popup: Popup,
        value: String,
        value_muted: bool,
        height: Pixels,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let (id, label) = match popup {
            Popup::Duration => ("duration", tr::session_length()),
            Popup::Display => ("display", tr::screen_label()),
            Popup::Scenes => ("scene", tr::profiles()),
            _ => unreachable!(),
        };
        let picker = colors.picker(
            colors
                .action(
                    id,
                    format!("{label} · {value}"),
                    cx,
                    move |panel, window, cx| panel.show(popup, window, cx),
                )
                .h(height)
                .text_size(px(16.)),
            div()
                .debug_selector(move || format!("{id}-value"))
                .min_w_0()
                .truncate()
                .font_weight(FontWeight::SEMIBOLD)
                .when(value_muted, |value| value.text_color(colors.muted))
                .child(value),
            self.popup == Some(popup),
        );
        row()
            .h(height)
            .justify_between()
            .child(
                div()
                    .flex_shrink_0()
                    .min_w(px(80.))
                    .text_size(px(16.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(label),
            )
            .child(picker)
    }

    fn time_editor(&self, colors: Palette, cx: &Context<Self>) -> Div {
        let timing = self.editor.timing;
        let selectors = [
            (Timing::Countdown, "countdown", tr::countdown()),
            (Timing::Until, "until", tr::until()),
            (Timing::Unlimited, "unlimited", tr::no_limit()),
        ];
        let choices = colors.choices(
            "timing",
            Some(timing),
            selectors,
            cx,
            |choice, panel, _, _| {
                panel.editor.timing = choice;
                panel.message = None;
                panel.editor.duration.clear_error(&mut panel.field_error);
                panel.editor.until.clear_error(&mut panel.field_error);
            },
        );
        let fields = match timing {
            Timing::Unlimited => column().child(colors.small(tr::unlimited_hint())),
            Timing::Countdown => column()
                .gap(px(12.))
                .child(
                    row()
                        .flex_wrap()
                        .child(tr::duration())
                        .child(self.editor.duration.view(112., colors, self))
                        .child(tr::minutes()),
                )
                .child(colors.choices(
                    "quick-minutes",
                    self.editor.duration.text(cx).parse().ok(),
                    [15, 30, 45, 60, 120, 240, 480].map(|minutes| {
                        (
                            minutes,
                            format!("minutes-{minutes}"),
                            tr::quick_label(minutes),
                        )
                    }),
                    cx,
                    |minutes, panel, window, cx| {
                        panel.editor.duration.set(minutes.to_string(), window, cx);
                        panel.message = None;
                        panel.editor.duration.clear_error(&mut panel.field_error);
                    },
                )),
            Timing::Until => column()
                .child(
                    row()
                        .flex_wrap()
                        .child(tr::end())
                        .child(self.editor.until.view(112., colors, self))
                        .child(tr::local()),
                )
                .child(colors.small(tr::fixed_hint())),
        };
        column().gap(px(16.)).child(choices).child(motion::reveal(
            fields,
            format!("timing-{}", timing as u8),
            (0., 4.),
        ))
    }

    pub(super) fn plan_editor(&self, colors: Palette, cx: &Context<Self>) -> Div {
        column()
            .gap_0()
            .child(
                colors
                    .settings_section(tr::timing_options(), false)
                    .child(self.time_editor(colors, cx)),
            )
            .child(
                colors
                    .settings_section(tr::behavior(), false)
                    .child(colors.switch(
                        "draft-display",
                        tr::screen(),
                        self.editor.display,
                        cx,
                        |panel, _, _| panel.editor.display = !panel.editor.display,
                    ))
                    .child(
                        column()
                            .gap(px(4.))
                            .child(colors.switch(
                                "draft-lid",
                                tr::lid(),
                                self.editor.lid,
                                cx,
                                |panel, _, _| panel.editor.lid = !panel.editor.lid,
                            ))
                            .when(self.editor.lid, |part| {
                                part.child(motion::reveal(
                                    colors.small(tr::lid_warning()),
                                    "lid-notice",
                                    (0., 4.),
                                ))
                            }),
                    ),
            )
    }

    pub(super) fn duration_page(&self, colors: Palette, cx: &Context<Self>) -> Div {
        let manual = &self.state.settings.manual;
        column()
            .gap(px(16.))
            .child(self.time_editor(colors, cx))
            .when(manual.in_progress(), |part| {
                part.child(colors.small(if manual.active {
                    tr::change_running()
                } else {
                    tr::change_paused()
                }))
            })
            .when(!manual.in_progress(), |part| {
                part.child(colors.small(tr::save_defaults()))
            })
            .when(manual.is_scene(), |part| {
                part.child(colors.small(tr::temporary_scene()))
            })
            .child(
                row()
                    .child(colors.button(
                        "apply-duration",
                        tr::apply(),
                        true,
                        cx,
                        |panel, window, cx| match panel.editor.plan(cx) {
                            Ok(plan) => {
                                let manual = &panel.state.settings.manual;
                                if panel.editing_session != (manual.generation, manual.active)
                                    || manual.in_progress()
                                {
                                    panel.show(Popup::Reset(plan.limit), window, cx);
                                } else {
                                    panel.change_duration(plan.limit);
                                }
                            }
                            Err(error) => panel.field_error = Some(panel.editor.error(error)),
                        },
                    ))
                    .child(colors.cancel("cancel-duration", cx)),
            )
    }

    pub(super) fn link_page(&self, colors: Palette, cx: &Context<Self>) -> Div {
        column()
            .gap(px(14.))
            .child(colors.small(tr::bind_help()))
            .child(self.process_picker(colors, cx))
            .when(self.picker.selected.is_some(), |body| {
                body.child(self.plan_editor(colors, cx))
                    .child(row().child(colors.button(
                        "start-binding",
                        tr::start_binding(),
                        true,
                        cx,
                        |panel, _, cx| match panel.editor.plan(cx) {
                            Ok(plan) => {
                                if let Some(process) = &panel.picker.selected {
                                    panel.submit(Request::Bind(process.clone(), plan), Page::Home);
                                }
                            }
                            Err(error) => panel.field_error = Some(panel.editor.error(error)),
                        },
                    )))
            })
    }

    pub(super) fn settings(&self, colors: Palette, cx: &Context<Self>) -> Div {
        let settings = &self.state.settings;
        let autostart = self.state.autostart;
        let notify = settings.notify;
        let reduce = settings.reduce_motion;
        column()
            .gap_0()
            .child(
                colors.settings_section(tr::language(), true).child(
                    colors.choices(
                        "languages",
                        Some(settings.language),
                        [Language::System, Language::Chinese, Language::English]
                            .map(|choice| (choice, format!("language-{choice:?}"), choice.label())),
                        cx,
                        |choice, panel, _, _| panel.send(Request::SetLanguage(choice)),
                    ),
                ),
            )
            .child(
                colors
                    .settings_section(tr::appearance(), false)
                    .child(
                        colors.choices(
                            "appearance",
                            Some(settings.appearance),
                            [Appearance::System, Appearance::Light, Appearance::Dark].map(
                                |choice| (choice, format!("theme-{choice:?}"), choice.label()),
                            ),
                            cx,
                            |choice, panel, _, _| panel.send(Request::SetAppearance(choice)),
                        ),
                    )
                    .when(self.system_reduced, |body| {
                        body.child(colors.small(tr::reduced_os()))
                    })
                    .when(!self.system_reduced, |body| {
                        body.child(colors.switch(
                            "reduce-motion",
                            tr::reduced(),
                            reduce,
                            cx,
                            move |panel, _, _| panel.send(Request::SetReduceMotion(!reduce)),
                        ))
                    }),
            )
            .child(
                colors
                    .settings_section(tr::startup_options(), false)
                    .child(colors.switch(
                        "autostart",
                        tr::startup(),
                        autostart,
                        cx,
                        move |panel, _, _| panel.send(Request::SetAutostart(!autostart)),
                    ))
                    .child(colors.switch_with_hint(
                        "notify",
                        tr::notify(),
                        tr::notify_scope(),
                        notify,
                        cx,
                        move |panel, _, _| panel.send(Request::SetNotify(!notify)),
                    )),
            )
            .child(
                colors.settings_section(tr::shortcuts(), false).child(
                    column()
                        .gap(px(4.))
                        .child(colors.small(tr::tray_help()))
                        .child(colors.small(tr::close_help())),
                ),
            )
            .child(
                colors
                    .small(concat!("Caffeine   /   ", env!("CARGO_PKG_VERSION")))
                    .mt(px(20.)),
            )
    }
}
