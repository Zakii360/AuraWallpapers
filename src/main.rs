mod library;
mod platform;
mod renderer;
mod server;
mod settings;

use std::{
    cell::Cell,
    collections::HashMap,
    num::NonZeroU32,
    path::PathBuf,
    rc::Rc,
    sync::{Arc, Mutex},
    thread::JoinHandle,
    time::{Duration, Instant},
};

use servo::{
    DeviceIntRect, DeviceIntSize, DevicePoint, EventLoopWaker, InputEvent, Key as ServoKey,
    KeyState, KeyboardEvent, MouseButton as ServoMouseButton, MouseButtonAction,
    MouseButtonEvent, MouseMoveEvent, NamedKey as ServoNamedKey,
    RenderingContext, ServoBuilder, SoftwareRenderingContext, WebView, WebViewBuilder,
    WebViewDelegate, WheelDelta, WheelEvent, WheelMode,
};
use url::Url;
use winit::{
    application::ApplicationHandler,
    dpi::{PhysicalPosition, PhysicalSize},
    event::{ElementState, MouseScrollDelta, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy},
    keyboard::{Key as WinitKey, NamedKey as WinitNamedKey},
    window::{Window, WindowId},
};

use crate::{
    library::{scan, WallpaperPackage},
    renderer::{GpuRenderer, WallpaperSurface},
    server::{AppState, MonitorInfo, SharedState},
    settings::Settings,
};

#[derive(Clone)]
struct Waker(EventLoopProxy<()>);

impl EventLoopWaker for Waker {
    fn clone_box(&self) -> Box<dyn EventLoopWaker> { Box::new(self.clone()) }
    fn wake(&self) { let _ = self.0.send_event(()); }
}

struct Delegate {
    window: Arc<Window>,
    frame_ready: Rc<Cell<bool>>,
}

impl WebViewDelegate for Delegate {
    fn notify_new_frame_ready(&self, _webview: WebView) {
        self.frame_ready.set(true);
        self.window.request_redraw();
    }
}

struct UiWindow {
    window: Arc<Window>,
    _servo: servo::Servo,
    webview: WebView,
    context: Rc<SoftwareRenderingContext>,
    surface: softbuffer::Surface<Arc<Window>, Arc<Window>>,
    frame_ready: Rc<Cell<bool>>,
    mouse: PhysicalPosition<f64>,
}

struct MonitorRecord {
    info: MonitorInfo,
}

struct App {
    proxy: EventLoopProxy<()>,
    root: PathBuf,
    shared: SharedState,
    ui: Option<UiWindow>,
    monitor_records: Vec<MonitorRecord>,
    renderer: Option<GpuRenderer>,
    wallpaper_windows: HashMap<WindowId, WallpaperSurface>,
    wallpaper_monitors: HashMap<WindowId, String>,
    assignments: HashMap<String, String>,
    _server_thread: Option<JoinHandle<()>>,
    last_tick: Instant,
}

impl App {
    fn new(proxy: EventLoopProxy<()>, root: PathBuf, shared: SharedState) -> Self {
        Self {
            proxy,
            root,
            shared,
            ui: None,
            monitor_records: Vec::new(),
            renderer: None,
            wallpaper_windows: HashMap::new(),
            wallpaper_monitors: HashMap::new(),
            assignments: HashMap::new(),
            _server_thread: None,
            last_tick: Instant::now(),
        }
    }

    fn collect_monitors(&mut self, event_loop: &ActiveEventLoop) {
        let primary = event_loop.primary_monitor();
        self.monitor_records = event_loop.available_monitors().enumerate().map(|(index, handle)| {
            let position = handle.position();
            let size = handle.size();
            let is_primary = primary.as_ref().is_some_and(|primary| {
                primary.position() == position && primary.size() == size && primary.name() == handle.name()
            });
            let info = MonitorInfo {
                id: format!("display-{index}"),
                name: handle.name().unwrap_or_else(|| format!("Display {}", index + 1)),
                x: position.x,
                y: position.y,
                width: size.width,
                height: size.height,
                is_primary,
            };
            MonitorRecord { info }
        }).collect();

        if let Ok(mut state) = self.shared.lock() {
            state.monitors = self.monitor_records.iter().map(|monitor| monitor.info.clone()).collect();
        }
    }

    fn create_ui(&mut self, event_loop: &ActiveEventLoop) -> Result<(), String> {
        let window = Arc::new(event_loop.create_window(
            Window::default_attributes()
                .with_title("AuraWallpapers")
                .with_inner_size(PhysicalSize::new(1180_u32, 780_u32))
                .with_min_inner_size(PhysicalSize::new(900_u32, 620_u32)),
        ).map_err(|error| error.to_string())?);
        let size = window.inner_size();
        let context = Rc::new(SoftwareRenderingContext::new(size)
            .map_err(|error| format!("Could not create Servo software surface: {error}"))?);
        let _ = context.make_current();
        let frame_ready = Rc::new(Cell::new(false));

        let (port, server_thread) = server::start(self.root.clone(), self.shared.clone(), self.proxy.clone())?;
        self._server_thread = Some(server_thread);
        let url = Url::parse(&format!("http://127.0.0.1:{port}/"))
            .map_err(|error| error.to_string())?;
        let servo = ServoBuilder::default()
            .event_loop_waker(Box::new(Waker(self.proxy.clone())))
            .build();
        let webview = WebViewBuilder::new(&servo, context.clone())
            .delegate(Rc::new(Delegate { window: window.clone(), frame_ready: frame_ready.clone() }))
            .url(url)
            .build();
        let soft_context = softbuffer::Context::new(window.clone()).map_err(|error| error.to_string())?;
        let surface = softbuffer::Surface::new(&soft_context, window.clone()).map_err(|error| error.to_string())?;

        self.ui = Some(UiWindow {
            window,
            _servo: servo,
            webview,
            context,
            surface,
            frame_ready,
            mouse: PhysicalPosition::new(0.0, 0.0),
        });
        Ok(())
    }

    fn reconcile_wallpapers(&mut self, event_loop: &ActiveEventLoop) {
        let (assignments, packages, settings) = match self.shared.lock() {
            Ok(state) => (
                state.settings.monitor_assignments.clone(),
                state.packages.clone(),
                state.settings.clone(),
            ),
            Err(_) => return,
        };

        let mut remove = Vec::new();
        for (window_id, surface) in &mut self.wallpaper_windows {
            let Some(monitor_id) = self.wallpaper_monitors.get(window_id) else { continue };
            let next = assignments.get(monitor_id);
            let old = self.assignments.get(monitor_id);
            if next != old { remove.push(*window_id); }
            if let Some(wallpaper_id) = next {
                if let Some(effect_settings) = settings.wallpaper_effects.get(wallpaper_id) {
                    if let Some(renderer) = &self.renderer { renderer.set_effects(surface, effect_settings); }
                }
            }
        }
        for id in remove {
            self.wallpaper_windows.remove(&id);
            self.wallpaper_monitors.remove(&id);
        }

        for (monitor_id, wallpaper_id) in &assignments {
            let already_running = self.wallpaper_monitors.values().any(|running| running == monitor_id);
            if self.assignments.get(monitor_id) == Some(wallpaper_id) && already_running { continue; }
            let Some(record) = self.monitor_records.iter().find(|item| &item.info.id == monitor_id) else { continue };
            let Some(package) = packages.iter().find(|item| &item.id == wallpaper_id) else { continue };
            let attributes = Window::default_attributes()
                .with_title("Aura Wallpaper")
                .with_decorations(false)
                .with_resizable(false)
                .with_visible(true)
                .with_position(PhysicalPosition::new(record.info.x, record.info.y))
                .with_inner_size(PhysicalSize::new(record.info.width, record.info.height));
            let window = match event_loop.create_window(attributes) {
                Ok(window) => Arc::new(window),
                Err(error) => {
                    eprintln!("Aura: could not create wallpaper window for {}: {error}", record.info.name);
                    continue;
                }
            };
            let _ = platform::attach_wallpaper(&window);

            let created: Result<WallpaperSurface, String> = if let Some(renderer) = &self.renderer {
                renderer.add_window(window.clone(), package.scene.clone())
            } else {
                match GpuRenderer::new(window.clone(), package.scene.clone()) {
                    Ok((renderer, surface)) => {
                        self.renderer = Some(renderer);
                        Ok(surface)
                    }
                    Err(error) => Err(error),
                }
            };

            match created {
                Ok(mut surface) => {
                    if let Some(renderer) = &self.renderer {
                        if let Some(effects) = settings.wallpaper_effects.get(wallpaper_id) {
                            renderer.set_effects(&mut surface, effects);
                        } else if let Some(package) = packages.iter().find(|item| &item.id == wallpaper_id) {
                            renderer.set_effects(&mut surface, &package.default_effects);
                        }
                    }
                    let window_id = surface.window.id();
                    self.wallpaper_windows.insert(window_id, surface);
                    self.wallpaper_monitors.insert(window_id, monitor_id.clone());
                }
                Err(error) => {
                    window.set_visible(false);
                    eprintln!("Aura: could not start native wallpaper renderer: {error}");
                }
            }
        }
        self.assignments = assignments;
    }

    fn draw_ui(ui: &mut UiWindow) {
        let size = ui.window.inner_size();
        let (Some(width), Some(height)) = (NonZeroU32::new(size.width), NonZeroU32::new(size.height)) else { return; };
        ui.webview.paint();
        let rect = DeviceIntRect::from_size(DeviceIntSize::new(size.width as i32, size.height as i32));
        let Some(image) = ui.context.read_to_image(rect) else { return; };
        if ui.surface.resize(width, height).is_err() { return; }
        let Ok(mut buffer) = ui.surface.buffer_mut() else { return; };
        let image_width = (image.width() as usize).min(size.width as usize);
        let image_height = (image.height() as usize).min(size.height as usize);
        for y in 0..image_height {
            for x in 0..image_width {
                let pixel = image.get_pixel(x as u32, y as u32).0;
                buffer[y * size.width as usize + x] =
                    ((pixel[0] as u32) << 16) | ((pixel[1] as u32) << 8) | pixel[2] as u32;
            }
        }
        let _ = buffer.present();
        ui.frame_ready.set(false);
    }

    fn send_mouse_move(ui: &UiWindow, position: PhysicalPosition<f64>) {
        let point = DevicePoint::new(position.x as f32, position.y as f32).into();
        ui.webview.notify_input_event(InputEvent::MouseMove(MouseMoveEvent::new(point)));
    }

    fn send_mouse_button(ui: &UiWindow, button: winit::event::MouseButton, state: ElementState) {
        let button = match button {
            winit::event::MouseButton::Left => ServoMouseButton::Primary,
            winit::event::MouseButton::Middle => ServoMouseButton::Auxiliary,
            winit::event::MouseButton::Right => ServoMouseButton::Secondary,
            winit::event::MouseButton::Back => ServoMouseButton::Back,
            winit::event::MouseButton::Forward => ServoMouseButton::Forward,
            winit::event::MouseButton::Other(value) => ServoMouseButton::Other(value),
        };
        let action = if state == ElementState::Pressed { MouseButtonAction::Down } else { MouseButtonAction::Up };
        let point = DevicePoint::new(ui.mouse.x as f32, ui.mouse.y as f32).into();
        ui.webview.notify_input_event(InputEvent::MouseButton(MouseButtonEvent::new(action, button, point)));
    }

    fn send_mouse_wheel(ui: &UiWindow, delta: MouseScrollDelta) {
        let (x, y) = match delta {
            MouseScrollDelta::LineDelta(x, y) => (x as f64 * 48.0, y as f64 * 48.0),
            MouseScrollDelta::PixelDelta(position) => (position.x, position.y),
        };
        let wheel = WheelDelta { x, y, z: 0.0, mode: WheelMode::DeltaPixel };
        let point = DevicePoint::new(ui.mouse.x as f32, ui.mouse.y as f32).into();
        ui.webview.notify_input_event(InputEvent::Wheel(WheelEvent::new(wheel, point)));
    }

    fn send_key(ui: &UiWindow, key: &WinitKey, state: ElementState) {
        let mapped = match key {
            WinitKey::Character(value) => Some(ServoKey::Character(value.to_string())),
            WinitKey::Named(WinitNamedKey::Space) => Some(ServoKey::Character(" ".to_owned())),
            WinitKey::Named(value) => named_key(*value).map(ServoKey::Named),
            _ => None,
        };
        if let Some(key) = mapped {
            let state = if state == ElementState::Pressed { KeyState::Down } else { KeyState::Up };
            ui.webview.notify_input_event(InputEvent::Keyboard(KeyboardEvent::from_state_and_key(state, key)));
        }
    }
}

impl ApplicationHandler<()> for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.ui.is_some() { return; }
        self.collect_monitors(event_loop);
        if let Err(error) = self.create_ui(event_loop) {
            eprintln!("Aura: startup failed: {error}");
            event_loop.exit();
            return;
        }
        self.reconcile_wallpapers(event_loop);
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, _: ()) {
        if let Some(ui) = &self.ui { ui._servo.spin_event_loop(); }
        self.reconcile_wallpapers(event_loop);
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, window_id: WindowId, event: WindowEvent) {
        if let Some(ui) = self.ui.as_mut().filter(|ui| ui.window.id() == window_id) {
            match event {
                WindowEvent::CloseRequested => event_loop.exit(),
                WindowEvent::Resized(size) => {
                    if size.width > 0 && size.height > 0 {
                        ui.webview.resize(size);
                        ui.window.request_redraw();
                    }
                }
                WindowEvent::CursorMoved { position, .. } => {
                    ui.mouse = position;
                    Self::send_mouse_move(ui, position);
                }
                WindowEvent::MouseInput { state, button, .. } => Self::send_mouse_button(ui, button, state),
                WindowEvent::MouseWheel { delta, .. } => Self::send_mouse_wheel(ui, delta),
                WindowEvent::KeyboardInput { event, .. } => Self::send_key(ui, &event.logical_key, event.state),
                WindowEvent::Focused(true) => ui.webview.focus(),
                WindowEvent::Focused(false) => ui.webview.blur(),
                WindowEvent::RedrawRequested => Self::draw_ui(ui),
                _ => {}
            }
            return;
        }

        if matches!(&event, WindowEvent::CloseRequested) {
            self.wallpaper_windows.remove(&window_id);
            self.wallpaper_monitors.remove(&window_id);
            return;
        }

        if let Some(surface) = self.wallpaper_windows.get_mut(&window_id) {
            match event {
                WindowEvent::Resized(size) if size.width > 0 && size.height > 0 => {
                    surface.window.request_redraw();
                }
                WindowEvent::RedrawRequested => {
                    let paused = self.shared.lock().map(|state| state.settings.paused).unwrap_or(false);
                    if let Some(renderer) = &self.renderer { renderer.render(surface, paused); }
                }
                _ => {}
            }
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        let (fps, paused) = self.shared.lock().map(|state| (state.settings.fps, state.settings.paused)).unwrap_or((30, false));
        if paused || self.wallpaper_windows.is_empty() {
            event_loop.set_control_flow(ControlFlow::Wait);
            return;
        }

        let frame_time = Duration::from_secs_f64(1.0 / fps.clamp(15, 60) as f64);
        let now = Instant::now();
        if now.duration_since(self.last_tick) >= frame_time {
            for surface in self.wallpaper_windows.values() { surface.window.request_redraw(); }
            self.last_tick = now;
        }
        event_loop.set_control_flow(ControlFlow::WaitUntil(self.last_tick + frame_time));
    }
}

fn named_key(key: WinitNamedKey) -> Option<ServoNamedKey> {
    Some(match key {
        WinitNamedKey::Enter => ServoNamedKey::Enter,
        WinitNamedKey::Tab => ServoNamedKey::Tab,
        WinitNamedKey::Backspace => ServoNamedKey::Backspace,
        WinitNamedKey::Delete => ServoNamedKey::Delete,
        WinitNamedKey::Escape => ServoNamedKey::Escape,
        WinitNamedKey::ArrowDown => ServoNamedKey::ArrowDown,
        WinitNamedKey::ArrowLeft => ServoNamedKey::ArrowLeft,
        WinitNamedKey::ArrowRight => ServoNamedKey::ArrowRight,
        WinitNamedKey::ArrowUp => ServoNamedKey::ArrowUp,
        WinitNamedKey::Home => ServoNamedKey::Home,
        WinitNamedKey::End => ServoNamedKey::End,
        WinitNamedKey::PageDown => ServoNamedKey::PageDown,
        WinitNamedKey::PageUp => ServoNamedKey::PageUp,
        _ => return None,
    })
}

fn app_root() -> PathBuf {
    if let Ok(executable) = std::env::current_exe() {
        if let Some(directory) = executable.parent() {
            let resources = directory.join("resources");
            if resources.join("ui").is_dir() && resources.join("wallpapers").is_dir() {
                return resources;
            }
        }
    }
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn main() {
    let root = app_root();
    let config_dir = dirs::config_dir().unwrap_or_else(|| root.clone()).join("AuraWallpapers");
    let settings = Settings::load(&config_dir);
    let packages: Vec<WallpaperPackage> = scan(&root.join("wallpapers"));
    let shared = Arc::new(Mutex::new(AppState {
        config_dir,
        packages,
        monitors: Vec::new(),
        settings,
    }));

    let event_loop = EventLoop::<()>::with_user_event().build().expect("Could not create the native event loop");
    event_loop.set_control_flow(ControlFlow::Wait);
    let proxy = event_loop.create_proxy();
    let mut app = App::new(proxy, root, shared);
    if let Err(error) = event_loop.run_app(&mut app) {
        eprintln!("Aura: event loop stopped: {error}");
    }
}
