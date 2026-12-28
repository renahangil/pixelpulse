mod cache;
pub mod collectors;
mod commands;
pub mod external_display;
mod settings;
mod startup;
mod tray;
mod window;
#[cfg(windows)]
mod z_order;

use cache::{AppState, sampler::Sampler};
use tauri::{Emitter, Manager};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let local_test = match settings::local_test_requested() {
        Ok(mode) => mode,
        Err(error) => {
            eprintln!("[LocalTest] {error}");
            return;
        }
    };
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            commands::set_mode,
            commands::open_context_menu,
            commands::focus_readout,
            commands::get_snapshot,
            external_display::get_external_displays,
            external_display::rescan_external_displays,
            external_display::verify_external_display,
            external_display::set_external_pairing,
            external_display::forget_external_pairing,
            external_display::start_external_telemetry,
            external_display::stop_external_telemetry,
            commands::get_monitoring_paused,
            commands::set_monitoring_paused,
            commands::get_glass_mode,
            commands::set_ui_visibility,
            commands::get_glass_diagnostics,
            commands::get_settings,
            commands::set_language,
            commands::set_accessibility,
            commands::set_taskbar_hidden,
            commands::open_settings,
            commands::set_volume,
            commands::get_startup,
            commands::set_startup,
            commands::resize_island,
            commands::close_settings
        ])
        .on_menu_event(|app, event| {
            if event.id().as_ref() == commands::EXIT_MENU_ID {
                app.exit(0);
            } else if event.id().as_ref() == commands::READ_MENU_ID {
                // The webview waits for the popup to close before restoring focus.
                let _ = app.emit_to("main", "read-metrics-requested", ());
            } else if event.id().as_ref() == commands::PAUSE_MENU_ID {
                let state = app.state::<AppState>();
                if let Ok(paused) = state.monitoring_paused()
                    && let Err(error) = commands::change_monitoring_pause(app, &state, !paused)
                {
                    eprintln!("[monitoring] {error}");
                }
            } else if event.id().as_ref() == tray::FOCUS_ID {
                if let Some(window) = app.get_webview_window("main") {
                    let _ = window.show();
                    let _ = window.set_focus();
                }
            } else if event.id().as_ref() == tray::TASKBAR_ID {
                let app = app.clone();
                tauri::async_runtime::spawn_blocking(move || {
                    if let Err(error) = tray::set_hidden(&app, !tray::hidden(&app)) {
                        eprintln!("[tray] {error}");
                    }
                });
            } else if event.id().as_ref() == commands::SETTINGS_MENU_ID {
                let app = app.clone();
                tauri::async_runtime::spawn_blocking(move || {
                    if let Err(error) = window::open_settings(&app) {
                        eprintln!("[settings] {error}");
                    }
                });
            }
        })
        .setup(move |app| {
            app.manage(settings::Settings::new(
                app.path().home_dir().ok().as_deref(),
                local_test,
            ));
            if let Some(window) = app.get_webview_window("main").filter(|_| local_test) {
                window.set_title("PixelPulse - LOCALTEST")?;
            }
            tray::initialize(app.handle());
            let (state, changes) = AppState::new_with_receiver();
            app.manage(state.clone());
            app.manage(external_display::Discovery::start(app.handle().clone()));
            app.manage(window::initialize(app.handle(), state.clone())?);
            app.manage(Sampler::start(app.handle().clone(), state, changes)?);
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("erro ao executar o PixelPulse")
        .run(|app, event| {
            if matches!(event, tauri::RunEvent::Exit) {
                // Wake the sampler and join its thread before tearing down the app.
                #[cfg(windows)]
                z_order::unwatch();
                app.state::<external_display::Discovery>().stop();
                app.state::<Sampler>().shutdown();
            }
        });
}
