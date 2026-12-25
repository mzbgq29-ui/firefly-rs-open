use anyhow::{ensure, Result};
use glow::{self as gl, Context, HasContext};

type Loc = Option<gl::UniformLocation>;

unsafe fn compile_program(
    g: &Context,
    vs: &str,
    fs: &str,
    samplers: &[(&str, i32)],
) -> Result<gl::Program> {
    let handle = g.create_program().map_err(anyhow::Error::msg)?;
    let header = if cfg!(target_arch = "wasm32") || g.version().is_embedded {
        "#version 300 es\nprecision highp float;\nprecision highp int;\nprecision highp sampler2D;"
    } else {
        "#version 330 core"
    };
    for (stage, src) in [(gl::VERTEX_SHADER, vs), (gl::FRAGMENT_SHADER, fs)] {
        let shader = g.create_shader(stage).map_err(anyhow::Error::msg)?;
        g.shader_source(shader, &format!("{header}\n{src}"));
        g.compile_shader(shader);
        ensure!(
            g.get_shader_compile_status(shader),
            "GLSL {}\n{src}",
            g.get_shader_info_log(shader)
        );
        g.attach_shader(handle, shader);
        g.delete_shader(shader);
    }
    g.link_program(handle);
    ensure!(
        g.get_program_link_status(handle),
        "link {}",
        g.get_program_info_log(handle)
    );
    for &(block, binding) in &[("Frame", 0u32), ("SkinContacts", 1u32)] {
        if let Some(idx) = g.get_uniform_block_index(handle, block) {
            g.uniform_block_binding(handle, idx, binding);
        }
    }
    if !samplers.is_empty() {
        g.use_program(Some(handle));
        for &(name, slot) in samplers {
            if let Some(loc) = g.get_uniform_location(handle, name) {
                g.uniform_1_i32(Some(&loc), slot);
            }
        }
    }
    Ok(handle)
}

#[inline]
pub unsafe fn bind_tex(g: &Context, slot: u32, t: gl::Texture) {
    g.active_texture(gl::TEXTURE0 + slot);
    g.bind_texture(gl::TEXTURE_2D, Some(t));
}

#[inline]
pub unsafe fn unbind_tex(g: &Context, slot: u32) {
    g.active_texture(gl::TEXTURE0 + slot);
    g.bind_texture(gl::TEXTURE_2D, None);
}

#[inline]
pub unsafe fn set_mat(g: &Context, loc: LocRef<'_>, v: glam::Mat4) {
    g.uniform_matrix_4_f32_slice(loc, false, &v.to_cols_array());
}

#[inline]
pub unsafe fn set_v4(g: &Context, loc: LocRef<'_>, v: glam::Vec4) {
    g.uniform_4_f32(loc, v.x, v.y, v.z, v.w);
}

#[inline]
pub unsafe fn set_f32(g: &Context, loc: LocRef<'_>, v: f32) {
    g.uniform_1_f32(loc, v);
}

#[inline]
pub unsafe fn set_i32(g: &Context, loc: LocRef<'_>, v: i32) {
    g.uniform_1_i32(loc, v);
}

type LocRef<'a> = Option<&'a gl::UniformLocation>;

pub struct DepthProgram {
    pub handle: gl::Program,
    pub vp: Loc,
}

pub struct OutlineProgram {
    pub handle: gl::Program,
    pub width: Loc,
    pub ink: Loc,
    pub tint: Loc,
    pub kind: Loc,
}

pub struct BrowProgram {
    pub handle: gl::Program,
    pub tint: Loc,
}

pub struct FaceProgram {
    pub handle: gl::Program,
    pub tint: Loc,
    pub kind: Loc,
}

pub struct HairProgram {
    pub handle: gl::Program,
    pub tint: Loc,
}

pub struct ClothProgram {
    pub handle: gl::Program,
    pub tint: Loc,
    pub kind: Loc,
    pub mode: Loc,
}

pub struct BloomProgram {
    pub handle: gl::Program,
    pub extract_light: Loc,
}

pub struct PostProgram {
    pub handle: gl::Program,
    pub hdr: Loc,
    pub radius: Loc,
}

pub struct Programs {
    pub depth: DepthProgram,
    pub outline: OutlineProgram,
    pub brow: BrowProgram,
    pub face: FaceProgram,
    pub hair: HairProgram,
    pub cloth: ClothProgram,
    pub stage: gl::Program,
    pub motes: gl::Program,
    pub bloom: BloomProgram,
    pub post: PostProgram,
}

impl Programs {
    pub unsafe fn new(g: &Context) -> Result<Self> {
        let loc = |p: gl::Program, name: &str| g.get_uniform_location(p, name);
        let frame = include_str!("shaders/frame.glsl");
        let skin = include_str!("shaders/skin.glsl");
        let mesh = include_str!("shaders/mesh.vert");
        let screen = include_str!("shaders/screen.vert");
        let shadow = include_str!("shaders/shadow.glsl");
        let common = include_str!("shaders/npr_common.glsl");

        let mesh_vs = format!("{frame}{skin}{mesh}");
        let outline_vs = format!("#define OUTLINE\n{frame}{skin}{mesh}");

        let depth_h = compile_program(
            g,
            &format!("{skin}{}", include_str!("shaders/depth.vert")),
            "void main(){}",
            &[("boneTex", 7)],
        )?;
        let outline_h = compile_program(
            g,
            &outline_vs,
            &format!("{frame}{common}{}", include_str!("shaders/outline.frag")),
            &[("baseMap", 0), ("boneTex", 7)],
        )?;
        let brow_h = compile_program(
            g,
            &mesh_vs,
            &format!("{frame}{common}{}", include_str!("shaders/brow.frag")),
            &[("baseMap", 0), ("boneTex", 7)],
        )?;
        let face_h = compile_program(
            g,
            &mesh_vs,
            &format!("{frame}{common}{}", include_str!("shaders/face.frag")),
            &[
                ("baseMap", 0),
                ("hairMap", 4),
                ("lockMap", 5),
                ("boneTex", 7),
            ],
        )?;
        let hair_h = compile_program(
            g,
            &mesh_vs,
            &format!(
                "{frame}{shadow}{common}{}",
                include_str!("shaders/hair.frag")
            ),
            &[
                ("baseMap", 0),
                ("depthMap", 3),
                ("lockMap", 5),
                ("surfaceDepth", 6),
                ("boneTex", 7),
            ],
        )?;
        let cloth_h = compile_program(
            g,
            &mesh_vs,
            &format!(
                "{frame}{shadow}{common}{}",
                include_str!("shaders/cloth.frag")
            ),
            &[
                ("baseMap", 0),
                ("capMap", 1),
                ("toonMap", 2),
                ("depthMap", 3),
                ("surfaceDepth", 6),
                ("boneTex", 7),
            ],
        )?;
        let stage_h = compile_program(
            g,
            screen,
            &format!("{frame}{shadow}{}", include_str!("shaders/stage.frag")),
            &[("depthMap", 3)],
        )?;
        let motes_h = compile_program(
            g,
            &format!("{frame}{}", include_str!("shaders/motes.vert")),
            include_str!("shaders/motes.frag"),
            &[],
        )?;
        let bloom_h = compile_program(
            g,
            screen,
            include_str!("shaders/bloom.frag"),
            &[("sourceMap", 0)],
        )?;
        let post_h = compile_program(
            g,
            screen,
            include_str!("shaders/post.frag"),
            &[
                ("scene", 0),
                ("glowA", 1),
                ("glowB", 2),
                ("glowC", 3),
                ("glowD", 4),
                ("glowE", 5),
            ],
        )?;

        Ok(Self {
            depth: DepthProgram {
                handle: depth_h,
                vp: loc(depth_h, "vp"),
            },
            outline: OutlineProgram {
                handle: outline_h,
                width: loc(outline_h, "width"),
                ink: loc(outline_h, "ink"),
                tint: loc(outline_h, "tint"),
                kind: loc(outline_h, "kind"),
            },
            brow: BrowProgram {
                handle: brow_h,
                tint: loc(brow_h, "tint"),
            },
            face: FaceProgram {
                handle: face_h,
                tint: loc(face_h, "tint"),
                kind: loc(face_h, "kind"),
            },
            hair: HairProgram {
                handle: hair_h,
                tint: loc(hair_h, "tint"),
            },
            cloth: ClothProgram {
                handle: cloth_h,
                tint: loc(cloth_h, "tint"),
                kind: loc(cloth_h, "kind"),
                mode: loc(cloth_h, "mode"),
            },
            stage: stage_h,
            motes: motes_h,
            bloom: BloomProgram {
                handle: bloom_h,
                extract_light: loc(bloom_h, "extractLight"),
            },
            post: PostProgram {
                handle: post_h,
                hdr: loc(post_h, "hdr"),
                radius: loc(post_h, "radius"),
            },
        })
    }

    pub unsafe fn delete(self, g: &Context) {
        for h in [
            self.depth.handle,
            self.outline.handle,
            self.brow.handle,
            self.face.handle,
            self.hair.handle,
            self.cloth.handle,
            self.stage,
            self.motes,
            self.bloom.handle,
            self.post.handle,
        ] {
            g.delete_program(h);
        }
    }
}
