//! One continuous standing pose. The clock is fixed at 60 Hz; turntable
//! frequencies are integer harmonics so the first and last samples agree.
use super::{
    body::Pose,
    hand::Wrist,
    ik,
    interaction::Hit,
    pmx::Model,
    pupil::Eyes,
    rig,
    spring::{Springs, Wind},
};
use anyhow::{ensure, Result};
use glam::*;

pub const EXPRESSIONS: [&str; 6] = ["温柔", "笑眼", "害羞", "坚定", "惊讶", "放松"];
pub const FACES: [&str; 6] = ["gentle", "smile", "shy", "firm", "surprised", "relaxed"];
pub const WINDS: [&str; 3] = ["still", "soft", "night"];
pub const WIND_LABELS: [&str; 3] = ["静谧", "柔风", "夜风"];
pub const LIGHTINGS: [&str; 3] = ["studio", "golden", "night"];
pub const LIGHTING_LABELS: [&str; 3] = ["星穹展示厅", "匹诺康尼黄金时刻", "秘密基地萤火夜"];

pub struct Motion {
    pub pose: Pose,
    pub t: f32,
    pub phase: Option<f32>,
    pub eyes: Eyes,
    pub face: usize,
    pub breeze: usize,
    pub cursor: Vec2,
    pub cursor_time: f32,
    gaze: Vec2,
    reaction: Option<(Hit, f32, f32)>,
    blend: [f32; 6],
    wrists: [Wrist; 2],
    sleeve_hang: [Quat; 2],
    foot_rot: [Quat; 2],
    springs: Springs,
}
impl Motion {
    pub fn new(m: &Model, face: usize) -> Result<Self> {
        ensure!(
            m.bones.len() == 750
                && m.morphs.len() == 66
                && m.materials.len() == 34
                && m.bones[rig::HEAD].name == "頭"
                && m.bones[rig::R_WRIST].name == "右手首",
            "expected 流萤3.0.pmx"
        );
        ensure!(face < EXPRESSIONS.len(), "unknown expression");
        let mut blend = [0.; 6];
        blend[face] = 1.;
        let hang = vec3(-0.18, 0.13, -1.).normalize();
        let sleeve_hang = rig::SLEEVE_CHAINS.map(|chain| {
            let tail = m.bones[chain + 7].p - m.bones[chain].p;
            Quat::from_rotation_arc(tail.normalize(), hang)
        });
        Ok(Self {
            pose: Pose::new_with_secondary(m, |i, b| {
                i == rig::EYES
                    || rig::RIBBON_ROOTS.contains(&i)
                    || super::spring::is_spring_bone(&b.name)
            })?,
            t: 0.,
            phase: None,
            eyes: Eyes::default(),
            face,
            breeze: 1,
            cursor: Vec2::ZERO,
            cursor_time: -5.,
            gaze: Vec2::ZERO,
            reaction: None,
            blend,
            wrists: [Wrist::new(m, rig::R_WRIST), Wrist::new(m, rig::L_WRIST)],
            sleeve_hang,
            foot_rot: [Quat::from_rotation_z(-0.28), Quat::from_rotation_z(-0.21)],
            springs: Springs::new(m),
        })
    }
    pub fn react(&mut self, hit: Hit, x: f32) {
        if hit != Hit::Cloth {
            self.eyes.manual = self.t;
        }
        self.reaction = Some((hit, self.t, x * 2. - 1.));
    }
    pub fn tick(&mut self, m: &Model, cam: Vec3) {
        let t = self.t;
        let clock = |rate: f32, n: f32| self.phase.map_or(rate * t, |a| n * a);
        let breath = clock(1.62, 2.).sin();
        let sway = clock(0.79, 1.).sin();
        let shoulder = (clock(1.62, 2.) - 0.34).sin();
        let mut gust = 0.;
        let mut direction = 0.;
        self.eyes.warmth = 0.;
        self.eyes.blush = 0.;
        if let Some((hit, start, side)) = self.reaction {
            let dt = t - start;
            let response = (std::f32::consts::PI * (dt / 1.52).min(1.)).sin().powi(2);
            match hit {
                Hit::Cheek => self.eyes.blush = 0.45 * response,
                Hit::Crown | Hit::Hands => self.eyes.warmth = 0.35 * response,
                Hit::Cloth => gust = 0.45 * response,
            }
            direction = side;
            if dt >= 1.52 {
                self.reaction = None;
            }
        }
        for (i, v) in self.blend.iter_mut().enumerate() {
            *v += ((i == self.face) as u8 as f32 - *v) * 0.145;
        }
        let cursor = if self.eyes.look && t - self.cursor_time < 2.2 {
            self.cursor
        } else {
            Vec2::ZERO
        };
        self.gaze = self.gaze.lerp(cursor, 0.085);
        self.eyes.offset = self.gaze * vec2(0.105, -0.085);
        let bearing = cam.truncate().normalize_or_zero();
        let attention = if self.eyes.look {
            bearing.x * ((0.42 - bearing.y) * 1.53).clamp(0., 1.) * 0.107
        } else {
            0.
        };
        let p = &mut self.pose;
        p.reset(m);
        // Weight rests slightly off centre; chest and pelvis counter-rotate.
        let shift = -0.136 + 0.065 * sway;
        p.local[rig::CENTER].t = vec3(shift, 0., -0.062 - 0.011 * breath);
        p.local[rig::PELVIS].q = Quat::from_euler(EulerRot::ZXY, -0.112, 0., -0.026 * shift);
        p.local[rig::UPPER_BODY].q =
            Quat::from_rotation_z(-0.126 - 0.014 * sway) * Quat::from_rotation_y(-0.054 * shift);
        p.local[rig::CHEST].q = Quat::from_rotation_x(0.017 * breath);
        p.local[rig::NECK].q = Quat::from_euler(
            EulerRot::ZXY,
            0.062,
            0.014 * shoulder + 0.034 * self.blend[2],
            0.,
        );
        p.local[rig::HEAD].q = Quat::from_euler(
            EulerRot::ZXY,
            0.064 + 0.018 * clock(0.96, 1.).cos() + attention + 0.128 * self.gaze.x,
            0.092 * self.gaze.y + 0.013 * shoulder,
            -0.042 + 0.018 * sway,
        );
        for (i, side) in [(rig::R_SHOULDER, -1.), (rig::L_SHOULDER, 1.)] {
            p.local[i].q = Quat::from_euler(
                EulerRot::ZYX,
                -side * 0.018,
                -side * 0.017 * shoulder,
                0.022 * sway,
            );
        }
        p.local[rig::R_FOOT_IK].t = vec3(-0.39, -0.1, 0.);
        p.local[rig::L_FOOT_IK].t = vec3(0.34, -0.63, 0.);
        p.local[rig::R_FOOT_IK].q = self.foot_rot[0];
        p.local[rig::L_FOOT_IK].q = self.foot_rot[1];
        p.fk_core();
        ik::feet(m, p);
        let chest = p.skin[rig::CHEST];
        for (idx, (side, arm, elbow, wrist, finger)) in [
            (-1., rig::R_ARM, rig::R_ELBOW, rig::R_WRIST, rig::R_FINGERS),
            (1., rig::L_ARM, rig::L_ELBOW, rig::L_WRIST, rig::L_FINGERS),
        ]
        .into_iter()
        .enumerate()
        {
            let wrist_goal = chest.point(vec3(
                side * (3.29 + 0.047 * sway) - 0.125,
                -0.52 - 0.075 * shoulder,
                11.56 + 0.051 * shoulder,
            ));
            let lower = ik::solve(
                m,
                p,
                [arm, elbow, wrist],
                wrist_goal,
                chest.q * vec3(0.84 * side, 0.74, -0.53),
            );
            let q = self.wrists[idx].relax(p, wrist, lower, chest.q, side);
            if idx == 0 {
                let q_inv = q.conjugate();
                for (&chain, &hang_q) in rig::SLEEVE_CHAINS.iter().zip(&self.sleeve_hang) {
                    p.local[chain].q = q_inv * hang_q;
                }
            }
            super::hand::fingers(&mut p.local, finger, side, 0.281 + 0.012 * shoulder);
        }
        p.fk_core();
        self.eyes.step(m, p, t, cam, &self.blend, self.phase);
        self.springs.step(
            m,
            p,
            t,
            self.phase,
            Wind {
                strength: [0., 1., 2.35][self.breeze],
                gust,
                direction,
            },
        );
        p.fk_secondary();
        self.t += 1. / 60.;
    }
}
