use crate::camera::Camera;

/// GPU uniform data for the grid shader. Must match the `GridUniforms`
/// struct layout in `grid.wgsl` (std140 / 16-byte aligned).
///
/// All values are in screen pixels — the shader never touches world
/// coordinates. This avoids f32 precision issues at extreme zoom levels.
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct GridUniforms {
    pub minor_offset_px: [f32; 2],
    pub major_offset_px: [f32; 2],
    pub minor_spacing_px: f32,
    pub major_spacing_px: f32,
    pub minor_radius_px: f32,
    pub major_radius_px: f32,
    pub screen_size: [f32; 2],
    pub _pad0: f32,
    pub _pad1: f32,
}

/// Minor dot radius in logical pixels.
const MINOR_RADIUS_PX: f32 = 0.8;
/// Major dot radius in logical pixels.
const MAJOR_RADIUS_PX: f32 = 1.5;

/// Nice number bases for grid spacing (matches HTML mockup).
const NICE_BASES: [f64; 3] = [1.0, 2.5, 5.0];

/// Minimum acceptable spacing between minor dots in pixels.
const MIN_SPACING_PX: f64 = 20.0;
/// Maximum acceptable spacing between minor dots in pixels.
const MAX_SPACING_PX: f64 = 250.0;

/// Computes the minor and major grid spacing in meters for a given zoom.
///
/// Uses [1, 2, 5] × 10^n bases with major = 10× minor, matching the
/// HTML mockup exactly.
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
///
/// All world-to-pixel math happens here in f64. The shader receives only
/// pixel-space values, so it works at any zoom level without f32 precision
/// issues.
pub fn build_uniforms(camera: &Camera) -> GridUniforms {
    let (minor_m, major_m) = compute_grid_spacing(camera.zoom);

    let minor_spacing_px = minor_m * camera.zoom;
    let major_spacing_px = major_m * camera.zoom;

    let origin_sx = -camera.center_x * camera.zoom + camera.screen_width / 2.0;
    let origin_sy = camera.center_y * camera.zoom + camera.screen_height / 2.0;

    let minor_ox = origin_sx.rem_euclid(minor_spacing_px);
    let minor_oy = origin_sy.rem_euclid(minor_spacing_px);
    let major_ox = origin_sx.rem_euclid(major_spacing_px);
    let major_oy = origin_sy.rem_euclid(major_spacing_px);

    GridUniforms {
        minor_offset_px: [minor_ox as f32, minor_oy as f32],
        major_offset_px: [major_ox as f32, major_oy as f32],
        minor_spacing_px: minor_spacing_px as f32,
        major_spacing_px: major_spacing_px as f32,
        minor_radius_px: MINOR_RADIUS_PX,
        major_radius_px: MAJOR_RADIUS_PX,
        screen_size: [camera.screen_width as f32, camera.screen_height as f32],
        _pad0: 0.0,
        _pad1: 0.0,
    }
}

/// Unit scale thresholds for human-readable length formatting.
const UNIT_THRESHOLDS: [(f64, &str); 4] = [(1.0, "m"), (1e-3, "mm"), (1e-6, "μm"), (1e-9, "nm")];

/// Formats a length in meters using the most readable unit.
pub fn format_length(meters: f64) -> String {
    let abs = meters.abs();
    let (scale, unit) = UNIT_THRESHOLDS
        .iter()
        .find(|(threshold, _)| abs >= *threshold * 0.999)
        .copied()
        .unwrap_or((1e-9, "nm"));

    let value = meters / scale;
    let formatted = format!("{value:.2}");
    let trimmed = formatted.trim_end_matches('0').trim_end_matches('.');
    format!("{trimmed} {unit}")
}

/// Formats a grid spacing label like "grid: 100 μm".
pub fn format_grid_spacing(meters: f64) -> String {
    let label = format_length(meters);
    format!("grid: {label}")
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

    #[test]
    fn grid_offset_stays_within_spacing() {
        let mut camera = Camera::new(800.0, 600.0);
        for exp in [-2, 0, 3, 6, 9, 12] {
            camera.zoom = 10_f64.powi(exp);
            camera.center_x = 1.23456789e-7;
            camera.center_y = -9.87654321e-3;
            let u = build_uniforms(&camera);
            assert!(
                u.minor_offset_px[0] >= 0.0 && u.minor_offset_px[0] <= u.minor_spacing_px,
                "zoom=1e{exp}: minor_offset_x={}, spacing={}",
                u.minor_offset_px[0],
                u.minor_spacing_px
            );
            assert!(
                u.major_offset_px[0] >= 0.0 && u.major_offset_px[0] <= u.major_spacing_px,
                "zoom=1e{exp}: major_offset_x={}, spacing={}",
                u.major_offset_px[0],
                u.major_spacing_px
            );
        }
    }

    #[test]
    fn format_length_meters() {
        assert_eq!(format_length(1.0), "1 m");
        assert_eq!(format_length(2.5), "2.5 m");
    }

    #[test]
    fn format_length_millimeters() {
        assert_eq!(format_length(1e-3), "1 mm");
        assert_eq!(format_length(2.5e-3), "2.5 mm");
    }

    #[test]
    fn format_length_micrometers() {
        assert_eq!(format_length(1e-6), "1 μm");
        assert_eq!(format_length(2.5e-6), "2.5 μm");
    }

    #[test]
    fn format_length_nanometers() {
        assert_eq!(format_length(1e-9), "1 nm");
        assert_eq!(format_length(500e-9), "500 nm");
    }

    #[test]
    fn format_grid_spacing_label() {
        assert_eq!(format_grid_spacing(1e-4), "grid: 100 μm");
        assert_eq!(format_grid_spacing(1e-3), "grid: 1 mm");
    }
}
