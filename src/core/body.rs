use super::pmx::{Delta, Model, Vertex};
use anyhow::{ensure, Result};
use glam::*;

#[derive(Clone, Copy, Default)]
pub struct Transform {
    pub q: Quat,
    pub t: Vec3,
}
impl Transform {
    pub fn point(self, p: Vec3) -> Vec3 {
        self.q * p + self.t
    }
}

pub struct Pose {
    order: Vec<usize>,
    pub local: Vec<Transform>,
    effective: Vec<Transform>,
    pub skin: Vec<Transform>,
    pub delta: Vec<Vec3>,
    pub uv: Vec<Vec2>,
    pub colors: Vec<Vec4>,
}
impl Pose {
    pub fn new(m: &Model) -> Result<Self> {
        let n = m.bones.len();
        let mut done = vec![false; n];
        let mut order = Vec::with_capacity(n);
        while order.len() < n {
            let before = order.len();
            for (i, b) in m.bones.iter().enumerate() {
                if !done[i]
                    && (b.parent == usize::MAX || done.get(b.parent) == Some(&true))
                    && b.append.is_none_or(|(j, _)| done.get(j) == Some(&true))
                {
                    order.push(i);
                    done[i] = true
                }
            }
            ensure!(before < order.len(), "cyclic or missing parent/append")
        }
        Ok(Self {
            order,
            local: vec![Transform::default(); n],
            effective: vec![Transform::default(); n],
            skin: vec![Transform::default(); n],
            delta: vec![Vec3::ZERO; m.vertices.len()],
            uv: vec![Vec2::ZERO; m.vertices.len()],
            colors: m.materials.iter().map(|x| x.color).collect(),
        })
    }
    pub fn reset(&mut self, m: &Model) {
        self.local.fill(Transform::default());
        self.delta.fill(Vec3::ZERO);
        self.uv.fill(Vec2::ZERO);
        for (c, mat) in self.colors.iter_mut().zip(&m.materials) {
            *c = mat.color
        }
    }
    pub fn joint(&self, m: &Model, i: usize) -> Vec3 {
        self.skin[i].point(m.bones[i].p)
    }
    pub fn fk(&mut self, m: &Model) {
        for &i in &self.order {
            let b = &m.bones[i];
            let mut a = self.local[i];
            if let Some((j, r)) = b.append {
                let src = if b.flags & 128 != 0 {
                    self.local[j]
                } else {
                    self.effective[j]
                };
                if b.flags & 256 != 0 {
                    a.q *= Quat::IDENTITY.slerp(src.q, r)
                }
                if b.flags & 512 != 0 {
                    a.t += src.t * r
                }
            }
            self.effective[i] = a;
            let parent = self.skin.get(b.parent).copied().unwrap_or_default();
            let q = (parent.q * a.q).normalize();
            self.skin[i] = Transform {
                q,
                t: parent.point(b.p + a.t) - q * b.p,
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
                Delta::Point(j, p) => self.delta[j] += w * p,
                Delta::Uv(j, u) if morph.kind == 3 => self.uv[j] += w * u.truncate().truncate(),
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
}
