use super::{body::Pose, pmx::Model, rig};
use glam::*;
pub const MOUTH: [usize; 5] = [
    rig::MOUTH_A,
    rig::MOUTH_I,
    rig::MOUTH_U,
    rig::MOUTH_E,
    rig::MOUTH_O,
];
pub struct Eyes {
    pub look: bool,
    pub micro: bool,
    pub auto: bool,
    pub squeeze: bool,
    pub manual: f32,
    pub vowel: usize,
    pub offset: Vec2,
    pub warmth: f32,
    pub blush: f32,

    aim: Vec2,
}
impl Default for Eyes {
    fn default() -> Self {
        Self {
            look: true,
            micro: true,
            auto: true,
            squeeze: true,
            manual: -2.,

            vowel: 0,
            offset: Vec2::ZERO,
            warmth: 0.,
            blush: 0.,

            aim: Vec2::ZERO,
        }
    }
}
impl Eyes {
    pub fn step(
        &mut self,
        m: &Model,
        p: &mut Pose,
        t: f32,
        cam: Vec3,
        weights: &[f32; 6],
        cycle: Option<f32>,
    ) {
        let d = p.skin[rig::HEAD].q.conjugate() * (cam - p.joint(m, rig::HEAD)).normalize_or_zero();
        let mut target = if self.look && d.y < -0.25 {
            vec2(d.x * 0.28, d.z * 0.26).clamp(Vec2::splat(-0.18), Vec2::splat(0.18))
        } else {
            Vec2::ZERO
        };
        if self.micro {
            target += vec2(
                cycle.map_or(t * 3.1, |a| 3. * a).sin(),
                cycle.map_or(t * 2.5, |a| 2. * a).cos(),
            ) * 0.012
        }
        self.aim = self.aim.lerp(
            (target + self.offset).clamp(Vec2::splat(-0.21), Vec2::splat(0.21)),
            0.18,
        );
        p.local[rig::EYES].q =
            Quat::from_rotation_z(self.aim.x) * Quat::from_rotation_x(-self.aim.y);
        let pulse =
            |x: f32| ((1. - x.abs() / 0.105).clamp(0., 1.) * std::f32::consts::FRAC_PI_2).sin();
        let auto = if self.auto {
            pulse(cycle.map_or(t % 4.73 - 3.32, |a| a - 0.62))
        } else {
            0.
        };
        let blink = pulse(t - self.manual - 0.10).max(auto);
        let [gentle, smile, shy, firm, surprised, relaxed] = *weights;
        // Closed lids and blinking share vertices; blend their weights rather
        // than summing two full deformations on the same eyelid.
        let open = 1. - blink;
        p.morph(m, rig::BLINK, blink);
        p.morph(
            m,
            rig::SMILE_EYES,
            open * (smile + gentle * 0.104 + relaxed * 0.063 + shy * 0.13 + self.warmth * 0.34)
                .min(1.),
        );
        p.morph(m, rig::BLUSH, (shy * 0.82 + self.blush).min(1.));
        if self.squeeze {
            p.morph(m, rig::SQUEEZE, blink * open * 0.43)
        }
        for (i, w) in [
            (rig::GENTLE_BROW, 0.35 * gentle + 0.62 * smile),
            (rig::FIRM_BROW, 0.75 * firm),
            (rig::SHY_BROW, 0.42 * shy),
            (rig::SURPRISED_BROW, 0.69 * surprised),
            (rig::SURPRISED_EYES, 0.53 * surprised),
        ] {
            p.morph(m, i, w * open)
        }
        if self.vowel > 0 {
            p.morph(m, MOUTH[self.vowel - 1], 0.82)
        } else {
            p.morph(
                m,
                rig::MOUTH_SOFT,
                0.34 * gentle + 0.16 * relaxed + 0.38 * shy + 0.28 * smile + self.warmth * 0.4,
            );
            p.morph(m, rig::MOUTH_A, 0.10 * gentle);
            p.morph(m, rig::MOUTH_SMILE, 0.27 * smile);
            p.morph(m, rig::MOUTH_O, 0.5 * surprised);
        }
    }
}
