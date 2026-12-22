mod a11y;
mod actions;
mod anim;
mod appbar;
mod canvas;
mod drop;
mod editbox;
mod focus;
mod geom;
mod hit;
mod input;
mod intent;
mod present;
mod strip;
mod view;
mod window;
mod zones;

#[cfg(test)]
mod test_support;

use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread::JoinHandle;
use std::time::Duration;

use phone_share::core::{Core, now_ms};
use phone_share::island::arrival::{Seen, detect_arrival};
use phone_share::island::bhai;
use phone_share::island::facts::IslandFacts;
use phone_share::island::feed;
use phone_share::island::input::FeedItem;
use phone_share::island::modes::{Action, IslandState, Mode, Peek, StripField};
use phone_share::menu::SendTarget;
use sharebhai_glass::{Glass, HitTarget, Scene, ShellShape};
use sharebhai_island_model::{BhaiState, WebSurface};
use windows::Win32::Foundation::{FILETIME, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Gdi::{HDC, SetBkColor, SetTextColor};
use windows::Win32::System::SystemInformation::GetSystemTimeAsFileTime;
use windows::Win32::System::Threading::{GetCurrentProcess, GetProcessTimes};
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent, VK_ESCAPE,
};
use windows::Win32::UI::WindowsAndMessaging::{
    DefWindowProcW, GetForegroundWindow, IsWindow, KillTimer, MA_NOACTIVATE, PostMessageW, SW_HIDE,
    SW_SHOWNOACTIVATE, SetForegroundWindow, SetTimer, ShowWindow, WM_ACTIVATE, WM_APP,
    WM_CTLCOLOREDIT, WM_GETOBJECT, WM_KEYDOWN, WM_LBUTTONUP, WM_MOUSEACTIVATE, WM_MOUSEHWHEEL,
    WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_TIMER,
};

use super::life::NativeShow;
use anim::Morph;
use canvas::Canvas;
use geom::PxRect;
use intent::{Ctx, DropAim, Effect};
use present::Dib;

const WM_FACTS: u32 = WM_APP + 1;
const WM_ARM: u32 = WM_APP + 2;
const WM_BAR: u32 = WM_APP + 3;
const WM_TOGGLE: u32 = WM_APP + 4;
const WM_REPLY: u32 = WM_APP + 5;
const WM_A11Y: u32 = WM_APP + 6;
const WM_WEB_LIVE: u32 = WM_APP + 7;
const WM_USER_HIDDEN: u32 = WM_APP + 8;
const WM_STRIP_ITEMS: u32 = WM_APP + 9;
const WM_EDIT_KEY: u32 = WM_APP + 10;
const T_INTENT: usize = 1;
const T_LEAVE: usize = 2;
const T_PEEK: usize = 3;
const T_FRAME: usize = 4;
const T_BLINK: usize = 5;
const PEEK_MS: u32 = 6000;
const INTENT_MS: u32 = 160;
const LEAVE_MS: u32 = 450;
const TITLE: &str = "sharebhai island";

pub trait OpenSurface: Send + Sync {
    fn open(&self, surface: WebSurface);
}

#[derive(Default)]
struct Late(OnceLock<Arc<dyn OpenSurface>>);

impl Late {
    fn open(&self, surface: WebSurface) {
        match self.0.get() {
            Some(host) => host.open(surface),
            None => tracing::warn!("no panel host to open {surface:?}"),
        }
    }
}

pub struct Handle {
    late: Arc<Late>,
}

impl Handle {
    pub fn set_host(&self, host: Arc<dyn OpenSurface>) {
        let _ = self.late.0.set(host);
    }

    pub fn show(&self, show: NativeShow) {
        match show {
            NativeShow::Opening(_) => {}
            NativeShow::Failed(_) => {
                reply(Action::WebFailed);
                post_with(WM_WEB_LIVE, 0);
            }
            NativeShow::To(to) => {
                reply(Action::WebLeave { to });
                post_with(WM_WEB_LIVE, 0);
            }
            NativeShow::Hidden => {
                reply(Action::WebReady);
                post_with(WM_WEB_LIVE, 1);
            }
        }
    }
}

pub fn set_hidden(hidden: bool) {
    post_with(WM_USER_HIDDEN, usize::from(hidden));
}

pub fn enabled() -> bool {
    std::env::var("SHAREBHAI_NATIVE_ISLAND").is_ok_and(|v| v == "1")
}

static TARGET: AtomicIsize = AtomicIsize::new(0);
static REPLIES: Mutex<Vec<Action>> = Mutex::new(Vec::new());

fn post(msg: u32) {
    post_with(msg, 0);
}

fn post_with(msg: u32, wp: usize) {
    let hwnd = TARGET.load(Ordering::Relaxed);
    if hwnd != 0 {
        // SAFETY: posting to the island window by its handle value.
        unsafe {
            let _ = PostMessageW(Some(HWND(hwnd as *mut _)), msg, WPARAM(wp), LPARAM(0));
        }
    }
}

pub fn toggle() {
    post(WM_TOGGLE);
}

fn reply(action: Action) {
    REPLIES
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .push(action);
    post(WM_REPLY);
}

struct Warm(Glass);

// SAFETY: the Glass is built on a worker thread, moved once to the UI thread, and never used from two threads.
unsafe impl Send for Warm {}

static WARM: Mutex<Option<JoinHandle<Option<Warm>>>> = Mutex::new(None);

pub fn prewarm() {
    let worker = std::thread::Builder::new()
        .name("island-glass".into())
        .spawn(|| Glass::new(window::appearance()).ok().map(Warm));
    if let Ok(handle) = worker {
        *WARM.lock().unwrap_or_else(|e| e.into_inner()) = Some(handle);
    }
}

fn take_glass() -> Result<Glass, String> {
    let warm = WARM.lock().unwrap_or_else(|e| e.into_inner()).take();
    if let Some(Warm(glass)) = warm.and_then(|h| h.join().ok()).flatten() {
        return Ok(glass);
    }
    Glass::new(window::appearance()).map_err(|e| e.to_string())
}

pub fn process_age_ms() -> f64 {
    let (mut created, mut a, mut b, mut c) = (
        FILETIME::default(),
        FILETIME::default(),
        FILETIME::default(),
        FILETIME::default(),
    );
    // SAFETY: the four FILETIMEs are locals of the size the call fills.
    let now = unsafe {
        let _ = GetProcessTimes(GetCurrentProcess(), &mut created, &mut a, &mut b, &mut c);
        GetSystemTimeAsFileTime()
    };
    let ticks = |f: FILETIME| (u64::from(f.dwHighDateTime) << 32) | u64::from(f.dwLowDateTime);
    ticks(now).saturating_sub(ticks(created)) as f64 / 10_000.0
}

#[derive(Clone)]
struct MorphRun {
    morph: Morph,
    big: Rc<Scene>,
}

#[derive(Clone, Copy)]
struct RestFacts {
    blinks: bool,
}

impl RestFacts {
    fn of(
        surface: &sharebhai_glass::Surface,
        facts: &IslandFacts,
        reduced: bool,
    ) -> Option<RestFacts> {
        let sharebhai_glass::Surface::Rest(v) = surface else {
            return None;
        };
        let at_rest = matches!(
            v.lead,
            sharebhai_island_model::Lead::Bhai {
                state: BhaiState::Rest | BhaiState::Blink
            }
        );
        Some(RestFacts {
            blinks: at_rest && bhai::should_blink(BhaiState::Rest, facts.bhai_energy, reduced),
        })
    }
}

fn same_meta(a: &Scene, b: &Scene) -> bool {
    a.shell == b.shell && a.reach == b.reach && a.hits == b.hits && a.a11y == b.a11y
}

fn running_done(run: &Option<MorphRun>, now: i64) -> bool {
    run.as_ref().is_none_or(|r| r.morph.done(now))
}

fn random_unit() -> f64 {
    use std::hash::{BuildHasher, Hasher};
    let bits = std::collections::hash_map::RandomState::new()
        .build_hasher()
        .finish();
    (bits >> 11) as f64 / (1u64 << 53) as f64
}

struct Native {
    hwnd: HWND,
    env: PxRect,
    scale: f64,
    core: Arc<Core>,
    host: Arc<Late>,
    glass: RefCell<Glass>,
    dib: RefCell<Dib>,
    touched: Cell<PxRect>,
    state: RefCell<IslandState>,
    facts: RefCell<IslandFacts>,
    scene: RefCell<Rc<Scene>>,
    canvas: RefCell<Canvas>,
    morph: RefCell<Option<MorphRun>>,
    shape: Cell<ShellShape>,
    clock_on: Cell<bool>,
    blink: Cell<bool>,
    blink_armed: Cell<bool>,
    last_rest: Cell<Option<RestFacts>>,
    seen: RefCell<Option<Seen>>,
    dragged: RefCell<Vec<PathBuf>>,
    hot: RefCell<Option<String>>,
    offset: Cell<i32>,
    armed: Cell<bool>,
    tracking: Cell<bool>,
    shown: Cell<bool>,
    last_armed: Cell<bool>,
    web_live: Cell<bool>,
    user_hidden: Cell<bool>,
    behind_fullscreen: Cell<bool>,
    busy: Cell<bool>,
    reentries: Cell<u64>,
    slot: Arc<Mutex<Option<IslandFacts>>>,
    adapter: RefCell<accesskit_windows::Adapter>,
    shared: a11y::Shared,
    strip: RefCell<strip::Side>,
    scroll_pending: Cell<f64>,
    edit: RefCell<Option<editbox::EditBox>>,
    focus: RefCell<focus::Focus>,
    fetched: Arc<Mutex<Fetched>>,
}

type StripQueryKey = phone_share::island::strip::ServerQuery;
type Fetched = Option<(StripQueryKey, Vec<FeedItem>)>;

thread_local! {
    static NATIVE: RefCell<Option<Rc<Native>>> = const { RefCell::new(None) };
}

fn with_native<R>(f: impl FnOnce(&Rc<Native>) -> R) -> Option<R> {
    let native = NATIVE.with(|n| n.borrow().clone());
    native.as_ref().map(f)
}

struct Actions {
    shared: a11y::Shared,
}

impl accesskit::ActionHandler for Actions {
    fn do_action(&mut self, request: accesskit::ActionRequest) {
        if let Some(id) = a11y::action_for(&self.shared.nodes(), &request) {
            self.shared.click(id);
            post(WM_A11Y);
        }
    }
}

struct Initial(accesskit::TreeUpdate);

impl accesskit::ActivationHandler for Initial {
    fn request_initial_tree(&mut self) -> Option<accesskit::TreeUpdate> {
        Some(self.0.clone())
    }
}

struct Lands;

impl drop::Landing for Lands {
    fn entered(&self, paths: &[PathBuf]) {
        with_native(|n| {
            *n.dragged.borrow_mut() = paths.to_vec();
            n.dispatch(&Action::DragEnter);
        });
    }

    fn left(&self) {
        with_native(|n| {
            n.dispatch(&Action::DragLeave);
            n.clear_drag();
        });
    }

    fn over(&self, at: (i32, i32)) {
        with_native(|n| n.hover_target(at));
    }

    fn dropped(&self, paths: Vec<PathBuf>, at: (i32, i32)) {
        with_native(|n| n.land(paths, at));
    }
}

impl Native {
    fn rebuild(&self) {
        if self.busy.replace(true) {
            self.reentries.set(self.reentries.get() + 1);
            return;
        }
        let now = now_ms() as i64;
        let state = self.state.borrow().clone();
        self.want_items(&state);
        let (scene, target_shape, rest) = self.layout(&state, now);
        let scene = Rc::new(scene);
        let previous = self.scene.replace(scene.clone());
        let first = !self.shown.get();
        self.plan_morph(first, &previous, &scene, target_shape, now);
        let meta = first || !same_meta(&previous, &scene);
        self.present(&state, now, meta);
        self.last_rest.set(rest);
        self.settle_ambient();
        self.busy.set(false);
        self.sync_edit();
        if self.state.borrow().mode != Mode::Strip {
            self.release_focus();
        }
    }

    fn take_focus(&self) {
        // SAFETY: reading the foreground window and activating our own window after a click on it.
        unsafe {
            let foreground = GetForegroundWindow().0 as isize;
            let step = self
                .focus
                .borrow_mut()
                .clicked_in_strip(foreground, self.hwnd.0 as isize);
            if step == focus::Step::Take {
                let _ = SetForegroundWindow(self.hwnd);
            }
        }
    }

    fn release_focus(&self) {
        let step = self.focus.borrow_mut().strip_closed();
        if let focus::Step::Give(window) = step {
            let window = HWND(window as *mut _);
            // SAFETY: handing the foreground back to the window that had it, only if it still exists and we still hold it.
            unsafe {
                if IsWindow(Some(window)).as_bool() && GetForegroundWindow() == self.hwnd {
                    let _ = SetForegroundWindow(window);
                }
            }
        }
    }

    fn escape_key(&self) {
        let strip = self.state.borrow().mode == Mode::Strip;
        let boxed = self.edit.borrow().is_some();
        if self.focus.borrow().escape(strip, boxed) == focus::Step::Escape {
            self.dispatch(&Action::Escape);
        }
    }

    fn deactivated(&self) {
        if self.edit.borrow().is_none() {
            self.focus.borrow_mut().lost();
        }
    }

    fn screen_rect(&self, field: StripField) -> Option<(i32, i32, i32, i32)> {
        let rect = editbox::field_rect(&editbox::target_for(field), &self.strip.borrow().hits)?;
        let t = editbox::text_rect(field, rect).device(self.scale);
        Some((
            self.env.left + self.offset.get() + t.x0.round() as i32,
            self.env.top + t.y0.round() as i32,
            t.width().round() as i32,
            t.height().round() as i32,
        ))
    }

    fn sync_edit(&self) {
        let (want, text) = {
            let s = self.state.borrow();
            let want = (s.mode == Mode::Strip).then_some(s.strip.edit).flatten();
            let text = match want {
                Some(StripField::Search) => s.strip.query.clone(),
                Some(StripField::Composer) => s.strip.draft.clone(),
                None => String::new(),
            };
            (want, text)
        };
        let have = self.edit.borrow().as_ref().map(|e| e.field);
        if want == have {
            if let (Some(field), Some(e)) = (want, self.edit.borrow().as_ref())
                && let Some(at) = self.screen_rect(field)
            {
                e.place(at);
            }
            return;
        }
        let old = self.edit.borrow_mut().take();
        if let Some(old) = old {
            old.close(want.is_none());
        }
        if let Some(field) = want
            && let Some(at) = self.screen_rect(field)
        {
            let opened = editbox::EditBox::open(self.hwnd, field, &text, at, self.scale);
            *self.edit.borrow_mut() = opened;
        }
    }

    fn edit_key(&self, key: usize) {
        let taken = self.edit.borrow().as_ref().map(|e| (e.field, e.text()));
        let Some((field, text)) = taken else { return };
        match key {
            editbox::KEY_ENTER => {
                self.dispatch(&Action::EditSubmit { text });
                if field == StripField::Composer {
                    let effect = intent::strip_click(
                        &sharebhai_glass::StripTarget::Send,
                        &self.state.borrow(),
                    );
                    self.run(effect);
                }
            }
            editbox::KEY_ESCAPE | editbox::KEY_BLUR => {
                if field == StripField::Composer {
                    self.dispatch(&Action::EditDraft { text });
                }
                self.dispatch(&Action::EditClose);
            }
            _ => {}
        }
    }

    fn commit_composer(&self) {
        let text = self
            .edit
            .borrow()
            .as_ref()
            .filter(|e| e.field == StripField::Composer)
            .map(|e| e.text());
        if let Some(text) = text {
            self.dispatch(&Action::EditDraft { text });
        }
    }

    fn hover_close(&self) {
        if self.state.borrow().strip.edit.is_none() {
            self.dispatch(&Action::HoverClose);
        }
    }

    fn want_items(&self, state: &IslandState) {
        let wanted = (state.mode == Mode::Strip)
            .then(|| strip::wanted(&state.strip))
            .flatten();
        let mut side = self.strip.borrow_mut();
        let Some(q) = wanted else {
            side.items = None;
            side.asked = None;
            return;
        };
        let facts = self.facts.borrow();
        let key = (q.clone(), facts.feed.len(), facts.pinned_count);
        if side.asked.as_ref() == Some(&key) {
            return;
        }
        side.asked = Some(key);
        drop(facts);
        let core = self.core.clone();
        let slot = self.fetched.clone();
        let hwnd = self.hwnd.0 as isize;
        let _ = std::thread::Builder::new()
            .name("island-strip-items".into())
            .spawn(move || {
                let found = match core.island_strip_items(&q) {
                    Ok(items) => items,
                    Err(e) => {
                        tracing::warn!("strip query failed: {e:?}");
                        return;
                    }
                };
                *slot.lock().unwrap_or_else(|e| e.into_inner()) = Some((q, found));
                // SAFETY: posting to the island window by its handle value.
                unsafe {
                    let _ = PostMessageW(
                        Some(HWND(hwnd as *mut _)),
                        WM_STRIP_ITEMS,
                        WPARAM(0),
                        LPARAM(0),
                    );
                }
            });
    }

    fn take_items(&self) {
        let got = self
            .fetched
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take();
        let Some((q, items)) = got else { return };
        let current = strip::wanted(&self.state.borrow().strip);
        if current.as_ref() != Some(&q) {
            return;
        }
        self.strip.borrow_mut().items = Some((q, items));
        self.rebuild();
    }

    fn scroll_by(&self, px: f64) {
        if self.state.borrow().mode != Mode::Strip {
            return;
        }
        self.scroll_pending.set(self.scroll_pending.get() + px);
        self.clock(true);
    }

    fn take_scroll(&self) {
        let by = self.scroll_pending.replace(0.0);
        if by == 0.0 {
            return;
        }
        let (current, max) = (
            self.state.borrow().strip.scroll_x,
            self.strip.borrow().max_scroll,
        );
        let x = strip::scrolled(current, by, max);
        if x != current {
            self.dispatch(&Action::StripScroll { x });
        }
    }

    fn layout(&self, state: &IslandState, now: i64) -> (Scene, ShellShape, Option<RestFacts>) {
        let mut glass = self.glass.borrow_mut();
        let facts = self.facts.borrow();
        let ambient = view::Ambient {
            blink: self.blink.get(),
        };
        let appearance = glass.appearance();
        if state.mode == Mode::Strip {
            let side = self.strip.borrow();
            let items = side.items.as_ref().map(|(_, v)| v.as_slice());
            let view = strip::view(&state.strip, &facts, items, appearance, now);
            drop(side);
            let laid = glass.layout_strip(
                &view,
                sharebhai_glass::StripState::scrolled(f64::from(state.strip.scroll_x)),
                self.scale,
            );
            self.strip.borrow_mut().take(&laid);
            let shape = strip::shape(&laid.scene);
            return (laid.scene, shape, None);
        }
        let mut surface = Self::surface(
            &mut glass,
            state,
            &facts,
            &self.dragged.borrow(),
            self.hot.borrow().as_deref(),
            now,
            &ambient,
        );
        let mut rest = RestFacts::of(&surface, &facts, appearance.reduced_motion);
        if ambient.blink && !rest.as_ref().is_some_and(|r| r.blinks) {
            self.blink.set(false);
            let calm = view::Ambient { blink: false };
            surface = Self::surface(
                &mut glass,
                state,
                &facts,
                &self.dragged.borrow(),
                self.hot.borrow().as_deref(),
                now,
                &calm,
            );
            rest = RestFacts::of(&surface, &facts, appearance.reduced_motion);
        }
        let shape = glass.shell_shape(&surface);
        (glass.layout(&surface, self.scale), shape, rest)
    }

    fn surface(
        glass: &mut Glass,
        state: &IslandState,
        facts: &IslandFacts,
        dragged: &[PathBuf],
        hot: Option<&str>,
        now: i64,
        ambient: &view::Ambient,
    ) -> sharebhai_glass::Surface {
        view::surface_for(&view::ViewCtx {
            state,
            facts,
            appearance: glass.appearance(),
            now,
            dragged,
            hot,
            ambient,
        })
    }

    fn plan_morph(
        &self,
        first: bool,
        previous: &Rc<Scene>,
        scene: &Rc<Scene>,
        target: ShellShape,
        now: i64,
    ) {
        let shown = self.shape.get();
        let reduced = self.glass.borrow().appearance().reduced_motion;
        let running = self.morph.borrow().clone();
        let idle = running_done(&running, now);
        let morph = match running {
            Some(run) if !run.morph.done(now) => {
                if anim::needs_morph(run.morph.to, target) {
                    let big = if anim::area(&run.big) > anim::area(scene) {
                        run.big
                    } else {
                        scene.clone()
                    };
                    Some(MorphRun {
                        morph: Morph {
                            from: run.morph.shape(now),
                            to: target,
                            started: now,
                        },
                        big,
                    })
                } else {
                    Some(MorphRun {
                        morph: Morph {
                            to: target,
                            ..run.morph
                        },
                        big: run.big,
                    })
                }
            }
            _ if !first && !reduced && anim::needs_morph(shown, target) => {
                let big = if anim::area(previous) > anim::area(scene) {
                    previous.clone()
                } else {
                    scene.clone()
                };
                Some(MorphRun {
                    morph: Morph {
                        from: shown,
                        to: target,
                        started: now,
                    },
                    big,
                })
            }
            _ => None,
        };
        if morph.is_none() {
            self.shape.set(target);
        } else if idle {
            tracing::debug!(
                "native morph start {:.0}x{:.0} to {:.0}x{:.0} at {:.0} ms",
                shown.width,
                shown.height,
                target.width,
                target.height,
                process_age_ms()
            );
        }
        let ticking = morph.is_some();
        *self.morph.borrow_mut() = morph;
        self.clock(ticking);
    }

    fn clock(&self, on: bool) {
        if self.clock_on.replace(on) == on {
            return;
        }
        // SAFETY: the frame clock is a timer on our own window.
        unsafe {
            if on {
                SetTimer(Some(self.hwnd), T_FRAME, anim::FRAME_MS, None);
            } else {
                let _ = KillTimer(Some(self.hwnd), T_FRAME);
            }
        }
    }

    fn tick(&self) {
        self.take_scroll();
        if self.busy.replace(true) {
            return;
        }
        let now = now_ms() as i64;
        let state = self.state.borrow().clone();
        let run = self.morph.borrow().clone();
        match run {
            Some(run) if run.morph.done(now) => {
                tracing::debug!("native morph end at {:.0} ms", process_age_ms());
                *self.morph.borrow_mut() = None;
                self.shape.set(run.morph.to);
                self.clock(false);
                self.present(&state, now, false);
            }
            Some(_) => self.present(&state, now, false),
            None => self.clock(false),
        }
        self.busy.set(false);
    }

    fn present(&self, state: &IslandState, now: i64, meta: bool) {
        let scene = self.scene.borrow().clone();
        let run = self.morph.borrow().clone();
        let mut glass = self.glass.borrow_mut();
        let mut canvas = self.canvas.borrow_mut();
        let (paint, shape) = match &run {
            Some(run) => {
                let shape = run.morph.shape(now);
                self.shape.set(shape);
                (&run.big, Some(shape))
            }
            None => (&scene, None),
        };
        let painted = match canvas.paint(&mut glass, paint, shape) {
            Ok(p) => p,
            Err(e) => {
                tracing::warn!("native island paint failed: {e}");
                return;
            }
        };
        let first = !self.shown.get();
        let armed = self.armed.get();
        if !painted.repainted
            && !meta
            && !first
            && run.is_none()
            && self.last_armed.replace(armed) == armed
        {
            return;
        }
        self.last_armed.set(armed);
        let (bw, bh) = (painted.width as i32, painted.height as i32);
        let offset = geom::scene_offset(self.env.width(), bw);
        let rect = PxRect::new(offset, 0, offset + bw, bh);
        let final_offset = geom::scene_offset(self.env.width(), scene.device_size().0 as i32);
        self.offset.set(final_offset);
        let css_width = f64::from(self.env.width()) / self.scale;
        let hit_shape = (meta || self.armed.get())
            .then(|| hit::shape_of(&scene, (final_offset, 0), view::mode_name(state)));
        let mut dib = self.dib.borrow_mut();
        let catch = self.armed.get().then(|| {
            let shape = hit_shape.as_ref().expect("shape is computed while armed");
            zones::catch_rect(shape, css_width, self.scale, dib.bounds())
        });
        let stride = dib.width as usize;
        let bounds = dib.bounds();
        let drawn = present::Scene {
            pixels: painted.pixels,
            width: bw as usize,
            rect,
        };
        let (dirty, touched) = present::write(
            dib.pixels(),
            stride,
            bounds,
            (bw > 0 && bh > 0).then_some(&drawn),
            catch,
            self.touched.get(),
        );
        self.touched.set(touched);
        if first || dirty.is_some() {
            dib.show(
                self.hwnd,
                (self.env.left, self.env.top),
                if first { None } else { dirty },
            );
        }
        drop(dib);
        drop(canvas);
        drop(glass);
        if first {
            self.shown.set(true);
            // SAFETY: showing our own window.
            unsafe {
                let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
            }
            tracing::info!(
                "native island first pill, built from the core facts, {:.0} ms after process start",
                process_age_ms()
            );
        }
        if !meta {
            return;
        }
        if let Some(shape) = hit_shape {
            input::set_zone(input::Zone {
                shape,
                origin: (self.env.left, self.env.top),
                scale: self.scale,
                css_width,
            });
        }
        self.shared.set_nodes(&scene.a11y);
        let update = self.adapter.borrow_mut().update_if_active(|| {
            a11y::tree_update(&scene.a11y, self.scale, (final_offset, 0), TITLE)
        });
        if let Some(events) = update {
            events.raise();
        }
    }

    fn settle_ambient(&self) {
        let rest = self.last_rest.get();
        let blink = rest.is_some_and(|r| r.blinks);
        if blink != self.blink_armed.get() {
            self.blink_armed.set(blink);
            // SAFETY: timers on our own window.
            unsafe {
                if blink {
                    let wait = if self.blink.get() {
                        anim::BLINK_MS
                    } else {
                        bhai::next_blink_delay(random_unit()) as u32
                    };
                    SetTimer(Some(self.hwnd), T_BLINK, wait, None);
                } else {
                    let _ = KillTimer(Some(self.hwnd), T_BLINK);
                    self.blink.set(false);
                }
            }
        }
    }

    fn blinked(&self) {
        self.blink_armed.set(false);
        self.blink.set(!self.blink.get());
        self.rebuild();
    }

    fn dispatch(&self, action: &Action) {
        let step = intent::step(&self.state.borrow(), action);
        let changed = *self.state.borrow() != step.state;
        *self.state.borrow_mut() = step.state;
        if let Some(surface) = step.open {
            self.host.open(surface);
        }
        if *action == Action::DraftSent
            && let Some(e) = self.edit.borrow().as_ref()
        {
            e.set_text("");
        }
        self.time_peek();
        if changed {
            self.rebuild();
        }
    }

    fn time_peek(&self) {
        let state = self.state.borrow();
        // SAFETY: timers on our own window.
        unsafe {
            if state.mode == Mode::Peek && !state.held {
                SetTimer(Some(self.hwnd), T_PEEK, PEEK_MS, None);
            } else {
                let _ = KillTimer(Some(self.hwnd), T_PEEK);
            }
        }
    }

    fn run(&self, effect: Effect) {
        match effect {
            Effect::Nothing => {}
            Effect::Dispatch(action) => self.dispatch(&action),
            Effect::Core(call) => {
                let core = self.core.clone();
                let _ = std::thread::Builder::new()
                    .name("island-action".into())
                    .spawn(
                        move || match actions::perform(&core, &call, &actions::System) {
                            actions::After::ReopenNetwork => reopen_network(core, false),
                            actions::After::ShareAnyway => reopen_network(core, true),
                            actions::After::TextSent => reply(Action::DraftSent),
                            actions::After::Nothing => {}
                        },
                    );
            }
        }
    }

    fn subject(&self) -> Option<u64> {
        if let Some(Peek::Item { item_id }) = &self.state.borrow().peek {
            return Some(*item_id);
        }
        let facts = self.facts.borrow();
        phone_share::island::capsule::failed_send(&facts.send_outcome_input(), &facts.feed)
            .map(|f| f.item_id)
    }

    fn context_click(&self, target: &HitTarget) -> Effect {
        let pending = self.facts.borrow().pending.first().map(|p| p.id.clone());
        let state = self.state.borrow();
        intent::click(
            target,
            &Ctx {
                mode: &state.mode,
                pending: pending.as_deref(),
                subject: self.subject(),
            },
        )
    }

    fn sync_pick(&self) {
        let has = self.facts.borrow().pick.is_some();
        let picking = self.state.borrow().mode == Mode::Pick;
        if has && !picking {
            self.dispatch(&Action::PickOpen);
        } else if !has && picking {
            self.dispatch(&Action::PickClose);
        }
    }

    fn strip_click(&self, at: (i32, i32)) -> bool {
        if self.state.borrow().mode != Mode::Strip {
            return false;
        }
        let p = sharebhai_glass::Point::new(
            f64::from(at.0 - self.offset.get()) / self.scale,
            f64::from(at.1) / self.scale,
        );
        let target = self
            .strip
            .borrow()
            .hits
            .iter()
            .rev()
            .find(|h| h.rect.contains(p))
            .map(|h| h.target);
        let Some(target) = target else {
            return false;
        };
        self.commit_composer();
        let effect = intent::strip_click(&target, &self.state.borrow());
        self.run(effect);
        true
    }

    fn click(&self, at: (i32, i32)) {
        if self.state.borrow().mode == Mode::Strip {
            self.take_focus();
        }
        if self.strip_click(at) {
            return;
        }
        let scene = self.scene.borrow();
        let Some(target) = hit::target_at(&scene, (self.offset.get(), 0), at).cloned() else {
            return;
        };
        drop(scene);
        let effect = self.context_click(&target);
        self.run(effect);
    }

    fn clear_drag(&self) {
        self.dragged.borrow_mut().clear();
        *self.hot.borrow_mut() = None;
    }

    fn hover_target(&self, screen: (i32, i32)) {
        let at = (screen.0 - self.env.left, screen.1 - self.env.top);
        let hot = match hit::target_at(&self.scene.borrow(), (self.offset.get(), 0), at) {
            Some(HitTarget::Target(id)) => Some(id.clone()),
            _ => None,
        };
        if *self.hot.borrow() != hot {
            *self.hot.borrow_mut() = hot;
            self.rebuild();
        }
    }

    fn arrive(&self) {
        let arrival = {
            let f = self.facts.borrow();
            detect_arrival(
                self.seen.borrow().as_ref(),
                &f.feed,
                &f.pending_input(),
                &f.notice_input(),
            )
        };
        *self.seen.borrow_mut() = Some(arrival.seen);
        if let Some(peek) = arrival.peek {
            self.dispatch(&Action::Peek { peek });
        }
    }

    fn land(&self, paths: Vec<PathBuf>, screen: (i32, i32)) {
        self.dispatch(&Action::DragLeave);
        self.clear_drag();
        let at = (screen.0 - self.env.left, screen.1 - self.env.top);
        let scene = self.scene.borrow();
        let target = hit::target_at(&scene, (self.offset.get(), 0), at);
        let has_targets = scene
            .hits
            .iter()
            .any(|h| matches!(h.target, HitTarget::Target(_)));
        let aim = intent::drop_target(target, has_targets);
        drop(scene);
        let send = match aim {
            DropAim::Target(id) => SendTarget::parse(&id),
            DropAim::Shelf => Some(SendTarget::Shelf),
            DropAim::Notice => None,
        };
        let core = self.core.clone();
        let _ = std::thread::Builder::new()
            .name("island-drop".into())
            .spawn(move || deliver(&core, send, &paths));
    }

    fn arm(&self, on: bool) {
        if self.armed.replace(on) != on {
            self.rebuild();
        }
    }

    fn track_leave(&self) {
        if !self.tracking.get() && self.state.borrow().mode == Mode::Peek {
            self.dispatch(&Action::Hold { held: true });
        }
        if !self.tracking.replace(true) {
            let mut t = TRACKMOUSEEVENT {
                cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                dwFlags: TME_LEAVE,
                hwndTrack: self.hwnd,
                dwHoverTime: 0,
            };
            // SAFETY: t is a local that lives across the calls; the timers target our own window.
            unsafe {
                let _ = TrackMouseEvent(&mut t);
                let _ = KillTimer(Some(self.hwnd), T_LEAVE);
                SetTimer(Some(self.hwnd), T_INTENT, INTENT_MS, None);
            }
            self.settle_ambient();
        }
    }

    fn left(&self) {
        self.tracking.set(false);
        self.settle_ambient();
        if self.state.borrow().mode == Mode::Peek {
            self.dispatch(&Action::Hold { held: false });
        }
        // SAFETY: timers on our own window.
        unsafe {
            let _ = KillTimer(Some(self.hwnd), T_INTENT);
            SetTimer(Some(self.hwnd), T_LEAVE, LEAVE_MS, None);
        }
    }

    fn apply_visibility(&self) {
        let hidden = self.web_live.get() || self.user_hidden.get() || self.behind_fullscreen.get();
        input::suspend(hidden);
        if self.shown.get() {
            // SAFETY: showing or hiding our own window.
            unsafe {
                let _ = ShowWindow(self.hwnd, if hidden { SW_HIDE } else { SW_SHOWNOACTIVATE });
            }
        }
    }

    fn take_facts(&self) {
        let latest = self.slot.lock().unwrap_or_else(|e| e.into_inner()).take();
        if let Some(facts) = latest {
            *self.facts.borrow_mut() = facts;
            self.arrive();
            self.sync_pick();
            self.rebuild();
        }
    }
}

fn lparam_point(lp: LPARAM) -> (i32, i32) {
    (
        (lp.0 & 0xffff) as i16 as i32,
        ((lp.0 >> 16) & 0xffff) as i16 as i32,
    )
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        WM_MOUSEMOVE => {
            with_native(|n| n.track_leave());
            return LRESULT(0);
        }
        WM_MOUSELEAVE => {
            with_native(|n| n.left());
            return LRESULT(0);
        }
        WM_LBUTTONUP => {
            with_native(|n| n.click(lparam_point(lp)));
            return LRESULT(0);
        }
        WM_TIMER => {
            if wp.0 != T_FRAME {
                // SAFETY: killing a one-shot timer on our own window.
                unsafe {
                    let _ = KillTimer(Some(hwnd), wp.0);
                }
            }
            match wp.0 {
                T_INTENT => with_native(|n| n.dispatch(&Action::HoverOpen)),
                T_LEAVE => with_native(|n| n.hover_close()),
                T_PEEK => with_native(|n| n.dispatch(&Action::PeekTimeout)),
                T_FRAME => with_native(|n| n.tick()),
                T_BLINK => with_native(|n| n.blinked()),
                _ => None,
            };
            return LRESULT(0);
        }
        WM_FACTS => {
            with_native(|n| n.take_facts());
            return LRESULT(0);
        }
        WM_EDIT_KEY => {
            with_native(|n| n.edit_key(wp.0));
            return LRESULT(0);
        }
        WM_CTLCOLOREDIT => {
            let brush = with_native(|n| n.edit.borrow().as_ref().map(|e| e.brush)).flatten();
            if let Some(brush) = brush {
                let hdc = HDC(wp.0 as *mut _);
                // SAFETY: setting the colours on the device context Windows handed us.
                unsafe {
                    SetTextColor(hdc, editbox::text_color());
                    SetBkColor(hdc, editbox::colorref(editbox::fill()));
                }
                return LRESULT(brush.0 as isize);
            }
        }
        WM_STRIP_ITEMS => {
            with_native(|n| n.take_items());
            return LRESULT(0);
        }
        WM_MOUSEHWHEEL => {
            let delta = ((wp.0 >> 16) & 0xffff) as i16;
            with_native(|n| n.scroll_by(strip::wheel_px(delta)));
            return LRESULT(0);
        }
        WM_MOUSEWHEEL => {
            let delta = ((wp.0 >> 16) & 0xffff) as i16;
            let shift = (wp.0 & 0x0004) != 0;
            if shift {
                with_native(|n| n.scroll_by(-strip::wheel_px(delta)));
            }
            return LRESULT(0);
        }
        WM_ARM => {
            with_native(|n| n.arm(wp.0 != 0));
            return LRESULT(0);
        }
        WM_BAR => {
            if let Some(hidden) = appbar::fullscreen_entered(wp.0, lp.0) {
                with_native(|n| {
                    n.behind_fullscreen.set(hidden);
                    n.apply_visibility();
                });
            }
            return LRESULT(0);
        }
        WM_KEYDOWN if wp.0 == usize::from(VK_ESCAPE.0) => {
            with_native(|n| n.escape_key());
            return LRESULT(0);
        }
        WM_ACTIVATE if (wp.0 & 0xffff) == 0 => {
            with_native(|n| n.deactivated());
        }
        WM_TOGGLE => {
            with_native(|n| {
                n.dispatch(&Action::Toggle);
                if n.state.borrow().mode == Mode::Strip {
                    n.take_focus();
                }
            });
            return LRESULT(0);
        }
        WM_WEB_LIVE => {
            with_native(|n| {
                n.web_live.set(wp.0 != 0);
                n.apply_visibility();
            });
            return LRESULT(0);
        }
        WM_USER_HIDDEN => {
            with_native(|n| {
                n.user_hidden.set(wp.0 != 0);
                n.apply_visibility();
            });
            return LRESULT(0);
        }
        WM_REPLY => {
            let queued = std::mem::take(&mut *REPLIES.lock().unwrap_or_else(|e| e.into_inner()));
            with_native(|n| queued.iter().for_each(|a| n.dispatch(a)));
            return LRESULT(0);
        }
        WM_A11Y => {
            with_native(|n| {
                for id in n.shared.take_clicks() {
                    let effect = n.context_click(&HitTarget::Action(id));
                    n.run(effect);
                }
            });
            return LRESULT(0);
        }
        WM_GETOBJECT => {
            let handled = with_native(|n| {
                let update =
                    a11y::tree_update(&n.shared.nodes(), n.scale, (n.offset.get(), 0), TITLE);
                n.adapter
                    .borrow_mut()
                    .handle_wm_getobject(wp, lp, &mut Initial(update))
                    .map(Into::into)
            })
            .flatten();
            if let Some(result) = handled {
                return result;
            }
        }
        _ => {}
    }
    // SAFETY: forwards the original arguments of this window procedure.
    unsafe { DefWindowProcW(hwnd, msg, wp, lp) }
}

pub fn start(core: Arc<Core>) -> Result<Arc<Handle>, String> {
    let late = Arc::new(Late::default());
    drop::init_ole().map_err(|e| e.to_string())?;
    let work = window::work_area().map_err(|e| e.to_string())?;
    let scale = window::system_scale();
    let env = geom::envelope(work, scale);
    let hwnd = window::create(env, Some(proc), TITLE).map_err(|e| e.to_string())?;
    TARGET.store(hwnd.0 as isize, Ordering::Relaxed);
    let dib = Dib::new(env.width(), env.height()).map_err(|e| e.to_string())?;
    let glass = take_glass()?;
    let facts = core.island_facts();
    let shared = a11y::Shared::default();
    let adapter = accesskit_windows::Adapter::new(
        hwnd,
        false,
        Actions {
            shared: shared.clone(),
        },
    );
    let slot = Arc::new(Mutex::new(None));
    let native = Rc::new(Native {
        hwnd,
        env,
        scale,
        core: core.clone(),
        host: late.clone(),
        glass: RefCell::new(glass),
        dib: RefCell::new(dib),
        touched: Cell::new(PxRect::default()),
        state: RefCell::new(IslandState::default()),
        facts: RefCell::new(facts),
        scene: RefCell::new(Rc::new(Scene::empty(scale))),
        canvas: RefCell::new(Canvas::default()),
        morph: RefCell::new(None),
        shape: Cell::new(ShellShape {
            width: 0.0,
            height: 0.0,
            radius: 0.0,
        }),
        clock_on: Cell::new(false),
        blink: Cell::new(false),
        blink_armed: Cell::new(false),
        last_rest: Cell::new(None),
        seen: RefCell::new(None),
        dragged: RefCell::new(Vec::new()),
        hot: RefCell::new(None),
        offset: Cell::new(0),
        armed: Cell::new(false),
        tracking: Cell::new(false),
        shown: Cell::new(false),
        last_armed: Cell::new(false),
        web_live: Cell::new(false),
        user_hidden: Cell::new(false),
        behind_fullscreen: Cell::new(false),
        busy: Cell::new(false),
        reentries: Cell::new(0),
        slot: slot.clone(),
        adapter: RefCell::new(adapter),
        shared,
        strip: RefCell::new(strip::Side::default()),
        scroll_pending: Cell::new(0.0),
        edit: RefCell::new(None),
        focus: RefCell::new(focus::Focus::default()),
        fetched: Arc::new(Mutex::new(None)),
    });
    NATIVE.with(|n| *n.borrow_mut() = Some(native.clone()));
    drop::register(hwnd, Box::new(Lands)).map_err(|e| e.to_string())?;
    appbar::register(hwnd, WM_BAR);
    native.arrive();
    native.sync_pick();
    native.rebuild();
    input::start(hwnd, WM_ARM);
    spawn_feed(core, slot, hwnd.0 as isize);
    Ok(Arc::new(Handle { late }))
}

fn reopen_network(core: Arc<Core>, allow_public: bool) {
    tauri::async_runtime::spawn(async move {
        if phone_share::server::open_lan(core.clone(), allow_public)
            .await
            .is_ok()
        {
            core.remember_lan_enabled();
        }
    });
}

fn spawn_feed(core: Arc<Core>, slot: Arc<Mutex<Option<IslandFacts>>>, hwnd: isize) {
    let (frames, ticks) = tokio::sync::mpsc::channel::<i64>(4);
    let mut wake = core.subscribe();
    let events = core.subscribe();
    let for_facts = core.clone();
    tauri::async_runtime::spawn(feed::run(events, ticks, move |_update| {
        *slot.lock().unwrap_or_else(|e| e.into_inner()) = Some(for_facts.island_facts());
        // SAFETY: posting to the island window by its handle value.
        unsafe {
            let _ = PostMessageW(Some(HWND(hwnd as *mut _)), WM_FACTS, WPARAM(0), LPARAM(0));
        }
    }));
    tauri::async_runtime::spawn(async move {
        loop {
            match wake.recv().await {
                Ok(_) | Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => {
                    tokio::time::sleep(Duration::from_millis(feed::MIN_FRAME_GAP_MS as u64)).await;
                    if frames.send(now_ms() as i64).await.is_err() {
                        return;
                    }
                }
                Err(tokio::sync::broadcast::error::RecvError::Closed) => return,
            }
        }
    });
}

fn deliver(core: &Core, send: Option<SendTarget>, paths: &[PathBuf]) {
    match send {
        Some(t) => {
            let out = core.send_paths(&t, paths);
            for id in out.items {
                core.make_thumb(id);
            }
        }
        None => core.set_notice("Drop onto a device or Keep on shelf"),
    }
}

impl OpenSurface for super::panel::WebHandle {
    fn open(&self, surface: WebSurface) {
        super::panel::WebHandle::open(self, surface);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use test_support::{temp_dir, test_core};

    #[test]
    fn a_file_dropped_on_the_shelf_reaches_the_core_as_a_real_send() {
        let core = test_core("deliver");
        let file = temp_dir("deliver-file").join("note.txt");
        std::fs::write(&file, b"hello").expect("write");
        assert!(core.history().is_empty());
        deliver(&core, Some(SendTarget::Shelf), std::slice::from_ref(&file));
        let history = core.history();
        assert_eq!(history.len(), 1);
    }

    #[test]
    fn a_drop_with_no_clear_target_says_where_to_drop() {
        let core = test_core("deliver-notice");
        deliver(&core, None, &[]);
        assert!(core.history().is_empty());
        assert_eq!(
            core.island_facts().notice.text,
            "Drop onto a device or Keep on shelf"
        );
    }
}
