use std::path::PathBuf;
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

use phone_share::core::Core;
use phone_share::island::view::{LeaveTo, WebSurface};
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

use super::exec::{Executor, Host, Msg, event_of, timer_event};
use super::life::{Event, NativeShow, Timer};
use super::{
    HitTarget, Island, LOGICAL, PANEL, hwnd_of, place, set_memory_target, spawn_hit_thread,
};

pub struct WebHandle {
    tx: mpsc::Sender<Msg>,
    t0: Instant,
}

impl WebHandle {
    fn send(&self, event: Event) {
        let _ = self.tx.send(Msg {
            event,
            now: stamp(self.t0),
        });
    }

    pub fn open(&self, surface: WebSurface) {
        self.send(Event::Open(surface));
    }

    pub fn leave(&self, to: LeaveTo) {
        self.send(Event::Leave(to));
    }

    pub fn quit(&self) {
        self.send(Event::Quit);
    }
}

fn stamp(t0: Instant) -> u64 {
    t0.elapsed().as_millis() as u64
}

pub fn start(
    app: &AppHandle,
    core: Arc<Core>,
    island: Arc<Island>,
    rt: tokio::runtime::Handle,
    t0: Instant,
    face: Option<Arc<super::native::Handle>>,
) -> Arc<WebHandle> {
    let (tx, rx) = mpsc::channel();
    let handle = Arc::new(WebHandle { tx: tx.clone(), t0 });
    let sink = handle.clone();
    core.set_web_sink(Box::new(move |e| sink.send(event_of(e))));
    let host = TauriHost {
        app: app.clone(),
        core,
        island,
        rt,
        tx,
        t0,
        current: WebSurface::Panel,
        asked: None,
        face,
    };
    let _ = std::thread::Builder::new()
        .name("island-web".into())
        .spawn(move || Executor::new(host).run(rx));
    handle
}

pub fn data_folder(identifier: &str) -> PathBuf {
    host_folder(std::env::var_os("LOCALAPPDATA"), identifier)
}

fn host_folder(local: Option<std::ffi::OsString>, identifier: &str) -> PathBuf {
    let base = local.map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    base.join(identifier).join("WebHost")
}

pub fn surface_url(base: &str, surface: WebSurface) -> String {
    match surface {
        WebSurface::Panel => format!("{base}?surface=panel"),
        WebSurface::AddPhone => format!("{base}?surface=addphone"),
        WebSurface::Setup => format!("{base}?surface=setup"),
        WebSurface::Tour => format!("{base}?surface=tour"),
        WebSurface::Look { item_id } => format!("{base}?surface=look&item={item_id}"),
    }
}

fn surface_json(surface: WebSurface) -> String {
    match surface {
        WebSurface::Panel => r#"{"kind":"panel"}"#.to_string(),
        WebSurface::AddPhone => r#"{"kind":"addPhone"}"#.to_string(),
        WebSurface::Setup => r#"{"kind":"setup"}"#.to_string(),
        WebSurface::Tour => r#"{"kind":"tour"}"#.to_string(),
        WebSurface::Look { item_id } => format!(r#"{{"kind":"look","itemId":{item_id}}}"#),
    }
}

struct TauriHost {
    app: AppHandle,
    core: Arc<Core>,
    island: Arc<Island>,
    rt: tokio::runtime::Handle,
    tx: mpsc::Sender<Msg>,
    t0: Instant,
    current: WebSurface,
    asked: Option<Instant>,
    face: Option<Arc<super::native::Handle>>,
}

impl TauriHost {
    fn post(&self, event: Event) {
        let _ = self.tx.send(Msg {
            event,
            now: stamp(self.t0),
        });
    }

    fn panel(&self) -> Option<WebviewWindow> {
        self.app.get_webview_window(PANEL)
    }

    fn open_in_page(&self) {
        if let Some(w) = self.panel() {
            let _ = w.eval(format!(
                "window.__island && window.__island.open && window.__island.open({})",
                surface_json(self.current)
            ));
        }
    }
}

impl Host for TauriHost {
    fn create(&mut self, surface: WebSurface) {
        self.current = surface;
        self.asked = Some(Instant::now());
        let url = surface_url(&self.core.island_url(), surface);
        let identifier = self.app.config().identifier.clone();
        let (app, island, tx, t0) = (
            self.app.clone(),
            self.island.clone(),
            self.tx.clone(),
            self.t0,
        );
        let posted = self.app.run_on_main_thread({
            let tx = tx.clone();
            move || match build(&app, &url, data_folder(&identifier)) {
                Ok(w) => {
                    watch_exit(&w, tx.clone(), t0);
                    let hwnd = hwnd_of(&w);
                    spawn_hit_thread(app.clone(), island, HitTarget::Panel, hwnd);
                }
                Err(e) => {
                    tracing::error!("the panel window did not open: {e}");
                    let _ = tx.send(Msg {
                        event: Event::CreateFailed,
                        now: stamp(t0),
                    });
                }
            }
        });
        if posted.is_err() {
            self.post(Event::CreateFailed);
        }
    }

    fn navigate(&mut self, surface: WebSurface) {
        self.current = surface;
        self.open_in_page();
    }

    fn show(&mut self) {
        if let Some(asked) = self.asked.take() {
            tracing::info!(
                "the panel was shown {} ms after it was asked for",
                asked.elapsed().as_millis()
            );
        }
        if let Some(w) = self.panel() {
            place(&self.app, &w);
            let _ = w.show();
            let _ = w.set_focus();
        }
    }

    fn hide(&mut self) {
        if let Some(w) = self.panel() {
            let _ = w.hide();
        }
    }

    fn confirm_hidden(&mut self) {
        let Some(w) = self.panel() else { return };
        for _ in 0..100 {
            if !w.is_visible().unwrap_or(false) {
                return;
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        tracing::warn!("the panel was still visible 200 ms after it was hidden");
    }

    fn suspend(&mut self) {
        if let Some(w) = self.panel() {
            set_memory_target(&w, true);
            suspend_page(&w);
        }
    }

    fn resume(&mut self) {
        self.asked = Some(Instant::now());
        if let Some(w) = self.panel() {
            resume_page(&w);
            set_memory_target(&w, false);
        }
        self.open_in_page();
    }

    fn close(&mut self) {
        if let Some(w) = self.panel() {
            let _ = w.destroy();
        }
    }

    fn release_env(&mut self) {
        let _ = self.app.run_on_main_thread(drop_kept_env);
        tracing::info!("the panel's browser process group has exited");
    }

    fn native(&mut self, show: NativeShow) {
        if let Some(face) = &self.face {
            face.show(show);
        }
        match show {
            NativeShow::Opening(_) => {}
            NativeShow::Failed(_) => {
                self.core.set_notice("The panel did not open");
                self.island.set_web_live(&self.app, false);
            }
            NativeShow::To(to) => {
                self.island.set_web_live(&self.app, false);
                if let Some(w) = self.app.get_webview_window(super::LABEL) {
                    let word = match to {
                        LeaveTo::Strip => "strip",
                        LeaveTo::Rest => "rest",
                    };
                    let _ = w.eval(format!(
                        "window.__island && window.__island.back && window.__island.back(\"{word}\")"
                    ));
                }
            }
            NativeShow::Hidden => self.island.set_web_live(&self.app, true),
        }
    }

    fn arm(&mut self, timer: Timer, after_ms: u64) {
        let (tx, t0) = (self.tx.clone(), self.t0);
        self.rt.spawn(async move {
            tokio::time::sleep(Duration::from_millis(after_ms)).await;
            let _ = tx.send(Msg {
                event: timer_event(timer),
                now: stamp(t0),
            });
        });
    }

    fn warn_exit_timeout(&mut self) {
        tracing::warn!("the panel's browser process group did not exit in time");
    }
}

fn build(app: &AppHandle, url: &str, data: PathBuf) -> Result<WebviewWindow, String> {
    let url = tauri::Url::parse(url).map_err(|e| e.to_string())?;
    let builder = WebviewWindowBuilder::new(app, PANEL, WebviewUrl::External(url));
    #[cfg(windows)]
    let builder = builder.owner_raw(crate::island::hidden_owner()?);
    let w = builder
        .title("sharebhai")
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
        .data_directory(data)
        .visible(true)
        .build()
        .map_err(|e| format!("{e}"))?;
    let _ = w.set_ignore_cursor_events(true);
    place(app, &w);
    Ok(w)
}

#[cfg(windows)]
thread_local! {
    static KEPT_ENV: std::cell::RefCell<Option<webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Environment5>> =
        const { std::cell::RefCell::new(None) };
}

#[cfg(windows)]
fn drop_kept_env() {
    KEPT_ENV.with(|k| *k.borrow_mut() = None);
}

#[cfg(not(windows))]
fn drop_kept_env() {}

#[cfg(windows)]
fn watch_exit(w: &WebviewWindow, tx: mpsc::Sender<Msg>, t0: Instant) {
    use webview2_com::BrowserProcessExitedEventHandler;
    use webview2_com::Microsoft::Web::WebView2::Win32::{
        ICoreWebView2_2, ICoreWebView2Environment5,
    };
    use windows::core::Interface;
    let _ = w.with_webview(move |wv| {
        // SAFETY: COM calls on the live controller, on the UI thread Tauri runs this closure on.
        let registered = unsafe {
            (|| -> windows::core::Result<()> {
                let env = wv
                    .controller()
                    .CoreWebView2()?
                    .cast::<ICoreWebView2_2>()?
                    .Environment()?
                    .cast::<ICoreWebView2Environment5>()?;
                let handler = BrowserProcessExitedEventHandler::create(Box::new(move |_, _| {
                    let _ = tx.send(Msg {
                        event: Event::BrowserProcessExited,
                        now: stamp(t0),
                    });
                    Ok(())
                }));
                let mut token = 0i64;
                env.add_BrowserProcessExited(&handler, &mut token)?;
                KEPT_ENV.with(|k| *k.borrow_mut() = Some(env));
                Ok(())
            })()
        };
        if let Err(e) = registered {
            tracing::warn!("could not watch the panel's browser process: {e}");
        }
    });
}

#[cfg(not(windows))]
fn watch_exit(_: &WebviewWindow, _: mpsc::Sender<Msg>, _: Instant) {}

#[cfg(windows)]
fn suspend_page(w: &WebviewWindow) {
    use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2_3;
    use webview2_com::TrySuspendCompletedHandler;
    use windows::core::Interface;
    let _ = w.with_webview(|wv| {
        // SAFETY: COM calls on the live controller, on the UI thread Tauri runs this closure on.
        unsafe {
            let _ = wv.controller().SetIsVisible(false);
            if let Ok(core) = wv.controller().CoreWebView2()
                && let Ok(c3) = core.cast::<ICoreWebView2_3>()
            {
                let done = TrySuspendCompletedHandler::create(Box::new(|_, _| Ok(())));
                let _ = c3.TrySuspend(&done);
            }
        }
    });
}

#[cfg(not(windows))]
fn suspend_page(_: &WebviewWindow) {}

#[cfg(windows)]
fn resume_page(w: &WebviewWindow) {
    use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2_3;
    use windows::core::Interface;
    let _ = w.with_webview(|wv| {
        // SAFETY: COM calls on the live controller, on the UI thread Tauri runs this closure on.
        unsafe {
            if let Ok(core) = wv.controller().CoreWebView2()
                && let Ok(c3) = core.cast::<ICoreWebView2_3>()
            {
                let _ = c3.Resume();
            }
            let _ = wv.controller().SetIsVisible(true);
        }
    });
}

#[cfg(not(windows))]
fn resume_page(_: &WebviewWindow) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_surface_has_its_own_address() {
        let base = "http://127.0.0.1:8787/island";
        assert_eq!(
            surface_url(base, WebSurface::Panel),
            format!("{base}?surface=panel")
        );
        assert_eq!(
            surface_url(base, WebSurface::AddPhone),
            format!("{base}?surface=addphone")
        );
        assert_eq!(
            surface_url(base, WebSurface::Setup),
            format!("{base}?surface=setup")
        );
        assert_eq!(
            surface_url(base, WebSurface::Tour),
            format!("{base}?surface=tour")
        );
        assert_eq!(
            surface_url(base, WebSurface::Look { item_id: 12 }),
            format!("{base}?surface=look&item=12")
        );
    }

    #[test]
    fn the_surface_json_matches_what_the_page_expects() {
        assert_eq!(surface_json(WebSurface::AddPhone), r#"{"kind":"addPhone"}"#);
        assert_eq!(
            surface_json(WebSurface::Look { item_id: 5 }),
            r#"{"kind":"look","itemId":5}"#
        );
    }

    #[test]
    fn the_host_folder_is_named_for_the_long_term() {
        let local = Some(std::ffi::OsString::from("C:\\Users\\x\\AppData\\Local"));
        let dir = host_folder(local, "dev.sharebhai.app");
        assert!(dir.ends_with("dev.sharebhai.app/WebHost"));
        assert!(host_folder(None, "dev.sharebhai.app").ends_with("WebHost"));
    }
}
