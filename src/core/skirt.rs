use super::{body::Pose, pmx::Model};
use glam::*;
pub struct Contacts {
    capsules: Vec<(Vec3, Vec3, f32)>,
    thighs: [(Vec3, Vec3); 2],
    center: Vec3,
    to_local: Quat,
}
impl Contacts {
    pub fn new(m: &Model, p: &Pose, hand: bool, arm: bool) -> Self {
        let mut capsules = Vec::with_capacity(4);
        for (elbow, wrist, finger) in [(24, 31, 87), (42, 49, 118)] {
            let w = p.joint(m, wrist);
            if hand {
                capsules.push((w, p.joint(m, finger), 0.43))
            }
            if arm {
                capsules.push((p.joint(m, elbow), w, 0.52))
            }
        }
        let thighs = [(68, 69), (72, 73)].map(|(i, j)| (p.joint(m, i), p.joint(m, j)));
        Self {
            capsules,
            thighs,
            center: p.joint(m, 13),
            to_local: p.skin[13].q.conjugate(),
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
        let shell_offset = 0.045 * local_n.y.max(0.);
        let rear =
            (1.38 + 1.32 * flare) * (1. - (local.x / radius).powi(2)).max(0.).sqrt() + shell_offset;
        local.y += (rear - local.y).max(0.) * influence;
        self.center + self.to_local.conjugate() * local
    }
    pub fn push(&self, mut x: Vec3, n: Vec3) -> Vec3 {
        if x.z > 13.5 {
            return x;
        }
        for &(a, b, r) in &self.capsules {
            let ray = b - a;
            let d = x - a - ray * ((x - a).dot(ray) / ray.length_squared().max(1e-6)).clamp(0., 1.);
            if d.length_squared() < r * r {
                x += d.normalize_or_zero() * (r - d.length()).min(0.28)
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
            for &(hip, knee) in &self.thighs {
                let along = ((hip.z - x.z) / (hip.z - knee.z).max(0.01)).clamp(0., 1.);
                let center = self.to_local * (hip.lerp(knee, along) - self.center);
                // The mesh here includes the outer stocking seam. Give the
                // inward folds enough clearance when a knee is forward of the hip.
                let radius = 1.116 - 0.145 * along + 0.078 * (-dir.y).max(0.);
                limit = limit.max(dir.dot(center.truncate()) + radius);
            }
            let shell_offset = 0.025 * local_n.truncate().dot(dir).max(0.);
            let gap = limit + shell_offset - dir.dot(u.truncate());
            // Ease into contact so an inset pleat does not pop between frames.
            let correction = if gap > 0.085 {
                gap
            } else {
                (gap + 0.085).max(0.).powi(2) / 0.34
            };
            x += self.to_local.conjugate() * (dir * correction * hem).extend(0.);
        }
        x
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn forward_thigh_support_rotates_with_the_pelvis() {
        for yaw in [0., 1.5, -2.3] {
            let rot = Quat::from_rotation_z(yaw);
            let c = Contacts {
                capsules: vec![],
                thighs: [-1., 1.].map(|x| (rot * vec3(x, 0., 12.), rot * vec3(x, -1.2, 7.))),
                center: vec3(0., 0., 13.),
                to_local: rot.conjugate(),
            };
            let fold = rot * vec3(1., -1.24, 10.);
            let adjusted = rot.conjugate() * c.push(fold, rot * Vec3::NEG_Y);
            assert!(adjusted.y < -1.52 && (adjusted.z - 10.).abs() < 1e-5);
            let outside = rot * vec3(1., -2.8, 10.);
            assert!(c.push(outside, rot * Vec3::NEG_Y).distance(outside) < 1e-5);
        }
    }

    #[test]
    fn drape_preserves_coat_tail_thickness() {
        let c = Contacts {
            capsules: vec![],
            thighs: [(Vec3::ZERO, Vec3::NEG_Z); 2],
            center: vec3(0., 0., 13.),
            to_local: Quat::IDENTITY,
        };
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
