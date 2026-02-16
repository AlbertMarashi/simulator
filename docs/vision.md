# AutoSynth Simulator — Vision & Goals

## What Is This?

An asynchronous hardware simulator built from the ground up — starting at the physics level (electrons, voltage, current, resistance, capacitance) and building upward through transistors, logic gates, and eventually full processor architectures.

The simulator is paired with a visual design interface (native, GPU-accelerated via wgpu) that lets you draw circuits, watch signals propagate, and observe real electrical behavior at any zoom level.

## The Big Idea

Most circuit simulators fall into two extremes:

- **SPICE-level** — accurate physics but painfully slow, can barely handle 1000 transistors
- **Gate-level** — fast but abstracts away the real electrical behavior

We sit in the middle: **physics-grounded simulation with hierarchical caching**. Simulate a CMOS gate from transistors once, characterize its timing/behavior, then use that cached model at higher levels. Each layer's simulation output becomes the next layer's model.

This means you can:
- Zoom into a gate and watch voltage rise on a capacitor
- Zoom out and see a full 8-bit CPU running, still fast, because each module uses cached characterization data

## Why Async/Clockless?

No tools (as far as we're aware) allow the interactive visual design of **clockless architectures** — Muller pipelines, Req-Ack handshake protocols, quasi-delay-insensitive (QDI) logic, dual-rail encoding, completion detection circuits.

Synchronous (clocked) design is well-served by existing tools. Asynchronous design is not. This simulator is async-first, though it handles synchronous circuits just fine.

## The Multi-Scale Architecture

### Layer 0: Electrical Simulation
- Nodes with voltage and capacitance
- Wires with geometry-derived resistance and capacitance (R = ρ × L / A)
- Discrete-time RC analysis (Ohm's law + charge accumulation)
- Physical positions determine wire length — you draw it, the physics emerge

### Layer 1: Transistors
- NMOS/PMOS as voltage-controlled resistors
- Build CMOS inverters, NAND, NOR from transistors
- Observe real switching behavior, propagation delay, drive strength

### Layer 2: Gate Characterization
- Simulate a gate from transistors, extract a behavioral model
- Timing arcs, drive strength, power consumption
- Cached as a lookup table — replaces full physics at higher levels

### Layer 3: Module Composition
- Gates compose into modules (C-element, half-adder, flip-flop, register)
- Modules compose into systems (ALU, memory, control unit)
- Each level has input/output nodes positioned based on internal layout

### Layer 4: System Design
- Build a full 8-bit computer (synchronous or asynchronous)
- Simulation stays fast because each layer runs on cached models

## The Visual Interface

A native GPU-accelerated (wgpu/Metal/Vulkan) interactive design surface:

- **Draw wires** by clicking to place nodes — wire length and electrical properties derived from positions
- **Zoom across scales** — grid dynamically adjusts (nm → μm → mm) with unit labels
- **Scroll to set wire width** — thicker wire = lower resistance, visible in the UI
- **Voltage gradient coloring** — wires colored by propagation delay / voltage level at each point
- **Hierarchical zoom** — zoom into a module to see its internals, zoom out to see the system

The visual layout IS the circuit definition. No separate netlist — what you draw is what gets simulated.

## Current State

### What's Built (sim-core)
- Node-based circuit with fixed (voltage source) and floating (capacitive) nodes
- Physical wires with geometry-derived R and C from material properties and node positions
- Type-safe units system (Length, Area) with scale constructors (nm, μm, mm)
- Predefined materials (copper, aluminum)
- Discrete-time RC simulation engine (explicit Euler integration)
- 23 passing tests covering voltage dividers, wire geometry, material differences, diagonal wires, and unit arithmetic

### What's Next
- Native wgpu visual interface (window, grid, wire drawing)
- Transistor model (NMOS/PMOS)
- CMOS inverter (first real gate from transistors)
- Gate characterization and caching
- Async primitives (C-element / Muller gate)

## Tech Stack

- **Rust** — simulation engine, renderer, everything
- **wgpu** — GPU-accelerated rendering (Metal on macOS, Vulkan on Linux, DX12 on Windows)
- **winit** — native windowing and input
- **Cargo workspace** — modular crate structure

## Project Structure

```
crates/
  sim-core/           — pure Rust simulation engine (no GPU, no UI)
    src/
      primitives/     — node, wire, circuit, material
      units/          — type-safe physical units (Length, Area, more to come)
    tests/            — integration tests
  sim-ui/             — native wgpu visual interface (planned)
```
