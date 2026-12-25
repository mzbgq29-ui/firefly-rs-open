use anyhow::{ensure, Result};
use glam::*;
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
pub unsafe fn set_mat(g: &Context, loc: LocRef<'_>, v: Mat4) {
    g.uniform_matrix_4_f32_slice(loc, false, &v.to_cols_array());
}

#[inline]
pub unsafe fn set_v3(g: &Context, loc: LocRef<'_>, v: Vec3) {
    g.uniform_3_f32(loc, v.x, v.y, v.z);
}

#[inline]
pub unsafe fn set_v4(g: &Context, loc: LocRef<'_>, v: Vec4) {
    g.uniform_4_f32(loc, v.x, v.y, v.z, v.w);
}

#[inline]
pub unsafe fn set_res(g: &Context, loc: LocRef<'_>, (w, h): (i32, i32)) {
    g.uniform_2_f32(loc, w as f32, h as f32);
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

pub struct NprProgram {
    pub handle: gl::Program,
    pub light_vp: Loc,
    pub light: Loc,
    pub environment: Loc,
    pub eye: Loc,
    pub taps: Loc,
    pub view: Loc,
    pub vp: Loc,
    pub resolution: Loc,
    pub inv_head: Loc,
    pub hair_vp: Loc,
    pub focal: Loc,
    pub horizon_y: Loc,
    pub overlay: Loc,
    pub width: Loc,
    pub ink: Loc,
    pub tint: Loc,
    pub kind: Loc,
    pub mode: Loc,
}

pub struct StageProgram {
    pub handle: gl::Program,
    pub light_vp: Loc,
    pub light: Loc,
    pub environment: Loc,
    pub eye: Loc,
    pub taps: Loc,
    pub inverse_vp: Loc,
    pub resolution: Loc,
    pub side_axis: Loc,
    pub phase: Loc,
    pub horizon: Loc,
}

pub struct MotesProgram {
    pub handle: gl::Program,
    pub vp: Loc,
    pub resolution: Loc,
    pub environment: Loc,
    pub time: Loc,
    pub wind: Loc,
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
    pub npr: NprProgram,
    pub stage: StageProgram,
    pub motes: MotesProgram,
    pub bloom: BloomProgram,
    pub post: PostProgram,
}

impl Programs {
    pub unsafe fn new(g: &Context) -> Result<Self> {
        let loc = |p: gl::Program, name: &str| g.get_uniform_location(p, name);
        let mesh = include_str!("shaders/mesh.vert");
        let screen = include_str!("shaders/screen.vert");
        let shadow = include_str!("shaders/shadow.glsl");

        let depth_h = compile_program(g, include_str!("shaders/depth.vert"), "void main(){}", &[])?;
        let npr_h = compile_program(
            g,
            mesh,
            &format!("{shadow}{}", include_str!("shaders/npr.frag")),
            &[
                ("baseMap", 0),
                ("capMap", 1),
                ("toonMap", 2),
                ("depthMap", 3),
                ("hairMap", 4),
                ("lockMap", 5),
                ("surfaceDepth", 6),
            ],
        )?;
        let stage_h = compile_program(
            g,
            screen,
            &format!("{shadow}{}", include_str!("shaders/stage.frag")),
            &[("depthMap", 3)],
        )?;
        let motes_h = compile_program(
            g,
            include_str!("shaders/motes.vert"),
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
            npr: NprProgram {
                handle: npr_h,
                light_vp: loc(npr_h, "lightVP"),
                light: loc(npr_h, "light"),
                environment: loc(npr_h, "environment"),
                eye: loc(npr_h, "eye"),
                taps: loc(npr_h, "taps"),
                view: loc(npr_h, "view"),
                vp: loc(npr_h, "vp"),
                resolution: loc(npr_h, "resolution"),
                inv_head: loc(npr_h, "invHead"),
                hair_vp: loc(npr_h, "hairVP"),
                focal: loc(npr_h, "focal"),
                horizon_y: loc(npr_h, "horizonY"),
                overlay: loc(npr_h, "overlay"),
                width: loc(npr_h, "width"),
                ink: loc(npr_h, "ink"),
                tint: loc(npr_h, "tint"),
                kind: loc(npr_h, "kind"),
                mode: loc(npr_h, "mode"),
            },
            stage: StageProgram {
                handle: stage_h,
                light_vp: loc(stage_h, "lightVP"),
                light: loc(stage_h, "light"),
                environment: loc(stage_h, "environment"),
                eye: loc(stage_h, "eye"),
                taps: loc(stage_h, "taps"),
                inverse_vp: loc(stage_h, "inverseVP"),
                resolution: loc(stage_h, "resolution"),
                side_axis: loc(stage_h, "sideAxis"),
                phase: loc(stage_h, "phase"),
                horizon: loc(stage_h, "horizon"),
            },
            motes: MotesProgram {
                handle: motes_h,
                vp: loc(motes_h, "vp"),
                resolution: loc(motes_h, "resolution"),
                environment: loc(motes_h, "environment"),
                time: loc(motes_h, "time"),
                wind: loc(motes_h, "wind"),
            },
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
            self.npr.handle,
            self.stage.handle,
            self.motes.handle,
            self.bloom.handle,
            self.post.handle,
        ] {
            g.delete_program(h);
        }
    }
}
