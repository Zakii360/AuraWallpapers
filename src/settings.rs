use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{collections::HashMap, fs, path::{Path, PathBuf}};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    #[serde(default = "default_fps")]
    pub fps: u32,
    #[serde(default)]
    pub paused: bool,
    #[serde(default)]
    pub monitor_assignments: HashMap<String, String>,
    #[serde(default)]
    pub wallpaper_effects: HashMap<String, Value>,
    #[serde(default)]
    pub favorites: Vec<String>,
}

fn default_fps() -> u32 { 30 }

impl Default for Settings {
    fn default() -> Self {
        Self {
            fps: default_fps(),
            paused: false,
            monitor_assignments: HashMap::new(),
            wallpaper_effects: HashMap::new(),
            favorites: Vec::new(),
        }
    }
}

impl Settings {
    pub fn load(directory: &Path) -> Self {
        let _ = fs::create_dir_all(directory);
        fs::read_to_string(directory.join("settings.json"))
            .ok()
            .and_then(|raw| serde_json::from_str::<Settings>(&raw).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, directory: &Path) -> Result<(), String> {
        fs::create_dir_all(directory).map_err(|error| error.to_string())?;
        let path: PathBuf = directory.join("settings.json");
        let encoded = serde_json::to_vec_pretty(self).map_err(|error| error.to_string())?;
        fs::write(&path, encoded).map_err(|error| error.to_string())
    }

    pub fn update(&mut self, partial: &Value) {
        if let Some(value) = partial.get("fps").and_then(Value::as_u64) {
            self.fps = (value as u32).clamp(15, 60);
        }
        if let Some(value) = partial.get("paused").and_then(Value::as_bool) {
            self.paused = value;
        }
    }

    pub fn toggle_favorite(&mut self, id: &str) {
        if let Some(index) = self.favorites.iter().position(|favorite| favorite == id) {
            self.favorites.remove(index);
        } else {
            self.favorites.push(id.to_owned());
        }
    }
}
