use super::{body::Pose, pmx::Model};
use glam::*;
pub const FACES: [usize; 14] = [7, 9, 10, 16, 17, 18, 19, 23, 25, 13, 0, 1, 2, 65];
pub const MOUTH: [usize; 5] = [29, 31, 33, 30, 34];
pub struct Eyes {
    pub look: bool,
    pub micro: bool,
    pub auto: bool,
    pub squeeze: bool,
    pub manual: f32,
    pub face: usize,
    pub vowel: usize,
    pub offset: Vec2,
    pub smile: f32,
    pub closure: f32,
    pub affection: f32,
    pub blush: f32,
    pub surprise: f32,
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
            face: 0,
            vowel: 0,
            offset: Vec2::ZERO,
            smile: 0.,
            closure: 0.,
            affection: 0.,
            blush: 0.,
            surprise: 0.,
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
        moods: &[f32; 7],
        cycle: Option<f32>,
    ) {
        let d = p.skin[15].q.conjugate() * (cam - p.joint(m, 15)).normalize_or_zero();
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
        p.local[56].q = Quat::from_rotation_z(self.aim.x) * Quat::from_rotation_x(-self.aim.y);
        let pulse =
            |x: f32| ((1. - x.abs() / 0.105).clamp(0., 1.) * std::f32::consts::FRAC_PI_2).sin();
        let blink = self
            .closure
            .clamp(0., 1.)
            .max(pulse(t - self.manual - 0.10))
            .max(if self.auto {
                pulse(cycle.map_or(t % 4.73 - 3.32, |a| a - 0.62))
            } else {
                0.
            });
        if self.face > 0 {
            p.morph(m, FACES[self.face - 1], 1.)
        } else {
            p.morph(m, 6, blink);
            p.morph(
                m,
                7,
                (1. - blink) * self.smile.max(moods[1] * 0.104 + moods[0] * 0.063),
            );
            p.morph(m, 65, self.blush * (1. - moods[5]));
            p.morph(m, 25, self.surprise * 0.52 * (1. - blink));
            if self.squeeze {
                p.morph(m, 14, blink * (1. - blink) * 0.43)
            }
            for (i, b, v) in [
                (1, 2, 0.35),
                (2, 2, 0.62),
                (3, 0, 0.75),
                (4, 1, 0.75),
                (5, 65, 1.),
                (5, 1, 0.42),
                (6, 4, 0.69),
                (6, 25, 0.53),
            ] {
                p.morph(m, b, v * moods[i] * (1. - blink))
            }
        }
        if self.vowel > 0 {
            p.morph(m, MOUTH[self.vowel - 1], 0.82)
        } else {
            p.morph(
                m,
                52,
                self.smile * 0.38 + self.blush * 0.18 + self.affection * 0.19,
            );
            for (i, b, v) in [
                (0, 52, 0.16),
                (1, 52, 0.34),
                (1, 29, 0.143),
                (2, 38, 0.53),
                (4, 54, 0.35),
                (5, 52, 0.38),
                (6, 34, 0.50),
            ] {
                p.morph(m, b, v * moods[i])
            }
        }
    }
}
