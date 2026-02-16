use glyphon::{
    Attrs, Buffer, Cache, Color, Family, FontSystem, Metrics, Resolution, Shaping, SwashCache,
    TextArea, TextAtlas, TextBounds, TextRenderer, Viewport,
};

use sim_editor::camera::Camera;
use sim_editor::grid;

/// Font size in logical pixels for the scale label.
const FONT_SIZE: f32 = 14.0;
/// Line height in logical pixels for the scale label.
const LINE_HEIGHT: f32 = 18.0;
/// Font size for the smaller grid label.
const GRID_FONT_SIZE: f32 = 11.0;
/// Line height for the smaller grid label.
const GRID_LINE_HEIGHT: f32 = 14.0;

/// Scale bar left edge in logical pixels (must match grid.wgsl).
const BAR_LEFT_PX: f32 = 32.0;
/// Scale bar vertical center from screen bottom (must match grid.wgsl).
const BAR_BOTTOM_OFFSET_PX: f32 = 40.0;
/// Horizontal gap between scale bar right edge and scale label.
const LABEL_GAP_PX: f32 = 8.0;
/// Vertical offset of the grid label below the scale bar.
const GRID_LABEL_BELOW_PX: f32 = 6.0;

/// Scale label color: light gray at 75% opacity.
const SCALE_LABEL_COLOR: Color = Color::rgba(224, 224, 224, 191);
/// Grid label color: light gray at 20% opacity.
const GRID_LABEL_COLOR: Color = Color::rgba(224, 224, 224, 51);

/// Font family for all overlay text. Falls back to system monospace
/// if Fira Code is not installed.
const FONT_FAMILY: Family<'static> = Family::Name("Fira Code");

/// Status label font size.
const STATUS_FONT_SIZE: f32 = 14.0;
/// Status label line height.
const STATUS_LINE_HEIGHT: f32 = 18.0;
/// Status label position from top-left.
const STATUS_LEFT_PX: f32 = 12.0;
const STATUS_TOP_PX: f32 = 12.0;

/// Running indicator color: bright green.
const RUNNING_COLOR: Color = Color::rgba(100, 255, 100, 220);
/// Paused indicator color: dim gray.
const PAUSED_COLOR: Color = Color::rgba(180, 180, 180, 128);

/// Owns all glyphon state and provides a simple API for rendering
/// overlay text labels (scale label, grid spacing label, sim status).
pub struct TextOverlay {
    font_system: FontSystem,
    swash_cache: SwashCache,
    viewport: Viewport,
    atlas: TextAtlas,
    text_renderer: TextRenderer,
    scale_label: Buffer,
    grid_label: Buffer,
    status_label: Buffer,
}

impl TextOverlay {
    /// Initializes all glyphon state and creates text buffers.
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
    ) -> Self {
        let mut font_system = FontSystem::new();
        let swash_cache = SwashCache::new();
        let cache = Cache::new(device);
        let viewport = Viewport::new(device, &cache);
        let mut atlas = TextAtlas::new(device, queue, &cache, format);
        let text_renderer =
            TextRenderer::new(&mut atlas, device, wgpu::MultisampleState::default(), None);

        let scale_label = Buffer::new(&mut font_system, Metrics::new(FONT_SIZE, LINE_HEIGHT));
        let grid_label = Buffer::new(&mut font_system, Metrics::new(GRID_FONT_SIZE, GRID_LINE_HEIGHT));
        let status_label = Buffer::new(&mut font_system, Metrics::new(STATUS_FONT_SIZE, STATUS_LINE_HEIGHT));

        Self {
            font_system,
            swash_cache,
            viewport,
            atlas,
            text_renderer,
            scale_label,
            grid_label,
            status_label,
        }
    }

    /// Updates text content and prepares glyphs for rendering.
    ///
    /// Places the scale label ("1 mm") to the right of the scale bar,
    /// and the grid label ("grid: 100 μm") below it.
    pub fn update(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        camera: &Camera,
        sim_running: bool,
    ) {
        let width = camera.screen_width as u32;
        let height = camera.screen_height as u32;
        self.viewport.update(queue, Resolution { width, height });

        let (minor_m, major_m) = grid::compute_grid_spacing(camera.zoom);
        let scale_bar_width_px = (major_m * camera.zoom) as f32;
        let attrs = Attrs::new().family(FONT_FAMILY);

        // Scale label: "1 mm" — right of the scale bar
        let scale_text = grid::format_length(major_m);
        self.scale_label
            .set_text(&mut self.font_system, &scale_text, &attrs, Shaping::Basic, None);
        self.scale_label
            .set_size(&mut self.font_system, Some(200.0), Some(LINE_HEIGHT));

        // Grid label: "grid: 100 μm" — below the scale bar
        let grid_text = grid::format_grid_spacing(minor_m);
        self.grid_label
            .set_text(&mut self.font_system, &grid_text, &attrs, Shaping::Basic, None);
        self.grid_label
            .set_size(&mut self.font_system, Some(200.0), Some(GRID_LINE_HEIGHT));

        // Status label
        let status_text = if sim_running { "RUNNING" } else { "PAUSED" };
        self.status_label.set_text(
            &mut self.font_system,
            status_text,
            &attrs,
            Shaping::Basic,
            None,
        );
        self.status_label.set_size(
            &mut self.font_system,
            Some(200.0),
            Some(STATUS_LINE_HEIGHT),
        );

        let screen_w = camera.screen_width as f32;
        let screen_h = camera.screen_height as f32;
        let bar_y = screen_h - BAR_BOTTOM_OFFSET_PX;

        let bounds = TextBounds {
            left: 0,
            top: 0,
            right: screen_w as i32,
            bottom: screen_h as i32,
        };

        let status_color = if sim_running { RUNNING_COLOR } else { PAUSED_COLOR };

        let text_areas = [
            TextArea {
                buffer: &self.scale_label,
                left: BAR_LEFT_PX + scale_bar_width_px + LABEL_GAP_PX,
                // Vertically center on the bar line
                top: bar_y - LINE_HEIGHT / 2.0,
                scale: 1.0,
                bounds,
                default_color: SCALE_LABEL_COLOR,
                custom_glyphs: &[],
            },
            TextArea {
                buffer: &self.grid_label,
                left: BAR_LEFT_PX,
                top: bar_y + GRID_LABEL_BELOW_PX,
                scale: 1.0,
                bounds,
                default_color: GRID_LABEL_COLOR,
                custom_glyphs: &[],
            },
            TextArea {
                buffer: &self.status_label,
                left: STATUS_LEFT_PX,
                top: STATUS_TOP_PX,
                scale: 1.0,
                bounds,
                default_color: status_color,
                custom_glyphs: &[],
            },
        ];

        self.text_renderer
            .prepare(
                device,
                queue,
                &mut self.font_system,
                &mut self.atlas,
                &self.viewport,
                text_areas,
                &mut self.swash_cache,
            )
            .expect("failed to prepare text");
    }

    /// Draws text into an existing render pass. Must be called after `update`.
    pub fn render<'pass>(
        &'pass self,
        render_pass: &mut wgpu::RenderPass<'pass>,
    ) {
        self.text_renderer
            .render(&self.atlas, &self.viewport, render_pass)
            .expect("failed to render text");
    }

    /// Reclaims unused atlas space. Call once per frame after rendering.
    pub fn trim(&mut self) {
        self.atlas.trim();
    }
}
