use crate::camera::Camera;

/// GPU uniform data for the grid shader. Must match the `GridUniforms`
/// struct layout in `grid.wgsl` (std140 / 16-byte aligned).
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct GridUniforms {
    pub scale: [f32; 2],
    pub offset: [f32; 2],
    pub minor_spacing: f32,
    pub major_spacing: f32,
    pub minor_radius_px: f32,
    pub major_radius_px: f32,
    pub screen_size: [f32; 2],
    pub scale_bar_width_px: f32,
    pub _pad: f32,
}

/// Minor dot radius in logical pixels.
const MINOR_RADIUS_PX: f32 = 0.8;
/// Major dot radius in logical pixels.
const MAJOR_RADIUS_PX: f32 = 1.5;

/// Minimum acceptable spacing between dots in pixels.
const MIN_SPACING_PX: f64 = 20.0;
/// Maximum acceptable spacing between dots in pixels.
const MAX_SPACING_PX: f64 = 100.0;

/// Nice number bases for grid spacing (1-2-5 sequence).
const NICE_BASES: [f64; 3] = [1.0, 2.5, 5.0];

/// Computes the minor grid spacing in meters for a given zoom level.
///
/// Returns `(minor_spacing, major_spacing)` in meters. Major is always 10x minor.
pub fn compute_grid_spacing(zoom: f64) -> (f64, f64) {
    for exp in -12..6 {
        for &base in &NICE_BASES {
            let spacing_m = base * 10_f64.powi(exp);
            let spacing_px = spacing_m * zoom;
            if spacing_px >= MIN_SPACING_PX && spacing_px <= MAX_SPACING_PX {
                return (spacing_m, spacing_m * 10.0);
            }
        }
    }
    let fallback = 1e-3;
    (fallback, fallback * 10.0)
}

/// Builds the uniform buffer data for the grid shader from camera state.
pub fn build_uniforms(camera: &Camera) -> GridUniforms {
    let (minor, major) = compute_grid_spacing(camera.zoom);
    let (sx, sy, ox, oy) = camera.world_to_clip_transform();

    // Scale bar width = major grid spacing in logical pixels
    let scale_bar_width_px = (major * camera.zoom) as f32;

    GridUniforms {
        scale: [sx as f32, sy as f32],
        offset: [ox as f32, oy as f32],
        minor_spacing: minor as f32,
        major_spacing: major as f32,
        minor_radius_px: MINOR_RADIUS_PX,
        major_radius_px: MAJOR_RADIUS_PX,
        screen_size: [camera.screen_width as f32, camera.screen_height as f32],
        scale_bar_width_px,
        _pad: 0.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spacing_always_within_pixel_range() {
        for exp in -2..14 {
            let zoom = 10_f64.powi(exp);
            let (minor, major) = compute_grid_spacing(zoom);
            let px = minor * zoom;
            assert!(
                px >= MIN_SPACING_PX && px <= MAX_SPACING_PX,
                "zoom={zoom}: spacing={minor}m, {px}px"
            );
            let ratio = major / minor;
            assert!(
                (ratio - 10.0).abs() < 1e-6,
                "zoom={zoom}: major/minor = {ratio}"
            );
        }
    }
}
