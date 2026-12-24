use super::{
    body::{Pose, Transform},
    ik,
    pmx::Model,
    pupil::Eyes,
    spring::Springs,
};
use super::{choreography::*, interaction::Hit};
use anyhow::{ensure, Result};
use glam::*;
pub const GESTURES: [&str; 14] = [
    "Idle",
    "Wave",
    "Cradle",
    "Turn",
    "Guard",
    "Ignition",
    "Spin",
    "WindSwept",
    "Thoughtful",
    "Heart",
    "Flourish",
    "Stargaze",
    "Rooftop",
    "Breeze",
];
pub const PROPS: [usize; 14] = [0, 0, 1, 0, 2, 1, 0, 0, 0, 0, 2, 0, 0, 0];
pub const FEELINGS: [usize; 14] = [0, 1, 5, 1, 3, 3, 2, 1, 5, 1, 3, 0, 1, 1];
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
    wrists: [super::hand::Wrist; 2],
    pub lantern: f32,
    pub goal: usize,
    pub breeze: usize,
    pub wind_travel: f32,
    pub cursor: Vec2,
    pub cursor_time: f32,
    gaze: Vec2,
    pub pulse: f32,
    pub burst: Vec3,
    clocks: [f32; 14],
    reaction: Option<(Hit, f32, f32)>,
    spin_start: Option<f32>,
    release: f32,
    weights: [f32; 14],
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
        let mut weights = [0.; 14];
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
            wrists: Default::default(),
            lantern: 0.,
            goal: gesture,
            breeze: 1,
            wind_travel: 0.,
            cursor: Vec2::ZERO,
            cursor_time: -5.,
            gaze: Vec2::ZERO,
            pulse: 0.,
            burst: Vec3::ZERO,
            clocks: [0.; 14],
            reaction: None,
            spin_start: (gesture == 6).then_some(0.),
            release: f32::INFINITY,
            weights,
            emotions,
        })
    }
    pub fn play(&mut self, g: usize, hold: bool) {
        self.goal = g;
        self.clocks[g] = self.t;
        if g == 6 && self.spin_start.is_none() {
            self.spin_start = Some(self.t)
        }
        self.release = if hold {
            f32::INFINITY
        } else {
            self.t + DURATION[g]
        }
    }
    pub fn perform(&mut self, i: usize, hold: bool) {
        self.prop = PROPS[i];
        self.mood = FEELINGS[i];
        self.eyes.face = 0;
        self.eyes.vowel = 0;
        self.play(i, hold && !matches!(i, 1 | 3 | 5..=7 | 9 | 10 | 12 | 13));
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
        let [idle, wave_weight, cradle, turn_weight, ready_weight, ignite, spin, swept, thought_weight, heart_weight, sword, star_weight, roof, wind] =
            self.weights;
        // Independent clocks preserve the outgoing pose over a cross-fade.
        let age = |i: usize| t - self.clocks[i];
        let smooth = ease;
        let stars = star_weight
            * curve(
                age(11),
                &[
                    (0., 0.),
                    (0.34, -0.09),
                    (1.46, 1.035),
                    (2.45, 0.94),
                    (3.44, 1.),
                ],
            );
        let turn = turn_weight
            * curve(
                age(3),
                &[
                    (0., 0.),
                    (0.22, -0.034),
                    (1.44, 1.),
                    (2.53, 0.96),
                    (3.93, 0.),
                ],
            );
        let lookback = turn_weight * phrase(age(3), 0.64, 1.74, 2.42, 3.91);
        let idle_clock = if self.phase.is_some() {
            0.
        } else {
            age(0).rem_euclid(19.5)
        };
        let auto_wind = idle * phrase(idle_clock, 5.2, 5.6, 9.5, 10.1);
        let auto_roof = idle * phrase(idle_clock, 14., 14.35, 18.1, 18.58);
        let sidewind = WindSwept::sample(age(7), swept);
        let brace = sidewind.brace;
        // Advection is integrated, so particles never reverse when the gust falls.
        self.wind_travel = (self.wind_travel + sidewind.force * 6.2 / 60.).rem_euclid(28.);
        let reach_at = |delay: f32| {
            roof * curve(
                age(12) - delay,
                &[
                    (0., 0.),
                    (0.35, 0.08),
                    (1.35, 0.88),
                    (1.88, 1.),
                    (2.43, 0.94),
                    (2.9, 0.83),
                    (4.2, 0.),
                ],
            ) + auto_roof * phrase(idle_clock - delay, 14., 15.5, 16.5, 18.)
        };
        let reach = reach_at(0.);
        self.lantern = reach_at(0.10).clamp(0., 1.);
        let brush_at = |delay: f32| {
            sidewind.hand(delay)
                + wind * curve(age(13) - delay - 0.29, BRUSH)
                + auto_wind * curve(idle_clock - 5.49 - delay, BRUSH)
        };
        let brush = brush_at(0.);
        let gust_at = wind * phrase(age(13), 0., 0.56, 2.16, 4.14)
            + auto_wind * phrase(idle_clock, 5.2, 5.8, 7.5, 9.5);
        let wave_at = |delay: f32| {
            wave_weight * curve(age(1) - delay, RAISE) * (1. - ease((age(1) - delay - 2.55) / 0.78))
        };
        let wave = wave_at(0.);
        let heart = heart_weight * curve(age(9), CLASP);
        let thought = thought_weight * curve(age(8), RAISE);
        let charge = ignite * curve(age(5), ATTACK);
        let slash = sword * curve(age(10), SLASH);
        let guard = ready_weight + sword;
        let raise_prop = curve(
            age(2),
            &[
                (0., 0.43),
                (0.44, 0.46),
                (1.07, 1.02),
                (1.5, 0.99),
                (2.45, 1.),
                (3.6, 0.86),
            ],
        );
        let hold = cradle * raise_prop + ignite + heart;
        let idle_weight =
            (1. - wave - hold - guard - thought - spin - turn - stars - brush - reach)
                .clamp(0., 1.);
        let inhale = heart_weight * phrase(age(9), 0.46, 1.1, 1.58, 2.75);
        let gather = ignite * phrase(age(5), 0.08, 0.53, 0.78, 1.08);
        let explosion = ignite * phrase(age(5), 0.81, 1.17, 1.24, 1.97);
        let lunge = sword * phrase(age(10), 0.5, 1.26, 1.84, 3.26)
            + ignite * phrase(age(5), 0.34, 1.08, 2.12, 3.07);

        let turn_step = Turn::new(self.spin_start.map(|start| t - start));
        if self.spin_start.is_some_and(|start| t - start > 3.) {
            self.spin_start = None
        }
        let spread = turn_step.spread;
        let root = Quat::from_rotation_z(turn_step.yaw + 1.46 * turn);
        let support = turn_step.support;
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
        self.pulse = (self.lantern * 0.08
            + joy
            + explosion
            + 0.32 * charge.max(0.)
            + sword * phrase(age(10), 1., 1.22, 1.39, 1.94)
            + 0.22 * cradle * raise_prop)
            .clamp(0., 1.);
        gust += gust_at * (0.57 + 0.22 * (3.46 * t).cos());
        let desired = if self.eyes.look && t - self.cursor_time < 2.2 {
            self.cursor
        } else {
            Vec2::ZERO
        };
        self.gaze = self.gaze.lerp(desired, 0.092);
        self.eyes.offset = self.gaze * vec2(0.095, -0.075)
            + vec2(
                -brush * 0.042 - 0.042 * brace + 0.073 * sidewind.glance,
                -cradle * phrase(age(2), 0.45, 1., 1.82, 2.86) * 0.132 + stars * 0.096,
            );
        self.eyes.closure =
            heart_weight * phrase(age(9), 0.71, 1.17, 1.98, 2.89) + 0.95 * gather + sidewind.squint;
        self.eyes.affection = reach * 0.69
            + lookback * 0.78
            + heart
            + brush * 0.84
            + sidewind.smile * 0.84
            + wave * 0.52;
        self.eyes.smile = (joy
            + wave * 0.23
            + blush * 0.29
            + 0.18 * brush
            + 0.074 * heart
            + 0.26 * sidewind.smile)
            .min(1.);
        self.eyes.blush = joy
            .max(blush)
            .max(thought * 0.65)
            .max(0.25 * sidewind.smile + 0.09 * sidewind.skirt);
        self.eyes.surprise =
            blush * (1. - smooth(self.reaction.map_or(1., |(_, when, _)| (t - when) * 2.)));

        // Cycle-mode frequencies are integer harmonics of one revolution.
        let osc = |rate: f32, harmonic: f32| self.phase.map_or(rate * t, |p| p * harmonic);
        let breath = osc(1.93, 2.).sin();
        let sway = osc(1.35, 1.).sin();
        let twist = turn * 0.475 + guard * 0.16 - sword * 0.45 + slash * 0.93 - 0.17 * reach
            + gather * 0.24
            - charge * 0.58
            - 0.26 * brush
            - 0.16 * gust_at
            - 0.29 * brace
            + 0.14 * sidewind.glance
            + 0.106 * wave
            + 0.34 * turn_step.lead;
        let shy = self.emotions[5];
        let alert = self.emotions[6];
        let p = &mut self.pose;
        p.reset(m);
        let shift = 0.092 * sway - 0.116 * idle_weight
            + 0.29 * brush
            + 0.18 * wave
            + 0.16 * brace
            + 0.29 * lunge
            + 0.087 * support
            - 0.13 * turn
            - 0.13 * reach;
        let sink = 0.065
            + 0.012 * breath
            + 0.08 * guard
            + 0.122 * lunge * sword
            + 0.06 * brace
            + 0.018 * sidewind.force
            - 0.059 * spread
            + 0.016 * support.abs()
            + 0.039 * gather;
        // Pelvis circles the supporting ankle, with upper torso counter-rotation.
        p.local[2].q = root;
        p.local[2].t = root * vec3(shift, -0.64 * lunge + 0.13 * gather + 0.084 * brace, -sink);
        p.local[13].q = Quat::from_euler(
            EulerRot::ZXY,
            0.17 * twist - 0.112 * idle_weight,
            -0.035 * brace,
            -0.026 * shift,
        );
        p.local[11].q = Quat::from_rotation_z(twist * 0.42 - 0.019 * sway - 0.126 * idle_weight)
            * Quat::from_rotation_y(-0.059 * shift)
            * Quat::from_rotation_x(-0.021 * brace + 0.054 * lunge - 0.042 * gather);
        p.local[12].q = Quat::from_euler(
            EulerRot::ZXY,
            twist * 0.58,
            0.021 * breath + 0.034 * guard + 0.029 * brace - 0.046 * stars - 0.032 * inhale
                + 0.046 * charge,
            -0.099 * brush + 0.045 * wave - 0.093 * brace,
        );
        p.local[14].q = Quat::from_euler(
            EulerRot::ZXY,
            -0.21 * twist + 0.33 * turn_step.lead - 0.47 * lookback + 0.062 * idle_weight,
            0.022 * breath + 0.051 * shy - 0.044 * alert + 0.048 * heart - 0.061 * inhale,
            -0.045 * brush - 0.031 * brace,
        );
        let glance = cradle * phrase(age(2), 0.33, 1.17, 1.85, 2.83);
        p.local[15].q = Quat::from_rotation_y(
            0.026 * sway - 0.048 * idle_weight
                + 0.089 * (wave + shy)
                + 0.043 * hold
                + 0.139 * brush,
        ) * Quat::from_rotation_z(
            -twist * 0.49
                + 0.064 * idle_weight
                + 0.036 * osc(0.96, 1.).cos()
                + 0.45 * turn_step.lead
                - 0.084 * glance,
        );
        let bearing = (root.conjugate() * cam).truncate().normalize_or_zero();
        let attention = if self.eyes.look {
            smooth((0.48 - bearing.y) * 1.9) * bearing.x * (0.18 - 0.078 * bearing.x) * (1. - spin)
        } else {
            0.
        };
        p.local[15].q *= Quat::from_euler(
            EulerRot::ZXY,
            self.gaze.x * 0.17 + 0.16 * stars + attention - 0.79 * lookback - 0.125 * reach
                + 0.137 * sidewind.glance
                - 0.092 * brace,
            self.gaze.y * 0.103 - 0.064 * sidewind.smile - 0.20 * stars
                + joy * 0.114
                + 0.078 * heart
                + 0.171 * glance
                + 0.127 * gather
                - 0.104 * charge
                + 0.065 * brush,
            0.12 * blush - 0.19 * thought - 0.052 * sidewind.glance,
        );
        for (joint, side) in [(17, -1.), (35, 1.)] {
            let lead = if side < 0. {
                wave_at(-0.092)
                    + brush_at(-0.096)
                    + 0.53 * reach_at(-0.07)
                    + thought
                    + 0.49 * charge
            } else {
                0.24 * gust_at
            };
            let lift = 0.018 * breath
                + 0.16 * lead
                + 0.104 * inhale
                + 0.085 * hold
                + 0.045 * spin
                + 0.09 * gather
                + 0.026 * sidewind.force;
            let draw = 0.153 * heart + 0.082 * hold + 0.117 * lead - 0.13 * gather + 0.095 * charge;
            p.local[joint].q =
                Quat::from_euler(EulerRot::ZYX, -side * draw, -side * lift, 0.042 * sway);
        }
        let stride = sword * phrase(age(10), 0.32, 0.92, 2.15, 2.96)
            + ignite * phrase(age(5), 0.25, 0.81, 2.22, 3.03)
            + ready_weight * ease(age(4) / 0.69);

        for (goal, side) in [(6, -1.), (9, 1.)] {
            let right = side < 0.;
            let (mut heading, mut raise) = turn_step.foot(right);
            let step = if right {
                phrase(age(3), 0.21, 0.86, 2.94, 3.86)
            } else {
                phrase(age(3), 0.72, 1.43, 2.57, 3.16)
            };
            heading += turn_weight * step * 1.46;
            raise += turn_weight * step * (1. - step) * 4.;
            let from = m.bones[goal].p;
            let pivot = m.bones[2].p.with_z(0.);
            let stance = if right {
                vec3(-0.39 - 0.22 * stride, -0.10 + 0.30 * stride, 0.)
            } else {
                vec3(
                    0.34 + 0.27 * stride,
                    -0.63 - (0.78 + 0.78 * sword) * stride,
                    0.,
                )
            };
            let poised = (spread * 2.7 + turn.max(0.) * 1.4).min(1.);
            let stance = stance.lerp(vec3(side * 0.07, -0.38, 0.), poised * 0.81);
            let f = if right { 0. } else { stride };
            let arc = 4. * f * (1. - f);
            let heel = if right {
                0.055 * brace.max(0.) + 0.028 * lunge
            } else {
                0.
            };
            // Keep the toe pivot planted, but let the sole turn with the hip
            // before a quarter-turn can pull the supporting knee inwards.
            let foot = Quat::from_rotation_z(heading);
            let pelvis = turn_step.yaw + 1.46 * turn;
            let steer = (heading - pelvis).clamp(-0.165, 0.165);
            let sole = Quat::from_rotation_z(pelvis + steer);
            let bearing = if right {
                -0.28 - 0.063 * stride
            } else {
                -0.31 + 0.58 * stride + 0.34 * spin
            };
            let orientation =
                Quat::from_rotation_z(bearing * (1. - poised) + side * 0.193 * poised);
            let angle = Quat::from_rotation_x(0.021 * raise + 0.033 * arc + heel);
            let toe = m.bones[goal + 1].p - from;
            let toe_roll = orientation * (toe - angle * toe);
            let position = from
                + stance
                + vec3(-side * 0.19 * raise, 0., 0.081 * raise + 0.129 * arc)
                + toe_roll;
            p.local[goal].t = pivot + foot * (position - pivot) - from;
            p.local[goal].q = sole * orientation * angle;
        }
        p.fk(m);
        ik::feet(m, p);
        // Carry the front pleats out over the knees when lowering into guard.
        if guard + spread + charge > 0.001 {
            for i in 570..588 {
                let front = (-m.bones[i].p.y).clamp(0., 1.);
                p.local[i].q = Quat::from_rotation_x(
                    -0.111 * front * (guard + spread * 1.15 + lunge + charge),
                );
            }
        }
        for (side, arm, elbow, wrist, finger) in [(-1., 19, 24, 31, 86), (1., 37, 42, 49, 117)] {
            let idle = vec3(
                side * (3.19 + 0.075 * sway) - 0.151 * idle_weight,
                -0.39 - 0.13 * breath,
                11.65 + 0.08 * breath,
            );
            let right = side < 0.;
            let chest = p.skin[12].q;
            let raising = if right { wave } else { 0. };
            let lilt = (osc(4.93, 6.) - 0.72).cos();
            let arm_wave = wave_at(0.08);
            let brush_height = brush_at(0.038);
            let hand_beat = brush_at(0.14);
            let cup = cradle + ignite;
            let dance = spin * phrase(age(6), 0.02, 0.62, 2.08, 2.94);
            let balance = if right {
                0.
            } else {
                (wave + brush + turn + reach).clamp(0., 1.)
            };
            let mut to = idle;
            let mut aim = vec3(side * 0.26, -0.14, -1.);
            let mut palm = vec3(-side, -0.16, -0.08);
            // Interpolate independent gesture goals around the rest pose.
            // Four control points avoid a straight path through the cheek.
            if right {
                to += (vec3(-2.91 + 0.22 * lilt, -2.48, 17.18 + 0.11 * breath) - idle) * raising;
                to += vec3(-2.1, -5.38, 0.84) * raising * (1. - raising);
                aim = aim.lerp(vec3(0.52 * lilt + 0.25, -0.31, 0.93), arm_wave);
                palm = palm.lerp(vec3(0.79, -0.81, -0.12), arm_wave);
                let lift = brush_height;
                to += (vec3(-1.83, -1.57, 17.59) - idle) * lift
                    + vec3(-2.2, -6.4, 0.95) * lift * (1. - lift);
                aim = aim.lerp(vec3(0.139, 0.044, 1.), hand_beat);
                palm = palm.lerp(vec3(1., 0.21, -0.12), hand_beat);
                to += (vec3(-1.69, -2.15, 16.47) - idle) * thought;
                aim = aim.lerp(vec3(0.35, 0.11, 0.91), thought);
                to += (vec3(-1.77, -4.61, 15.88 + 0.32 * breath) - idle) * reach;
                to += vec3(-0.67, -0.82, 0.33) * reach * (1. - reach);
                aim = aim.lerp(vec3(-0.22, -0.89, 0.39), reach_at(0.1));
                palm = palm.lerp(Vec3::Z, reach_at(0.086));
            } else {
                to += (vec3(2.62, -1.39, 11.67) - idle) * brush;
                to += (vec3(1.97, -2.66, 13.01 + 0.17 * breath) - idle) * wave;
                to += (vec3(1.83, -2.94, 13.14) - idle) * (turn + reach + thought);
                aim = aim.lerp(vec3(-0.35, -0.26, -0.86), balance);
                aim = aim.lerp(vec3(-0.93, -0.26, -0.21), turn + reach + thought + wave);
                palm = palm.lerp(Vec3::Y, turn + reach + thought + wave);
            }
            // Layer the hands in front of the bow. Separate them in depth and height.
            to += (vec3(side * 1.44, -3.55 + 0.24 * side, 15.41 + 0.27 * side) - idle) * heart;
            to += (vec3(side * 1.23, -2.97 + 0.29 * side, 12.8 + 0.28 * side) - idle) * stars;
            aim = aim.lerp(vec3(-side * 0.93, -0.16, 0.43), heart);
            aim = aim.lerp(vec3(-side * 0.92, -0.11, -0.26), stars.max(0.));
            palm = palm.lerp(Vec3::Y, heart + stars.max(0.));
            if right {
                to += (vec3(-1.79, -2.98, 13.59) - idle) * dance;
                aim = aim.lerp(vec3(0.88, -0.37, 0.18), dance);
                palm = palm.lerp(Vec3::Z, dance);
            } else {
                to += (vec3(4.88, -2.12, 14.71 + 0.44 * turn_step.lead) - idle) * dance;
                aim = aim.lerp(vec3(0.91, -0.33, -0.28), dance);
                palm = palm.lerp(Vec3::NEG_Z, dance);
            }
            // The right thenar pad carries the device throughout. The left hand
            // follows the outer wing instead of crossing the central shell.
            let lift = cradle * raise_prop + ignite;
            let release = charge.max(0.);
            if right {
                to += (vec3(-1.56, -2.94, 12.38) - idle) * cup
                    + vec3(0.83, -0.76, 1.82 + 0.106 * breath) * lift;
                to += vec3(-0.84, -0.21, 5.57) * release + vec3(-0.24, 0.21, -0.42) * gather;
                aim = aim.lerp(vec3(0.635, -0.88, 0.075), cup);
                palm = palm.lerp(Vec3::Z, cup);
            } else {
                to += (vec3(2.21, -2.57, 12.53) - idle) * cup + vec3(-0.66, -1.10, 1.985) * lift;
                to += vec3(2.5, 4.58, -1.38) * release;
                aim = aim.lerp(vec3(-0.27, -0.94, 0.24), cup);
                aim = aim.lerp(vec3(0.61, 0.52, -0.68), release);
                palm = palm.lerp(Vec3::Z, cup - release.min(cup));
            }
            let sweep = slash.clamp(0., 1.);
            let load = (-slash / 0.29).clamp(0., 1.);
            let mut blade = None;
            if right {
                to += (vec3(-3.24, -4.08, 14.23) - idle) * guard + vec3(-0.68, 0.51, 2.51) * load;
                to += vec3(3.38, -0.95, -0.65) * sweep
                    + vec3(0.14, -0.85, 1.) * (4. * sweep * (1. - sweep));
                if guard > 0.001 {
                    let cut = vec3(
                        -0.72 + 1.51 * sweep,
                        -0.46,
                        0.79 - 0.71 * sweep + 0.19 * load,
                    );
                    blade = Some(chest * cut);
                }
            } else {
                to += (vec3(3.86, 0.56, 12.86) - idle) * guard + vec3(0.72, 0.79, 1.4) * sweep;
                aim = aim.lerp(vec3(0.35, 0.21, -0.87), guard);
            }
            let mut target = p.skin[12].point(to);
            if right {
                let tuck = sidewind.tuck + 0.6 * gust_at;
                let temple = p.skin[15].point(vec3(
                    -1.926 - 0.098 * tuck,
                    -1.227 - 0.21 * sidewind.force,
                    17.62 + 0.26 * sidewind.force,
                ));
                target = target.lerp(temple, ease((brush_height - 0.58) / 0.38));
            } else {
                let press = sidewind.skirt.max(brush);
                let edge = p.skin[13].point(vec3(
                    2.75 + 0.19 * sidewind.force,
                    -1.31,
                    11.59 + 0.15 * sidewind.force,
                ));
                target = target.lerp(edge, press);
            }
            let high = if right {
                (raising + brush + thought).min(1.)
            } else {
                0.
            };
            let out = if right {
                1.04 + 0.37 * guard - 0.31 * brush
            } else {
                1.08 + 0.81 * release
            };
            let pole = chest
                * vec3(
                    side * out,
                    0.63 - 0.86 * high,
                    -0.38 - 2.61 * high - 1.71 * (cup + heart + reach + guard + stars + dance),
                );
            let lower = ik::solve(m, p, [arm, elbow, wrist], target, pole);
            let q = self.wrists[usize::from(!right)].solve(
                m,
                p,
                wrist,
                lower,
                super::hand::Intent {
                    forward: chest * aim,
                    palm: chest * palm,
                    blade,
                },
            );
            if right {
                for chain in [554, 562] {
                    let tail = m.bones[chain + 7].p - m.bones[chain].p;
                    let hang = root
                        * vec3(
                            -0.19 - 0.26 * spread + 0.15 * sidewind.force,
                            0.17 + 0.33 * explosion,
                            -1.,
                        )
                        .normalize();
                    // Compute in a fixed bind frame so passing straight up cannot
                    // reverse the shortest rotation of a dangling streamer.
                    p.local[chain].q =
                        q.conjugate() * Quat::from_rotation_arc(tail.normalize(), hang);
                }
            }
            let flex = if side < 0. { wave_at(0.15) } else { 0. };
            let caress = brush_at(0.18);
            let curl = 0.16 + 0.11 * idle_weight + 0.012 * hold + 0.04 * heart + 0.139 * caress
                - 0.083 * sidewind.hand(0.18)
                + 0.144 * flex
                + 0.018 * breath;
            let grip = if side < 0. {
                0.95 * guard + 0.025 * charge.max(0.)
            } else {
                0.07 * guard
            };
            fingers(
                &mut p.local,
                finger,
                side,
                curl,
                grip,
                0.14 * caress - 0.46 * flex + 0.16 * reach,
            );
        }
        p.fk(m);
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
                charge: 1.36 * explosion + 0.68 * charge.max(0.) + 0.5 * slash.max(0.),
                lateral: sidewind.force,
                press: sidewind.skirt,
            },
        );
        p.fk(m);
        self.burst = if self.lantern > 0.01 {
            p.joint(m, 86) + vec3(0.12 * (age(12) * 3.).cos(), -0.17, 0.84 + 0.11 * breath)
        } else if charge > 0.04 {
            p.joint(m, 86) + p.skin[12].q * vec3(0., -0.32, 0.37)
        } else if joy > 0. {
            p.joint(m, 15) + Vec3::Z * 1.9
        } else if sword > 0. {
            p.joint(m, 31)
        } else {
            (p.joint(m, 31) + p.joint(m, 49)) * 0.5 + Vec3::Z
        };
        self.t += 1. / 60.;
    }
    pub fn attachment(&self, m: &Model) -> Transform {
        super::hand::attachment(&self.pose, m, self.prop)
    }
}
