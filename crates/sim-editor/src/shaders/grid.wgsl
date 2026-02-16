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
    _pad0: f32,
    _pad1: f32,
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
