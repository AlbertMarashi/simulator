// Grid dots + scale bar drawn entirely in the fragment shader.
//
// A single full-screen triangle covers the viewport. The fragment shader
// converts each pixel to world-space, then checks proximity to the nearest
// minor and major grid points using round(). The scale bar is drawn by
// checking if the fragment is in the bar region at the bottom-left corner.

struct GridUniforms {
    scale: vec2<f32>,       // clip-to-world: (zoom * 2 / screen_w, zoom * 2 / screen_h)
    offset: vec2<f32>,      // clip-space offset of world origin
    minor_spacing: f32,     // minor grid spacing in meters
    major_spacing: f32,     // major grid spacing in meters (10x minor)
    minor_radius_px: f32,   // minor dot radius in logical pixels
    major_radius_px: f32,   // major dot radius in logical pixels
    screen_size: vec2<f32>, // viewport size in logical pixels
    scale_bar_width_px: f32, // width of the scale bar in logical pixels
    _pad: f32,
};

@group(0) @binding(0)
var<uniform> u: GridUniforms;

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) clip_pos: vec2<f32>,
};

// Full-screen triangle from vertex index — no vertex buffer needed.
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
    // Convert clip position to screen pixels (origin top-left, Y down)
    let screen_px = vec2<f32>(
        (in.clip_pos.x + 1.0) * 0.5 * u.screen_size.x,
        (1.0 - in.clip_pos.y) * 0.5 * u.screen_size.y,
    );

    // ── Scale bar (bottom-left corner) ──────────────────
    // Bar sits 24px from left, 28px from bottom. 2px thick, with
    // 8px tall tick marks at each end.
    let bar_left = 24.0;
    let bar_bottom = u.screen_size.y - 28.0;
    let bar_right = bar_left + u.scale_bar_width_px;
    let bar_y = bar_bottom;

    // Horizontal bar (2px thick)
    if screen_px.x >= bar_left && screen_px.x <= bar_right &&
       screen_px.y >= bar_y - 1.0 && screen_px.y <= bar_y + 1.0 {
        return vec4<f32>(0.88, 0.88, 0.88, 0.7);
    }

    // Left tick (1px wide, 8px tall, centered on bar)
    if screen_px.x >= bar_left && screen_px.x <= bar_left + 1.0 &&
       screen_px.y >= bar_y - 4.0 && screen_px.y <= bar_y + 4.0 {
        return vec4<f32>(0.88, 0.88, 0.88, 0.7);
    }

    // Right tick
    if screen_px.x >= bar_right - 1.0 && screen_px.x <= bar_right &&
       screen_px.y >= bar_y - 4.0 && screen_px.y <= bar_y + 4.0 {
        return vec4<f32>(0.88, 0.88, 0.88, 0.7);
    }

    // ── Grid dots ───────────────────────────────────────
    // Clip → world position
    let world = (in.clip_pos - u.offset) / u.scale;

    // Minor grid: distance to nearest grid point in pixel space
    let cell_minor = (world / u.minor_spacing) - round(world / u.minor_spacing);
    let offset_minor_px = cell_minor * u.minor_spacing * u.scale * u.screen_size * 0.5;
    let dist_minor = length(offset_minor_px);

    // Major grid
    let cell_major = (world / u.major_spacing) - round(world / u.major_spacing);
    let offset_major_px = cell_major * u.major_spacing * u.scale * u.screen_size * 0.5;
    let dist_major = length(offset_major_px);

    // Major dot: bigger, brighter
    if dist_major < u.major_radius_px {
        let alpha = 1.0 - smoothstep(u.major_radius_px * 0.6, u.major_radius_px, dist_major);
        return vec4<f32>(1.0, 1.0, 1.0, 0.35 * alpha);
    }

    // Minor dot: smaller, fainter
    if dist_minor < u.minor_radius_px {
        let alpha = 1.0 - smoothstep(u.minor_radius_px * 0.5, u.minor_radius_px, dist_minor);
        return vec4<f32>(1.0, 1.0, 1.0, 0.12 * alpha);
    }

    discard;
}
