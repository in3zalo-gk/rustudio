// SPDX-License-Identifier: GPL-3.0-or-later
//
// Faithful extraction of the easing and transform-interpolation implementation
// from Rustudio-Android v1.1.2, src/anim_editor.rs:
//   PoseEasingStyle / PoseEasingDirection / ease_in_curve / evaluate_easing:
//     lines 941-1115
//   safe_quat_from_mat3 / slerp_xform:
//     lines 1904-1956
//
// Copyright (C) Rustudio-Android contributors.
// This file is derived from the original project, licensed under the GNU GPL
// version 3 or (at your option) any later version. See:
// https://www.gnu.org/licenses/gpl-3.0.html
//
// Extracted routines are not yet wired to an editor. Uses the native Xform.

use glam::{Mat3, Quat, Vec3};
use rustudio_core::math::Xform;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PoseEasingStyle {
    Linear,
    Constant,
    Cubic,
    Elastic,
    Bounce,
    CubicV2,
}

impl PoseEasingStyle {
    pub const ALL: [Self; 6] = [
        Self::Linear,
        Self::Constant,
        Self::Cubic,
        Self::Elastic,
        Self::Bounce,
        Self::CubicV2,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PoseEasingDirection {
    In,
    Out,
    InOut,
}

impl PoseEasingDirection {
    pub const ALL: [Self; 3] = [Self::In, Self::Out, Self::InOut];
}

fn ease_in_curve(style: PoseEasingStyle, t: f32) -> f32 {
    match style {
        PoseEasingStyle::Linear => t,
        PoseEasingStyle::Constant => if t >= 1.0 { 1.0 } else { 0.0 },
        PoseEasingStyle::Cubic | PoseEasingStyle::CubicV2 => t * t * t,
        PoseEasingStyle::Elastic => {
            if t <= 0.0 || t >= 1.0 {
                return t;
            }
            -(2.0f32.powf(10.0 * (t - 1.0))) * ((t - 1.075) * std::f32::consts::TAU / 0.3).sin()
        }
        PoseEasingStyle::Bounce => {
            let mut u = 1.0 - t;
            let b = if u < 1.0 / 2.75 {
                7.5625 * u * u
            } else if u < 2.0 / 2.75 {
                u -= 1.5 / 2.75;
                7.5625 * u * u + 0.75
            } else if u < 2.5 / 2.75 {
                u -= 2.25 / 2.75;
                7.5625 * u * u + 0.9375
            } else {
                u -= 2.625 / 2.75;
                7.5625 * u * u + 0.984375
            };
            1.0 - b
        }
    }
}

/// Evaluates the original v1.1.2 easing curve, including its input clamp.
pub fn evaluate_easing(alpha: f32, style: PoseEasingStyle, dir: PoseEasingDirection) -> f32 {
    let a = alpha.clamp(0.0, 1.0);
    match style {
        PoseEasingStyle::Linear => a,
        PoseEasingStyle::Constant => match dir {
            PoseEasingDirection::In => if a >= 1.0 { 1.0 } else { 0.0 },
            PoseEasingDirection::Out => if a <= 0.0 { 0.0 } else { 1.0 },
            PoseEasingDirection::InOut => if a >= 0.5 { 1.0 } else { 0.0 },
        },
        _ => match dir {
            PoseEasingDirection::In => ease_in_curve(style, a),
            PoseEasingDirection::Out => 1.0 - ease_in_curve(style, 1.0 - a),
            PoseEasingDirection::InOut => {
                if a < 0.5 {
                    ease_in_curve(style, a * 2.0) * 0.5
                } else {
                    1.0 - ease_in_curve(style, (1.0 - a) * 2.0) * 0.5
                }
            }
        },
    }
}

fn safe_quat_from_mat3(m: &Mat3) -> Quat {
    if !m.is_finite() {
        return Quat::IDENTITY;
    }
    // Gram-Schmidt orthonormalization is retained from the original implementation.
    let x_len = m.x_axis.length();
    if !x_len.is_finite() || x_len < 1e-6 {
        return Quat::IDENTITY;
    }
    let x = m.x_axis / x_len;
    let y_raw = m.y_axis - x * m.y_axis.dot(x);
    let y_len = y_raw.length();
    if !y_len.is_finite() || y_len < 1e-6 {
        return Quat::IDENTITY;
    }
    let y = y_raw / y_len;
    let z = x.cross(y);
    let ortho = Mat3::from_cols(x, y, z);
    let q = Quat::from_mat3(&ortho);
    if q.is_finite() && q.length_squared() > 1e-8 {
        q.normalize()
    } else {
        Quat::IDENTITY
    }
}

/// Original v1.1.2 transform interpolation: linear position plus quaternion
/// slerp (shortest arc), with axis-angle extrapolation outside [0, 1].
pub fn slerp_xform(a: Xform, b: Xform, alpha: f32) -> Xform {
    let a_pos = if a.pos.is_finite() { a.pos } else { Vec3::ZERO };
    let b_pos = if b.pos.is_finite() { b.pos } else { Vec3::ZERO };
    let pos = a_pos.lerp(b_pos, alpha);
    let qa = safe_quat_from_mat3(&a.rot);
    let mut qb = safe_quat_from_mat3(&b.rot);
    if qa.dot(qb) < 0.0 {
        qb = -qb;
    }
    let q = if (0.0..=1.0).contains(&alpha) {
        qa.slerp(qb, alpha)
    } else {
        let delta = (qa.conjugate() * qb).normalize();
        let (axis, angle) = delta.to_axis_angle();
        (qa * Quat::from_axis_angle(axis, angle * alpha)).normalize()
    };
    let q = if q.is_finite() && q.length_squared() > 1e-8 {
        q.normalize()
    } else {
        Quat::IDENTITY
    };
    Xform {
        pos: if pos.is_finite() { pos } else { Vec3::ZERO },
        rot: Mat3::from_quat(q),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(actual: f32, expected: f32, epsilon: f32) {
        assert!((actual - expected).abs() <= epsilon, "{actual} != {expected}");
    }

    #[test]
    fn easing_clamps_and_keeps_linear_cubic_and_constant_edges() {
        use PoseEasingDirection as D;
        use PoseEasingStyle as S;
        assert_eq!(evaluate_easing(-0.25, S::Linear, D::In), 0.0);
        assert_eq!(evaluate_easing(1.25, S::Linear, D::Out), 1.0);
        close(evaluate_easing(0.5, S::Cubic, D::In), 0.125, 1e-7);
        close(evaluate_easing(0.5, S::CubicV2, D::In), 0.125, 1e-7);
        assert_eq!(evaluate_easing(0.999, S::Constant, D::In), 0.0);
        assert_eq!(evaluate_easing(1.0, S::Constant, D::In), 1.0);
        assert_eq!(evaluate_easing(0.0, S::Constant, D::Out), 0.0);
        assert_eq!(evaluate_easing(0.0001, S::Constant, D::Out), 1.0);
        assert_eq!(evaluate_easing(0.4999, S::Constant, D::InOut), 0.0);
        assert_eq!(evaluate_easing(0.5, S::Constant, D::InOut), 1.0);
    }

    #[test]
    fn elastic_endpoints_and_bounce_branch_sample_match_original_curve() {
        use PoseEasingDirection as D;
        use PoseEasingStyle as S;
        close(ease_in_curve(S::Elastic, 0.0), 0.0, 0.0);
        close(ease_in_curve(S::Elastic, 1.0), 1.0, 0.0);
        close(evaluate_easing(0.25, S::Bounce, D::InOut), 0.1171875, 1e-6);
    }

    #[test]
    fn transform_interpolation_handles_nan_and_extrapolates() {
        let bad = Xform {
            pos: Vec3::splat(f32::NAN),
            rot: Mat3::from_cols_array(&[f32::NAN; 9]),
        };
        let good = Xform {
            pos: Vec3::new(1.0, 2.0, 3.0),
            rot: Mat3::IDENTITY,
        };
        let midpoint = slerp_xform(bad, good, 0.5);
        assert!(midpoint.pos.is_finite());
        assert!(midpoint.rot.is_finite());
        close(midpoint.pos.x, 0.5, 1e-6);

        let start = Xform { pos: Vec3::ZERO, rot: Mat3::IDENTITY };
        let end = Xform { pos: Vec3::X, rot: Mat3::from_quat(Quat::from_rotation_y(std::f32::consts::FRAC_PI_2)) };
        let extrapolated = slerp_xform(start, end, 1.5);
        close(extrapolated.pos.x, 1.5, 1e-6);
        let q = Quat::from_mat3(&extrapolated.rot);
        close(q.to_axis_angle().1, 1.5 * std::f32::consts::FRAC_PI_2, 1e-5);
    }
}
