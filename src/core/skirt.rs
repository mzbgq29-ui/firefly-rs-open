use super::{body::Pose, pmx::Model};
use glam::*;
pub struct Contacts {
    capsules: Vec<(Vec3, Vec3, f32)>,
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
        Self { capsules }
    }
    pub fn push(&self, mut x: Vec3) -> Vec3 {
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
        x
    }
}
