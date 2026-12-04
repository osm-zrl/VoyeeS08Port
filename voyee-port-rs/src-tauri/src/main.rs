#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod bridge;
mod map;
mod settings;

use bridge::{Shared, Snapshot};
use serde::Serialize;
use settings::Settings;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::time::Duration;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, State, WindowEvent};

type AppState = Arc<Shared>;

#[derive(Serialize)]
struct SnapshotOut {
    #[serde(flatten)]
    snap: Snapshot,
    buttons: Vec<&'static str>,
    service_on: bool,
}

#[tauri::command]
fn snapshot(state: State<AppState>) -> SnapshotOut {
    let snap = state.snap.lock().unwrap().clone();
    SnapshotOut {
        buttons: map::names(snap.buttons_mask),
        snap,
        service_on: state.service_on.load(Ordering::Relaxed),
    }
}

#[tauri::command]
fn get_settings(state: State<AppState>) -> Settings {
    state.settings.read().unwrap().clone()
}

#[tauri::command]
fn set_settings(state: State<AppState>, mut settings: Settings) -> Result<Settings, String> {
    settings.sanitize();
    let autostart_changed = state.settings.read().unwrap().start_with_windows != settings.start_with_windows;
    if autostart_changed {
        settings::apply_autostart(settings.start_with_windows)?;
    }
    settings.save();
    *state.settings.write().unwrap() = settings.clone();
    Ok(settings)
}

#[tauri::command]
fn set_service(app: AppHandle, state: State<AppState>, on: bool) -> bool {
    state.service_on.store(on, Ordering::Relaxed);
    refresh_tray(&app);
    on
}

#[derive(Serialize)]
struct AppInfo {
    version: String,
    exe: String,
    settings_path: String,
}

#[tauri::command]
fn app_info(app: AppHandle) -> AppInfo {
    AppInfo {
        version: app.package_info().version.to_string(),
        exe: std::env::current_exe().map(|p| p.display().to_string()).unwrap_or_default(),
        settings_path: std::env::var("APPDATA").map(|a| format!("{a}\\VoyeePort\\settings.json")).unwrap_or_default(),
    }
}

#[tauri::command]
fn layout_json() -> &'static str {
    map::MAP_JSON
}

#[tauri::command]
fn open_joy_cpl() -> Result<(), String> {
    std::process::Command::new("control").arg("joy.cpl").spawn().map(|_| ()).map_err(|e| e.to_string())
}

#[tauri::command]
fn open_github() -> Result<(), String> {
    std::process::Command::new("explorer").arg("https://github.com/osm-zrl/VoyeeS08Port").spawn().map(|_| ()).map_err(|e| e.to_string())
}

#[tauri::command]
fn window_minimize(app: AppHandle, state: State<AppState>) {
    let to_tray = state.settings.read().unwrap().minimize_to_tray;
    if let Some(w) = app.get_webview_window("main") {
        if to_tray {
            let _ = w.hide();
        } else {
            let _ = w.minimize();
        }
    }
}

#[tauri::command]
fn window_close(app: AppHandle, state: State<AppState>) {
    if state.settings.read().unwrap().close_to_tray {
        if let Some(w) = app.get_webview_window("main") {
            let _ = w.hide();
        }
    } else {
        quit(&app);
    }
}

#[tauri::command]
fn quit_app(app: AppHandle) {
    quit(&app);
}

fn quit(app: &AppHandle) {
    if let Some(s) = app.try_state::<AppState>() {
        s.quit.store(true, Ordering::Relaxed);
    }
    // give the bridge a moment to unplug the virtual pad cleanly
    std::thread::sleep(Duration::from_millis(350));
    app.exit(0);
}

fn show_main(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

struct TrayItems {
    service: MenuItem<tauri::Wry>,
}

fn tray_tooltip(s: &Snapshot, service_on: bool) -> String {
    if !service_on {
        return "Voyee Port: service stopped".into();
    }
    if !s.connected {
        return "Voyee Port: waiting for controller".into();
    }
    match s.battery_pct {
        Some(p) => format!("Voyee Port: connected · battery ~{p}%{}", if s.charging { " (charging)" } else { "" }),
        None => "Voyee Port: connected".into(),
    }
}

fn refresh_tray(app: &AppHandle) {
    let Some(state) = app.try_state::<AppState>() else { return };
    let on = state.service_on.load(Ordering::Relaxed);
    let snap = state.snap.lock().unwrap().clone();
    if let Some(tray) = app.tray_by_id("main-tray") {
        let _ = tray.set_tooltip(Some(tray_tooltip(&snap, on)));
    }
    if let Some(items) = app.try_state::<TrayItems>() {
        let _ = items.service.set_text(if on { "Stop service" } else { "Start service" });
    }
}

fn main() {
    let settings = Settings::load();
    let start_hidden = settings.start_minimized || std::env::args().any(|a| a == "--tray");
    let shared: AppState = Arc::new(Shared {
        settings: RwLock::new(settings),
        snap: Mutex::new(Snapshot { status: "Starting...".into(), ..Default::default() }),
        service_on: AtomicBool::new(true),
        quit: AtomicBool::new(false),
    });

    {
        let shared = shared.clone();
        std::thread::Builder::new()
            .name("bridge".into())
            .spawn(move || bridge::run(shared, map::Layout::load()))
            .expect("failed to start bridge thread");
    }

    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| show_main(app)))
        .manage(shared)
        .invoke_handler(tauri::generate_handler![
            snapshot,
            get_settings,
            set_settings,
            set_service,
            app_info,
            layout_json,
            open_joy_cpl,
            open_github,
            window_minimize,
            window_close,
            quit_app
        ])
        .setup(move |app| {
            let show = MenuItem::with_id(app, "show", "Show Voyee Port", true, None::<&str>)?;
            let service = MenuItem::with_id(app, "service", "Stop service", true, None::<&str>)?;
            let quit_i = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
            let sep = PredefinedMenuItem::separator(app)?;
            let menu = Menu::with_items(app, &[&show, &service, &sep, &quit_i])?;
            app.manage(TrayItems { service });

            TrayIconBuilder::with_id("main-tray")
                .icon(app.default_window_icon().cloned().expect("app icon missing"))
                .tooltip("Voyee Port")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "show" => show_main(app),
                    "service" => {
                        let state = app.state::<AppState>();
                        let on = !state.service_on.load(Ordering::Relaxed);
                        state.service_on.store(on, Ordering::Relaxed);
                        refresh_tray(app);
                    }
                    "quit" => quit(app),
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
                        show_main(tray.app_handle());
                    }
                })
                .build(app)?;

            // keep the tray tooltip (connection + battery) current
            let handle = app.handle().clone();
            std::thread::spawn(move || loop {
                std::thread::sleep(Duration::from_secs(2));
                refresh_tray(&handle);
            });

            if !start_hidden {
                show_main(app.handle());
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            // Alt+F4 / taskbar close follow the same "close to tray" rule
            if let WindowEvent::CloseRequested { api, .. } = event {
                let app = window.app_handle();
                let to_tray = app.state::<AppState>().settings.read().unwrap().close_to_tray;
                if to_tray {
                    api.prevent_close();
                    let _ = window.hide();
                } else {
                    app.state::<AppState>().quit.store(true, Ordering::Relaxed);
                    std::thread::sleep(Duration::from_millis(350));
                }
            }
        })
        .run(tauri::generate_context!())
        .expect("error while running Voyee Port");
}
