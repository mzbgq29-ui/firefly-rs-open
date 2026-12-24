use anyhow::{ensure, Result};
use glam::*;
use glow::{self as gl, Context, HasContext};
use std::collections::HashMap;
pub struct Program {
    handle: gl::Program,
    loc: HashMap<String, gl::UniformLocation>,
}
pub struct Programs {
    pub depth: Program,
    pub npr: Program,
    pub stage: Program,
    pub motes: Program,
    pub post: Program,
    pub bloom: Program,
}
impl Programs {
    pub unsafe fn new(g: &Context) -> Result<Self> {
        let mesh = include_str!("shaders/mesh.vert");
        let screen = include_str!("shaders/screen.vert");
        let shadow = include_str!("shaders/shadow.glsl");
        Ok(Self {
            depth: Program::new(g, mesh, "void main(){}")?,
            npr: Program::new(
                g,
                mesh,
                &format!("{shadow}{}", include_str!("shaders/npr.frag")),
            )?,
            stage: Program::new(
                g,
                screen,
                &format!("{shadow}{}", include_str!("shaders/stage.frag")),
            )?,
            motes: Program::new(
                g,
                include_str!("shaders/motes.vert"),
                include_str!("shaders/motes.frag"),
            )?,
            bloom: Program::new(g, screen, include_str!("shaders/bloom.frag"))?,
            post: Program::new(g, screen, include_str!("shaders/post.frag"))?,
        })
    }
}
impl Program {
    unsafe fn new(g: &Context, vs: &str, fs: &str) -> Result<Self> {
        let handle = g.create_program().map_err(anyhow::Error::msg)?;
        for (stage, src) in [(gl::VERTEX_SHADER, vs), (gl::FRAGMENT_SHADER, fs)] {
            let shader = g.create_shader(stage).map_err(anyhow::Error::msg)?;
            let header = if cfg!(target_arch = "wasm32") || g.version().is_embedded {
                "#version 300 es\nprecision highp float;\nprecision highp int;\nprecision highp sampler2D;"
            } else {
                "#version 330 core"
            };
            g.shader_source(shader, &format!("{header}\n{src}"));
            g.compile_shader(shader);
            ensure!(
                g.get_shader_compile_status(shader),
                "GLSL {}\n{src}",
                g.get_shader_info_log(shader)
            );
            g.attach_shader(handle, shader);
            g.delete_shader(shader)
        }
        g.link_program(handle);
        ensure!(
            g.get_program_link_status(handle),
            "link {}",
            g.get_program_info_log(handle)
        );
        let mut loc = HashMap::new();
        for i in 0..g.get_active_uniforms(handle) {
            if let Some(u) = g.get_active_uniform(handle, i) {
                if let Some(l) = g.get_uniform_location(handle, &u.name) {
                    loc.insert(u.name, l);
                }
            }
        }
        Ok(Self { handle, loc })
    }
    pub unsafe fn bind(&self, g: &Context) {
        g.use_program(Some(self.handle))
    }
    pub unsafe fn mat(&self, g: &Context, key: &str, v: Mat4) {
        g.uniform_matrix_4_f32_slice(self.loc.get(key), false, &v.to_cols_array())
    }
    pub unsafe fn v3(&self, g: &Context, key: &str, v: Vec3) {
        g.uniform_3_f32(self.loc.get(key), v.x, v.y, v.z)
    }
    pub unsafe fn v4(&self, g: &Context, key: &str, v: Vec4) {
        g.uniform_4_f32(self.loc.get(key), v.x, v.y, v.z, v.w)
    }
    pub unsafe fn resolution(&self, g: &Context, (w, h): (i32, i32)) {
        g.uniform_2_f32(self.loc.get("resolution"), w as f32, h as f32)
    }
    pub unsafe fn float(&self, g: &Context, key: &str, v: f32) {
        g.uniform_1_f32(self.loc.get(key), v)
    }
    pub unsafe fn int(&self, g: &Context, key: &str, v: i32) {
        g.uniform_1_i32(self.loc.get(key), v)
    }
    pub unsafe fn sampler(&self, g: &Context, key: &str, slot: u32, t: gl::Texture) {
        g.active_texture(gl::TEXTURE0 + slot);
        g.bind_texture(gl::TEXTURE_2D, Some(t));
        self.int(g, key, slot as i32)
    }
}
