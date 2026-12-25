//! Z-up hand frame. X follows the forearm, Y points towards the little
//! finger and Z is the palm normal on the right hand (opposite on the left).
use super::{body::Pose, pmx::Model, rig};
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
    let base = if w == rig::R_WRIST {
        rig::R_FINGERS
    } else {
        rig::L_FINGERS
    };
    frame(
        m.bones[w].p - m.bones[w - 7].p,
        m.bones[base + 12].p - m.bones[base + 6].p,
    )
}

pub struct Wrist {
    angles: Vec3,
    valid: bool,
    basis: Quat,
    upper_axis: Vec3,
}
impl Wrist {
    pub fn new(m: &Model, w: usize) -> Self {
        Self {
            angles: Vec3::ZERO,
            valid: false,
            basis: bind(m, w),
            upper_axis: (m.bones[w - 7].p - m.bones[w - 12].p).normalize(),
        }
    }
    pub fn relax(&mut self, p: &mut Pose, w: usize, lower: Quat, chest: Quat, side: f32) -> Quat {
        let basis = self.basis;
        let rest = lower * basis;
        let forward = chest * vec3(side * 0.245, -0.115, -1.).normalize();
        let lateral = -side * (chest * vec3(-side, -0.2, -0.08)).cross(forward);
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
        let upper =
            Quat::from_axis_angle(self.upper_axis, (self.angles.x * 0.245).clamp(-0.62, 0.62));
        p.local[w - 11].q = upper;
        p.local[w - 7].q = upper.conjugate() * p.local[w - 7].q;
        // Resolve the split explicitly. The inherited PMX helper bones use
        // shortest-path slerp; beyond pi compensate their wrapped fraction.
        let twist_axis = basis * Vec3::X;
        let twist = Quat::from_axis_angle(twist_axis, self.angles.x);
        let wrapped = self.angles.x.sin().atan2(self.angles.x.cos());
        for j in 1..=3 {
            p.local[w - 6 + j].q =
                Quat::from_axis_angle(twist_axis, (self.angles.x - wrapped) * j as f32 * 0.25);
        }
        p.local[w - 6].q = twist;
        let bend = Quat::from_rotation_y(self.angles.y) * Quat::from_rotation_z(self.angles.z);
        p.local[w].q = basis * bend * basis.conjugate();
        lower * twist * p.local[w].q
    }
}
pub fn fingers(local: &mut [super::body::Transform], root: usize, side: f32, curl: f32) {
    // Pinky through index, with different MCP flexion and abduction.
    for (offset, amount, spread) in [
        (12, 1.37, 0.11),
        (9, 1.14, 0.046),
        (0, 0.93, -0.018),
        (6, 0.69, -0.081),
    ] {
        for (j, gain) in [0.73, 1.04, 0.63].into_iter().enumerate() {
            let bend = curl * amount * gain;
            let splay = if j == 0 { spread * 0.48 } else { 0. };
            local[root + offset + j].q =
                Quat::from_rotation_z(side * splay) * Quat::from_rotation_y(side * bend)
        }
    }
    for (j, gain) in [0.44, 0.73, 0.83].into_iter().enumerate() {
        let thumb = curl * 0.59 * gain;
        local[root + 3 + j].q =
            Quat::from_euler(EulerRot::ZXY, -side * 0.04, -thumb * 0.7, side * thumb);
    }
}
