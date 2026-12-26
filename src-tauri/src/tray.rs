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
    image::Image,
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

// Use the existing PixelPulse mark, removing part of its outer framing only
// for the small notification-area rendition. The main app icon is unchanged.
// Nearest-neighbor sampling preserves the pixel-art edges and original colors.
fn tray_icon(source: &Image<'_>) -> Image<'static> {
    const SIZE: u32 = 32;
    let side = source.width().min(source.height());
    if side < 6 {
        return Image::new_owned(source.rgba().to_vec(), source.width(), source.height());
    }
    let inset = side / 6;
    let crop = side - 2 * inset;
    let left = (source.width() - side) / 2 + inset;
    let top = (source.height() - side) / 2 + inset;
    let mut pixels = Vec::with_capacity((SIZE * SIZE * 4) as usize);
    for y in 0..SIZE {
        for x in 0..SIZE {
            let source_x = left + x * crop / SIZE;
            let source_y = top + y * crop / SIZE;
            let index = ((source_y * source.width() + source_x) * 4) as usize;
            pixels.extend_from_slice(&source.rgba()[index..index + 4]);
        }
    }
    Image::new_owned(pixels, SIZE, SIZE)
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
    let icon = tray_icon(
        app.default_window_icon()
            .ok_or_else(|| std::io::Error::other("Tray icon unavailable"))?,
    );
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tray_uses_center_crop_without_modifying_application_icon() {
        let mut pixels = vec![0; 32 * 32 * 4];
        for y in 5..27 {
            for x in 5..27 {
                let index = (y * 32 + x) * 4;
                pixels[index..index + 4].copy_from_slice(&[80, 150, 200, 255]);
            }
        }
        let original = Image::new_owned(pixels, 32, 32);
        let tray = tray_icon(&original);
        assert_eq!((tray.width(), tray.height()), (32, 32));
        assert_eq!(tray.rgba().len(), 32 * 32 * 4);
        assert!(
            tray.rgba()
                .as_chunks::<4>()
                .0
                .iter()
                .all(|p| *p == [80, 150, 200, 255])
        );
        assert_eq!(&original.rgba()[..4], &[0, 0, 0, 0]);
    }
}
