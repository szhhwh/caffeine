use super::*;
use crate::{config::Profile, i18n::Builtin};
use gpui::{FontWeight, div};
use widgets::icon;

impl Panel {
    pub(super) fn edit_profile(&mut self, id: u32, window: &mut Window, cx: &mut Context<Self>) {
        let profile = self.state.settings.profile(id).ok();
        let plan = profile.map_or(Plan::default(), |item| item.plan);
        self.profile_name.set(
            profile
                .map(|item| item.label().to_owned())
                .unwrap_or_default(),
            window,
            cx,
        );
        self.pinned = profile.is_some_and(|item| item.pinned);
        self.profile_id = Some(id);
        self.profile_position = self
            .state
            .settings
            .profiles
            .iter()
            .position(|item| item.id == id)
            .unwrap_or(self.state.settings.profiles.len());
        self.editor.load(plan, window, cx);
        self.backwards = false;
        self.message = None;
        window.focus(&self.focus, cx);
    }

    fn save_profile(&mut self, id: u32, cx: &Context<Self>) {
        let plan = match self.editor.plan(cx) {
            Ok(plan) => plan,
            Err(error) => {
                self.field_error = Some(self.editor.error(error));
                return;
            }
        };
        let name = self.profile_name.text(cx);
        let builtin = self
            .state
            .settings
            .profile(id)
            .ok()
            .filter(|profile| profile.label() == name)
            .and_then(|profile| profile.builtin);
        let profile = Profile {
            id,
            builtin,
            name: if builtin.is_some() {
                String::new()
            } else {
                name
            },
            plan,
            pinned: self.pinned,
        };
        if let Err(error) = self.state.settings.clone().save_profile(profile.clone()) {
            if error == tr::profile_length() || error == tr::profile_duplicate() {
                self.field_error = Some(self.profile_name.error(error));
            } else {
                self.message = Some(error);
            }
            return;
        }
        self.submit(
            Request::SaveProfile(profile, self.profile_position),
            Page::Profiles,
        );
    }

    pub(super) fn editor_actions(&self, id: u32, colors: Palette, cx: &Context<Self>) -> Div {
        let profile = self.page == Page::Profiles;
        row()
            .gap(px(8.))
            .flex_wrap()
            .child(colors.button(
                if profile { "save-profile" } else { "save-rule" },
                if profile {
                    tr::save_profile()
                } else {
                    tr::save_rule()
                },
                true,
                cx,
                move |panel, _, cx| {
                    if profile {
                        panel.save_profile(id, cx)
                    } else {
                        panel.save_rule(id, cx)
                    }
                },
            ))
            .child(colors.cancel("cancel-edit", cx))
            .when(id != 0, |actions| {
                actions.child(div().flex_1()).child(
                    colors.text_button(
                        colors
                            .action("delete", tr::delete(), cx, move |panel, window, cx| {
                                let popup = if profile {
                                    Popup::DeleteProfile(id)
                                } else {
                                    Popup::DeleteRule(id)
                                };
                                panel.show(popup, window, cx);
                            })
                            .child(tr::delete()),
                        true,
                    ),
                )
            })
    }

    pub(super) fn profiles(&self, colors: Palette, cx: &Context<Self>) -> Div {
        let profiles = &self.state.settings.profiles;
        if let Some(id) = self.profile_id {
            return column()
                .gap(px(16.))
                .child(
                    column()
                        .child(colors.heading(if id == 0 {
                            tr::new_profile()
                        } else {
                            tr::edit_profile()
                        }))
                        .child(self.profile_name.view(360., colors, self)),
                )
                .child(self.plan_editor(colors, cx))
                .child(
                    colors.switch("pinned", tr::pin(), self.pinned, cx, |panel, _, _| {
                        panel.pinned = !panel.pinned
                    }),
                )
                .when_some((id != 0).then_some(self.profile_position), |body, index| {
                    body.child(
                        row()
                            .child(colors.small(tr::order()))
                            .child(div().flex_1())
                            .when(index > 0, |buttons| {
                                buttons.child(colors.glyph(
                                    "earlier",
                                    "arrow-up",
                                    tr::earlier(),
                                    cx,
                                    move |panel, _, _| {
                                        panel.profile_position = index.saturating_sub(1)
                                    },
                                ))
                            })
                            .when(index + 1 < profiles.len(), |buttons| {
                                buttons.child(colors.glyph(
                                    "later",
                                    "arrow-down",
                                    tr::later(),
                                    cx,
                                    move |panel, _, _| panel.profile_position = index + 1,
                                ))
                            })
                            .child(colors.small(format!("{} / {}", index + 1, profiles.len()))),
                    )
                })
                .child(self.editor_actions(id, colors, cx));
        }
        let mut list = column().gap_0();
        for profile in profiles {
            let id = profile.id;
            let name = self.state.settings.profile_title(profile);
            let symbol = match profile.builtin {
                Some(Builtin::Reading) => "book-open",
                Some(Builtin::Presentation) => "presentation",
                Some(Builtin::Download) => "download",
                Some(Builtin::Everyday) => "coffee",
                None => "bookmark",
            };
            let detail = format!(
                "{} · {}",
                popup::limit_label(profile.plan.limit),
                profile.plan.behavior()
            );
            let edit = colors
                .action(
                    format!("edit-{id}"),
                    format!("{} {name} · {detail}", tr::edit()),
                    cx,
                    move |panel, window, cx| panel.edit_profile(id, window, cx),
                )
                .flex_1()
                .gap(px(12.))
                .px(px(6.))
                .py(px(10.))
                .child(icon(symbol, colors.muted))
                .child(
                    column()
                        .flex_1()
                        .min_w_0()
                        .gap(px(2.))
                        .child(
                            row()
                                .child(
                                    full_label(format!("profile-{id}"), name.clone())
                                        .min_w_0()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_size(px(16.)),
                                )
                                .when(profile.pinned, |title| {
                                    title.child(icon("pin", colors.accent))
                                }),
                        )
                        .child(colors.small(detail)),
                );
            list = list.child(
                row()
                    .py(px(4.))
                    .border_b_1()
                    .border_color(colors.line)
                    .child(colors.list_item(edit))
                    .child(colors.glyph(
                        format!("run-{id}"),
                        "play",
                        format!("{} {name}", tr::run()),
                        cx,
                        move |panel, window, cx| {
                            let manual = &panel.state.settings.manual;
                            if manual.active || manual.remaining.is_some() {
                                panel.show(Popup::ReplaceProfile(id), window, cx);
                            } else {
                                panel.submit(
                                    Request::Profile(id, manual.generation, false),
                                    Page::Home,
                                );
                            }
                        },
                    )),
            );
        }
        list.child(
            colors.list_item(
                colors
                    .action("link-app", tr::link_app(), cx, |panel, window, cx| {
                        panel.open_child(Page::Link, window, cx);
                    })
                    .gap(px(12.))
                    .px(px(6.))
                    .py(px(14.))
                    .child(icon("app-window", colors.muted))
                    .child(
                        column()
                            .gap(px(2.))
                            .flex_1()
                            .min_w_0()
                            .child(
                                div()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_size(px(16.))
                                    .child(tr::link_app()),
                            )
                            .child(colors.small(tr::end_on_exit())),
                    )
                    .child(icon("chevron-right", colors.muted)),
            ),
        )
        .child(row().pt(px(10.)).child(colors.button(
            "new-profile",
            format!("+ {}", tr::new_profile()),
            false,
            cx,
            |panel, window, cx| panel.edit_profile(0, window, cx),
        )))
    }

    pub(super) fn power(&self, colors: Palette, cx: &Context<Self>) -> Div {
        let guard = self.state.settings.protection;
        let taking_over = self.state.effective.is_some_and(|plan| plan.lid);
        let manual = &self.state.settings.manual;
        let lid = manual.plan.lid;
        let lid_change = Request::SetLid(!lid, manual.generation, manual.active);
        let lid_status = if taking_over {
            tr::lid_owned()
        } else if self.state.lid_pending {
            tr::lid_pending()
        } else {
            tr::lid_system()
        };
        column()
            .gap(px(16.))
            .child(
                row()
                    .child(icon(
                        if self.state.supply.charging {
                            "battery-charging"
                        } else {
                            "battery"
                        },
                        colors.accent,
                    ))
                    .child(colors.heading(self.state.supply.label())),
            )
            .child(
                colors
                    .section()
                    .child(colors.heading(tr::lid_behavior()))
                    .child(colors.switch(
                        "manual-lid",
                        tr::manual_lid(),
                        lid,
                        cx,
                        move |panel, _, _| panel.send(lid_change.clone()),
                    ))
                    .child(colors.switch(
                        "lid-ac",
                        tr::lid_plugged_only(),
                        guard.lid_plugged_only,
                        cx,
                        move |panel, window, cx| {
                            panel.change_protection(
                                Protection {
                                    lid_plugged_only: !guard.lid_plugged_only,
                                    ..guard
                                },
                                window,
                                cx,
                            )
                        },
                    ))
                    .child(colors.small(lid_status))
                    .when(lid || taking_over || self.state.lid_pending, |section| {
                        section.child(motion::reveal(
                            column().child(colors.small(tr::ventilation())).when(
                                taking_over || self.state.lid_pending,
                                |body| {
                                    body.child(colors.small(tr::restore_hint()))
                                        .child(row().child(colors.button(
                                            "restore",
                                            tr::restore_lid(),
                                            false,
                                            cx,
                                            |panel, _, _| panel.send(Request::RestoreLid),
                                        )))
                                },
                            ),
                            "lid-recovery",
                            (0., 4.),
                        ))
                    }),
            )
            .child(
                colors
                    .section()
                    .child(colors.heading(tr::battery()))
                    .child(colors.switch(
                        "only-ac",
                        tr::plugged_only(),
                        guard.plugged_only,
                        cx,
                        move |panel, window, cx| {
                            panel.change_protection(
                                Protection {
                                    plugged_only: !guard.plugged_only,
                                    ..guard
                                },
                                window,
                                cx,
                            )
                        },
                    ))
                    .child(
                        row()
                            .flex_wrap()
                            .gap(px(6.))
                            .child(tr::at_most())
                            .child(self.threshold.view(66., colors, self))
                            .child(tr::percent_stop())
                            .child(colors.button(
                                "apply-threshold",
                                tr::apply(),
                                false,
                                cx,
                                move |panel, window, cx| {
                                    match panel.threshold.text(cx).parse::<u8>() {
                                        Ok(threshold @ 0..=100) => panel.change_protection(
                                            Protection { threshold, ..guard },
                                            window,
                                            cx,
                                        ),
                                        _ => {
                                            panel.field_error = Some(
                                                panel.threshold.error(tr::threshold_error().into()),
                                            )
                                        }
                                    }
                                },
                            )),
                    )
                    .child(colors.small(if guard.threshold == 0 {
                        tr::protection_off().to_string()
                    } else {
                        tr::current_threshold(guard.threshold)
                    })),
            )
    }
}
