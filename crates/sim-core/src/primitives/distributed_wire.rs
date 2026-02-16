//! Distributed RC wire — Fourier-based internal voltage state.

use super::cross_section::CrossSection;
use super::material::Material;
use super::node::NodeId;

/// Number of Fourier sine coefficients stored per distributed wire.
const NUM_HARMONICS: usize = 8;

/// A wire with distributed RC internal state, represented as Fourier
/// sine coefficients rather than discrete intermediate nodes.
///
/// The voltage at fractional position `s ∈ [0, 1]` along the wire is:
///
/// ```text
/// V(s) = V_a + (V_b - V_a) × s + Σ a_n × sin(n × π × s)
/// ```
///
/// where `V_a`, `V_b` are the endpoint node voltages (owned by the
/// circuit, not by this struct) and `a_n` are the Fourier coefficients
/// representing the transient deviation from the linear steady-state
/// gradient.
///
/// Each timestep, the coefficients decay exponentially (higher harmonics
/// faster), and endpoint voltage changes inject new energy into the
/// coefficients. This models RC diffusion along the wire without
/// creating intermediate simulation nodes.
#[derive(Clone, Debug)]
pub(crate) struct DistributedWire {
    pub(crate) node_a: NodeId,
    pub(crate) node_b: NodeId,
    pub(crate) cross_section: CrossSection,
    pub(crate) material: Material,
    /// Fourier sine coefficients for the transient voltage distribution.
    pub(crate) coefficients: [f64; NUM_HARMONICS],
    /// Endpoint voltages from the previous timestep, used to detect changes.
    pub(crate) prev_va: f64,
    pub(crate) prev_vb: f64,
}

impl DistributedWire {
    /// Creates a new distributed wire with zero initial transient.
    pub(crate) fn new(
        node_a: NodeId,
        node_b: NodeId,
        material: Material,
        cross_section: CrossSection,
        initial_va: f64,
        initial_vb: f64,
    ) -> Self {
        DistributedWire {
            node_a,
            node_b,
            cross_section,
            material,
            coefficients: [0.0; NUM_HARMONICS],
            prev_va: initial_va,
            prev_vb: initial_vb,
        }
    }

    /// Total resistance given length, voltage difference, and control voltage.
    pub(crate) fn resistance(
        &self,
        length: f64,
        voltage_diff: f64,
        control_voltage: f64,
    ) -> f64 {
        let field = voltage_diff.abs() / length;
        self.material.resistivity(field, control_voltage) * length
            / self.cross_section.area().square_meters()
    }

    /// Total capacitance: C = c_per_m × L.
    pub(crate) fn capacitance(&self, length: f64) -> f64 {
        self.material.capacitance_per_meter * length
    }

    /// Advances the internal state by one timestep.
    ///
    /// 1. Absorbs endpoint voltage changes into the Fourier coefficients
    ///    (the interior hasn't adjusted yet, so it now deviates from the
    ///    new linear gradient).
    /// 2. Decays all coefficients according to the diffusion equation.
    /// 3. Returns the current flowing out of each endpoint: `(I_a, I_b)`
    ///    where positive means current leaving the node into the wire.
    pub(crate) fn step(
        &mut self,
        va: f64,
        vb: f64,
        length: f64,
        dt: f64,
    ) -> (f64, f64) {
        // Distributed wires don't support voltage-controlled conductivity,
        // so control_voltage is always 0.0.
        let r_total = self.resistance(length, va - vb, 0.0);
        let c_total = self.capacitance(length);
        let rc = r_total * c_total;

        // 1. Absorb endpoint voltage changes into coefficients.
        //    The interior voltage was relative to the old gradient.
        //    Relative to the new gradient, each interior point has shifted
        //    by -(ΔV_a × (1-s) + ΔV_b × s).
        //    Fourier sine coefficient of (1-s) on [0,1] = 2/(nπ).
        //    Fourier sine coefficient of s on [0,1] = 2×(-1)^(n+1)/(nπ).
        let dva = va - self.prev_va;
        let dvb = vb - self.prev_vb;

        if dva.abs() > 1e-30 || dvb.abs() > 1e-30 {
            for i in 0..NUM_HARMONICS {
                let n = (i + 1) as f64;
                let n_pi = n * std::f64::consts::PI;
                let sign_n = if (i + 1) % 2 == 0 { 1.0 } else { -1.0 }; // (-1)^n
                // δa_n = -(2/(nπ)) × (ΔV_a + ΔV_b × (-1)^(n+1))
                //      = -(2/(nπ)) × (ΔV_a - ΔV_b × (-1)^n)
                self.coefficients[i] -= (2.0 / n_pi) * (dva - dvb * sign_n);
            }
        }

        // 2. Decay coefficients: a_n *= exp(-n² × π² × dt / (R×C))
        let pi2 = std::f64::consts::PI * std::f64::consts::PI;
        for i in 0..NUM_HARMONICS {
            let n = (i + 1) as f64;
            self.coefficients[i] *= (-n * n * pi2 * dt / rc).exp();
        }

        // 3. Compute endpoint currents from ∂V/∂x.
        //    V(x) = V_a + (V_b - V_a)×x/L + Σ a_n sin(nπx/L)
        //    ∂V/∂x|_{x=0} = (V_b - V_a)/L + (π/L) × Σ n × a_n
        //    ∂V/∂x|_{x=L} = (V_b - V_a)/L + (π/L) × Σ n × a_n × (-1)^n
        //
        //    Current at x: I(x) = -(1/r) × ∂V/∂x where r = R/L
        //    So I(x) = -(L/R) × ∂V/∂x
        //
        //    Current leaving node A into wire = I(x=0) (positive = into wire)
        //    Current leaving node B into wire = -I(x=L) (positive = into wire)
        let grad_base = (vb - va) / length;

        let mut grad_fourier_at_0 = 0.0;
        let mut grad_fourier_at_l = 0.0;
        let pi_over_l = std::f64::consts::PI / length;

        for i in 0..NUM_HARMONICS {
            let n = (i + 1) as f64;
            let sign_n = if (i + 1) % 2 == 0 { 1.0 } else { -1.0 };
            grad_fourier_at_0 += n * self.coefficients[i] * pi_over_l;
            grad_fourier_at_l += n * self.coefficients[i] * pi_over_l * sign_n;
        }

        let conductance = length / r_total; // L/R = 1/r (per-meter conductance × L)

        // I(x=0) = -(L/R) × (grad_base + grad_fourier_at_0)
        // Current leaving A = I(x=0), current leaving B = -I(x=L)
        let i_at_0 = -conductance * (grad_base + grad_fourier_at_0);
        let i_at_l = -conductance * (grad_base + grad_fourier_at_l);

        // Update stored previous voltages
        self.prev_va = va;
        self.prev_vb = vb;

        // Return (current leaving A, current leaving B)
        // Current leaving A into wire = I(x=0) flowing in +x direction
        // means current is leaving node A, so net_current[A] -= i_leaving_a
        // Current at x=L flowing in +x direction means current arriving at B,
        // so current leaving B into wire = -I(x=L)
        (i_at_0, -i_at_l)
    }

    /// Evaluates the voltage at fractional position `s ∈ [0, 1]` along
    /// the wire, given the current endpoint voltages.
    ///
    /// This is used for rendering — sample at as many points as needed
    /// for a smooth voltage gradient visualization.
    pub(crate) fn voltage_at(&self, s: f64, va: f64, vb: f64) -> f64 {
        let linear = va + (vb - va) * s;
        let mut transient = 0.0;
        for i in 0..NUM_HARMONICS {
            let n = (i + 1) as f64;
            transient += self.coefficients[i] * (n * std::f64::consts::PI * s).sin();
        }
        linear + transient
    }
}
