//! Circuit nodes — points in a circuit with a voltage, position, and optional capacitance.

use crate::units::Length;

/// A stable handle to a node in the circuit.
///
/// Backed by a [`slot_map::Key`] — remains valid across insertions and
/// deletions of other nodes. A stale `NodeId` (from a removed node) will
/// fail lookups rather than silently referring to a different node.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct NodeId(pub(crate) slot_map::Key);

/// A 2D position using type-safe [`Length`] values.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Position {
    /// X coordinate.
    pub x: Length,
    /// Y coordinate.
    pub y: Length,
}

impl Position {
    /// Creates a new position from two lengths.
    pub fn new(x: Length, y: Length) -> Self {
        Position { x, y }
    }

    /// Computes the Euclidean distance to another position, returned in meters.
    pub fn distance_to(&self, other: &Position) -> f64 {
        let dx = self.x.meters() - other.x.meters();
        let dy = self.y.meters() - other.y.meters();
        (dx * dx + dy * dy).sqrt()
    }
}

/// A node in the circuit — either fixed (voltage source) or floating (has capacitance).
///
/// Every node has a physical position. Floating nodes accumulate parasitic
/// capacitance from connected wires.
#[derive(Clone, Debug)]
pub enum Node {
    /// Pinned to a constant voltage (e.g. VCC, GND).
    Fixed { voltage: f64, position: Position },
    /// Floating node with a capacitance (farads) and current voltage.
    Floating {
        capacitance: f64,
        voltage: f64,
        position: Position,
    },
}

impl Node {
    /// Creates a fixed-voltage node at the given position.
    pub fn fixed(voltage: f64, position: Position) -> Self {
        Node::Fixed { voltage, position }
    }

    /// Creates a floating node at the given position, starting at 0V.
    pub fn floating(position: Position) -> Self {
        Node::Floating {
            capacitance: 0.0,
            voltage: 0.0,
            position,
        }
    }

    /// Returns the current voltage of this node.
    pub fn voltage(&self) -> f64 {
        match self {
            Node::Fixed { voltage, .. } => *voltage,
            Node::Floating { voltage, .. } => *voltage,
        }
    }

    /// Returns the physical position of this node.
    pub fn position(&self) -> &Position {
        match self {
            Node::Fixed { position, .. } => position,
            Node::Floating { position, .. } => position,
        }
    }

    /// Adds parasitic capacitance to a floating node. Fixed nodes are unaffected.
    pub fn add_capacitance(&mut self, extra: f64) {
        if let Node::Floating { capacitance, .. } = self {
            *capacitance += extra;
        }
    }

    /// Subtracts parasitic capacitance from a floating node. Fixed nodes are unaffected.
    pub fn subtract_capacitance(&mut self, amount: f64) {
        if let Node::Floating { capacitance, .. } = self {
            *capacitance -= amount;
        }
    }

    /// Returns the capacitance of a floating node, or `None` for fixed nodes.
    pub fn capacitance(&self) -> Option<f64> {
        match self {
            Node::Fixed { .. } => None,
            Node::Floating { capacitance, .. } => Some(*capacitance),
        }
    }
}
