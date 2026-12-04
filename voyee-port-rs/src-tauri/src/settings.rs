use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Virtual Xbox 360 controller output on/off
    pub enabled: bool,
    /// Map by position (Nintendo layout) instead of by printed label
    pub swap_ab_xy: bool,
    pub deadzone_left: f32,
    pub deadzone_right: f32,
    pub outer_deadzone: f32,
    /// none | guide | back | start
    pub capture_action: String,
    /// The window's minimize button hides the app to the tray
    pub minimize_to_tray: bool,
    /// The window's close button hides the app to the tray instead of quitting
    pub close_to_tray: bool,
    pub start_minimized: bool,
    pub start_with_windows: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            enabled: true,
            swap_ab_xy: false,
            deadzone_left: 0.08,
            deadzone_right: 0.08,
            outer_deadzone: 0.03,
            capture_action: "none".into(),
            minimize_to_tray: true,
            close_to_tray: true,
            start_minimized: false,
            start_with_windows: false,
        }
    }
}

fn path() -> PathBuf {
    let base = std::env::var("APPDATA").map(PathBuf::from).unwrap_or_else(|_| PathBuf::from("."));
    base.join("VoyeePort").join("settings.json")
}

impl Settings {
    pub fn load() -> Settings {
        std::fs::read_to_string(path())
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) {
        let p = path();
        if let Some(dir) = p.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if let Ok(s) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(p, s);
        }
    }

    pub fn sanitize(&mut self) {
        self.deadzone_left = self.deadzone_left.clamp(0.0, 0.5);
        self.deadzone_right = self.deadzone_right.clamp(0.0, 0.5);
        self.outer_deadzone = self.outer_deadzone.clamp(0.0, 0.3);
        if !["none", "guide", "back", "start"].contains(&self.capture_action.as_str()) {
            self.capture_action = "none".into();
        }
    }
}

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const RUN_NAME: &str = "VoyeePort";

/// Add/remove the app from HKCU Run so it launches (minimized) at login.
pub fn apply_autostart(on: bool) -> Result<(), String> {
    use winreg::{enums::*, RegKey};
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let (key, _) = hkcu.create_subkey(RUN_KEY).map_err(|e| e.to_string())?;
    if on {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        key.set_value(RUN_NAME, &format!("\"{}\" --tray", exe.display())).map_err(|e| e.to_string())
    } else {
        match key.delete_value(RUN_NAME) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(e.to_string()),
        }
    }
}
