use super::interaction::Hit;
use super::{
    body::{Pose, Transform},
    ik,
    pmx::Model,
    pupil::Eyes,
    spring::Springs,
};
use anyhow::{ensure, Result};
use glam::*;
pub const GESTURES: [&str; 12] = [
    "Idle",
    "Wave",
    "Cradle",
    "Turn",
    "Guard",
    "Ignition",
    "Spin",
    "Curtsey",
    "Thoughtful",
    "Heart",
    "Flourish",
    "Stargaze",
];
pub const PROPS: [usize; 12] = [0, 0, 1, 0, 2, 1, 0, 0, 0, 0, 2, 0];
pub const FEELINGS: [usize; 12] = [0, 1, 5, 1, 3, 3, 2, 1, 5, 1, 3, 0];
pub const MOODS: [&str; 7] = [
    "Calm",
    "Warm",
    "Cheerful",
    "Resolute",
    "Concerned",
    "Shy",
    "Surprised",
];
pub struct Motion {
    pub pose: Pose,
    pub t: f32,
    pub phase: Option<f32>,
    pub eyes: Eyes,
    pub prop: usize,
    pub mood: usize,
    pub hand: bool,
    pub forearm: bool,
    springs: Springs,
    pub goal: usize,
    pub breeze: usize,
    pub cursor: Vec2,
    pub cursor_time: f32,
    gaze: Vec2,
    pub pulse: f32,
    pub burst: Vec3,
    started: f32,
    reaction: Option<(Hit, f32, f32)>,
    spin_start: Option<f32>,
    release: f32,
    weights: [f32; 12],
    emotions: [f32; 7],
}
impl Motion {
    pub fn new(m: &Model, mood: usize, prop: usize, gesture: usize) -> Result<Self> {
        ensure!(
            m.bones.len() == 750
                && m.morphs.len() == 66
                && m.materials.len() == 34
                && m.bones[15].name == "頭"
                && m.bones[31].name == "右手首",
            "expected 流萤3.0.pmx"
        );
        let mut weights = [0.; 12];
        weights[gesture] = 1.;
        let mut emotions = [0.; 7];
        emotions[mood] = 1.;
        Ok(Self {
            pose: Pose::new(m)?,
            t: 0.,
            phase: None,
            eyes: Eyes::default(),
            prop,
            mood,
            hand: true,
            forearm: true,
            springs: Springs::new(m),
            goal: gesture,
            breeze: 1,
            cursor: Vec2::ZERO,
            cursor_time: -5.,
            gaze: Vec2::ZERO,
            pulse: 0.,
            burst: Vec3::ZERO,
            started: 0.,
            reaction: None,
            spin_start: (gesture == 6).then_some(0.),
            release: f32::INFINITY,
            weights,
            emotions,
        })
    }
    pub fn play(&mut self, g: usize, hold: bool) {
        self.goal = g;
        self.started = self.t;
        if g == 6 && self.spin_start.is_none() {
            self.spin_start = Some(self.t)
        }
        self.release = if hold { f32::INFINITY } else { self.t + 2.4 }
    }
    pub fn perform(&mut self, i: usize, hold: bool) {
        self.prop = PROPS[i];
        self.mood = FEELINGS[i];
        self.eyes.face = 0;
        self.eyes.vowel = 0;
        self.play(i, hold && !matches!(i, 5..=7 | 10));
        if i == 8 {
            self.eyes.manual = self.t + 0.38
        }
    }
    pub fn expression(&mut self, i: usize) {
        self.eyes.face = if i == 1 { 1 } else { 0 };
        self.mood = [1, 2, 5, 3, 6, 0][i];
    }
    pub fn react(&mut self, hit: Hit, side: f32) {
        self.reaction = Some((hit, self.t, side * 2. - 1.));
        if hit != Hit::Cloth {
            self.eyes.face = 0;
            self.eyes.vowel = 0;
        }
    }
    pub fn rest(&self) -> usize {
        [0, 2, 4][self.prop]
    }
    pub fn tick(&mut self, m: &Model, cam: Vec3) {
        let t = self.t;
        if t >= self.release {
            self.play(self.rest(), true)
        }
        for (i, w) in self.weights.iter_mut().enumerate() {
            *w += ((i == self.goal) as u8 as f32 - *w) * 0.14
        }
        for (i, w) in self.emotions.iter_mut().enumerate() {
            *w += ((i == self.mood) as u8 as f32 - *w) * 0.13
        }
        let [idle_weight, wave, cradle, turn, ready_weight, ignite, spin, bow, thought, heart, sword, stars] =
            self.weights;
        let age = t - self.started;
        let smooth = |x: f32| {
            let u = x.clamp(0., 1.);
            u * u * (3. - 2. * u)
        };
        let charge = ignite * smooth((age - 0.12) * 1.5);
        let slash = sword * smooth((age - 0.4) * 2.9);
        let guard = ready_weight + sword;
        let hold = cradle + ignite + heart;
        let (mut joy, mut blush, mut gust, mut direction) = (0., 0., 0., 0.);
        if let Some((hit, when, dir)) = self.reaction {
            let a = t - when;
            let envelope = smooth(a * 5.) * (1. - smooth((a - 0.7) * 1.3));
            direction = dir;
            match hit {
                Hit::Crown => {
                    joy = envelope;
                    gust = envelope * 0.65
                }
                Hit::Cheek => {
                    blush = envelope;
                    gust = envelope * 0.2
                }
                Hit::Cloth => gust = (a * 5.).sin() * (-a * 2.4).exp(),
                _ => (),
            }
            if a > 2.5 {
                self.reaction = None;
            }
        }
        self.pulse = (charge * (0.68 - 0.32 * (age * 8.).cos())
            + joy
            + sword * (1. - smooth((age - 0.8) * 1.7)))
        .min(1.);
        let spin_phase = self
            .spin_start
            .map_or(0., |start| ((t - start) / 2.25).clamp(0., 1.));
        if spin_phase >= 1. {
            self.spin_start = None
        }
        let spin_angle = smooth(spin_phase) * std::f32::consts::TAU;
        let spread = (std::f32::consts::PI * spin_phase).sin().max(0.);
        let dip = bow * (0.28 + 0.72 * (age.clamp(0., 2.4) * 1.309).sin());
        let desired = if self.eyes.look && t - self.cursor_time < 2.2 {
            self.cursor
        } else {
            Vec2::ZERO
        };
        self.gaze = self.gaze.lerp(desired, 0.092);
        self.eyes.offset = self.gaze * vec2(0.095, -0.075);
        self.eyes.smile = (joy + heart + wave * 0.14 + blush * 0.29).min(1.);
        self.eyes.blush = joy.max(blush).max(thought * 0.65);
        self.eyes.surprise =
            blush * (1. - smooth(self.reaction.map_or(1., |(_, when, _)| (t - when) * 2.)));

        // Cycle-mode frequencies are integer harmonics of one revolution.
        let osc = |rate: f32, harmonic: f32| self.phase.map_or(rate * t, |p| p * harmonic);
        let breath = osc(1.93, 2.).sin();
        let sway = osc(1.35, 1.).sin();
        let twist =
            turn * (0.57 + 0.19 * sway) + guard * 0.34 + sword * 0.29 - slash * 0.71 + spin * 0.08;
        let shy = self.emotions[5];
        let alert = self.emotions[6];
        let p = &mut self.pose;
        p.reset(m);
        p.local[2].t = vec3(
            0.087 * sway - 0.025 * idle_weight,
            0.,
            -0.062 + 0.02 * breath - 0.038 * guard - 0.19 * dip,
        );
        p.local[11].q =
            Quat::from_rotation_z(twist * 0.6 - 0.028 * sway) * Quat::from_rotation_y(0.016 * sway);
        p.local[12].q = Quat::from_rotation_z(twist * 0.4)
            * Quat::from_rotation_x(0.013 * breath - 0.04 * guard - 0.25 * dip + 0.06 * stars);
        p.local[14].q = Quat::from_rotation_x(0.022 * breath - 0.11 * shy + 0.05 * alert);
        p.local[15].q = Quat::from_rotation_y(
            0.024 * sway - 0.051 * idle_weight + 0.095 * (wave + shy) + 0.045 * hold,
        ) * Quat::from_rotation_z(-twist * 0.62 + 0.036 * osc(0.96, 1.).cos());
        let bearing = cam.truncate().normalize_or_zero();
        let attention = if self.eyes.look {
            smooth((0.52 - bearing.y) * 1.9) * bearing.x * (0.18 - 0.078 * bearing.x) * (1. - spin)
        } else {
            0.
        };
        p.local[15].q *= Quat::from_euler(
            EulerRot::ZXY,
            self.gaze.x * 0.17 + 0.16 * stars + attention,
            -self.gaze.y * 0.105 - 0.115 * dip + 0.206 * stars - joy * 0.123 - 0.08 * heart,
            0.12 * blush - 0.19 * thought + 0.08 * dip,
        );
        // Weight on the left leg, relaxed right foot a little forward.
        p.local[6].t = vec3(-0.51, -0.12, 0.);
        p.local[6].q = Quat::from_rotation_z(-0.11);
        p.local[9].t = vec3(0.51, -0.61, 0.);
        p.local[9].q = Quat::from_rotation_z(0.07);
        p.fk(m);
        ik::feet(m, p);
        // Carry the front pleats out over the knees when lowering into guard.
        if guard + dip > 0.001 {
            for i in 570..588 {
                let front = (-m.bones[i].p.y).clamp(0., 1.);
                p.local[i].q = Quat::from_rotation_x(-0.112 * front * (guard + dip * 2.2));
            }
        }
        for (side, arm, elbow, wrist, finger) in [(-1., 19, 24, 31, 86), (1., 37, 42, 49, 117)] {
            let idle = vec3(
                side * (3.19 + 0.075 * sway),
                -0.39 - 0.13 * breath,
                11.65 + 0.08 * breath,
            );
            let raising = if side < 0. { wave } else { 0. };
            let raised = vec3(
                -2.96 + 0.21 * osc(5.8, 6.).sin(),
                -2.62,
                17.66 + 0.1 * breath,
            );
            let cupped = vec3(side * 1.55, -2.85, 14.13 + 0.09 * breath);
            let ready = if side < 0. {
                vec3(-3.91, -3.16, 12.92)
            } else {
                vec3(3.7, -0.73, 12.05)
            };
            let mut to =
                idle + (raised - idle) * raising + (cupped - idle) * hold + (ready - idle) * guard;
            to += vec3(-side * 0.17, -0.93, 1.99) * charge + vec3(-side * 0.36, 0.45, 1.25) * heart;
            to += vec3(side * 1.53, -0.56, 1.94) * spin + vec3(side * 0.03, -0.45, -0.34) * bow;
            if side < 0. {
                to += (vec3(-1.26, -1.72, 16.85) - idle) * thought;
                to += vec3(1.3, -0.9, 2.1) * sword + vec3(0.67, -0.28, -1.64) * slash;
            } else {
                to += vec3(-0.98, -1.68, 1.14) * thought
            }
            to += vec3(side * 0.14, 0.24, 0.31) * stars;
            let target = p.skin[12].point(to);
            let pole = p.skin[12].q
                * vec3(
                    side * (0.8 + 0.48 * raising - 0.89 * (idle_weight + stars) - 0.44 * bow),
                    0.85,
                    -1.65 * (hold + raising + guard + thought) - 0.22,
                );
            let lower = ik::solve(m, p, [arm, elbow, wrist], target, pole);
            let rest = (m.bones[finger].p - m.bones[wrist].p).normalize();
            let mut aim = lower * rest;
            aim = aim.lerp(vec3(0.4 * osc(5.8, 6.).cos(), -0.08, 1.), raising);
            aim = aim.lerp(p.skin[12].q * vec3(-side * 0.74, -0.48, 0.62), hold);
            aim = aim.lerp(vec3(side * 0.442, -0.18, -0.95), idle_weight);
            if side < 0. {
                aim = aim.lerp(vec3(0.31, 0.22, 0.91), thought)
            }
            aim = aim.lerp(vec3(-side * 0.44, -0.21, -0.82), bow);
            let q = Quat::from_rotation_z(-side * 0.13 * idle_weight)
                * Quat::from_rotation_arc((lower * rest).normalize(), aim.normalize())
                * lower;
            p.local[wrist].q = lower.conjugate() * q;
            // The two wrist streamers hang under gravity even while the palm turns up.
            if wrist == 31 {
                for root in [554, 562] {
                    let rest = m.bones[root + 7].p - m.bones[root].p;
                    let hang = vec3(-0.21, 0.13, -1.).normalize();
                    let swing = Quat::from_rotation_arc((q * rest).normalize(), hang);
                    p.local[root].q = q.conjugate() * swing * q;
                }
            }
            for start in [finger, finger + 6, finger + 9, finger + 12] {
                let grip = if wrist == 31 { 0.84 } else { 0.14 };
                let curl = 0.14
                    + idle_weight * (0.156 + 0.009 * (start - finger) as f32)
                    + 0.12 * hold
                    + grip * guard
                    - 0.11 * raising;
                for j in 0..3 {
                    p.local[start + j].q = Quat::from_rotation_y(side * curl)
                }
            }
        }
        self.eyes.step(m, p, t, cam, &self.emotions, self.phase);
        self.springs.step(
            m,
            p,
            t,
            self.phase,
            super::spring::Wind {
                strength: [0., 1., 2.35][self.breeze] + stars * 0.63,
                gust,
                direction,
                spread,
                charge,
                lift: dip,
            },
        );
        p.fk(m);
        if spin_phase > 0. && spin_phase < 1. {
            let rotation = Quat::from_rotation_z(spin_angle);
            for b in &mut p.skin {
                b.q = rotation * b.q;
                b.t = rotation * b.t;
            }
        }
        self.burst = if joy > 0. {
            p.joint(m, 15) + Vec3::Z * 1.9
        } else if sword > 0. {
            p.joint(m, 31)
        } else {
            (p.joint(m, 31) + p.joint(m, 49)) * 0.5 + Vec3::Z
        };
        self.t += 1. / 60.;
    }
    pub fn attachment(&self, m: &Model) -> Transform {
        let p = &self.pose;
        let palm = p.joint(m, 86).lerp(p.joint(m, 31), 0.2);
        if self.prop == 1 {
            let q = p.skin[12].q * Quat::from_rotation_z(0.04) * Quat::from_rotation_x(0.375);
            let pos = palm.lerp(p.joint(m, 117), 0.5) + p.skin[12].q * vec3(0., 0.15, 0.89);
            Transform {
                q,
                t: pos - q * vec3(0., 0., 3.1),
            }
        } else {
            let u = ((self.t - self.started - 0.4) * 2.9).clamp(0., 1.);
            let angle = -0.505 + self.weights[10] * (-0.49 + 1.67 * u * u * (3. - 2. * u));
            let q = p.skin[12].q * Quat::from_rotation_y(angle) * Quat::from_rotation_z(0.18);
            Transform {
                q,
                t: palm - q * vec3(-0.21, -0.015, 2.31),
            }
        }
    }
}
