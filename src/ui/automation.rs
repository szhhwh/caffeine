use super::*;
use crate::{
    automation::{Rule, Trigger},
    mode::clock,
    process::{self, Process},
};
use gpui::div;
use gpui_component::input::InputEvent;
use std::{cell::Cell, rc::Rc};

const PAGE_SIZE: usize = 6;

pub(super) struct Picker {
    pub open: bool,
    pub selected: Option<Process>,
    query: Field,
    results: Vec<Process>,
    page: usize,
    loading: bool,
    generation: u64,
}

impl Picker {
    pub fn new(window: &mut Window, cx: &mut Context<Panel>) -> Self {
        let query = Field::new(tr::process_hint, "", window, cx);
        query.on_input(cx, |panel, event, cx| {
            if panel.picker.open {
                match event {
                    InputEvent::PressEnter { .. } => panel.search(cx),
                    InputEvent::Change => {
                        panel.picker.selected = None;
                        panel.picker.page = 0;
                    }
                    _ => return,
                }
                cx.notify();
            }
        });
        Self {
            open: false,
            selected: None,
            query,
            results: Vec::new(),
            page: 0,
            loading: false,
            generation: 0,
        }
    }

    pub fn clear(&mut self) {
        self.generation += 1;
        self.results.clear();
        self.selected = None;
        self.loading = false;
        self.open = false;
        self.page = 0;
    }

    pub fn reset_query(&self, window: &mut Window, cx: &mut App) {
        self.query.set(String::new(), window, cx);
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Condition {
    Connected,
    Displays,
    Process,
    Schedule,
}

pub(super) struct RuleEditor {
    pub id: Option<u32>,
    condition: Condition,
    process: Field,
    start: Field,
    end: Field,
    weekdays: bool,
    pub(super) profile: u32,
    pub(super) profile_bounds: Rc<Cell<Bounds<Pixels>>>,
    require_ac: bool,
    enabled: bool,
}

impl RuleEditor {
    pub fn new(window: &mut Window, cx: &mut Context<Panel>) -> Self {
        Self {
            id: None,
            condition: Condition::Connected,
            process: Field::new(tr::name_hint, "", window, cx),
            start: Field::new(tr::start_hint, "09:00", window, cx),
            end: Field::new(tr::end_hint, "18:00", window, cx),
            weekdays: true,
            profile: 0,
            profile_bounds: Rc::default(),
            require_ac: false,
            enabled: true,
        }
    }

    fn draft(&self, id: u32, cx: &App) -> Result<Rule, String> {
        let trigger = match self.condition {
            Condition::Connected => Trigger::Connected,
            Condition::Displays => Trigger::Displays,
            Condition::Process => Trigger::Process(self.process.text(cx)),
            Condition::Schedule => Trigger::Schedule {
                start: parse_time(&self.start.text(cx))?,
                end: parse_time(&self.end.text(cx))?,
                weekdays: self.weekdays,
            },
        };
        Ok(Rule {
            id,
            trigger,
            profile: self.profile,
            require_ac: self.condition != Condition::Connected && self.require_ac,
            enabled: self.enabled,
        })
    }
}

impl Panel {
    pub(super) fn translate_automation(&self, window: &mut Window, cx: &mut App) {
        for field in [
            &self.picker.query,
            &self.rules.process,
            &self.rules.start,
            &self.rules.end,
        ] {
            field.translate(window, cx);
        }
    }

    pub(super) fn search(&mut self, cx: &mut Context<Self>) {
        if self.picker.loading {
            return;
        }
        self.picker.clear();
        self.picker.open = true;
        self.picker.loading = true;
        self.message = None;
        let generation = self.picker.generation;
        let result = cx.background_spawn(async { process::list("") });
        cx.spawn(async move |panel, cx| {
            let result = result.await;
            let _ = panel.update(cx, |panel, cx| {
                if panel.picker.generation != generation {
                    return;
                }
                panel.picker.loading = false;
                match result {
                    Ok(items) => panel.picker.results = items,
                    Err(error) => panel.message = Some(error),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn process_picker(&self, colors: Palette, cx: &Context<Self>) -> Div {
        let picker = &self.picker;
        if let Some(target) = &picker.selected {
            return column().child(
                row()
                    .items_start()
                    .gap(px(12.))
                    .child(
                        column()
                            .gap(px(4.))
                            .flex_1()
                            .min_w_0()
                            .child(full_label("selected-process", target.name.clone()))
                            .child(colors.small(format!("PID {}", target.pid))),
                    )
                    .child(colors.button("change-target", tr::reselect(), false, cx, Self::back)),
            );
        }
        let mut content = column().gap(px(8.)).child(
            row()
                .child(picker.query.view(320., colors, self).flex_1())
                .child(colors.glyph(
                    "search",
                    Icon::Refresh,
                    tr::refresh(),
                    cx,
                    |panel, _, cx| panel.search(cx),
                )),
        );
        if picker.loading {
            return content.child(colors.small(tr::searching()));
        }
        let query = picker.query.text(cx).to_lowercase();
        let matches: Vec<_> = picker
            .results
            .iter()
            .filter(|process| {
                query.is_empty()
                    || process.name.to_lowercase().contains(&query)
                    || process.pid.to_string() == query
            })
            .collect();
        if matches.is_empty() {
            return content.child(colors.small(tr::no_process()));
        }
        let pages = matches.len().div_ceil(PAGE_SIZE);
        for target in matches
            .into_iter()
            .skip(picker.page * PAGE_SIZE)
            .take(PAGE_SIZE)
        {
            let process = target.clone();
            let entry = colors
                .action(
                    format!("pid-{}", target.pid),
                    format!("{} {} · PID {}", tr::select(), target.name, target.pid),
                    cx,
                    move |panel, window, cx| {
                        panel.picker.selected = Some(process.clone());
                        panel.backwards = false;
                        panel.message = None;
                        window.focus(&panel.focus, cx);
                    },
                )
                .px(px(6.))
                .mx(px(-6.))
                .h(px(52.))
                .child(Icon::App.view(colors.muted))
                .child(
                    column()
                        .gap(px(4.))
                        .flex_1()
                        .min_w_0()
                        .child(full_label(
                            format!("process-{}", target.pid),
                            target.name.clone(),
                        ))
                        .child(colors.small(format!("PID {}", target.pid))),
                )
                .child(Icon::Next.view(colors.muted));
            content = content.child(colors.list_item(entry));
        }
        content.child(
            row()
                .when(picker.page > 0, |bar| {
                    bar.child(colors.button(
                        "previous",
                        tr::previous(),
                        false,
                        cx,
                        |panel, _, _| panel.picker.page = panel.picker.page.saturating_sub(1),
                    ))
                })
                .child(colors.small(format!("{} / {pages}", picker.page + 1)))
                .when(picker.page + 1 < pages, |bar| {
                    bar.child(
                        colors.button("next", tr::next(), false, cx, move |panel, _, _| {
                            panel.picker.page = (panel.picker.page + 1).min(pages - 1);
                        }),
                    )
                }),
        )
    }

    pub(super) fn tasks(&self, colors: Palette, cx: &Context<Self>) -> Div {
        let manual = &self.state.settings.manual;
        if !manual.in_progress() && self.state.tasks.is_empty() {
            return column()
                .gap(px(16.))
                .child(colors.small(tr::no_sessions()))
                .child(row().child(colors.button(
                    "link-app",
                    tr::link_app(),
                    false,
                    cx,
                    |panel, window, cx| panel.open_child(Page::Link, window, cx),
                )));
        }
        let mut list = column().gap(px(12.)).child(
            row()
                .flex_wrap()
                .justify_between()
                .child(colors.heading(tr::session_list()))
                .child(
                    colors.text_button(
                        colors
                            .action("stop-all", tr::stop_all(), cx, |panel, window, cx| {
                                panel.show(Popup::StopAll, window, cx)
                            })
                            .child(tr::stop_all()),
                        true,
                    ),
                ),
        );
        if let Some(plan) = self.state.effective {
            list = list.child(colors.small(tr::combined(plan.behavior())));
        }
        if manual.in_progress() {
            let limit = manual
                .remaining
                .map(clock)
                .unwrap_or_else(|| tr::no_limit().into());
            let request = Request::Stop(manual.generation, manual.active);
            list = list.child(
                row()
                    .border_t_1()
                    .border_color(colors.line)
                    .pt(px(12.))
                    .child(
                        column()
                            .min_w_0()
                            .flex_1()
                            .gap(px(2.))
                            .child(full_label(
                                "awake-label",
                                if manual.is_scene() {
                                    format!(
                                        "{} · {}",
                                        tr::keep_awake(),
                                        self.state.settings.scene_title()
                                    )
                                } else {
                                    tr::keep_awake().to_owned()
                                },
                            ))
                            .child(colors.small(if manual.active {
                                manual.plan.behavior()
                            } else {
                                tr::paused()
                            })),
                    )
                    .child(limit)
                    .child(
                        colors.text_button(
                            colors
                                .action("end-manual", tr::end_awake(), cx, move |panel, _, _| {
                                    panel.send(request.clone())
                                })
                                .child(tr::stop()),
                            true,
                        ),
                    ),
            );
        }
        for task in &self.state.tasks {
            let id = task.id;
            let label = task
                .rule
                .and_then(|rule_id| {
                    self.state
                        .settings
                        .rules
                        .iter()
                        .find(|rule| rule.id == rule_id)
                })
                .map(|rule| {
                    let name = self
                        .state
                        .settings
                        .profile(rule.profile)
                        .map(|profile| self.state.settings.profile_title(profile))
                        .unwrap_or_default();
                    format!("{name} · {}", rule.trigger.label())
                })
                .unwrap_or_else(|| task.label.clone());
            let remaining = task
                .session
                .remaining
                .map(clock)
                .unwrap_or_else(|| tr::no_limit().into());
            list = list.child(
                row()
                    .gap(px(10.))
                    .border_t_1()
                    .border_color(colors.line)
                    .pt(px(12.))
                    .child(
                        column()
                            .min_w_0()
                            .flex_1()
                            .gap_1()
                            .child(full_label(format!("task-{id}"), label.clone()))
                            .child(colors.small(task.session.plan.behavior())),
                    )
                    .child(
                        div()
                            .id(format!("remaining-{id}"))
                            .role(gpui::Role::Timer)
                            .aria_label(format!("{label} · {remaining}"))
                            .child(remaining),
                    )
                    .child(
                        colors.text_button(
                            colors
                                .action(
                                    format!("stop-{id}"),
                                    format!("{} {label}", tr::stop()),
                                    cx,
                                    move |panel, _, _| panel.send(Request::Cancel(id)),
                                )
                                .child(tr::stop()),
                            true,
                        ),
                    ),
            );
        }
        list
    }

    pub(super) fn edit_rule(
        &mut self,
        rule: Option<&Rule>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.backwards = false;
        window.focus(&self.focus, cx);
        self.message = None;
        let mut editor = RuleEditor::new(window, cx);
        editor.id = Some(0);
        if let Some(rule) = rule {
            editor.id = Some(rule.id);
            editor.profile = rule.profile;
            editor.enabled = rule.enabled;
            editor.require_ac = rule.require_ac;
            editor.condition = match &rule.trigger {
                Trigger::Connected => Condition::Connected,
                Trigger::Displays => Condition::Displays,
                Trigger::Process(name) => {
                    editor.process.set(name.clone(), window, cx);
                    Condition::Process
                }
                Trigger::Schedule {
                    start,
                    end,
                    weekdays,
                } => {
                    editor.start.set(time_label(*start), window, cx);
                    editor.end.set(time_label(*end), window, cx);
                    editor.weekdays = *weekdays;
                    Condition::Schedule
                }
            };
        } else if let Some(first) = self.state.settings.profiles.first() {
            editor.profile = first.id;
        }
        self.rules = editor;
    }

    pub(super) fn save_rule(&mut self, id: u32, cx: &Context<Self>) {
        match self.rules.draft(id, cx).and_then(|rule| {
            self.state.settings.clone().save_rule(rule.clone())?;
            Ok(rule)
        }) {
            Ok(rule) => self.submit(Request::SaveRule(rule), Page::Automation),
            Err(error) => {
                let field = match self.rules.condition {
                    Condition::Process if error == tr::invalid_process() => &self.rules.process,
                    Condition::Schedule if parse_time(&self.rules.start.text(cx)).is_err() => {
                        &self.rules.start
                    }
                    Condition::Schedule
                        if parse_time(&self.rules.end.text(cx)).is_err()
                            || error == tr::invalid_range() =>
                    {
                        &self.rules.end
                    }
                    _ => {
                        self.message = Some(error);
                        return;
                    }
                };
                self.field_error = Some(if error == tr::invalid_range() {
                    field.error(error).related(&self.rules.start)
                } else {
                    field.error(error)
                });
            }
        }
    }

    fn rule_editor(&self, id: u32, colors: Palette, cx: &Context<Self>) -> Div {
        let draft = &self.rules;
        let expanded = self.popup == Some(Popup::RuleProfiles);
        let profile_bounds = draft.profile_bounds.clone();
        let profile_picker = colors.picker(
            colors
                .action(
                    "rule-profiles",
                    tr::run_profile(),
                    cx,
                    |panel, window, cx| panel.show(Popup::RuleProfiles, window, cx),
                )
                .h(px(38.)),
            full_label(
                "rule-profile",
                self.state
                    .settings
                    .profile(draft.profile)
                    .map(|profile| self.state.settings.profile_title(profile))
                    .unwrap_or_default(),
            )
            .min_w_0(),
            expanded,
        );
        let profile_picker = div()
            .on_children_prepainted(move |children, window, _| {
                if let Some(&bounds) = children.first()
                    && profile_bounds.replace(bounds) != bounds
                    && expanded
                {
                    window.request_animation_frame();
                }
            })
            .child(profile_picker);
        let profile_row = row()
            .h(px(52.))
            .w_full()
            .justify_between()
            .child(
                div()
                    .debug_selector(|| "rule-profile-label".into())
                    .child(tr::run_profile()),
            )
            .child(profile_picker);
        let title = if id == 0 {
            tr::new_rule()
        } else {
            tr::edit_rule()
        };
        column()
            .child(colors.heading(title).pb(px(20.)))
            .child(
                colors
                    .settings_section(tr::conditions(), true)
                    .child(colors.choices(
                        "conditions",
                        Some(draft.condition),
                        [
                            (Condition::Connected, "on-ac", tr::ac_trigger()),
                            (Condition::Displays, "on-display", tr::displays()),
                            (Condition::Process, "on-process", tr::process()),
                            (Condition::Schedule, "on-schedule", tr::schedule()),
                        ],
                        cx,
                        |condition, panel, _, _| {
                            panel.rules.condition = condition;
                            panel.message = None;
                            panel.field_error = None;
                        },
                    ))
                    .when(draft.condition == Condition::Process, |part| {
                        part.child(motion::reveal(
                            column()
                                .gap(px(12.))
                                .child(draft.process.view(300., colors, self))
                                .child(colors.small(tr::process_help())),
                            "when-process",
                            (0., 5.),
                        ))
                    })
                    .when(draft.condition == Condition::Schedule, |part| {
                        part.child(motion::reveal(
                            column()
                                .gap(px(12.))
                                .child(
                                    row()
                                        .child(draft.start.view(128., colors, self))
                                        .child("–")
                                        .child(draft.end.view(128., colors, self)),
                                )
                                .child(colors.small(tr::schedule_help()))
                                .child(colors.switch(
                                    "weekdays",
                                    tr::weekdays_only(),
                                    draft.weekdays,
                                    cx,
                                    |panel, _, _| panel.rules.weekdays = !panel.rules.weekdays,
                                )),
                            "when-schedule",
                            (0., 5.),
                        ))
                    }),
            )
            .child(
                colors
                    .settings_section(tr::rule_options(), false)
                    .when(draft.condition != Condition::Connected, |part| {
                        part.child(colors.switch(
                            "require-ac",
                            tr::require_ac(),
                            draft.require_ac,
                            cx,
                            |panel, _, _| panel.rules.require_ac = !panel.rules.require_ac,
                        ))
                    })
                    .child(profile_row)
                    .child(colors.switch_with_hint(
                        "rule-enabled",
                        tr::enable_rule(),
                        tr::rule_help(),
                        draft.enabled,
                        cx,
                        |panel, _, _| panel.rules.enabled = !panel.rules.enabled,
                    )),
            )
            .child(self.editor_actions(id, colors, cx).pt(px(20.)))
    }

    pub(super) fn automation(&self, colors: Palette, cx: &Context<Self>) -> Div {
        if let Some(id) = self.rules.id {
            return self.rule_editor(id, colors, cx);
        }
        let settings = &self.state.settings;
        if settings.profiles.is_empty() {
            return colors
                .section()
                .gap(px(12.))
                .child(
                    row()
                        .items_start()
                        .gap(px(10.))
                        .child(Icon::Scenes.view(colors.muted))
                        .child(
                            column()
                                .gap(px(6.))
                                .flex_1()
                                .min_w_0()
                                .child(colors.heading(tr::need_profile()))
                                .child(colors.small(tr::need_profile_help())),
                        ),
                )
                .child(row().child(colors.button(
                    "to-profiles",
                    tr::to_profiles(),
                    true,
                    cx,
                    |panel, window, cx| panel.open_child(Page::Profiles, window, cx),
                )));
        }

        let total = settings.rules.len();
        let enabled = settings.rules.iter().filter(|rule| rule.enabled).count();
        let summary = format!(
            "{} · {} {}",
            tr::rule_count(total),
            enabled,
            tr::enabled_rules()
        );
        let mut list = column().gap(px(12.)).child(
            row()
                .items_start()
                .justify_between()
                .gap(px(12.))
                .child(
                    column()
                        .gap(px(6.))
                        .flex_1()
                        .min_w_0()
                        .child(colors.heading(tr::automation_overview()))
                        .child(colors.small(summary)),
                )
                .child(colors.add_button(
                    "new-rule",
                    tr::new_rule(),
                    true,
                    cx,
                    |panel, window, cx| panel.edit_rule(None, window, cx),
                )),
        );
        if settings.rules.is_empty() {
            list = list.child(
                colors.section().child(
                    row()
                        .items_start()
                        .gap(px(10.))
                        .child(Icon::Rules.view(colors.muted))
                        .child(
                            column()
                                .gap(px(6.))
                                .flex_1()
                                .min_w_0()
                                .child(colors.heading(tr::no_rules()))
                                .child(colors.small(tr::example())),
                        ),
                ),
            );
        }
        for rule in &settings.rules {
            let id = rule.id;
            let edit = rule.clone();
            let mut toggle = rule.clone();
            toggle.enabled = !toggle.enabled;
            let profile = settings
                .profile(rule.profile)
                .map(|item| settings.profile_title(item))
                .unwrap_or_default();
            let status = if !rule.enabled {
                tr::disabled()
            } else if self.state.tasks.iter().any(|task| task.rule == Some(id)) {
                tr::running()
            } else {
                tr::waiting()
            };
            let trigger = rule.trigger.label();
            let detail = if rule.require_ac {
                format!("{status} · {} · {profile}", tr::only_ac())
            } else {
                format!("{status} · {profile}")
            };
            let edit_row = colors
                .action(
                    format!("edit-rule-{id}"),
                    format!("{} · {trigger} · {detail}", tr::edit()),
                    cx,
                    move |panel, window, cx| panel.edit_rule(Some(&edit), window, cx),
                )
                .items_start()
                .flex_1()
                .pl(px(6.))
                .ml(px(-6.))
                .py(px(6.))
                .gap(px(12.))
                .child(Icon::trigger(&rule.trigger).view(colors.muted))
                .child(
                    column()
                        .min_w_0()
                        .flex_1()
                        .gap(px(5.))
                        .child(
                            full_label(format!("rule-{id}"), trigger.clone())
                                .font_weight(gpui::FontWeight::SEMIBOLD),
                        )
                        .child(
                            full_label(format!("rule-info-{id}"), detail)
                                .text_size(px(13.))
                                .text_color(colors.muted),
                        ),
                )
                .child(Icon::Next.view(colors.muted));
            let enabled = colors
                .action(
                    format!("toggle-rule-{id}"),
                    format!(
                        "{} · {trigger} · {profile}",
                        if rule.enabled {
                            tr::disable()
                        } else {
                            tr::enable()
                        }
                    ),
                    cx,
                    move |panel, _, _| panel.send(Request::SaveRule(toggle.clone())),
                )
                .p(px(6.))
                .mr(px(-6.));
            list = list.child(
                row()
                    .gap(px(10.))
                    .border_t_1()
                    .border_color(colors.line)
                    .pt(px(12.))
                    .child(colors.list_item(edit_row))
                    .child(colors.toggle(enabled, rule.enabled, false)),
            );
        }
        list
    }
}
