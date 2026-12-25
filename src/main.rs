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
fn bench() -> Result<()> {
    use std::time::Instant;
    let t0 = Instant::now();
    let model = native::model()?;
    let parse_ms = t0.elapsed().as_secs_f64() * 1000.;
    let t1 = Instant::now();
    let scene = core::live_app::Scene::load(model, 0)?;
    let load_ms = t1.elapsed().as_secs_f64() * 1000.;
    let mut live = core::live_app::Live::new(scene, 0);

    let frames = 600usize;
    let t_sim = Instant::now();
    for _ in 0..frames {
        live.advance(1. / 60., 0.8);
    }
    let sim_us = t_sim.elapsed().as_secs_f64() * 1_000_000. / frames as f64;

    let mut skin_scratch = Vec::with_capacity(live.scene.model.bones.len());
    let mut packed = Vec::with_capacity(live.scene.model.vertices.len());
    let t_pack = Instant::now();
    for _ in 0..frames {
        live.scene.pack_with_scratch(&mut skin_scratch, &mut packed);
    }
    let pack_us = t_pack.elapsed().as_secs_f64() * 1_000_000. / frames as f64;

    let mut bone_rows = Vec::with_capacity(live.scene.model.bones.len() * 3);
    let sun_view =
        glam::Mat4::look_at_rh(glam::vec3(20., -30., 22.), glam::Vec3::ZERO, glam::Vec3::Z);
    let t_gpu = Instant::now();
    for _ in 0..frames {
        core::body::pack_bone_tex_rows(&live.scene.motion.pose.skin, &mut bone_rows);
        std::hint::black_box(live.scene.skin_bounds(sun_view));
        std::hint::black_box(live.scene.contacts_ubo());
    }
    let gpu_us = t_gpu.elapsed().as_secs_f64() * 1_000_000. / frames as f64;

    println!(
        "parse: {parse_ms:.2} ms | scene load: {load_ms:.2} ms | sim tick: {sim_us:.1} us/frame | cpu pack (legacy): {pack_us:.1} us/frame | gpu bone+bounds+ubo: {gpu_us:.1} us/frame"
    );
    Ok(())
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
            "--bench" => {
                bench()?;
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
                println!("firefly [--inspect] [--bench] [--render-still out.png | --render-turntable DIR --frames 180 --fps 30 --frame-start 0 --frame-end 180] [--size 1280x1600] [--preset {PRESETS:?}] [--azimuth degrees] [--quality {QUALITY:?}] [--time seconds] [--expression {FACES:?}] [--wind {WINDS:?}] [--lighting studio|golden|night] [--no-particles] [--smoke]");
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
    use glam::{vec2, vec3, Vec3};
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
    #[test]
    fn split_fk_matches_full_fk() {
        let mut l = player();
        for tick in 0..120 {
            if tick == 20 {
                l.scene.motion.react(Hit::Cloth, 0.7);
            }
            l.advance(1. / 60., 0.8);
            let split = l.scene.motion.pose.skin.clone();
            let model = &l.scene.model;
            l.scene.motion.pose.fk(model);
            for (i, (a, b)) in split.iter().zip(&l.scene.motion.pose.skin).enumerate() {
                let sign = if a.q.dot(b.q) < 0. { -1. } else { 1. };
                let q_diff = (a.q.x - sign * b.q.x)
                    .abs()
                    .max((a.q.y - sign * b.q.y).abs())
                    .max((a.q.z - sign * b.q.z).abs())
                    .max((a.q.w - sign * b.q.w).abs());
                assert!(
                    q_diff < 1e-6,
                    "tick {tick} bone {i} ({}) q diff {q_diff}",
                    model.bones[i].name
                );
                assert!(a.t.distance(b.t) < 1e-5, "tick {tick} bone {i} t");
            }
        }
    }
    #[test]
    fn skin_bounds_cover_full_mesh() {
        let mut l = player();
        let mut verts = Vec::new();
        for step in 0..4 {
            for _ in 0..45 {
                l.advance(1. / 60., 0.8);
            }
            l.scene.pack(&mut verts);
            let sun = match step {
                0 => vec3(-0.5, 0.8, 0.7).normalize(),
                1 => vec3(0.86, -0.34, 0.44).normalize(),
                2 => vec3(-0.75, 0.39, 0.58).normalize(),
                _ => vec3(0.2, 0.3, 0.9).normalize(),
            };
            let sun_view = glam::Mat4::look_at_rh(sun * 42., Vec3::ZERO, Vec3::Z);
            let (blo, bhi) = l.scene.skin_bounds(sun_view);
            let (mut lo, mut hi) = (Vec3::MAX, Vec3::MIN);
            for v in &verts {
                let p = sun_view.transform_point3(v.p);
                lo = lo.min(p);
                hi = hi.max(p);
            }
            assert!(
                lo.x >= blo.x - 0.35 && hi.x <= bhi.x + 0.35,
                "x {lo}..{hi} vs {blo}..{bhi}"
            );
            assert!(
                lo.y >= blo.y - 0.35 && hi.y <= bhi.y + 0.35,
                "y {lo}..{hi} vs {blo}..{bhi}"
            );
            assert!(
                lo.z >= blo.z - 0.35 && hi.z <= bhi.z + 0.35,
                "z {lo}..{hi} vs {blo}..{bhi}"
            );
        }
    }
}
