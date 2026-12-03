use std::{fs, io::Read, path::{Path, PathBuf}, sync::{Arc, Mutex}, thread, thread::JoinHandle};

use serde::Serialize;
use serde_json::{json, Value};
use tiny_http::{Header, Method, Request, Response, Server, StatusCode};
use winit::event_loop::EventLoopProxy;

use crate::{library::WallpaperPackage, settings::Settings};

pub type SharedState = Arc<Mutex<AppState>>;

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MonitorInfo {
    pub id: String,
    pub name: String,
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub is_primary: bool,
}

pub struct AppState {
    pub config_dir: PathBuf,
    pub packages: Vec<WallpaperPackage>,
    pub monitors: Vec<MonitorInfo>,
    pub settings: Settings,
}

pub fn start(root: PathBuf, state: SharedState, proxy: EventLoopProxy<()>) -> Result<(u16, JoinHandle<()>), String> {
    let server = Server::http("127.0.0.1:0").map_err(|error| error.to_string())?;
    let port = server.server_addr().to_ip().ok_or_else(|| "The local control server did not bind an IP socket".to_owned())?.port();
    let worker = thread::Builder::new()
        .name("aura-local-api".to_owned())
        .spawn(move || {
            for request in server.incoming_requests() {
                let wake = handle_request(request, &root, &state);
                if wake { let _ = proxy.send_event(()); }
            }
        })
        .map_err(|error| error.to_string())?;
    Ok((port, worker))
}

fn handle_request(mut request: Request, root: &Path, shared: &SharedState) -> bool {
    let full_url = request.url().to_owned();
    let path = full_url.split('?').next().unwrap_or("/");

    if path.starts_with("/api/") {
        if request.method() == &Method::Post {
            let origin = request.headers().iter()
                .find(|header| header.field.equiv("Origin"))
                .map(|header| header.value.as_str())
                .unwrap_or("");
            if !origin.is_empty() && !origin.starts_with("http://127.0.0.1:") {
                respond_error(request, 403, "Requests must come from the local Aura control panel");
                return false;
            }
        }
        return handle_api(request, path, &full_url, shared);
    }

    if request.method() != &Method::Get && request.method() != &Method::Head {
        respond_error(request, 405, "Method not allowed");
        return false;
    }

    let (base, relative) = if path.starts_with("/wallpapers/") {
        let relative = path.trim_start_matches("/wallpapers/");
        (root.join("wallpapers"), relative)
    } else if path.starts_with("/assets/") {
        (root.join("assets"), path.trim_start_matches("/assets/"))
    } else {
        (root.join("ui"), path.trim_start_matches('/'))
    };
    let relative = percent_encoding::percent_decode_str(relative).decode_utf8_lossy();
    let relative = if relative.is_empty() { "index.html".into() } else { relative.into_owned() };
    let candidate = base.join(relative);
    let Ok(canonical_base) = base.canonicalize() else {
        respond_error(request, 404, "Not found");
        return false;
    };
    let Ok(canonical_file) = candidate.canonicalize() else {
        respond_error(request, 404, "Not found");
        return false;
    };
    if !canonical_file.starts_with(&canonical_base) || !canonical_file.is_file() {
        respond_error(request, 404, "Not found");
        return false;
    }

    match fs::read(&canonical_file) {
        Ok(bytes) => {
            let content_type = mime_guess::from_path(&canonical_file).first_or_octet_stream().to_string();
            let mut response = Response::from_data(bytes).with_status_code(StatusCode(200));
            if let Ok(header) = Header::from_bytes(&b"Content-Type"[..], content_type.as_bytes()) {
                response = response.with_header(header);
            }
            let _ = request.respond(response);
        }
        Err(_) => respond_error(request, 500, "Could not read file"),
    }
    false
}

fn handle_api(mut request: Request, path: &str, full_url: &str, shared: &SharedState) -> bool {
    let method = request.method().clone();
    let mut body = String::new();
    if method == Method::Post {
        if request.as_reader().read_to_string(&mut body).is_err() {
            respond_error(request, 400, "Invalid request body");
            return false;
        }
    }
    let input = serde_json::from_str::<Value>(&body).unwrap_or(Value::Null);
    let mut changed = false;

    let response = {
        let Ok(mut state) = shared.lock() else {
            respond_error(request, 500, "Application state is unavailable");
            return false;
        };
        match (method, path) {
            (Method::Get, "/api/bootstrap") => json!({
                "wallpapers": &state.packages,
                "monitors": &state.monitors,
                "settings": &state.settings,
                "active": active_assignments(&state),
            }),
            (Method::Get, "/api/wallpapers") => json!(&state.packages),
            (Method::Get, "/api/wallpapers/active") => json!(active_assignments(&state)),
            (Method::Get, "/api/monitors") => json!(&state.monitors),
            (Method::Get, "/api/settings") => json!(&state.settings),
            (Method::Get, "/api/effects/definitions") => effect_definitions(),
            (Method::Get, "/api/effects") => {
                let wallpaper_id = query_value(full_url, "wallpaperId").unwrap_or_default();
                state.settings.wallpaper_effects.get(&wallpaper_id).cloned().unwrap_or_else(|| default_effects(&wallpaper_id, &state.packages))
            }
            (Method::Post, "/api/apply") => {
                let wallpaper_id = input.get("wallpaperId").and_then(Value::as_str).unwrap_or_default();
                let monitor_id = input.get("monitorId").and_then(Value::as_str).unwrap_or_default();
                let known_wallpaper = state.packages.iter().any(|item| item.id == wallpaper_id);
                let known_monitor = state.monitors.iter().any(|item| item.id == monitor_id);
                if !known_wallpaper || !known_monitor {
                    json!({"error": "Choose a wallpaper and a connected monitor"})
                } else {
                    state.settings.monitor_assignments.insert(monitor_id.to_owned(), wallpaper_id.to_owned());
                    changed = true;
                    json!({"monitorId": monitor_id, "wallpaperId": wallpaper_id})
                }
            }
            (Method::Post, "/api/apply-all") => {
                let wallpaper_id = input.get("wallpaperId").and_then(Value::as_str).unwrap_or_default();
                if !state.packages.iter().any(|item| item.id == wallpaper_id) {
                    json!({"error": "Wallpaper not found"})
                } else {
                    let monitor_ids = state.monitors.iter().map(|monitor| monitor.id.clone()).collect::<Vec<_>>();
                    for monitor_id in monitor_ids {
                        state.settings.monitor_assignments.insert(monitor_id, wallpaper_id.to_owned());
                    }
                    changed = true;
                    json!({"wallpaperId": wallpaper_id})
                }
            }
            (Method::Post, "/api/stop") => {
                let monitor_id = input.get("monitorId").and_then(Value::as_str).unwrap_or_default();
                state.settings.monitor_assignments.remove(monitor_id);
                changed = true;
                json!({"monitorId": monitor_id})
            }
            (Method::Post, "/api/settings") => {
                state.settings.update(&input);
                changed = true;
                json!(&state.settings)
            }
            (Method::Post, "/api/effects") => {
                let wallpaper_id = input.get("wallpaperId").and_then(Value::as_str).unwrap_or_default();
                let effects = input.get("effects").cloned().unwrap_or_else(|| json!({}));
                if state.packages.iter().any(|item| item.id == wallpaper_id) {
                    state.settings.wallpaper_effects.insert(wallpaper_id.to_owned(), effects.clone());
                    changed = true;
                    effects
                } else {
                    json!({"error": "Wallpaper not found"})
                }
            }
            (Method::Post, "/api/favorite") => {
                let wallpaper_id = input.get("wallpaperId").and_then(Value::as_str).unwrap_or_default();
                state.settings.toggle_favorite(wallpaper_id);
                changed = true;
                json!(&state.settings.favorites)
            }
            _ => json!({"error": "Unknown endpoint"}),
        }
    };

    if changed {
        if let Ok(state) = shared.lock() {
            if let Err(error) = state.settings.save(&state.config_dir) {
                eprintln!("Aura: could not save settings: {error}");
            }
        }
    }

    let is_error = response.get("error").is_some();
    respond_json(request, if is_error { 400 } else { 200 }, &json!({
        "ok": !is_error,
        "data": if is_error { Value::Null } else { response.clone() },
        "error": response.get("error"),
    }));
    changed
}

fn active_assignments(state: &AppState) -> Vec<Value> {
    state.settings.monitor_assignments.iter().map(|(monitor_id, wallpaper_id)| {
        json!({ "monitorId": monitor_id, "wallpaperId": wallpaper_id })
    }).collect()
}

fn default_effects(id: &str, packages: &[WallpaperPackage]) -> Value {
    let Some(package) = packages.iter().find(|package| package.id == id) else { return json!({}); };
    let mut effects = json!({
        "intensity": 1.0,
        "speed": 1.0,
        "vignette": 0.35,
        "grain": 0.08,
        "rain": if package.scene == "rainline" { 0.4 } else { 0.0 },
        "particles": if package.scene == "aurora" { 0.28 } else { 0.0 },
        "glow": 0.45
    });
    if let Some(defaults) = package.default_effects.as_object() {
        if let Some(object) = effects.as_object_mut() {
            for (key, value) in defaults {
                if value.is_number() { object.insert(key.clone(), value.clone()); }
            }
        }
    }
    effects
}

fn effect_definitions() -> Value {
    json!([
        {"id":"speed","label":"Motion speed","description":"Control how quickly the scene moves","key":"speed","min":0.1,"max":2.0,"step":0.05,"default":1.0},
        {"id":"intensity","label":"Scene intensity","description":"Adjust the overall light and color level","key":"intensity","min":0.35,"max":1.5,"step":0.05,"default":1.0},
        {"id":"glow","label":"Highlight glow","description":"Lift bright edges and illuminated details","key":"glow","min":0.0,"max":1.0,"step":0.05,"default":0.45},
        {"id":"vignette","label":"Edge shading","description":"Darken the outer edge of the image","key":"vignette","min":0.0,"max":1.0,"step":0.05,"default":0.35},
        {"id":"grain","label":"Film grain","description":"Add a fine, moving texture","key":"grain","min":0.0,"max":1.0,"step":0.05,"default":0.08},
        {"id":"particles","label":"Floating particles","description":"Add subtle points of light","key":"particles","min":0.0,"max":1.0,"step":0.05,"default":0.0},
        {"id":"rain","label":"Rain overlay","description":"Layer native rain streaks over the scene","key":"rain","min":0.0,"max":1.0,"step":0.05,"default":0.0}
    ])
}

fn query_value(url: &str, name: &str) -> Option<String> {
    url.split_once('?')?.1.split('&').find_map(|pair| {
        let (key, value) = pair.split_once('=')?;
        (percent_encoding::percent_decode_str(key).decode_utf8_lossy() == name)
            .then(|| percent_encoding::percent_decode_str(value).decode_utf8_lossy().into_owned())
    })
}

fn respond_json(request: Request, status: u16, value: &Value) {
    let body = serde_json::to_string(value).unwrap_or_else(|_| "{}".to_owned());
    let mut response = Response::from_string(body).with_status_code(StatusCode(status));
    if let Ok(header) = Header::from_bytes(&b"Content-Type"[..], &b"application/json; charset=utf-8"[..]) {
        response = response.with_header(header);
    }
    let _ = request.respond(response);
}

fn respond_error(request: Request, status: u16, message: &str) {
    let body = json!({"ok":false,"error":message}).to_string();
    let mut response = Response::from_string(body).with_status_code(StatusCode(status));
    if let Ok(header) = Header::from_bytes(&b"Content-Type"[..], &b"application/json; charset=utf-8"[..]) {
        response = response.with_header(header);
    }
    let _ = request.respond(response);
}
