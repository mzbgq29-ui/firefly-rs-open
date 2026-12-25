use super::{body::Pose, pmx::Model, rig};
use glam::*;
pub fn bend(a: f32, b: f32, ray: Vec3, pole: Vec3) -> (Vec3, Vec3) {
    let u = ray.try_normalize().unwrap_or(Vec3::NEG_Z);
    let d = ray.length().clamp((a - b).abs() + 1e-4, a + b - 1e-4);
    let x = (a * a - b * b + d * d) / (2. * d);
    let v = (pole - u * pole.dot(u))
        .try_normalize()
        .unwrap_or_else(|| u.any_orthogonal_vector());
    (u * x + v * (a * a - x * x).max(0.).sqrt(), u * d)
}
// Chains here have optional identity twist helpers between joints.
pub fn solve(m: &Model, p: &mut Pose, [i, j, k]: [usize; 3], target: Vec3, pole: Vec3) -> Quat {
    let a = m.bones[j].p - m.bones[i].p;
    let b = m.bones[k].p - m.bones[j].p;
    let parent = p.skin[m.bones[i].parent].q;
    let (elbow, end) = bend(a.length(), b.length(), target - p.joint(m, i), pole);
    // Solve swing in the parent frame. A world-space shortest arc would
    // change branch halfway through a turn, even for a stationary elbow.
    let upper =
        parent * Quat::from_rotation_arc(a.normalize(), parent.conjugate() * elbow.normalize());
    let lower = upper
        * Quat::from_rotation_arc(b.normalize(), upper.conjugate() * (end - elbow).normalize());
    p.local[i].q = parent.conjugate() * upper;
    p.local[j].q = upper.conjugate() * lower;
    lower
}
pub fn feet(m: &Model, p: &mut Pose) {
    for (i, goal) in [(rig::R_LEG, rig::R_FOOT_IK), (rig::L_LEG, rig::L_FOOT_IK)] {
        let target = p.joint(m, goal);
        let toe = (p.skin[goal].q * Vec3::NEG_Y)
            .with_z(0.)
            .normalize_or_zero();
        let q = solve(m, p, [i, i + 1, i + 2], target, toe);
        p.local[i + 2].q = q.conjugate() * p.skin[goal].q;
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reaches_and_clamps() {
        for y in [0., 1., 3., 10.] {
            let (e, w) = bend(2., 2., Vec3::Y * y, Vec3::Z);
            assert!((e.length() - 2.).abs() < 1e-4);
            assert!(((w - e).length() - 2.).abs() < 1e-4);
            assert!(w.length() <= 4.)
        }
    }
}
