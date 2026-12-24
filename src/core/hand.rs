//! Z-up hand frame. X follows the forearm, Y points towards the little
//! finger and Z is the palm normal on the right hand (opposite on the left).
use super::{
    body::{Pose, Transform},
    pmx::Model,
};
use glam::*;

pub const FLEX: f32 = 55. * std::f32::consts::PI / 180.;
pub const DEVIATION: f32 = 25. * std::f32::consts::PI / 180.;
fn frame(x: Vec3, y: Vec3) -> Quat {
    let x = x.normalize();
    let z = x
        .cross(y)
        .try_normalize()
        .unwrap_or_else(|| x.any_orthogonal_vector());
    Quat::from_mat3(&Mat3::from_cols(x, z.cross(x), z)).normalize()
}
pub fn bind(m: &Model, w: usize) -> Quat {
    let base = if w == 31 { 86 } else { 117 };
    frame(
        m.bones[w].p - m.bones[w - 7].p,
        m.bones[base + 12].p - m.bones[base + 6].p,
    )
}

#[derive(Default)]
pub struct Wrist {
    angles: Vec3,
    valid: bool,
}
pub struct Intent {
    pub forward: Vec3,
    pub palm: Vec3,
    pub blade: Option<Vec3>,
}
impl Wrist {
    pub fn solve(&mut self, m: &Model, p: &mut Pose, w: usize, lower: Quat, goal: Intent) -> Quat {
        let side = if w == 31 { -1. } else { 1. };
        let basis = bind(m, w);
        let rest = lower * basis;
        let axis = rest * Vec3::X;
        let mut forward = goal.forward.try_normalize().unwrap_or(axis);
        let lateral = if let Some(blade) = goal.blade {
            // The blade is a fixed axis in the grip. Aim by pronating the
            // forearm, with the fingers closing across the grip, not along it.
            let d = blade.normalize();
            let along = (axis - d * axis.dot(d))
                .try_normalize()
                .unwrap_or_else(|| d.any_orthogonal_vector());
            forward = along * 0.94 + d * 0.342;
            along * 0.342 - d * 0.94
        } else {
            -side * goal.palm.cross(forward)
        };
        // Transport the desired lateral direction into the forearm cross section.
        // A limit on axial speed and shortest-path unwrapping avoid wrist flips.
        let to_bind = rest.conjugate();
        let local = to_bind * forward;
        let hinted = to_bind * lateral;
        let roll = if hinted.y * hinted.y + hinted.z * hinted.z < 0.0001 {
            self.angles.x
        } else {
            hinted.z.atan2(hinted.y)
        };
        let unrolled = Quat::from_rotation_x(-roll) * local;
        let flex = (-unrolled.z)
            .atan2(unrolled.x.max(0.045))
            .clamp(-FLEX, FLEX);
        let deviation = unrolled
            .y
            .clamp(-1., 1.)
            .asin()
            .clamp(-DEVIATION, DEVIATION);
        let target = vec3(roll, flex, deviation);
        if !self.valid {
            self.angles = target;
            self.valid = true;
        } else {
            let mut delta = target - self.angles;
            delta.x = delta.x.sin().atan2(delta.x.cos());
            let cap = vec3(0.105, 0.077, 0.061);
            self.angles += (delta * 0.39).clamp(-cap, cap);
        }
        // The PMX helper bones receive 25/50/75% via their native append ratios.
        // Distribute the net axial roll across the upper and lower twist chains.
        let upper_axis = (m.bones[w - 7].p - m.bones[w - 12].p).normalize();
        let upper = Quat::from_axis_angle(upper_axis, (self.angles.x * 0.245).clamp(-0.62, 0.62));
        p.local[w - 11].q = upper;
        p.local[w - 7].q = upper.conjugate() * p.local[w - 7].q;
        // Resolve the split explicitly. The inherited PMX helper bones use
        // shortest-path slerp; beyond pi compensate their wrapped fraction.
        let twist = Quat::from_axis_angle(basis * Vec3::X, self.angles.x);
        let wrapped = self.angles.x.sin().atan2(self.angles.x.cos());
        for j in 1..=3 {
            p.local[w - 6 + j].q =
                Quat::from_axis_angle(basis * Vec3::X, (self.angles.x - wrapped) * j as f32 * 0.25);
        }
        p.local[w - 6].q = twist;
        let bend = Quat::from_rotation_y(self.angles.y) * Quat::from_rotation_z(self.angles.z);
        p.local[w].q = basis * bend * basis.conjugate();
        lower * twist * p.local[w].q
    }
}
pub fn attachment(p: &Pose, m: &Model, prop: usize) -> Transform {
    let grip = p.skin[31].q * bind(m, 31);
    let wrist = p.joint(m, 31);
    let (orientation, offset, pivot) = if prop == 1 {
        // Seat the shell's lower rim on the thenar pad. The axis and the
        // contact point are constant in hand space, even during lift-off.
        (
            Quat::from_rotation_z(std::f32::consts::FRAC_PI_2),
            vec3(0.72, 0.195, 0.335),
            vec3(0., 0., 2.12),
        )
    } else {
        let blade = vec3(0.342, -0.94, 0.).normalize();
        let across = Vec3::Z.cross(blade);
        (
            Quat::from_mat3(&Mat3::from_cols(across, Vec3::Z, blade)),
            vec3(0.827, 0., 0.208),
            vec3(0., 0., 2.31),
        )
    };
    let q = grip * orientation;
    Transform {
        q,
        t: wrist + grip * offset - q * pivot,
    }
}
