# Design Ideas & Brainstorming

A collection of ideas discussed during early development. Not all of these are implemented — they represent the direction we're heading.

## Core Simulation Philosophy

### Everything Is a Wire

A resistor is just a wire made of a high-resistivity material. A carbon-film resistor is literally a thin film of carbon — same formula as a wire: `R = ρ × L / A`. There's no separate "resistor" primitive in the engine. You want a 1kΩ resistor? Use a wire with the right material and geometry.

This unification keeps the model simple: everything is nodes connected by physical wires with material properties.

### Geometry Drives Physics

Nothing is specified manually if it can be derived from the physical layout:

- **Wire length** → derived from the Euclidean distance between endpoint nodes
- **Wire resistance** → derived from length, cross-section area, and material resistivity
- **Wire capacitance** → derived from length and material's capacitance-per-meter
- **Node capacitance** → accumulated from half the capacitance of each connected wire

You draw it, the physics emerge. The visual layout IS the circuit definition.

### Multi-Scale Characterization & Caching

The key insight that makes this simulator feasible at scale:

1. Simulate a transistor-level gate once (full physics, slow)
2. Characterize it: "this input transition → this output transition in X nanoseconds with Y drive strength"
3. Cache that behavioral model as a lookup table
4. At the next level up, use the cached model instead of re-simulating the physics
5. Repeat: gates → modules → subsystems → full CPU

This is how real EDA flows work (SPICE → Liberty timing models → gate-level STA), but ours is visual, interactive, and async-first.

## Visual Interface Ideas

### Wire Drawing

- Click to place the start node of a wire
- Click again to add path points (multi-segment wires)
- Scroll wheel while drawing sets wire width (thicker = lower resistance)
- Wire width is visible — you can see the cross-section area

### Voltage Gradient Visualization

Wires should be colored with a position-based gradient showing:
- **Voltage level** at each point along the wire
- **Propagation delay** — how the signal "travels" through the wire over time
- **Resistance/capacitance effects** — a long thin wire visibly attenuates and delays signals

This makes the physics tangible. You can SEE that a longer wire is slower. You can SEE that a thicker wire carries more current.

### Dynamic Scale Grid

The grid adapts to your zoom level:
- Zoomed way in → nanometer grid, showing individual transistor features
- Medium zoom → micrometer grid, showing gate-level layout
- Zoomed out → millimeter grid, showing chip-level architecture

Grid snaps to powers of 10 aligned with physical units. Major grid lines are thicker/brighter. A legend in the corner shows the current scale.

### Hierarchical Module View

Each circuit module appears as a box with input/output nodes on its edges:
- The positions of the I/O nodes on the box correspond to where the internal circuitry's ports are
- Double-click to zoom into the module and see its internals
- Zoom out and it collapses back to a box with characterized behavior
- The external view doesn't need to know about the internals — just the I/O behavior

Think of it like a hardware description language (Veryl, Verilog) but visual and interactive.

## Async/Clockless Architecture Ideas

### Why Clockless?

Synchronous circuits waste energy clocking every flip-flop whether it has new data or not. Async circuits only switch when there's actual work to do. They're also:
- More power efficient (no clock tree)
- Naturally elastic (stages run at their own speed)
- Better EMI characteristics (no clock harmonics)
- Potentially faster (each stage runs at local speed, not worst-case global clock)

### Primitives We Need

- **Muller C-element** — output transitions only when ALL inputs have transitioned. The fundamental async primitive.
- **Dual-rail encoding** — each bit represented by two wires (true/false). Valid data = exactly one wire high. Null/spacer = both low.
- **Req-Ack handshaking** — sender asserts request, receiver processes and asserts acknowledge, sender drops request, receiver drops acknowledge. Four-phase protocol.
- **Completion detection** — combinational logic that detects when all outputs of a stage have become valid.
- **Toggle element** — alternates between two outputs on each input transition.
- **MUTEX / Arbiter** — resolves metastability when two async domains interact.

### The Goal

Design and simulate a complete async pipeline:
- Data flows through stages without a clock
- Each stage processes at its own speed
- Handshake protocol ensures correctness
- Visualize the Req-Ack waves propagating through the pipeline

Eventually: build an 8-bit async CPU and watch it execute instructions, with every signal transition visible.

## GPU Acceleration Ideas

Two separate uses of the GPU:

### 1. Rendering (wgpu)
- Drawing wires, gates, voltage heatmaps, waveforms, grid
- Needs to handle thousands of wires smoothly
- Voltage gradients as per-vertex colors or texture lookups

### 2. Compute (wgpu compute shaders — future)
- The simulation itself can be GPU-accelerated
- Nodal analysis is matrix math → perfect for GPU parallel execution
- At the gate level, thousands of independent gates can simulate in parallel
- Start CPU-only for correctness, add GPU compute as an optimization later

## Potential Future Features

- **Waveform viewer** — oscilloscope-style voltage-over-time plots for selected nodes
- **Timing analysis** — critical path detection, setup/hold time verification
- **Power estimation** — based on switching activity and capacitive load
- **DRC (Design Rule Checking)** — warn when wires are too thin, too close, etc.
- **Export to HDL** — generate Verilog/VHDL/Veryl from the visual design
- **Import from HDL** — parse a netlist and place it visually
- **Collaborative editing** — multiple people designing the same circuit (WebGPU target)
- **Educational mode** — step-by-step tutorials explaining how gates/CPUs work from transistors up
