use super::{
    body::{BoneXform, Transform},
    geom::{GpuVertex, Mesh, Packed},
    motion::{Motion, EXPRESSIONS, LIGHTINGS, WINDS},
    pmx::Model,
    rig,
    skirt::{Contacts, ContactsUbo},
};
use anyhow::Result;
use glam::*;

pub struct View {
    pub eye: Vec3,
    pub focal: f32,
    pub view: Mat4,
    pub vp: Mat4,
}

pub struct Scene {
    pub model: Model,
    pub motion: Motion,
    pub lighting: usize,
    mesh: Mesh,
}

impl Scene {
    pub fn load(model: Model, face: usize) -> Result<Self> {
        let motion = Motion::new(&model, face)?;
        let mesh = Mesh::prepare(&model);
        Ok(Self {
            model,
            motion,
            lighting: 0,
            mesh,
        })
    }
    pub fn gpu_vertices(&self) -> Vec<GpuVertex> {
        self.mesh.gpu_vertices()
    }
    pub fn morph_range(&self) -> Option<std::ops::Range<usize>> {
        self.mesh.morph_range()
    }
    pub fn skin_bounds(&self, sun_view: Mat4) -> (Vec3, Vec3) {
        self.mesh.skin_bounds(&self.motion.pose, sun_view)
    }
    pub fn contacts_ubo(&self) -> ContactsUbo {
        Contacts::new(&self.model, &self.motion.pose, true, true).to_ubo()
    }
    pub fn pack(&self, out: &mut Vec<Packed>) {
        let mut scratch = Vec::with_capacity(self.motion.pose.skin.len());
        self.pack_with_scratch(&mut scratch, out);
    }
    pub fn pack_with_scratch(&self, scratch: &mut Vec<BoneXform>, out: &mut Vec<Packed>) {
        out.clear();
        let contacts = Contacts::new(&self.model, &self.motion.pose, true, true);
        self.mesh.pack_with_scratch(
            &self.model,
            &self.motion.pose,
            Transform::default(),
            Some(&contacts),
            scratch,
            out,
        );
    }
}

pub const PRESETS: [&str; 4] = ["full", "waist", "face", "back"];

pub fn parse_command(cmd: &str) -> (&str, usize) {
    let split = cmd.find(|c: char| c.is_ascii_digit()).unwrap_or(cmd.len());
    let (key, n) = cmd.split_at(split);
    (key, n.parse::<usize>().unwrap_or(0))
}

pub fn clamped_render_size(w: f64, h: f64, dpr: f64, max_pixels: f64, max_dim: f64) -> (i32, i32) {
    let w = w.max(1.0);
    let h = h.max(1.0);
    let scale = dpr
        .min((max_pixels / (w * h)).sqrt())
        .min(max_dim / w.max(h));
    (
        (w * scale).round().max(1.0) as i32,
        (h * scale).round().max(1.0) as i32,
    )
}

#[derive(Clone, Copy)]
pub struct Orbit {
    pub yaw: f32,
    pub pitch: f32,
    pub span: f32,
    pub center: Vec3,
}

impl Orbit {
    fn preset(i: usize) -> Self {
        let (yaw, pitch, span, z) = match i {
            1 => (0.105, 0.035, 12.55, 15.4),
            2 => (-0.055, 0.018, 5.13, 18.48),
            3 => (std::f32::consts::PI, 0.046, 26.75, 12.73),
            _ => (0., 0.046, 26.75, 12.73),
        };
        Self {
            yaw,
            pitch,
            span,
            center: vec3(if i == 2 { 0.19 } else { 0. }, 0., z),
        }
    }
    fn view(&self, aspect: f32, offset: Vec3) -> View {
        // A modest telephoto perspective keeps the head-to-boot ratio stable.
        let full = ((self.span - 12.) / 12.).clamp(0., 1.);
        let half = 0.20 - 0.039 * full;
        let r = self.span * 0.5 / half.tan() * (0.55 / aspect).max(1.);
        let at = self.center + offset;
        let eye = at
            + Quat::from_rotation_z(self.yaw) * vec3(0., -self.pitch.cos(), self.pitch.sin()) * r;
        let view = Mat4::look_at_rh(eye, at, Vec3::Z);
        View {
            view,
            eye,
            focal: 0.5 / half.tan(),
            vp: Mat4::perspective_rh_gl(half * 2., aspect, 1.5, 650.) * view,
        }
    }
}

pub struct Live {
    pub scene: Scene,
    pub preset_index: usize,
    pub target: Orbit,
    orbit: Orbit,
    pub follow: bool,
    pub paused: bool,
    pub particles: bool,
    pub pose_dirty: bool,
    acc: f32,
    offset: Vec3,
}

impl Live {
    pub fn new(scene: Scene, preset: usize) -> Self {
        let orbit = Orbit::preset(preset);
        Self {
            scene,
            preset_index: preset,
            target: orbit,
            orbit,
            follow: false,
            paused: false,
            particles: true,
            pose_dirty: true,
            acc: 0.,
            offset: Vec3::ZERO,
        }
    }
    pub fn preset(&mut self, i: usize) {
        self.preset_index = i;
        self.target = Orbit::preset(i);
        self.follow = false;
    }
    pub fn apply_command(&mut self, key: &str, i: usize) -> bool {
        let a = &mut self.scene.motion;
        match key {
            "face" if i < EXPRESSIONS.len() => {
                a.face = i;
                self.paused = false;
            }
            "wind" if i < WINDS.len() => {
                a.breeze = i;
                self.paused = false;
            }
            "light" if i < LIGHTINGS.len() => self.scene.lighting = i,
            "cam" | "reset" if i < PRESETS.len() => self.preset(i),
            "auto" => a.eyes.auto = !a.eyes.auto,
            "look" => a.eyes.look = !a.eyes.look,
            "motes" => self.particles = !self.particles,
            "vowel" => {
                a.eyes.vowel = (a.eyes.vowel + 1) % 6;
                self.paused = false;
            }
            "blink" => {
                a.eyes.manual = a.t;
                self.paused = false;
            }
            "pause" => self.paused = !self.paused,
            _ => return false,
        }
        true
    }
    pub fn cycle_view(&self, phase: f32, aspect: f32) -> View {
        let mut orbit = self.orbit;
        orbit.yaw -= phase * std::f32::consts::TAU;
        orbit.view(aspect, Vec3::ZERO)
    }
    pub fn cycle_tick(&mut self, phase: f32, aspect: f32) {
        let eye = self.cycle_view(phase, aspect).eye;
        self.scene.motion.phase = Some(phase * std::f32::consts::TAU);
        self.scene.motion.tick(&self.scene.model, eye);
    }
    pub fn advance(&mut self, dt: f32, aspect: f32) -> View {
        let a = 1. - (-dt * 12.).exp();
        let desired = self.target;
        let o = &mut self.orbit;
        if self.scene.motion.t == 0. {
            *o = desired;
        }
        o.center = o.center.lerp(desired.center, a);
        o.span += (desired.span - o.span) * a;
        o.yaw += (self.target.yaw - o.yaw) * a;
        o.pitch += (self.target.pitch - o.pitch) * a;
        let m = &self.scene.model;
        let motion = &mut self.scene.motion;
        if !self.paused {
            self.acc += dt;
            let cam = o.view(aspect, self.offset).eye;
            while self.acc >= 1. / 60. {
                motion.tick(m, cam);
                self.acc -= 1. / 60.;
                self.pose_dirty = true
            }
        }
        let follow = if self.follow {
            motion.pose.joint(m, rig::HEAD) + vec3(0., 0., 0.54) - o.center
        } else {
            Vec3::ZERO
        };
        self.offset = self.offset.lerp(follow, a);
        o.view(aspect, self.offset)
    }
    pub fn hit(&self, point: Vec2, size: Vec2) -> Option<super::interaction::Hit> {
        use super::interaction::Hit;
        let camera = self.orbit.view(size.x / size.y, self.offset);
        let model = &self.scene.model;
        let pose = &self.scene.motion.pose;
        let test = |world: Vec3, radius: f32| {
            let clip = camera.vp * world.extend(1.);
            if clip.w <= 0. {
                return false;
            }
            let center =
                (clip.truncate().truncate() / clip.w * vec2(0.5, -0.5) + Vec2::splat(0.5)) * size;
            point.distance(center) < radius * size.y / (clip.w / camera.focal)
        };
        let head = pose.skin[rig::HEAD];
        if test(head.point(vec3(0., -0.44, 19.87)), 1.02) {
            return Some(Hit::Crown);
        }
        if test(head.point(vec3(0., -0.71, 18.48)), 1.06) {
            return Some(Hit::Cheek);
        }
        let joint = |i| pose.joint(model, i);
        if [rig::R_WRIST, rig::L_WRIST, rig::R_FINGERS, rig::L_FINGERS]
            .iter()
            .any(|&i| test(joint(i), 0.76))
        {
            return Some(Hit::Hands);
        }
        let back = (camera.eye - joint(rig::HEAD)).dot(head.q * Vec3::Y) > 0.;
        if (back || !test(joint(rig::CHEST), 1.58))
            && rig::HAIR_HIT.clone().any(|i| test(joint(i), 0.55))
        {
            return Some(Hit::Cloth);
        }
        if test(joint(rig::CHEST), 2.) || test(joint(rig::NECK), 1.4) {
            return Some(Hit::Hands);
        }
        if rig::SKIRT_HIT.step_by(2).any(|i| test(joint(i), 0.85))
            || test(joint(rig::PELVIS) - Vec3::Z * 2., 1.83)
        {
            return Some(Hit::Cloth);
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn camera_centers_target() {
        for i in 0..4 {
            let o = Orbit::preset(i);
            let v = o.view(0.8, Vec3::ZERO);
            assert!(v.vp.project_point3(o.center).truncate().length() < 0.0001)
        }
    }
    #[test]
    fn command_and_resolution_helpers() {
        assert_eq!(parse_command("face3"), ("face", 3));
        assert_eq!(parse_command("reset"), ("reset", 0));
        assert_eq!(parse_command("pause"), ("pause", 0));
        assert_eq!(
            clamped_render_size(1920., 1080., 2., 2_100_000., 3072.),
            (1932, 1087)
        );
        assert_eq!(
            clamped_render_size(4000., 500., 1., 2_200_000., 3072.),
            (3072, 384)
        );
    }
}
