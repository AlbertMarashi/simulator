//! Conductivity models — how a material's resistivity depends on external conditions.

/// Whether a voltage-controlled channel is NMOS or PMOS.
///
/// - `N`: conducts when V_gs > V_th (gate HIGH turns on)
/// - `P`: conducts when V_sg > V_th (gate LOW turns on)
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Polarity {
    /// NMOS: channel conducts when gate voltage exceeds source by V_th.
    N,
    /// PMOS: channel conducts when source voltage exceeds gate by V_th.
    P,
}

/// How a material's resistivity depends on external conditions.
///
/// Metals have constant resistivity. Semiconductors and transistor
/// channels have resistivity that varies with electric field or
/// control voltage.
#[derive(Clone, Copy, Debug)]
pub enum Conductivity {
    /// Constant resistivity (metals, resistors).
    ///
    /// `ρ = resistivity` regardless of conditions.
    Constant {
        /// Resistivity in Ω·m.
        resistivity: f64,
    },
    /// Field-dependent resistivity (varistors, nonlinear resistors).
    ///
    /// Resistivity depends on the wire's own longitudinal field:
    /// `ρ(E) = ρ_0 / (1 + (|E| / E_0)^α)`
    ///
    /// - At zero field: `ρ = ρ_0` (high resistance)
    /// - At high field: resistivity drops
    /// - `E_0` = threshold field in V/m
    /// - `α` = transition steepness
    FieldDependent {
        /// Base resistivity in Ω·m.
        rho_0: f64,
        /// Threshold electric field in V/m.
        e_0: f64,
        /// Steepness exponent.
        alpha: f64,
    },
    /// Voltage-controlled resistivity (transistor channels).
    ///
    /// Resistivity depends on the voltage at a control node (gate)
    /// relative to the wire's node_a (source).
    ///
    /// For NMOS (`Polarity::N`):
    ///   `v_eff = V_gs - V_th` — conducts when gate is HIGH.
    ///
    /// For PMOS (`Polarity::P`):
    ///   `v_eff = V_sg - V_th = -V_gs - V_th` — conducts when gate is LOW.
    ///
    /// In both cases: `ρ = ρ_0 / (1 + (v_eff / V_scale)^α)` when `v_eff > 0`,
    /// otherwise `ρ = ρ_0`.
    VoltageControlled {
        /// Off-state resistivity in Ω·m.
        rho_0: f64,
        /// Threshold voltage in volts.
        v_threshold: f64,
        /// Voltage scale (volts above threshold for significant turn-on).
        v_scale: f64,
        /// Steepness exponent (2.0 for square-law).
        alpha: f64,
        /// NMOS or PMOS.
        polarity: Polarity,
    },
}

impl Conductivity {
    /// Creates a constant conductivity model.
    pub fn constant(resistivity: f64) -> Self {
        Conductivity::Constant { resistivity }
    }

    /// Creates a field-dependent conductivity model.
    pub fn field_dependent(rho_0: f64, e_0: f64, alpha: f64) -> Self {
        Conductivity::FieldDependent { rho_0, e_0, alpha }
    }

    /// Creates an NMOS voltage-controlled conductivity model.
    ///
    /// Channel conducts when V_gs > V_th (gate HIGH relative to source).
    pub fn voltage_controlled(rho_0: f64, v_threshold: f64, v_scale: f64, alpha: f64) -> Self {
        Conductivity::VoltageControlled {
            rho_0,
            v_threshold,
            v_scale,
            alpha,
            polarity: Polarity::N,
        }
    }

    /// Creates a PMOS voltage-controlled conductivity model.
    ///
    /// Channel conducts when V_sg > V_th (gate LOW relative to source).
    pub fn voltage_controlled_pmos(
        rho_0: f64,
        v_threshold: f64,
        v_scale: f64,
        alpha: f64,
    ) -> Self {
        Conductivity::VoltageControlled {
            rho_0,
            v_threshold,
            v_scale,
            alpha,
            polarity: Polarity::P,
        }
    }

    /// Computes effective resistivity.
    ///
    /// - `electric_field`: longitudinal field along the wire (V/m)
    /// - `control_voltage`: gate-source voltage (only for `VoltageControlled`)
    pub fn resistivity(&self, electric_field: f64, control_voltage: f64) -> f64 {
        match self {
            Conductivity::Constant { resistivity } => *resistivity,
            Conductivity::FieldDependent { rho_0, e_0, alpha } => {
                rho_0 / (1.0 + (electric_field.abs() / e_0).powf(*alpha))
            }
            Conductivity::VoltageControlled {
                rho_0,
                v_threshold,
                v_scale,
                alpha,
                polarity,
            } => {
                let v_gs = match polarity {
                    Polarity::N => control_voltage,
                    Polarity::P => -control_voltage,
                };
                let v_eff = v_gs - v_threshold;
                if v_eff <= 0.0 {
                    *rho_0
                } else {
                    rho_0 / (1.0 + (v_eff / v_scale).powf(*alpha))
                }
            }
        }
    }
}
