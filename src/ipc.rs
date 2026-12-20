use std::{
    io::{self, BufRead, BufReader, Read, Write},
    process::{Child, Command, Stdio},
    thread,
    time::{Duration, Instant},
};

use crate::{
    automation::{Rule, Task},
    config::{Profile, Settings},
    i18n::{self as tr, Language},
    mode::{Limit, Plan, Session},
    policy::{Protection, Supply},
    process::Process,
    ui::theme::Appearance,
};
use async_channel::{Receiver, Sender, bounded};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use windows_sys::Win32::{
    Foundation::HWND,
    UI::WindowsAndMessaging::{PostMessageW, WM_APP},
};

pub(crate) const INCOMING: u32 = WM_APP + 2;
pub(crate) const OPEN_PANEL: u32 = WM_APP + 3;
pub(crate) const PANEL_FAILED: u32 = WM_APP + 5;
const MAX_FRAME: u64 = 512 * 1024;
const PROTOCOL: &str = "Caffeine/2";

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub(crate) struct SessionSelection {
    pub manual: Option<(u64, bool)>,
    pub tasks: Vec<u64>,
}

impl SessionSelection {
    pub fn all(manual: &Session, tasks: &[Task]) -> Self {
        Self {
            manual: manual
                .in_progress()
                .then_some((manual.generation, manual.active)),
            tasks: tasks.iter().map(|task| task.id).collect(),
        }
    }

    pub fn blocked(manual: &Session, tasks: &[Task], supply: Supply, guard: Protection) -> Self {
        Self {
            manual: (manual.active && guard.block(supply).is_some())
                .then_some((manual.generation, true)),
            tasks: if guard.block(supply).is_some() {
                tasks.iter().map(|task| task.id).collect()
            } else {
                Vec::new()
            },
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub(crate) enum TimerFeed {
    Off,
    Home,
    Tasks,
}

impl TimerFeed {
    pub fn needs_update(self, previous: Option<u64>, current: Option<u64>) -> bool {
        match self {
            Self::Off => false,
            Self::Home => previous.map(|left| left / 60) != current.map(|left| left / 60),
            Self::Tasks => true,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub(crate) enum Request {
    PanelReady,
    WatchTimers(TimerFeed),
    SetActive(bool, u64),
    Resume(u64),
    SetAutostart(bool),
    SetAppearance(Appearance),
    SetLanguage(Language),
    SetNotify(bool),
    SetReduceMotion(bool),
    Quit,
    SetDuration {
        limit: crate::mode::Limit,
        generation: u64,
        active: bool,
    },
    SetDisplay(bool, u64, bool),
    SetLid(bool, u64, bool),
    Extend(u64),
    Stop(u64, bool),
    Profile(u32, Plan, u64, bool),
    SaveProfile(Profile, usize),
    DeleteProfile(u32),
    SetProtection {
        previous: Protection,
        updated: Protection,
        affected: SessionSelection,
    },
    RestoreLid,
    Bind(Process, Plan),
    SaveRule(Rule),
    DeleteRule(u32),
    Cancel(u64),
    StopAll(SessionSelection),
}

impl Request {
    pub fn toggle(session: &Session) -> Self {
        if session.plan.limit == Limit::Unlimited && session.in_progress() {
            Self::Stop(session.generation, session.active)
        } else if !session.active && session.in_progress() {
            Self::Resume(session.generation)
        } else {
            Self::SetActive(!session.active, session.generation)
        }
    }

    pub fn profile(profile: &Profile, session: &Session) -> Self {
        Self::Profile(profile.id, profile.plan, session.generation, session.active)
    }

    pub fn matches_manual(&self, manual: &Session) -> bool {
        let expected = match *self {
            Self::Stop(generation, active)
            | Self::SetDisplay(_, generation, active)
            | Self::SetLid(_, generation, active)
            | Self::Profile(_, _, generation, active)
            | Self::SetDuration {
                generation, active, ..
            } => (generation, active),
            Self::Extend(generation) => (generation, true),
            Self::Resume(generation) => (generation, false),
            Self::SetActive(value, generation) => (generation, !value),
            _ => return true,
        };
        expected == (manual.generation, manual.active)
    }
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq)]
pub(crate) enum PanelTarget {
    #[default]
    Current,
    Duration,
    Profiles,
    Tasks,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub(crate) struct Snapshot {
    pub activation: u64,
    pub target: PanelTarget,
    pub processed: u64,
    pub accepted: bool,
    pub settings: Settings,
    pub manual_end: Option<i64>,
    pub effective: Option<Plan>,
    pub supply: Supply,
    pub lid_pending: bool,
    pub release_pending: bool,
    pub tasks: Vec<Task>,
    pub autostart: bool,
    pub error: Option<String>,
}

impl Snapshot {
    pub fn sessions(&self) -> SessionSelection {
        SessionSelection::all(&self.settings.manual, &self.tasks)
    }

    pub fn affected(&self, guard: Protection) -> SessionSelection {
        SessionSelection::blocked(&self.settings.manual, &self.tasks, self.supply, guard)
    }

    pub fn needs_lid_restore(&self) -> bool {
        self.lid_pending && !self.effective.is_some_and(|plan| plan.lid)
    }
}

fn send(output: &mut impl Write, value: &impl Serialize) -> io::Result<()> {
    let mut frame = serde_json::to_vec(value)?;
    frame.push(b'\n');
    if frame.len() as u64 > MAX_FRAME {
        return Err(io::Error::other(tr::too_large()));
    }
    output.write_all(&frame)?;
    output.flush()
}

fn receive<T: DeserializeOwned>(input: &mut impl BufRead) -> io::Result<T> {
    let mut frame = Vec::new();
    input.take(MAX_FRAME).read_until(b'\n', &mut frame)?;
    if frame.pop() != Some(b'\n') {
        return Err(io::Error::other(tr::disconnected()));
    }
    serde_json::from_slice(&frame).map_err(Into::into)
}

fn writer<T: Serialize + Send + 'static>(
    mut output: impl Write + Send + 'static,
    queue: Receiver<T>,
) -> std::sync::mpsc::Receiver<()> {
    let (done, drained) = std::sync::mpsc::channel();
    thread::spawn(move || {
        while let Ok(value) = queue.recv_blocking() {
            if send(&mut output, &value).is_err() {
                break;
            }
        }
        let _ = done.send(());
    });
    drained
}

pub(crate) struct PanelProcess {
    child: Child,
    pub ready: bool,
    pub watch_timers: TimerFeed,
    pub commands: Receiver<Request>,
    updates: Sender<Snapshot>,
}

impl PanelProcess {
    pub fn launch(hwnd: HWND) -> io::Result<Self> {
        let mut child = Command::new(std::env::current_exe()?)
            .arg("--panel")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()?;
        let mut input = BufReader::new(child.stdout.take().unwrap());
        let mut output = child.stdin.take().unwrap();
        send(&mut output, &PROTOCOL)?;
        let (updates, frames) = bounded(1);
        let _ = writer(output, frames);
        let (requests, commands) = bounded(32);
        let destination = hwnd as usize;
        thread::spawn(move || {
            if receive::<String>(&mut input).as_deref().ok() != Some(PROTOCOL) {
                drop(requests);
                unsafe { PostMessageW(destination as HWND, PANEL_FAILED, 0, 0) };
                return;
            }
            while let Ok(command) = receive(&mut input) {
                if requests.send_blocking(command).is_err()
                    || unsafe { PostMessageW(destination as HWND, INCOMING, 0, 0) } == 0
                {
                    break;
                }
            }
            drop(requests);
            unsafe { PostMessageW(destination as HWND, INCOMING, 0, 0) };
        });
        Ok(Self {
            child,
            ready: false,
            watch_timers: TimerFeed::Home,
            commands,
            updates,
        })
    }

    pub fn running(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(None)) && !self.commands.is_closed()
    }

    pub fn publish(&self, snapshot: Snapshot) {
        let _ = self.updates.force_send(snapshot);
    }
}

pub(crate) struct Client {
    pub initial: Snapshot,
    pub commands: Sender<Request>,
    pub updates: Receiver<Snapshot>,
    pub drained: std::sync::mpsc::Receiver<()>,
}

impl Drop for PanelProcess {
    fn drop(&mut self) {
        self.updates.close();
        self.commands.close();
        let start = Instant::now();
        while matches!(self.child.try_wait(), Ok(None)) {
            if start.elapsed() >= Duration::from_secs(2) {
                if self.child.kill().is_ok() {
                    let _ = self.child.wait();
                }
                break;
            }
            thread::sleep(Duration::from_millis(10));
        }
    }
}

impl Client {
    pub fn connect() -> io::Result<Self> {
        let mut input = BufReader::new(io::stdin());
        if receive::<String>(&mut input)? != PROTOCOL {
            return Err(io::Error::other(tr::disconnected()));
        }
        send(&mut io::stdout(), &PROTOCOL)?;
        let initial = receive(&mut input)?;
        let (commands, requests) = bounded(32);
        let drained = writer(io::stdout(), requests);
        let (frames, updates) = bounded(1);
        thread::spawn(move || {
            while let Ok(frame) = receive(&mut input) {
                if frames.force_send(frame).is_err() {
                    break;
                }
            }
        });
        Ok(Self {
            initial,
            commands,
            updates,
            drained,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manual_controls_cannot_change_a_replaced_or_paused_session() {
        let mut manual = Session::default();
        manual.start(Plan::default()).unwrap();
        let generation = manual.generation;
        let controls = [
            Request::SetLid(true, generation, true),
            Request::SetDisplay(false, generation, true),
            Request::SetActive(false, generation),
            Request::Extend(generation),
            Request::Stop(generation, true),
            Request::Profile(1, Plan::default(), generation, true),
            Request::SetDuration {
                limit: crate::mode::Limit::Countdown(900),
                generation,
                active: true,
            },
        ];
        assert!(
            controls
                .iter()
                .all(|request| request.matches_manual(&manual))
        );
        manual.pause();
        assert!(
            controls
                .iter()
                .all(|request| !request.matches_manual(&manual))
        );
        manual.start(Plan::default()).unwrap();
        assert!(
            controls
                .iter()
                .all(|request| !request.matches_manual(&manual))
        );
    }

    #[test]
    fn toggling_unlimited_ends_the_session_instead_of_pausing_it() {
        let mut manual = Session::default();
        manual.start(Plan::default()).unwrap();
        assert_eq!(
            Request::toggle(&manual),
            Request::Stop(manual.generation, true)
        );
        manual.pause();
        assert!(!manual.in_progress());
    }

    #[test]
    fn timer_updates_match_visible_content() {
        assert!(!TimerFeed::Off.needs_update(Some(60), Some(59)));
        assert!(!TimerFeed::Home.needs_update(Some(1801), Some(1800)));
        assert!(!TimerFeed::Home.needs_update(None, None));
        assert!(TimerFeed::Home.needs_update(Some(60), Some(59)));
        assert!(TimerFeed::Tasks.needs_update(None, None));
        assert!(TimerFeed::Tasks.needs_update(Some(1801), Some(1800)));
    }

    #[test]
    fn confirmations_track_task_identity_and_protection_impact() {
        let mut state = Snapshot::default();
        state.settings.manual.start(Plan::default()).unwrap();
        let first = state.sessions();
        state.settings.manual.pause();
        assert_ne!(first, state.sessions());
        state.settings.manual.start(Plan::default()).unwrap();
        assert_ne!(first, state.sessions());
        let mut task = Task {
            id: 1,
            session: Session::default(),
            rule: None,
            label: "test".into(),
        };
        task.session
            .start(Plan {
                lid: true,
                ..Plan::default()
            })
            .unwrap();
        state.tasks.push(task);
        let before = state.sessions();
        state.tasks[0].id = 2;
        assert_ne!(before, state.sessions());
        assert!(state.affected(Protection::default()).tasks.is_empty());
        assert!(state.affected(Protection::default()).manual.is_none());
        state.supply.percent = Some(10);
        assert_eq!(state.affected(Protection::default()), state.sessions());
        let plugged = Protection {
            plugged_only: true,
            ..Protection::default()
        };
        assert_eq!(state.affected(plugged), state.sessions());
        state.supply.ac = Some(true);
        assert!(state.affected(plugged).tasks.is_empty());
        assert!(state.affected(plugged).manual.is_none());
    }

    #[test]
    fn protocol_preserves_utf8_and_separates_frames() {
        let snapshot = Snapshot {
            activation: 0,
            target: PanelTarget::Current,
            processed: 0,
            accepted: false,
            settings: Settings::default(),
            manual_end: None,
            effective: None,
            supply: Supply::default(),
            lid_pending: false,
            release_pending: false,
            tasks: Vec::new(),
            autostart: true,
            error: Some("无法唤醒\n请重试".into()),
        };
        let mut bytes = Vec::new();
        send(&mut bytes, &snapshot).unwrap();
        send(&mut bytes, &Request::SetActive(false, 3)).unwrap();
        let mut input = bytes.as_slice();
        assert_eq!(receive::<Snapshot>(&mut input).unwrap(), snapshot);
        assert_eq!(
            receive::<Request>(&mut input).unwrap(),
            Request::SetActive(false, 3)
        );
        assert!(receive::<Request>(&mut input).is_err());
    }

    #[test]
    fn full_status_frames_fit_and_slow_reader_retains_only_latest() {
        use crate::automation::Trigger;
        let mut state = Snapshot::default();
        state.settings.profiles.clear();
        for id in 1..=64 {
            state.settings.profiles.push(Profile {
                id,
                name: format!("{}{id}", "测".repeat(30)),
                builtin: None,
                plan: Plan::default(),
                pinned: true,
            });
            state.settings.rules.push(Rule {
                id,
                enabled: true,
                profile: id,
                require_ac: false,
                trigger: Trigger::Process(format!("{}.exe", "a".repeat(250))),
            });
        }
        for id in 1..=128 {
            state.tasks.push(Task {
                id,
                label: format!("{} · PID {id}", "测".repeat(255)),
                rule: None,
                session: Default::default(),
            });
        }
        let mut frame = Vec::new();
        send(&mut frame, &state).unwrap();
        println!("128 tasks + 64 scenes + 64 rules: {} bytes", frame.len());
        assert_eq!(receive::<Snapshot>(&mut frame.as_slice()).unwrap(), state);
        let (updates, frames) = bounded(1);
        for count in 1..=1000 {
            state.processed = count;
            updates.force_send(state.clone()).unwrap();
        }
        assert_eq!(frames.len(), 1);
        assert_eq!(frames.try_recv().unwrap().processed, 1000);
    }

    #[test]
    fn rejects_unterminated_or_oversized_frames() {
        let mut bytes = vec![b' '; MAX_FRAME as usize];
        send(&mut bytes, &Request::Stop(1, true)).unwrap();
        assert!(receive::<Request>(&mut bytes.as_slice()).is_err());
        assert!(receive::<Request>(&mut &b"\"Stop\""[..]).is_err());
    }

    #[test]
    fn closing_panel_releases_its_child_without_a_window() {
        let mut child = Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "process::tests::short_lived_process",
                "--nocapture",
            ])
            .env("CAFFEINE_TEST_PIPE", "1")
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .spawn()
            .unwrap();
        let process = crate::process::list(&child.id().to_string())
            .unwrap()
            .into_iter()
            .find(|process| process.pid == child.id())
            .unwrap();
        let watch = crate::process::Watch::bind(&process).unwrap();
        let (updates, frames) = bounded(1);
        let drained = writer(child.stdin.take().unwrap(), frames);
        let (_requests, commands) = bounded(1);
        let panel = PanelProcess {
            child,
            commands,
            updates,
            ready: true,
            watch_timers: TimerFeed::Home,
        };
        assert!(watch.running());
        drop(panel);
        drained.recv_timeout(Duration::from_secs(1)).unwrap();
        assert!(!watch.running());
    }

    #[test]
    fn subprocess_round_trip_and_disconnect() {
        const PROBE: &str = "CAFFEINE_PIPE_TEST_CHILD";
        if std::env::var_os(PROBE).is_some() {
            let client = Client::connect().unwrap();
            assert_eq!(client.initial.settings.manual.remaining, Some(7200));
            client
                .commands
                .send_blocking(Request::SetActive(true, 0))
                .unwrap();
            assert!(
                client
                    .updates
                    .recv_blocking()
                    .unwrap()
                    .settings
                    .manual
                    .active
            );
            assert!(client.updates.recv_blocking().is_err());
            return;
        }
        let mut child = Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "ipc::tests::subprocess_round_trip_and_disconnect",
                "--nocapture",
            ])
            .env(PROBE, "1")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut output = child.stdin.take().unwrap();
        let mut state = Snapshot::default();
        state.settings.manual.remaining = Some(7200);
        send(&mut output, &PROTOCOL).unwrap();
        send(&mut output, &state).unwrap();
        let (sender, received) = std::sync::mpsc::channel();
        let input = child.stdout.take().unwrap();
        thread::spawn(move || {
            let mut ready = false;
            for line in BufReader::new(input).lines().map_while(Result::ok) {
                if !ready {
                    ready = serde_json::from_str::<String>(&line).as_deref().ok() == Some(PROTOCOL);
                } else if let Ok(command) = serde_json::from_str::<Request>(&line) {
                    let _ = sender.send(command);
                }
            }
        });
        let reply = received.recv_timeout(std::time::Duration::from_secs(5));
        state.settings.manual.active = true;
        send(&mut output, &state).unwrap();
        drop(output);
        assert_eq!(reply.unwrap(), Request::SetActive(true, 0));
        assert!(child.wait().unwrap().success());
    }
}
