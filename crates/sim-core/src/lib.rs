//! Analog circuit simulation engine.
//!
//! Simulates electrical circuits at the node/wire level using
//! discrete-time RC analysis. Wire resistance and capacitance are
//! derived from physical geometry (length from node positions,
//! cross-section area, and material properties).

pub mod primitives;
pub mod units;

pub use primitives::circuit::Circuit;
pub use primitives::node::{Node, NodeId, Position};
pub use primitives::wire::Material;
