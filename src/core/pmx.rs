//! PMX positions are reflected into right-handed Z-up. Axial vectors change sign too.
use anyhow::{bail, ensure, Result};
use glam::*;
use std::ops::Range;

struct Reader<'a> {
    data: &'a [u8],
    h: [u8; 8],
}
impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8]> {
        ensure!(n <= self.data.len(), "PMX truncated");
        let (a, b) = self.data.split_at(n);
        self.data = b;
        Ok(a)
    }
    fn bytes<const N: usize>(&mut self) -> Result<[u8; N]> {
        Ok(self.take(N)?.try_into().unwrap())
    }
    fn u(&mut self) -> Result<u8> {
        Ok(self.take(1)?[0])
    }
    fn int(&mut self) -> Result<i32> {
        Ok(i32::from_le_bytes(self.bytes()?))
    }
    fn count(&mut self) -> Result<usize> {
        let n = self.int()? as usize;
        ensure!(n <= self.data.len(), "bad count {n}");
        Ok(n)
    }
    fn f(&mut self) -> Result<f32> {
        Ok(f32::from_le_bytes(self.bytes()?))
    }
    fn v(&mut self) -> Result<Vec3> {
        let x = self.f()?;
        let z = self.f()?;
        Ok(vec3(x, self.f()?, z))
    }
    fn rgb(&mut self) -> Result<Vec3> {
        Ok(vec3(self.f()?, self.f()?, self.f()?))
    }
    fn rgba(&mut self) -> Result<Vec4> {
        Ok(self.rgb()?.extend(self.f()?))
    }
    fn cap(&self, n: usize, min_elem: usize) -> usize {
        n.min(self.data.len() / min_elem.max(1))
    }
    fn str(&mut self) -> Result<String> {
        let n = self.count()?;
        let b = self.take(n)?;
        Ok(if self.h[0] == 1 {
            std::str::from_utf8(b)?.into()
        } else {
            ensure!(n % 2 == 0);
            char::decode_utf16(b.chunks_exact(2).map(|a| u16::from_le_bytes([a[0], a[1]])))
                .collect::<std::result::Result<String, _>>()?
        })
    }
    fn name(&mut self) -> Result<String> {
        let a = self.str()?;
        let b = self.str()?;
        Ok(if a.is_empty() { b } else { a })
    }
    fn idx(&mut self, k: usize) -> Result<usize> {
        Ok(match self.h[k] {
            1 if k == 2 => self.u()? as usize,
            2 if k == 2 => u16::from_le_bytes(self.bytes()?) as usize,
            1 => self.u()? as i8 as usize,
            2 => i16::from_le_bytes(self.bytes()?) as usize,
            4 => self.int()? as usize,
            _ => bail!("index size"),
        })
    }
    fn floats<const N: usize>(&mut self) -> Result<[f32; N]> {
        let mut a = [0.; N];
        for x in &mut a {
            *x = self.f()?
        }
        Ok(a)
    }
}
#[derive(Debug)]
pub struct Vertex {
    pub p: Vec3,
    pub n: Vec3,
    pub uv: Vec2,
    pub extra: Vec<Vec4>,
    pub kind: u8,
    pub b: [usize; 4],
    pub w: [f32; 4],
    pub s: Option<[Vec3; 3]>,
    pub edge: f32,
}
#[derive(Debug)]
pub struct Material {
    pub name: String,
    pub color: Vec4,
    pub spec: Vec3,
    pub power: f32,
    pub ambient: Vec3,
    pub flags: u8,
    pub edge: Vec4,
    pub width: f32,
    pub tex: String,
    pub sphere: String,
    pub mode: u8,
    pub toon: String,
    pub memo: String,
    pub range: Range<usize>,
}
#[derive(Debug)]
pub struct Bone {
    pub name: String,
    pub p: Vec3,
    pub parent: usize,
    pub layer: i32,
    pub flags: u16,
    pub append: Option<(usize, f32)>,
    pub tail: Result<usize, Vec3>,
    pub axis: Option<Vec3>,
    pub basis: Option<(Vec3, Vec3)>,
    pub external: Option<i32>,
    pub ik: Option<Ik>,
}
#[derive(Debug)]
pub struct Ik {
    pub target: usize,
    pub loops: i32,
    pub angle: f32,
    pub links: Vec<(usize, Option<[f32; 6]>)>,
}
#[derive(Debug)]
pub enum Delta {
    Group(usize, f32),
    Point(usize, Vec3),
    Bone(usize, Vec3, Quat),
    Uv(usize, Vec4),
    Material(usize, u8, [f32; 28]),
    Impulse(usize, u8, Vec3, Vec3),
}
pub struct Morph {
    pub name: String,
    pub panel: u8,
    pub kind: u8,
    pub deltas: Vec<Delta>,
}
#[derive(Debug)]
pub struct Rigid {
    pub name: String,
    pub bone: usize,
    pub group: u8,
    pub mask: u16,
    pub shape: u8,
    pub size: Vec3,
    pub p: Vec3,
    pub angles: Vec3,
    pub params: [f32; 5],
    pub mode: u8,
}
#[derive(Debug)]
pub struct Soft {
    pub name: String,
    pub shape: u8,
    pub mat: usize,
    pub group: u8,
    pub mask: u16,
    pub flags: u8,
    pub link: i32,
    pub cluster: i32,
    pub mass: f32,
    pub margin: f32,
    pub aero: i32,
    pub config: [f32; 18],
    pub iter: [i32; 4],
    pub stiffness: [f32; 3],
    pub anchors: Vec<(usize, usize, u8)>,
    pub pins: Vec<usize>,
}
pub type DisplayFrame = (String, u8, Vec<(u8, usize)>);
pub struct Model {
    pub header: [String; 4],
    pub version: f32,
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
    pub materials: Vec<Material>,
    pub bones: Vec<Bone>,
    pub morphs: Vec<Morph>,
    pub frames: Vec<DisplayFrame>,
    pub rigid: Vec<Rigid>,
    pub joints: Vec<(String, u8, usize, usize, [f32; 24])>,
    pub soft: Vec<Soft>,
}
impl Model {
    pub fn parse(data: &[u8]) -> Result<Self> {
        let mut r = Reader { data, h: [0; 8] };
        ensure!(r.take(4)? == b"PMX ");
        let version = r.f()?;
        ensure!((version == 2.0 || version == 2.1) && r.u()? == 8);
        r.h = r.bytes()?;
        ensure!(r.h[0] <= 1 && r.h[1] <= 4);
        let header = [r.str()?, r.str()?, r.str()?, r.str()?];
        let n_verts = r.count()?;
        let mut vertices = Vec::with_capacity(r.cap(n_verts, 32));
        for _ in 0..n_verts {
            let p = r.v()?;
            let n = r.v()?;
            let uv = vec2(r.f()?, r.f()?);
            let mut extra = vec![];
            for _ in 0..r.h[1] {
                extra.push(r.rgba()?)
            }
            let kind = r.u()?;
            let mut b = [0; 4];
            let mut w = [1., 0., 0., 0.];
            let mut s = None;
            let influences = match kind {
                0 => 1,
                1 | 3 => 2,
                2 | 4 => 4,
                _ => bail!("deform {kind}"),
            };
            for bone in &mut b[..influences] {
                *bone = r.idx(5)?
            }
            if kind == 1 || kind == 3 {
                w[0] = r.f()?;
                w[1] = 1. - w[0]
            } else if kind != 0 {
                w = r.floats()?
            }
            if kind == 3 {
                s = Some([r.v()?, r.v()?, r.v()?])
            }
            vertices.push(Vertex {
                p,
                n,
                uv,
                extra,
                kind,
                b,
                w,
                s,
                edge: r.f()?,
            })
        }
        let n_indices = r.count()?;
        let mut indices = Vec::with_capacity(r.cap(n_indices, r.h[2] as usize));
        for _ in 0..n_indices {
            let i = r.idx(2)?;
            ensure!(i < vertices.len());
            indices.push(i as u32)
        }
        let n_textures = r.count()?;
        let mut textures = Vec::with_capacity(r.cap(n_textures, 4));
        for _ in 0..n_textures {
            textures.push(r.str()?.replace('\\', "/"))
        }
        let texture = |i: usize| textures.get(i).cloned().unwrap_or_default();
        let n_materials = r.count()?;
        let mut materials = Vec::with_capacity(r.cap(n_materials, 64));
        let mut start: usize = 0;
        for _ in 0..n_materials {
            let name = r.name()?;
            let color = r.rgba()?;
            let spec = r.rgb()?;
            let power = r.f()?;
            let ambient = r.rgb()?;
            let flags = r.u()?;
            let edge = r.rgba()?;
            let width = r.f()?;
            let tex = texture(r.idx(3)?);
            let sphere = texture(r.idx(3)?);
            let mode = r.u()?;
            let toon = if r.u()? == 0 {
                texture(r.idx(3)?)
            } else {
                format!("@toon{:02}", r.u()? + 1)
            };
            let memo = r.str()?;
            let end = start
                .checked_add(usize::try_from(r.int()?)?)
                .ok_or_else(|| anyhow::anyhow!("index range overflow"))?;
            ensure!(end <= indices.len() && end % 3 == 0);
            materials.push(Material {
                name,
                color,
                spec,
                power,
                ambient,
                flags,
                edge,
                width,
                tex,
                sphere,
                mode,
                toon,
                memo,
                range: start..end,
            });
            start = end
        }
        ensure!(start == indices.len());
        let n_bones = r.count()?;
        let mut bones = Vec::with_capacity(r.cap(n_bones, 24));
        for _ in 0..n_bones {
            let name = r.name()?;
            let p = r.v()?;
            let parent = r.idx(5)?;
            let layer = r.int()?;
            let flags = u16::from_le_bytes(r.bytes()?);
            let tail = if flags & 1 != 0 {
                Ok(r.idx(5)?)
            } else {
                Err(r.v()?)
            };
            let append = if flags & 768 != 0 {
                Some((r.idx(5)?, r.f()?))
            } else {
                None
            };
            let axis = if flags & 1024 != 0 {
                Some(r.v()?)
            } else {
                None
            };
            let basis = if flags & 2048 != 0 {
                Some((r.v()?, r.v()?))
            } else {
                None
            };
            let external = if flags & 8192 != 0 {
                Some(r.int()?)
            } else {
                None
            };
            let ik = if flags & 32 != 0 {
                let target = r.idx(5)?;
                let loops = r.int()?;
                let angle = r.f()?;
                let n_links = r.count()?;
                let mut links = Vec::with_capacity(r.cap(n_links, 2));
                for _ in 0..n_links {
                    links.push((
                        r.idx(5)?,
                        if r.u()? != 0 { Some(r.floats()?) } else { None },
                    ))
                }
                Some(Ik {
                    target,
                    loops,
                    angle,
                    links,
                })
            } else {
                None
            };
            bones.push(Bone {
                name,
                p,
                parent,
                layer,
                flags,
                append,
                tail,
                axis,
                basis,
                external,
                ik,
            })
        }
        for v in &mut vertices {
            for (i, w) in v.b.iter_mut().zip(v.w) {
                if w == 0. {
                    *i = 0
                }
                ensure!(*i < bones.len(), "weight ref {} {}", *i, w)
            }
        }
        let n_morphs = r.count()?;
        let mut morphs = Vec::with_capacity(r.cap(n_morphs, 12));
        for _ in 0..n_morphs {
            let name = r.name()?;
            let panel = r.u()?;
            let kind = r.u()?;
            let n_deltas = r.count()?;
            let min_delta = match kind {
                0 | 9 => 5,
                1 => 13,
                2 => 29,
                3..=7 => 17,
                8 => 114,
                10 => 26,
                _ => 1,
            };
            let mut deltas = Vec::with_capacity(r.cap(n_deltas, min_delta));
            for _ in 0..n_deltas {
                deltas.push(match kind {
                    0 | 9 => Delta::Group(r.idx(6)?, r.f()?),
                    1 => Delta::Point(r.idx(2)?, r.v()?),
                    2 => Delta::Bone(r.idx(5)?, r.v()?, Quat::from_vec4((-r.v()?).extend(r.f()?))),
                    3..=7 => Delta::Uv(r.idx(2)?, r.rgba()?),
                    8 => Delta::Material(r.idx(4)?, r.u()?, r.floats()?),
                    10 => Delta::Impulse(r.idx(7)?, r.u()?, r.v()?, -r.v()?),
                    _ => bail!("morph {kind}"),
                })
            }
            morphs.push(Morph {
                name,
                panel,
                kind,
                deltas,
            })
        }
        let n_frames = r.count()?;
        let mut frames = Vec::with_capacity(r.cap(n_frames, 12));
        for _ in 0..n_frames {
            let name = r.name()?;
            let special = r.u()?;
            let n_members = r.count()?;
            let mut members = Vec::with_capacity(r.cap(n_members, 2));
            for _ in 0..n_members {
                let k = r.u()?;
                members.push((k, r.idx(if k == 0 { 5 } else { 6 })?))
            }
            frames.push((name, special, members))
        }
        let n_rigid = r.count()?;
        let mut rigid = Vec::with_capacity(r.cap(n_rigid, 64));
        for _ in 0..n_rigid {
            rigid.push(Rigid {
                name: r.name()?,
                bone: r.idx(5)?,
                group: r.u()?,
                mask: u16::from_le_bytes(r.bytes()?),
                shape: r.u()?,
                size: r.rgb()?,
                p: r.v()?,
                angles: r.rgb()?,
                params: r.floats()?,
                mode: r.u()?,
            })
        }
        let n_joints = r.count()?;
        let mut joints = Vec::with_capacity(r.cap(n_joints, 64));
        for _ in 0..n_joints {
            joints.push((r.name()?, r.u()?, r.idx(7)?, r.idx(7)?, r.floats()?))
        }
        let mut soft = vec![];
        if version > 2. {
            let n_soft = r.count()?;
            soft.reserve(r.cap(n_soft, 128));
            for _ in 0..n_soft {
                let mut item = Soft {
                    name: r.name()?,
                    shape: r.u()?,
                    mat: r.idx(4)?,
                    group: r.u()?,
                    mask: u16::from_le_bytes(r.bytes()?),
                    flags: r.u()?,
                    link: r.int()?,
                    cluster: r.int()?,
                    mass: r.f()?,
                    margin: r.f()?,
                    aero: r.int()?,
                    config: r.floats()?,
                    iter: [r.int()?, r.int()?, r.int()?, r.int()?],
                    stiffness: r.floats()?,
                    anchors: vec![],
                    pins: vec![],
                };
                let n_anchors = r.count()?;
                item.anchors.reserve(r.cap(n_anchors, 3));
                for _ in 0..n_anchors {
                    item.anchors.push((r.idx(7)?, r.idx(2)?, r.u()?))
                }
                let n_pins = r.count()?;
                item.pins.reserve(r.cap(n_pins, 1));
                for _ in 0..n_pins {
                    item.pins.push(r.idx(2)?)
                }
                soft.push(item)
            }
        }
        ensure!(r.data.is_empty(), "trailing {} bytes", r.data.len());
        for morph in &morphs {
            for delta in &morph.deltas {
                let valid = match *delta {
                    Delta::Point(i, _) | Delta::Uv(i, _) => i < vertices.len(),
                    Delta::Group(i, _) => i < morphs.len(),
                    Delta::Bone(i, ..) => i < bones.len(),
                    Delta::Material(i, ..) => i == usize::MAX || i < materials.len(),
                    Delta::Impulse(i, ..) => i < rigid.len(),
                };
                ensure!(valid, "invalid morph reference in {}", morph.name);
            }
        }
        Ok(Self {
            header,
            version,
            vertices,
            indices,
            materials,
            bones,
            morphs,
            frames,
            rigid,
            joints,
            soft,
        })
    }
    pub fn dump(&self) {
        use std::io::{BufWriter, Write};
        let mut out = BufWriter::new(std::io::stdout().lock());
        let _ = self.write_dump(&mut out);
        let _ = out.flush();
    }
    fn write_dump(&self, out: &mut impl std::io::Write) -> std::io::Result<()> {
        let mut counts = [0; 5];
        for v in &self.vertices {
            counts[v.kind as usize] += 1
        }
        let bounds = |ids: &[u32]| {
            ids.iter()
                .map(|&i| self.vertices[i as usize].p)
                .fold((Vec3::MAX, Vec3::MIN), |(l, h), p| (l.min(p), h.max(p)))
        };
        let (l, h) = bounds(&self.indices);
        writeln!(out, "PMX {} {:?}\nvertices {} BDEF1/2/4/SDEF/QDEF {:?} triangles {} Z-up (x,z,y) {l:.3}..{h:.3} size {:.3}\nmaterials {} bones {} morphs {} frames {} rigid {} joints {} soft {}",self.version,self.header,self.vertices.len(),counts,self.indices.len()/3,h-l,self.materials.len(),self.bones.len(),self.morphs.len(),self.frames.len(),self.rigid.len(),self.joints.len(),self.soft.len())?;
        for (i, m) in self.materials.iter().enumerate() {
            let (l, h) = bounds(&self.indices[m.range.clone()]);
            writeln!(out, "M{i} {} {} {}×{} {} rgba={} flags={:02X} double={} edge={} {} {} {} {l:.2}..{h:.2}",m.name,m.tex,m.sphere,m.mode,m.toon,m.color,m.flags,m.flags&1!=0,m.flags&16!=0,m.edge,m.width,m.range.len()/3)?;
        }
        for (i, b) in self.bones.iter().enumerate() {
            writeln!(
                out,
                "B{i} {} <- {} {:.3} {:x} {:?} {:?}",
                b.name, b.parent as i32, b.p, b.flags, b.append, b.ik
            )?;
        }
        for (i, m) in self.morphs.iter().enumerate() {
            writeln!(
                out,
                "D{i} {} panel={} type={} n={} {}",
                m.name,
                m.panel,
                m.kind,
                m.deltas.len(),
                if matches!(m.kind, 0 | 8 | 9) {
                    format!("{:?}", m.deltas)
                } else {
                    String::new()
                }
            )?;
        }
        writeln!(
            out,
            "frames {:?}\nrigid {:?}\njoints {:?}\nsoft {:?}",
            self.frames, self.rigid, self.joints, self.soft
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn utf8_pmx21_and_truncated_soft_body() {
        let mut data = b"PMX ".to_vec();
        data.extend(2.1f32.to_le_bytes());
        data.extend([8, 1, 0, 1, 1, 1, 1, 1, 1]);
        let name = "萤";
        data.extend((name.len() as i32).to_le_bytes());
        data.extend(name.as_bytes());
        data.extend([0; 52]);
        assert_eq!(Model::parse(&data).unwrap().header[0], name);
        data.pop();
        assert!(Model::parse(&data).is_err());
    }
}
