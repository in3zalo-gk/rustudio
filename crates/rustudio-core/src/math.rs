//! Conversions between Roblox value types and glam, plus ray tests.

use glam::{EulerRot, Mat3, Vec3};
use rbx_dom_weak::types::{CFrame, Matrix3, Vector3};

pub fn v3(v: Vector3) -> Vec3 {
    Vec3::new(v.x, v.y, v.z)
}

pub fn rv3(v: Vec3) -> Vector3 {
    Vector3::new(v.x, v.y, v.z)
}

/// A rigid transform: position plus an orthonormal rotation (columns are the
/// part's right, up and back vectors, like Roblox's CFrame).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Xform {
    pub pos: Vec3,
    pub rot: Mat3,
}

impl Xform {
    /// A point in this transform's space → world.
    #[inline]
    pub fn apply(&self, p: Vec3) -> Vec3 {
        self.pos + self.rot * p
    }

    /// World point → this transform's local space (`rotᵀ * (p - pos)`).
    /// Subtracts `self.pos` before rotating to avoid world-origin cancellation
    /// at large coordinates (unlike `self.inverse().apply(p)`).
    #[inline]
    pub fn to_local_point(&self, p: Vec3) -> Vec3 {
        self.rot.transpose() * (p - self.pos)
    }

    /// Relative transform `self⁻¹ * other` without world-origin cancellation.
    #[inline]
    pub fn to_local(&self, other: &Xform) -> Xform {
        let rt = self.rot.transpose();
        Xform {
            pos: rt * (other.pos - self.pos),
            rot: rt * other.rot,
        }
    }

    /// Applies a rigid motion that moves `pivot_old` to `pivot_new` with
    /// rotation `rot`, without constructing a world-origin `pivot_new - rot * pivot_old`
    /// offset that suffers catastrophic cancellation far from the origin.
    #[inline]
    pub fn apply_about(&self, pivot_old: Vec3, pivot_new: Vec3, rot: Mat3) -> Xform {
        Xform {
            pos: pivot_new + rot * (self.pos - pivot_old),
            rot: rot * self.rot,
        }
    }

    /// Snaps an axis-aligned rotation matrix whose entries are within `1e-6` of
    /// `0 / ±1` to exact integers, eliminating trig noise (e.g. `cos(90°) = -4.37e-8`).
    #[inline]
    pub fn round_rotation_if_exact(m: Mat3) -> Mat3 {
        let close = |v: Vec3| (v - Vec3::new(v.x.round(), v.y.round(), v.z.round())).abs().max_element() < 1e-6;
        if close(m.x_axis) && close(m.y_axis) && close(m.z_axis) {
            let r = |v: Vec3| Vec3::new(v.x.round(), v.y.round(), v.z.round());
            Mat3::from_cols(r(m.x_axis), r(m.y_axis), r(m.z_axis))
        } else {
            m
        }
    }

    /// The inverse transform (world → this space).
    pub fn inverse(&self) -> Xform {
        let rt = self.rot.transpose();
        Xform {
            pos: -(rt * self.pos),
            rot: rt,
        }
    }

    pub fn from_cframe(cf: &CFrame) -> Self {
        // rbx_types stores the matrix as rows.
        let m = &cf.orientation;
        let rot = Mat3::from_cols(
            Vec3::new(m.x.x, m.y.x, m.z.x),
            Vec3::new(m.x.y, m.y.y, m.z.y),
            Vec3::new(m.x.z, m.y.z, m.z.z),
        );
        Xform {
            pos: v3(cf.position),
            rot,
        }
    }

    pub fn to_cframe(&self) -> CFrame {
        let (c0, c1, c2) = (self.rot.x_axis, self.rot.y_axis, self.rot.z_axis);
        CFrame::new(
            rv3(self.pos),
            Matrix3::new(
                Vector3::new(c0.x, c1.x, c2.x),
                Vector3::new(c0.y, c1.y, c2.y),
                Vector3::new(c0.z, c1.z, c2.z),
            ),
        )
    }

    /// Orientation in degrees, Roblox order (applied Y, then X, then Z).
    pub fn orientation_deg(&self) -> Vec3 {
        let (y, x, z) = self.rot.to_euler(EulerRot::YXZ);
        let clean = |a: f32| if a == 0.0 { 0.0 } else { a };
        Vec3::new(clean(x.to_degrees()), clean(y.to_degrees()), clean(z.to_degrees()))
    }

    pub fn from_orientation_deg(pos: Vec3, deg: Vec3) -> Self {
        let rot = Mat3::from_euler(
            EulerRot::YXZ,
            deg.y.to_radians(),
            deg.x.to_radians(),
            deg.z.to_radians(),
        );
        Xform { pos, rot }
    }

    /// Rotation in degrees, Roblox XYZ Euler order (`BasePart.Rotation`, `Attachment.Rotation`).
    pub fn rotation_deg(&self) -> Vec3 {
        let (x, y, z) = self.rot.to_euler(EulerRot::XYZ);
        let clean = |a: f32| if a == 0.0 { 0.0 } else { a };
        Vec3::new(clean(x.to_degrees()), clean(y.to_degrees()), clean(z.to_degrees()))
    }

    pub fn from_rotation_deg(pos: Vec3, deg: Vec3) -> Self {
        let rot = Mat3::from_euler(
            EulerRot::XYZ,
            deg.x.to_radians(),
            deg.y.to_radians(),
            deg.z.to_radians(),
        );
        Xform { pos, rot }
    }

    /// Re-orthonormalises the rotation (drag accumulation drifts slightly).
    pub fn orthonormalized(mut self) -> Self {
        let x = self.rot.x_axis.normalize_or(Vec3::X);
        let y = (self.rot.y_axis - x * x.dot(self.rot.y_axis)).normalize_or(Vec3::Y);
        // Keep a mirrored matrix mirrored (its faces wind the other way).
        let z = x.cross(y)
            * if self.rot.determinant() < 0.0 {
                -1.0
            } else {
                1.0
            };
        self.rot = Mat3::from_cols(x, y, z);
        self
    }
}

#[inline]
pub fn cf_mul(a: &Xform, b: &Xform) -> Xform {
    Xform {
        pos: a.pos + a.rot * b.pos,
        rot: a.rot * b.rot,
    }
}

#[inline]
pub fn cf_inv(a: &Xform) -> Xform {
    let r = a.rot.transpose();
    Xform {
        pos: -(r * a.pos),
        rot: r,
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Ray {
    pub origin: Vec3,
    pub dir: Vec3,
}

impl Ray {
    pub fn at(&self, t: f32) -> Vec3 {
        self.origin + self.dir * t
    }

    /// Distance along the ray to an oriented box, if it is hit.
    /// Like hit_obb, but a ray that starts inside the box doesn't hit it
    /// (Roblox's WorldRoot:Raycast rule).
    pub fn enter_obb(&self, xf: &Xform, size: Vec3) -> Option<f32> {
        let local = xf.rot.transpose() * (self.origin - xf.pos);
        if local.abs().cmple(size * 0.5).all() {
            return None;
        }
        self.hit_obb(xf, size)
    }

    pub fn hit_obb(&self, xf: &Xform, size: Vec3) -> Option<f32> {
        let inv = xf.rot.transpose();
        let o = inv * (self.origin - xf.pos);
        let d = inv * self.dir;
        let half = size * 0.5;
        let mut tmin = f32::NEG_INFINITY;
        let mut tmax = f32::INFINITY;
        for i in 0..3 {
            if d[i].abs() < 1e-8 {
                if o[i] < -half[i] || o[i] > half[i] {
                    return None;
                }
            } else {
                let t1 = (-half[i] - o[i]) / d[i];
                let t2 = (half[i] - o[i]) / d[i];
                tmin = tmin.max(t1.min(t2));
                tmax = tmax.min(t1.max(t2));
            }
        }
        if tmax >= tmin.max(0.0) {
            Some(tmin.max(0.0))
        } else {
            None
        }
    }

    pub fn hit_plane(&self, point: Vec3, normal: Vec3) -> Option<f32> {
        let denom = normal.dot(self.dir);
        if denom.abs() < 1e-6 {
            return None;
        }
        let t = (point - self.origin).dot(normal) / denom;
        (t >= 0.0).then_some(t)
    }

    /// Parameter `s` of the point on the line `p + s*axis` closest to this ray.
    /// Computed in `f64` to prevent cancellation for nearly-parallel rays or
    /// long camera-to-gizmo distances.
    pub fn closest_on_line(&self, p: Vec3, axis: Vec3) -> Option<f32> {
        let w0 = p.as_dvec3() - self.origin.as_dvec3();
        let ax = axis.as_dvec3();
        let rd = self.dir.as_dvec3();
        let a = ax.dot(ax);
        let b = ax.dot(rd);
        let c = rd.dot(rd);
        let d = ax.dot(w0);
        let e = rd.dot(w0);
        let denom = a * c - b * b;
        if denom.abs() < 1e-10 {
            return None;
        }
        let s = (b * e - c * d) / denom;
        s.is_finite().then_some(s as f32)
    }
}

pub fn snap(v: f32, inc: f32) -> f32 {
    if inc > 0.0 {
        let inc = inc as f64;
        (((v as f64) / inc).round() * inc) as f32
    } else {
        v
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cframe_roundtrip() {
        let xf = Xform::from_orientation_deg(Vec3::new(1.0, 2.0, 3.0), Vec3::new(10.0, 20.0, 30.0));
        let back = Xform::from_cframe(&xf.to_cframe());
        assert!((back.pos - xf.pos).length() < 1e-5);
        let o = back.orientation_deg();
        assert!((o - Vec3::new(10.0, 20.0, 30.0)).length() < 1e-3, "{o:?}");
    }

    #[test]
    fn ray_hits_box() {
        let r = Ray {
            origin: Vec3::new(0.0, 0.0, 10.0),
            dir: Vec3::NEG_Z,
        };
        let t = r
            .hit_obb(
                &Xform {
                    pos: Vec3::ZERO,
                    rot: Mat3::IDENTITY,
                },
                Vec3::splat(2.0),
            )
            .unwrap();
        assert!((t - 9.0).abs() < 1e-5);
    }

    #[test]
    fn enter_obb_ignores_box_containing_origin() {
        let xf = Xform {
            pos: Vec3::ZERO,
            rot: Mat3::IDENTITY,
        };
        let inside = Ray {
            origin: Vec3::new(0.2, -0.3, 0.4),
            dir: Vec3::NEG_Z,
        };
        assert_eq!(inside.enter_obb(&xf, Vec3::splat(4.0)), None);

        let outside = Ray {
            origin: Vec3::new(0.0, 0.0, 10.0),
            dir: Vec3::NEG_Z,
        };
        let t = outside.enter_obb(&xf, Vec3::splat(4.0)).unwrap();
        assert!((t - 8.0).abs() < 1e-5);
    }

    #[test]
    fn relative_xform_and_ray_math_stay_exact_far_from_origin() {
        let base = Vec3::new(100_000.0, 50_000.0, -100_000.0);
        let parent = Xform { pos: base, rot: Mat3::from_rotation_y(0.7) };
        let child_local = Xform {
            pos: Vec3::new(1.25, -0.5, 2.75),
            rot: Mat3::from_rotation_x(0.4),
        };
        let child_world = cf_mul(&parent, &child_local);
        let recovered = parent.to_local(&child_world);
        assert!(
            (recovered.pos - child_local.pos).length() < 1e-2,
            "to_local pos drift at 100k studs: got {:?}, want {:?}",
            recovered.pos,
            child_local.pos
        );
        // Apply 90° rotation about `base` to a part 2 studs away: no world-origin cancellation.
        let part = Xform { pos: base + Vec3::new(2.0, 0.0, 0.0), rot: Mat3::IDENTITY };
        let rot90 = Xform::round_rotation_if_exact(Mat3::from_rotation_y(std::f32::consts::FRAC_PI_2));
        assert_eq!(rot90.x_axis, Vec3::new(0.0, 0.0, -1.0));
        assert_eq!(rot90.y_axis, Vec3::Y);
        assert_eq!(rot90.z_axis, Vec3::new(1.0, 0.0, 0.0));
        let turned = part.apply_about(base, base, rot90);
        let want = base + Vec3::new(0.0, 0.0, -2.0);
        assert!((turned.pos - want).length() < 1e-4, "apply_about drift: {:?} vs {:?}", turned.pos, want);

        // Closest point on axis at 100k studs stays exact in f64.
        let ray = Ray {
            origin: base + Vec3::new(0.0, 5.0, 20.0),
            dir: Vec3::new(0.125, -0.25, -1.0).normalize(),
        };
        let s = ray.closest_on_line(base, Vec3::X).expect("closest_on_line");
        assert!((s - 2.5).abs() < 1e-3, "expected s≈2.5, got {s}");
    }
}
