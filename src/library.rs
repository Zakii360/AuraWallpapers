use serde::Serialize;
use serde_json::Value;
use std::{fs, path::{Component, Path}};

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WallpaperPackage {
    pub id: String,
    pub name: String,
    pub author: String,
    pub version: String,
    pub folder: String,
    pub scene: String,
    pub preview_url: String,
    pub description: String,
    pub category: String,
    pub default_effects: Value,
}

pub fn scan(library_dir: &Path) -> Vec<WallpaperPackage> {
    let mut packages = Vec::new();
    let Ok(entries) = fs::read_dir(library_dir) else { return packages };

    for entry in entries.flatten() {
        let Ok(kind) = entry.file_type() else { continue };
        if !kind.is_dir() { continue; }

        let folder_path = entry.path();
        let manifest_path = folder_path.join("wallpaper.json");
        let Ok(raw) = fs::read_to_string(&manifest_path) else { continue };
        let Ok(manifest) = serde_json::from_str::<Value>(&raw) else {
            eprintln!("Aura: ignoring invalid manifest at {}", manifest_path.display());
            continue;
        };

        // Native scenes are intentionally explicit. Legacy HTML wallpaper packages are not loaded.
        if manifest.get("renderer").and_then(Value::as_str) != Some("wgpu") { continue; }
        let Some(scene) = manifest.get("scene").and_then(Value::as_str) else { continue };
        if !matches!(scene, "aurora" | "event-horizon" | "silk-cascade" | "rainline") { continue; }
        let Some(id) = manifest.get("id").and_then(Value::as_str) else { continue };
        let Some(name) = manifest.get("name").and_then(Value::as_str) else { continue };
        let preview = manifest.get("preview").and_then(Value::as_str).unwrap_or("preview.png");
        if !safe_package_file(preview) || !folder_path.join(preview).is_file() { continue; }

        packages.push(WallpaperPackage {
            id: id.to_owned(),
            name: name.to_owned(),
            author: manifest.get("author").and_then(Value::as_str).unwrap_or("AuraWallpapers").to_owned(),
            version: manifest.get("version").and_then(Value::as_str).unwrap_or("1.0.0").to_owned(),
            folder: entry.file_name().to_string_lossy().into_owned(),
            scene: scene.to_owned(),
            preview_url: format!("/wallpapers/{}/{}", encode_segment(&entry.file_name().to_string_lossy()), encode_path(preview)),
            description: manifest.get("description").and_then(Value::as_str).unwrap_or("").to_owned(),
            category: manifest.get("category").and_then(Value::as_str).unwrap_or("Live wallpaper").to_owned(),
            default_effects: manifest.get("effects").cloned().unwrap_or_else(|| serde_json::json!({})),
        });
    }

    packages.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    packages
}

fn safe_package_file(value: &str) -> bool {
    let path = Path::new(value);
    !path.is_absolute() && !value.contains('\\') && path.components().all(|part| matches!(part, Component::Normal(_)))
}

fn encode_segment(value: &str) -> String {
    percent_encoding::utf8_percent_encode(value, percent_encoding::NON_ALPHANUMERIC).to_string()
}

fn encode_path(value: &str) -> String {
    value.split('/').map(encode_segment).collect::<Vec<_>>().join("/")
}
