use gpui::{
    App, Context, Div, Entity, FontWeight, SharedString, Stateful, Window, div, prelude::*, px,
};
use gpui_component::input::{Input, InputEvent, InputState};
use gpui_component::tooltip::Tooltip;
use std::{
    cell::{Cell, OnceCell},
    rc::Rc,
};

use super::{
    Icon, Page, Panel,
    motion::{self, Target},
    theme::Palette,
    tr,
};

#[derive(gpui::Action, Default, Clone, PartialEq)]
#[action(no_json, no_register)]
pub(super) struct FocusBounds(Cell<Option<gpui::Bounds<gpui::Pixels>>>);

fn revealable(element: Div) -> Div {
    let bounds = Rc::new(Cell::new(None));
    let measured = bounds.clone();
    element
        .on_children_prepainted(move |children, _, _| {
            measured.set(
                children
                    .into_iter()
                    .reduce(|left, right| left.union(&right)),
            );
        })
        .on_action(move |request: &FocusBounds, _, _| request.0.set(bounds.get()))
}

pub(super) fn reveal_focus(scroll: &gpui::ScrollHandle, window: &mut Window, cx: &mut App) {
    let Some(focus) = window.focused(cx) else {
        return;
    };
    let request = FocusBounds::default();
    focus.dispatch_action(&request, window, cx);
    let Some(target) = request.0.get() else {
        return;
    };
    let viewport = scroll.bounds();
    let mut offset = scroll.offset();
    let margin = px(12.);
    if target.top() < viewport.top() + margin {
        offset.y += viewport.top() + margin - target.top();
    } else if target.bottom() > viewport.bottom() - margin {
        offset.y -= target.bottom() + margin - viewport.bottom();
    } else {
        return;
    }
    offset.y = offset.y.clamp(-scroll.max_offset().y, px(0.));
    if scroll.offset() != offset {
        scroll.set_offset(offset);
        window.refresh();
    }
}

pub(super) fn row() -> Div {
    div().flex().items_center().gap_2()
}

pub(super) fn column() -> Div {
    div().flex().flex_col().gap_2()
}

pub(super) fn full_label(
    id: impl Into<SharedString>,
    text: impl Into<SharedString>,
) -> Stateful<Div> {
    let text = text.into();
    let hint = text.clone();
    div()
        .id(id.into())
        .role(gpui::Role::Label)
        .aria_label(text.clone())
        .truncate()
        .tooltip(move |window, cx| Tooltip::new(hint.clone()).build(window, cx))
        .child(text)
}

pub(super) struct Field(Entity<InputState>, fn() -> &'static str);

pub(super) struct FieldError {
    field: gpui::EntityId,
    related: Option<gpui::EntityId>,
    pub message: String,
}

impl FieldError {
    pub fn related(mut self, field: &Field) -> Self {
        self.related = Some(field.0.entity_id());
        self
    }

    fn includes(&self, id: gpui::EntityId) -> bool {
        self.field == id || self.related == Some(id)
    }
}

impl Field {
    pub fn new(
        hint: fn() -> &'static str,
        value: &str,
        window: &mut Window,
        cx: &mut Context<Panel>,
    ) -> Self {
        let value = value.to_owned();
        let field = Self(
            cx.new(|cx| {
                InputState::new(window, cx)
                    .placeholder(hint())
                    .default_value(value)
            }),
            hint,
        );
        let id = field.0.entity_id();
        field.on_input(cx, move |panel, event, cx| {
            if matches!(event, InputEvent::Change) {
                if panel
                    .field_error
                    .as_ref()
                    .is_some_and(|error| error.includes(id))
                {
                    panel.field_error = None;
                    cx.notify();
                } else if panel.editor.duration.0.entity_id() == id {
                    cx.notify();
                }
            }
        });
        field
    }

    pub fn error(&self, message: String) -> FieldError {
        FieldError {
            field: self.0.entity_id(),
            related: None,
            message,
        }
    }

    pub fn clear_error(&self, error: &mut Option<FieldError>) {
        if error
            .as_ref()
            .is_some_and(|error| error.includes(self.0.entity_id()))
        {
            *error = None;
        }
    }

    pub fn view(&self, width: f32, colors: Palette, panel: &Panel) -> Div {
        let id = self.0.entity_id();
        let invalid = panel
            .field_error
            .as_ref()
            .is_some_and(|error| error.includes(id));
        let input = Input::new(&self.0)
            .aria_label((self.1)())
            .focus_bordered(!invalid);
        let frame = div().id(("field", id)).w_full().when(invalid, |field| {
            field.debug_selector(|| "invalid-input".into())
        });
        revealable(div())
            .w(px(width))
            .min_w_0()
            .max_w_full()
            .child(motion::respond(
                frame,
                colors,
                Target::Input,
                move |field, feedback| {
                    let border = if invalid {
                        colors.warning
                    } else {
                        colors.line.blend(colors.muted.alpha(0.45 * feedback.hover))
                    };
                    field.child(input.border_color(border))
                },
            ))
    }

    pub fn translate(&self, window: &mut Window, cx: &mut App) {
        self.0.update(cx, |state, cx| {
            state.set_placeholder((self.1)(), window, cx)
        });
    }

    pub fn on_input(
        &self,
        cx: &mut Context<Panel>,
        action: impl Fn(&mut Panel, &InputEvent, &mut Context<Panel>) + 'static,
    ) {
        cx.subscribe(&self.0, move |panel, _, event, cx| action(panel, event, cx))
            .detach();
    }

    pub fn text(&self, cx: &App) -> String {
        self.0.read(cx).value().trim().to_owned()
    }

    pub fn set(&self, text: String, window: &mut Window, cx: &mut App) {
        self.0
            .update(cx, |state, cx| state.set_value(text, window, cx));
    }
}

pub(super) fn control(
    id: impl Into<SharedString>,
    cx: &Context<Panel>,
    action: impl Fn(&mut Panel, &mut Window, &mut Context<Panel>) + 'static,
) -> Stateful<Div> {
    let id: SharedString = id.into();
    revealable(row())
        .debug_selector(|| id.to_string())
        .id(id)
        .role(gpui::Role::Button)
        .focusable()
        .tab_index(0)
        .cursor_pointer()
        .flex_shrink_0()
        .on_click(cx.listener(
            move |panel: &mut Panel, event: &gpui::ClickEvent, window, cx| {
                cx.stop_propagation();
                if event.click_count() > 1
                    && (panel.page == Page::Tasks || panel.popup.is_some() || panel.menu_dismissed)
                {
                    return;
                }
                match event {
                    gpui::ClickEvent::Mouse(click) => {
                        if click.down.button != gpui::MouseButton::Left
                            || click.up.button != gpui::MouseButton::Left
                        {
                            return;
                        }
                        panel.menu_dismissed = false;
                    }
                    gpui::ClickEvent::Touch(_) => panel.menu_dismissed = false,
                    gpui::ClickEvent::Keyboard(click) => {
                        if panel.content_focus.contains_focused(window, cx)
                            && !panel
                                .content_scroll
                                .bounds()
                                .contains(&click.bounds.center())
                        {
                            reveal_focus(&panel.content_scroll, window, cx);
                            return;
                        }
                    }
                }
                action(panel, window, cx);
                cx.notify();
            },
        ))
}

impl Palette {
    pub fn action(
        self,
        id: impl Into<SharedString>,
        label: impl Into<SharedString>,
        cx: &Context<Panel>,
        action: impl Fn(&mut Panel, &mut Window, &mut Context<Panel>) + 'static,
    ) -> Stateful<Div> {
        control(id, cx, action)
            .aria_label(label.into())
            .min_w_0()
            .rounded(px(8.))
    }

    pub fn list_item(self, element: Stateful<Div>) -> impl IntoElement {
        motion::respond(element, self, Target::Control, move |item, feedback| {
            item.bg(feedback.fill(self.hover, self.pressed))
        })
    }

    pub fn toggle(self, element: Stateful<Div>, selected: bool, large: bool) -> impl IntoElement {
        let element = element
            .role(gpui::Role::Switch)
            .aria_toggled(if selected {
                gpui::Toggled::True
            } else {
                gpui::Toggled::False
            })
            .flex_shrink_0();
        motion::respond(element, self, Target::Trailing, move |row, feedback| {
            row.child(motion::toggle(self, selected, large, feedback))
        })
    }

    pub fn picker(
        self,
        element: Stateful<Div>,
        value: impl IntoElement + 'static,
        expanded: bool,
    ) -> impl IntoElement {
        let element = element.aria_expanded(expanded);
        motion::respond(element, self, Target::Trailing, move |item, feedback| {
            let arrow = if expanded {
                self.text
            } else {
                feedback.ink(self)
            };
            let ink = self
                .text
                .blend(self.muted.alpha(0.18 * (1. - feedback.hover)));
            item.child(
                row()
                    .min_w_0()
                    .py(px(4.))
                    .px(px(6.))
                    .mr(px(-6.))
                    .text_color(ink)
                    .opacity(1. - 0.25 * feedback.press)
                    .child(value)
                    .child(motion::chevron(arrow, expanded))
                    .when(feedback.focused, |area| {
                        motion::outline(area, self.accent, 7.)
                    }),
            )
        })
    }

    pub fn glyph(
        self,
        id: impl Into<SharedString>,
        symbol: Icon,
        label: impl Into<SharedString>,
        cx: &Context<Panel>,
        action: impl Fn(&mut Panel, &mut Window, &mut Context<Panel>) + 'static,
    ) -> impl IntoElement {
        let label = label.into();
        let element = self
            .action(id, label.clone(), cx, action)
            .size(px(32.))
            .justify_center()
            .tooltip(move |window, cx| Tooltip::new(label.clone()).build(window, cx));
        motion::respond(element, self, Target::Control, move |button, feedback| {
            button
                .bg(feedback.fill(self.subtle, self.pressed))
                .child(symbol.view(feedback.ink(self)))
        })
    }

    pub fn section(self) -> Div {
        column()
            .pt(px(16.))
            .gap(px(12.))
            .pb(px(4.))
            .border_t_1()
            .border_color(self.line)
            .flex_shrink_0()
    }

    pub fn settings_section(self, title: impl Into<SharedString>, first: bool) -> Div {
        column()
            .gap(px(12.))
            .w_full()
            .flex_shrink_0()
            .pb(px(12.))
            .when(first, |section| section.pt(px(4.)))
            .when(!first, |section| {
                section.pt(px(20.)).border_t_1().border_color(self.line)
            })
            .child(self.heading(title))
    }

    pub fn small(self, text: impl Into<SharedString>) -> Div {
        div()
            .text_size(px(13.))
            .line_height(px(20.))
            .min_w_0()
            .text_color(self.muted)
            .child(text.into())
    }

    pub fn heading(self, text: impl Into<SharedString>) -> Div {
        div()
            .font_weight(FontWeight::SEMIBOLD)
            .text_size(px(16.))
            .line_height(px(22.))
            .child(text.into())
    }

    pub fn button(
        self,
        id: impl Into<SharedString>,
        label: impl Into<SharedString>,
        primary: bool,
        cx: &Context<Panel>,
        action: impl Fn(&mut Panel, &mut Window, &mut Context<Panel>) + 'static,
    ) -> impl IntoElement {
        let label = label.into();
        self.button_style(self.action(id, label.clone(), cx, action), label, primary)
    }

    pub fn add_button(
        self,
        id: &'static str,
        label: &'static str,
        primary: bool,
        cx: &Context<Panel>,
        action: impl Fn(&mut Panel, &mut Window, &mut Context<Panel>) + 'static,
    ) -> impl IntoElement {
        let ink = if primary { self.on_accent } else { self.text };
        let element = self
            .action(id, label, cx, action)
            .gap(px(5.))
            .child(Icon::Add.view(ink));
        self.button_style(element, label.into(), primary)
    }

    fn button_style(
        self,
        element: Stateful<Div>,
        label: SharedString,
        primary: bool,
    ) -> impl IntoElement {
        let element = element
            .max_w_full()
            .h(px(34.))
            .px(px(11.))
            .justify_center()
            .when(!primary, |button| button.border_1().border_color(self.line))
            .child(div().truncate().child(label));
        let target = if primary {
            Target::Primary
        } else {
            Target::Control
        };
        motion::respond(element, self, target, move |button, feedback| {
            if primary {
                button
                    .bg(self.primary_button(feedback.hover, feedback.press))
                    .text_color(self.on_accent)
            } else {
                button.bg(feedback.fill(self.subtle, self.pressed))
            }
        })
    }

    pub fn text_button(self, element: Stateful<Div>, danger: bool) -> impl IntoElement {
        let element = element.h(px(34.)).px(px(9.)).justify_center();
        motion::respond(element, self, Target::Control, move |button, feedback| {
            if danger {
                button
                    .text_color(
                        self.muted
                            .blend(self.warning.alpha(feedback.hover.max(feedback.press))),
                    )
                    .bg(self.warning.alpha(0.08 * feedback.press))
            } else {
                button
                    .text_color(feedback.ink(self))
                    .bg(self.pressed.alpha(self.pressed.a * feedback.press))
            }
        })
    }

    pub fn cancel(self, id: &'static str, cx: &Context<Panel>) -> impl IntoElement {
        self.text_button(
            self.action(id, tr::cancel(), cx, Panel::back)
                .child(tr::cancel()),
            false,
        )
    }

    pub fn choices<Value: Copy + PartialEq + 'static, const COUNT: usize>(
        self,
        id: &'static str,
        current: Option<Value>,
        items: [(Value, impl Into<SharedString>, impl Into<SharedString>); COUNT],
        cx: &Context<Panel>,
        action: impl Fn(Value, &mut Panel, &mut Window, &mut Context<Panel>) + Copy + 'static,
    ) -> impl IntoElement {
        let index = items
            .iter()
            .position(|(value, _, _)| Some(*value) == current);
        let group = items
            .each_ref()
            .map(|item| (item.0, Rc::new(OnceCell::<gpui::FocusHandle>::new())));
        motion::choices(
            id,
            index,
            self,
            items
                .into_iter()
                .enumerate()
                .map(move |(position, (value, id, label))| {
                    let next = group[(position + 1) % COUNT].clone();
                    let previous = group[(position + COUNT - 1) % COUNT].clone();
                    let selected = Some(value) == current;
                    let label = label.into();
                    let element = self
                        .action(id, label.clone(), cx, move |panel, window, cx| {
                            action(value, panel, window, cx)
                        })
                        .role(gpui::Role::RadioButton)
                        .on_key_down(cx.listener(
                            move |panel, event: &gpui::KeyDownEvent, window, cx| {
                                let (value, slot) = match event.keystroke.key.as_str() {
                                    "left" | "up" => &previous,
                                    "right" | "down" => &next,
                                    _ => return,
                                };
                                if let Some(handle) = slot.get() {
                                    window.focus(handle, cx);
                                    action(*value, panel, window, cx);
                                    reveal_focus(&panel.content_scroll, window, cx);
                                    window.prevent_default();
                                    cx.stop_propagation();
                                    cx.notify();
                                }
                            },
                        ))
                        .aria_toggled(if selected {
                            gpui::Toggled::True
                        } else {
                            gpui::Toggled::False
                        })
                        .px(px(10.))
                        .h(px(36.))
                        .max_w_full()
                        .justify_center()
                        .font_weight(FontWeight::MEDIUM)
                        .child(div().mx(px(-10.)).truncate().child(label));
                    let target = Target::Choice {
                        handle: group[position].1.clone(),
                        stop: position == index.unwrap_or(0),
                    };
                    motion::respond(element, self, target, move |item, feedback| {
                        item.text_color(if selected {
                            self.text
                        } else {
                            feedback.ink(self)
                        })
                        .opacity(1. - 0.24 * feedback.press)
                    })
                }),
        )
    }

    pub fn switch(
        self,
        id: &'static str,
        label: &'static str,
        selected: bool,
        cx: &Context<Panel>,
        action: impl Fn(&mut Panel, &mut Window, &mut Context<Panel>) + 'static,
    ) -> impl IntoElement {
        let control = self.action(id, label, cx, action).justify_center();
        row()
            .justify_between()
            .min_h(px(36.))
            .py(px(8.))
            .child(
                div()
                    .debug_selector(move || format!("{id}-label"))
                    .flex_1()
                    .min_w_0()
                    .child(label),
            )
            .child(self.toggle(control, selected, false))
    }

    pub fn switch_with_hint(
        self,
        id: &'static str,
        label: &'static str,
        hint: impl Into<SharedString>,
        selected: bool,
        cx: &Context<Panel>,
        action: impl Fn(&mut Panel, &mut Window, &mut Context<Panel>) + 'static,
    ) -> Div {
        column()
            .gap(px(4.))
            .child(self.switch(id, label, selected, cx, action))
            .child(self.small(hint))
    }
}
