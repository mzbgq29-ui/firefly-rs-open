use super::{
    body::{Pose, Transform},
    geom::{Mesh, Packed},
    motion::Motion,
    pmx::Model,
    skirt::Contacts,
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
    pub models: Vec<Model>,
    pub motion: Motion,
    pub lighting: usize,
    meshes: Vec<Mesh>,
    props: Vec<Pose>,
}
impl Scene {
    pub fn load(models: Vec<Model>, mood: usize, prop: usize, gesture: usize) -> Result<Self> {
        let motion = Motion::new(&models[0], mood, prop, gesture)?;
        let meshes = models.iter().map(Mesh::prepare).collect();
        let mut props = Vec::new();
        for model in &models[1..] {
            let mut p = Pose::new(model)?;
            p.morph(model, 0, 0.27);
            p.fk(model);
            props.push(p)
        }
        Ok(Self {
            models,
            motion,
            lighting: 0,
            meshes,
            props,
        })
    }
    pub fn pack(&self, out: &mut Vec<Packed>) {
        out.clear();
        let m = &self.models[0];
        let a = &self.motion;
        let contacts = Contacts::new(m, &a.pose, a.hand, a.forearm);
        self.meshes[0].pack(m, &a.pose, Transform::default(), Some(&contacts), out);
        if a.prop != 0 {
            self.meshes[a.prop].pack(
                &self.models[a.prop],
                &self.props[a.prop - 1],
                a.attachment(m),
                None,
                out,
            )
        }
    }
}
pub const PRESETS: [&str; 4] = ["full", "waist", "face", "back"];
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
            vp: Mat4::perspective_rh_gl(half * 2., aspect, 0.25, 650.) * view,
        }
    }
}
pub struct Live {
    pub scene: Scene,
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
        self.target = Orbit::preset(i);
        self.follow = false
    }
    pub fn cycle_view(&self, phase: f32, aspect: f32) -> View {
        let mut orbit = self.orbit;
        orbit.yaw -= phase * std::f32::consts::TAU;
        orbit.view(aspect, Vec3::ZERO)
    }
    pub fn cycle_tick(&mut self, phase: f32, aspect: f32) {
        let eye = self.cycle_view(phase, aspect).eye;
        self.scene.motion.phase = Some(phase * std::f32::consts::TAU);
        self.scene.motion.tick(&self.scene.models[0], eye);
    }
    pub fn advance(&mut self, dt: f32, aspect: f32) -> View {
        let a = 1. - (-dt * 12.).exp();
        // Keep the sword tip in the full-body framing without changing portrait presets.
        let mut desired = self.target;
        if self.scene.motion.prop == 2 {
            let full = ((desired.span - 14.) / 8.).clamp(0., 1.);
            let cutting = self.scene.motion.goal == 10;
            desired.span += full * if cutting { 15.75 } else { 4.15 };
            desired.center += vec3(if cutting { 0. } else { -1.65 }, 0., 0.74) * full;
        }
        let o = &mut self.orbit;
        if self.scene.motion.t == 0. {
            *o = desired;
        }
        o.center = o.center.lerp(desired.center, a);
        o.span += (desired.span - o.span) * a;
        o.yaw += (self.target.yaw - o.yaw) * a;
        o.pitch += (self.target.pitch - o.pitch) * a;
        let m = &self.scene.models[0];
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
            motion.pose.joint(m, 15) + vec3(0., 0., 0.54) - o.center
        } else {
            Vec3::ZERO
        };
        self.offset = self.offset.lerp(follow, a);
        o.view(aspect, self.offset)
    }
}
impl Live {
    pub fn hit(&self, point: Vec2, size: Vec2) -> Option<super::interaction::Hit> {
        use super::interaction::Hit;
        let camera = self.orbit.view(size.x / size.y, self.offset);
        let model = &self.scene.models[0];
        let pose = &self.scene.motion.pose;
        let test = |world: Vec3, radius: f32| {
            let clip = camera.vp * world.extend(1.);
            if clip.w <= 0. {
                return false;
            }
            let center =
                (clip.truncate().truncate() / clip.w * vec2(0.5, -0.5) + Vec2::splat(0.5)) * size;
            point.distance(center) < radius * size.y / (2. * 0.2_f32.tan() * clip.w)
        };
        let head = pose.skin[15];
        if test(head.point(vec3(0., -0.44, 19.87)), 1.02) {
            return Some(Hit::Crown);
        }
        if test(head.point(vec3(0., -0.71, 18.48)), 1.06) {
            return Some(Hit::Cheek);
        }
        let joint = |i| pose.joint(model, i);
        if [31, 49, 86, 117].iter().any(|&i| test(joint(i), 0.76)) {
            return Some(Hit::Hands);
        }
        let back = (camera.eye - joint(15)).dot(head.q * Vec3::Y) > 0.;
        if (back || !test(joint(12), 1.58)) && (214..264).any(|i| test(joint(i), 0.55)) {
            return Some(Hit::Cloth);
        }
        if test(joint(12), 2.) || test(joint(14), 1.4) {
            return Some(Hit::Hands);
        }
        if (588..750).step_by(2).any(|i| test(joint(i), 0.85))
            || test(joint(13) - Vec3::Z * 2., 1.83)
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
}
