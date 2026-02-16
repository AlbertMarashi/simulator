//! Tests for the units system — verifying constructors, conversions,
//! and arithmetic operations on physical quantities.

use sim_core::units::{Area, Length};

// ── Length constructors ─────────────────────────────────────────────

#[test]
fn length_nanometers() {
    let l = Length::nm(100.0);
    assert!((l.meters() - 1e-7).abs() < 1e-20);
}

#[test]
fn length_micrometers() {
    let l = Length::um(5.0);
    assert!((l.meters() - 5e-6).abs() < 1e-18);
}

#[test]
fn length_millimeters() {
    let l = Length::mm(1.0);
    assert!((l.meters() - 1e-3).abs() < 1e-15);
}

#[test]
fn length_centimeters() {
    let l = Length::cm(2.5);
    assert!((l.meters() - 0.025).abs() < 1e-15);
}

#[test]
fn length_meters() {
    let l = Length::m(3.0);
    assert!((l.meters() - 3.0).abs() < f64::EPSILON);
}

// ── Length arithmetic ───────────────────────────────────────────────

#[test]
fn length_addition() {
    let a = Length::mm(1.0);
    let b = Length::mm(2.0);
    let sum = a + b;
    assert!((sum.meters() - 3e-3).abs() < 1e-15);
}

#[test]
fn length_subtraction() {
    let a = Length::mm(3.0);
    let b = Length::mm(1.0);
    let diff = a - b;
    assert!((diff.meters() - 2e-3).abs() < 1e-15);
}

#[test]
fn length_multiply_by_scalar() {
    let l = Length::mm(2.0);
    let scaled = l * 3.0;
    assert!((scaled.meters() - 6e-3).abs() < 1e-15);
}

#[test]
fn scalar_multiply_by_length() {
    let l = Length::mm(2.0);
    let scaled = 3.0 * l;
    assert!((scaled.meters() - 6e-3).abs() < 1e-15);
}

#[test]
fn length_times_length_gives_area() {
    let w = Length::um(2.0);
    let h = Length::um(3.0);
    let area = w * h;
    assert!((area.square_meters() - 6e-12).abs() < 1e-24);
}

// ── Area constructors ───────────────────────────────────────────────

#[test]
fn area_square_nanometers() {
    let a = Area::nm2(100.0);
    assert!((a.square_meters() - 1e-16).abs() < 1e-28);
}

#[test]
fn area_square_micrometers() {
    let a = Area::um2(1.0);
    assert!((a.square_meters() - 1e-12).abs() < 1e-24);
}

#[test]
fn area_square_millimeters() {
    let a = Area::mm2(1.0);
    assert!((a.square_meters() - 1e-6).abs() < 1e-18);
}

// ── Area arithmetic ─────────────────────────────────────────────────

#[test]
fn area_addition() {
    let a = Area::um2(1.0);
    let b = Area::um2(2.0);
    let sum = a + b;
    assert!((sum.square_meters() - 3e-12).abs() < 1e-24);
}

#[test]
fn area_multiply_by_scalar() {
    let a = Area::um2(2.0);
    let scaled = a * 3.0;
    assert!((scaled.square_meters() - 6e-12).abs() < 1e-24);
}
