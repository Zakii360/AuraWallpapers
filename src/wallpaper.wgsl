struct Globals {
    resolution: vec2<f32>,
    time: f32,
    scene: f32,
    intensity: f32,
    speed: f32,
    vignette: f32,
    grain: f32,
    rain: f32,
    particles: f32,
    glow: f32,
    padding: f32,
};

@group(0) @binding(0) var<uniform> globals: Globals;

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) index: u32) -> VertexOutput {
    var points = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>(3.0, -1.0),
        vec2<f32>(-1.0, 3.0)
    );
    var output: VertexOutput;
    output.position = vec4<f32>(points[index], 0.0, 1.0);
    return output;
}

fn hash21(p: vec2<f32>) -> f32 {
    let q = fract(vec3<f32>(p.xyx) * 0.1031);
    let r = q + vec3<f32>(dot(q, q.yzx + vec3<f32>(33.33)));
    return fract((r.x + r.y) * r.z);
}

fn noise(p: vec2<f32>) -> f32 {
    let cell = floor(p);
    let local = fract(p);
    let blend = local * local * (vec2<f32>(3.0) - 2.0 * local);
    let a = hash21(cell);
    let b = hash21(cell + vec2<f32>(1.0, 0.0));
    let c = hash21(cell + vec2<f32>(0.0, 1.0));
    let d = hash21(cell + vec2<f32>(1.0, 1.0));
    return mix(mix(a, b, blend.x), mix(c, d, blend.x), blend.y);
}

fn fbm(p_in: vec2<f32>) -> f32 {
    var p = p_in;
    var value = 0.0;
    var amplitude = 0.5;
    for (var octave = 0u; octave < 5u; octave = octave + 1u) {
        value += noise(p) * amplitude;
        p = p * 2.03 + vec2<f32>(13.7, 7.1);
        amplitude *= 0.48;
    }
    return value;
}

fn palette(t: f32, a: vec3<f32>, b: vec3<f32>, c: vec3<f32>, d: vec3<f32>) -> vec3<f32> {
    return a + b * cos(6.2831853 * (c * t + d));
}

fn aurora(uv: vec2<f32>, aspect: f32, time: f32) -> vec3<f32> {
    let p = vec2<f32>(uv.x * aspect, uv.y);
    let horizon = 0.55;
    var color = mix(vec3<f32>(0.012, 0.025, 0.075), vec3<f32>(0.025, 0.065, 0.105), smoothstep(0.0, 0.78, uv.y));
    let stars_uv = uv * vec2<f32>(170.0, 100.0);
    let star_cell = floor(stars_uv);
    let star = hash21(star_cell);
    let star_point = fract(stars_uv) - 0.5;
    let star_size = 0.025 + hash21(star_cell + vec2<f32>(8.2)) * 0.035;
    let star_glow = (1.0 - smoothstep(star_size, star_size + 0.02, length(star_point))) * step(0.994, star);
    color += vec3<f32>(0.60, 0.78, 1.0) * star_glow * 0.9;

    let drift = time * 0.035;
    let warp = fbm(vec2<f32>(p.x * 2.6 + drift, p.y * 3.3 - drift * 0.4));
    let ribbon = sin(p.x * 4.0 + warp * 5.2 + time * 0.18) * 0.08;
    let curtain_y = 0.31 + ribbon + (warp - 0.5) * 0.22;
    let curtain = exp(-pow((uv.y - curtain_y) * 8.5, 2.0));
    let veil = exp(-pow((uv.y - curtain_y - 0.09) * 13.0, 2.0)) * 0.55;
    let fold = 0.5 + 0.5 * sin(p.x * 9.0 + warp * 7.0 - time * 0.32);
    let aurora_color = mix(vec3<f32>(0.03, 0.65, 0.48), vec3<f32>(0.32, 0.38, 0.95), smoothstep(0.25, 0.85, fold));
    color += aurora_color * (curtain + veil) * (0.55 + warp * 0.65);
    color += vec3<f32>(0.19, 0.70, 0.65) * pow(max(curtain, 0.0), 2.5) * 0.7;

    let ridge_noise = fbm(vec2<f32>(uv.x * 7.0, 3.0));
    let ridge = 0.72 + ridge_noise * 0.12 + 0.035 * sin(uv.x * 18.0);
    let mountains = smoothstep(ridge - 0.008, ridge + 0.008, uv.y);
    color = mix(color, vec3<f32>(0.006, 0.016, 0.028), mountains);
    let water_y = 0.84;
    if uv.y > water_y {
        let reflection_y = (uv.y - water_y) / (1.0 - water_y);
        let shimmer = fbm(vec2<f32>(uv.x * 32.0 + time * 0.15, reflection_y * 42.0));
        let reflection = exp(-reflection_y * 3.0) * (0.3 + shimmer * 0.7);
        color += aurora_color * reflection * 0.13;
        color *= 1.0 - reflection_y * 0.42;
    }
    return color;
}

fn event_horizon(uv: vec2<f32>, aspect: f32, time: f32) -> vec3<f32> {
    let p = (uv - vec2<f32>(0.5, 0.48)) * vec2<f32>(aspect, 1.0);
    let radius = length(p);
    let angle = atan2(p.y, p.x);
    let disk_y = abs(p.y + sin(angle * 2.0 + time * 0.17) * 0.012);
    let disk_radius = length(vec2<f32>(p.x, disk_y * 1.5));
    let distortion = noise(vec2<f32>(angle * 4.0, time * 0.13 + disk_radius * 16.0));
    let disk = exp(-pow((disk_radius - 0.32 - distortion * 0.018) * 21.0, 2.0));
    let inner = exp(-pow((radius - 0.205) * 95.0, 2.0));
    let outer = exp(-pow((radius - 0.39) * 18.0, 2.0));
    let rotation = 0.5 + 0.5 * sin(angle * 3.0 + time * 0.72 + distortion * 5.0);
    let disk_color = palette(rotation, vec3<f32>(0.9, 0.24, 0.04), vec3<f32>(0.45, 0.34, 0.12), vec3<f32>(1.0, 0.7, 0.4), vec3<f32>(0.0, 0.12, 0.28));
    let glow = exp(-radius * 5.0) * 0.09;
    var color = vec3<f32>(0.002, 0.004, 0.012) + vec3<f32>(0.05, 0.14, 0.29) * glow;
    color += disk_color * disk * (0.75 + rotation * 1.2);
    color += vec3<f32>(1.0, 0.64, 0.32) * inner * 1.55;
    color += vec3<f32>(0.34, 0.62, 1.0) * outer * 0.2;
    color *= 1.0 - smoothstep(0.42, 0.9, radius) * 0.7;
    return color;
}

fn silk_cascade(uv: vec2<f32>, aspect: f32, time: f32) -> vec3<f32> {
    let p = vec2<f32>(uv.x * aspect, uv.y);
    let drift = time * 0.16;
    let warp = fbm(p * vec2<f32>(2.8, 4.0) + vec2<f32>(drift, -drift * 0.55));
    let fold_a = sin(p.x * 5.2 + sin(p.y * 5.0 + drift) * 1.7 + warp * 3.3);
    let fold_b = sin(p.x * 10.6 - p.y * 4.8 + drift * 0.8 + warp * 2.1);
    let folds = fold_a * 0.56 + fold_b * 0.22 + warp * 0.9;
    let ridge = pow(max(0.0, 1.0 - abs(folds)), 5.0);
    let shade = 0.5 + 0.5 * folds;
    let base = palette(shade + warp * 0.15, vec3<f32>(0.025, 0.05, 0.13), vec3<f32>(0.16, 0.24, 0.33), vec3<f32>(1.0, 0.9, 0.8), vec3<f32>(0.58, 0.71, 0.88));
    let specular = pow(max(0.0, ridge + 0.08 * sin(p.x * 18.0 + time * 0.4)), 2.8);
    let reflection = 0.5 + 0.5 * sin(p.y * 13.0 + folds * 2.0 + time * 0.18);
    return base * (0.55 + shade * 0.5) + vec3<f32>(0.38, 0.69, 0.88) * specular * 0.85 + vec3<f32>(0.18, 0.35, 0.52) * reflection * 0.12;
}

fn rainline(uv: vec2<f32>, aspect: f32, time: f32) -> vec3<f32> {
    let x = uv.x * aspect;
    let y = uv.y;
    var color = mix(vec3<f32>(0.018, 0.026, 0.058), vec3<f32>(0.13, 0.13, 0.22), smoothstep(0.08, 0.88, y));
    let skyline_cell = floor(x * 11.0);
    let building_height = 0.2 + hash21(vec2<f32>(skyline_cell, 3.0)) * 0.32;
    let windows_y = fract((y * 24.0) + hash21(vec2<f32>(skyline_cell, 8.0)));
    let window_x = fract(x * 42.0);
    let windows_lit = step(0.74, hash21(vec2<f32>(floor(x * 42.0), floor(y * 24.0)))) * step(0.16, windows_y) * step(windows_y, 0.76);
    let building = step(y, building_height);
    color = mix(color, vec3<f32>(0.018, 0.025, 0.045), building);
    color += vec3<f32>(0.9, 0.52, 0.22) * windows_lit * building * 0.75;

    let reflection_y = smoothstep(0.67, 0.97, y);
    let reflection_noise = noise(vec2<f32>(x * 26.0, y * 10.0 + time * 0.08));
    color += vec3<f32>(0.07, 0.32, 0.52) * reflection_y * reflection_noise * 0.55;
    let rain_uv = vec2<f32>(x * 52.0, y * 2.8 - time * 0.9);
    let streak = pow(1.0 - abs(fract(rain_uv.x + noise(floor(rain_uv) + vec2<f32>(1.0)) * 0.5) - 0.5), 24.0);
    let rain_mask = step(0.88, hash21(floor(rain_uv))) * streak;
    color += vec3<f32>(0.4, 0.68, 0.9) * rain_mask * 0.24;

    let bokeh_grid = floor(uv * vec2<f32>(16.0, 9.0));
    let bokeh_seed = hash21(bokeh_grid);
    let bokeh_pos = fract(uv * vec2<f32>(16.0, 9.0)) - vec2<f32>(0.5);
    let bokeh_size = 0.08 + bokeh_seed * 0.15;
    let bokeh = (1.0 - smoothstep(bokeh_size, bokeh_size + 0.05, length(bokeh_pos))) * step(0.965, bokeh_seed);
    color += mix(vec3<f32>(0.9, 0.34, 0.13), vec3<f32>(0.15, 0.5, 0.84), bokeh_seed) * bokeh * 0.65;
    return color;
}

fn effect_particles(uv: vec2<f32>, time: f32) -> f32 {
    let grid = floor(uv * vec2<f32>(54.0, 31.0));
    let seed = hash21(grid);
    let phase = fract(time * (0.08 + seed * 0.18) + seed);
    let point = fract(uv * vec2<f32>(54.0, 31.0)) - vec2<f32>(0.5);
    let drift = vec2<f32>(sin(time * 0.14 + seed * 9.0) * 0.16, phase - 0.5);
    let distance = length(point - drift * 0.35);
    return (1.0 - smoothstep(0.012, 0.034, distance)) * step(0.965, seed) * (1.0 - phase) * 0.9;
}

@fragment
fn fs_main(@builtin(position) pixel: vec4<f32>) -> @location(0) vec4<f32> {
    let resolution = max(globals.resolution, vec2<f32>(1.0, 1.0));
    let uv = pixel.xy / resolution;
    let aspect = resolution.x / resolution.y;
    let time = globals.time * globals.speed;
    var color: vec3<f32>;

    if globals.scene < 0.5 {
        color = aurora(uv, aspect, time);
    } else if globals.scene < 1.5 {
        color = event_horizon(uv, aspect, time);
    } else if globals.scene < 2.5 {
        color = silk_cascade(uv, aspect, time);
    } else {
        color = rainline(uv, aspect, time);
    }

    let particle = effect_particles(uv, time * 0.8);
    color += vec3<f32>(0.48, 0.76, 0.92) * particle * globals.particles;
    let rain_streak = pow(1.0 - abs(fract(uv.x * 72.0 + noise(floor(uv * 72.0) + vec2<f32>(4.0)) + time * 0.26) - 0.5), 35.0);
    let rain_drop = step(0.91, hash21(floor(uv * vec2<f32>(72.0, 21.0)))) * rain_streak;
    color += vec3<f32>(0.42, 0.63, 0.82) * rain_drop * globals.rain * 0.38;

    let center = (uv - vec2<f32>(0.5)) * vec2<f32>(aspect, 1.0);
    let vignette = smoothstep(0.28, 1.05, length(center));
    color *= 1.0 - vignette * globals.vignette * 0.68;
    let luminance = dot(color, vec3<f32>(0.2126, 0.7152, 0.0722));
    let highlights = smoothstep(0.42, 1.0, luminance);
    color += color * highlights * globals.glow * 0.24;
    let grain = hash21(pixel.xy + vec2<f32>(fract(time * 10.0) * 91.0, 17.0)) - 0.5;
    color += vec3<f32>(grain * globals.grain * 0.12);
    color = max(color * globals.intensity, vec3<f32>(0.0));
    return vec4<f32>(color, 1.0);
}
