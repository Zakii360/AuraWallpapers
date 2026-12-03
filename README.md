# AuraWallpapers

AuraWallpapers is a native live-wallpaper app for Windows and Linux. Its control panel is embedded with Servo; desktop wallpapers are rendered directly by Rust and `wgpu`. Wallpaper scenes are WGSL shaders, not browser pages, WebView2 windows, or HTML animation layers.

## Runtime layout

```text
src/                  Rust application, local API, display integration and GPU renderer
src/wallpaper.wgsl    Native fragment shader for the built-in scenes and live effects
ui/                   Servo-rendered control panel
wallpapers/           Scene manifests and preview images
assets/               App icons and brand assets
.github/workflows/    Linux and Windows release builds
```

Aura keeps one Servo instance for the control panel and one shared native GPU device for its wallpaper surfaces. The local control API binds to `127.0.0.1` on an ephemeral port. No Electron runtime, Node.js process, Chromium, or WebView2 runtime is required.

## Built-in scenes

- **Northern Lights**: aurora veils, stars, mountain silhouettes and lake reflections.
- **Event Horizon**: a rotating accretion disk, photon ring and gravitational glow.
- **Silk Cascade**: animated folded surfaces with layered reflections and moving highlights.
- **Rain on Glass**: a night skyline, illuminated windows, bokeh and rain streaks.

The effect controls modify native shader uniforms while the wallpaper is running: motion speed, scene intensity, highlight glow, edge shading, film grain, floating particles and rain. Effects are rendered in the same GPU pass as the scene.

## Building locally

Rust stable is required. Servo is pinned to `0.2.0` to match the embedding spike used by Orbit Browser; update that pin deliberately and test it before changing versions.

### Linux

Install the system packages used by the CI build:

```sh
sudo apt update
sudo apt install -y clang cmake nasm pkg-config python3 wmctrl \
  libfontconfig1-dev libfreetype-dev libssl-dev libasound2-dev libpulse-dev \
  libx11-dev libx11-xcb-dev libxcb1-dev libxcb-render0-dev \
  libxcb-shape0-dev libxcb-xfixes0-dev libxrandr-dev libxdamage-dev \
  libxcomposite-dev libxi-dev libxkbcommon-dev libxkbcommon-x11-dev \
  libwayland-dev libegl1-mesa-dev libgl1-mesa-dev libgbm-dev \
  libvulkan-dev libdbus-1-dev libgtk-3-dev
cargo build --release
./target/release/aurawallpapers
```

On X11, Aura uses `wmctrl` to keep wallpaper windows below regular windows and off the taskbar. The Linux package list above includes it. Wayland compositors do not expose a universal desktop-layer API to ordinary clients, so the native renderer can open its borderless window but cannot promise to place it underneath desktop icons on every Wayland compositor.

### Windows

Install the Visual Studio C++ build tools, CMake, NASM and LLVM, then run:

```powershell
cargo build --release
.\target\release\aurawallpapers.exe
```

Aura uses the Windows WorkerW desktop layer to place wallpaper windows behind desktop icons.

## CI artifacts

`.github/workflows/build.yml` builds both targets on native runners and uploads ready-to-run archives:

- `AuraWallpapers-linux-x86_64.tar.gz`
- `AuraWallpapers-windows-x86_64.zip`

Each archive contains the executable and a `resources/` directory with the control panel, wallpapers and assets. On Linux, start it with `./run.sh`; on Windows, run `aurawallpapers.exe`.

## Wallpaper packages

A package is a directory under `wallpapers/` with a `wallpaper.json` manifest and a local preview image:

```json
{
  "id": "aurora",
  "name": "Northern Lights",
  "author": "AuraWallpapers",
  "version": "1.0.0",
  "renderer": "wgpu",
  "scene": "aurora",
  "preview": "preview.png",
  "description": "Aurora curtains above a mountain lake.",
  "category": "Atmospheric · Native shader",
  "effects": {
    "speed": 0.7,
    "intensity": 1.0,
    "glow": 0.5,
    "vignette": 0.25,
    "grain": 0.05,
    "particles": 0.2,
    "rain": 0.0
  }
}
```

At present, `scene` must be one of `aurora`, `event-horizon`, `silk-cascade` or `rainline`. The renderer intentionally ignores legacy HTML wallpaper packages. New scene implementations belong in `src/wallpaper.wgsl` and should use the uniform layout in `src/renderer.rs`.

## Lively reference

Lively Wallpaper was inspected as a reference for desktop wallpaper behavior and shader-based scenes. Its Shadertoy playback path uses its WebView2 player, while the rest of the wallpaper host is a Windows/.NET application, not a portable Rust effects library. That renderer would reintroduce the browser-based wallpaper path this migration removes. Aura therefore uses original WGSL scenes and effects; no Lively source is bundled. Lively is GPL-3.0, so review its license before copying or adapting any of its code.

## Platform notes

- Monitor assignments are independent. Apply the same scene to each display to clone it; spanning one scene over multiple displays is not implemented yet.
- The Servo control panel uses the software-rendering surface from the Orbit Servo spike. The wallpaper surfaces use the GPU renderer.
- Servo's embedding API is experimental and version-sensitive. The first native CI build is the definitive compile check for the pinned API on Windows and Linux.

## License and attribution

AuraWallpapers is distributed under **GNU Affero General Public License v3.0 only**. The Servo host follows the embedding approach in the supplied Orbit Browser `servo-spike/` source, which is also marked AGPL-3.0-only. Lively is used only as a feature reference; no Lively source code is included.
