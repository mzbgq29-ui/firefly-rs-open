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
        self.play(i, hold && !matches!(i, 1 | 5..=7 | 9 | 10 | 12 | 13));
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
                    (0.22, -0.085),
                    (0.98, 1.),
                    (1.44, 0.91),
                    (2.11, 0.96),
                    (2.8, 0.72),
                ],
            );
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
        let brush_at = |delay: f32| {
            sidewind.hand(delay)
                + roof * curve(age(12) - delay, BRUSH)
                + wind * curve(age(13) - delay - 0.29, BRUSH)
                + auto_wind * curve(idle_clock - 5.49 - delay, BRUSH)
                + auto_roof * curve(idle_clock - 14. - delay, BRUSH)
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
                (0., 0.275),
                (0.44, 0.46),
                (1.07, 1.02),
                (1.5, 0.99),
                (2.45, 1.),
                (3.6, 0.86),
            ],
        );
        let hold = cradle * raise_prop + ignite + heart;
        let idle_weight =
            (1. - wave - hold - guard - thought - spin - turn - stars - brush).clamp(0., 1.);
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
        let root = Quat::from_rotation_z(turn_step.yaw);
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
        self.pulse = (joy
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
        self.eyes.affection = heart + brush * 0.84 + sidewind.smile * 0.84 + wave * 0.52;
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
        let twist = turn * (0.57 + 0.19 * sway) + guard * 0.34 + sword * 0.25 - slash * 1.08
            + gather * 0.24
            - charge * 0.58
            - 0.32 * brush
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
            + 0.23 * support;
        let sink = 0.087
            + 0.018 * breath
            + 0.094 * guard
            + 0.37 * lunge
            + 0.116 * brace
            + 0.047 * sidewind.force
            + 0.203 * spread
            + 0.12 * support.abs()
            + 0.092 * gather;
        // Pelvis circles the supporting ankle, with upper torso counter-rotation.
        p.local[2].q = root;
        p.local[2].t = root * vec3(shift, -0.44 * lunge + 0.13 * gather + 0.084 * brace, -sink);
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
            0.035 * brush + 0.024 * wave - 0.093 * brace,
        );
        p.local[14].q = Quat::from_euler(
            EulerRot::ZXY,
            -0.21 * twist + 0.33 * turn_step.lead + 0.062 * idle_weight,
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
            self.gaze.x * 0.17 + 0.16 * stars + attention + 0.137 * sidewind.glance - 0.092 * brace,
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
                wave_at(-0.092) + brush_at(-0.096) + thought + 0.49 * charge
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
            let (heading, raise) = turn_step.foot(right);
            let from = m.bones[goal].p;
            let pivot = m.bones[2].p.with_z(0.);
            let stance = if right {
                vec3(-0.39 - 0.27 * stride, -0.10 + 0.38 * stride, 0.)
            } else {
                vec3(0.34 + 0.73 * stride, -0.63 - 1.23 * stride, 0.)
            };
            let f = if right { 0. } else { stride };
            let arc = 4. * f * (1. - f);
            let heel = if right {
                0.075 * brace.max(0.) + 0.089 * lunge
            } else {
                0.
            };
            let foot = Quat::from_rotation_z(heading);
            let orientation = Quat::from_rotation_z(if right {
                -0.28 - 0.1 * stride
            } else {
                -0.31 + 0.32 * stride
            });
            let angle = Quat::from_rotation_x(0.072 * raise + 0.064 * arc + heel);
            let toe = m.bones[goal + 1].p - from;
            let toe_roll = orientation * (toe - angle * toe);
            let position = from
                + stance
                + vec3(-side * 0.49 * raise, 0., 0.38 * raise + 0.32 * arc)
                + toe_roll;
            p.local[goal].t = pivot + foot * (position - pivot) - from;
            p.local[goal].q = foot * orientation * angle;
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
            to += vec3(-side * 0.455, -0.57, 1.66 + side * 0.136) * heart;
            to += vec3(0., -0.22 * glance, 0.35 * glance) * cradle;
            to += vec3(side * 1.64, -0.56, 1.64 + 0.63 * side * turn_step.lead)
                * spin
                * phrase(age(6), 0.02, 0.64, 2.13, 2.94);

            to += vec3(-side * 0.39, -0.57, 0.62) * stars;
            let draw_arc = if side < 0. {
                wave * (1. - wave).max(0.)
            } else {
                0.
            };
            to += vec3(-2.38, -3.42, 0.84) * draw_arc;
            if side < 0. {
                to += (vec3(-1.26, -1.72, 16.85) - idle) * thought;
                let lift = brush_at(0.032);
                let tuck = curve(
                    age(12),
                    &[(0., 0.), (1.18, 0.), (1.99, 1.), (3.37, 0.18), (4., 0.)],
                ) * roof;
                let touch = vec3(
                    -1.31 - 0.14 * tuck,
                    -1.71 + 0.36 * tuck,
                    17.47 + 0.37 * tuck,
                );
                to += (touch - idle) * lift + vec3(-2.43, -3.7, 0.8) * (lift * (1. - lift));
                to += vec3(0.48, -1.32, 4.35) * charge + vec3(0.04, 0.32, 0.45) * gather;
                to += vec3(-0.35, -0.12, 1.34) * sword + vec3(2.98, -1.32, -1.39) * slash;
            } else {
                to += vec3(-0.98, -1.68, 1.14) * thought;
                to += vec3(-0.64, -0.94, -0.13) * brush;
                to += vec3(2.26, 2.91, -1.78) * charge;
                to += vec3(0.4, 1.36, 0.87) * slash;
            }
            to += vec3(side * 0.14, 0.24, 0.31) * stars;
            let mut target = p.skin[12].point(to);
            // Resolve the last approach in head space even when the cursor turns the head.
            if side < 0. {
                let gust = gust_at.clamp(0., 1.);
                let touch = p.skin[15].point(vec3(
                    -1.49 + 0.30 * gust,
                    -1.23 - 0.51 * gust,
                    17.74 + 0.59 * gust,
                ));
                let shelter = p.skin[15].point(vec3(
                    -1.32 - 0.15 * sidewind.tuck,
                    -1.68 + 0.46 * sidewind.tuck,
                    18.07 - 0.26 * sidewind.tuck + 0.089 * sidewind.force,
                ));
                let temple = touch.lerp(shelter, swept);
                target = target.lerp(temple, ease((brush - 0.52) / 0.46) * (0.88 + 0.12 * swept));
            }
            if side > 0. && sidewind.skirt > 0. {
                let edge = p.skin[13].point(vec3(
                    2.68 + 0.17 * sidewind.force,
                    -1.16,
                    11.49 + 0.18 * sidewind.force,
                ));
                target = target.lerp(edge, sidewind.skirt);
            }
            let pole = p.skin[12].q
                * vec3(
                    side * (0.8 + 0.48 * raising - 0.89 * (idle_weight + stars)
                        + 0.25 * sidewind.skirt),
                    0.85,
                    -1.65 * (hold + raising + guard + thought + brush) - 0.22,
                );
            let lower = ik::solve(m, p, [arm, elbow, wrist], target, pole);
            let rest = (m.bones[finger].p - m.bones[wrist].p).normalize();
            let mut aim = lower * rest;
            let chest = p.skin[12].q;
            let delayed = if side < 0. { wave_at(0.117) } else { 0. };
            let lilt = (osc(5.8, 6.) - 0.77).cos();
            let hand_beat = brush_at(0.143);
            aim = aim.lerp(chest * vec3(0.47 * lilt, -0.116, 1.), delayed);
            aim = aim.lerp(chest * vec3(-side * 0.74, -0.48, 0.62), hold);
            aim = aim.lerp(
                chest * vec3(-side * 0.94, 0.019, 0.59 + side * 0.135),
                heart,
            );
            aim = aim.lerp(chest * vec3(side * 0.49, -0.16, -0.95), idle_weight);
            if side < 0. {
                aim = aim.lerp(chest * vec3(0.31, 0.22, 0.91), thought);
                aim = aim.lerp(
                    chest * vec3(0.27 + 0.31 * gust_at, 0.29, 0.97 - 0.26 * gust_at),
                    hand_beat,
                );
                aim = aim.lerp(chest * vec3(0.31, -0.83, 0.64), charge.max(0.));
            } else {
                aim = aim.lerp(chest * vec3(-0.25, -0.29, -0.91), hand_beat);
                aim = aim.lerp(chest * vec3(0.68, 0.14, -0.77), charge.max(0.));
            }
            if side < 0. {
                let sweep = p.skin[15].q
                    * vec3(
                        0.465 - 0.31 * sidewind.tuck,
                        0.21 - 0.087 * sidewind.tuck,
                        0.91,
                    );
                aim = aim.lerp(sweep, sidewind.hand(0.14));
            } else {
                aim = aim.lerp(p.skin[13].q * vec3(-0.21, -0.20, -0.93), sidewind.skirt);
            }
            let roll = side
                * (-0.13 * idle_weight
                    + 0.125 * heart
                    + 0.13 * delayed * lilt
                    + 0.092 * hand_beat
                    + 0.097 * sidewind.tuck);
            let palm_turn = if side < 0. {
                hand_beat * (1.56 + 0.31 * gust_at)
            } else {
                0.51 * hand_beat + 0.32 * sidewind.skirt
            };
            let q = Quat::from_axis_angle(aim.try_normalize().unwrap_or(Vec3::Z), palm_turn)
                * Quat::from_axis_angle(root * Vec3::Z, roll)
                * Quat::from_rotation_arc(
                    (lower * rest).normalize(),
                    aim.try_normalize().unwrap_or(lower * rest),
                )
                * lower;
            p.local[wrist].q = lower.conjugate() * q;
            // The two wrist streamers hang under gravity even while the palm turns up.
            if wrist == 31 {
                for chain in [554, 562] {
                    let rest = m.bones[chain + 7].p - m.bones[chain].p;
                    let hang = root
                        * vec3(-0.21 - 0.19 * spread, 0.13 + 0.32 * explosion, -1.).normalize();
                    let swing = Quat::from_rotation_arc((q * rest).normalize(), hang);
                    p.local[chain].q = q.conjugate() * swing * q;
                }
            }
            let flex = if side < 0. { wave_at(0.15) } else { 0. };
            let caress = brush_at(0.18);
            let curl = 0.137 + 0.133 * idle_weight + 0.09 * hold + 0.046 * heart + 0.198 * caress
                - 0.083 * sidewind.hand(0.18)
                - 0.096 * flex
                + 0.018 * breath;
            let grip = if side < 0. {
                0.79 * guard + 0.31 * charge.max(0.)
            } else {
                0.07 * guard
            };
            fingers(
                &mut p.local,
                finger,
                side,
                curl,
                grip,
                0.38 * caress + 0.43 * flex + 0.45 * explosion,
            );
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
                charge: 1.36 * explosion + 0.68 * charge.max(0.) + 0.5 * slash.max(0.),
                lateral: sidewind.force,
                press: sidewind.skirt,
            },
        );
        p.fk(m);
        self.burst = if charge > 0.04 {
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
        let p = &self.pose;
        let palm = p.joint(m, 86).lerp(p.joint(m, 31), 0.2);
        if self.prop == 1 {
            let q = p.skin[12].q * Quat::from_rotation_z(0.04) * Quat::from_rotation_x(0.375);
            let reach = self.weights[5] * curve(self.t - self.clocks[5], ATTACK).clamp(0., 1.);
            let together = 1. - ease((palm.distance(p.joint(m, 117)) - 1.22) / 2.25);
            let pos = palm.lerp(p.joint(m, 117), 0.5 * (1. - reach) * together)
                + p.skin[12].q
                    * vec3(
                        0.18 * reach,
                        -0.27 + 0.42 * together - 0.53 * reach,
                        0.23 + 0.66 * together - 0.05 * reach,
                    );
            Transform {
                q,
                t: pos - q * vec3(0., 0., 3.1),
            }
        } else {
            let u = curve(self.t - self.clocks[10] - 0.115, SLASH);
            let angle = -0.505 + self.weights[10] * (-0.458 + 2.02 * u);
            let q = p.skin[12].q * Quat::from_rotation_y(angle) * Quat::from_rotation_z(0.18);
            Transform {
                q,
                t: palm - q * vec3(-0.21, -0.015, 2.31),
            }
        }
    }
}
