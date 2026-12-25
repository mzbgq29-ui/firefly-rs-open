use super::{body::Pose, pmx::Model, rig};
use glam::*;

#[derive(Clone, Copy, Default)]
struct Capsule {
    a: Vec3,
    ray: Vec3,
    inv_len_sq: f32,
    r: f32,
    r_sq: f32,
}

#[derive(Clone, Copy)]
struct Thigh {
    hip_z: f32,
    inv_dz: f32,
    local_hip: Vec2,
    local_knee: Vec2,
}

#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
#[repr(C)]
pub struct ContactsUbo {
    pub cap_a: [[f32; 4]; 4],
    pub cap_ray: [[f32; 4]; 4],
    pub thigh_a: [[f32; 4]; 2],
    pub thigh_b: [[f32; 4]; 2],
    pub pelvis_center: [f32; 4],
    pub to_local_q: [f32; 4],
    pub from_local_q: [f32; 4],
}

pub struct Contacts {
    capsules: [Capsule; 4],
    capsule_count: usize,
    thighs: [Thigh; 2],
    center: Vec3,
    to_local: Quat,
    from_local: Quat,
}

impl Contacts {
    pub fn new(m: &Model, p: &Pose, hand: bool, arm: bool) -> Self {
        let mut capsules = [Capsule::default(); 4];
        let mut capsule_count = 0;
        let mut push_cap = |a: Vec3, b: Vec3, r: f32| {
            let ray = b - a;
            capsules[capsule_count] = Capsule {
                a,
                ray,
                inv_len_sq: 1. / ray.length_squared().max(1e-6),
                r,
                r_sq: r * r,
            };
            capsule_count += 1;
        };
        for (elbow, wrist, finger) in [
            (rig::R_ELBOW, rig::R_WRIST, rig::R_FINGERS + 1),
            (rig::L_ELBOW, rig::L_WRIST, rig::L_FINGERS + 1),
        ] {
            let w = p.joint(m, wrist);
            if hand {
                push_cap(w, p.joint(m, finger), 0.43);
            }
            if arm {
                push_cap(p.joint(m, elbow), w, 0.52);
            }
        }
        let center = p.joint(m, rig::PELVIS);
        let to_local = p.skin[rig::PELVIS].q.conjugate();
        let make_thigh = |(i, j): (usize, usize)| {
            let hip = p.joint(m, i);
            let knee = p.joint(m, j);
            Thigh {
                hip_z: hip.z,
                inv_dz: 1. / (hip.z - knee.z).max(0.01),
                local_hip: (to_local * (hip - center)).truncate(),
                local_knee: (to_local * (knee - center)).truncate(),
            }
        };
        Self {
            capsules,
            capsule_count,
            thighs: [
                make_thigh((rig::R_THIGH, rig::R_KNEE)),
                make_thigh((rig::L_THIGH, rig::L_KNEE)),
            ],
            center,
            to_local,
            from_local: to_local.conjugate(),
        }
    }

    pub fn to_ubo(&self) -> ContactsUbo {
        let mut cap_a = [[0.; 4]; 4];
        let mut cap_ray = [[0.; 4]; 4];
        for i in 0..self.capsule_count {
            let c = self.capsules[i];
            cap_a[i] = [c.a.x, c.a.y, c.a.z, c.r];
            cap_ray[i] = [c.ray.x, c.ray.y, c.ray.z, c.inv_len_sq];
        }
        ContactsUbo {
            cap_a,
            cap_ray,
            thigh_a: self
                .thighs
                .map(|t| [t.local_hip.x, t.local_hip.y, t.hip_z, t.inv_dz]),
            thigh_b: self
                .thighs
                .map(|t| [t.local_knee.x, t.local_knee.y, 0., 0.]),
            pelvis_center: [
                self.center.x,
                self.center.y,
                self.center.z,
                self.capsule_count as f32,
            ],
            to_local_q: self.to_local.to_array(),
            from_local_q: self.from_local.to_array(),
        }
    }

    // Rear ribbons ride outside a tapered elliptical torso/hip collider.
    // Keep the two edges on their authored sides of the sagittal plane and
    // preserve front/back shell thickness so inner linings never Z-fight on mobile GPUs.
    pub fn drape(&self, x: Vec3, n: Vec3, rest_x: f32) -> Vec3 {
        let mut local = self.to_local * (x - self.center);
        let local_n = (self.to_local * n).normalize_or_zero();
        let influence = ((2.6 - local.z) / 1.8).clamp(0., 1.);
        let side = rest_x.signum();
        local.x += side * (0.37 - side * local.x).max(0.) * influence;
        let flare = ((-local.z + 0.3) / 3.1).clamp(0., 1.);
        let radius = 1.7 + 1.09 * flare;
        let shell_offset = 0.06 * local_n.y.max(0.);
        let rear =
            (1.38 + 1.32 * flare) * (1. - (local.x / radius).powi(2)).max(0.).sqrt() + shell_offset;
        local.y += (rear - local.y).max(0.) * influence;
        self.center + self.from_local * local
    }

    pub fn push(&self, mut x: Vec3, n: Vec3) -> Vec3 {
        if x.z > 13.5 {
            return x;
        }
        for c in &self.capsules[..self.capsule_count] {
            let d = x - c.a - c.ray * ((x - c.a).dot(c.ray) * c.inv_len_sq).clamp(0., 1.);
            let len_sq = d.length_squared();
            if len_sq < c.r_sq {
                let len = len_sq.sqrt();
                let dir = if len > 0. { d / len } else { Vec3::ZERO };
                x += dir * (c.r - len).min(0.28);
            }
        }
        // Support the fabric outside both thighs. A convex support plane keeps
        // neighbouring pleats on the same side even when the knees cross.
        let u = self.to_local * (x - self.center);
        let local_n = (self.to_local * n).normalize_or_zero();
        let hem = ((-u.z - 0.58) / 1.3).clamp(0., 1.);
        if hem > 0. {
            let dir = (u.truncate() * vec2(0.55, 1.)).normalize_or_zero();
            let mut limit = 0_f32;
            for th in &self.thighs {
                let along = ((th.hip_z - x.z) * th.inv_dz).clamp(0., 1.);
                let center = th.local_hip.lerp(th.local_knee, along);
                // The mesh here includes the outer stocking seam. Give the
                // inward folds enough clearance when a knee is forward of the hip.
                let radius = 1.116 - 0.145 * along + 0.078 * (-dir.y).max(0.);
                limit = limit.max(dir.dot(center) + radius);
            }
            let shell_offset = 0.025 * local_n.truncate().dot(dir).max(0.);
            let gap = limit + shell_offset - dir.dot(u.truncate());
            // Ease into contact so an inset pleat does not pop between frames.
            let correction = if gap > 0.085 {
                gap
            } else {
                (gap + 0.085).max(0.).powi(2) / 0.34
            };
            x += self.from_local * (dir * correction * hem).extend(0.);
        }
        x
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn from_thighs(thighs: [(Vec3, Vec3); 2], center: Vec3, to_local: Quat) -> Contacts {
        let thighs = thighs.map(|(hip, knee)| Thigh {
            hip_z: hip.z,
            inv_dz: 1. / (hip.z - knee.z).max(0.01),
            local_hip: (to_local * (hip - center)).truncate(),
            local_knee: (to_local * (knee - center)).truncate(),
        });
        Contacts {
            capsules: [Capsule::default(); 4],
            capsule_count: 0,
            thighs,
            center,
            to_local,
            from_local: to_local.conjugate(),
        }
    }

    #[test]
    fn forward_thigh_support_rotates_with_the_pelvis() {
        for yaw in [0., 1.5, -2.3] {
            let rot = Quat::from_rotation_z(yaw);
            let c = from_thighs(
                [-1., 1.].map(|x| (rot * vec3(x, 0., 12.), rot * vec3(x, -1.2, 7.))),
                vec3(0., 0., 13.),
                rot.conjugate(),
            );
            let fold = rot * vec3(1., -1.24, 10.);
            let adjusted = rot.conjugate() * c.push(fold, rot * Vec3::NEG_Y);
            assert!(adjusted.y < -1.52 && (adjusted.z - 10.).abs() < 1e-5);
            let outside = rot * vec3(1., -2.8, 10.);
            assert!(c.push(outside, rot * Vec3::NEG_Y).distance(outside) < 1e-5);
        }
    }

    #[test]
    fn drape_preserves_coat_tail_thickness() {
        let c = from_thighs(
            [(Vec3::ZERO, Vec3::NEG_Z); 2],
            vec3(0., 0., 13.),
            Quat::IDENTITY,
        );
        let inner = c.drape(vec3(1.2, 1.0, 10.5), Vec3::NEG_Y, 1.2);
        let outer = c.drape(vec3(1.2, 1.04, 10.5), Vec3::Y, 1.2);
        assert!(
            outer.y - inner.y >= 0.04,
            "inner={} outer={}",
            inner.y,
            outer.y
        );
    }
}
