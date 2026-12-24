use super::{
    gpu_profile::{texture, Caps, Targets},
    shaders::{Program, Programs},
};
use crate::core::{
    geom::Packed,
    live_app::{Scene, View},
    pmx::Material,
};
use anyhow::{ensure, Result};
use glam::*;
use glow::{self as gl, Context, HasContext};
use std::{collections::HashMap, path::Path};

pub struct Renderer {
    g: Context,
    caps: Caps,
    targets: Targets,
    programs: Programs,
    textures: HashMap<String, gl::Texture>,
    vbo: gl::Buffer,
    offset: Vec<usize>,
    vertices: Vec<Packed>,
    light_vp: Mat4,
    shadow_dirty: bool,
    lighting: usize,
    key: Vec3,
    lock_view: Mat4,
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
fn fit(vertices: &[Packed], sun: Vec3) -> Mat4 {
    let v = Mat4::look_at_rh(sun * 42., Vec3::ZERO, Vec3::Z);
    let mut lo = Vec3::MAX;
    let mut hi = Vec3::MIN;
    for x in vertices {
        let p = v.transform_point3(x.p);
        lo = lo.min(p);
        hi = hi.max(p)
    }
    Mat4::orthographic_rh_gl(
        lo.x - 0.45,
        hi.x + 0.45,
        lo.y - 0.45,
        hi.y + 0.45,
        -hi.z - 1.,
        -lo.z + 18.,
    ) * v
}
fn kind(m: &Material) -> i32 {
    match m.name.as_str() {
        "脸" => 1,
        "眼睛" | "眼睛1" => 3,
        "皮肤" => 4,
        "头发" => 5,
        "袜子" => 7,
        "眼白" => 8,
        "眉毛" => 9,
        "外套" => 10,
        "肩带" => 15,
        "背饰铃铛" => 16,
        "领带" => 11,
        "鞋子" | "鞋子饰" | "鞋子饰内侧" => 12,
        "裙子" | "裙子1" | "裙子内侧" => 13,
        "羽翼" | "本体" | "武器" | "武器1" => 14,
        _ if m.tex == "脸.png" || m.tex == "表情.png" => 2,
        _ if m.sphere == "mc1.png" => 6,
        _ => 0,
    }
}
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
        )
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
    g.tex_parameter_i32(
        gl::TEXTURE_2D,
        gl::TEXTURE_MIN_FILTER,
        gl::LINEAR_MIPMAP_LINEAR as i32,
    );
    if !name.starts_with("mc") && !name.starts_with("toon") {
        for k in [gl::TEXTURE_WRAP_S, gl::TEXTURE_WRAP_T] {
            g.tex_parameter_i32(gl::TEXTURE_2D, k, gl::REPEAT as i32)
        }
    }
    if c.aniso > 1. {
        g.tex_parameter_f32(gl::TEXTURE_2D, gl::TEXTURE_MAX_ANISOTROPY, c.aniso)
    }
    g.generate_mipmap(gl::TEXTURE_2D);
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
        load: impl Fn(&str) -> Result<image::RgbaImage>,
    ) -> Result<Self> {
        let caps = Caps::detect(
            &g,
            #[cfg(target_arch = "wasm32")]
            web,
        );
        let programs = Programs::new(&g)?;
        let targets = Targets::create(&g, &caps, tier, size)?;
        let mut textures = HashMap::new();
        let mut indices = vec![];
        let mut offset = vec![];
        for (i, m) in scene.models.iter().enumerate() {
            let base = if i == 0 {
                0
            } else {
                scene.models[0].vertices.len() as u32
            };
            offset.push(indices.len());
            indices.extend(m.indices.iter().map(|x| *x + base));
            for mat in &m.materials {
                for name in [&mat.tex, &mat.sphere, &mat.toon] {
                    if !textures.contains_key(name) {
                        textures.insert(name.clone(), upload(&g, &caps, name, &load)?);
                    }
                }
            }
        }
        let vao = g.create_vertex_array().map_err(anyhow::Error::msg)?;
        g.bind_vertex_array(Some(vao));
        let ibo = g.create_buffer().map_err(anyhow::Error::msg)?;
        g.bind_buffer(gl::ELEMENT_ARRAY_BUFFER, Some(ibo));
        g.buffer_data_u8_slice(
            gl::ELEMENT_ARRAY_BUFFER,
            bytemuck::cast_slice(&indices),
            gl::STATIC_DRAW,
        );
        let vbo = g.create_buffer().map_err(anyhow::Error::msg)?;
        g.bind_buffer(gl::ARRAY_BUFFER, Some(vbo));
        let mut at = 0;
        for (i, n) in [3, 3, 2, 3, 3, 1].into_iter().enumerate() {
            g.enable_vertex_attrib_array(i as u32);
            g.vertex_attrib_pointer_f32(
                i as u32,
                n,
                gl::FLOAT,
                false,
                std::mem::size_of::<Packed>() as i32,
                at,
            );
            at += 4 * n;
        }
        g.front_face(gl::CW);
        if !cfg!(target_arch = "wasm32") && !g.version().is_embedded {
            g.enable(gl::MULTISAMPLE);
        }
        Ok(Self {
            g,
            caps,
            targets,
            programs,
            textures,
            vbo,
            offset,
            vertices: vec![],
            light_vp: Mat4::IDENTITY,
            shadow_dirty: true,
            lighting: 0,
            key: Vec3::ZERO,
            lock_view: Mat4::ZERO,
        })
    }
    /// # Safety
    /// The creating thread must keep this renderer’s GL context current throughout this call.
    pub unsafe fn resize(&mut self, size: (i32, i32), tier: usize) -> Result<()> {
        let new = Targets::create(&self.g, &self.caps, tier, size)?;
        std::mem::replace(&mut self.targets, new).delete(&self.g);
        self.shadow_dirty = true;
        Ok(())
    }
    unsafe fn lighting(&self, s: &Program, v: &View) {
        let g = &self.g;
        let t = &self.targets;
        s.bind(g);
        s.mat(g, "lightVP", self.light_vp);
        s.v3(g, "light", self.key);
        s.int(g, "environment", self.lighting as i32);
        s.v3(g, "eye", v.eye);
        s.int(g, "taps", [0, 16, 16, 8, 4][t.tier]);
        s.sampler(g, "depthMap", 3, t.depth)
    }
    unsafe fn draw(&self, scene: &Scene, pass: Pass) {
        let g = &self.g;
        let n = &self.programs.npr;
        for (id, m) in scene.models.iter().enumerate() {
            if id != 0 && id != scene.motion.prop {
                continue;
            }
            for (i, mat) in m.materials.iter().enumerate() {
                let tint = if id == 0 {
                    scene.motion.pose.colors[i]
                } else {
                    mat.color
                };
                let transparent = tint.w < 0.999 || mat.name == "表情";
                let k = kind(mat);
                match pass {
                    Pass::Hair if k != 5 => continue,
                    Pass::Brow if k != 9 => continue,
                    Pass::Surface if transparent || matches!(k, 2 | 3 | 8 | 9) => continue,
                    Pass::Depth if transparent || mat.flags & 4 == 0 => continue,
                    Pass::Shell if transparent || mat.flags & 16 == 0 => continue,
                    Pass::Solid if transparent => continue,
                    Pass::Alpha if !transparent => continue,
                    _ => (),
                }
                if pass == Pass::Solid {
                    g.stencil_func(gl::ALWAYS, i32::from(k == 5), 0xff);
                }
                if !matches!(pass, Pass::Depth | Pass::Hair | Pass::Surface) {
                    n.int(g, "overlay", i32::from(pass == Pass::Brow));
                    if pass == Pass::Shell {
                        g.enable(gl::CULL_FACE);
                        g.cull_face(gl::FRONT)
                    } else if mat.flags & 1 == 0 {
                        g.enable(gl::CULL_FACE);
                        g.cull_face(gl::BACK)
                    } else {
                        g.disable(gl::CULL_FACE)
                    }
                    let width = if pass == Pass::Shell {
                        mat.width
                            * match k {
                                1 => 1.26,
                                5 => 1.81,
                                7 => 1.79,
                                _ => 1.64,
                            }
                    } else {
                        0.
                    };
                    n.float(g, "width", width);
                    n.v4(g, "ink", mat.edge);
                    n.v4(g, "tint", tint);
                    n.int(g, "kind", k);
                    n.int(g, "mode", mat.mode as i32);
                    n.sampler(g, "baseMap", 0, self.textures[&mat.tex]);
                    n.sampler(g, "capMap", 1, self.textures[&mat.sphere]);
                    n.sampler(g, "toonMap", 2, self.textures[&mat.toon]);
                }
                g.draw_elements(
                    gl::TRIANGLES,
                    mat.range.len() as i32,
                    gl::UNSIGNED_INT,
                    ((self.offset[id] + mat.range.start) * 4) as i32,
                )
            }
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
        if dirty || self.vertices.is_empty() {
            scene.pack(&mut self.vertices);

            let bytes = bytemuck::cast_slice(&self.vertices);
            g.bind_buffer(gl::ARRAY_BUFFER, Some(self.vbo));
            g.buffer_data_size(gl::ARRAY_BUFFER, bytes.len() as i32, gl::STREAM_DRAW);
            g.buffer_sub_data_u8_slice(gl::ARRAY_BUFFER, 0, bytes);
            self.shadow_dirty = true;
        }
        g.depth_mask(true);
        // Camera-depth discontinuities separate overlapping locks even when their normals agree.
        if self.shadow_dirty || self.lock_view != v.vp {
            self.lock_view = v.vp;
            g.bind_framebuffer(gl::FRAMEBUFFER, Some(t.locks));
            g.viewport(0, 0, w, h);
            g.enable(gl::DEPTH_TEST);
            g.disable(gl::CULL_FACE);
            g.clear(gl::DEPTH_BUFFER_BIT);
            p.depth.bind(g);
            p.depth.mat(g, "vp", v.vp);
            self.draw(scene, Pass::Hair);
            // Separate depth-only target, never attached while sampling in the color pass.
            g.bind_framebuffer(gl::FRAMEBUFFER, Some(t.surface));
            g.clear(gl::DEPTH_BUFFER_BIT);
            self.draw(scene, Pass::Surface);
        }
        let head = scene.motion.pose.skin[15];
        let inv_head = Mat4::from_rotation_translation(head.q, head.t).inverse();
        let center = head.point(vec3(0., -0.42, 18.85));
        let sun = light(scene.lighting, v.view);
        let hair_light = (head.q * Vec3::NEG_Y + sun * 0.44).normalize();
        let hair_vp = Mat4::orthographic_rh_gl(-1.7, 1.7, -1.7, 1.7, 0.1, 9.)
            * Mat4::look_at_rh(center + hair_light * 4., center, head.q * Vec3::Z);
        if self.shadow_dirty
            || self.lighting != scene.lighting
            || self.key.distance_squared(sun) > 1e-10
        {
            self.key = sun;
            self.lighting = scene.lighting;
            self.light_vp = fit(&self.vertices, self.key);
            g.bind_framebuffer(gl::FRAMEBUFFER, Some(t.shadow));
            g.viewport(0, 0, t.map_size, t.map_size);
            g.enable(gl::DEPTH_TEST);
            g.enable(gl::CULL_FACE);
            g.cull_face(gl::BACK);
            g.clear(gl::DEPTH_BUFFER_BIT);
            p.depth.bind(g);
            p.depth.mat(g, "vp", self.light_vp);
            self.draw(scene, Pass::Depth);
            // Only hair participates in the tightly fitted, head-relative shadow map.
            g.bind_framebuffer(gl::FRAMEBUFFER, Some(t.hair));
            g.viewport(0, 0, t.hair_size, t.hair_size);
            g.disable(gl::CULL_FACE);
            g.clear(gl::DEPTH_BUFFER_BIT);
            p.depth.mat(g, "vp", hair_vp);
            self.draw(scene, Pass::Hair);
            self.shadow_dirty = false
        }
        g.viewport(0, 0, w, h);
        g.bind_framebuffer(gl::FRAMEBUFFER, Some(t.scene));
        g.stencil_mask(0xff);
        g.clear(gl::DEPTH_BUFFER_BIT | gl::STENCIL_BUFFER_BIT);
        g.disable(gl::DEPTH_TEST);
        g.disable(gl::CULL_FACE);
        self.lighting(&p.stage, v);
        p.stage.mat(g, "inverseVP", v.vp.inverse());
        p.stage.resolution(g, t.size);
        let axes = v.view.transpose().x_axis.truncate();
        p.stage.v3(g, "sideAxis", axes);
        p.stage.float(g, "phase", axes.y.atan2(axes.x));
        p.stage.float(
            g,
            "horizon",
            (0.5 + 0.5 * v.vp.project_point3(vec3(0., 0., 5.47)).y).clamp(-0.3, 0.54),
        );
        g.draw_arrays(gl::TRIANGLES, 0, 3);
        g.enable(gl::DEPTH_TEST);
        self.lighting(&p.npr, v);
        p.npr.mat(g, "view", v.view);
        p.npr.mat(g, "vp", v.vp);
        p.npr.resolution(g, t.size);
        p.npr.mat(g, "invHead", inv_head);
        p.npr.mat(g, "hairVP", hair_vp);
        p.npr.sampler(g, "hairMap", 4, t.hair_depth);
        p.npr.sampler(g, "lockMap", 5, t.lock_depth);
        p.npr.sampler(g, "surfaceDepth", 6, t.surface_depth);
        p.npr.float(g, "focal", v.focal);
        p.npr.float(
            g,
            "horizonY",
            (0.5 + 0.5 * v.vp.project_point3(vec3(0., 0., 5.47)).y) * h as f32,
        );
        g.enable(gl::STENCIL_TEST);
        g.stencil_op(gl::KEEP, gl::KEEP, gl::REPLACE);
        p.npr.float(g, "pulse", scene.motion.pulse);
        self.draw(scene, Pass::Solid);
        g.disable(gl::STENCIL_TEST);
        self.draw(scene, Pass::Shell);
        g.depth_mask(false);
        g.enable(gl::BLEND);
        g.blend_func(gl::SRC_ALPHA, gl::ONE_MINUS_SRC_ALPHA);
        // Restore the brow only on samples where a nearer lock of hair won depth.
        g.enable(gl::STENCIL_TEST);
        g.stencil_mask(0);
        g.stencil_func(gl::EQUAL, 1, 0xff);
        g.depth_func(gl::GREATER);
        self.draw(scene, Pass::Brow);
        g.depth_func(gl::LESS);
        g.disable(gl::STENCIL_TEST);
        self.draw(scene, Pass::Alpha);
        g.disable(gl::CULL_FACE);
        if motes {
            g.blend_func(gl::ONE, gl::ONE);
            p.motes.bind(g);
            p.motes.mat(g, "vp", v.vp);
            p.motes.resolution(g, t.size);
            p.motes.int(g, "environment", self.lighting as i32);
            p.motes.float(
                g,
                "time",
                scene.motion.phase.map_or(scene.motion.t, |a| 1.5 * a.sin()),
            );
            p.motes.float(g, "pulse", scene.motion.pulse);
            p.motes.float(g, "lantern", scene.motion.lantern);
            p.motes.float(g, "wind", scene.motion.breeze as f32);
            p.motes.float(g, "travel", scene.motion.wind_travel);
            p.motes.v3(g, "burst", scene.motion.burst);
            g.draw_arrays(
                gl::TRIANGLES,
                0,
                6 * if scene.motion.pulse > 0.01 { 240 } else { 172 },
            )
        }
        g.disable(gl::BLEND);
        g.disable(gl::DEPTH_TEST);
        g.depth_mask(true);
        let blit = |dst| {
            g.bind_framebuffer(gl::DRAW_FRAMEBUFFER, dst);
            g.blit_framebuffer(0, 0, w, h, 0, 0, w, h, gl::COLOR_BUFFER_BIT, gl::NEAREST)
        };
        blit(Some(t.resolve));
        p.bloom.bind(g);
        let mut src = t.color;
        for (i, level) in t.bloom.iter().enumerate() {
            g.bind_framebuffer(gl::FRAMEBUFFER, Some(level.buffer));
            g.viewport(0, 0, level.w, level.h);
            p.bloom.sampler(g, "sourceMap", 0, src);
            p.bloom.int(g, "extractLight", i32::from(i == 0));
            g.draw_arrays(gl::TRIANGLES, 0, 3);
            src = level.tex;
        }
        g.viewport(0, 0, w, h);
        g.bind_framebuffer(gl::FRAMEBUFFER, Some(t.output));
        p.post.bind(g);
        p.post.sampler(g, "scene", 0, t.color);
        for (i, (level, key)) in t
            .bloom
            .iter()
            .zip(["glowA", "glowB", "glowC", "glowD", "glowE"])
            .enumerate()
        {
            p.post.sampler(g, key, 1 + i as u32, level.tex)
        }
        p.post.int(g, "hdr", i32::from(!t.bloom.is_empty()));
        p.post.int(g, "radius", [0, 2, 1, 1, 0][t.tier]);
        g.draw_arrays(gl::TRIANGLES, 0, 3);
        if present {
            blit(None)
        }
        let error = g.get_error();
        ensure!(error == gl::NO_ERROR, "frame GL error {error:x}");
        Ok(())
    }
    /// # Safety
    /// The creating thread must keep this renderer’s GL context current throughout this call.
    pub unsafe fn save(&self, path: &Path) -> Result<()> {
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
        image::imageops::flip_vertical_in_place(&mut image);
        if let Some(dir) = path.parent() {
            if !dir.as_os_str().is_empty() {
                std::fs::create_dir_all(dir)?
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
