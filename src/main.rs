use firefly::{core, renderer};
mod native;
use crate::core::{
    live_app::PRESETS,
    motion::{FACES, LIGHTINGS, WINDS},
};
use anyhow::{bail, ensure, Context, Result};
use renderer::QUALITY;
use std::path::PathBuf;

struct Options {
    size: (i32, i32),
    out: Option<PathBuf>,
    sequence: Option<PathBuf>,

    frames: u32,
    fps: u32,
    start: u32,
    end: Option<u32>,
    preset: usize,
    azimuth: Option<f32>,
    tier: usize,
    face: usize,
    wind: usize,
    time: f32,
    particles: bool,
    lighting: usize,
    smoke: bool,
}
fn choice(names: &[&str], value: &str) -> Result<usize> {
    names
        .iter()
        .position(|x| x.eq_ignore_ascii_case(value))
        .with_context(|| format!("expected {names:?}, got {value}"))
}
fn main() -> Result<()> {
    let mut args = std::env::args().skip(1);
    let mut opts = Options {
        size: (864, 1080),
        out: None,
        sequence: None,

        frames: 180,
        fps: 30,
        start: 0,
        end: None,
        preset: 0,
        azimuth: None,
        tier: 0,
        face: 0,
        wind: 1,
        time: 0.,
        particles: true,
        lighting: 0,
        smoke: false,
    };
    while let Some(flag) = args.next() {
        let mut value = || {
            args.next()
                .with_context(|| format!("missing value for {flag}"))
        };
        match flag.as_str() {
            "--inspect" => {
                native::model()?.dump();
                return Ok(());
            }
            "--render-turntable" => opts.sequence = Some(value()?.into()),
            "--frames" => opts.frames = value()?.parse()?,
            "--fps" => opts.fps = value()?.parse()?,
            "--frame-start" => opts.start = value()?.parse()?,
            "--frame-end" => opts.end = Some(value()?.parse()?),
            "--render-still" => opts.out = Some(value()?.into()),
            "--azimuth" => {
                let a: f32 = value()?.parse()?;
                ensure!(a.is_finite(), "invalid angle");
                opts.azimuth = Some(a.rem_euclid(360.))
            }
            "--preset" => opts.preset = choice(&PRESETS, &value()?)?,
            "--quality" => opts.tier = choice(&QUALITY, &value()?)?,
            "--expression" => opts.face = choice(&FACES, &value()?)?,
            "--wind" => opts.wind = choice(&WINDS, &value()?)?,
            "--time" => {
                opts.time = value()?.parse()?;
                ensure!((0.0..=600.).contains(&opts.time), "time 0..600")
            }
            "--size" => {
                let s = value()?;
                let (w, h) = s.split_once('x').context("size WxH")?;
                opts.size = (w.parse()?, h.parse()?);
                ensure!(
                    [opts.size.0, opts.size.1]
                        .into_iter()
                        .all(|n| (32..=8192).contains(&n)),
                    "size 32..8192"
                )
            }
            "--lighting" => opts.lighting = choice(&LIGHTINGS, &value()?)?,
            "--no-particles" => opts.particles = false,
            "--smoke" => opts.smoke = true,
            "--help" | "-h" => {
                println!("firefly [--inspect] [--render-still out.png | --render-turntable DIR --frames 180 --fps 30 --frame-start 0 --frame-end 180] [--size 1280x1600] [--preset {PRESETS:?}] [--azimuth degrees] [--quality {QUALITY:?}] [--time seconds] [--expression {FACES:?}] [--wind {WINDS:?}] [--lighting studio|golden|night] [--no-particles] [--smoke]");
                return Ok(());
            }
            _ => bail!("unknown argument {flag}"),
        }
    }
    ensure!(
        opts.out.is_none() || opts.sequence.is_none(),
        "choose still or turntable"
    );
    let end = opts.end.unwrap_or(opts.frames);
    ensure!(
        (1..=120).contains(&opts.fps)
            && (2..=36000).contains(&opts.frames)
            && opts.start < end
            && end <= opts.frames,
        "invalid fps, frames or half-open range"
    );
    native::run(opts)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reject_incomplete() {
        assert!(core::pmx::Model::parse(b"PMX ").is_err())
    }
    use crate::core::{
        interaction::{Hit, Pointers},
        live_app::{Live, Scene},
    };
    use glam::{vec2, vec3};
    fn player() -> Live {
        Live::new(Scene::load(native::model().unwrap(), 0).unwrap(), 0)
    }
    #[test]
    fn idle_geometry_and_ground_contact() {
        let mut l = player();
        let mut vertices = Vec::new();
        let mut hand = None;
        for tick in 0..1200 {
            l.scene.motion.breeze = tick / 400;
            let v = l.advance(1. / 60., 0.8);
            let m = &l.scene.model;
            let p = &l.scene.motion.pose;
            for (foot, goal) in [(70, 6), (74, 9)] {
                assert!(p.joint(m, foot).distance(p.joint(m, goal)) < 0.03);
            }
            for w in [31, 49] {
                let pos = p.joint(m, w);
                assert!((10.8..12.6).contains(&pos.z) && pos.x.abs() > 2.67);
                if w == 31 {
                    assert!(pos.distance(*hand.get_or_insert(pos)) < 0.58);
                }
                let q = core::hand::bind(m, w);
                let (flex, side, _) =
                    (q.conjugate() * p.local[w].q * q).to_euler(glam::EulerRot::YZX);
                assert!(
                    flex.abs() <= core::hand::FLEX + 1e-5
                        && side.abs() <= core::hand::DEVIATION + 1e-5
                );
            }
            if tick % 60 == 0 {
                l.scene.pack(&mut vertices);
                assert_eq!(vertices.len(), 28407);
                assert!(vertices.iter().all(|x| x.p.is_finite()
                    && v.vp.project_point3(x.p).truncate().abs().max_element() < 1.));
            }
        }
        l.paused = true;
        l.pose_dirty = false;
        let t = l.scene.motion.t;
        l.preset(3);
        l.advance(0.18, 0.8);
        assert_eq!(t, l.scene.motion.t);
        assert!(!l.pose_dirty);
    }
    #[test]
    fn native_morphs_and_wind_respond_independently() {
        let mut l = player();
        let mut faces: Vec<Vec<glam::Vec3>> = vec![];
        for i in 0..6 {
            l.scene.motion.face = i;
            for _ in 0..60 {
                l.advance(1. / 60., 0.8);
            }
            let deltas = &l.scene.motion.pose.delta;
            assert!(deltas.iter().all(|v| v.is_finite()));
            assert!(deltas.iter().any(|v| v.length() > 0.001));
            for other in &faces {
                assert_ne!(deltas, other);
            }
            faces.push(deltas.clone());
        }
        let mut calm = player();
        let mut windy = player();
        calm.scene.motion.breeze = 0;
        windy.scene.motion.breeze = 2;
        for _ in 0..180 {
            calm.advance(1. / 60., 0.8);
            windy.advance(1. / 60., 0.8);
        }
        let a = &calm.scene.motion.pose;
        let b = &windy.scene.motion.pose;
        for i in [113, 184, 321, 574] {
            assert!(a.skin[i].q.angle_between(b.skin[i].q) > 0.0001, "{i}");
        }
        assert_eq!(a.skin[31].q, b.skin[31].q);
    }
    #[test]
    fn taps_do_not_steal_drags_or_pinches() {
        let mut live = player();
        let size = vec2(960., 1200.);
        let v = live.advance(0.05, 0.8);
        let screen =
            |p| (v.vp.project_point3(p).truncate() * vec2(0.5, -0.5) + vec2(0.5, 0.5)) * size;
        let crown = screen(live.scene.motion.pose.skin[15].point(vec3(0., -0.44, 19.87)));
        assert_eq!(live.hit(crown, size), Some(Hit::Crown));
        let mut inputs = Pointers::default();
        inputs.down(1, crown, 0., false);
        assert!(inputs.up(&mut live, 1, crown, 100., size).is_some());
        inputs.down(1, crown, 200., false);
        inputs.moved(&mut live, 1, crown + vec2(25., 0.), size);
        assert!(inputs.up(&mut live, 1, crown, 300., size).is_none());
        inputs.down(1, crown, 400., false);
        inputs.down(2, crown + vec2(40., 0.), 420., false);
        let span = live.target.span;
        inputs.moved(&mut live, 2, crown + vec2(60., 0.), size);
        assert!(live.target.span < span);
        assert!(inputs.up(&mut live, 1, crown, 480., size).is_none());
    }
    #[test]
    fn loop_closes_after_360_ticks() {
        let mut l = player();
        l.advance(1. / 60., 0.8);
        let mut start = vec![];
        let mut end = vec![];
        for tick in -180_i32..=360 {
            l.cycle_tick(tick.rem_euclid(360) as f32 / 360., 0.8);
            if tick == 0 {
                l.scene.pack(&mut start)
            }
        }
        l.scene.pack(&mut end);
        let drift = start
            .iter()
            .zip(end)
            .map(|(a, b)| a.p.distance(b.p))
            .fold(0_f32, f32::max);
        assert!(drift < 0.001, "max endpoint displacement {drift}");
    }
    #[test]
    fn live_apply_command_updates_shared_state() {
        let mut l = player();
        assert!(l.apply_command("face", 4));
        assert_eq!(l.scene.motion.face, 4);
        assert!(l.apply_command("wind", 2));
        assert_eq!(l.scene.motion.breeze, 2);
        assert!(l.apply_command("light", 1));
        assert_eq!(l.scene.lighting, 1);
        assert!(l.apply_command("cam", 2));
        assert_eq!(l.preset_index, 2);
        assert!(l.apply_command("pause", 0));
        assert!(l.paused);
        assert!(l.apply_command("blink", 0));
        assert!(!l.paused);
        assert!(l.apply_command("motes", 0));
        assert!(!l.particles);
        assert!(l.apply_command("vowel", 0));
        assert_eq!(l.scene.motion.eyes.vowel, 1);
        assert!(!l.apply_command("unknown", 0));
        assert!(!l.apply_command("face", 99));
    }
}
