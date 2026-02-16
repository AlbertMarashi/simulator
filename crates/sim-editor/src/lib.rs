pub mod camera;
pub mod editor;
pub mod grid;
pub mod snapping;
pub mod wire_geometry;

/// Grid dot + scale bar shader (WGSL).
pub const GRID_SHADER_WGSL: &str = include_str!("shaders/grid.wgsl");

/// Wire line-segment shader (WGSL).
pub const WIRE_SHADER_WGSL: &str = include_str!("shaders/wire.wgsl");
