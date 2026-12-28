use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
    sync::{Mutex, RwLock},
};

use serde::{Deserialize, Serialize};

use crate::collectors::Inventory;

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize)]
pub enum Language {
    #[default]
    #[serde(rename = "en-US")]
    English,
    #[serde(rename = "pt-BR")]
    Portuguese,
    #[serde(rename = "es")]
    Spanish,
    #[serde(rename = "de-DE")]
    German,
}

impl Language {
    pub fn text(self, key: &str, fallback: &'static str) -> &'static str {
        static CATALOG: std::sync::OnceLock<serde_json::Value> = std::sync::OnceLock::new();
        let catalog = CATALOG.get_or_init(|| {
            serde_json::from_str(
                include_str!("../../src/ui/locales.json").trim_start_matches('\u{feff}'),
            )
            .unwrap_or_default()
        });
        let locale = match self {
            Self::English => "en-US",
            Self::Portuguese => "pt-BR",
            Self::Spanish => "es",
            Self::German => "de-DE",
        };
        catalog[locale][key].as_str().unwrap_or(fallback)
    }
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum Palette {
    #[default]
    Default,
    HighContrastDark,
    HighContrastLight,
    ColorVision,
}

#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct Accessibility {
    pub palette: Palette,
    pub readable_font: bool,
    pub larger_text: bool,
    pub reduced_motion: bool,
    pub announcements: bool,
}

#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct Preferences {
    pub language: Language,
    pub volumes: Vec<String>,
    pub accessibility: Accessibility,
    pub hide_taskbar: bool,
    pub display_pairing: Option<crate::external_display::RememberedDisplay>,
}

const LOCAL_TEST_DIR: &str = ".pixelpulse-localtest";

/// Explicit opt-in or a dedicated test package identity. A standalone test
/// must use the isolated WebView2 profile prepared by the launcher.
pub fn local_test_requested() -> Result<bool, String> {
    #[cfg(windows)]
    if windows::ApplicationModel::Package::Current()
        .and_then(|package| package.Id())
        .and_then(|id| id.Name())
        .is_ok_and(|name| name.to_string_lossy() == "PixelPulse.LocalTest")
    {
        return Ok(true);
    }
    if !std::env::args_os().any(|arg| arg == "--local-test") {
        return Ok(false);
    }
    let expected = std::env::var_os("USERPROFILE")
        .map(|home| PathBuf::from(home).join(LOCAL_TEST_DIR).join("webview2"))
        .ok_or("LocalTest requires a user profile")?;
    let actual = std::env::var_os("WEBVIEW2_USER_DATA_FOLDER").map(PathBuf::from);
    if actual.as_ref() != Some(&expected) {
        return Err("Use Start-LocalTest.ps1 for standalone LocalTest".into());
    }
    Ok(true)
}

fn settings_path(home: &Path, local_test: bool) -> PathBuf {
    let folder = if local_test {
        LOCAL_TEST_DIR
    } else {
        ".pixelpulse"
    };
    home.join(folder).join("settings.json")
}

pub struct Settings {
    local_test: bool,
    path: Option<PathBuf>,
    prefs: Mutex<Preferences>,
    pub inventory: RwLock<Option<Inventory>>,
}

impl Settings {
    pub fn new(home: Option<&Path>, local_test: bool) -> Self {
        let path = home.map(|home| settings_path(home, local_test));
        let prefs: Preferences = path
            .as_ref()
            .and_then(|path| match fs::read(path) {
                Ok(data) => serde_json::from_slice(&data)
                    .inspect_err(|error| eprintln!("[settings] {error}"))
                    .ok(),
                Err(error) if error.kind() == io::ErrorKind::NotFound => None,
                Err(error) => {
                    eprintln!("[settings] {error}");
                    None
                }
            })
            .unwrap_or_default();

        Self {
            local_test,
            path,
            prefs: Mutex::new(prefs),
            inventory: RwLock::new(None),
        }
    }

    pub fn local_test(&self) -> bool {
        self.local_test
    }

    pub fn preferences(&self) -> Preferences {
        self.prefs
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .clone()
    }

    pub fn visible_volumes(&self) -> usize {
        let selected = self.preferences().volumes;
        self.inventory
            .read()
            .ok()
            .and_then(|inventory| {
                inventory.as_ref().map(|inventory| {
                    inventory
                        .volumes
                        .iter()
                        .filter(|volume| !volume.system && selected.contains(&volume.id))
                        .count()
                })
            })
            .unwrap_or_default()
    }

    pub fn update(
        &self,
        apply: impl FnOnce(&mut Preferences) -> Result<(), String>,
    ) -> Result<Preferences, String> {
        let mut lock = self.prefs.lock().map_err(|error| error.to_string())?;
        let mut next = lock.clone();
        apply(&mut next)?;
        let path = self.path.as_ref().ok_or("User profile unavailable")?;
        save(path, &next).map_err(|error| error.to_string())?;
        *lock = next.clone();
        Ok(next)
    }
}

fn save(path: &Path, preferences: &Preferences) -> io::Result<()> {
    let folder = path.parent().ok_or(io::ErrorKind::InvalidInput)?;
    fs::create_dir_all(folder)?;
    let temp = folder.join(format!("settings-{}.tmp", std::process::id()));
    let result = (|| {
        let mut file = fs::File::create(&temp)?;
        serde_json::to_writer(&mut file, preferences)?;
        file.flush()?;
        file.sync_all()?;
        drop(file);
        // Renaming within the same directory preserves the previous file if writing fails.
        fs::rename(&temp, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(temp);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn taskbar_visibility_defaults_and_roundtrips() {
        let legacy: Preferences = serde_json::from_str("{}").unwrap();
        assert!(!legacy.hide_taskbar);
        let prefs = Preferences {
            hide_taskbar: true,
            ..legacy
        };
        let restored: Preferences =
            serde_json::from_str(&serde_json::to_string(&prefs).unwrap()).unwrap();
        assert!(restored.hide_taskbar);
    }

    #[test]
    fn local_test_uses_separate_settings_path() {
        let home = Path::new("profile");
        assert_eq!(
            settings_path(home, false),
            home.join(".pixelpulse").join("settings.json")
        );
        assert_eq!(
            settings_path(home, true),
            home.join(LOCAL_TEST_DIR).join("settings.json")
        );
        assert_ne!(settings_path(home, true), settings_path(home, false));
    }

    #[test]
    fn local_test_persistence_does_not_change_production() {
        let home = std::env::temp_dir().join(format!(
            "pixelpulse-isolation-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&home).unwrap();
        let production = Settings::new(Some(&home), false);
        production
            .update(|prefs| {
                prefs.accessibility.palette = Palette::HighContrastDark;
                Ok(())
            })
            .unwrap();
        let original = fs::read(settings_path(&home, false)).unwrap();
        let test = Settings::new(Some(&home), true);
        assert_eq!(test.preferences().accessibility.palette, Palette::Default);
        test.update(|prefs| {
            prefs.accessibility.palette = Palette::ColorVision;
            Ok(())
        })
        .unwrap();
        assert_eq!(fs::read(settings_path(&home, false)).unwrap(), original);
        assert_eq!(
            Settings::new(Some(&home), true)
                .preferences()
                .accessibility
                .palette,
            Palette::ColorVision
        );
        for mode in [false, true] {
            let path = settings_path(&home, mode);
            fs::remove_file(&path).unwrap();
            fs::remove_dir(path.parent().unwrap()).unwrap();
        }
        fs::remove_dir(&home).unwrap();
    }

    #[test]
    fn remembered_display_persists_only_in_its_profile() {
        let home = std::env::temp_dir().join(format!(
            "pixelpulse-pairing-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&home).unwrap();
        let record = serde_json::from_str(r#"{"interface_id":"local-locator","device_id":"device-01","firmware":"v1","capabilities":{"width":480,"height":480,"touch":false,"brightness":false},"protocol":1}"#).unwrap();
        let test = Settings::new(Some(&home), true);
        test.update(|prefs| {
            prefs.display_pairing = Some(record);
            Ok(())
        })
        .unwrap();
        assert!(
            Settings::new(Some(&home), true)
                .preferences()
                .display_pairing
                .is_some()
        );
        assert!(
            Settings::new(Some(&home), false)
                .preferences()
                .display_pairing
                .is_none()
        );
        test.update(|prefs| {
            prefs.display_pairing = None;
            Ok(())
        })
        .unwrap();
        assert!(
            Settings::new(Some(&home), true)
                .preferences()
                .display_pairing
                .is_none()
        );
        let path = settings_path(&home, true);
        fs::remove_file(&path).unwrap();
        fs::remove_dir(path.parent().unwrap()).unwrap();
        fs::remove_dir(&home).unwrap();
    }

    #[test]
    fn legacy_preferences_keep_defaults() {
        let prefs: Preferences =
            serde_json::from_str(r#"{"language":"pt-BR","volumes":["C:"]}"#).unwrap();
        assert_eq!(prefs.volumes, vec!["C:"]);
        let a = prefs.accessibility;
        assert_eq!(a.palette, Palette::Default);
        assert!(!a.readable_font && !a.larger_text && !a.reduced_motion && !a.announcements);
    }

    #[test]
    fn accessibility_preferences_round_trip() {
        let prefs: Preferences = serde_json::from_str(
            r#"{"accessibility":{"palette":"high-contrast-light","readable_font":true,"announcements":true}}"#,
        )
        .unwrap();
        let decoded: Preferences =
            serde_json::from_str(&serde_json::to_string(&prefs).unwrap()).unwrap();
        assert_eq!(decoded.accessibility.palette, Palette::HighContrastLight);
        assert!(decoded.accessibility.readable_font && decoded.accessibility.announcements);
        assert!(!decoded.accessibility.larger_text && !decoded.accessibility.reduced_motion);
    }
}
