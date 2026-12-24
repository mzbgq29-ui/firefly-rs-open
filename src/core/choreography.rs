//! Time in seconds. Shape-preserving Hermite curves keep an extremum at a
//! planted foot or held hand without freezing the intervening motion.
use glam::*;
pub fn curve(t: f32, keys: &[(f32, f32)]) -> f32 {
    let i = keys.partition_point(|&(x, _)| x <= t);
    if i == 0 {
        return keys[0].1;
    }
    if i == keys.len() {
        return keys[i - 1].1;
    }
    let slope = |j: usize| (keys[j + 1].1 - keys[j].1) / (keys[j + 1].0 - keys[j].0);
    let tangent = |j: usize| {
        if j == 0 || j + 1 == keys.len() {
            return 0.;
        }
        let (a, b) = (slope(j - 1), slope(j));
        if a * b > 0. {
            2. * a * b / (a + b)
        } else {
            0.
        }
    };
    let ((t0, y0), (t1, y1)) = (keys[i - 1], keys[i]);
    let span = t1 - t0;
    let u = (t - t0) / span;
    y0 + (y1 - y0) * u * u * (3. - 2. * u)
        + span * u * (1. - u) * ((1. - u) * tangent(i - 1) - u * tangent(i))
}
pub fn ease(t: f32) -> f32 {
    let u = t.clamp(0., 1.);
    u * u * (3. - 2. * u)
}
pub fn phrase(t: f32, start: f32, peak: f32, end: f32, rest: f32) -> f32 {
    ease((t - start) / (peak - start)) * (1. - ease((t - end) / (rest - end)))
}
pub const DURATION: [f32; 14] = [
    3., 3.45, 4.2, 4.1, 3., 3.3, 3.05, 6.0, 3.9, 4.05, 3.5, 4.2, 4.35, 4.8,
];
pub const RAISE: &[(f32, f32)] = &[
    (0., 0.),
    (0.19, -0.028),
    (0.52, 0.52),
    (0.91, 1.025),
    (1.21, 1.),
];
pub const BRUSH: &[(f32, f32)] = &[
    (0., 0.),
    (0.23, 0.035),
    (0.73, 0.59),
    (1.29, 1.),
    (1.78, 0.98),
    (2.45, 0.91),
    (2.86, 0.77),
    (3.57, 0.17),
    (4.06, 0.),
];
pub const ATTACK: &[(f32, f32)] = &[
    (0., 0.),
    (0.4, -0.14),
    (0.73, -0.22),
    (0.97, 0.31),
    (1.19, 1.04),
    (1.36, 0.97),
    (1.69, 1.),
    (2.13, 0.95),
    (2.96, 0.),
];
pub const SLASH: &[(f32, f32)] = &[
    (0., 0.),
    (0.32, -0.11),
    (0.79, -0.29),
    (1.01, -0.22),
    (1.36, 1.07),
    (1.61, 0.97),
    (1.87, 0.99),
    (2.34, 0.62),
    (3.19, 0.),
];
/// A crosswind arrives before the shoulders move. The second gust hits while
/// the fingers are already at the temple. The smile survives the last ripple.
pub struct WindSwept {
    time: f32,
    weight: f32,
    pub force: f32,
    pub brace: f32,
    pub skirt: f32,
    pub tuck: f32,
    pub glance: f32,
    pub smile: f32,
    pub squint: f32,
}
impl WindSwept {
    pub fn sample(time: f32, weight: f32) -> Self {
        let wind = curve(
            time,
            &[
                (0., 0.),
                (0.37, 0.14),
                (0.64, 0.31),
                (1.12, 1.),
                (1.56, 0.68),
                (2.11, 0.92),
                (2.7, 0.51),
                (3.17, 0.59),
                (3.85, 0.17),
                (4.7, 0.),
            ],
        );
        Self {
            time,
            weight,
            force: weight * wind,
            brace: weight
                * curve(
                    time,
                    &[
                        (0., 0.),
                        (0.34, -0.064),
                        (0.93, 0.78),
                        (1.46, 1.),
                        (2.13, 0.85),
                        (2.53, 0.93),
                        (3.52, 0.61),
                        (4.85, -0.062),
                        (5.79, 0.),
                    ],
                ),
            skirt: weight * phrase(time, 0.53, 1.49, 3.49, 4.88),
            tuck: weight * phrase(time, 1.52, 2.82, 3.37, 4.46),
            glance: weight * phrase(time, 2.68, 3.99, 4.58, 5.88),
            smile: weight * phrase(time, 1.92, 3.8, 4.68, 5.97),
            squint: weight
                * curve(
                    time,
                    &[
                        (0., 0.),
                        (0.7, 0.05),
                        (1.08, 0.83),
                        (1.51, 0.34),
                        (2.14, 0.51),
                        (2.7, 0.21),
                        (3.48, 0.),
                        (4.09, 0.),
                        (4.29, 0.88),
                        (4.55, 0.),
                    ],
                ),
        }
    }
    pub fn hand(&self, delay: f32) -> f32 {
        self.weight
            * curve(
                self.time - delay,
                &[
                    (0., 0.),
                    (0.39, 0.02),
                    (0.73, 0.24),
                    (1.16, 0.84),
                    (1.45, 1.),
                    (2.16, 0.978),
                    (2.86, 1.),
                    (3.58, 0.936),
                    (4.04, 0.74),
                    (4.72, 0.22),
                    (5.22, 0.),
                ],
            )
    }
}
pub const CLASP: &[(f32, f32)] = &[
    (0., 0.),
    (0.25, 0.024),
    (0.72, 0.55),
    (1.16, 1.),
    (1.65, 0.965),
    (2.14, 1.),
    (2.74, 0.97),
    (3.86, 0.),
];

/// Preserve a planted foot through each opposite swing. In each pair of steps
/// both soles change bearing by a quarter turn. The pelvis never stops midway.
pub struct Turn {
    pub yaw: f32,
    pub spread: f32,
    pub support: f32,
    pub lead: f32,
    pub phase: f32,
}
impl Turn {
    pub fn new(age: Option<f32>) -> Self {
        let time = age.unwrap_or(0.);
        let phase = ((time - 0.24) / 2.48).clamp(0., 1.);
        let u = 8. * phase;
        let turn = if phase < 0.10 {
            phase * phase * 5.
        } else if phase > 0.90 {
            0.90 - (1. - phase).powi(2) * 5.
        } else {
            phase - 0.05
        };
        let yaw = turn / 0.90 * std::f32::consts::TAU;
        let spread = (std::f32::consts::PI * phase).sin().max(0.);
        let support = (u * std::f32::consts::PI).sin();
        let lead = curve(
            time,
            &[
                (0., 0.),
                (0.25, -0.16),
                (0.76, 0.34),
                (1.2, 0.48),
                (1.65, -0.34),
                (2.32, 0.38),
                (2.79, -0.087),
                (3., 0.),
            ],
        );
        Self {
            yaw,
            spread,
            support,
            lead,
            phase,
        }
    }
    pub fn foot(&self, right: bool) -> (f32, f32) {
        let u = 8. * self.phase;
        let base = if right { 0. } else { 1. };
        let mut heading = 0.;
        let mut lift = 0.;
        for i in 0..4 {
            let f = (u - base - i as f32 * 2.).clamp(0., 1.);
            heading += ease(f);
            lift += 16. * f * f * (1. - f) * (1. - f);
        }
        (heading * std::f32::consts::FRAC_PI_2, lift)
    }
}

pub fn fingers(
    local: &mut [super::body::Transform],
    root: usize,
    side: f32,
    curl: f32,
    grip: f32,
    fan: f32,
) {
    // Pinky through index, with different MCP flexion and abduction.
    for (offset, amount, spread) in [
        (12, 1.37, 0.11),
        (9, 1.14, 0.046),
        (0, 0.93, -0.018),
        (6, 0.69, -0.081),
    ] {
        for (j, gain) in [0.73, 1.04, 0.63].into_iter().enumerate() {
            let bend = (curl * amount + grip * (1.02 - 0.05 * amount)) * gain;
            let splay = if j == 0 {
                spread * (0.64 + fan) * (1. - grip)
            } else {
                0.
            };
            local[root + offset + j].q =
                Quat::from_rotation_z(side * splay) * Quat::from_rotation_y(side * bend)
        }
    }
    for (j, gain) in [0.44, 0.73, 0.83].into_iter().enumerate() {
        let thumb = (curl * 0.59 + grip * 0.78) * gain;
        local[root + 3 + j].q = Quat::from_euler(
            EulerRot::ZXY,
            side * (0.11 * grip - 0.085 * fan),
            -thumb * 0.7,
            side * thumb,
        );
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn one_foot_supports_each_turn_step() {
        for i in 0..=160 {
            let step = Turn::new(Some(0.24 + 2.48 * i as f32 / 160.));
            let (a, b) = (step.foot(true), step.foot(false));
            assert!(a.1 * b.1 < 1e-6);
            if i == 160 {
                assert!((a.0 - b.0).abs() < 1e-5 && (a.0 - std::f32::consts::TAU).abs() < 1e-5)
            }
        }
    }
    #[test]
    fn overshoot_is_explicit() {
        for &(t, y) in ATTACK {
            assert!((curve(t, ATTACK) - y).abs() < 1e-6)
        }
        for i in 0..360 {
            assert!((-0.221..=1.041).contains(&curve(i as f32 / 100., ATTACK)))
        }
    }
}
