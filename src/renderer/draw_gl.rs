use super::{
    gpu_profile::{texture, Caps, Targets},
    shaders::{bind_tex, set_f32, set_i32, set_mat, set_v4, unbind_tex, Programs},
};
use crate::core::{
    body::pack_bone_tex_rows,
    geom::GpuVertex,
    live_app::{Scene, View},
    pmx::Material,
    rig,
};
use anyhow::{ensure, Result};
use glam::*;
use glow::{self as gl, Context, HasContext};
use std::collections::HashMap;
#[cfg(not(target_arch = "wasm32"))]
use std::path::Path;

#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
#[repr(C)]
struct FrameUbo {
    vp: [f32; 16],
    view: [f32; 16],
    inverse_vp: [f32; 16],
    light_vp: [f32; 16],
    inv_head: [f32; 16],
    hair_vp: [f32; 16],
    light_env: [f32; 4],
    eye_taps: [f32; 4],
    screen: [f32; 4],
    stage_params: [f32; 4],
    extra: [f32; 4],
}

#[repr(i32)]
#[derive(Clone, Copy, PartialEq, Eq)]
enum MaterialKind {
    Standard = 0,
    Face = 1,
    Expr = 2,
    Eye = 3,
    Skin = 4,
    Hair = 5,
    Hardware = 6,
    Stocking = 7,
    Sclera = 8,
    Brow = 9,
    Coat = 10,
    Tie = 11,
    Shoe = 12,
    Skirt = 13,
    Streamer = 15,
    Bell = 16,
}

impl MaterialKind {
    fn from_material(m: &Material) -> Self {
        match m.name.as_str() {
            "脸" => Self::Face,
            "眼睛" | "眼睛1" => Self::Eye,
            "皮肤" => Self::Skin,
            "头发" => Self::Hair,
            "袜子" => Self::Stocking,
            "眼白" => Self::Sclera,
            "眉毛" => Self::Brow,
            "外套" => Self::Coat,
            "肩带" => Self::Streamer,
            "背饰铃铛" => Self::Bell,
            "领带" => Self::Tie,
            "鞋子" | "鞋子饰" | "鞋子饰内侧" => Self::Shoe,
            "裙子" | "裙子1" | "裙子内侧" => Self::Skirt,
            _ if m.tex == "脸.png" || m.tex == "表情.png" => Self::Expr,
            _ if m.sphere == "mc1.png" => Self::Hardware,
            _ => Self::Standard,
        }
    }

    fn is_face_group(self) -> bool {
        matches!(
            self,
            Self::Face | Self::Expr | Self::Eye | Self::Sclera | Self::Brow
        )
    }
}

struct MaterialSlot {
    kind: MaterialKind,
    cast_depth: bool,
    has_shell: bool,
    is_expr: bool,
    mode: i32,
    width_shell: f32,
    ink: Vec4,
    cull_back: bool,
    tex_base: gl::Texture,
    tex_cap: gl::Texture,
    tex_toon: gl::Texture,
    index_count: i32,
    index_offset: i32,
}

pub struct Renderer {
    g: Context,
    caps: Caps,
    targets: Targets,
    programs: Programs,
    textures: Vec<gl::Texture>,
    slots: Vec<MaterialSlot>,
    vao: gl::VertexArray,
    ibo: gl::Buffer,
    static_vbo: gl::Buffer,
    morph_vbo: gl::Buffer,
    frame_ubo: gl::Buffer,
    contacts_ubo: gl::Buffer,
    bone_tex: gl::Texture,
    bone_count: usize,
    bone_rows: Vec<[f32; 4]>,
    morph_range: Option<std::ops::Range<usize>>,
    morph_dirty: bool,
    gpu_ready: bool,
    pose_updated: bool,
    light_vp: Mat4,
    shadow_valid: bool,
    shadow_skip: bool,
    lighting: usize,
    key: Vec3,
    lock_view: Mat4,
    present_size: (i32, i32),
    check_gl_frames: u8,
}

/// A studio turntable rotates the character relative to the key and backdrop.
/// Keep the stage upright at steep elevations, never letting the key dip below the floor.
fn light(mode: usize, view: Mat4) -> Vec3 {
    let camera = Mat3::from_mat4(view).transpose();
    let right = camera.x_axis;
    let toward = right.cross(Vec3::Z);
    let pitch = camera.z_axis.z;
    let studio = (-0.51 * right + 0.84 * toward + (0.70 + 0.27 * pitch) * Vec3::Z).normalize();
    match mode {
        1 => vec3(0.86, -0.34, 0.44).normalize(),
        2 => vec3(-0.75, 0.39, 0.58).normalize(),
        _ => studio,
    }
}

fn fit_scene(scene: &Scene, sun: Vec3) -> Mat4 {
    let v = Mat4::look_at_rh(sun * 42., Vec3::ZERO, Vec3::Z);
    let (lo, hi) = scene.skin_bounds(v);
    Mat4::orthographic_rh_gl(
        lo.x - 0.45,
        hi.x + 0.45,
        lo.y - 0.45,
        hi.y + 0.45,
        -hi.z - 1.,
        -lo.z + 18.,
    ) * v
}

fn setup_mip_params(g: &Context, c: &Caps, name: &str) {
    unsafe {
        g.tex_parameter_i32(
            gl::TEXTURE_2D,
            gl::TEXTURE_MIN_FILTER,
            gl::LINEAR_MIPMAP_LINEAR as i32,
        );
        if !name.starts_with("mc") && !name.starts_with("toon") {
            for k in [gl::TEXTURE_WRAP_S, gl::TEXTURE_WRAP_T] {
                g.tex_parameter_i32(gl::TEXTURE_2D, k, gl::REPEAT as i32);
            }
        }
        if c.aniso > 1. {
            g.tex_parameter_f32(gl::TEXTURE_2D, gl::TEXTURE_MAX_ANISOTROPY, c.aniso);
        }
        g.generate_mipmap(gl::TEXTURE_2D);
    }
}

#[cfg(not(target_arch = "wasm32"))]
unsafe fn upload(
    g: &Context,
    c: &Caps,
    name: &str,
    load: &impl Fn(&str) -> Result<image::RgbaImage>,
) -> Result<gl::Texture> {
    let t = texture(g)?;
    let mut img = if name.is_empty() || name.starts_with('@') {
        image::RgbaImage::from_pixel(1, 1, image::Rgba([255; 4]))
    } else {
        load(name)?
    };
    while img.width().max(img.height()) > c.limit as u32 {
        img = image::imageops::resize(
            &img,
            (img.width() / 2).max(1),
            (img.height() / 2).max(1),
            image::imageops::FilterType::Triangle,
        );
    }
    g.tex_image_2d(
        gl::TEXTURE_2D,
        0,
        gl::SRGB8_ALPHA8 as i32,
        img.width() as i32,
        img.height() as i32,
        0,
        gl::RGBA,
        gl::UNSIGNED_BYTE,
        gl::PixelUnpackData::Slice(Some(img.as_raw())),
    );
    setup_mip_params(g, c, name);
    ensure!(g.get_error() == gl::NO_ERROR, "texture {name}");
    Ok(t)
}

#[cfg(target_arch = "wasm32")]
unsafe fn upload_bitmap(
    g: &Context,
    web: &web_sys::WebGl2RenderingContext,
    c: &Caps,
    name: &str,
    load: &impl Fn(&str) -> Result<web_sys::ImageBitmap>,
) -> Result<gl::Texture> {
    let t = texture(g)?;
    if name.is_empty() || name.starts_with('@') {
        g.tex_image_2d(
            gl::TEXTURE_2D,
            0,
            gl::SRGB8_ALPHA8 as i32,
            1,
            1,
            0,
            gl::RGBA,
            gl::UNSIGNED_BYTE,
            gl::PixelUnpackData::Slice(Some(&[255u8; 4])),
        );
    } else {
        let bitmap = load(name)?;
        let res = web.tex_image_2d_with_u32_and_u32_and_image_bitmap(
            gl::TEXTURE_2D,
            0,
            gl::SRGB8_ALPHA8 as i32,
            gl::RGBA,
            gl::UNSIGNED_BYTE,
            &bitmap,
        );
        bitmap.close();
        res.map_err(|e| anyhow::anyhow!("tex_image_2d {name}: {e:?}"))?;
    }
    setup_mip_params(g, c, name);
    ensure!(g.get_error() == gl::NO_ERROR, "texture {name}");
    Ok(t)
}

impl Renderer {
    pub fn profile(&self) -> String {
        let t = &self.targets;
        let fmt = match t.format {
            gl::R11F_G11F_B10F => "R11G11B10F",
            gl::RGBA16F => "RGBA16F",
            _ => "RGBA8",
        };
        format!(
            "{} · {}× MSAA · {} · Bloom {}",
            super::QUALITY[t.tier],
            t.samples,
            fmt,
            t.bloom.len()
        )
    }

    // GL objects belong to one context. The event loop keeps it current until teardown.
    /// # Safety
    /// The creating thread must keep this renderer’s GL context current throughout this call.
    pub unsafe fn new(
        g: Context,
        #[cfg(target_arch = "wasm32")] web: &web_sys::WebGl2RenderingContext,
        scene: &Scene,
        size: (i32, i32),
        tier: usize,
        #[cfg(not(target_arch = "wasm32"))] load: impl Fn(&str) -> Result<image::RgbaImage>,
        #[cfg(target_arch = "wasm32")] load: impl Fn(&str) -> Result<web_sys::ImageBitmap>,
    ) -> Result<Self> {
        let caps = Caps::detect(
            &g,
            #[cfg(target_arch = "wasm32")]
            web,
        );
        let programs = Programs::new(&g)?;
        let targets = Targets::create(&g, &caps, tier, size)?;
        let mut tex_map = HashMap::<String, gl::Texture>::new();
        let m = &scene.model;
        let mut slots = Vec::with_capacity(m.materials.len());
        for mat in &m.materials {
            let mut fetch = |name: &str| -> Result<gl::Texture> {
                if let Some(&t) = tex_map.get(name) {
                    return Ok(t);
                }
                #[cfg(not(target_arch = "wasm32"))]
                let t = upload(&g, &caps, name, &load)?;
                #[cfg(target_arch = "wasm32")]
                let t = upload_bitmap(&g, web, &caps, name, &load)?;
                tex_map.insert(name.to_owned(), t);
                Ok(t)
            };
            let tex_base = fetch(&mat.tex)?;
            let tex_cap = fetch(&mat.sphere)?;
            let tex_toon = fetch(&mat.toon)?;
            let kind = MaterialKind::from_material(mat);
            let width_shell = mat.width
                * match kind {
                    MaterialKind::Face => 1.26,
                    MaterialKind::Hair => 1.81,
                    MaterialKind::Stocking => 1.79,
                    _ => 1.64,
                };
            slots.push(MaterialSlot {
                kind,
                cast_depth: mat.flags & 4 != 0,
                has_shell: mat.flags & 16 != 0,
                is_expr: mat.name == "表情",
                mode: mat.mode as i32,
                width_shell,
                ink: mat.edge,
                cull_back: mat.flags & 1 == 0 || kind == MaterialKind::Streamer,
                tex_base,
                tex_cap,
                tex_toon,
                index_count: mat.range.len() as i32,
                index_offset: (mat.range.start * 4) as i32,
            });
        }
        let textures: Vec<gl::Texture> = tex_map.into_values().collect();
        let vao = g.create_vertex_array().map_err(anyhow::Error::msg)?;
        g.bind_vertex_array(Some(vao));
        let ibo = g.create_buffer().map_err(anyhow::Error::msg)?;
        g.bind_buffer(gl::ELEMENT_ARRAY_BUFFER, Some(ibo));
        g.buffer_data_u8_slice(
            gl::ELEMENT_ARRAY_BUFFER,
            bytemuck::cast_slice(&m.indices),
            gl::STATIC_DRAW,
        );
        let static_vbo = g.create_buffer().map_err(anyhow::Error::msg)?;
        g.bind_buffer(gl::ARRAY_BUFFER, Some(static_vbo));
        let gpu_verts = scene.gpu_vertices();
        g.buffer_data_u8_slice(
            gl::ARRAY_BUFFER,
            bytemuck::cast_slice(&gpu_verts),
            gl::STATIC_DRAW,
        );
        let stride = std::mem::size_of::<GpuVertex>() as i32;
        debug_assert_eq!(stride, 76);
        for (i, n, ty, norm, offset) in [
            (0u32, 3, gl::FLOAT, false, 0),
            (1, 3, gl::SHORT, true, 28),
            (2, 2, gl::FLOAT, false, 12),
            (3, 3, gl::SHORT, true, 36),
            (4, 3, gl::SHORT, true, 44),
            (5, 2, gl::FLOAT, false, 20),
            (7, 4, gl::FLOAT, false, 60),
        ] {
            g.enable_vertex_attrib_array(i);
            g.vertex_attrib_pointer_f32(i, n, ty, norm, stride, offset);
        }
        g.enable_vertex_attrib_array(6);
        g.vertex_attrib_pointer_i32(6, 4, gl::UNSIGNED_SHORT, stride, 52);

        let morph_vbo = g.create_buffer().map_err(anyhow::Error::msg)?;
        g.bind_buffer(gl::ARRAY_BUFFER, Some(morph_vbo));
        let morph_bytes = vec![0u8; m.vertices.len() * std::mem::size_of::<Vec3>()];
        g.buffer_data_u8_slice(gl::ARRAY_BUFFER, &morph_bytes, gl::STREAM_DRAW);
        g.enable_vertex_attrib_array(8);
        g.vertex_attrib_pointer_f32(8, 3, gl::FLOAT, false, 12, 0);

        let frame_ubo = g.create_buffer().map_err(anyhow::Error::msg)?;
        g.bind_buffer(gl::UNIFORM_BUFFER, Some(frame_ubo));
        g.buffer_data_size(
            gl::UNIFORM_BUFFER,
            std::mem::size_of::<FrameUbo>() as i32,
            gl::DYNAMIC_DRAW,
        );
        g.bind_buffer_base(gl::UNIFORM_BUFFER, 0, Some(frame_ubo));

        let contacts_ubo = g.create_buffer().map_err(anyhow::Error::msg)?;
        g.bind_buffer(gl::UNIFORM_BUFFER, Some(contacts_ubo));
        g.buffer_data_size(
            gl::UNIFORM_BUFFER,
            std::mem::size_of::<crate::core::skirt::ContactsUbo>() as i32,
            gl::DYNAMIC_DRAW,
        );
        g.bind_buffer_base(gl::UNIFORM_BUFFER, 1, Some(contacts_ubo));

        let bone_count = m.bones.len();
        let bone_tex = g.create_texture().map_err(anyhow::Error::msg)?;
        g.active_texture(gl::TEXTURE7);
        g.bind_texture(gl::TEXTURE_2D, Some(bone_tex));
        for k in [gl::TEXTURE_MIN_FILTER, gl::TEXTURE_MAG_FILTER] {
            g.tex_parameter_i32(gl::TEXTURE_2D, k, gl::NEAREST as i32);
        }
        for k in [gl::TEXTURE_WRAP_S, gl::TEXTURE_WRAP_T] {
            g.tex_parameter_i32(gl::TEXTURE_2D, k, gl::CLAMP_TO_EDGE as i32);
        }
        g.tex_image_2d(
            gl::TEXTURE_2D,
            0,
            gl::RGBA32F as i32,
            3,
            bone_count as i32,
            0,
            gl::RGBA,
            gl::FLOAT,
            gl::PixelUnpackData::Slice(None),
        );
        g.front_face(gl::CW);
        if !cfg!(target_arch = "wasm32") && !g.version().is_embedded {
            g.enable(gl::MULTISAMPLE);
        }
        ensure!(g.get_error() == gl::NO_ERROR, "renderer init GL error");
        Ok(Self {
            g,
            caps,
            targets,
            programs,
            textures,
            slots,
            vao,
            ibo,
            static_vbo,
            morph_vbo,
            frame_ubo,
            contacts_ubo,
            bone_tex,
            bone_count,
            bone_rows: Vec::with_capacity(bone_count * 3),
            morph_range: scene.morph_range(),
            morph_dirty: false,
            gpu_ready: false,
            pose_updated: false,
            light_vp: Mat4::IDENTITY,
            shadow_valid: false,
            shadow_skip: false,
            lighting: 0,
            key: Vec3::ZERO,
            lock_view: Mat4::ZERO,
            present_size: size,
            check_gl_frames: 4,
        })
    }

    pub fn set_present_size(&mut self, size: (i32, i32)) {
        self.present_size = size;
    }

    /// # Safety
    /// The creating thread must keep this renderer’s GL context current throughout this call.
    pub unsafe fn resize(&mut self, size: (i32, i32), tier: usize) -> Result<()> {
        let new = Targets::create(&self.g, &self.caps, tier, size)?;
        std::mem::replace(&mut self.targets, new).delete(&self.g);
        self.present_size = size;
        self.shadow_valid = false;
        self.lock_view = Mat4::ZERO;
        self.check_gl_frames = 4;
        Ok(())
    }

    /// # Safety
    /// The creating thread must keep this renderer’s GL context current throughout this call.
    pub unsafe fn destroy(self) {
        let g = &self.g;
        self.targets.delete(g);
        self.programs.delete(g);
        for tex in self.textures {
            g.delete_texture(tex);
        }
        g.delete_texture(self.bone_tex);
        g.delete_buffer(self.contacts_ubo);
        g.delete_buffer(self.frame_ubo);
        g.delete_buffer(self.morph_vbo);
        g.delete_buffer(self.static_vbo);
        g.delete_buffer(self.ibo);
        g.delete_vertex_array(self.vao);
    }

    unsafe fn draw_depth_pass(&self, scene: &Scene, pass: Pass) {
        let g = &self.g;
        let mut pending: Option<(i32, i32)> = None;
        for (i, slot) in self.slots.iter().enumerate() {
            if slot.index_count == 0 {
                continue;
            }
            let transparent = scene.motion.pose.colors[i].w < 0.999 || slot.is_expr;
            let include = match pass {
                Pass::Hair => slot.kind == MaterialKind::Hair,
                Pass::Surface => {
                    !transparent
                        && !matches!(
                            slot.kind,
                            MaterialKind::Expr
                                | MaterialKind::Eye
                                | MaterialKind::Sclera
                                | MaterialKind::Brow
                        )
                }
                Pass::Depth => !transparent && slot.cast_depth,
                _ => unreachable!(),
            };
            if !include {
                continue;
            }
            if let Some((off, cnt)) = pending {
                if off + cnt * 4 == slot.index_offset {
                    pending = Some((off, cnt + slot.index_count));
                    continue;
                }
                g.draw_elements(gl::TRIANGLES, cnt, gl::UNSIGNED_INT, off);
            }
            pending = Some((slot.index_offset, slot.index_count));
        }
        if let Some((off, cnt)) = pending {
            g.draw_elements(gl::TRIANGLES, cnt, gl::UNSIGNED_INT, off);
        }
    }

    unsafe fn draw_color_pass(&self, scene: &Scene, pass: Pass) {
        let g = &self.g;
        let p = &self.programs;
        if pass == Pass::Shell {
            g.enable(gl::CULL_FACE);
            g.cull_face(gl::FRONT);
            g.use_program(Some(p.outline.handle));
        } else if pass == Pass::Brow {
            g.use_program(Some(p.brow.handle));
        }
        let mut last_prog: Option<gl::Program> = None;
        let mut last_tex: [Option<gl::Texture>; 3] = [None; 3];
        let mut last_cull: Option<u8> = None;
        let mut last_stencil: Option<(u32, i32, u32)> = None;

        for (i, slot) in self.slots.iter().enumerate() {
            let tint = scene.motion.pose.colors[i];
            let transparent = tint.w < 0.999 || slot.is_expr;
            match pass {
                Pass::Brow if slot.kind != MaterialKind::Brow => continue,
                Pass::Shell if transparent || !slot.has_shell => continue,
                Pass::Solid if transparent => continue,
                Pass::Alpha if !transparent => continue,
                _ => (),
            }
            if pass == Pass::Solid {
                let mask = i32::from(slot.kind == MaterialKind::Hair)
                    | (i32::from(slot.kind == MaterialKind::Streamer) << 1);
                let state = (gl::ALWAYS, mask, 0xff);
                if last_stencil != Some(state) {
                    g.stencil_func(state.0, state.1, state.2);
                    last_stencil = Some(state);
                }
            } else if pass == Pass::Shell {
                let state = if slot.kind == MaterialKind::Streamer {
                    (gl::EQUAL, 0, 0x02)
                } else {
                    (gl::ALWAYS, 0, 0)
                };
                if last_stencil != Some(state) {
                    g.stencil_func(state.0, state.1, state.2);
                    last_stencil = Some(state);
                }
            }
            if pass != Pass::Shell {
                let mode = u8::from(slot.cull_back);
                if last_cull != Some(mode) {
                    if slot.cull_back {
                        g.enable(gl::CULL_FACE);
                        g.cull_face(gl::BACK);
                    } else {
                        g.disable(gl::CULL_FACE);
                    }
                    last_cull = Some(mode);
                }
            }
            match pass {
                Pass::Shell => {
                    set_f32(g, p.outline.width.as_ref(), slot.width_shell);
                    set_v4(g, p.outline.ink.as_ref(), slot.ink);
                    set_v4(g, p.outline.tint.as_ref(), tint);
                    set_i32(g, p.outline.kind.as_ref(), slot.kind as i32);
                }
                Pass::Brow => {
                    set_v4(g, p.brow.tint.as_ref(), tint);
                }
                _ if slot.kind.is_face_group() => {
                    if last_prog != Some(p.face.handle) {
                        g.use_program(Some(p.face.handle));
                        last_prog = Some(p.face.handle);
                    }
                    set_v4(g, p.face.tint.as_ref(), tint);
                    set_i32(g, p.face.kind.as_ref(), slot.kind as i32);
                }
                _ if slot.kind == MaterialKind::Hair => {
                    if last_prog != Some(p.hair.handle) {
                        g.use_program(Some(p.hair.handle));
                        last_prog = Some(p.hair.handle);
                    }
                    set_v4(g, p.hair.tint.as_ref(), tint);
                }
                _ => {
                    if last_prog != Some(p.cloth.handle) {
                        g.use_program(Some(p.cloth.handle));
                        last_prog = Some(p.cloth.handle);
                    }
                    set_v4(g, p.cloth.tint.as_ref(), tint);
                    set_i32(g, p.cloth.kind.as_ref(), slot.kind as i32);
                    set_i32(g, p.cloth.mode.as_ref(), slot.mode);
                }
            }
            let bind_count = match pass {
                Pass::Shell | Pass::Brow => 1,
                _ if slot.kind.is_face_group() || slot.kind == MaterialKind::Hair => 1,
                _ => 3,
            };
            for (unit, tex) in [slot.tex_base, slot.tex_cap, slot.tex_toon]
                .into_iter()
                .take(bind_count)
                .enumerate()
            {
                if last_tex[unit] != Some(tex) {
                    bind_tex(g, unit as u32, tex);
                    last_tex[unit] = Some(tex);
                }
            }
            g.draw_elements(
                gl::TRIANGLES,
                slot.index_count,
                gl::UNSIGNED_INT,
                slot.index_offset,
            );
        }
    }

    /// # Safety
    /// The creating thread must keep this renderer’s GL context current throughout this call.
    pub unsafe fn frame(
        &mut self,
        scene: &Scene,
        v: &View,
        dirty: bool,
        motes: bool,
        present: bool,
    ) -> Result<()> {
        let g = &self.g;
        let t = &self.targets;
        let (w, h) = t.size;
        let p = &self.programs;
        if dirty || !self.gpu_ready {
            pack_bone_tex_rows(&scene.motion.pose.skin, &mut self.bone_rows);
            g.active_texture(gl::TEXTURE7);
            g.bind_texture(gl::TEXTURE_2D, Some(self.bone_tex));
            g.tex_sub_image_2d(
                gl::TEXTURE_2D,
                0,
                0,
                0,
                3,
                self.bone_count as i32,
                gl::RGBA,
                gl::FLOAT,
                gl::PixelUnpackData::Slice(Some(bytemuck::cast_slice(&self.bone_rows))),
            );
            let contacts = scene.contacts_ubo();
            g.bind_buffer(gl::UNIFORM_BUFFER, Some(self.contacts_ubo));
            g.buffer_sub_data_u8_slice(gl::UNIFORM_BUFFER, 0, bytemuck::bytes_of(&contacts));
            if let Some(range) = &self.morph_range {
                let has_delta = scene.motion.pose.has_delta_morphs();
                if has_delta || self.morph_dirty {
                    let slice = &scene.motion.pose.delta[range.clone()];
                    g.bind_buffer(gl::ARRAY_BUFFER, Some(self.morph_vbo));
                    g.buffer_sub_data_u8_slice(
                        gl::ARRAY_BUFFER,
                        (range.start * std::mem::size_of::<Vec3>()) as i32,
                        bytemuck::cast_slice(slice),
                    );
                    self.morph_dirty = has_delta;
                }
            }
            self.gpu_ready = true;
            self.pose_updated = true;
        }
        // Detach depth targets from sampler slots before depth passes to prevent feedback loops.
        for slot in 3..=6 {
            unbind_tex(g, slot);
        }
        g.depth_mask(true);
        // Camera-depth discontinuities separate overlapping locks even when their normals agree.
        if self.pose_updated || self.lock_view != v.vp {
            self.lock_view = v.vp;
            g.bind_framebuffer(gl::FRAMEBUFFER, Some(t.locks));
            g.viewport(0, 0, w, h);
            g.enable(gl::DEPTH_TEST);
            g.disable(gl::CULL_FACE);
            g.clear(gl::DEPTH_BUFFER_BIT);
            g.use_program(Some(p.depth.handle));
            set_mat(g, p.depth.vp.as_ref(), v.vp);
            self.draw_depth_pass(scene, Pass::Hair);
            g.bind_framebuffer(gl::FRAMEBUFFER, Some(t.surface));
            g.clear(gl::DEPTH_BUFFER_BIT);
            self.draw_depth_pass(scene, Pass::Surface);
        }
        let head = scene.motion.pose.skin[rig::HEAD];
        let inv = head.inverse();
        let inv_head = Mat4::from_rotation_translation(inv.q, inv.t);
        let center = head.point(vec3(0., -0.42, 18.85));
        let sun = light(scene.lighting, v.view);
        let hair_light = (head.q * Vec3::NEG_Y + sun * 0.44).normalize();
        let hair_vp = Mat4::orthographic_rh_gl(-1.7, 1.7, -1.7, 1.7, 0.1, 9.)
            * Mat4::look_at_rh(center + hair_light * 4., center, head.q * Vec3::Z);
        let view_changed =
            self.lighting != scene.lighting || self.key.distance_squared(sun) > 1e-10;
        let force_shadow = !self.shadow_valid || view_changed || !present;
        let need_shadow = force_shadow || (self.pose_updated && !self.shadow_skip);
        if need_shadow {
            self.shadow_skip = self.pose_updated && present && !view_changed && self.shadow_valid;
            self.key = sun;
            self.lighting = scene.lighting;
            self.light_vp = fit_scene(scene, self.key);
            g.bind_framebuffer(gl::FRAMEBUFFER, Some(t.shadow));
            g.viewport(0, 0, t.map_size, t.map_size);
            g.enable(gl::DEPTH_TEST);
            g.enable(gl::CULL_FACE);
            g.cull_face(gl::BACK);
            g.clear(gl::DEPTH_BUFFER_BIT);
            g.use_program(Some(p.depth.handle));
            set_mat(g, p.depth.vp.as_ref(), self.light_vp);
            self.draw_depth_pass(scene, Pass::Depth);
            g.bind_framebuffer(gl::FRAMEBUFFER, Some(t.hair));
            g.viewport(0, 0, t.hair_size, t.hair_size);
            g.disable(gl::CULL_FACE);
            g.clear(gl::DEPTH_BUFFER_BIT);
            set_mat(g, p.depth.vp.as_ref(), hair_vp);
            self.draw_depth_pass(scene, Pass::Hair);
            self.shadow_valid = true;
        } else if self.pose_updated && present {
            self.shadow_skip = false;
        }
        self.pose_updated = false;

        let taps = [0, 16, 16, 8, 4][t.tier];
        let horizon_ndc = 0.5 + 0.5 * v.vp.project_point3(vec3(0., 0., 5.47)).y;
        let axes = v.view.transpose().x_axis.truncate();
        let frame_data = FrameUbo {
            vp: v.vp.to_cols_array(),
            view: v.view.to_cols_array(),
            inverse_vp: v.vp.inverse().to_cols_array(),
            light_vp: self.light_vp.to_cols_array(),
            inv_head: inv_head.to_cols_array(),
            hair_vp: hair_vp.to_cols_array(),
            light_env: [self.key.x, self.key.y, self.key.z, self.lighting as f32],
            eye_taps: [v.eye.x, v.eye.y, v.eye.z, taps as f32],
            screen: [w as f32, h as f32, v.focal, horizon_ndc * h as f32],
            stage_params: [axes.x, axes.y, axes.z, axes.y.atan2(axes.x)],
            extra: [
                horizon_ndc.clamp(-0.3, 0.54),
                scene.motion.phase.map_or(scene.motion.t, |a| 1.5 * a.sin()),
                scene.motion.breeze as f32,
                0.,
            ],
        };
        g.bind_buffer(gl::UNIFORM_BUFFER, Some(self.frame_ubo));
        g.buffer_sub_data_u8_slice(gl::UNIFORM_BUFFER, 0, bytemuck::bytes_of(&frame_data));

        bind_tex(g, 3, t.depth);
        bind_tex(g, 4, t.hair_depth);
        bind_tex(g, 5, t.lock_depth);
        bind_tex(g, 6, t.surface_depth);

        g.viewport(0, 0, w, h);
        g.bind_framebuffer(gl::FRAMEBUFFER, Some(t.scene));
        g.stencil_mask(0xff);
        g.clear(gl::DEPTH_BUFFER_BIT | gl::STENCIL_BUFFER_BIT);
        g.enable(gl::DEPTH_TEST);
        g.enable(gl::STENCIL_TEST);
        g.stencil_op(gl::KEEP, gl::KEEP, gl::REPLACE);

        self.draw_color_pass(scene, Pass::Solid);
        g.stencil_mask(0);
        g.enable(gl::POLYGON_OFFSET_FILL);
        g.polygon_offset(2.0, 4.0);
        self.draw_color_pass(scene, Pass::Shell);
        g.disable(gl::POLYGON_OFFSET_FILL);
        g.disable(gl::STENCIL_TEST);

        // Draw stage behind opaque character using Early-Z (z = 1.0, LEQUAL).
        g.depth_mask(false);
        g.depth_func(gl::LEQUAL);
        g.disable(gl::CULL_FACE);
        g.use_program(Some(p.stage));
        g.draw_arrays(gl::TRIANGLES, 0, 3);
        g.depth_func(gl::LESS);

        g.enable(gl::BLEND);
        g.blend_func(gl::SRC_ALPHA, gl::ONE_MINUS_SRC_ALPHA);
        // Restore the brow only on samples where a nearer lock of hair won depth.
        g.enable(gl::STENCIL_TEST);
        g.stencil_mask(0);
        g.stencil_func(gl::EQUAL, 1, 0x01);
        g.depth_func(gl::GREATER);
        self.draw_color_pass(scene, Pass::Brow);
        g.depth_func(gl::LESS);
        g.disable(gl::STENCIL_TEST);
        self.draw_color_pass(scene, Pass::Alpha);
        g.disable(gl::CULL_FACE);
        if motes {
            g.blend_func(gl::ONE, gl::ONE);
            g.use_program(Some(p.motes));
            g.draw_arrays(gl::TRIANGLES, 0, 6 * 172);
        }
        g.disable(gl::BLEND);
        g.disable(gl::DEPTH_TEST);
        g.depth_mask(true);
        if let Some(resolve) = t.resolve {
            g.bind_framebuffer(gl::READ_FRAMEBUFFER, Some(t.scene));
            g.bind_framebuffer(gl::DRAW_FRAMEBUFFER, Some(resolve));
            g.blit_framebuffer(0, 0, w, h, 0, 0, w, h, gl::COLOR_BUFFER_BIT, gl::NEAREST);
            #[cfg(target_os = "android")]
            g.invalidate_framebuffer(
                gl::READ_FRAMEBUFFER,
                &[gl::COLOR_ATTACHMENT0, gl::DEPTH_STENCIL_ATTACHMENT],
            );
        }
        g.use_program(Some(p.bloom.handle));
        let mut src = t.color;
        for (i, level) in t.bloom.iter().enumerate() {
            g.bind_framebuffer(gl::FRAMEBUFFER, Some(level.buffer));
            g.viewport(0, 0, level.w, level.h);
            bind_tex(g, 0, src);
            set_i32(g, p.bloom.extract_light.as_ref(), i32::from(i == 0));
            g.draw_arrays(gl::TRIANGLES, 0, 3);
            src = level.tex;
        }
        g.viewport(0, 0, w, h);
        g.bind_framebuffer(gl::FRAMEBUFFER, Some(t.output));
        g.use_program(Some(p.post.handle));
        bind_tex(g, 0, t.color);
        for (i, level) in t.bloom.iter().enumerate() {
            bind_tex(g, 1 + i as u32, level.tex);
        }
        set_i32(g, p.post.hdr.as_ref(), i32::from(!t.bloom.is_empty()));
        set_i32(g, p.post.radius.as_ref(), [0, 2, 1, 1, 0][t.tier]);
        g.draw_arrays(gl::TRIANGLES, 0, 3);
        if present {
            let (pw, ph) = self.present_size;
            g.bind_framebuffer(gl::READ_FRAMEBUFFER, Some(t.output));
            g.bind_framebuffer(gl::DRAW_FRAMEBUFFER, None);
            let filter = if (pw, ph) == (w, h) {
                gl::NEAREST
            } else {
                gl::LINEAR
            };
            g.blit_framebuffer(0, 0, w, h, 0, 0, pw, ph, gl::COLOR_BUFFER_BIT, filter);
        }
        if cfg!(debug_assertions) || self.check_gl_frames > 0 {
            if self.check_gl_frames > 0 {
                self.check_gl_frames -= 1;
            }
            let error = g.get_error();
            ensure!(error == gl::NO_ERROR, "frame GL error {error:x}");
        }
        Ok(())
    }

    /// # Safety
    /// The creating thread must keep this renderer’s GL context current throughout this call.
    #[cfg(not(target_arch = "wasm32"))]
    pub unsafe fn read_rgba(&self) -> Result<image::RgbaImage> {
        let (w, h) = self.targets.size;
        let g = &self.g;
        let mut image = image::RgbaImage::new(w as u32, h as u32);
        g.bind_framebuffer(gl::READ_FRAMEBUFFER, Some(self.targets.output));
        g.read_pixels(
            0,
            0,
            w,
            h,
            gl::RGBA,
            gl::UNSIGNED_BYTE,
            gl::PixelPackData::Slice(Some(image.as_mut())),
        );
        ensure!(g.get_error() == gl::NO_ERROR, "read pixels");
        Ok(image)
    }

    /// # Safety
    /// The creating thread must keep this renderer’s GL context current throughout this call.
    #[cfg(not(target_arch = "wasm32"))]
    pub unsafe fn save(&self, path: &Path) -> Result<()> {
        let mut image = self.read_rgba()?;
        image::imageops::flip_vertical_in_place(&mut image);
        if let Some(dir) = path.parent() {
            if !dir.as_os_str().is_empty() {
                std::fs::create_dir_all(dir)?;
            }
        }
        image.save(path)?;
        eprintln!("saved {}", path.display());
        Ok(())
    }
}

#[derive(PartialEq, Eq, Clone, Copy)]
enum Pass {
    Surface,
    Hair,
    Brow,
    Depth,
    Solid,
    Shell,
    Alpha,
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ubo_sizes_match_std140_layout() {
        assert_eq!(std::mem::size_of::<FrameUbo>(), 464);
        assert_eq!(std::mem::size_of::<crate::core::skirt::ContactsUbo>(), 240);
    }
    #[test]
    fn studio_key_tracks_view_through_a_revolution() {
        let mut reference = Vec3::ZERO;
        for i in 0..=8 {
            let eye =
                Quat::from_rotation_z(i as f32 * std::f32::consts::FRAC_PI_4) * vec3(0., -12., 1.);
            let view = Mat4::look_at_rh(eye, Vec3::ZERO, Vec3::Z);
            let k = light(0, view);
            assert!(k.z > 0.4);
            let local = view.transform_vector3(k);
            if i == 0 {
                reference = local
            }
            assert!(local.distance(reference) < 1e-5);
            for mode in [1, 2] {
                assert_eq!(light(mode, view), light(mode, Mat4::IDENTITY))
            }
        }
    }
}
