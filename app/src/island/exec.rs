use std::sync::mpsc;

use phone_share::island::view::WebSurface;
use phone_share::island::web::WebEvent;

use super::life::{self, Command, Event, Life, NativeShow, Timer};

pub trait Host {
    fn create(&mut self, surface: WebSurface);
    fn navigate(&mut self, surface: WebSurface);
    fn show(&mut self);
    fn hide(&mut self);
    fn confirm_hidden(&mut self);
    fn suspend(&mut self);
    fn resume(&mut self);
    fn close(&mut self);
    fn release_env(&mut self);
    fn native(&mut self, show: NativeShow);
    fn arm(&mut self, timer: Timer, after_ms: u64);
    fn warn_exit_timeout(&mut self);
}

pub struct Msg {
    pub event: Event,
    pub now: u64,
}

pub fn timer_event(timer: Timer) -> Event {
    match timer {
        Timer::Ready => Event::ReadyTimeout,
        Timer::Grace => Event::GraceTimeout,
        Timer::Exit => Event::ExitTimeout,
    }
}

pub fn event_of(web: WebEvent) -> Event {
    match web {
        WebEvent::Ready => Event::Ready,
        WebEvent::Leave(to) => Event::Leave(to),
        WebEvent::Open(surface) => Event::Open(surface),
    }
}

pub struct Executor<H: Host> {
    state: Life,
    host: H,
}

impl<H: Host> Executor<H> {
    pub fn new(host: H) -> Self {
        Executor {
            state: Life::Absent,
            host,
        }
    }

    #[cfg(test)]
    pub fn state(&self) -> Life {
        self.state
    }

    pub fn handle(&mut self, event: Event, now: u64) {
        let step = life::step(self.state, event, now);
        self.state = step.state;
        for command in step.commands {
            match command {
                Command::Create(surface) => self.host.create(surface),
                Command::Navigate(surface) => self.host.navigate(surface),
                Command::Show => self.host.show(),
                Command::Hide => self.host.hide(),
                Command::ConfirmHidden => self.host.confirm_hidden(),
                Command::Suspend => self.host.suspend(),
                Command::Resume => self.host.resume(),
                Command::Close => self.host.close(),
                Command::ReleaseEnv => self.host.release_env(),
                Command::Native(show) => self.host.native(show),
                Command::Arm { timer, after_ms } => self.host.arm(timer, after_ms),
                Command::WarnExitTimeout => self.host.warn_exit_timeout(),
            }
        }
    }

    pub fn run(&mut self, messages: mpsc::Receiver<Msg>) {
        while let Ok(Msg { event, now }) = messages.recv() {
            self.handle(event, now);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use phone_share::island::view::LeaveTo;

    #[derive(Clone, Debug, PartialEq, Eq)]
    enum Call {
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
        Arm(Timer, u64),
        Warn,
    }

    #[derive(Default)]
    struct Fake(Vec<Call>);

    impl Host for Fake {
        fn create(&mut self, s: WebSurface) {
            self.0.push(Call::Create(s));
        }
        fn navigate(&mut self, s: WebSurface) {
            self.0.push(Call::Navigate(s));
        }
        fn show(&mut self) {
            self.0.push(Call::Show);
        }
        fn hide(&mut self) {
            self.0.push(Call::Hide);
        }
        fn confirm_hidden(&mut self) {
            self.0.push(Call::ConfirmHidden);
        }
        fn suspend(&mut self) {
            self.0.push(Call::Suspend);
        }
        fn resume(&mut self) {
            self.0.push(Call::Resume);
        }
        fn close(&mut self) {
            self.0.push(Call::Close);
        }
        fn release_env(&mut self) {
            self.0.push(Call::ReleaseEnv);
        }
        fn native(&mut self, s: NativeShow) {
            self.0.push(Call::Native(s));
        }
        fn arm(&mut self, t: Timer, after: u64) {
            self.0.push(Call::Arm(t, after));
        }
        fn warn_exit_timeout(&mut self) {
            self.0.push(Call::Warn);
        }
    }

    fn calls(e: &mut Executor<Fake>) -> Vec<Call> {
        std::mem::take(&mut e.host.0)
    }

    const PANEL: WebSurface = WebSurface::Panel;

    #[test]
    fn a_cold_open_creates_the_page_and_arms_the_ready_timer() {
        let mut e = Executor::new(Fake::default());
        e.handle(Event::Open(PANEL), 0);
        assert_eq!(
            calls(&mut e),
            [
                Call::Native(NativeShow::Opening(PANEL)),
                Call::Create(PANEL),
                Call::Arm(Timer::Ready, life::READY_TIMEOUT_MS)
            ]
        );
        assert!(matches!(e.state(), Life::Creating { .. }));
    }

    #[test]
    fn the_page_saying_it_is_ready_shows_it() {
        let mut e = Executor::new(Fake::default());
        e.handle(Event::Open(PANEL), 0);
        calls(&mut e);
        e.handle(Event::Ready, 900);
        assert_eq!(
            calls(&mut e),
            [Call::Show, Call::Native(NativeShow::Hidden)]
        );
        assert_eq!(e.state(), Life::Live { surface: PANEL });
    }

    #[test]
    fn leaving_hides_and_confirms_the_hide_before_the_native_island_is_shown() {
        let mut e = Executor::new(Fake::default());
        e.handle(Event::Open(PANEL), 0);
        e.handle(Event::Ready, 900);
        calls(&mut e);
        e.handle(Event::Leave(LeaveTo::Strip), 5_000);
        assert_eq!(
            calls(&mut e),
            [
                Call::Hide,
                Call::ConfirmHidden,
                Call::Suspend,
                Call::Native(NativeShow::To(LeaveTo::Strip)),
                Call::Arm(Timer::Grace, life::GRACE_MS)
            ]
        );
    }

    #[test]
    fn opening_again_in_grace_resumes_the_live_page_without_creating() {
        let mut e = Executor::new(Fake::default());
        e.handle(Event::Open(PANEL), 0);
        e.handle(Event::Ready, 900);
        e.handle(Event::Leave(LeaveTo::Rest), 5_000);
        calls(&mut e);
        e.handle(Event::Open(PANEL), 9_000);
        assert_eq!(
            calls(&mut e),
            [Call::Resume, Call::Show, Call::Native(NativeShow::Hidden)]
        );
        let other = WebSurface::Look { item_id: 3 };
        e.handle(Event::Leave(LeaveTo::Rest), 10_000);
        calls(&mut e);
        e.handle(Event::Open(other), 11_000);
        assert_eq!(
            calls(&mut e),
            [
                Call::Resume,
                Call::Navigate(other),
                Call::Show,
                Call::Native(NativeShow::Hidden)
            ]
        );
    }

    #[test]
    fn grace_expiry_closes_the_page_and_the_exit_releases_the_environment() {
        let mut e = Executor::new(Fake::default());
        e.handle(Event::Open(PANEL), 0);
        e.handle(Event::Ready, 900);
        e.handle(Event::Leave(LeaveTo::Rest), 5_000);
        calls(&mut e);
        e.handle(timer_event(Timer::Grace), 5_000 + life::GRACE_MS);
        assert_eq!(
            calls(&mut e),
            [Call::Close, Call::Arm(Timer::Exit, life::EXIT_TIMEOUT_MS)]
        );
        e.handle(Event::BrowserProcessExited, 37_000);
        assert_eq!(calls(&mut e), [Call::ReleaseEnv]);
        assert_eq!(e.state(), Life::Absent);
    }

    #[test]
    fn a_stale_grace_timer_does_nothing_after_a_reopen() {
        let mut e = Executor::new(Fake::default());
        e.handle(Event::Open(PANEL), 0);
        e.handle(Event::Ready, 900);
        e.handle(Event::Leave(LeaveTo::Rest), 5_000);
        e.handle(Event::Open(PANEL), 9_000);
        calls(&mut e);
        e.handle(timer_event(Timer::Grace), 5_000 + life::GRACE_MS);
        assert!(calls(&mut e).is_empty());
        assert_eq!(e.state(), Life::Live { surface: PANEL });
    }

    #[test]
    fn an_open_while_closing_waits_and_then_creates() {
        let mut e = Executor::new(Fake::default());
        e.handle(Event::Open(PANEL), 0);
        e.handle(Event::Ready, 900);
        e.handle(Event::Leave(LeaveTo::Rest), 5_000);
        e.handle(timer_event(Timer::Grace), 5_000 + life::GRACE_MS);
        calls(&mut e);
        e.handle(Event::Open(WebSurface::Setup), 36_000);
        assert_eq!(
            calls(&mut e),
            [Call::Native(NativeShow::Opening(WebSurface::Setup))]
        );
        e.handle(Event::BrowserProcessExited, 37_500);
        assert_eq!(
            calls(&mut e),
            [
                Call::ReleaseEnv,
                Call::Create(WebSurface::Setup),
                Call::Arm(Timer::Ready, life::READY_TIMEOUT_MS)
            ]
        );
    }

    #[test]
    fn a_failed_create_shows_the_failure_and_closes() {
        let mut e = Executor::new(Fake::default());
        e.handle(Event::Open(PANEL), 0);
        calls(&mut e);
        e.handle(Event::CreateFailed, 100);
        assert_eq!(
            calls(&mut e),
            [
                Call::Native(NativeShow::Failed(PANEL)),
                Call::Close,
                Call::Arm(Timer::Exit, life::EXIT_TIMEOUT_MS)
            ]
        );
    }

    #[test]
    fn the_ready_timer_fires_only_when_the_page_never_came() {
        let mut e = Executor::new(Fake::default());
        e.handle(Event::Open(PANEL), 0);
        calls(&mut e);
        e.handle(timer_event(Timer::Ready), life::READY_TIMEOUT_MS);
        assert_eq!(calls(&mut e)[0], Call::Native(NativeShow::Failed(PANEL)));
    }

    #[test]
    fn quitting_in_any_live_state_closes_and_releases() {
        let mut e = Executor::new(Fake::default());
        e.handle(Event::Open(PANEL), 0);
        e.handle(Event::Ready, 900);
        calls(&mut e);
        e.handle(Event::Quit, 2_000);
        assert_eq!(calls(&mut e), [Call::Close, Call::ReleaseEnv]);
        assert_eq!(e.state(), Life::Absent);
    }

    #[test]
    fn the_exit_timeout_warns_and_releases() {
        let mut e = Executor::new(Fake::default());
        e.handle(Event::Open(PANEL), 0);
        e.handle(Event::Ready, 900);
        e.handle(Event::Leave(LeaveTo::Rest), 1_000);
        e.handle(timer_event(Timer::Grace), 1_000 + life::GRACE_MS);
        calls(&mut e);
        e.handle(
            timer_event(Timer::Exit),
            1_000 + life::GRACE_MS + life::EXIT_TIMEOUT_MS,
        );
        assert_eq!(calls(&mut e), [Call::Warn, Call::ReleaseEnv]);
    }

    #[test]
    fn the_pages_events_become_reducer_events() {
        assert_eq!(event_of(WebEvent::Ready), Event::Ready);
        assert_eq!(
            event_of(WebEvent::Leave(LeaveTo::Strip)),
            Event::Leave(LeaveTo::Strip)
        );
        assert_eq!(
            event_of(WebEvent::Open(WebSurface::Tour)),
            Event::Open(WebSurface::Tour)
        );
    }

    #[test]
    fn the_loop_runs_messages_in_order_until_the_channel_closes() {
        let (tx, rx) = mpsc::channel();
        tx.send(Msg {
            event: Event::Open(PANEL),
            now: 0,
        })
        .unwrap();
        tx.send(Msg {
            event: Event::Ready,
            now: 800,
        })
        .unwrap();
        drop(tx);
        let mut e = Executor::new(Fake::default());
        e.run(rx);
        assert_eq!(e.state(), Life::Live { surface: PANEL });
        assert!(e.host.0.contains(&Call::Show));
    }
}
