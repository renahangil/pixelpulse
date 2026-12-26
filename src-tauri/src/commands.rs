use crate::{
    cache::{AppState, Mode},
    collectors::{Inventory, Snapshot},
    settings::{Accessibility, Language, Preferences, Settings},
    tray, window,
};
use tauri::{AppHandle, Emitter, Manager, State, WebviewWindow};

#[tauri::command]
pub fn set_mode(
    mode: Mode,
    state: State<'_, AppState>,
    window: WebviewWindow,
) -> Result<(), String> {
    island_only(&window)?;
    let previous = state.mode();
    // Switch the sampling interval after the window has accepted its new size.
    window::apply_mode(&window, mode).map_err(|error| error.to_string())?;
    if let Err(error) = state.set_mode(mode) {
        if let Err(rollback) = window::apply_mode(&window, previous) {
            eprintln!("[janela] falha ao restaurar tamanho: {rollback}");
        }
        return Err(error);
    }
    Ok(())
}

#[tauri::command]
pub fn get_snapshot(state: State<'_, AppState>) -> Result<Option<Snapshot>, String> {
    state.snapshot()
}

#[tauri::command]
pub fn get_monitoring_paused(state: State<'_, AppState>) -> Result<bool, String> {
    state.monitoring_paused()
}

#[tauri::command]
pub fn set_monitoring_paused(
    window: WebviewWindow,
    app: AppHandle,
    state: State<'_, AppState>,
    paused: bool,
) -> Result<bool, String> {
    settings_only(&window)?;
    change_monitoring_pause(&app, &state, paused)
}

pub fn change_monitoring_pause(
    app: &AppHandle,
    state: &AppState,
    paused: bool,
) -> Result<bool, String> {
    let actual = state.set_monitoring_paused(paused)?;
    app.emit("monitoring-pause-changed", actual)
        .map_err(|error| error.to_string())?;
    Ok(actual)
}

#[tauri::command]
pub fn get_glass_mode(state: State<'_, window::GlassMode>) -> window::GlassMode {
    *state.inner()
}

fn installed_version() -> (String, &'static str) {
    #[cfg(windows)]
    if let Ok(package) = windows::ApplicationModel::Package::Current() {
        use windows::ApplicationModel::PackageSignatureKind;
        let distribution = if package.SignatureKind().ok() == Some(PackageSignatureKind::Store) {
            "store"
        } else {
            "msix"
        };
        if let Ok(version) = package.Id().and_then(|id| id.Version()) {
            return (
                format!(
                    "{}.{}.{}.{}",
                    version.Major, version.Minor, version.Build, version.Revision
                ),
                distribution,
            );
        }
        return (env!("CARGO_PKG_VERSION").to_owned(), distribution);
    }
    (env!("CARGO_PKG_VERSION").to_owned(), "standalone")
}

/// Document visibility complements the native window's visibility and minimized state.
#[tauri::command]
pub fn set_ui_visibility(
    visible: bool,
    state: State<'_, AppState>,
    window: WebviewWindow,
) -> Result<(), String> {
    island_only(&window)?;
    state.set_ui_visible(visible)
}

#[tauri::command]
pub fn get_glass_diagnostics(window: WebviewWindow) -> window::GlassDiagnostics {
    window::glass_diagnostics(&window)
}

pub const EXIT_MENU_ID: &str = "encerrar-pixelpulse";
pub const READ_MENU_ID: &str = "read-metrics";
pub const PAUSE_MENU_ID: &str = "monitoring-pause";
pub const SETTINGS_MENU_ID: &str = "system-diagnostics";

#[tauri::command]
pub async fn open_context_menu(
    window: WebviewWindow,
    settings: State<'_, Settings>,
    state: State<'_, AppState>,
) -> Result<(), String> {
    use tauri::menu::{Menu, MenuItem};
    island_only(&window)?;
    let language = settings.preferences().language;
    let paused = state.monitoring_paused()?;
    let menu = (|| {
        let diagnostics = MenuItem::with_id(
            &window,
            SETTINGS_MENU_ID,
            language.text("settingsMenu", "Settings"),
            true,
            None::<&str>,
        )?;
        let exit = MenuItem::with_id(
            &window,
            EXIT_MENU_ID,
            language.text("exit", "Exit PixelPulse"),
            true,
            None::<&str>,
        )?;
        let read = MenuItem::with_id(
            &window,
            READ_MENU_ID,
            language.text("readMetrics", "Read latest metrics"),
            true,
            None::<&str>,
        )?;
        let pause = MenuItem::with_id(
            &window,
            PAUSE_MENU_ID,
            if paused {
                language.text("resumeMonitoring", "Resume monitoring")
            } else {
                language.text("pauseMonitoring", "Pause monitoring")
            },
            true,
            None::<&str>,
        )?;
        Menu::with_items(&window, &[&diagnostics, &read, &pause, &exit])
    })()
    .map_err(|error: tauri::Error| error.to_string())?;
    window.popup_menu(&menu).map_err(|error| error.to_string())
}

/// Restore native focus only for an explicit menu readout, after the popup closes.
#[tauri::command]
pub fn focus_readout(window: WebviewWindow, settings: State<'_, Settings>) -> Result<(), String> {
    island_only(&window)?;
    if !settings.preferences().accessibility.announcements {
        return Ok(());
    }
    window.set_focus().map_err(|error| error.to_string())
}

#[derive(serde::Serialize)]
pub struct Configuration {
    preferences: Preferences,
    inventory: Option<Inventory>,
    volume_limit: usize,
    version: String,
    build_id: Option<&'static str>,
    release_date: Option<&'static str>,
    distribution: &'static str,
    local_test: bool,
    tray_available: bool,
    taskbar_hidden: bool,
}

#[tauri::command]
pub fn get_settings(
    app: AppHandle,
    settings: State<'_, Settings>,
) -> Result<Configuration, String> {
    let preferences = settings.preferences();
    let inventory = settings
        .inventory
        .read()
        .map_err(|error| error.to_string())?
        .clone();
    let volume_limit = app
        .get_webview_window("main")
        .map(|window| window::extra_limit(&window))
        .unwrap_or_default();
    let (version, distribution) = installed_version();
    Ok(Configuration {
        preferences,
        inventory,
        volume_limit,
        version,
        build_id: option_env!("PIXELPULSE_REVISION"),
        release_date: option_env!("PIXELPULSE_RELEASE_DATE"),
        distribution,
        local_test: settings.local_test(),
        tray_available: tray::available(&app),
        taskbar_hidden: tray::hidden(&app),
    })
}

#[tauri::command]
pub async fn set_language(
    window: WebviewWindow,
    app: AppHandle,
    settings: State<'_, Settings>,
    language: Language,
) -> Result<Preferences, String> {
    settings_only(&window)?;
    let next = settings.update(|value| {
        value.language = language;
        Ok(())
    })?;
    tray::refresh_language(&app, language);
    let _ = app.emit("preferences-changed", &next);
    Ok(next)
}

#[tauri::command]
pub async fn set_taskbar_hidden(
    window: WebviewWindow,
    app: AppHandle,
    hidden: bool,
) -> Result<Preferences, String> {
    settings_only(&window)?;
    tauri::async_runtime::spawn_blocking(move || tray::set_hidden(&app, hidden))
        .await
        .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn set_accessibility(
    window: WebviewWindow,
    app: AppHandle,
    settings: State<'_, Settings>,
    accessibility: Accessibility,
) -> Result<Preferences, String> {
    settings_only(&window)?;
    let next = settings.update(|value| {
        value.accessibility = accessibility;
        Ok(())
    })?;
    let _ = app.emit("preferences-changed", &next);
    Ok(next)
}

#[tauri::command]
pub async fn open_settings(window: WebviewWindow, app: AppHandle) -> Result<(), String> {
    island_only(&window)?;
    tauri::async_runtime::spawn_blocking(move || crate::window::open_settings(&app))
        .await
        .map_err(|error| error.to_string())?
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub async fn set_volume(
    window: WebviewWindow,
    app: AppHandle,
    settings: State<'_, Settings>,
    state: State<'_, AppState>,
    id: String,
    selected: bool,
) -> Result<Preferences, String> {
    settings_only(&window)?;
    let allowed: Vec<_> = settings
        .inventory
        .read()
        .map_err(|error| error.to_string())?
        .as_ref()
        .ok_or("Hardware discovery is still running")?
        .volumes
        .iter()
        .filter(|volume| !volume.system)
        .map(|volume| volume.id.clone())
        .collect();
    if !allowed.contains(&id) {
        return Err("Volume is unavailable".into());
    }
    let limit = app
        .get_webview_window("main")
        .map(|window| window::extra_limit(&window))
        .unwrap_or_default();
    let next = settings.update(|prefs| {
        if selected
            && !prefs.volumes.contains(&id)
            && prefs
                .volumes
                .iter()
                .filter(|id| allowed.contains(id))
                .count()
                >= limit
        {
            return Err("No more rows fit on this screen".into());
        }
        prefs.volumes.retain(|item| item != &id);
        if selected {
            prefs.volumes.push(id);
        }
        Ok(())
    })?;
    state.request_sample();
    let _ = app.emit("preferences-changed", &next);
    Ok(next)
}

#[tauri::command]
pub async fn get_startup(window: WebviewWindow) -> Result<bool, String> {
    startup_change(window, None).await
}

#[tauri::command]
pub async fn set_startup(window: WebviewWindow, enabled: bool) -> Result<bool, String> {
    startup_change(window, Some(enabled)).await
}

async fn startup_change(window: WebviewWindow, enabled: Option<bool>) -> Result<bool, String> {
    settings_only(&window)?;
    if let Some(result) = local_test_startup_guard(window.state::<Settings>().local_test(), enabled)
    {
        return result;
    }
    tauri::async_runtime::spawn_blocking(move || crate::startup::update(enabled))
        .await
        .map_err(|error| error.to_string())?
}

#[tauri::command]
pub fn resize_island(
    window: WebviewWindow,
    state: State<'_, AppState>,
    height: u32,
) -> Result<(), String> {
    island_only(&window)?;
    if state.mode() == Mode::Expanded {
        window::resize_expanded(&window, height).map_err(|error| error.to_string())?;
    }
    Ok(())
}

#[tauri::command]
pub fn close_settings(window: WebviewWindow) -> Result<(), String> {
    settings_only(&window)?;
    window.close().map_err(|error| error.to_string())
}

fn island_only(window: &WebviewWindow) -> Result<(), String> {
    (window.label() == "main")
        .then_some(())
        .ok_or_else(|| "Island window required".into())
}

fn settings_only(window: &WebviewWindow) -> Result<(), String> {
    (window.label() == "settings")
        .then_some(())
        .ok_or_else(|| "Settings window required".into())
}

fn local_test_startup_guard(
    local_test: bool,
    enabled: Option<bool>,
) -> Option<Result<bool, String>> {
    if !local_test {
        return None;
    }
    Some(match enabled {
        None => Ok(false),
        Some(_) => Err("Windows startup is disabled in LocalTest".into()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_test_never_accesses_windows_startup() {
        assert_eq!(local_test_startup_guard(true, None), Some(Ok(false)));
        assert!(local_test_startup_guard(true, Some(true)).unwrap().is_err());
        assert!(
            local_test_startup_guard(true, Some(false))
                .unwrap()
                .is_err()
        );
        assert!(local_test_startup_guard(false, None).is_none());
        assert!(local_test_startup_guard(false, Some(true)).is_none());
    }
}
