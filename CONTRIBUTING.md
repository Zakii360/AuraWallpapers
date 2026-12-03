# Contributing a wallpaper

Aura's desktop wallpapers are native WGSL scenes. HTML, CSS and JavaScript files are not loaded as wallpaper renderers.

1. Add a directory under `wallpapers/` with `wallpaper.json` and a local preview image.
2. Use `"renderer": "wgpu"` and choose one of the scene IDs currently supported by the native renderer: `aurora`, `event-horizon`, `silk-cascade` or `rainline`.
3. Set default effect values in the manifest. Supported values are `speed`, `intensity`, `glow`, `vignette`, `grain`, `particles` and `rain`.
4. For a new visual scene, add its shader branch to `src/wallpaper.wgsl`, add its scene ID to `src/library.rs`, and map that ID in `src/renderer.rs`.
5. Build on Linux and Windows before opening a pull request. The native CI workflow checks both targets.

Keep shaders self-contained and avoid runtime network requests. Aura should be able to render installed wallpapers offline.
