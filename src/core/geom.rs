use super::{
    body::{deform, Pose, Transform},
    pmx::Model,
    skirt::Contacts,
};
use glam::*;
use std::collections::HashMap;

#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
#[repr(C)]
pub struct Packed {
    pub p: Vec3,
    n: Vec3,
    uv: Vec2,
    sdir: Vec3,
    tangent: Vec3,
    edge: f32,
}
struct Rest {
    normal: Vec3,
    tangent: Vec3,
    sdir: Vec3,
    skirt: bool,
    streamer: bool,
}
pub struct Mesh {
    rest: Vec<Rest>,
}
impl Mesh {
    pub fn prepare(m: &Model) -> Self {
        let key = |p: Vec3| (p * 10000.).round().as_ivec3();
        let mut welded = HashMap::<IVec3, Vec3>::new();
        let mut tangent = vec![Vec3::ZERO; m.vertices.len()];
        let mut face = vec![false; tangent.len()];
        let mut skirt = face.clone();
        let mut streamer = face.clone();
        for mat in &m.materials {
            for tri in m.indices[mat.range.clone()].chunks_exact(3) {
                let at = |j: usize| &m.vertices[tri[j] as usize];
                let a = at(0);
                let b = at(1);
                let c = at(2);
                let ab = b.p - a.p;
                let ac = c.p - a.p;
                let s = b.uv - a.uv;
                let t = c.uv - a.uv;
                let bitan = (ac * s.x - ab * t.x) * s.perp_dot(t).signum();
                let n = ac.cross(ab).normalize_or_zero();
                for &id in tri {
                    let i = id as usize;
                    let v = &m.vertices[i];
                    if mat.flags & 16 != 0 {
                        *welded.entry(key(v.p)).or_default() += n
                    }
                    tangent[i] += bitan.normalize_or_zero();
                    face[i] |= mat.name == "脸";
                    skirt[i] |= mat.name.starts_with("裙");
                    streamer[i] |= mat.name == "肩带";
                }
            }
        }
        let rest = m
            .vertices
            .iter()
            .enumerate()
            .map(|(i, v)| {
                let mut normal = v.n;
                if face[i] {
                    let round =
                        ((v.p - vec3(0., 0.15, 18.72)) * vec3(0.84, 1., 0.61)).normalize_or_zero();
                    normal = v.n.lerp(round, 0.94).normalize_or_zero();
                }
                let sdir = welded
                    .get(&key(v.p))
                    .and_then(|n| n.try_normalize())
                    .unwrap_or(v.n);
                Rest {
                    normal,
                    tangent: tangent[i].try_normalize().unwrap_or(Vec3::Z),
                    sdir,
                    skirt: skirt[i],
                    streamer: streamer[i],
                }
            })
            .collect();
        Self { rest }
    }
    pub fn pack(
        &self,
        m: &Model,
        pose: &Pose,
        world: Transform,
        contacts: Option<&Contacts>,
        out: &mut Vec<Packed>,
    ) {
        let rotation = Mat3::from_quat(world.q);
        for (i, (v, r)) in m.vertices.iter().zip(&self.rest).enumerate() {
            let (p, basis) = deform(v, v.p + pose.delta[i], &pose.skin);
            let b = rotation * basis;
            let n = b * r.normal;
            let mut p = world.point(p);
            if r.skirt {
                if let Some(c) = contacts {
                    p = c.push(p, n)
                }
            }
            if r.streamer {
                if let Some(c) = contacts {
                    p = c.drape(p, n, v.p.x);
                }
            }
            out.push(Packed {
                p,
                n,
                uv: v.uv + pose.uv[i],
                sdir: b * r.sdir,
                tangent: b * r.tangent,
                edge: v.edge,
            })
        }
    }
}
