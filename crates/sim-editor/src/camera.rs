/// A 2D camera that maps world coordinates (meters) to screen pixels.
///
/// Supports panning (mouse drag) and zooming toward a cursor position
/// (scroll wheel). Produces a GPU-friendly uniform for transforming
/// world coordinates to clip space.
///
/// # Coordinate systems
///
/// - **World space**: origin at (0,0), units in meters, Y points up.
/// - **Screen space**: origin at top-left, units in pixels, Y points down.
///
/// # Examples
///
/// ```
/// use sim_editor::camera::Camera;
///
/// let cam = Camera::new(800.0, 600.0);
/// let (sx, sy) = cam.world_to_screen(0.0, 0.0);
/// assert_eq!(sx, 400.0); // world origin → screen center
/// assert_eq!(sy, 300.0);
/// ```
pub struct Camera {
    /// World-space position at the center of the screen, in meters.
    pub center_x: f64,
    pub center_y: f64,
    /// Logical pixels per meter — how many logical screen pixels one meter occupies.
    pub zoom: f64,
    /// Viewport dimensions in logical pixels.
    pub screen_width: f64,
    pub screen_height: f64,
    /// HiDPI scale factor (physical pixels per logical pixel).
    pub scale_factor: f64,
}

/// Default zoom: 1,000,000 logical pixels per meter (1 logical pixel = 1 μm).
const DEFAULT_ZOOM: f64 = 1_000_000.0;
/// Minimum zoom: ~1 px = 10 m (fully zoomed out).
const MIN_ZOOM: f64 = 1e-2;
/// Maximum zoom: ~1 px = 0.1 nm (fully zoomed in).
const MAX_ZOOM: f64 = 1e13;

impl Camera {
    /// Creates a camera centered at the world origin with the given viewport size
    /// in logical pixels.
    pub fn new(screen_width: f64, screen_height: f64) -> Self {
        Self {
            center_x: 0.0,
            center_y: 0.0,
            zoom: DEFAULT_ZOOM,
            screen_width,
            screen_height,
            scale_factor: 1.0,
        }
    }

    /// Converts a world-space position (meters) to screen-space pixels.
    ///
    /// Screen origin is top-left. World Y points up, screen Y points down.
    pub fn world_to_screen(&self, world_x: f64, world_y: f64) -> (f64, f64) {
        let sx = (world_x - self.center_x) * self.zoom + self.screen_width / 2.0;
        let sy = -(world_y - self.center_y) * self.zoom + self.screen_height / 2.0;
        (sx, sy)
    }

    /// Converts screen-space pixels to world-space position (meters).
    pub fn screen_to_world(&self, screen_x: f64, screen_y: f64) -> (f64, f64) {
        let wx = (screen_x - self.screen_width / 2.0) / self.zoom + self.center_x;
        let wy = -(screen_y - self.screen_height / 2.0) / self.zoom + self.center_y;
        (wx, wy)
    }

    /// Pans the camera by a screen-space pixel delta.
    ///
    /// Dragging right moves the viewport right, which means the camera
    /// center moves left in world space.
    pub fn pan(&mut self, dx_pixels: f64, dy_pixels: f64) {
        self.center_x -= dx_pixels / self.zoom;
        // Screen Y is inverted relative to world Y
        self.center_y += dy_pixels / self.zoom;
    }

    /// Zooms toward a screen-space cursor position by the given factor.
    ///
    /// A factor > 1.0 zooms in, < 1.0 zooms out. The world point under
    /// the cursor stays fixed on screen.
    pub fn zoom_toward(&mut self, screen_x: f64, screen_y: f64, factor: f64) {
        // World point under cursor before zoom
        let (wx, wy) = self.screen_to_world(screen_x, screen_y);
        self.zoom = (self.zoom * factor).clamp(MIN_ZOOM, MAX_ZOOM);
        // World point under cursor after zoom (shifted because zoom changed)
        let (wx2, wy2) = self.screen_to_world(screen_x, screen_y);
        // Adjust center so the original world point stays under the cursor
        self.center_x -= wx2 - wx;
        self.center_y -= wy2 - wy;
    }

    /// Updates the viewport dimensions from physical pixel size and scale factor.
    /// Internally stores logical pixel dimensions for consistent coordinate math
    /// (winit cursor positions are in logical pixels).
    pub fn set_screen_size(&mut self, physical_width: f64, physical_height: f64, scale_factor: f64) {
        self.scale_factor = scale_factor;
        self.screen_width = physical_width / scale_factor;
        self.screen_height = physical_height / scale_factor;
    }

    /// Returns the camera transform parameters in f64 for CPU-side
    /// world-to-clip conversion.
    ///
    /// The transform is: `clip = vec2(world.x * sx + ox, world.y * sy + oy)`
    ///
    /// Both world Y and clip Y point up, so no negation is needed here.
    /// The Y flip only happens in the screen↔world conversions.
    ///
    /// Returns `(scale_x, scale_y, offset_x, offset_y)` — all in f64
    /// to avoid precision loss when world coordinates are very small
    /// (e.g. 2e-5 meters) and zoom is very large (e.g. 1e6 px/m).
    pub fn world_to_clip_transform(&self) -> (f64, f64, f64, f64) {
        // screen_width/height are in logical pixels, same units as zoom.
        // Clip space maps -1..1 across the viewport regardless of scale factor.
        let sx = self.zoom * 2.0 / self.screen_width;
        let sy = self.zoom * 2.0 / self.screen_height;
        let ox = -self.center_x * self.zoom * 2.0 / self.screen_width;
        let oy = -self.center_y * self.zoom * 2.0 / self.screen_height;
        (sx, sy, ox, oy)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EPSILON: f64 = 1e-10;

    fn approx_eq(a: f64, b: f64) -> bool {
        (a - b).abs() < EPSILON
    }

    #[test]
    fn world_to_screen_roundtrip() {
        let cam = Camera::new(800.0, 600.0);
        let (sx, sy) = cam.world_to_screen(0.001, -0.002);
        let (wx, wy) = cam.screen_to_world(sx, sy);
        assert!(approx_eq(wx, 0.001));
        assert!(approx_eq(wy, -0.002));
    }

    #[test]
    fn zoom_toward_keeps_cursor_world_point_fixed() {
        let mut cam = Camera::new(800.0, 600.0);
        let cursor = (200.0, 150.0);
        let (wx, wy) = cam.screen_to_world(cursor.0, cursor.1);
        cam.zoom_toward(cursor.0, cursor.1, 2.0);
        let (wx2, wy2) = cam.screen_to_world(cursor.0, cursor.1);
        assert!(approx_eq(wx, wx2));
        assert!(approx_eq(wy, wy2));
    }

    #[test]
    fn pan_preserves_point_under_cursor() {
        let mut cam = Camera::new(800.0, 600.0);
        let (wx, wy) = cam.screen_to_world(200.0, 150.0);
        cam.pan(50.0, 30.0);
        let (sx, sy) = cam.world_to_screen(wx, wy);
        assert!(approx_eq(sx, 250.0));
        assert!(approx_eq(sy, 180.0));
    }

    #[test]
    fn clip_transform_maps_center_to_origin() {
        let cam = Camera::new(800.0, 600.0);
        let (sx, sy, ox, oy) = cam.world_to_clip_transform();
        let clip_x = 0.0 * sx + ox;
        let clip_y = 0.0 * sy + oy;
        assert!(clip_x.abs() < 1e-10);
        assert!(clip_y.abs() < 1e-10);
    }

    #[test]
    fn clip_transform_maps_screen_edges() {
        let cam = Camera::new(800.0, 600.0);
        let (sx, sy, ox, oy) = cam.world_to_clip_transform();
        // Left edge of screen → world → clip should be -1
        let (wl, _) = cam.screen_to_world(0.0, 300.0);
        let clip_x = wl * sx + ox;
        assert!((clip_x - (-1.0)).abs() < 1e-10, "left clip_x = {clip_x}");
        // Top edge → clip should be +1
        let (_, wt) = cam.screen_to_world(400.0, 0.0);
        let clip_y = wt * sy + oy;
        assert!((clip_y - 1.0).abs() < 1e-10, "top clip_y = {clip_y}");
    }

    #[test]
    fn hidpi_set_screen_size_stores_logical_pixels() {
        let mut cam = Camera::new(800.0, 600.0);
        // Retina: 2560x1600 physical at 2x scale = 1280x800 logical
        cam.set_screen_size(2560.0, 1600.0, 2.0);
        assert!(approx_eq(cam.screen_width, 1280.0));
        assert!(approx_eq(cam.screen_height, 800.0));
        assert!(approx_eq(cam.scale_factor, 2.0));
    }
}
