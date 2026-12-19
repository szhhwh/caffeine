use std::ptr::null;

use crate::{
    config::Profile,
    i18n as tr,
    ipc::{PanelTarget, Request, Snapshot},
    mode::Limit,
    wide,
};
use windows_sys::Win32::{
    Foundation::{HWND, POINT},
    UI::WindowsAndMessaging::{
        AppendMenuW, CreatePopupMenu, DestroyMenu, GetCursorPos, HMENU, IDOK, MB_DEFBUTTON2,
        MB_OKCANCEL, MF_CHECKED, MF_GRAYED, MF_POPUP, MF_SEPARATOR, MF_STRING, MessageBoxW,
        PostMessageW, SetForegroundWindow, TPM_NONOTIFY, TPM_RETURNCMD, TrackPopupMenu, WM_NULL,
    },
};

#[derive(Debug, PartialEq)]
pub(crate) enum Command {
    Panel(PanelTarget),
    Apply(Request),
    Exit,
}

enum Item {
    Status(String),
    Separator,
    Action(String, bool, Command),
    Group(&'static str, Vec<Item>),
}

impl Item {
    fn apply(label: &str, request: Request) -> Self {
        Self::Action(label.into(), false, Command::Apply(request))
    }

    fn panel(label: &str, target: PanelTarget) -> Self {
        Self::Action(label.into(), false, Command::Panel(target))
    }
}

fn entries(state: &Snapshot) -> Vec<Item> {
    let settings = &state.settings;
    let session = &settings.manual;
    let plan = session.plan;
    let generation = session.generation;
    let active = session.active;
    let mut items = vec![
        Item::panel(tr::open(), PanelTarget::Current),
        Item::Separator,
    ];
    if session.in_progress() {
        let status = if session.is_scene() {
            format!("{} · {}", settings.scene_title(), session.status())
        } else {
            session.status()
        };
        items.push(Item::Status(status));
    }
    let toggle = if session.plan.limit == Limit::Unlimited && session.in_progress() {
        tr::end_awake().to_owned()
    } else if active {
        tr::pause().to_owned()
    } else if session.in_progress() {
        tr::resume().to_owned()
    } else {
        format!("{}\t{}", tr::start_awake(), plan.limit.label())
    };
    items.push(Item::apply(&toggle, Request::toggle(session)));
    if active && session.remaining.is_some() {
        items.push(Item::apply(tr::extend(), Request::Extend(generation)));
    }
    if session.in_progress() && session.plan.limit != Limit::Unlimited {
        items.push(Item::apply(
            tr::end_awake(),
            Request::Stop(generation, active),
        ));
    }
    if !state.tasks.is_empty() {
        items.push(Item::panel(
            &tr::other_running(state.tasks.len()),
            PanelTarget::Tasks,
        ));
    }
    items.push(Item::Separator);
    let mut times = Vec::new();
    for limit in Limit::CHOICES {
        times.push(Item::Action(
            limit.label(),
            plan.limit == limit,
            Command::Apply(Request::SetDuration {
                limit,
                generation,
                active,
            }),
        ));
    }
    times.push(Item::Separator);
    let custom = !Limit::CHOICES.contains(&plan.limit);
    times.push(Item::Action(
        if custom {
            format!("{}\t{}", tr::custom(), session.current_limit().label())
        } else {
            tr::custom().into()
        },
        custom,
        Command::Panel(PanelTarget::Duration),
    ));
    items.push(Item::Group(tr::session_length(), times));
    let current = settings.current_profile().map(|profile| profile.id);
    let scene = |profile: &Profile| {
        Item::Action(
            format!(
                "{}\t{}",
                settings.profile_title(profile),
                profile.plan.limit.label()
            ),
            current == Some(profile.id),
            Command::Apply(Request::profile(profile, session)),
        )
    };
    let mut scenes = settings.profiles.iter().map(scene).collect::<Vec<_>>();
    if !scenes.is_empty() {
        scenes.push(Item::Separator);
    }
    scenes.push(Item::panel(tr::manage_profiles(), PanelTarget::Profiles));
    items.push(Item::Group(tr::profiles(), scenes));
    items.extend(
        settings
            .profiles
            .iter()
            .filter(|profile| profile.pinned)
            .map(scene),
    );
    items.push(Item::Separator);
    items.push(Item::Action(
        tr::screen().into(),
        plan.display,
        Command::Apply(Request::SetDisplay(!plan.display, generation, active)),
    ));
    items.push(Item::Action(
        tr::lid().into(),
        plan.lid,
        Command::Apply(Request::SetLid(!plan.lid, generation, active)),
    ));
    items.push(Item::Separator);
    items.push(Item::Action(
        tr::autostart().into(),
        state.autostart,
        Command::Apply(Request::SetAutostart(!state.autostart)),
    ));
    items.push(Item::Action(tr::quit().into(), false, Command::Exit));
    items
}

fn build(items: Vec<Item>, commands: &mut Vec<Command>) -> HMENU {
    unsafe {
        let menu = CreatePopupMenu();
        if menu.is_null() {
            return menu;
        }
        for item in items {
            let (flags, id, label) = match item {
                Item::Separator => {
                    AppendMenuW(menu, MF_SEPARATOR, 0, null());
                    continue;
                }
                Item::Status(label) => (MF_GRAYED, 0, label),
                Item::Action(label, checked, command) => {
                    commands.push(command);
                    (
                        if checked { MF_CHECKED } else { MF_STRING },
                        commands.len(),
                        label,
                    )
                }
                Item::Group(title, children) => {
                    let submenu = build(children, commands);
                    if !submenu.is_null()
                        && AppendMenuW(menu, MF_POPUP, submenu as usize, wide(title).as_ptr()) == 0
                    {
                        DestroyMenu(submenu);
                    }
                    continue;
                }
            };
            AppendMenuW(menu, flags, id, wide(&label.replace('&', "&&")).as_ptr());
        }
        menu
    }
}

fn confirmation(state: &Snapshot, command: &Command) -> Option<String> {
    let session = &state.settings.manual;
    if !session.in_progress() {
        return None;
    }
    match command {
        Command::Apply(Request::SetDuration { limit, .. }) => Some(session.reset_prompt(*limit)),
        Command::Apply(Request::Profile(id, ..)) => state.settings.scene_prompt(*id),
        _ => None,
    }
}

pub(crate) fn show(hwnd: HWND, state: Snapshot) -> Option<Command> {
    let mut commands = Vec::new();
    let menu = build(entries(&state), &mut commands);
    if menu.is_null() {
        return None;
    }
    unsafe {
        let mut point = POINT::default();
        GetCursorPos(&mut point);
        SetForegroundWindow(hwnd);
        let id = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_NONOTIFY,
            point.x,
            point.y,
            0,
            hwnd,
            null(),
        );
        PostMessageW(hwnd, WM_NULL, 0, 0);
        DestroyMenu(menu);
        let command = commands.into_iter().nth((id as usize).checked_sub(1)?)?;
        if let Some(message) = confirmation(&state, &command)
            && MessageBoxW(
                hwnd,
                wide(&message).as_ptr(),
                wide("Caffeine").as_ptr(),
                MB_OKCANCEL | MB_DEFBUTTON2,
            ) != IDOK
        {
            return None;
        }
        Some(command)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mode::Plan;

    fn commands(state: &Snapshot) -> Vec<Command> {
        let mut commands = Vec::new();
        let menu = build(entries(state), &mut commands);
        assert!(!menu.is_null());
        assert_ne!(unsafe { DestroyMenu(menu) }, 0);
        commands
    }

    #[test]
    fn task_list_only_appears_for_independent_sessions() {
        let mut state = Snapshot::default();
        let tasks = Command::Panel(PanelTarget::Tasks);
        assert!(!commands(&state).contains(&tasks));
        state.settings.manual.start(Plan::default()).unwrap();
        assert!(!commands(&state).contains(&tasks));
        state.tasks.push(crate::automation::Task {
            id: 1,
            rule: None,
            label: "Download".into(),
            session: state.settings.manual.clone(),
        });
        state.settings.manual.pause();
        assert!(commands(&state).contains(&tasks));
        state.tasks.clear();
        assert!(!commands(&state).contains(&tasks));
    }

    #[test]
    fn idle_duration_configures_while_scene_starts_and_pinned_is_a_shortcut() {
        let mut state = Snapshot::default();
        let scene = state.settings.profiles[1].clone();
        let start = Command::Apply(Request::profile(&scene, &state.settings.manual));
        let duration = Command::Apply(Request::SetDuration {
            limit: Limit::Countdown(900),
            generation: 0,
            active: false,
        });
        let idle = commands(&state);
        assert!(idle.contains(&Command::Apply(Request::SetActive(true, 0))));
        assert!(idle.contains(&duration));
        assert!(idle.contains(&Command::Panel(PanelTarget::Duration)));
        assert!(idle.contains(&Command::Panel(PanelTarget::Profiles)));
        assert!(confirmation(&state, &duration).is_none());
        assert!(confirmation(&state, &start).is_none());
        assert_eq!(idle.iter().filter(|command| **command == start).count(), 1);
        state.settings.profiles[1].pinned = true;
        assert_eq!(
            commands(&state)
                .iter()
                .filter(|command| **command == start)
                .count(),
            2
        );
        assert!(!idle.contains(&Command::Apply(Request::Extend(0))));
        assert!(!idle.contains(&Command::Apply(Request::Stop(0, false))));
    }

    #[test]
    fn active_and_paused_controls_keep_the_snapshot_the_user_confirmed() {
        let mut state = Snapshot::default();
        let scene = state.settings.profiles[1].clone();
        state
            .settings
            .manual
            .start_scene(scene.id, scene.plan)
            .unwrap();
        let running = commands(&state);
        assert!(running.contains(&Command::Apply(Request::SetActive(false, 1))));
        assert!(running.contains(&Command::Apply(Request::Extend(1))));
        assert!(running.contains(&Command::Apply(Request::Stop(1, true))));
        let change = Request::SetDuration {
            limit: Limit::Unlimited,
            generation: 1,
            active: true,
        };
        assert!(confirmation(&state, &Command::Apply(change.clone())).is_some());
        assert!(
            confirmation(
                &state,
                &Command::Apply(Request::profile(&scene, &state.settings.manual))
            )
            .is_some()
        );
        assert!(confirmation(&state, &Command::Apply(Request::Extend(1))).is_none());
        state.settings.manual.pause();
        assert!(!change.matches_manual(&state.settings.manual));
        let paused = commands(&state);
        assert!(paused.contains(&Command::Apply(Request::Resume(1))));
        assert!(paused.contains(&Command::Apply(Request::Stop(1, false))));
        assert!(!paused.contains(&Command::Apply(Request::Extend(1))));
        state.settings.manual.start(Plan::default()).unwrap();
        assert!(!commands(&state).contains(&Command::Apply(Request::Extend(2))));
    }

    #[test]
    fn active_unlimited_controls_end_the_session() {
        let mut state = Snapshot::default();
        state.settings.manual.start(Plan::default()).unwrap();
        let commands = commands(&state);
        assert_eq!(
            commands
                .iter()
                .filter(|command| **command == Command::Apply(Request::Stop(1, true)))
                .count(),
            1
        );
        assert!(!commands.contains(&Command::Apply(Request::SetActive(false, 1))));
        assert!(!commands.contains(&Command::Apply(Request::Extend(1))));
    }
}
