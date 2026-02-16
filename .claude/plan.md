# Plan: Minimal wgpu Visual Simulator

## Goal
A native window (Metal on macOS via wgpu) showing an interactive grid where you can draw wires. No simulation integration yet — just the visual foundation.

## New Crate: `sim-ui`

Add `crates/sim-ui` to the workspace. This is a binary crate.

### Dependencies
```toml
wgpu = "28.0"
winit = "0.30"
pollster = "0.3"
env_logger = "0.10"
log = "0.4"
bytemuck = { version = "1", features = ["derive"] }  # for vertex buffer casting
sim-core = { path = "../sim-core" }
```

## Architecture

```
crates/sim-ui/
  src/
    main.rs         — App struct, ApplicationHandler impl, event loop
    renderer.rs     — wgpu State: device, surface, pipelines, render()
    camera.rs       — 2D pan/zoom camera (world coords ↔ screen coords)
    grid.rs         — dynamic grid generation (snaps to scale: nm/μm/mm)
    shaders/
      grid.wgsl     — vertex + fragment shader for grid lines
```

## What Gets Built (Step by Step)

### Step 1: Window + clear color
- `main.rs`: App struct with `ApplicationHandler` trait (winit 0.30 pattern)
- `renderer.rs`: wgpu State — device, queue, surface, config
- Opens a window, clears to dark gray each frame
- **Test**: it compiles and runs without crashing

### Step 2: 2D Camera with pan/zoom
- `camera.rs`: stores offset (pan) and zoom level
- Mouse drag → pan, scroll wheel → zoom (toward cursor)
- Produces a view matrix / transform that maps world coordinates (meters) to screen pixels
- Camera feeds a uniform buffer to the GPU

### Step 3: Dynamic grid
- `grid.rs`: generates grid line vertices based on camera zoom level
- Grid spacing snaps to powers of 10 aligned to Length units:
  - Zoomed way in → 1nm grid lines, 10nm major lines
  - Medium zoom → 1μm grid, 10μm major
  - Zoomed out → 1mm grid, 10mm major
- Minor lines thin + faint, major lines thicker + brighter
- Scale legend in corner: "Grid: 1μm" text (text rendering deferred — just grid lines first)
- `shaders/grid.wgsl`: simple line shader, takes camera uniform

### Step 4: Wire drawing interaction (stub)
- Left click → place a node (stored as world-space Position)
- Click again → draws a wire between previous and current node
- Scroll while hovering a wire → adjusts wire width
- Wires rendered as thick colored lines (simple quad-expanded lines)
- No simulation yet — just visual placement

## What We Do NOT Build Yet
- Text rendering (scale legend text) — needs glyphon or similar, adds complexity
- Simulation integration — wires don't feed into sim-core yet
- Voltage gradient coloring — needs simulation results first
- Wire multi-point paths — start with simple A→B segments

## Key Decisions
- **winit 0.30**: `ApplicationHandler` trait, window created in `resumed()`
- **wgpu 28.0**: native Metal backend on macOS
- **`Arc<Window>`**: required for `Surface<'static>` lifetime
- **`pollster::block_on`**: for async wgpu init inside `resumed()`
- **Camera uniform**: a 4x4 matrix (or simpler 2D: scale + offset) pushed as a uniform buffer each frame
- **Grid as geometry**: generate line vertices CPU-side each frame when zoom changes, upload to vertex buffer. Simple and correct first — GPU procedural grid can come later.
