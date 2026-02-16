// Grid dots + scale bar drawn entirely in the fragment shader.
//
// Scale-agnostic: works from galaxy scale to sub-nanometer.
// All inputs are in screen pixels — no world coordinates touch the GPU.
//
// Two dot tiers: minor (small, faint) and major (bigger, brighter).
// Uses [1, 2, 5] × 10^n bases with major = 10× minor.

struct GridUniforms {
    minor_offset_px: vec2<f32>,
    major_offset_px: vec2<f32>,
    minor_spacing_px: f32,
    major_spacing_px: f32,
    minor_radius_px: f32,
    major_radius_px: f32,
    screen_size: vec2<f32>,
    scale_bar_width_px: f32,
    _pad: f32,
};

@group(0) @binding(0)
var<uniform> u: GridUniforms;

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) clip_pos: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) idx: u32) -> VertexOutput {
    var out: VertexOutput;
    let x = f32(i32(idx) / 2) * 4.0 - 1.0;
    let y = f32(i32(idx) % 2) * 4.0 - 1.0;
    out.position = vec4<f32>(x, y, 0.0, 1.0);
    out.clip_pos = vec2<f32>(x, y);
    return out;
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    let screen_px = vec2<f32>(
        (in.clip_pos.x + 1.0) * 0.5 * u.screen_size.x,
        (1.0 - in.clip_pos.y) * 0.5 * u.screen_size.y,
    );

    // ── Scale bar (bottom-left corner) ──────────────────
    // Horizontal bar with tick marks at each end, fixed position.
    let bar_left = 32.0;
    let bar_y = u.screen_size.y - 40.0;
    let bar_right = bar_left + u.scale_bar_width_px;
    let bar_color = vec4<f32>(0.88, 0.88, 0.88, 0.7);

    // Horizontal bar (2px thick)
    if screen_px.x >= bar_left && screen_px.x <= bar_right &&
       screen_px.y >= bar_y - 1.0 && screen_px.y <= bar_y + 1.0 {
        return bar_color;
    }
    // Left tick (1px wide, 8px tall, centered on bar)
    if screen_px.x >= bar_left && screen_px.x <= bar_left + 1.0 &&
       screen_px.y >= bar_y - 4.0 && screen_px.y <= bar_y + 4.0 {
        return bar_color;
    }
    // Right tick
    if screen_px.x >= bar_right - 1.0 && screen_px.x <= bar_right &&
       screen_px.y >= bar_y - 4.0 && screen_px.y <= bar_y + 4.0 {
        return bar_color;
    }

    // ── Grid dots (two tiers, pixel-space only) ────────

    // Major grid: bigger, brighter
    let rel_major = (screen_px - u.major_offset_px) / u.major_spacing_px;
    let cell_major = rel_major - round(rel_major);
    let dist_major = length(cell_major * u.major_spacing_px);

    if dist_major < u.major_radius_px {
        let alpha = 1.0 - smoothstep(u.major_radius_px * 0.6, u.major_radius_px, dist_major);
        return vec4<f32>(1.0, 1.0, 1.0, 0.35 * alpha);
    }

    // Minor grid: smaller, fainter
    let rel_minor = (screen_px - u.minor_offset_px) / u.minor_spacing_px;
    let cell_minor = rel_minor - round(rel_minor);
    let dist_minor = length(cell_minor * u.minor_spacing_px);

    if dist_minor < u.minor_radius_px {
        let alpha = 1.0 - smoothstep(u.minor_radius_px * 0.5, u.minor_radius_px, dist_minor);
        return vec4<f32>(1.0, 1.0, 1.0, 0.12 * alpha);
    }

    discard;
}
