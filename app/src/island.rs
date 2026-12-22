//! The Island: a transparent, frameless, always-on-top window that shows the
//! web page at /island. The page draws the capsule and its states; this file
//! owns the window: where it sits, which clicks pass through it, the global
//! hotkey and hiding it behind full-screen apps.
//!
//! Click-through: the page POSTs its visible shape to the server (loopback,
//! behind the PC guard). A thread, running only while the island is shown,
//! compares the cursor with that shape (every 30 ms near it, less often the
//! further away the pointer is) and toggles
//! set_ignore_cursor_events. The window has no Tauri IPC (no capability names
//! it), so a compromised page cannot call any native command.

mod exec;
mod life;
pub mod panel;

pub mod native;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, Thread};
use std::time::Duration;

use phone_share::core::Core;
use phone_share::island::{
    POLL_FAST, Rect, covers, drag_files_json, drag_zone, hides_for_fullscreen, hit,
    place_top_center, poll_delay, target_at,
};
use phone_share::menu::SendTarget;
use tauri::{
    AppHandle, DragDropEvent, Manager, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindow,
    WebviewWindowBuilder,
};

pub const LABEL: &str = "island";
pub const PANEL: &str = "panel";
/// The panel's largest box plus room for its shadow, in logical px.
pub(crate) const LOGICAL: (f64, f64) = (1360.0, 860.0);
const WATCH_EVERY: Duration = Duration::from_secs(1);
const REST_BEFORE_LOW_MEMORY: u32 = 20;
/// CSS px added around the shape so its edge is easy to reach.
const EDGE: f64 = 2.0;

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Route {
    InIsland,
    Host,
}

pub fn route(native: bool) -> Route {
    if native { Route::Host } else { Route::InIsland }
}

pub struct Island {
    core: Arc<Core>,
    /// The window handle as a number (0 off Windows), for the 30 ms hit test.
    hwnd: isize,
    user_hidden: AtomicBool,
    behind_fullscreen: AtomicBool,
    /// A file drag is over the window: it must take the pointer.
    dragging: AtomicBool,
    /// The page is showing the drop tray for this drag.
    tray_open: AtomicBool,
    files: std::sync::Mutex<String>,
    /// The drop target last reported to the page.
    hot: std::sync::Mutex<Option<String>>,
    hit_thread: std::sync::Mutex<Option<Thread>>,
    panel_thread: std::sync::Mutex<Option<Thread>>,
    memory_low: AtomicBool,
    web_live: AtomicBool,
}

impl Island {
    fn visible(&self) -> bool {
        !self.user_hidden.load(Ordering::Relaxed) && !self.behind_fullscreen.load(Ordering::Relaxed)
    }

    fn shown(&self) -> bool {
        self.visible() && !self.web_live.load(Ordering::Relaxed)
    }

    fn panel_shown(&self) -> bool {
        self.visible() && self.web_live.load(Ordering::Relaxed)
    }

    pub fn web_live(&self) -> bool {
        self.web_live.load(Ordering::Relaxed)
    }

    pub fn set_web_live(&self, app: &AppHandle, live: bool) {
        self.web_live.store(live, Ordering::Relaxed);
        self.apply(app);
    }

    fn window(app: &AppHandle) -> Option<WebviewWindow> {
        app.get_webview_window(LABEL)
    }

    /// Show or hide the window to match the two reasons it may be hidden.
    fn apply(&self, app: &AppHandle) {
        if let Some(p) = app.get_webview_window(PANEL)
            && self.web_live.load(Ordering::Relaxed)
        {
            if self.visible() {
                let _ = p.show();
                if let Some(t) = self.panel_thread.lock().ok().and_then(|g| g.clone()) {
                    t.unpark();
                }
            } else {
                let _ = p.hide();
            }
        }
        let Some(w) = Self::window(app) else { return };
        if self.shown() {
            place(app, &w);
            let _ = w.show();
            if let Some(t) = self.hit_thread.lock().ok().and_then(|g| g.clone()) {
                t.unpark();
            }
        } else {
            let _ = w.hide();
            self.set_memory_low(app, true);
        }
    }

    fn set_memory_low(&self, app: &AppHandle, low: bool) {
        if self.memory_low.swap(low, Ordering::Relaxed) == low {
            return;
        }
        if let Some(w) = Self::window(app) {
            set_memory_target(&w, low);
        }
    }

    pub fn set_user_hidden(&self, app: &AppHandle, hidden: bool) {
        self.user_hidden.store(hidden, Ordering::Relaxed);
        self.apply(app);
    }

    /// Run something in the page (a fixed call with plain-text arguments).
    fn page(&self, app: &AppHandle, kind: &str, arg: Option<&str>) {
        if let Some(w) = Self::window(app) {
            let arg = arg.map_or("null".to_string(), |a| format!("\"{a}\""));
            let _ = w.eval(format!(
                "window.__island && window.__island.drag(\"{kind}\", {arg})"
            ));
        }
    }

    fn page_json(&self, app: &AppHandle, kind: &str, json: &str) {
        if let Some(w) = Self::window(app) {
            let _ = w.eval(format!(
                "window.__island && window.__island.drag(\"{kind}\", {json})"
            ));
        }
    }

    /// Which drop target the pointer (physical px in the window) is over.
    fn target_under(&self, app: &AppHandle, pos: &PhysicalPosition<f64>) -> Option<String> {
        let w = Self::window(app)?;
        let scale = w.scale_factor().ok().filter(|s| *s > 0.0)?;
        let shape = self.core.island_shape();
        target_at((pos.x / scale, pos.y / scale), &shape.targets).map(str::to_string)
    }

    fn drag_over(&self, app: &AppHandle, pos: &PhysicalPosition<f64>) {
        let Some(w) = Self::window(app) else { return };
        let Some(scale) = w.scale_factor().ok().filter(|s| *s > 0.0) else {
            return;
        };
        let shape = self.core.island_shape();
        let width = w
            .inner_size()
            .map(|s| f64::from(s.width) / scale)
            .unwrap_or(0.0);
        let css = (pos.x / scale, pos.y / scale);
        // The tray follows the drag: open near the island, close when it leaves.
        let near = drag_zone(css, &shape, width);
        let open = self.tray_open.load(Ordering::Relaxed);
        if near && !open {
            self.tray_open.store(true, Ordering::Relaxed);
            let files = self.files.lock().unwrap_or_else(|e| e.into_inner()).clone();
            self.page_json(app, "enter", &files);
        } else if !near && open {
            self.tray_open.store(false, Ordering::Relaxed);
            self.set_hot(app, None);
            self.page(app, "leave", None);
        }
        let hot = if open {
            self.target_under(app, pos)
        } else {
            None
        };
        self.set_hot(app, hot.as_deref());
    }

    fn set_hot(&self, app: &AppHandle, id: Option<&str>) {
        let mut hot = self.hot.lock().unwrap_or_else(|e| e.into_inner());
        if hot.as_deref() != id {
            *hot = id.map(str::to_string);
            drop(hot);
            self.page(app, "over", id);
        }
    }

    fn drag_end(&self, app: &AppHandle) {
        self.dragging.store(false, Ordering::Relaxed);
        self.tray_open.store(false, Ordering::Relaxed);
        self.set_hot(app, None);
        self.page(app, "leave", None);
    }

    /// A file drag over the island window (Tauri's own drag and drop events).
    /// The page never sees the files: the drop is matched to a target here, by
    /// position, and the files go straight to the core.
    pub fn on_drag(&self, app: &AppHandle, event: &DragDropEvent) {
        match event {
            DragDropEvent::Enter { paths, position } => {
                *self.files.lock().unwrap_or_else(|e| e.into_inner()) = drag_files_json(paths);
                self.dragging.store(true, Ordering::Relaxed);
                self.drag_over(app, position);
            }
            DragDropEvent::Over { position } => self.drag_over(app, position),
            DragDropEvent::Drop { paths, position } => {
                let target = self.target_under(app, position);
                self.drag_end(app);
                let core = self.core.clone();
                let paths = paths.clone();
                match target.as_deref().and_then(SendTarget::parse) {
                    Some(t) => {
                        let _ =
                            thread::Builder::new()
                                .name("island-drop".into())
                                .spawn(move || {
                                    let out = core.send_paths(&t, &paths);
                                    for id in out.items {
                                        core.make_thumb(id);
                                    }
                                });
                    }
                    None => core.set_notice("Drop onto a device or Keep on shelf"),
                }
            }
            DragDropEvent::Leave => self.drag_end(app),
            _ => {}
        }
    }

    /// Open the panel's "Add a phone" view (the tray entry).
    pub fn add_phone(&self, app: &AppHandle) {
        if route(native::enabled()) == Route::Host {
            if let Some(web) = app.try_state::<Arc<panel::WebHandle>>() {
                web.open(phone_share::island::view::WebSurface::AddPhone);
            }
        } else if let Some(w) = Self::window(app) {
            let _ =
                w.eval("window.__island && window.__island.addPhone && window.__island.addPhone()");
        }
    }

    pub fn focus(&self, app: &AppHandle) {
        if let Some(w) = Self::window(app) {
            let _ = w.set_focus();
        }
    }

    /// Replay the tour (the tray entry).
    pub fn tour(&self, app: &AppHandle) {
        if route(native::enabled()) == Route::Host {
            if let Some(web) = app.try_state::<Arc<panel::WebHandle>>() {
                web.open(phone_share::island::view::WebSurface::Tour);
            }
        } else if let Some(w) = Self::window(app) {
            let _ = w.eval("window.__island && window.__island.tour && window.__island.tour()");
        }
    }

    /// Ctrl+Shift+Space. The page owns the state; Rust only tells it.
    pub fn toggle_strip(&self, app: &AppHandle) {
        if self.web_live() {
            if let Some(web) = app.try_state::<Arc<panel::WebHandle>>() {
                web.leave(phone_share::island::view::LeaveTo::Rest);
            }
            return;
        }
        if !self.shown() {
            return;
        }
        let Some(w) = Self::window(app) else { return };
        self.set_memory_low(app, false);
        // Keyboard focus is needed to open the strip (Esc, "/" search). When
        // it closes, leave focus where it is.
        if matches!(self.core.island_shape().mode.as_str(), "rest" | "peek" | "") {
            let _ = w.set_focus();
        }
        let _ = w.eval("window.__island && window.__island.toggle()");
    }
}

/// Put the window at the top centre of the work area of the monitor under the pointer.
pub(crate) fn place(app: &AppHandle, w: &WebviewWindow) {
    let Ok(cur) = app.cursor_position() else {
        return;
    };
    let Ok(Some(mon)) = app.monitor_from_point(cur.x, cur.y) else {
        return;
    };
    let wa = mon.work_area();
    let work = Rect::new(
        f64::from(wa.position.x),
        f64::from(wa.position.y),
        f64::from(wa.size.width),
        f64::from(wa.size.height),
    );
    let r = place_top_center(work, mon.scale_factor(), LOGICAL);
    let (pos, size) = (
        PhysicalPosition::new(r.x as i32, r.y as i32),
        PhysicalSize::new(r.w as u32, r.h as u32),
    );
    if w.outer_position().ok() == Some(pos) && w.outer_size().ok() == Some(size) {
        return;
    }
    // Moving across monitors can rescale the window, so set the size after.
    let _ = w.set_position(pos);
    let _ = w.set_size(size);
    let _ = w.set_position(pos);
}

/// An owned window gets no taskbar or dock button and no Alt+Tab entry.
/// Without an owner, tao gives every window WS_EX_APPWINDOW. One owner serves
/// the island and the panel host; it is created on the main thread, never
/// shown, and lives as long as the process.
#[cfg(windows)]
pub(crate) fn hidden_owner() -> Result<windows::Win32::Foundation::HWND, String> {
    use std::sync::OnceLock;
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{CreateWindowExW, WS_EX_TOOLWINDOW, WS_POPUP};
    use windows::core::w;

    static OWNER: OnceLock<isize> = OnceLock::new();
    if let Some(&h) = OWNER.get() {
        return Ok(HWND(h as _));
    }
    // SAFETY: creates a plain window of the system STATIC class on the main
    // thread, which owns every sharebhai window, and never shows it.
    let h = unsafe {
        CreateWindowExW(
            WS_EX_TOOLWINDOW,
            w!("STATIC"),
            w!("sharebhai island owner"),
            WS_POPUP,
            0,
            0,
            0,
            0,
            None,
            None,
            None,
            None,
        )
    }
    .map_err(|e| format!("Could not open the island: {e}"))?;
    Ok(HWND(*OWNER.get_or_init(|| h.0 as isize) as _))
}

/// Build the window and start its two small threads.
pub fn detached(core: Arc<Core>) -> Arc<Island> {
    Arc::new(Island {
        core,
        hwnd: 0,
        user_hidden: AtomicBool::new(false),
        behind_fullscreen: AtomicBool::new(false),
        dragging: AtomicBool::new(false),
        tray_open: AtomicBool::new(false),
        files: std::sync::Mutex::new("null".to_string()),
        hot: std::sync::Mutex::new(None),
        hit_thread: std::sync::Mutex::new(None),
        memory_low: AtomicBool::new(false),
        web_live: AtomicBool::new(false),
        panel_thread: std::sync::Mutex::new(None),
    })
}

pub fn create(app: &AppHandle, core: Arc<Core>) -> Result<Arc<Island>, String> {
    let url = tauri::Url::parse(&core.island_url()).map_err(|e| e.to_string())?;
    let builder = WebviewWindowBuilder::new(app, LABEL, WebviewUrl::External(url));
    #[cfg(windows)]
    let builder = builder.owner_raw(hidden_owner()?);
    let w = builder
        .title("sharebhai island")
        .inner_size(LOGICAL.0, LOGICAL.1)
        .transparent(true)
        .decorations(false)
        .shadow(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .resizable(false)
        .maximizable(false)
        .minimizable(false)
        .focused(false)
        .additional_browser_args(crate::BROWSER_ARGS)
        // Visible from the start: a window created hidden never gets its drop
        // target, and then no file drag can reach it.
        .visible(true)
        .build()
        .map_err(|e| format!("Could not open the island: {e}"))?;
    let _ = w.set_ignore_cursor_events(true);
    #[cfg(windows)]
    let hwnd = w.hwnd().map(|h| h.0 as isize).unwrap_or(0);
    #[cfg(not(windows))]
    let hwnd = 0;
    let island = Arc::new(Island {
        core,
        hwnd,
        user_hidden: AtomicBool::new(false),
        behind_fullscreen: AtomicBool::new(false),
        dragging: AtomicBool::new(false),
        tray_open: AtomicBool::new(false),
        files: std::sync::Mutex::new("null".to_string()),
        hot: std::sync::Mutex::new(None),
        hit_thread: std::sync::Mutex::new(None),
        memory_low: AtomicBool::new(false),
        web_live: AtomicBool::new(false),
        panel_thread: std::sync::Mutex::new(None),
    });
    spawn_hit_thread(app.clone(), island.clone(), HitTarget::Island, hwnd);
    spawn_watch_thread(app.clone(), island.clone());
    island.apply(app);
    Ok(island)
}

pub(crate) fn same_window(current: Option<isize>, mine: isize) -> bool {
    current == Some(mine)
}

#[cfg(windows)]
pub(crate) fn hwnd_of(w: &WebviewWindow) -> isize {
    w.hwnd().map(|h| h.0 as isize).unwrap_or(0)
}

#[cfg(not(windows))]
pub(crate) fn hwnd_of(_: &WebviewWindow) -> isize {
    0
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum HitTarget {
    Island,
    Panel,
}

impl HitTarget {
    fn label(self) -> &'static str {
        match self {
            HitTarget::Island => LABEL,
            HitTarget::Panel => PANEL,
        }
    }

    fn active(self, island: &Island) -> bool {
        match self {
            HitTarget::Island => island.shown(),
            HitTarget::Panel => island.panel_shown(),
        }
    }

    fn shape(self, island: &Island) -> phone_share::island::Shape {
        match self {
            HitTarget::Island => island.core.island_shape(),
            HitTarget::Panel => island.core.web_shape(),
        }
    }
}

pub(crate) fn spawn_hit_thread(
    app: AppHandle,
    island: Arc<Island>,
    target: HitTarget,
    hwnd: isize,
) {
    let handle = thread::Builder::new().name("island-hit".into()).spawn({
        let island = island.clone();
        move || {
            let mut ignoring = true;
            let mut was_hovered = false;
            let mut wait = POLL_FAST;
            loop {
                let current = app.get_webview_window(target.label()).map(|w| hwnd_of(&w));
                if !same_window(current, hwnd) {
                    break;
                }
                if !target.active(&island) {
                    // Asleep until the island is shown again: no polling while hidden.
                    ignoring = true;
                    was_hovered = false;
                    wait = POLL_FAST;
                    if target == HitTarget::Panel {
                        thread::park_timeout(Duration::from_secs(1));
                    } else {
                        thread::park();
                    }
                    continue;
                }
                thread::park_timeout(wait);
                let Some(p) = pointer_and_window(hwnd) else {
                    wait = POLL_FAST;
                    continue;
                };
                let shape = target.shape(&island);
                let hovered = shape.w > 0.0 && hit(p.cur, p.origin, p.scale, &shape, EDGE);
                // A file being dragged toward the island: the window must take
                // the pointer or the drag can never enter it. The button is
                // already down, so no click can be taken from another app.
                let css = (
                    (p.cur.0 - p.origin.0) / p.scale,
                    (p.cur.1 - p.origin.1) / p.scale,
                );
                let button = left_button_down() || test_arm();
                let armed = button && drag_zone(css, &shape, p.width / p.scale);
                let dragging = island.dragging.load(Ordering::Relaxed);
                let want_hit = hovered || armed || dragging;
                wait = poll_delay(
                    css,
                    &shape,
                    p.width / p.scale,
                    hovered || button || dragging,
                );
                if want_hit == ignoring {
                    ignoring = !want_hit;
                    let Some(w) = app.get_webview_window(target.label()) else {
                        continue;
                    };
                    let _ = w.set_ignore_cursor_events(ignoring);
                }
                // A click-through window gets no mouse events, so the page is
                // told when the pointer really arrives and leaves.
                if want_hit && target == HitTarget::Island {
                    island.set_memory_low(&app, false);
                }
                if hovered != was_hovered {
                    was_hovered = hovered;
                    // With the button held this is a drag, not a hover: do not open the strip.
                    if !(hovered && button)
                        && let Some(w) = app.get_webview_window(target.label())
                    {
                        let _ = w.eval(if hovered {
                            "window.__island && window.__island.enter()"
                        } else {
                            "window.__island && window.__island.leave()"
                        });
                    }
                }
            }
        }
    });
    if let Ok(h) = handle {
        let thread = h.thread().clone();
        let slot = match target {
            HitTarget::Island => {
                island.core.watch_island_shape(thread.clone());
                &island.hit_thread
            }
            HitTarget::Panel => {
                island.core.watch_web_shape(thread.clone());
                &island.panel_thread
            }
        };
        if let Ok(mut g) = slot.lock() {
            *g = Some(thread);
        }
    }
}

/// Once a second: follow the pointer's monitor while at rest, and hide behind
/// a full-screen app on the island's monitor.
fn spawn_watch_thread(app: AppHandle, island: Arc<Island>) {
    let _ = thread::Builder::new()
        .name("island-watch".into())
        .spawn(move || {
            let mut quiet = 0u32;
            loop {
                thread::sleep(WATCH_EVERY);
                let Some(w) = Island::window(&app) else {
                    continue;
                };
                let full = fullscreen_in_front(island.hwnd);
                if full != island.behind_fullscreen.swap(full, Ordering::Relaxed) {
                    island.apply(&app);
                }
                let at_rest = island.core.island_shape().mode == "rest";
                if island.shown() && at_rest && misplaced(island.hwnd) {
                    place(&app, &w);
                }
                quiet = if at_rest { quiet.saturating_add(1) } else { 0 };
                if quiet == 0 {
                    island.set_memory_low(&app, false);
                } else if quiet >= REST_BEFORE_LOW_MEMORY {
                    island.set_memory_low(&app, true);
                }
            }
        });
}

#[cfg(windows)]
fn fullscreen_in_front(hwnd: isize) -> bool {
    use windows::Win32::Foundation::RECT;
    use windows::Win32::Graphics::Gdi::{
        GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITOR_DEFAULTTONULL, MONITORINFO,
        MonitorFromWindow,
    };
    use windows::Win32::UI::Shell::SHQueryUserNotificationState;
    use windows::Win32::UI::WindowsAndMessaging::{
        GetClassNameW, GetForegroundWindow, GetWindowRect, IsWindowVisible,
    };

    use windows::Win32::Foundation::HWND;
    if hwnd == 0 {
        return false;
    }
    let mine = HWND(hwnd as *mut _);
    // SAFETY: plain Win32 queries on handles we just got from the system.
    unsafe {
        let fg = GetForegroundWindow();
        if fg.0.is_null() || fg == mine || !IsWindowVisible(fg).as_bool() {
            return false;
        }
        // The desktop itself fills the monitor; it is not a full-screen app.
        let mut class = [0u16; 64];
        let n = GetClassNameW(fg, &mut class).max(0) as usize;
        let class = String::from_utf16_lossy(&class[..n]);
        if matches!(class.as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd") {
            return false;
        }
        let mon = MonitorFromWindow(fg, MONITOR_DEFAULTTONULL);
        if mon.is_invalid() || mon != MonitorFromWindow(mine, MONITOR_DEFAULTTONEAREST) {
            return false;
        }
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        let mut rc = RECT::default();
        if !GetMonitorInfoW(mon, &mut info).as_bool() || GetWindowRect(fg, &mut rc).is_err() {
            return false;
        }
        let m = info.rcMonitor;
        let state = SHQueryUserNotificationState()
            .map(|s| s.0)
            .unwrap_or_default();
        let covering = covers(
            Rect::new(
                f64::from(rc.left),
                f64::from(rc.top),
                f64::from(rc.right - rc.left),
                f64::from(rc.bottom - rc.top),
            ),
            Rect::new(
                f64::from(m.left),
                f64::from(m.top),
                f64::from(m.right - m.left),
                f64::from(m.bottom - m.top),
            ),
        );
        hides_for_fullscreen(state, covering)
    }
}

#[cfg(not(windows))]
fn fullscreen_in_front(_: isize) -> bool {
    false
}

#[cfg(windows)]
fn misplaced(hwnd: isize) -> bool {
    use windows::Win32::Foundation::{HWND, POINT, RECT};
    use windows::Win32::Graphics::Gdi::{
        GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint,
    };
    use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
    use windows::Win32::UI::WindowsAndMessaging::{GetCursorPos, GetWindowRect};

    if hwnd == 0 {
        return false;
    }
    // SAFETY: plain Win32 reads on our own window and the monitor under the pointer.
    unsafe {
        let mut cur = POINT::default();
        if GetCursorPos(&mut cur).is_err() {
            return false;
        }
        let mon = MonitorFromPoint(cur, MONITOR_DEFAULTTONEAREST);
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        let (mut dx, mut dy) = (0u32, 0u32);
        let mut rc = RECT::default();
        if !GetMonitorInfoW(mon, &mut info).as_bool()
            || GetDpiForMonitor(mon, MDT_EFFECTIVE_DPI, &mut dx, &mut dy).is_err()
            || GetWindowRect(HWND(hwnd as *mut _), &mut rc).is_err()
        {
            return false;
        }
        let wa = info.rcWork;
        let want = place_top_center(
            Rect::new(
                f64::from(wa.left),
                f64::from(wa.top),
                f64::from(wa.right - wa.left),
                f64::from(wa.bottom - wa.top),
            ),
            f64::from(dx) / 96.0,
            LOGICAL,
        );
        (want.x as i32, want.y as i32, want.w as i32, want.h as i32)
            != (rc.left, rc.top, rc.right - rc.left, rc.bottom - rc.top)
    }
}

#[cfg(not(windows))]
fn misplaced(_: isize) -> bool {
    false
}

#[cfg(windows)]
pub(crate) fn set_memory_target(w: &WebviewWindow, low: bool) {
    use webview2_com::Microsoft::Web::WebView2::Win32::{
        COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL,
        ICoreWebView2_19,
    };
    use windows::core::Interface;
    let level = if low {
        COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW
    } else {
        COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL
    };
    let _ = w.with_webview(move |wv| {
        // SAFETY: COM calls on the live controller, on the UI thread Tauri runs this closure on.
        unsafe {
            if let Ok(core) = wv.controller().CoreWebView2()
                && let Ok(c19) = core.cast::<ICoreWebView2_19>()
            {
                let _ = c19.SetMemoryUsageTargetLevel(level);
            }
        }
    });
}

#[cfg(not(windows))]
pub(crate) fn set_memory_target(_: &WebviewWindow, _: bool) {}

/// Pointer and window origin (both physical px), the window's scale and its
/// client width (physical px).
struct Pointer {
    cur: (f64, f64),
    origin: (f64, f64),
    scale: f64,
    width: f64,
}

/// The pointer and the window's client origin on screen (physical px), and
/// the window's scale. On Windows these are direct Win32 reads: this runs every
/// 30 ms, and going through the Tauri window API would hop to the UI thread
/// each time.
#[cfg(windows)]
fn pointer_and_window(hwnd: isize) -> Option<Pointer> {
    use windows::Win32::Foundation::{HWND, POINT, RECT};
    use windows::Win32::Graphics::Gdi::ClientToScreen;
    use windows::Win32::UI::HiDpi::GetDpiForWindow;
    use windows::Win32::UI::WindowsAndMessaging::{GetClientRect, GetCursorPos};

    let hwnd = HWND(hwnd as *mut _);
    let mut cur = POINT::default();
    let mut origin = POINT::default();
    // SAFETY: plain Win32 reads on our own window handle.
    unsafe {
        GetCursorPos(&mut cur).ok()?;
        if !ClientToScreen(hwnd, &mut origin).as_bool() {
            return None;
        }
        let mut client = RECT::default();
        GetClientRect(hwnd, &mut client).ok()?;
        let dpi = GetDpiForWindow(hwnd);
        (dpi != 0).then(|| Pointer {
            cur: (f64::from(cur.x), f64::from(cur.y)),
            origin: (f64::from(origin.x), f64::from(origin.y)),
            scale: f64::from(dpi) / 96.0,
            width: f64::from(client.right - client.left),
        })
    }
}

/// Debug builds only: pretend the button is held, so a drag made without
/// pressing a real button (a scripted OLE drag) can be tried against the window.
fn test_arm() -> bool {
    cfg!(debug_assertions) && std::env::var_os("SHAREBHAI_TEST_ARM_DRAG").is_some()
}

/// Is the left mouse button held right now (anywhere on screen)?
#[cfg(windows)]
fn left_button_down() -> bool {
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON};
    // SAFETY: a plain key-state read. The high bit means "down".
    unsafe { GetAsyncKeyState(i32::from(VK_LBUTTON.0)) < 0 }
}

#[cfg(not(windows))]
fn left_button_down() -> bool {
    false
}

#[cfg(not(windows))]
fn pointer_and_window(_: isize) -> Option<Pointer> {
    None
}

#[cfg(test)]
mod owner_tests {
    use super::same_window;

    #[test]
    fn a_hit_thread_serves_only_the_window_it_was_started_for() {
        assert!(same_window(Some(7), 7));
        assert!(!same_window(Some(8), 7));
        assert!(!same_window(None, 7));
    }
}

#[cfg(test)]
mod route_tests {
    use super::{Route, route};

    #[test]
    fn with_the_native_switch_off_every_surface_opens_inside_the_island() {
        assert_eq!(route(false), Route::InIsland);
    }

    #[test]
    fn with_the_native_switch_on_surfaces_open_through_the_host() {
        assert_eq!(route(true), Route::Host);
    }
}
