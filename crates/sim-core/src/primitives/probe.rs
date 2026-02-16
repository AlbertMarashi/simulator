//! Oscilloscope-style probes — record voltage and current over time.

use std::collections::VecDeque;

use super::node::NodeId;
use super::wire::WireId;

/// Maximum number of samples a probe retains before dropping the oldest.
const DEFAULT_CAPACITY: usize = 8192;

/// A timestamped voltage sample.
#[derive(Clone, Copy, Debug)]
pub struct VoltageSample {
    /// Simulation time in seconds.
    pub time: f64,
    /// Voltage in volts.
    pub voltage: f64,
}

/// A timestamped current sample.
#[derive(Clone, Copy, Debug)]
pub struct CurrentSample {
    /// Simulation time in seconds.
    pub time: f64,
    /// Current in amps (positive = flowing from node_a to node_b).
    pub current: f64,
}

/// A voltage probe attached to a node.
///
/// Records `(time, voltage)` samples each simulation step. Retains
/// the most recent `capacity` samples in a ring buffer.
#[derive(Clone, Debug)]
pub struct VoltageProbe {
    pub(crate) node: NodeId,
    pub(crate) samples: VecDeque<VoltageSample>,
    pub(crate) capacity: usize,
    pub(crate) label: String,
}

impl VoltageProbe {
    /// Creates a new voltage probe on the given node.
    pub(crate) fn new(node: NodeId, label: String) -> Self {
        VoltageProbe {
            node,
            samples: VecDeque::with_capacity(DEFAULT_CAPACITY),
            capacity: DEFAULT_CAPACITY,
            label,
        }
    }

    /// The node this probe is attached to.
    pub fn node(&self) -> NodeId {
        self.node
    }

    /// Human-readable label for this probe.
    pub fn label(&self) -> &str {
        &self.label
    }

    /// All recorded samples, oldest first.
    pub fn samples(&self) -> &VecDeque<VoltageSample> {
        &self.samples
    }

    /// Number of recorded samples.
    pub fn len(&self) -> usize {
        self.samples.len()
    }

    /// Whether the probe has no samples.
    pub fn is_empty(&self) -> bool {
        self.samples.is_empty()
    }

    /// The most recent sample, if any.
    pub fn latest(&self) -> Option<VoltageSample> {
        self.samples.back().copied()
    }

    /// The time span covered by the recorded samples.
    pub fn time_span(&self) -> Option<(f64, f64)> {
        let first = self.samples.front()?;
        let last = self.samples.back()?;
        Some((first.time, last.time))
    }

    /// The min and max voltage in the current buffer.
    pub fn voltage_range(&self) -> Option<(f64, f64)> {
        if self.samples.is_empty() {
            return None;
        }
        let mut min = f64::MAX;
        let mut max = f64::MIN;
        for s in &self.samples {
            min = min.min(s.voltage);
            max = max.max(s.voltage);
        }
        Some((min, max))
    }

    /// Records a sample, evicting the oldest if at capacity.
    pub(crate) fn record(&mut self, time: f64, voltage: f64) {
        if self.samples.len() >= self.capacity {
            self.samples.pop_front();
        }
        self.samples.push_back(VoltageSample { time, voltage });
    }

    /// Clears all recorded samples.
    pub fn clear(&mut self) {
        self.samples.clear();
    }
}

/// A current probe attached to a wire.
///
/// Records `(time, current)` samples each simulation step. Current
/// is measured as flowing from node_a to node_b (positive direction).
#[derive(Clone, Debug)]
pub struct CurrentProbe {
    pub(crate) wire: WireId,
    pub(crate) samples: VecDeque<CurrentSample>,
    pub(crate) capacity: usize,
    pub(crate) label: String,
}

impl CurrentProbe {
    /// Creates a new current probe on the given wire.
    pub(crate) fn new(wire: WireId, label: String) -> Self {
        CurrentProbe {
            wire,
            samples: VecDeque::with_capacity(DEFAULT_CAPACITY),
            capacity: DEFAULT_CAPACITY,
            label,
        }
    }

    /// The wire this probe is attached to.
    pub fn wire(&self) -> WireId {
        self.wire
    }

    /// Human-readable label for this probe.
    pub fn label(&self) -> &str {
        &self.label
    }

    /// All recorded samples, oldest first.
    pub fn samples(&self) -> &VecDeque<CurrentSample> {
        &self.samples
    }

    /// Number of recorded samples.
    pub fn len(&self) -> usize {
        self.samples.len()
    }

    /// Whether the probe has no samples.
    pub fn is_empty(&self) -> bool {
        self.samples.is_empty()
    }

    /// The most recent sample, if any.
    pub fn latest(&self) -> Option<CurrentSample> {
        self.samples.back().copied()
    }

    /// The time span covered by the recorded samples.
    pub fn time_span(&self) -> Option<(f64, f64)> {
        let first = self.samples.front()?;
        let last = self.samples.back()?;
        Some((first.time, last.time))
    }

    /// The min and max current in the current buffer.
    pub fn current_range(&self) -> Option<(f64, f64)> {
        if self.samples.is_empty() {
            return None;
        }
        let mut min = f64::MAX;
        let mut max = f64::MIN;
        for s in &self.samples {
            min = min.min(s.current);
            max = max.max(s.current);
        }
        Some((min, max))
    }

    /// Records a sample, evicting the oldest if at capacity.
    pub(crate) fn record(&mut self, time: f64, current: f64) {
        if self.samples.len() >= self.capacity {
            self.samples.pop_front();
        }
        self.samples.push_back(CurrentSample { time, current });
    }

    /// Clears all recorded samples.
    pub fn clear(&mut self) {
        self.samples.clear();
    }
}
