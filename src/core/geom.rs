use super::{
    body::{build_skin_xforms, deform, BoneXform, Pose, Transform},
    pmx::{Delta, Model},
    skirt::Contacts,
};
use glam::*;
use std::collections::HashMap;

const KIND_MASK: u8 = 0x07;
const FLAG_SKIRT: u8 = 1 << 4;
const FLAG_STREAMER: u8 = 1 << 5;

#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
#[repr(C)]
pub struct Packed {
    pub p: Vec3,       // offset 0,  12 B
    uv: Vec2,          // offset 12, 8 B
    edge: f32,         // offset 20, 4 B
    n: [i16; 4],       // offset 24, 8 B (GL_SHORT normalized, 3 used)
    sdir: [i16; 4],    // offset 32, 8 B
    tangent: [i16; 4], // offset 40, 8 B
}

#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
#[repr(C)]
pub struct GpuVertex {
    pub p: Vec3,           // offset 0,  12 B
    pub uv: Vec2,          // offset 12, 8 B
    pub scale_flags: Vec2, // offset 20, 8 B (x = edge, y = skirt/streamer flags)
    pub n: [i16; 4],       // offset 28, 8 B (GL_SHORT normalized, 3 used)
    pub sdir: [i16; 4],    // offset 36, 8 B
    pub tangent: [i16; 4], // offset 44, 8 B
    pub joints: [u16; 4],  // offset 52, 8 B (GL_UNSIGNED_SHORT integer)
    pub weights: [f32; 4], // offset 60, 16 B
}

#[inline]
fn pack_snorm3(v: Vec3) -> [i16; 4] {
    let s = v.clamp(Vec3::NEG_ONE, Vec3::ONE) * 32767.0;
    [
        s.x.round() as i16,
        s.y.round() as i16,
        s.z.round() as i16,
        0,
    ]
}

struct SkinVertex {
    p: Vec3A,
    normal: Vec3A,
    sdir: Vec3A,
    tangent: Vec3A,
    uv: Vec2,
    edge: f32,
    b: [u16; 4],
    w: [f32; 4],
    flags: u8,
}

struct BoneBound {
    bone: u16,
    center: Vec3,
    half: Vec3,
}

pub struct Mesh {
    verts: Vec<SkinVertex>,
    morph_range: Option<std::ops::Range<usize>>,
    bound_boxes: Vec<BoneBound>,
}

impl Mesh {
    pub fn prepare(m: &Model) -> Self {
        assert!(
            m.bones.len() <= u16::MAX as usize,
            "bone count exceeds u16 index capacity"
        );
        let key = |p: Vec3| (p * 10000.).round().as_ivec3();
        let mut welded = HashMap::<IVec3, Vec3>::with_capacity(m.vertices.len());
        let mut tangent = vec![Vec3::ZERO; m.vertices.len()];
        let mut flags = vec![0u8; m.vertices.len()];
        let mut face = vec![false; m.vertices.len()];
        for mat in &m.materials {
            let mat_flag = if mat.name.starts_with("裙") {
                FLAG_SKIRT
            } else if mat.name == "肩带" {
                FLAG_STREAMER
            } else {
                0
            };
            let is_face = mat.name == "脸";
            let weld_edge = mat.flags & 16 != 0;
            for tri in m.indices[mat.range.clone()].chunks_exact(3) {
                let a = &m.vertices[tri[0] as usize];
                let b = &m.vertices[tri[1] as usize];
                let c = &m.vertices[tri[2] as usize];
                let ab = b.p - a.p;
                let ac = c.p - a.p;
                let s = b.uv - a.uv;
                let t = c.uv - a.uv;
                let bitan = ((ac * s.x - ab * t.x) * s.perp_dot(t).signum()).normalize_or_zero();
                let n = if weld_edge {
                    ac.cross(ab).normalize_or_zero()
                } else {
                    Vec3::ZERO
                };
                for &id in tri {
                    let i = id as usize;
                    if weld_edge {
                        *welded.entry(key(m.vertices[i].p)).or_default() += n;
                    }
                    tangent[i] += bitan;
                    face[i] |= is_face;
                    flags[i] |= mat_flag;
                }
            }
        }
        let verts: Vec<SkinVertex> = m
            .vertices
            .iter()
            .enumerate()
            .map(|(i, v)| {
                let normal = if face[i] {
                    let round =
                        ((v.p - vec3(0., 0.15, 18.72)) * vec3(0.84, 1., 0.61)).normalize_or_zero();
                    v.n.lerp(round, 0.94).normalize_or_zero()
                } else {
                    v.n.normalize_or_zero()
                };
                let sdir = welded
                    .get(&key(v.p))
                    .and_then(|n| n.try_normalize())
                    .unwrap_or_else(|| v.n.normalize_or_zero());
                SkinVertex {
                    p: Vec3A::from(v.p),
                    normal: Vec3A::from(normal),
                    sdir: Vec3A::from(sdir),
                    tangent: Vec3A::from(tangent[i].try_normalize().unwrap_or(Vec3::Z)),
                    uv: v.uv,
                    edge: v.edge,
                    b: v.b.map(|idx| idx as u16),
                    w: v.w,
                    flags: (v.kind & KIND_MASK) | flags[i],
                }
            })
            .collect();
        let mut min_morph = usize::MAX;
        let mut max_morph = 0usize;
        for morph in &m.morphs {
            for delta in &morph.deltas {
                if let Delta::Point(j, _) = *delta {
                    min_morph = min_morph.min(j);
                    max_morph = max_morph.max(j);
                }
            }
        }
        let morph_range =
            (min_morph <= max_morph && max_morph < verts.len()).then_some(min_morph..max_morph + 1);
        let mut bone_lo = vec![Vec3::MAX; m.bones.len()];
        let mut bone_hi = vec![Vec3::MIN; m.bones.len()];
        for sv in &verts {
            let p = Vec3::from(sv.p);
            for k in 0..4 {
                if sv.w[k] > 0. {
                    let b = sv.b[k] as usize;
                    bone_lo[b] = bone_lo[b].min(p);
                    bone_hi[b] = bone_hi[b].max(p);
                }
            }
        }
        let bound_boxes = bone_lo
            .into_iter()
            .zip(bone_hi)
            .enumerate()
            .filter_map(|(b, (lo, hi))| {
                (lo.x <= hi.x).then_some(BoneBound {
                    bone: b as u16,
                    center: (lo + hi) * 0.5,
                    half: (hi - lo) * 0.5,
                })
            })
            .collect();
        Self {
            verts,
            morph_range,
            bound_boxes,
        }
    }

    pub fn gpu_vertices(&self) -> Vec<GpuVertex> {
        self.verts
            .iter()
            .map(|sv| GpuVertex {
                p: Vec3::from(sv.p),
                uv: sv.uv,
                scale_flags: vec2(sv.edge, f32::from(sv.flags & (FLAG_SKIRT | FLAG_STREAMER))),
                n: pack_snorm3(Vec3::from(sv.normal)),
                sdir: pack_snorm3(Vec3::from(sv.sdir)),
                tangent: pack_snorm3(Vec3::from(sv.tangent)),
                joints: sv.b,
                weights: sv.w,
            })
            .collect()
    }

    pub fn morph_range(&self) -> Option<std::ops::Range<usize>> {
        self.morph_range.clone()
    }

    pub fn skin_bounds(&self, pose: &Pose, sun_view: Mat4) -> (Vec3, Vec3) {
        let mut lo = Vec3::MAX;
        let mut hi = Vec3::MIN;
        let sun_rot = Mat3::from_mat4(sun_view);
        for bb in &self.bound_boxes {
            let tf = pose.skin[bb.bone as usize];
            let m = sun_rot * Mat3::from_quat(tf.q);
            let t = sun_view.transform_point3(tf.t);
            let c = m * bb.center + t;
            let e = m.x_axis.abs() * bb.half.x
                + m.y_axis.abs() * bb.half.y
                + m.z_axis.abs() * bb.half.z;
            lo = lo.min(c - e);
            hi = hi.max(c + e);
        }
        (lo, hi)
    }

    pub fn pack(
        &self,
        m: &Model,
        pose: &Pose,
        world: Transform,
        contacts: Option<&Contacts>,
        out: &mut Vec<Packed>,
    ) {
        let mut xforms = Vec::with_capacity(pose.skin.len());
        self.pack_with_scratch(m, pose, world, contacts, &mut xforms, out);
    }

    pub fn pack_with_scratch(
        &self,
        m: &Model,
        pose: &Pose,
        world: Transform,
        contacts: Option<&Contacts>,
        xforms: &mut Vec<BoneXform>,
        out: &mut Vec<Packed>,
    ) {
        build_skin_xforms(&pose.skin, world, xforms);
        let world_rot = Mat3A::from_quat(world.q);
        let has_delta = pose.has_delta_morphs();
        let has_uv = pose.has_uv_morphs();
        out.reserve(self.verts.len());
        for (i, sv) in self.verts.iter().enumerate() {
            let p0 = if has_delta {
                sv.p + Vec3A::from(pose.delta[i])
            } else {
                sv.p
            };
            let (p_ws, n_ws, sdir_ws, tangent_ws) = match sv.flags & KIND_MASK {
                0 => {
                    let xf = &xforms[sv.b[0] as usize];
                    (
                        xf.rot * p0 + xf.t,
                        xf.rot * sv.normal,
                        xf.rot * sv.sdir,
                        xf.rot * sv.tangent,
                    )
                }
                1 => {
                    let x0 = &xforms[sv.b[0] as usize];
                    let x1 = &xforms[sv.b[1] as usize];
                    let w0 = sv.w[0];
                    let w1 = sv.w[1];
                    let rot = x0.rot * w0 + x1.rot * w1;
                    let t = x0.t * w0 + x1.t * w1;
                    (
                        rot * p0 + t,
                        rot * sv.normal,
                        rot * sv.sdir,
                        rot * sv.tangent,
                    )
                }
                2 => {
                    let mut rot = Mat3A::ZERO;
                    let mut t = Vec3A::ZERO;
                    for k in 0..4 {
                        let w = sv.w[k];
                        if w != 0. {
                            let xf = &xforms[sv.b[k] as usize];
                            rot += xf.rot * w;
                            t += xf.t * w;
                        }
                    }
                    (
                        rot * p0 + t,
                        rot * sv.normal,
                        rot * sv.sdir,
                        rot * sv.tangent,
                    )
                }
                _ => {
                    let (p_raw, basis) = deform(&m.vertices[i], Vec3::from(p0), &pose.skin);
                    let b = world_rot * Mat3A::from(basis);
                    (
                        Vec3A::from(world.point(p_raw)),
                        b * sv.normal,
                        b * sv.sdir,
                        b * sv.tangent,
                    )
                }
            };
            let mut p = Vec3::from(p_ws);
            let n = Vec3::from(n_ws);
            if let Some(c) = contacts {
                if sv.flags & FLAG_SKIRT != 0 {
                    p = c.push(p, n);
                }
                if sv.flags & FLAG_STREAMER != 0 {
                    p = c.drape(p, n, sv.p.x);
                }
            }
            out.push(Packed {
                p,
                uv: if has_uv { sv.uv + pose.uv[i] } else { sv.uv },
                edge: sv.edge,
                n: pack_snorm3(n),
                sdir: pack_snorm3(Vec3::from(sdir_ws)),
                tangent: pack_snorm3(Vec3::from(tangent_ws)),
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::pmx::{Bone, Material, Vertex};

    #[test]
    fn packed_layout_and_skinning_match_deform() {
        assert_eq!(std::mem::size_of::<Packed>(), 48);
        assert_eq!(std::mem::align_of::<Packed>(), 4);
        assert_eq!(std::mem::size_of::<GpuVertex>(), 76);
        assert_eq!(std::mem::align_of::<GpuVertex>(), 4);
        assert_eq!(pack_snorm3(vec3(2., -2., 0.5)), [32767, -32767, 16384, 0]);

        let make_vert = |kind: u8| Vertex {
            p: vec3(0.4, -0.3, 1.2),
            n: vec3(0.2, -0.6, 0.7745967).normalize(),
            uv: vec2(0.25, 0.75),
            extra: vec![],
            kind,
            b: [0, 1, 2, 3],
            w: match kind {
                0 => [1., 0., 0., 0.],
                1 | 3 => [0.35, 0.65, 0., 0.],
                _ => [0.4, 0.3, 0.2, 0.1],
            },
            s: (kind == 3).then_some([vec3(0., 0.2, 1.), vec3(0.1, 0., 0.), vec3(-0.1, 0., 0.)]),
            edge: 1.,
        };
        let bone = |parent: usize, p: Vec3| Bone {
            name: String::new(),
            p,
            parent,
            layer: 0,
            flags: 0,
            append: None,
            tail: Err(Vec3::ZERO),
            axis: None,
            basis: None,
            external: None,
            ik: None,
        };
        let model = Model {
            header: Default::default(),
            version: 2.0,
            vertices: (0..5).map(make_vert).collect(),
            indices: vec![0, 1, 2, 2, 3, 4],
            materials: vec![Material {
                name: "test".into(),
                color: Vec4::ONE,
                spec: Vec3::ZERO,
                power: 0.,
                ambient: Vec3::ZERO,
                flags: 16,
                edge: Vec4::ONE,
                width: 1.,
                tex: String::new(),
                sphere: String::new(),
                mode: 0,
                toon: String::new(),
                memo: String::new(),
                range: 0..6,
            }],
            bones: vec![
                bone(usize::MAX, Vec3::ZERO),
                bone(0, Vec3::Y),
                bone(1, Vec3::Z),
                bone(2, Vec3::X),
            ],
            morphs: vec![],
            frames: vec![],
            rigid: vec![],
            joints: vec![],
            soft: vec![],
        };
        let mut pose = Pose::new(&model).unwrap();
        pose.local[0].q = Quat::from_rotation_y(0.4);
        pose.local[1].q = Quat::from_rotation_x(-0.3);
        pose.local[2].q = Quat::from_rotation_z(0.5);
        pose.local[3].t = vec3(0.2, -0.1, 0.3);
        pose.fk(&model);
        let world = Transform {
            q: Quat::from_rotation_z(0.25),
            t: vec3(-1., 2., 0.5),
        };
        let mesh = Mesh::prepare(&model);
        let mut packed = Vec::new();
        mesh.pack(&model, &pose, world, None, &mut packed);
        let world_rot = Mat3::from_quat(world.q);
        for (i, (v, pk)) in model.vertices.iter().zip(&packed).enumerate() {
            let (p_ref, basis) = deform(v, v.p, &pose.skin);
            let p_ref = world.point(p_ref);
            let n_ref = world_rot * (basis * v.n.normalize_or_zero());
            assert!(pk.p.distance(p_ref) < 1e-4, "kind {i} pos");
            let n_pk = vec3(pk.n[0] as f32, pk.n[1] as f32, pk.n[2] as f32) / 32767.;
            assert!(n_pk.distance(n_ref) < 2e-4, "kind {i} n: {n_pk} vs {n_ref}");
        }
    }
}
