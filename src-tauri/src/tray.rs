//! Native tray remains available independently of the island's taskbar preference.
use crate::{
    commands,
    settings::{Language, Preferences, Settings},
};
use std::sync::{
    Mutex,
    atomic::{AtomicBool, Ordering},
};
use tauri::{
    AppHandle, Emitter, Manager, Wry,
    menu::{CheckMenuItem, Menu, MenuItem},
    tray::{TrayIcon, TrayIconBuilder},
};

pub const FOCUS_ID: &str = "tray-focus";
pub const TASKBAR_ID: &str = "tray-taskbar";

struct TrayState {
    _icon: TrayIcon<Wry>,
    focus: MenuItem<Wry>,
    settings: MenuItem<Wry>,
    taskbar: CheckMenuItem<Wry>,
    exit: MenuItem<Wry>,
    hidden: AtomicBool,
    change: Mutex<()>,
}

fn build(app: &AppHandle) -> Result<TrayState, Box<dyn std::error::Error>> {
    let preferences = app.state::<Settings>().preferences();
    let language = preferences.language;
    let focus = MenuItem::with_id(
        app,
        FOCUS_ID,
        language.text("trayFocus", "Show and focus island"),
        true,
        None::<&str>,
    )?;
    let settings = MenuItem::with_id(
        app,
        commands::SETTINGS_MENU_ID,
        language.text("settingsMenu", "Settings"),
        true,
        None::<&str>,
    )?;
    let taskbar = CheckMenuItem::with_id(
        app,
        TASKBAR_ID,
        language.text("showTaskbar", "Show island in taskbar"),
        true,
        true,
        None::<&str>,
    )?;
    let exit = MenuItem::with_id(
        app,
        commands::EXIT_MENU_ID,
        language.text("exit", "Exit PixelPulse"),
        true,
        None::<&str>,
    )?;
    let menu = Menu::with_items(app, &[&focus, &settings, &taskbar, &exit])?;
    let icon = app
        .default_window_icon()
        .cloned()
        .ok_or_else(|| std::io::Error::other("Tray icon unavailable"))?;
    let icon = TrayIconBuilder::with_id("pixelpulse-tray")
        .icon(icon)
        .menu(&menu)
        .tooltip(if app.state::<Settings>().local_test() {
            "PixelPulse - LOCALTEST"
        } else {
            "PixelPulse"
        })
        .show_menu_on_left_click(true)
        .build(app)?;
    let state = TrayState {
        _icon: icon,
        focus,
        settings,
        taskbar,
        exit,
        hidden: AtomicBool::new(false),
        change: Mutex::new(()),
    };
    // Never hide the island until a recovery route is installed.
    if preferences.hide_taskbar
        && let Some(window) = app.get_webview_window("main")
    {
        match window.set_skip_taskbar(true) {
            Ok(()) => {
                state.hidden.store(true, Ordering::Release);
                let _ = state.taskbar.set_checked(false);
            }
            Err(error) => eprintln!("[tray] {error}"),
        }
    }
    Ok(state)
}

pub fn initialize(app: &AppHandle) {
    match build(app) {
        Ok(state) => {
            app.manage(state);
        }
        Err(error) => {
            eprintln!("[tray] {error}");
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.set_skip_taskbar(false);
            }
        }
    }
}

pub fn available(app: &AppHandle) -> bool {
    app.try_state::<TrayState>().is_some()
}

pub fn hidden(app: &AppHandle) -> bool {
    app.try_state::<TrayState>()
        .is_some_and(|state| state.hidden.load(Ordering::Acquire))
}

pub fn set_hidden(app: &AppHandle, hide: bool) -> Result<Preferences, String> {
    let state = app.try_state::<TrayState>().ok_or("Tray unavailable")?;
    let _guard = state.change.lock().map_err(|error| error.to_string())?;
    let window = app.get_webview_window("main").ok_or("Island unavailable")?;
    let previous = state.hidden.load(Ordering::Acquire);
    let result = (|| {
        window
            .set_skip_taskbar(hide)
            .map_err(|error| error.to_string())?;
        match app.state::<Settings>().update(|prefs| {
            prefs.hide_taskbar = hide;
            Ok(())
        }) {
            Ok(next) => {
                state.hidden.store(hide, Ordering::Release);
                let _ = app.emit("preferences-changed", &next);
                Ok(next)
            }
            Err(error) => {
                // Fail open on persistence failure; keep an accessible window.
                let actual = if window.set_skip_taskbar(false).is_ok() {
                    false
                } else {
                    hide
                };
                state.hidden.store(actual, Ordering::Release);
                Err(error)
            }
        }
    })();
    if result.is_err() && previous != state.hidden.load(Ordering::Acquire) {
        // The next configuration query reports the actual window state.
        eprintln!("[tray] preference not saved; effective taskbar visibility changed");
    }
    let _ = state
        .taskbar
        .set_checked(!state.hidden.load(Ordering::Acquire));
    result
}

pub fn refresh_language(app: &AppHandle, language: Language) {
    if let Some(state) = app.try_state::<TrayState>() {
        let _ = state
            .focus
            .set_text(language.text("trayFocus", "Show and focus island"));
        let _ = state
            .settings
            .set_text(language.text("settingsMenu", "Settings"));
        let _ = state
            .taskbar
            .set_text(language.text("showTaskbar", "Show island in taskbar"));
        let _ = state
            .exit
            .set_text(language.text("exit", "Exit PixelPulse"));
    }
}
