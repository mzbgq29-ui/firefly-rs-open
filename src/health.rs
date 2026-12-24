//! One sample per simulation step; use deformed joints, never pixels from
//! the camera. Distances are in the character's Z-up PMX units.
use crate::core::{
    choreography::DURATION,
    hand,
    motion::{Motion, FEELINGS, GESTURES, PROPS},
};
use glam::*;
fn distance(p: Vec3, a: Vec3, b: Vec3) -> f32 {
    let v = b - a;
    p.distance(a + v * ((p - a).dot(v) / v.length_squared().max(1e-8)).clamp(0., 1.))
}
fn segments(a: Vec3, b: Vec3, c: Vec3, d: Vec3) -> f32 {
    let u = b - a;
    let v = d - c;
    let n = u.cross(v);
    let den = n.length_squared();
    let mut gap = distance(a, c, d)
        .min(distance(b, c, d))
        .min(distance(c, a, b))
        .min(distance(d, a, b));
    if den > 1e-8 {
        let s = (c - a).cross(v).dot(n) / den;
        let t = (c - a).cross(u).dot(n) / den;
        if (0.0..=1.).contains(&s) && (0.0..=1.).contains(&t) {
            gap = gap.min(a.lerp(b, s).distance(c.lerp(d, t)))
        }
    }
    gap
}
#[test]
fn every_gesture_at_sixty_hz() {
    let models = crate::native::models().unwrap();
    let m = &models[0];
    let mut failures = Vec::new();
    for (g, name) in GESTURES.iter().enumerate() {
        let mut motion = Motion::new(m, FEELINGS[g], PROPS[g], g).unwrap();
        let mut previous = vec![Quat::IDENTITY; m.bones.len()];
        let mut worst = [(0_f32, 0_usize, 0_usize); 11];
        let duration = if g == 0 { 19.5 } else { DURATION[g] + 0.3 };
        let camera = vec3(0., -58., 12.);
        for frame in 0..=(duration * 60.).ceil() as usize {
            motion.tick(m, camera);
            let pose = &motion.pose;
            let at = |i| pose.joint(m, i);
            let mut note = |slot: usize, error: f32, index: usize| {
                if error > worst[slot].0 {
                    worst[slot] = (error, frame, index);
                }
            };
            for (k, (x, last)) in pose.skin.iter().zip(&mut previous).enumerate() {
                assert!(
                    x.q.is_finite() && x.q.is_normalized() && x.t.is_finite(),
                    "{name}:{frame}:{k}"
                );
                if frame != 0 {
                    let radians = last.angle_between(x.q);
                    note(0, radians.to_degrees() - 52., k);
                }
                *last = x.q;
            }
            for (w, base) in [(31, 86), (49, 117)] {
                let q = hand::bind(m, w);
                let joint = q.conjugate() * (pose.skin[w - 6].q.conjugate() * pose.skin[w].q) * q;
                let (flex, side, axial) = joint.to_euler(EulerRot::YZX);
                note(1, flex.abs() - hand::FLEX - 1e-5, w);
                note(1, side.abs() - hand::DEVIATION - 1e-5, w);
                note(1, axial.abs() - 1e-4, w);
                if matches!(g, 0 | 2 | 7 | 9 | 12 | 13) {
                    for offset in [0, 3, 6, 9, 12, 15] {
                        let (pt, radius) = if offset == 15 {
                            (at(w).lerp(at(base), 0.53), 0.26)
                        } else {
                            let end = base + offset + 2;
                            (at(end) + 0.65 * (at(end) - at(end - 1)), 0.079)
                        };
                        let head = pose.skin[15].point(vec3(0., -0.035, 18.86));
                        let face = pose.skin[15].point(vec3(0., -0.65, 18.56));
                        let chest = pose.skin[12].point(vec3(0., -0.57, 15.48));
                        note(2, 1.19 + radius - pt.distance(head), base + offset);
                        note(3, 0.78 + radius - pt.distance(face), base + offset);
                        note(4, 1.32 + radius - pt.distance(chest), base + offset);
                    }
                }
            }
            if matches!(g, 2 | 5 | 9 | 11) {
                for i in [86, 89, 92, 95, 98] {
                    for j in [117, 120, 123, 126, 129] {
                        let tip = |k: usize| at(k + 2) + 0.65 * (at(k + 2) - at(k + 1));
                        let gap = segments(at(i), tip(i), at(j), tip(j));
                        note(9, 0.144 - gap, i * 1000 + j);
                    }
                }
            }
            if matches!(g, 2 | 5) {
                let device = motion.attachment(m);
                let axis = |z| device.point(vec3(0., 0., z));
                for finger in [86, 89, 92, 95, 98, 117, 120, 123, 126, 129] {
                    let tip = at(finger + 2) + 0.65 * (at(finger + 2) - at(finger + 1));
                    for (lo, hi, r) in [(2.52, 3.55, 0.39), (3.55, 4.09, 0.29)] {
                        note(
                            10,
                            r + 0.079 - segments(axis(lo), axis(hi), at(finger), tip),
                            finger,
                        );
                    }
                }
            }
            if matches!(g, 4 | 10) {
                let grip = motion.attachment(m);
                let a = grip.point(vec3(0., 0., 3.62));
                let b = grip.point(vec3(0., 0., 14.52));
                for (i, j, r) in [(2, 13, 1.55), (13, 14, 1.5), (14, 15, 0.88)] {
                    note(5, r + 0.47 - segments(a, b, at(i), at(j)), i);
                }
                note(5, 0.54 - segments(a, b, at(24), at(31)), 24);
            }
            if matches!(g, 5 | 6) {
                for i in [58, 62] {
                    let knee = at(i + 1);
                    let angle = (knee - at(i)).angle_between(at(i + 2) - knee).to_degrees();
                    note(6, angle - 32., i);
                    let bend = knee - at(i).lerp(at(i + 2), 0.49);
                    let outside = pose.skin[2].q * Vec3::X * if i == 58 { -1. } else { 1. };
                    note(7, -bend.dot(outside) - 0.34, i);
                }
                note(8, 1.06 - at(59).distance(at(63)), 59);
            }
        }
        for (idx, (error, frame, bone)) in worst.into_iter().enumerate() {
            if error > 0. {
                let metric = [
                    "angular step",
                    "wrist",
                    "head",
                    "face",
                    "chest",
                    "sword",
                    "knee flex",
                    "valgus",
                    "knee gap",
                    "hand overlap",
                    "device shell",
                ][idx];
                failures.push(format!(
                    "{name} tick={frame} bone={bone} {metric} excess={error:0.4}"
                ));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn rigid_mount_follows_the_wrist() {
    let models = crate::native::models().unwrap();
    let m = &models[0];
    for g in [2, 4, 5, 10] {
        let mut motion = Motion::new(m, FEELINGS[g], PROPS[g], g).unwrap();
        let mut mount = None;
        for tick in 0..(60. * DURATION[g]) as usize {
            motion.tick(m, vec3(0., -58., 12.));
            let hand = motion.pose.skin[31];
            let prop = motion.attachment(m);
            let rotation = hand.q.conjugate() * prop.q;
            let origin = hand.q.conjugate() * (prop.t - hand.t);
            let (q, t) = *mount.get_or_insert((rotation, origin));
            assert!(
                rotation.dot(q).abs() > 0.99999 && origin.distance(t) < 0.0001,
                "{} tick={tick}",
                GESTURES[g]
            );
        }
    }
}

#[test]
fn full_body_sword_sweep_includes_the_tip() {
    use crate::core::live_app::{Live, Scene};
    let mut live = Live::new(
        Scene::load(crate::native::models().unwrap(), 3, 2, 10).unwrap(),
        0,
    );
    live.target.yaw = -13_f32.to_radians();
    for tick in 0..240 {
        let view = live.advance(1. / 60., 0.8);
        let weapon = live.scene.motion.attachment(&live.scene.models[0]);
        for v in &live.scene.models[2].vertices {
            let point = view.vp.project_point3(weapon.point(v.p));
            assert!(
                point.truncate().abs().max_element() < 0.993,
                "{tick} {point}"
            );
        }
    }
}
