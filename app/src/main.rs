//! sharebhai: the desktop shell. Runs the phone-share server in this process
//! and shows the island (a capsule at the top of the screen), with a tray icon.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod island;
mod sendhub;
mod start_error;
mod tray_art;

use std::sync::Arc;

use phone_share::core::Config;
use phone_share::menu::{self, Cli};
use phone_share::{clipboard, net, server};
use start_error::StartError;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, RunEvent, Url, WebviewUrl, WebviewWindowBuilder, WindowEvent};
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};
use tokio::task::AbortHandle;

const ERROR: &str = "error";

/// Bring the island back if it was hidden.
fn show_island(app: &AppHandle) {
    if let Some(i) = app.try_state::<Arc<island::Island>>() {
        i.set_user_hidden(app, false);
    }
}

/// A small window that says what failed. Closing it ends the app.
fn show_error(app: &AppHandle, error: &StartError) {
    error.remember();
    let built = Url::parse(&format!("{}://localhost/", start_error::PROTOCOL))
        .ok()
        .and_then(|u| {
            WebviewWindowBuilder::new(app, ERROR, WebviewUrl::CustomProtocol(u))
                .title(start_error::TITLE)
                .inner_size(520.0, 260.0)
                .resizable(false)
                .build()
                .ok()
        });
    if built.is_none() {
        eprintln!("sharebhai could not start: {}", error.lines().0);
        app.exit(1);
    }
}

/// The first port to try. SHAREBHAI_PORT_BASE moves the range, so a test copy
/// can never sit beside (and, on loopback, shadow) a real one on 8787.
fn first_port() -> u16 {
    std::env::var("SHAREBHAI_PORT_BASE")
        .ok()
        .and_then(|v| v.trim().parse::<u16>().ok())
        .filter(|p| *p >= 1024 && *p <= 65_000)
        .unwrap_or(8787)
}

fn start(
    app: &AppHandle,
    rt: &tokio::runtime::Runtime,
    verb: &'static str,
) -> Result<(AbortHandle, Arc<island::Island>), StartError> {
    // Start on this PC only. The LAN address opens later, after the person has
    // been told what Windows will ask (first run), or at once on later runs.
    let (first, last) = (first_port(), first_port() + 13);
    let listener = rt
        .block_on(net::bind_loopback(first..=last))
        .map_err(|e| StartError::from_bind(&e, first, last))?;
    let port = listener.local_addr().map(|a| a.port()).unwrap_or(0);
    let (core, https) = rt.block_on(server::make_core_on(
        Config::default(),
        port,
        net::detect_lan_ip(),
        std::net::IpAddr::V4(std::net::Ipv4Addr::LOCALHOST),
    ));
    app.manage(core.clone());
    if core.settings().lan_enabled {
        let c = core.clone();
        rt.spawn(async move {
            if let Err(e) = server::open_lan(c, false).await {
                tracing::warn!("the network address did not open: {e}");
            }
        });
    }
    clipboard::start_watcher(core.clone());
    let island_core = core.clone();
    app.manage(sendhub::Dispatch::start(core.clone()));
    rt.spawn(sendhub::registry_sync(core.clone(), verb));
    let task = rt.spawn(async move {
        if let Err(e) = server::serve_all(listener, https, core).await {
            tracing::error!("server stopped: {e}");
        }
    });
    let island = island::create(app, island_core).map_err(StartError::Other)?;
    Ok((task.abort_handle(), island))
}

fn add_tray(app: &AppHandle, server: AbortHandle) -> tauri::Result<()> {
    let add = MenuItem::with_id(app, "addphone", "Add a phone", true, None::<&str>)?;
    let tour = MenuItem::with_id(app, "tour", "Show the tour", true, None::<&str>)?;
    let show = MenuItem::with_id(app, "island-show", "Show island", true, None::<&str>)?;
    let hide = MenuItem::with_id(app, "island-hide", "Hide island", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&add, &tour, &show, &hide, &quit])?;
    let mut tray = TrayIconBuilder::new()
        .tooltip("sharebhai")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(move |app, event| match event.id.as_ref() {
            "addphone" => {
                show_island(app);
                if let Some(i) = app.try_state::<Arc<island::Island>>() {
                    i.add_phone(app);
                }
            }
            "tour" => {
                show_island(app);
                if let Some(i) = app.try_state::<Arc<island::Island>>() {
                    i.tour(app);
                }
            }
            "island-show" | "island-hide" => {
                if let Some(i) = app.try_state::<Arc<island::Island>>() {
                    i.set_user_hidden(app, event.id.as_ref() == "island-hide");
                }
            }
            "quit" => {
                server.abort();
                app.exit(0);
            }
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_island(tray.app_handle());
            }
        });
    match tray_art::for_this_pc() {
        Ok(icon) => tray = tray.icon(icon),
        Err(e) => tracing::error!("tray icon: {e}"),
    }
    tray.build(app)?;
    Ok(())
}

/// Ctrl+Shift+Space toggles the strip. If another program owns the keys, the
/// island still works with the pointer.
fn register_hotkey(app: &AppHandle) {
    let key = Shortcut::new(Some(Modifiers::CONTROL | Modifiers::SHIFT), Code::Space);
    if let Err(e) = app.global_shortcut().register(key) {
        tracing::warn!("Ctrl+Shift+Space is taken, the island hotkey is off: {e}");
    }
}

fn allow_any_foreground() {
    use windows::Win32::UI::WindowsAndMessaging::{ASFW_ANY, AllowSetForegroundWindow};
    // SAFETY: a plain call with a constant.
    let _ = unsafe { AllowSetForegroundWindow(ASFW_ANY) };
}

fn main() {
    if let Some(code) = phone_share::elevate::from_command_line() {
        std::process::exit(code);
    }
    tracing_subscriber::fmt().init();
    // Lives for the whole process; Quit ends the process, which stops the server.
    let rt: &'static tokio::runtime::Runtime = Box::leak(Box::new(
        tokio::runtime::Runtime::new().expect("tokio runtime"),
    ));

    let context = tauri::generate_context!();
    let verb = sendhub::verb_for(&context.config().identifier);
    let args: Vec<String> = std::env::args().skip(1).collect();
    // `--unregister-menu` removes the right-click entry and does nothing else.
    if matches!(menu::parse_args(args.clone()), Ok(Cli::UnregisterMenu)) {
        match menu::remove_menu(verb).and_then(|()| menu::remove_sendto(verb)) {
            Ok(()) => println!("The Explorer menu entry and the Send to shortcut were removed."),
            Err(e) => {
                eprintln!("{e}");
                std::process::exit(1);
            }
        }
        return;
    }

    if matches!(menu::parse_args(args), Ok(Cli::Pick(_))) {
        allow_any_foreground();
    }

    let app = tauri::Builder::default()
        .register_uri_scheme_protocol(start_error::PROTOCOL, start_error::respond)
        .plugin(tauri_plugin_single_instance::init(|app, args, _cwd| {
            // A right-click send is not a request to show anything. A plain
            // second launch just brings the island back.
            if !sendhub::handle_args(app, args) {
                show_island(app);
            }
        }))
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, _shortcut, event| {
                    if event.state() == ShortcutState::Pressed
                        && let Some(i) = app.try_state::<Arc<island::Island>>()
                    {
                        i.toggle_strip(app);
                    }
                })
                .build(),
        )
        .on_window_event(|window, event| {
            if window.label() == island::LABEL
                && let WindowEvent::DragDrop(drag) = event
                && let Some(i) = window.app_handle().try_state::<Arc<island::Island>>()
            {
                i.on_drag(window.app_handle(), drag);
            }
        })
        .setup(|app| {
            let handle = app.handle();
            match start(handle, rt, verb) {
                Ok((server, island)) => {
                    app.manage(island);
                    register_hotkey(handle);
                    add_tray(handle, server)?;
                    // Launched by Explorer's menu: the file to send came on our command line.
                    sendhub::handle_args(handle, std::env::args().skip(1).collect());
                }
                Err(error) => show_error(handle, &error),
            }
            Ok(())
        })
        .build(context)
        .expect("could not build the app");

    app.run(|app, event| {
        // Closing a window must not end the app while the island lives; only Quit does.
        if let RunEvent::ExitRequested { api, code, .. } = event
            && code.is_none()
            && app.get_webview_window(island::LABEL).is_some()
        {
            api.prevent_exit();
        }
    });
}
