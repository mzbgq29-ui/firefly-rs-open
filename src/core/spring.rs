use super::{body::Pose, pmx::Model};
use glam::*;
struct Strand {
    index: usize,
    angle: Vec2,
    velocity: Vec2,
    gain: f32,
    phase: f32,
}
pub struct Wind {
    pub strength: f32,
    pub gust: f32,
    pub direction: f32,
    pub spread: f32,
    pub charge: f32,
    pub lateral: f32,
    pub press: f32,
}
pub struct Springs {
    strands: Vec<Strand>,
    last: Vec3,
    speed: Vec3,
    ready: bool,
}
impl Springs {
    pub fn new(m: &Model) -> Self {
        let mut strands = vec![];
        for (index, b) in m.bones.iter().enumerate() {
            let name = &b.name;
            let gain = if name.starts_with("qz") {
                0.32
            } else if name.starts_with("wt") || name.starts_with("Coat") {
                0.23
            } else if name.starts_with("hf") {
                0.62
            } else if name.starts_with("Butterfly") {
                0.24
            } else if name.starts_with("Hair") {
                1.4
            } else if ["hb", "jd", "hbd", "xda", "sdb", "xd"]
                .iter()
                .any(|x| name.contains(*x))
            {
                1.
            } else {
                continue;
            };
            strands.push(Strand {
                index,
                angle: Vec2::ZERO,
                velocity: Vec2::ZERO,
                gain,
                phase: b.p.z * 0.53 + b.p.x * 0.19,
            })
        }
        Self {
            strands,
            last: Vec3::ZERO,
            speed: Vec3::ZERO,
            ready: false,
        }
    }
    pub fn step(&mut self, m: &Model, p: &mut Pose, t: f32, cycle: Option<f32>, field: Wind) {
        let head = p.joint(m, 15);
        let speed = if self.ready {
            (head - self.last) * 60.
        } else {
            Vec3::ZERO
        };
        let accel = p.skin[2].q.conjugate() * ((speed - self.speed) * 60.).clamp_length_max(20.);
        self.ready = true;
        self.last = head;
        self.speed = speed;
        for s in &mut self.strands {
            let f = cycle.map_or(t * 2.3, |a| 2. * a) + s.phase;
            let wind = vec2(
                0.005 * f.sin(),
                0.009 * cycle.map_or(f * 0.8, |a| a + 0.8 * s.phase).cos()
                    + 0.004 * (cycle.map_or(t * 4., |a| 4. * a) + s.phase).sin(),
            );
            let b = &m.bones[s.index];
            let side = b.p.x.signum();
            let proximity = (1. - (field.direction - side * 0.34).abs()).clamp(0.15, 1.);
            let gust = field.gust * proximity;
            let mut goal = (wind * field.strength
                + vec2(-accel.y, accel.x) * 0.0018
                + vec2(0.025, -0.033 * side) * gust)
                * s.gain;
            // Counter the outward fan of the authored shoulder ribbons in rest pose.
            if matches!(s.index, 315 | 329) {
                p.local[s.index].q *=
                    Quat::from_rotation_x(-0.37) * Quat::from_rotation_y(side * 0.29);
            }
            if b.name.starts_with("qz_0_") {
                let radial = vec2(b.p.y, -b.p.x).normalize_or_zero();
                goal += radial * (field.spread * 0.28 + gust * 0.17);
            } else if b.name.starts_with("hf") || b.name.contains("jd") || b.name.starts_with("wt")
            {
                goal += vec2(
                    0.019 * field.charge + 0.009 * field.spread,
                    -side * 0.017 * field.spread,
                );
            }
            // Positive X crosswind, from the raised-hand side. The shoulder
            // streamers catch more air than the inner locks. Keep pleats under
            // the left palm down while the free edges rotate around their roots.
            let air = field.lateral;
            let flutter = 1. + 0.115 * (t * 7.52 + s.phase).sin();
            let push = air * flutter;
            let name = &b.name;
            if name.starts_with("hf") {
                goal += vec2(0.025, -0.066) * push;
            } else if name.contains("jd") || name.starts_with("Coat") {
                goal += vec2(0.022, -0.052) * push;
            } else if name.starts_with("Butterfly") {
                goal += vec2(0.082, -0.24) * air * (1. + 0.32 * (11. * t + s.phase).sin());
            } else if name.starts_with("Hair") {
                goal += vec2(0.02, -0.093) * push;
            } else if name.contains("hb") || name.contains("xd") || name.contains("sdb") {
                goal += vec2(0.032, -0.092) * push;
            } else if name.starts_with("wt") {
                goal += vec2(0.009, -0.012) * push;
            } else if name.starts_with("qz_0_") {
                let radial = vec2(b.p.y + 0.32, -b.p.x).normalize_or_zero();
                let pin = (b.p.x / 1.38).clamp(0., 1.) * field.press;
                goal += (radial * 0.163 + vec2(0.048, -0.125)) * push * (1. - 0.83 * pin);
            }
            // Roots respond first. Long ends trail the same gesture with more inertia.
            let trail = ((17. - b.p.z) / 8.).clamp(0., 1.);
            let rate = 12.4 - 4.35 * trail;
            s.velocity += ((goal - s.angle) * (rate * rate) - s.velocity * (rate * 1.36)) / 60.;
            s.angle += s.velocity / 60.;
            p.local[s.index].q *=
                Quat::from_rotation_x(s.angle.x) * Quat::from_rotation_y(s.angle.y)
        }
    }
}
