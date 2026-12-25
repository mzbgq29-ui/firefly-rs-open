use super::pmx::{Bone, Delta, Model, Vertex};
use anyhow::{ensure, Result};
use glam::*;

#[derive(Clone, Copy, Default)]
pub struct Transform {
    pub q: Quat,
    pub t: Vec3,
}
impl Transform {
    #[inline]
    pub fn point(self, p: Vec3) -> Vec3 {
        self.q * p + self.t
    }
    #[inline]
    pub fn inverse(self) -> Self {
        let q = self.q.conjugate();
        Self {
            q,
            t: -(q * self.t),
        }
    }
    #[inline]
    pub fn is_identity(self) -> bool {
        self.q == Quat::IDENTITY && self.t == Vec3::ZERO
    }
}

#[derive(Clone, Copy)]
pub struct BoneXform {
    pub rot: Mat3A,
    pub t: Vec3A,
}
pub fn build_skin_xforms(skin: &[Transform], world: Transform, out: &mut Vec<BoneXform>) {
    out.clear();
    out.reserve(skin.len());
    if world.is_identity() {
        out.extend(skin.iter().map(|b| BoneXform {
            rot: Mat3A::from_quat(b.q),
            t: Vec3A::from(b.t),
        }));
    } else {
        out.extend(skin.iter().map(|b| BoneXform {
            rot: Mat3A::from_quat(world.q * b.q),
            t: Vec3A::from(world.q * b.t + world.t),
        }));
    }
}

pub fn pack_bone_tex_rows(skin: &[Transform], out: &mut Vec<[f32; 4]>) {
    out.clear();
    out.reserve(skin.len() * 3);
    for b in skin {
        let m = Mat3::from_quat(b.q);
        out.push([m.x_axis.x, m.y_axis.x, m.z_axis.x, b.t.x]);
        out.push([m.x_axis.y, m.y_axis.y, m.z_axis.y, b.t.y]);
        out.push([m.x_axis.z, m.y_axis.z, m.z_axis.z, b.t.z]);
    }
}

#[derive(Clone, Copy)]
struct FkNode {
    index: u32,
    parent: u32,
    append_src: u32,
    append_flags: u8,
    append_ratio: f32,
    p: Vec3,
}

pub struct Pose {
    fk_nodes: Vec<FkNode>,
    core_end: usize,
    pub local: Vec<Transform>,
    effective: Vec<Transform>,
    pub skin: Vec<Transform>,
    pub delta: Vec<Vec3>,
    pub uv: Vec<Vec2>,
    dirty_delta: Vec<u32>,
    dirty_uv: Vec<u32>,
    pub colors: Vec<Vec4>,
}
impl Pose {
    pub fn new(m: &Model) -> Result<Self> {
        Self::new_with_secondary(m, |_, _| false)
    }
    pub fn new_with_secondary(
        m: &Model,
        is_secondary_root: impl Fn(usize, &Bone) -> bool,
    ) -> Result<Self> {
        let n = m.bones.len();
        let mut secondary: Vec<bool> = m
            .bones
            .iter()
            .enumerate()
            .map(|(i, b)| is_secondary_root(i, b))
            .collect();
        let mut changed = true;
        while changed {
            changed = false;
            for (i, b) in m.bones.iter().enumerate() {
                if !secondary[i]
                    && ((b.parent < n && secondary[b.parent])
                        || b.append.is_some_and(|(j, _)| j < n && secondary[j]))
                {
                    secondary[i] = true;
                    changed = true;
                }
            }
        }
        let mut done = vec![false; n];
        let mut fk_nodes = Vec::with_capacity(n);
        let push_node = |fk_nodes: &mut Vec<FkNode>, i: usize, b: &Bone| {
            let (append_src, append_ratio, append_flags) = match b.append {
                Some((j, r)) => (
                    j as u32,
                    r,
                    u8::from(b.flags & 128 != 0)
                        | (u8::from(b.flags & 256 != 0) << 1)
                        | (u8::from(b.flags & 512 != 0) << 2),
                ),
                None => (u32::MAX, 0., 0),
            };
            fk_nodes.push(FkNode {
                index: i as u32,
                parent: if b.parent == usize::MAX {
                    u32::MAX
                } else {
                    b.parent as u32
                },
                append_src,
                append_flags,
                append_ratio,
                p: b.p,
            });
        };
        let core_target = secondary.iter().filter(|&&s| !s).count();
        while fk_nodes.len() < core_target {
            let before = fk_nodes.len();
            for (i, b) in m.bones.iter().enumerate() {
                if !done[i]
                    && !secondary[i]
                    && (b.parent == usize::MAX || done.get(b.parent) == Some(&true))
                    && b.append.is_none_or(|(j, _)| done.get(j) == Some(&true))
                {
                    push_node(&mut fk_nodes, i, b);
                    done[i] = true;
                }
            }
            ensure!(before < fk_nodes.len(), "cyclic or missing parent/append");
        }
        let core_end = fk_nodes.len();
        while fk_nodes.len() < n {
            let before = fk_nodes.len();
            for (i, b) in m.bones.iter().enumerate() {
                if !done[i]
                    && (b.parent == usize::MAX || done.get(b.parent) == Some(&true))
                    && b.append.is_none_or(|(j, _)| done.get(j) == Some(&true))
                {
                    push_node(&mut fk_nodes, i, b);
                    done[i] = true;
                }
            }
            ensure!(before < fk_nodes.len(), "cyclic or missing parent/append");
        }
        Ok(Self {
            fk_nodes,
            core_end,
            local: vec![Transform::default(); n],
            effective: vec![Transform::default(); n],
            skin: vec![Transform::default(); n],
            delta: vec![Vec3::ZERO; m.vertices.len()],
            uv: vec![Vec2::ZERO; m.vertices.len()],
            dirty_delta: Vec::new(),
            dirty_uv: Vec::new(),
            colors: m.materials.iter().map(|x| x.color).collect(),
        })
    }
    #[inline]
    pub fn has_delta_morphs(&self) -> bool {
        !self.dirty_delta.is_empty()
    }
    #[inline]
    pub fn has_uv_morphs(&self) -> bool {
        !self.dirty_uv.is_empty()
    }
    pub fn reset(&mut self, m: &Model) {
        self.local.fill(Transform::default());
        for j in self.dirty_delta.drain(..) {
            self.delta[j as usize] = Vec3::ZERO;
        }
        for j in self.dirty_uv.drain(..) {
            self.uv[j as usize] = Vec2::ZERO;
        }
        for (c, mat) in self.colors.iter_mut().zip(&m.materials) {
            *c = mat.color
        }
    }
    #[inline]
    pub fn joint(&self, m: &Model, i: usize) -> Vec3 {
        self.skin[i].point(m.bones[i].p)
    }
    pub fn fk(&mut self, _m: &Model) {
        self.fk_range(0..self.fk_nodes.len());
    }
    pub fn fk_core(&mut self) {
        self.fk_range(0..self.core_end);
    }
    pub fn fk_secondary(&mut self) {
        self.fk_range(self.core_end..self.fk_nodes.len());
    }
    fn fk_range(&mut self, range: std::ops::Range<usize>) {
        for node in &self.fk_nodes[range] {
            let i = node.index as usize;
            let mut a = self.local[i];
            if node.append_src != u32::MAX {
                let j = node.append_src as usize;
                let src = if node.append_flags & 1 != 0 {
                    self.local[j]
                } else {
                    self.effective[j]
                };
                if node.append_flags & 2 != 0 && src.q != Quat::IDENTITY {
                    a.q *= Quat::IDENTITY.slerp(src.q, node.append_ratio)
                }
                if node.append_flags & 4 != 0 && src.t != Vec3::ZERO {
                    a.t += src.t * node.append_ratio
                }
            }
            self.effective[i] = a;
            let parent = if node.parent != u32::MAX {
                self.skin[node.parent as usize]
            } else {
                Transform::default()
            };
            self.skin[i] = if a.is_identity() {
                parent
            } else {
                let q = (parent.q * a.q).normalize();
                Transform {
                    q,
                    t: parent.point(node.p + a.t) - q * node.p,
                }
            };
        }
    }
    pub fn morph(&mut self, m: &Model, index: usize, w: f32) {
        self.apply(m, index, w, 0)
    }
    fn apply(&mut self, m: &Model, index: usize, w: f32, depth: u8) {
        if w.abs() < 1e-5 || depth >= 16 {
            return;
        }
        let Some(morph) = m.morphs.get(index) else {
            return;
        };
        for d in &morph.deltas {
            match *d {
                Delta::Group(j, f) => self.apply(m, j, w * f, depth + 1),
                Delta::Point(j, p) => {
                    if self.delta[j] == Vec3::ZERO {
                        self.dirty_delta.push(j as u32);
                    }
                    self.delta[j] += w * p;
                }
                Delta::Uv(j, u) if morph.kind == 3 => {
                    if self.uv[j] == Vec2::ZERO {
                        self.dirty_uv.push(j as u32);
                    }
                    self.uv[j] += w * u.truncate().truncate();
                }
                Delta::Bone(j, p, q) => {
                    self.local[j].t += p * w;
                    self.local[j].q *= Quat::IDENTITY.slerp(q, w)
                }
                Delta::Material(j, op, v) => {
                    let d = Vec4::from_slice(&v);
                    for (k, c) in self.colors.iter_mut().enumerate() {
                        if j == usize::MAX || j == k {
                            if op == 0 {
                                *c *= Vec4::ONE.lerp(d, w)
                            } else {
                                *c += d * w
                            }
                        }
                    }
                }
                _ => (),
            }
        }
    }
}
// SDEF pivots preserve the weighted rest center. QDEF uses normalized dual quaternions.
pub fn deform(v: &Vertex, p: Vec3, s: &[Transform]) -> (Vec3, Mat3) {
    let a = s[v.b[0]];
    if v.kind == 0 {
        return (a.point(p), Mat3::from_quat(a.q));
    }
    if let Some([c, r0, r1]) = v.s {
        let b = s[v.b[1]];
        let w = v.w[1];
        let r = r0.lerp(r1, w);
        let q = a.q.slerp(b.q, w);
        return (
            q * (p - c)
                + a.point(c + (r0 - r) * 0.5)
                    .lerp(b.point(c + (r1 - r) * 0.5), w),
            Mat3::from_quat(q),
        );
    }
    if v.kind == 4 {
        let mut real = Vec4::ZERO;
        let mut dual = Vec4::ZERO;
        for (&i, w) in v.b.iter().zip(v.w) {
            let b = s[i];
            let h = if a.q.dot(b.q) < 0. { -w } else { w };
            real += Vec4::from_array(b.q.to_array()) * h;
            dual += Vec4::from_array((Quat::from_vec4(b.t.extend(0.)) * b.q).to_array()) * h;
        }
        let k = real.length().max(1e-8);
        let q = Quat::from_vec4(real / k);
        let t = Quat::from_vec4(dual / k) * q.conjugate();
        return (
            q * p + Vec4::from_array(t.to_array()).truncate(),
            Mat3::from_quat(q),
        );
    }
    let mut rot = Mat3::ZERO;
    let mut t = Vec3::ZERO;
    for (&i, w) in v.b.iter().zip(v.w) {
        if w != 0. {
            rot += Mat3::from_quat(s[i].q) * w;
            t += s[i].t * w
        }
    }
    (rot * p + t, rot)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::pmx::{Bone, Morph};

    #[test]
    fn all_deformers_follow_a_rigid_transform() {
        let t = Transform {
            q: Quat::from_rotation_y(1.2),
            t: vec3(1., 2., 3.),
        };
        let p = vec3(-1., 0.5, 2.);
        for kind in 0..5 {
            let v = Vertex {
                p,
                n: Vec3::Z,
                uv: Vec2::ZERO,
                extra: vec![],
                kind,
                b: [0, 1, 0, 0],
                w: [0.3, 0.7, 0., 0.],
                s: (kind == 3).then_some([Vec3::Y, Vec3::X, Vec3::Z]),
                edge: 1.,
            };
            let (x, r) = deform(&v, p, &[t, t]);
            assert!(x.distance(t.point(p)) < 1e-5);
            assert!((r * v.n).distance(t.q * v.n) < 1e-5)
        }
    }

    #[test]
    fn sparse_reset_and_fk_identity_match_reference() {
        let bone = |parent: usize, p: Vec3, flags: u16, append: Option<(usize, f32)>| Bone {
            name: String::new(),
            p,
            parent,
            layer: 0,
            flags,
            append,
            tail: Err(Vec3::ZERO),
            axis: None,
            basis: None,
            external: None,
            ik: None,
        };
        let m = Model {
            header: Default::default(),
            version: 2.0,
            vertices: (0..4)
                .map(|_| Vertex {
                    p: Vec3::ZERO,
                    n: Vec3::Z,
                    uv: Vec2::ZERO,
                    extra: vec![],
                    kind: 0,
                    b: [0; 4],
                    w: [1., 0., 0., 0.],
                    s: None,
                    edge: 1.,
                })
                .collect(),
            indices: vec![],
            materials: vec![],
            bones: vec![
                bone(usize::MAX, vec3(0., 0., 1.), 0, None),
                bone(0, vec3(0., 1., 1.), 0, None),
                bone(1, vec3(1., 1., 1.), 256 | 512, Some((0, 0.5))),
            ],
            morphs: vec![
                Morph {
                    name: "p".into(),
                    panel: 0,
                    kind: 1,
                    deltas: vec![Delta::Point(2, vec3(1., 2., 3.))],
                },
                Morph {
                    name: "u".into(),
                    panel: 0,
                    kind: 3,
                    deltas: vec![Delta::Uv(1, vec4(0.25, -0.5, 0., 0.))],
                },
            ],
            frames: vec![],
            rigid: vec![],
            joints: vec![],
            soft: vec![],
        };
        let mut pose = Pose::new(&m).unwrap();
        pose.fk(&m);
        for s in &pose.skin {
            assert!(s.is_identity());
        }
        pose.morph(&m, 0, 0.5);
        pose.morph(&m, 1, 1.0);
        assert!(pose.has_delta_morphs() && pose.has_uv_morphs());
        assert_eq!(pose.delta[2], vec3(0.5, 1., 1.5));
        assert_eq!(pose.uv[1], vec2(0.25, -0.5));
        pose.reset(&m);
        assert!(!pose.has_delta_morphs() && !pose.has_uv_morphs());
        assert!(pose.delta.iter().all(|v| *v == Vec3::ZERO));
        assert!(pose.uv.iter().all(|v| *v == Vec2::ZERO));

        pose.local[0] = Transform {
            q: Quat::from_rotation_z(0.6),
            t: vec3(0.2, -0.4, 0.1),
        };
        pose.fk(&m);
        assert!(pose.skin[1].q.angle_between(pose.skin[0].q) < 1e-6);
        assert!(pose.skin[1].t.distance(pose.skin[0].t) < 1e-6);
        let expected_q = (pose.skin[1].q * Quat::from_rotation_z(0.3)).normalize();
        assert!(pose.skin[2].q.angle_between(expected_q) < 1e-5);
    }

    #[test]
    fn bone_tex_rows_match_transform_point() {
        let skin = [
            Transform {
                q: Quat::from_euler(EulerRot::XYZ, 0.3, -0.5, 1.1),
                t: vec3(1.5, -2.25, 0.75),
            },
            Transform {
                q: Quat::from_rotation_y(-0.8),
                t: vec3(-3., 0.2, 4.1),
            },
        ];
        let mut rows = Vec::new();
        pack_bone_tex_rows(&skin, &mut rows);
        assert_eq!(rows.len(), skin.len() * 3);
        let p = vec3(0.4, -1.2, 2.3);
        for (i, tf) in skin.iter().enumerate() {
            let r0 = Vec4::from(rows[i * 3]);
            let r1 = Vec4::from(rows[i * 3 + 1]);
            let r2 = Vec4::from(rows[i * 3 + 2]);
            let p4 = p.extend(1.);
            let out = vec3(r0.dot(p4), r1.dot(p4), r2.dot(p4));
            assert!(out.distance(tf.point(p)) < 1e-5);
        }
    }
}
