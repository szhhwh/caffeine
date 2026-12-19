use super::*;
use gpui::{FontWeight, WindowControlArea, div, rgb, svg};
use gpui_component::scroll::ScrollableElement;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows_sys::Win32::Graphics::Dwm::{
    DWMWA_BORDER_COLOR, DWMWA_COLOR_NONE, DwmSetWindowAttribute,
};

pub(super) fn use_custom_border(window: &Window) {
    if let Ok(handle) = HasWindowHandle::window_handle(window)
        && let RawWindowHandle::Win32(handle) = handle.as_raw()
    {
        let color = DWMWA_COLOR_NONE;
        unsafe {
            DwmSetWindowAttribute(
                handle.hwnd.get() as _,
                DWMWA_BORDER_COLOR as u32,
                (&raw const color).cast(),
                std::mem::size_of_val(&color) as u32,
            );
        }
    }
}

fn mark(colors: Palette) -> impl IntoElement {
    svg()
        .w(px(26.))
        .h(px(32.))
        .text_color(colors.accent)
        .data(include_bytes!("../../assets/mark.svg"))
}

impl Panel {
    fn title_bar(&self, colors: Palette, window: &Window, cx: &Context<Self>) -> Div {
        let maximized = window.is_maximized();
        let active = window.is_window_active();
        let home = self.page == Page::Home;
        let mut bar = row()
            .h(px(52.))
            .flex_shrink_0()
            .gap_0()
            .pl(px(if home { 20. } else { 10. }))
            .when(!home, |bar| {
                bar.child(colors.glyph("back", "arrow-left", tr::back(), cx, Self::back))
            })
            .child(
                row()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .gap(px(6.))
                    .window_control_area(WindowControlArea::Drag)
                    .when(home, |area| area.child(mark(colors)))
                    .child(
                        div()
                            .truncate()
                            .text_size(px(if home { 21. } else { 17. }))
                            .font_weight(FontWeight::BOLD)
                            .when(home, |name| name.font_family("Segoe UI Variable Display"))
                            .when(!home, |name| name.ml(px(6.)))
                            .child(if home { "Caffeine" } else { self.page.title() }),
                    ),
            )
            .when(home, |bar| {
                let element = colors
                    .action("more", tr::more(), cx, |panel, window, cx| {
                        panel.show(Popup::More, window, cx)
                    })
                    .w(px(40.))
                    .h(px(32.))
                    .justify_center()
                    .aria_expanded(self.popup == Some(Popup::More));
                bar.child(motion::respond(
                    element,
                    colors,
                    motion::Target::Control,
                    move |button, feedback| {
                        button
                            .bg(feedback.fill(colors.subtle, colors.pressed))
                            .child(
                                svg()
                                    .size(px(21.))
                                    .path("icons/ellipsis.svg")
                                    .text_color(feedback.ink(colors)),
                            )
                    },
                ))
            });
        for (area, name, label) in [
            (WindowControlArea::Min, "window-minimize", tr::minimize()),
            (
                WindowControlArea::Max,
                if maximized {
                    "window-restore"
                } else {
                    "window-maximize"
                },
                if maximized {
                    tr::restore()
                } else {
                    tr::maximize()
                },
            ),
            (WindowControlArea::Close, "window-close", tr::close()),
        ] {
            let element = row()
                .id(if name == "window-restore" {
                    "window-maximize"
                } else {
                    name
                })
                .debug_selector(|| name.into())
                .h_full()
                .w(px(39.))
                .justify_center()
                .role(gpui::Role::Button)
                .aria_label(label)
                .window_control_area(area)
                .tab_index(0)
                .on_click(move |event, window, _| {
                    if matches!(event, gpui::ClickEvent::Keyboard(_)) {
                        match name {
                            "window-minimize" => window.minimize_window(),
                            "window-close" => window.remove_window(),
                            "window-restore" => {
                                if let Ok(handle) = HasWindowHandle::window_handle(window)
                                    && let RawWindowHandle::Win32(handle) = handle.as_raw()
                                {
                                    use windows_sys::Win32::UI::WindowsAndMessaging::{
                                        PostMessageW, SC_RESTORE, WM_SYSCOMMAND,
                                    };
                                    unsafe {
                                        PostMessageW(
                                            handle.hwnd.get() as _,
                                            WM_SYSCOMMAND,
                                            SC_RESTORE as usize,
                                            0,
                                        );
                                    }
                                }
                            }
                            _ => window.zoom_window(),
                        }
                    }
                });
            bar = bar.child(motion::respond(
                element,
                colors,
                motion::Target::Control,
                move |button, feedback| {
                    let ink = if active { colors.text } else { colors.muted };
                    let (fill, ink) = if name == "window-close" {
                        let amount = feedback.hover.max(feedback.press);
                        (
                            rgb(0xb93922)
                                .blend(rgb(0).alpha(0.14 * feedback.press))
                                .alpha(amount),
                            ink.blend(rgb(0xffffff).alpha(amount)),
                        )
                    } else {
                        (feedback.fill(colors.subtle, colors.pressed), ink)
                    };
                    button.bg(fill).child(
                        svg()
                            .size(px(12.))
                            .path(format!("icons/{name}.svg"))
                            .text_color(ink),
                    )
                },
            ));
        }
        bar
    }
}

impl Render for Panel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = self.state.settings.appearance.palette(window.appearance());
        let home = self.page == Page::Home;
        let compact = window.viewport_size().width < px(410.);
        let error = self
            .field_error
            .as_ref()
            .map(|error| error.message.clone())
            .or_else(|| self.message.clone())
            .or_else(|| {
                let guard = self
                    .state
                    .settings
                    .protection
                    .block(self.state.supply, self.state.settings.manual.plan);
                self.state
                    .error
                    .clone()
                    .filter(|text| !home || guard != Some(text.as_str()))
            });
        let route = format!(
            "{:?}-{:?}-{:?}-{}",
            self.page,
            self.profile_id,
            self.rules.id,
            self.picker.selected.is_some()
        );
        if self.scroll_route != route {
            self.content_scroll = gpui::ScrollHandle::new();
            self.scroll_route.clone_from(&route);
        }
        let alert_height = px(if home { 46. } else { 64. });
        let mut viewport = window.viewport_size();
        let show_scrollbar = !home || error.is_some();
        if home && error.is_some() {
            viewport.height -= alert_height;
        }
        let body = column()
            .w_full()
            .max_w(px(if home { 508. } else { 640. }))
            .mx_auto()
            .px(px(if compact { 16. } else { 24. }))
            .pb(px(if home { 10. } else { 20. }))
            .pt(if home {
                ((viewport.height - px(344.)) * 0.42).max(px(0.))
            } else {
                px(8.)
            })
            .gap(px(12.))
            .child(self.content(colors, viewport, cx));
        column()
            .id("caffeine")
            .track_focus(&self.focus)
            .relative()
            .size_full()
            .gap_0()
            .overflow_hidden()
            .font_family(if tr::locale() == "en" {
                "Segoe UI"
            } else {
                "Microsoft YaHei UI"
            })
            .text_size(px(14.))
            .line_height(px(21.))
            .border_1()
            .border_color(colors.line)
            .bg(colors.background)
            .text_color(colors.text)
            .when(self.popup.is_some(), |root| {
                root.key_context("CaffeinePopup")
                    .on_action(cx.listener(|panel, _: &popup::NextOption, _, cx| {
                        panel.move_cursor(false, cx)
                    }))
                    .on_action(cx.listener(|panel, _: &popup::PreviousOption, _, cx| {
                        panel.move_cursor(true, cx)
                    }))
            })
            .capture_key_down(
                cx.listener(|panel, event: &gpui::KeyDownEvent, window, cx| {
                    let repeat = event.is_held
                        && (event.keystroke.key == "escape"
                            || (panel.popup.is_some()
                                && matches!(event.keystroke.key.as_str(), "enter" | "space")));
                    if repeat
                        || (panel.popup.is_some() && panel.menu_key(&event.keystroke, window, cx))
                    {
                        cx.stop_propagation();
                        window.prevent_default();
                    }
                }),
            )
            .on_key_down(
                cx.listener(|panel, event: &gpui::KeyDownEvent, window, cx| {
                    if event.keystroke.key == "escape" && panel.page != Page::Home {
                        panel.back(window, cx);
                        cx.stop_propagation();
                    }
                }),
            )
            .child(self.title_bar(colors, window, cx))
            .when_some(error, |root, text| {
                root.child(motion::reveal(
                    column()
                        .flex_shrink_0()
                        .mx(px(16.))
                        .rounded(px(6.))
                        .bg(colors.warning.alpha(0.08))
                        .text_color(colors.warning)
                        .child(
                            div()
                                .id("panel-error")
                                .debug_selector(|| "panel-error".into())
                                .role(gpui::Role::Alert)
                                .aria_label(text.clone())
                                .text_size(px(13.))
                                .line_height(px(18.))
                                .px(px(8.))
                                .py(px(5.))
                                .max_h(alert_height)
                                .overflow_y_scroll()
                                .child(text),
                        ),
                    "alert-in",
                    (0., -4.),
                ))
            })
            .child(
                div()
                    .id(format!("scroll-{route}"))
                    .track_focus(&self.content_focus)
                    .tab_stop(false)
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .track_scroll(&self.content_scroll)
                    .when(show_scrollbar, |area| {
                        area.vertical_scrollbar(&self.content_scroll)
                    })
                    .child(motion::reveal(
                        body,
                        route,
                        if self.backwards {
                            (-10., 0.)
                        } else if home {
                            (0., 5.)
                        } else {
                            (12., 0.)
                        },
                    )),
            )
            .children(self.menu_overlay(colors, window, cx))
    }
}
