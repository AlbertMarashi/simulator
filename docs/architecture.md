# Architecture

## Crate Structure

```
crates/
  sim-core/         — Pure Rust simulation engine. No GPU, no UI, no dependencies
                      beyond std. Fully deterministic, fully testable headless.
  sim-ui/           — Native wgpu visual interface (planned). Depends on sim-core.
```

The simulation engine is strictly decoupled from the renderer. This is intentional:
- sim-core can run headless for batch characterization, testing, CI
- sim-core can be compiled to WASM for a future browser version
- The renderer is a consumer of simulation state, not part of the simulation
- Multiple renderers could exist (wgpu native, WebGPU browser, TUI debug)

## sim-core Internals

### Modules

```
src/
  lib.rs              — crate root, re-exports public API
  primitives/
    node.rs           — NodeId (handle), Position (2D with Length), Node (fixed/floating)
    wire.rs           — Wire (crate-internal), Material (copper, aluminum, custom)
    circuit.rs        — Circuit: the simulation engine
  units/
    length.rs         — Length newtype (nm, μm, mm, cm, m)
    area.rs           — Area newtype (nm², μm², mm²)
```

### Data Flow

```
User creates:  Node (with Position) → NodeId
User connects: add_wire(NodeId, NodeId, Material, Area)
               ↓
Engine derives: wire length from node positions (Euclidean distance)
Engine derives: wire resistance = ρ × length / area
Engine derives: wire capacitance = c_per_m × length
Engine distributes: half of wire capacitance to each endpoint node
               ↓
User runs:     circuit.run(steps, dt)
               ↓
Per timestep:  for each wire: I = (Va - Vb) / R
               for each floating node: ΔV = (I_net × dt) / C
               ↓
User queries:  circuit.voltage(NodeId) → f64
```

### Simulation Method

Currently: **explicit Euler integration** with discrete timesteps.

- Simple, correct, easy to reason about
- Requires timestep << smallest RC time constant for stability
- Good enough for initial development and correctness verification
- Can be upgraded to implicit methods (backward Euler, trapezoidal) later for better stability

### Units System

All physical quantities use newtype wrappers over f64:
- Internal storage is always SI base units (meters, m²)
- Constructors provide ergonomic scale entry: `Length::nm(45.0)`, `Area::um2(1.0)`
- Type system prevents mixing up quantities: can't pass a Length where Area is expected
- `Length × Length = Area` works naturally via operator overloading
- New unit types (Time, Voltage, Current, Capacitance) will follow the same pattern

## sim-ui Architecture (Planned)

```
src/
  main.rs           — App struct, ApplicationHandler, event loop
  renderer.rs       — wgpu device/surface/pipelines, render()
  camera.rs         — 2D pan/zoom, world coords ↔ screen coords
  grid.rs           — dynamic scale-aware grid generation
  shaders/
    grid.wgsl       — grid line vertex/fragment shader
    wire.wgsl       — wire rendering with voltage gradient coloring
```

### Rendering Pipeline

```
Camera (pan/zoom state)
  → view transform uniform buffer
  → GPU

Grid generator (based on zoom level)
  → grid line vertices
  → vertex buffer → GPU

Circuit state (node positions, wire geometry, voltages)
  → wire vertices + per-vertex voltage color
  → vertex buffer → GPU

wgpu render pass:
  1. Clear to background
  2. Draw grid lines
  3. Draw wires
  4. Draw nodes
  (future: draw gate symbols, module boxes, selection highlights, etc.)
```

### Interaction Model

```
Mouse click  → place node / start wire / select element
Mouse drag   → pan camera (or move selected element)
Scroll wheel → zoom camera (or adjust wire width if drawing)
Keyboard     → delete selected, undo, material selector, etc.
```

All interaction produces commands that modify the Circuit. The renderer reads the Circuit state each frame. Clean separation — interaction never directly mutates GPU state.
