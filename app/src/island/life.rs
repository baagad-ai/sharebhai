use phone_share::island::view::{LeaveTo, WebSurface};

pub const READY_TIMEOUT_MS: u64 = 15_000;
pub const GRACE_MS: u64 = 30_000;
pub const EXIT_TIMEOUT_MS: u64 = 10_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Life {
    Absent,
    Creating {
        surface: WebSurface,
        deadline: u64,
    },
    Live {
        surface: WebSurface,
    },
    Grace {
        surface: WebSurface,
        deadline: u64,
    },
    Closing {
        queued: Option<WebSurface>,
        deadline: u64,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    Open(WebSurface),
    Ready,
    CreateFailed,
    Leave(LeaveTo),
    ReadyTimeout,
    GraceTimeout,
    BrowserProcessExited,
    ExitTimeout,
    Quit,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Timer {
    Ready,
    Grace,
    Exit,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NativeShow {
    Opening(WebSurface),
    Failed(WebSurface),
    To(LeaveTo),
    Hidden,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    Create(WebSurface),
    Navigate(WebSurface),
    Show,
    Hide,
    ConfirmHidden,
    Suspend,
    Resume,
    Close,
    ReleaseEnv,
    Native(NativeShow),
    Arm { timer: Timer, after_ms: u64 },
    WarnExitTimeout,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Step {
    pub state: Life,
    pub commands: Vec<Command>,
}

fn unchanged(state: Life) -> Step {
    Step {
        state,
        commands: Vec::new(),
    }
}

fn create(surface: WebSurface, now: u64, mut commands: Vec<Command>) -> Step {
    commands.push(Command::Create(surface));
    Step {
        state: Life::Creating {
            surface,
            deadline: now + READY_TIMEOUT_MS,
        },
        commands,
    }
}

fn arm_ready(mut step: Step) -> Step {
    step.commands.push(Command::Arm {
        timer: Timer::Ready,
        after_ms: READY_TIMEOUT_MS,
    });
    step
}

fn close(queued: Option<WebSurface>, now: u64, mut commands: Vec<Command>) -> Step {
    commands.push(Command::Close);
    Step {
        state: Life::Closing {
            queued,
            deadline: now + EXIT_TIMEOUT_MS,
        },
        commands,
    }
    .arm_exit()
}

impl Step {
    fn arm_exit(mut self) -> Step {
        self.commands.push(Command::Arm {
            timer: Timer::Exit,
            after_ms: EXIT_TIMEOUT_MS,
        });
        self
    }
}

fn exited(queued: Option<WebSurface>, now: u64, mut commands: Vec<Command>) -> Step {
    commands.push(Command::ReleaseEnv);
    match queued {
        Some(surface) => arm_ready(create(surface, now, commands)),
        None => Step {
            state: Life::Absent,
            commands,
        },
    }
}

pub fn step(state: Life, event: Event, now: u64) -> Step {
    use Command::*;
    match (state, event) {
        (Life::Absent, Event::Open(surface)) => arm_ready(create(
            surface,
            now,
            vec![Native(NativeShow::Opening(surface))],
        )),
        (Life::Creating { surface, .. }, Event::Open(next)) if surface == next => unchanged(state),
        (Life::Creating { deadline, .. }, Event::Open(next)) => Step {
            state: Life::Creating {
                surface: next,
                deadline,
            },
            commands: vec![Navigate(next), Native(NativeShow::Opening(next))],
        },
        (Life::Creating { surface, .. }, Event::Ready) => Step {
            state: Life::Live { surface },
            commands: vec![Show, Native(NativeShow::Hidden)],
        },
        (Life::Creating { surface, deadline }, Event::ReadyTimeout) if now >= deadline => {
            close(None, now, vec![Native(NativeShow::Failed(surface))])
        }
        (Life::Creating { surface, .. }, Event::CreateFailed) => {
            close(None, now, vec![Native(NativeShow::Failed(surface))])
        }
        (Life::Creating { .. }, Event::Leave(to)) => {
            close(None, now, vec![Native(NativeShow::To(to))])
        }
        (Life::Live { surface }, Event::Open(next)) if surface == next => unchanged(state),
        (Life::Live { .. }, Event::Open(next)) => Step {
            state: Life::Live { surface: next },
            commands: vec![Navigate(next)],
        },
        (Life::Live { surface }, Event::Leave(to)) => Step {
            state: Life::Grace {
                surface,
                deadline: now + GRACE_MS,
            },
            commands: vec![
                Hide,
                ConfirmHidden,
                Suspend,
                Native(NativeShow::To(to)),
                Arm {
                    timer: Timer::Grace,
                    after_ms: GRACE_MS,
                },
            ],
        },
        (Life::Grace { surface, .. }, Event::Open(next)) => {
            let mut commands = vec![Resume];
            if surface != next {
                commands.push(Navigate(next));
            }
            commands.push(Show);
            commands.push(Native(NativeShow::Hidden));
            Step {
                state: Life::Live { surface: next },
                commands,
            }
        }
        (Life::Grace { deadline, .. }, Event::GraceTimeout) if now >= deadline => {
            close(None, now, Vec::new())
        }
        (Life::Closing { deadline, .. }, Event::Open(surface)) => Step {
            state: Life::Closing {
                queued: Some(surface),
                deadline,
            },
            commands: vec![Native(NativeShow::Opening(surface))],
        },
        (Life::Closing { queued, .. }, Event::BrowserProcessExited) => {
            exited(queued, now, Vec::new())
        }
        (Life::Closing { queued, deadline }, Event::ExitTimeout) if now >= deadline => {
            exited(queued, now, vec![WarnExitTimeout])
        }
        (Life::Creating { .. } | Life::Live { .. } | Life::Grace { .. }, Event::Quit) => Step {
            state: Life::Absent,
            commands: vec![Close, ReleaseEnv],
        },
        (Life::Closing { .. }, Event::Quit) => Step {
            state: Life::Absent,
            commands: vec![ReleaseEnv],
        },
        _ => unchanged(state),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Command::*;

    const PANEL: WebSurface = WebSurface::Panel;
    const SETUP: WebSurface = WebSurface::Setup;
    const TOUR: WebSurface = WebSurface::Tour;

    fn creating(surface: WebSurface, deadline: u64) -> Life {
        Life::Creating { surface, deadline }
    }
    fn grace(surface: WebSurface, deadline: u64) -> Life {
        Life::Grace { surface, deadline }
    }
    fn closing(queued: Option<WebSurface>, deadline: u64) -> Life {
        Life::Closing { queued, deadline }
    }
    fn arm(timer: Timer, after_ms: u64) -> Command {
        Arm { timer, after_ms }
    }

    #[test]
    fn opening_from_absent_creates_and_shows_the_opening_state() {
        let s = step(Life::Absent, Event::Open(PANEL), 1_000);
        assert_eq!(s.state, creating(PANEL, 1_000 + READY_TIMEOUT_MS));
        assert_eq!(
            s.commands,
            vec![
                Native(NativeShow::Opening(PANEL)),
                Create(PANEL),
                arm(Timer::Ready, READY_TIMEOUT_MS)
            ]
        );
    }

    #[test]
    fn ready_shows_the_page_and_hides_the_native_body() {
        let s = step(creating(PANEL, 16_000), Event::Ready, 3_000);
        assert_eq!(s.state, Life::Live { surface: PANEL });
        assert_eq!(s.commands, vec![Show, Native(NativeShow::Hidden)]);
    }

    #[test]
    fn a_ready_timeout_closes_and_shows_the_failure() {
        let s = step(creating(PANEL, 16_000), Event::ReadyTimeout, 16_000);
        assert_eq!(s.state, closing(None, 16_000 + EXIT_TIMEOUT_MS));
        assert_eq!(
            s.commands,
            vec![
                Native(NativeShow::Failed(PANEL)),
                Close,
                arm(Timer::Exit, EXIT_TIMEOUT_MS)
            ]
        );
    }

    #[test]
    fn a_ready_timeout_that_fires_early_is_ignored() {
        let state = creating(PANEL, 16_000);
        let s = step(state, Event::ReadyTimeout, 15_999);
        assert_eq!(s.state, state);
        assert!(s.commands.is_empty());
    }

    #[test]
    fn a_failed_create_closes_at_once() {
        let s = step(creating(PANEL, 16_000), Event::CreateFailed, 2_000);
        assert_eq!(s.state, closing(None, 2_000 + EXIT_TIMEOUT_MS));
        assert_eq!(
            s.commands,
            vec![
                Native(NativeShow::Failed(PANEL)),
                Close,
                arm(Timer::Exit, EXIT_TIMEOUT_MS)
            ]
        );
    }

    #[test]
    fn opening_another_surface_while_creating_navigates_once_ready() {
        let s = step(creating(SETUP, 16_000), Event::Open(TOUR), 2_000);
        assert_eq!(s.state, creating(TOUR, 16_000));
        assert_eq!(
            s.commands,
            vec![Navigate(TOUR), Native(NativeShow::Opening(TOUR))]
        );
    }

    #[test]
    fn opening_the_same_surface_twice_in_a_row_changes_nothing() {
        let state = creating(PANEL, 16_000);
        let s = step(state, Event::Open(PANEL), 2_000);
        assert_eq!(s.state, state);
        assert!(s.commands.is_empty());
    }

    #[test]
    fn leaving_before_ready_cancels_the_open() {
        let s = step(creating(PANEL, 16_000), Event::Leave(LeaveTo::Rest), 2_000);
        assert_eq!(s.state, closing(None, 2_000 + EXIT_TIMEOUT_MS));
        assert_eq!(
            s.commands,
            vec![
                Native(NativeShow::To(LeaveTo::Rest)),
                Close,
                arm(Timer::Exit, EXIT_TIMEOUT_MS)
            ]
        );
    }

    #[test]
    fn leaving_a_live_page_hides_it_and_starts_the_grace_period() {
        let s = step(
            Life::Live { surface: PANEL },
            Event::Leave(LeaveTo::Strip),
            50_000,
        );
        assert_eq!(s.state, grace(PANEL, 50_000 + GRACE_MS));
        assert_eq!(
            s.commands,
            vec![
                Hide,
                ConfirmHidden,
                Suspend,
                Native(NativeShow::To(LeaveTo::Strip)),
                arm(Timer::Grace, GRACE_MS)
            ]
        );
    }

    #[test]
    fn opening_another_surface_while_live_navigates() {
        let s = step(Life::Live { surface: PANEL }, Event::Open(TOUR), 5_000);
        assert_eq!(s.state, Life::Live { surface: TOUR });
        assert_eq!(s.commands, vec![Navigate(TOUR)]);
    }

    #[test]
    fn opening_the_live_surface_again_changes_nothing() {
        let state = Life::Live { surface: PANEL };
        let s = step(state, Event::Open(PANEL), 5_000);
        assert_eq!(s.state, state);
        assert!(s.commands.is_empty());
    }

    #[test]
    fn reopening_the_same_page_in_grace_resumes_it() {
        let s = step(grace(PANEL, 80_000), Event::Open(PANEL), 60_000);
        assert_eq!(s.state, Life::Live { surface: PANEL });
        assert_eq!(s.commands, vec![Resume, Show, Native(NativeShow::Hidden)]);
    }

    #[test]
    fn opening_a_different_page_in_grace_resumes_and_navigates() {
        let s = step(grace(PANEL, 80_000), Event::Open(TOUR), 60_000);
        assert_eq!(s.state, Life::Live { surface: TOUR });
        assert_eq!(
            s.commands,
            vec![Resume, Navigate(TOUR), Show, Native(NativeShow::Hidden)]
        );
    }

    #[test]
    fn the_grace_timeout_closes_the_browser() {
        let s = step(grace(PANEL, 80_000), Event::GraceTimeout, 80_000);
        assert_eq!(s.state, closing(None, 80_000 + EXIT_TIMEOUT_MS));
        assert_eq!(s.commands, vec![Close, arm(Timer::Exit, EXIT_TIMEOUT_MS)]);
    }

    #[test]
    fn a_stale_grace_timer_cannot_close_a_newer_grace_period() {
        let state = grace(PANEL, 120_000);
        let s = step(state, Event::GraceTimeout, 80_000);
        assert_eq!(s.state, state);
        assert!(s.commands.is_empty());
    }

    #[test]
    fn a_grace_timer_that_fires_while_live_is_ignored() {
        let state = Life::Live { surface: PANEL };
        let s = step(state, Event::GraceTimeout, 90_000);
        assert_eq!(s.state, state);
        assert!(s.commands.is_empty());
    }

    #[test]
    fn the_browser_exiting_releases_the_environment() {
        let s = step(closing(None, 90_000), Event::BrowserProcessExited, 85_000);
        assert_eq!(s.state, Life::Absent);
        assert_eq!(s.commands, vec![ReleaseEnv]);
    }

    #[test]
    fn the_exit_timeout_releases_the_environment_and_warns() {
        let s = step(closing(None, 90_000), Event::ExitTimeout, 90_000);
        assert_eq!(s.state, Life::Absent);
        assert_eq!(s.commands, vec![WarnExitTimeout, ReleaseEnv]);
    }

    #[test]
    fn an_open_during_closing_is_queued_and_shows_the_opening_state() {
        let s = step(closing(None, 90_000), Event::Open(PANEL), 85_000);
        assert_eq!(s.state, closing(Some(PANEL), 90_000));
        assert_eq!(s.commands, vec![Native(NativeShow::Opening(PANEL))]);
    }

    #[test]
    fn the_last_open_during_closing_wins() {
        let s = step(closing(Some(PANEL), 90_000), Event::Open(TOUR), 86_000);
        assert_eq!(s.state, closing(Some(TOUR), 90_000));
        assert_eq!(s.commands, vec![Native(NativeShow::Opening(TOUR))]);
    }

    #[test]
    fn a_queued_open_creates_right_after_the_browser_exits() {
        let s = step(
            closing(Some(PANEL), 90_000),
            Event::BrowserProcessExited,
            87_000,
        );
        assert_eq!(s.state, creating(PANEL, 87_000 + READY_TIMEOUT_MS));
        assert_eq!(
            s.commands,
            vec![
                ReleaseEnv,
                Create(PANEL),
                arm(Timer::Ready, READY_TIMEOUT_MS)
            ]
        );
    }

    #[test]
    fn a_queued_open_creates_after_the_exit_timeout_too() {
        let s = step(closing(Some(PANEL), 90_000), Event::ExitTimeout, 90_000);
        assert_eq!(s.state, creating(PANEL, 90_000 + READY_TIMEOUT_MS));
        assert_eq!(
            s.commands,
            vec![
                WarnExitTimeout,
                ReleaseEnv,
                Create(PANEL),
                arm(Timer::Ready, READY_TIMEOUT_MS)
            ]
        );
    }

    #[test]
    fn leaving_with_nothing_open_changes_nothing() {
        for state in [Life::Absent, grace(PANEL, 80_000), closing(None, 90_000)] {
            let s = step(state, Event::Leave(LeaveTo::Rest), 10_000);
            assert_eq!(s.state, state);
            assert!(s.commands.is_empty());
        }
    }

    #[test]
    fn a_ready_that_arrives_late_is_ignored() {
        for state in [
            Life::Absent,
            Life::Live { surface: PANEL },
            grace(PANEL, 80_000),
            closing(None, 90_000),
        ] {
            let s = step(state, Event::Ready, 10_000);
            assert_eq!(s.state, state);
            assert!(s.commands.is_empty());
        }
    }

    #[test]
    fn quitting_closes_whatever_is_open() {
        for state in [
            creating(PANEL, 16_000),
            Life::Live { surface: PANEL },
            grace(PANEL, 80_000),
        ] {
            let s = step(state, Event::Quit, 10_000);
            assert_eq!(s.state, Life::Absent);
            assert_eq!(s.commands, vec![Close, ReleaseEnv]);
        }
    }

    #[test]
    fn quitting_while_closing_only_releases_the_environment() {
        let s = step(closing(Some(PANEL), 90_000), Event::Quit, 10_000);
        assert_eq!(s.state, Life::Absent);
        assert_eq!(s.commands, vec![ReleaseEnv]);
    }

    #[test]
    fn quitting_with_nothing_open_does_nothing() {
        let s = step(Life::Absent, Event::Quit, 10_000);
        assert_eq!(s.state, Life::Absent);
        assert!(s.commands.is_empty());
    }

    #[test]
    fn a_timer_for_another_state_is_ignored() {
        for event in [
            Event::ReadyTimeout,
            Event::ExitTimeout,
            Event::BrowserProcessExited,
        ] {
            let s = step(Life::Absent, event, 10_000);
            assert_eq!(s.state, Life::Absent);
            assert!(s.commands.is_empty());
        }
    }

    #[test]
    fn a_full_cycle_from_open_to_absent() {
        let mut state = Life::Absent;
        let mut now = 0;
        let mut run = |event: Event, at: u64| {
            now = at;
            let s = step(state, event, now);
            state = s.state;
        };
        run(Event::Open(SETUP), 0);
        run(Event::Ready, 2_500);
        run(Event::Leave(LeaveTo::Rest), 40_000);
        run(Event::GraceTimeout, 70_000);
        run(Event::BrowserProcessExited, 72_000);
        assert_eq!(state, Life::Absent);
    }
}
