use super::{body::Pose, pmx::Model, rig};
use glam::*;

const RIBBON_CURVE: [f32; 14] = [
    0., -0.018, -0.065, -0.135, -0.138, -0.111, -0.085, -0.046, -0.021, -0.01, 0.013, 0.024, 0.03,
    0.,
];
const RIBBON_DRAW: [f32; 14] = [
    0., 0.036, 0.079, 0.102, 0.083, 0.055, 0.034, 0.006, -0.021, -0.035, -0.052, -0.04, -0.019, 0.,
];

struct Strand {
    index: usize,
    angle: Vec2,
    velocity: Vec2,
    side: f32,
    gain: f32,
    phase: f32,
    push_gain: Vec2,
    gust_radial: Vec2,
    ribbon_rest: Option<Quat>,
    stiffness: f32,
    damping: f32,
}

pub struct Wind {
    pub strength: f32,
    pub gust: f32,
    pub direction: f32,
}

pub struct Springs {
    strands: Vec<Strand>,
    last: Vec3,
    speed: Vec3,
    ready: bool,
}

pub(crate) fn spring_gain(name: &str) -> Option<f32> {
    if name.starts_with("qz") {
        Some(0.32)
    } else if name.starts_with("wt") || name.starts_with("Coat") {
        Some(0.23)
    } else if name.starts_with("hf") {
        Some(0.62)
    } else if name.starts_with("Butterfly") {
        Some(0.24)
    } else if name.starts_with("Hair") {
        Some(1.4)
    } else if ["hb", "jd", "hbd", "xda", "sdb", "xd"]
        .iter()
        .any(|x| name.contains(*x))
    {
        Some(1.)
    } else {
        None
    }
}

pub(crate) fn is_spring_bone(name: &str) -> bool {
    spring_gain(name).is_some()
}

impl Springs {
    pub fn new(m: &Model) -> Self {
        let mut strands = Vec::new();
        for (index, b) in m.bones.iter().enumerate() {
            let name = &b.name;
            let Some(mut gain) = spring_gain(name) else {
                continue;
            };
            let side = b.p.x.signum();
            let ribbon_rest = if (rig::RIBBON_START..rig::RIBBON_END).contains(&index) {
                let link = (index - rig::RIBBON_START) % 14;
                gain *= 0.55;
                Some(
                    Quat::from_rotation_x(RIBBON_CURVE[link])
                        * Quat::from_rotation_y(side * RIBBON_DRAW[link]),
                )
            } else {
                None
            };
            let (push_gain, gust_radial) = if name.starts_with("hf") {
                (vec2(0.025, -0.066), Vec2::ZERO)
            } else if name.contains("jd") || name.starts_with("Coat") {
                (vec2(0.022, -0.052), Vec2::ZERO)
            } else if name.starts_with("Butterfly") {
                (vec2(0.082, -0.24), Vec2::ZERO)
            } else if name.starts_with("Hair") {
                (vec2(0.02, -0.093), Vec2::ZERO)
            } else if name.contains("hb") || name.contains("xd") || name.contains("sdb") {
                (vec2(0.032, -0.092), Vec2::ZERO)
            } else if name.starts_with("wt") {
                (vec2(0.009, -0.012), Vec2::ZERO)
            } else if name.starts_with("qz_0_") {
                let radial = vec2(b.p.y + 0.32, -b.p.x).normalize_or_zero();
                (radial * 0.13 + vec2(0.048, -0.102), radial * 0.10)
            } else {
                (Vec2::ZERO, Vec2::ZERO)
            };
            // Roots respond first. Long ends follow with more inertia.
            let trail = ((17. - b.p.z) / 8.).clamp(0., 1.);
            let rate = 12.4 - 4.35 * trail;
            strands.push(Strand {
                index,
                angle: Vec2::ZERO,
                velocity: Vec2::ZERO,
                side,
                gain,
                phase: b.p.z * 0.53 + b.p.x * 0.19,
                push_gain,
                gust_radial,
                ribbon_rest,
                stiffness: rate * rate / 60.,
                damping: rate * 1.36 / 60.,
            });
        }
        Self {
            strands,
            last: Vec3::ZERO,
            speed: Vec3::ZERO,
            ready: false,
        }
    }

    pub fn step(&mut self, m: &Model, p: &mut Pose, t: f32, cycle: Option<f32>, field: Wind) {
        let head = p.joint(m, rig::HEAD);
        let speed = if self.ready {
            (head - self.last) * 60.
        } else {
            Vec3::ZERO
        };
        let accel =
            p.skin[rig::CENTER].q.conjugate() * ((speed - self.speed) * 60.).clamp_length_max(20.);
        self.ready = true;
        self.last = head;
        self.speed = speed;
        // Drape is inherited from the rib cage, not the lifting clavicle.
        // Release the authored outward fan gradually over the first links.
        let stable = p.skin[rig::CENTER].q.slerp(p.skin[rig::CHEST].q, 0.39);
        for start in rig::RIBBON_ROOTS {
            let parent = m.bones[start].parent;
            p.local[start].q = p.skin[parent].q.conjugate() * stable;
        }
        let f_base = cycle.map_or(t * 2.3, |a| 2. * a);
        let cos_base = cycle.unwrap_or(t * 1.84);
        let fast_base = cycle.map_or(t * 4., |a| 4. * a);
        let flutter_base = cycle.map_or(t * 7.52, |a| 7. * a);
        let air_base = field.strength * (0.045 + 0.032 * cycle.unwrap_or(0.96 * t).sin());
        let accel_term = vec2(-accel.y, accel.x) * 0.0018;
        for s in &mut self.strands {
            let f = f_base + s.phase;
            let wind = vec2(
                0.005 * f.sin(),
                0.009 * (cos_base + 0.8 * s.phase).cos() + 0.004 * (fast_base + s.phase).sin(),
            );
            let proximity = (1. - (field.direction - s.side * 0.34).abs()).clamp(0.15, 1.);
            let gust = field.gust * proximity;
            let mut goal =
                (wind * field.strength + accel_term + vec2(0.025, -0.033 * s.side) * gust) * s.gain;
            // Counter the outward fan of the authored shoulder ribbons in rest pose.
            if let Some(rest) = s.ribbon_rest {
                p.local[s.index].q *= rest;
            }
            // Soft lateral waves travel down the longer strands.
            let air = air_base + gust * 0.16;
            let flutter = 1. + 0.115 * (flutter_base + s.phase).sin();
            let push = air * flutter;
            goal += s.push_gain * push + s.gust_radial * gust;
            s.velocity += (goal - s.angle) * s.stiffness - s.velocity * s.damping;
            s.angle += s.velocity / 60.;
            if s.ribbon_rest.is_some() {
                s.angle = s.angle.clamp(vec2(-0.029, -0.057), vec2(0.056, 0.057));
            }
            p.local[s.index].q *=
                Quat::from_rotation_x(s.angle.x) * Quat::from_rotation_y(s.angle.y);
        }
    }
}
