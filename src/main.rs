use firefly::{core, renderer};
mod native;
use crate::core::{live_app::PRESETS, motion::GESTURES};
use anyhow::{bail, ensure, Context, Result};
use renderer::QUALITY;
use std::path::PathBuf;
const PROPS: [&str; 3] = ["none", "henshin", "weapon"];
struct Options {
    size: (i32, i32),
    out: Option<PathBuf>,
    sequence: Option<PathBuf>,
    action: bool,
    frames: u32,
    fps: u32,
    start: u32,
    end: Option<u32>,
    preset: usize,
    azimuth: Option<f32>,
    tier: usize,
    mood: usize,
    gesture: usize,
    prop: usize,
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
        action: false,
        frames: 180,
        fps: 30,
        start: 0,
        end: None,
        preset: 0,
        azimuth: None,
        tier: 0,
        mood: 0,
        gesture: 0,
        prop: 0,
        time: 0.,
        particles: true,
        lighting: 0,
        smoke: false,
    };
    let mut explicit_mood = false;
    let mut explicit_prop = false;
    let mut gesture = None;
    while let Some(flag) = args.next() {
        let mut value = || {
            args.next()
                .with_context(|| format!("missing value for {flag}"))
        };
        match flag.as_str() {
            "--inspect" => {
                for model in native::models()? {
                    model.dump()
                }
                return Ok(());
            }
            "--render-action" | "--render-turntable" => {
                opts.action = flag == "--render-action";
                opts.sequence = Some(value()?.into());
            }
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
            "--mood" => {
                let n: usize = value()?.parse()?;
                ensure!((1..=7).contains(&n), "mood 1..7");
                opts.mood = n - 1;
                explicit_mood = true
            }
            "--gesture" => {
                let name = value()?;
                gesture = Some(choice(
                    &GESTURES,
                    if name.eq_ignore_ascii_case("wind") {
                        "WindSwept"
                    } else {
                        &name
                    },
                )?)
            }
            "--prop" => {
                opts.prop = choice(&PROPS, &value()?)?;
                explicit_prop = true
            }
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
            "--lighting" => opts.lighting = choice(&["studio", "golden", "night"], &value()?)?,
            "--no-particles" => opts.particles = false,
            "--smoke" => opts.smoke = true,
            "--help" | "-h" => {
                println!("firefly [--inspect] [--render-still out.png | --render-turntable DIR | --render-action DIR --frames 180 --fps 30 --frame-start 0 --frame-end 180] [--size 1280x1600] [--preset {PRESETS:?}] [--azimuth degrees] [--quality {QUALITY:?}] [--time seconds] [--mood 1..7] [--gesture wind | {GESTURES:?}] [--prop {PROPS:?}] [--lighting studio|golden|night] [--no-particles] [--smoke]");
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
    opts.gesture = gesture.unwrap_or([0, 2, 4][opts.prop]);
    if let Some(i) = gesture {
        if !explicit_prop {
            opts.prop = core::motion::PROPS[i]
        }
        if !explicit_mood {
            opts.mood = core::motion::FEELINGS[i]
        }
    }
    native::run(opts)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reject_incomplete() {
        assert!(core::pmx::Model::parse(b"PMX ").is_err())
    }
    #[test]
    fn weapon_in_frame_and_pause_keeps_pose() {
        use crate::core::live_app::{Live, Scene};
        let scene = Scene::load(native::models().unwrap(), 3, 2, 4).unwrap();
        let mut live = Live::new(scene, 0);
        let mut vertices = Vec::new();
        for _ in 0..12 {
            let view = live.advance(0.15, 0.8);
            live.scene.pack(&mut vertices);
            for v in &vertices {
                let ndc = view.vp.project_point3(v.p);
                assert!(ndc.truncate().abs().max_element() < 1., "clipped at {ndc}");
            }
        }
        live.paused = true;
        live.pose_dirty = false;
        let t = live.scene.motion.t;
        live.preset(3);
        live.advance(0.18, 0.8);
        assert!(!live.pose_dirty);
        assert_eq!(t, live.scene.motion.t);
    }
    #[test]
    fn exercise_assets() {
        let models = native::models().unwrap();
        assert_eq!(models[0].vertices.len(), 28407);
        assert_eq!(models[1].bones.len(), 10);
        let mut s = core::live_app::Scene::load(models, 0, 0, 0).unwrap();
        let mut packed = vec![];
        for i in 0..7 {
            s.motion.mood = i;
            s.motion.prop = i % 3;
            s.motion.play(i % 5, true);
            for _ in 0..90 {
                s.motion.tick(&s.models[0], glam::vec3(0., -50., 12.))
            }
            s.pack(&mut packed);
            assert!(packed.iter().all(|v| v.p.is_finite()));
            for (foot, goal) in [(70, 6), (74, 9)] {
                let m = &s.models[0];
                let p = &s.motion.pose;
                assert!(p.joint(m, foot).distance(p.joint(m, goal)) < 0.03)
            }
        }
    }
}

#[cfg(test)]
mod interaction_tests {
    use crate::core::{
        interaction::{Hit, Pointers},
        live_app::{Live, Scene},
        motion::{GESTURES, PROPS},
    };
    use glam::{vec2, vec3};
    fn player() -> Live {
        Live::new(
            Scene::load(crate::native::models().unwrap(), 0, 0, 0).unwrap(),
            0,
        )
    }
    #[test]
    fn sidewind_reaches_temple_and_releases() {
        let mut l = player();
        l.scene.motion.perform(7, true);
        assert_eq!(GESTURES[7], "WindSwept");
        let m = &l.scene.models[0];
        let a = &mut l.scene.motion;
        let mut travel = 0.;
        for i in 0..395 {
            a.tick(m, vec3(0., -57., 13.));
            assert!(a.wind_travel >= travel);
            travel = a.wind_travel;
            if (100..170).contains(&i) {
                let p = &a.pose;
                let hand = p.joint(m, 31);
                let local = p.skin[15].q.conjugate() * (hand - p.skin[15].t);
                assert!(
                    local.x < -1. && local.y < -0.86 && local.z > 17.25,
                    "{local}"
                );
                assert!(p.joint(m, 49).z < 12.5);
                assert!(p.joint(m, 74).distance(p.joint(m, 9)) < 0.055);
            }
        }
        assert!((8.0..26.).contains(&travel));
        assert_eq!(a.goal, 0);
        assert!(a.pose.joint(m, 31).z < 12.5);
    }
    #[test]
    fn whole_repertoire_is_finite() {
        let mut live = player();
        let mut vertices = vec![];
        for (i, &prop) in PROPS.iter().enumerate() {
            live.scene.motion.perform(i, true);
            assert_eq!(live.scene.motion.prop, prop);
            for frame in 0..160 {
                live.advance(1. / 60., 0.8);
                if frame % 20 == 0 {
                    live.scene.pack(&mut vertices);
                    assert!(
                        vertices
                            .iter()
                            .all(|v| v.p.is_finite() && v.p.length() < 50.),
                        "{} {frame}",
                        GESTURES[i]
                    )
                }
            }
        }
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
}

#[cfg(test)]
mod health;
