mod automation;
mod frame;
mod motion;
mod pages;
mod popup;
mod preferences;
#[cfg(test)]
mod tests;
pub(crate) mod theme;
mod widgets;

use crate::{
    i18n::{self as tr, Language},
    icons::{self, Icon},
    ipc::{Client, PanelTarget, Request, Snapshot, TimerFeed},
    mode::{Limit, Plan, parse_time, time_label},
    policy::Protection,
};
use gpui::{
    App, Bounds, Context, Div, FocusHandle, Pixels, QuitMode, Size, TitlebarOptions, Window,
    WindowBounds, WindowOptions, prelude::*, px, size,
};
use gpui_component::Root;
use popup::Popup;
use theme::{Appearance, Palette};
use widgets::{Field, column, full_label, row};

pub(crate) fn run(client: Client) {
    let Client {
        initial,
        commands,
        updates,
        drained,
    } = client;
    let sender = commands.clone();
    initial.settings.language.activate();
    gpui_platform::application()
        .with_assets(icons::PanelAssets)
        .with_quit_mode(QuitMode::LastWindowClosed)
        .run(move |cx: &mut App| {
            gpui_component::init(cx);
            popup::init(cx);
            gpui_component::set_locale(tr::locale());
            let ready = commands.clone();
            let mut initial_size = size(px(440.), px(344.));
            if let Some(display) = cx.primary_display() {
                let available = display.visible_bounds().size;
                initial_size.width = initial_size.width.min(available.width * 0.96);
                initial_size.height = initial_size.height.min(available.height * 0.92);
            }
            let opening = cx.open_window(
                WindowOptions {
                    titlebar: Some(TitlebarOptions {
                        title: Some(tr::title().into()),
                        appears_transparent: true,
                        ..Default::default()
                    }),
                    window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                        None,
                        initial_size,
                        cx,
                    ))),
                    window_min_size: Some(size(
                        initial_size.width.min(px(360.)),
                        initial_size.height.min(px(280.)),
                    )),
                    ..Default::default()
                },
                move |window, cx| {
                    frame::use_custom_border(window);
                    let panel = cx.new(|cx| Panel::new(initial, commands, updates, window, cx));
                    cx.new(|cx| Root::new(panel, window, cx))
                },
            );
            cx.spawn(async move |cx| {
                if let Err(error) = opening.await {
                    eprintln!("{}", tr::window_error(error));
                    cx.update(|cx| cx.quit());
                } else {
                    let _ = ready.send(Request::PanelReady).await;
                }
            })
            .detach();
            cx.activate(true);
        });
    sender.close();
    let _ = drained.recv_timeout(std::time::Duration::from_secs(2));
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Page {
    Home,
    Duration,
    Link,
    Tasks,
    Profiles,
    Automation,
    Power,
    Settings,
}

impl Page {
    fn title(self) -> &'static str {
        match self {
            Self::Home => tr::home(),
            Self::Duration => tr::set_time(),
            Self::Link => tr::link_app(),
            Self::Tasks => tr::session_list(),
            Self::Profiles => tr::manage_profiles(),
            Self::Automation => tr::rules(),
            Self::Power => tr::power_lid(),
            Self::Settings => tr::preferences(),
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Timing {
    Unlimited,
    Countdown,
    Until,
}

struct Editor {
    timing: Timing,
    duration: Field,
    until: Field,
    display: bool,
    lid: bool,
}

impl Editor {
    fn new(plan: Plan, window: &mut Window, cx: &mut Context<Panel>) -> Self {
        let mut editor = Self {
            timing: Timing::Unlimited,
            duration: Field::new(tr::duration_hint, "45", window, cx),
            until: Field::new(tr::end_hint, "23:30", window, cx),
            display: true,
            lid: false,
        };
        editor.load(plan, window, cx);
        editor
    }

    fn load(&mut self, plan: Plan, window: &mut Window, cx: &mut App) {
        self.display = plan.display;
        self.lid = plan.lid;
        self.duration.set("45".into(), window, cx);
        self.until.set("23:30".into(), window, cx);
        self.timing = match plan.limit {
            Limit::Unlimited => Timing::Unlimited,
            Limit::Countdown(seconds) => {
                self.duration
                    .set(seconds.div_ceil(60).to_string(), window, cx);
                Timing::Countdown
            }
            Limit::Until(minute) => {
                self.until.set(time_label(minute), window, cx);
                Timing::Until
            }
        };
    }

    fn plan(&self, cx: &App) -> Result<Plan, String> {
        let limit = match self.timing {
            Timing::Unlimited => Limit::Unlimited,
            Timing::Until => Limit::Until(parse_time(&self.until.text(cx))?),
            Timing::Countdown => {
                let seconds = self
                    .duration
                    .text(cx)
                    .parse::<u64>()
                    .ok()
                    .and_then(|minutes| minutes.checked_mul(60))
                    .ok_or_else(tr::minute_error)?;
                Limit::Countdown(seconds)
            }
        };
        limit.validate()?;
        Ok(Plan {
            display: self.display,
            lid: self.lid,
            limit,
        })
    }

    fn error(&self, message: String) -> widgets::FieldError {
        match self.timing {
            Timing::Until => self.until.error(message),
            _ => self.duration.error(message),
        }
    }
}

struct Panel {
    page: Page,
    parents: Vec<Page>,
    focus: FocusHandle,
    content_focus: FocusHandle,
    popup: Option<Popup>,
    menu_layers: Vec<popup::MenuLayer>,
    menu_dismissed: bool,
    cursor: Option<usize>,
    opener: Option<gpui::WeakFocusHandle>,
    menu_scroll: gpui::ScrollHandle,
    content_scroll: gpui::ScrollHandle,
    scroll_route: String,
    backwards: bool,
    navigation_generation: u64,
    original_size: Option<(Size<Pixels>, Size<Pixels>)>,
    system_reduced: bool,
    watching: TimerFeed,
    editing_session: (u64, bool),
    commands: async_channel::Sender<Request>,
    state: Snapshot,
    message: Option<String>,
    field_error: Option<widgets::FieldError>,
    editor: Editor,
    profile_id: Option<u32>,
    profile_position: usize,
    profile_name: Field,
    pinned: bool,
    threshold: Field,
    rules: automation::RuleEditor,
    picker: automation::Picker,
    sent: u64,
    pending: Option<(u64, Page, Page)>,
}

impl Panel {
    fn new(
        initial: Snapshot,
        commands: async_channel::Sender<Request>,
        updates: async_channel::Receiver<Snapshot>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        cx.spawn_in(window, async move |panel, cx| {
            while let Ok(state) = updates.recv().await {
                if panel
                    .update_in(cx, |panel, window, cx| {
                        let activated = panel.state.activation != state.activation;
                        if activated {
                            window.activate_window();
                        }
                        if panel.state.settings.appearance != state.settings.appearance {
                            state.settings.appearance.apply(window, cx);
                        }
                        if panel.state.settings.language != state.settings.language {
                            panel.translate(state.settings.language, window, cx);
                        }
                        if panel.state.settings.reduce_motion != state.settings.reduce_motion {
                            cx.set_reduce_motion(
                                panel.system_reduced || state.settings.reduce_motion,
                            );
                        }
                        if panel
                            .popup
                            .is_some_and(|popup| popup.stale(&panel.state, &state))
                        {
                            panel.dismiss(window, cx);
                            panel.message = Some(tr::session_changed().into());
                        }
                        panel.state = state;
                        if activated {
                            panel.open_target(window, cx);
                        }
                        if let Some((sequence, origin, destination)) = panel.pending
                            && sequence <= panel.state.processed
                        {
                            panel.pending = None;
                            if panel.page == origin
                                && panel.state.accepted
                                && (destination != origin || origin != Page::Home)
                            {
                                panel.navigate(destination, window, cx);
                            }
                        }
                        panel.sync_timers(window);
                        cx.notify();
                    })
                    .is_err()
                {
                    return;
                }
            }
            let _ = cx.update(|window, _| window.remove_window());
        })
        .detach();
        initial.settings.appearance.apply(window, cx);
        let system_reduced = motion::system_reduces_motion();
        cx.set_reduce_motion(system_reduced || initial.settings.reduce_motion);
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        cx.on_focus_lost(window, |panel, window, cx| {
            if window.focused(cx).is_none() {
                let fallback = window
                    .focus_lost_restore_target(cx)
                    .unwrap_or_else(|| panel.focus.clone());
                window.focus(&fallback, cx);
            }
        })
        .detach();
        cx.observe_keystrokes(|panel, event, window, cx| {
            if event.keystroke.key == "tab"
                && panel.popup.is_none()
                && panel.content_focus.contains_focused(window, cx)
            {
                widgets::reveal_focus(&panel.content_scroll, window, cx);
            }
        })
        .detach();
        cx.observe_window_visibility(window, |panel, _, window, cx| {
            panel.sync_timers(window);
            cx.notify();
        })
        .detach();
        cx.observe_window_bounds(window, |panel, window, _| {
            if panel.page == Page::Home && panel.original_size.is_some() {
                panel.restore_size(window);
            }
        })
        .detach();
        cx.observe_window_activation(window, |panel, window, cx| {
            if window.is_window_active() {
                panel.system_reduced = motion::system_reduces_motion();
                cx.set_reduce_motion(panel.system_reduced || panel.state.settings.reduce_motion);
            } else if panel.popup.is_some() {
                panel.dismiss(window, cx);
            }
            cx.notify();
        })
        .detach();
        cx.observe_window_appearance(window, |panel, window, cx| {
            if panel.state.settings.appearance == Appearance::System {
                Appearance::System.apply(window, cx);
                cx.notify();
            }
        })
        .detach();
        let mut panel = Self {
            page: Page::Home,
            parents: Vec::new(),
            focus,
            content_focus: cx.focus_handle().tab_stop(false),
            popup: None,
            menu_layers: Vec::new(),
            menu_dismissed: false,
            cursor: None,
            opener: None,
            menu_scroll: gpui::ScrollHandle::new(),
            content_scroll: gpui::ScrollHandle::new(),
            scroll_route: String::new(),
            backwards: false,
            navigation_generation: 0,
            original_size: None,
            system_reduced,
            watching: TimerFeed::Home,
            editing_session: (
                initial.settings.manual.generation,
                initial.settings.manual.active,
            ),
            commands,
            editor: Editor::new(initial.settings.manual.plan, window, cx),
            profile_id: None,
            profile_position: 0,
            profile_name: Field::new(tr::profile_name, "", window, cx),
            pinned: false,
            threshold: Field::new(
                tr::threshold,
                &initial.settings.protection.threshold.to_string(),
                window,
                cx,
            ),
            rules: automation::RuleEditor::new(window, cx),
            picker: automation::Picker::new(window, cx),
            sent: initial.processed,
            pending: None,
            state: initial,
            message: None,
            field_error: None,
        };
        panel.open_target(window, cx);
        panel
    }

    fn open_target(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let page = match self.state.target {
            PanelTarget::Current => return,
            PanelTarget::Duration => Page::Duration,
            PanelTarget::Profiles => Page::Profiles,
            PanelTarget::Tasks => Page::Tasks,
        };
        if self.page == page {
            return;
        }
        if self.profile_id.is_some()
            || self.rules.id.is_some()
            || self.picker.selected.is_some()
            || self.page == Page::Duration
            || (self.page == Page::Power
                && self.threshold.text(cx) != self.state.settings.protection.threshold.to_string())
        {
            self.show(Popup::LeaveEditor(page), window, cx);
            return;
        }
        self.parents.clear();
        self.navigate(page, window, cx);
    }

    fn send(&mut self, command: Request) {
        if self.pending.is_some() {
            self.message = Some(tr::busy().into());
            return;
        }
        self.message = match self.commands.try_send(command) {
            Ok(()) => {
                self.sent += 1;
                None
            }
            Err(_) => Some(tr::busy().into()),
        };
    }

    fn translate(&mut self, language: Language, window: &mut Window, cx: &mut App) {
        language.activate();
        gpui_component::set_locale(tr::locale());
        window.set_window_title(tr::title());
        for field in [
            &self.editor.duration,
            &self.editor.until,
            &self.profile_name,
            &self.threshold,
        ] {
            field.translate(window, cx);
        }
        self.translate_automation(window, cx);
        self.message = None;
        self.field_error = None;
    }

    fn submit(&mut self, command: Request, destination: Page) {
        if self.pending.is_none() {
            self.send(command);
            if self.message.is_none() {
                self.pending = Some((self.sent, self.page, destination));
            }
        } else {
            self.message = Some(tr::busy().into());
        }
    }

    fn restore_size(&mut self, window: &mut Window) {
        let Some((before, expanded)) = self.original_size else {
            return;
        };
        let current = window.viewport_size();
        if current == before && !window.is_maximized() {
            return;
        }
        self.original_size = None;
        if !window.is_maximized()
            && !window.is_fullscreen()
            && (expanded.height - current.height).abs() < px(2.)
            && (expanded.width - current.width).abs() < px(2.)
        {
            window.resize(before);
        }
    }

    fn sync_timers(&mut self, window: &Window) {
        let watch = match self.page {
            Page::Home if window.is_visible() => TimerFeed::Home,
            Page::Tasks if window.is_visible() => TimerFeed::Tasks,
            _ => TimerFeed::Off,
        };
        if self.watching != watch
            && self.pending.is_none()
            && self.commands.try_send(Request::WatchTimers(watch)).is_ok()
        {
            self.sent += 1;
            self.watching = watch;
        }
    }

    fn fit_page(&mut self, page: Page, window: &mut Window, cx: &App) {
        if window.is_maximized() || window.is_fullscreen() {
            self.original_size = None;
            return;
        }
        let current = window.viewport_size();
        if page == Page::Home {
            self.restore_size(window);
        } else if self.page == Page::Home
            && let Some(display) = window.display(cx)
        {
            let space = display.visible_bounds().bottom() - window.bounds().origin.y - px(12.);
            let height = px(504.).min(space);
            if height > current.height + px(8.) {
                let expanded = size(current.width, height);
                self.original_size = Some((current, expanded));
                window.resize(expanded);
            }
        }
    }

    fn open_child(&mut self, page: Page, window: &mut Window, cx: &mut Context<Self>) {
        self.parents.push(self.page);
        self.navigate(page, window, cx);
    }

    fn navigate(&mut self, page: Page, window: &mut Window, cx: &mut Context<Self>) {
        self.navigation_generation += 1;
        self.fit_page(page, window, cx);
        if page == Page::Home {
            self.parents.clear();
        }
        self.backwards = page == Page::Home || page == self.page;
        self.popup = None;
        self.cursor = None;
        self.opener = None;
        self.profile_id = None;
        self.rules.id = None;
        if self.page == Page::Link {
            self.picker.reset_query(window, cx);
        }
        self.picker.clear();
        self.pending = None;
        self.page = page;
        self.message = None;
        self.field_error = None;
        self.sync_timers(window);
        window.focus(&self.focus, cx);
        match page {
            Page::Duration => {
                let manual = &self.state.settings.manual;
                self.editing_session = (manual.generation, manual.active);
                self.editor.load(
                    Plan {
                        limit: manual.current_limit(),
                        ..manual.plan
                    },
                    window,
                    cx,
                );
                if self.editor.timing == Timing::Unlimited {
                    self.editor.timing = Timing::Countdown;
                }
            }
            Page::Link => {
                self.editor.load(
                    Plan {
                        display: false,
                        ..Plan::default()
                    },
                    window,
                    cx,
                );
                self.search(cx);
            }
            Page::Power => self.threshold.set(
                self.state.settings.protection.threshold.to_string(),
                window,
                cx,
            ),
            _ => {}
        }
    }

    fn back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.popup.is_some() {
            self.dismiss(window, cx);
        } else if self.profile_id.is_some() || self.rules.id.is_some() {
            self.navigate(self.page, window, cx);
        } else if self.page == Page::Link && self.picker.selected.is_some() {
            self.picker.selected = None;
            self.message = None;
            self.field_error = None;
            self.backwards = true;
            window.focus(&self.focus, cx);
        } else if self.page != Page::Home {
            let parent = self.parents.pop().unwrap_or(Page::Home);
            self.navigate(parent, window, cx);
            self.backwards = true;
        }
        cx.notify();
    }

    fn content(&self, colors: Palette, viewport: Size<Pixels>, cx: &Context<Self>) -> Div {
        match self.page {
            Page::Home => self.home(colors, viewport, cx),
            Page::Duration => self.duration_page(colors, cx),
            Page::Link => self.link_page(colors, cx),
            Page::Tasks => self.tasks(colors, cx),
            Page::Settings => self.settings(colors, cx),
            Page::Profiles => self.profiles(colors, cx),
            Page::Power => self.power(colors, cx),
            Page::Automation => self.automation(colors, cx),
        }
    }
}
