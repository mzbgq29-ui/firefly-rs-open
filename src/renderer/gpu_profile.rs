use anyhow::{bail, ensure, Result};
use glow::{self as gl, Context, HasContext};
pub const QUALITY: [&str; 5] = ["auto", "ultra", "high", "medium", "low"];
pub struct Caps {
    pub limit: i32,
    samples: i32,
    pub aniso: f32,
    auto: usize,
    #[cfg(target_arch = "wasm32")]
    web_formats: Vec<(u32, i32)>,
    #[cfg(target_os = "android")]
    es_float: bool,
    #[cfg(target_os = "android")]
    es_half: bool,
}
impl Caps {
    pub unsafe fn detect(
        g: &Context,
        #[cfg(target_arch = "wasm32")] web: &web_sys::WebGl2RenderingContext,
    ) -> Self {
        #[cfg(target_arch = "wasm32")]
        let web_formats = {
            let extension = |name: &str| web.get_extension(name).ok().flatten().is_some();
            let float = extension("EXT_color_buffer_float");
            let half = float || extension("EXT_color_buffer_half_float");
            let mut pairs = Vec::new();
            let counts = |fmt| {
                web.get_internalformat_parameter(gl::RENDERBUFFER, fmt, gl::SAMPLES)
                    .ok()
                    .map(|array| js_sys::Int32Array::new(&array).to_vec())
                    .unwrap_or_default()
            };
            let depth = counts(gl::DEPTH24_STENCIL8);
            for (fmt, enabled) in [
                (gl::R11F_G11F_B10F, float),
                (gl::RGBA16F, half),
                (gl::RGBA8, true),
            ] {
                if enabled {
                    pairs.push((fmt, 0));
                    for n in counts(fmt) {
                        if depth.contains(&n) {
                            pairs.push((fmt, n))
                        }
                    }
                }
            }
            pairs
        };
        #[cfg(target_os = "android")]
        let (es_float, es_half) = {
            let exts = g.supported_extensions();
            let float = exts.iter().any(|s| s.ends_with("EXT_color_buffer_float"));
            let half = float
                || exts
                    .iter()
                    .any(|s| s.ends_with("EXT_color_buffer_half_float"));
            (float, half)
        };
        let name = g.get_parameter_string(gl::RENDERER).to_lowercase();
        let limit = g
            .get_parameter_i32(gl::MAX_TEXTURE_SIZE)
            .min(g.get_parameter_i32(gl::MAX_RENDERBUFFER_SIZE));
        let samples = g.get_parameter_i32(gl::MAX_SAMPLES);
        let aniso = if g
            .supported_extensions()
            .iter()
            .any(|s| s.ends_with("texture_filter_anisotropic"))
        {
            g.get_parameter_f32(gl::MAX_TEXTURE_MAX_ANISOTROPY).min(8.)
        } else {
            1.
        };
        let auto = if name.contains("pipe") || name.contains("software") || samples < 2 {
            4
        } else if samples >= 4
            && limit >= 4096
            && ["geforce", "radeon rx", "arc a"]
                .iter()
                .any(|v| name.contains(*v))
        {
            1
        } else if name.contains("apple") || name.contains("iris") {
            2
        } else {
            3
        };
        // Several WebGL 2 implementations report only four samples. Medium
        // asks for at most two and would otherwise run with no antialiasing.
        #[cfg(target_arch = "wasm32")]
        let auto = if auto == 3
            && samples >= 4
            && limit >= 4096
            && web_formats.iter().any(|&(f, n)| f != gl::RGBA8 && n == 4)
            && web.drawing_buffer_width() >= 880
            && web.drawing_buffer_height() >= 480
        {
            2
        } else {
            auto
        };
        eprintln!(
            "{name} | max size {limit} samples {samples} anisotropy {aniso} auto {}",
            QUALITY[auto]
        );
        Self {
            limit,
            samples,
            aniso,
            auto,
            #[cfg(target_arch = "wasm32")]
            web_formats,
            #[cfg(target_os = "android")]
            es_float,
            #[cfg(target_os = "android")]
            es_half,
        }
    }
}
pub struct BloomLevel {
    pub buffer: gl::Framebuffer,
    pub tex: gl::Texture,
    pub w: i32,
    pub h: i32,
}
pub struct Targets {
    pub samples: i32,
    pub format: u32,
    pub hair: gl::Framebuffer,
    pub hair_depth: gl::Texture,
    pub hair_size: i32,
    pub surface: gl::Framebuffer,
    pub surface_depth: gl::Texture,
    pub locks: gl::Framebuffer,
    pub lock_depth: gl::Texture,
    pub bloom: Vec<BloomLevel>,
    pub size: (i32, i32),
    pub tier: usize,
    pub map_size: i32,
    pub shadow: gl::Framebuffer,
    pub depth: gl::Texture,
    pub scene: gl::Framebuffer,
    color_rb: Option<gl::Renderbuffer>,
    depth_rb: gl::Renderbuffer,
    pub resolve: Option<gl::Framebuffer>,
    pub color: gl::Texture,
    pub output: gl::Framebuffer,
    ldr: gl::Texture,
}
pub unsafe fn texture(g: &Context) -> Result<gl::Texture> {
    let t = g.create_texture().map_err(anyhow::Error::msg)?;
    g.bind_texture(gl::TEXTURE_2D, Some(t));
    for k in [gl::TEXTURE_MIN_FILTER, gl::TEXTURE_MAG_FILTER] {
        g.tex_parameter_i32(gl::TEXTURE_2D, k, gl::LINEAR as i32)
    }
    for k in [gl::TEXTURE_WRAP_S, gl::TEXTURE_WRAP_T] {
        g.tex_parameter_i32(gl::TEXTURE_2D, k, gl::CLAMP_TO_EDGE as i32)
    }
    Ok(t)
}
unsafe fn attach(
    g: &Context,
    f: gl::Framebuffer,
    t: gl::Texture,
    fmt: u32,
    w: i32,
    h: i32,
) -> bool {
    let depth = fmt == gl::DEPTH_COMPONENT24;
    g.bind_framebuffer(gl::FRAMEBUFFER, Some(f));
    g.bind_texture(gl::TEXTURE_2D, Some(t));
    g.tex_image_2d(
        gl::TEXTURE_2D,
        0,
        fmt as i32,
        w,
        h,
        0,
        match fmt {
            gl::DEPTH_COMPONENT24 => gl::DEPTH_COMPONENT,
            gl::R11F_G11F_B10F => gl::RGB,
            _ => gl::RGBA,
        },
        match fmt {
            gl::DEPTH_COMPONENT24 => gl::UNSIGNED_INT,
            gl::RGBA8 => gl::UNSIGNED_BYTE,
            _ => gl::HALF_FLOAT,
        },
        gl::PixelUnpackData::Slice(None),
    );
    if depth {
        for k in [gl::TEXTURE_MIN_FILTER, gl::TEXTURE_MAG_FILTER] {
            g.tex_parameter_i32(gl::TEXTURE_2D, k, gl::NEAREST as i32)
        }
        g.draw_buffers(&[gl::NONE]);
        g.read_buffer(gl::NONE)
    }
    g.framebuffer_texture_2d(
        gl::FRAMEBUFFER,
        if depth {
            gl::DEPTH_ATTACHMENT
        } else {
            gl::COLOR_ATTACHMENT0
        },
        gl::TEXTURE_2D,
        Some(t),
        0,
    );
    let status = g.check_framebuffer_status(gl::FRAMEBUFFER);
    let ok = g.get_error() == gl::NO_ERROR && status == gl::FRAMEBUFFER_COMPLETE;
    while g.get_error() != gl::NO_ERROR {}
    ok
}
impl Targets {
    pub unsafe fn create(
        g: &Context,
        caps: &Caps,
        requested: usize,
        size: (i32, i32),
    ) -> Result<Self> {
        let (w, h) = size;
        ensure!(
            w > 0 && h > 0 && w.max(h) <= caps.limit,
            "unsupported framebuffer size"
        );
        let tier = if requested == 0 { caps.auto } else { requested };
        let map_size = (8192 >> tier).min(caps.limit);
        let fb = || g.create_framebuffer().map_err(anyhow::Error::msg);
        let rb = || g.create_renderbuffer().map_err(anyhow::Error::msg);
        let hair_size = map_size.clamp(512, 1024);
        let mut targets = Self {
            samples: 0,
            format: gl::RGBA8,
            surface: fb()?,
            surface_depth: texture(g)?,
            locks: fb()?,
            lock_depth: texture(g)?,
            hair: fb()?,
            hair_depth: texture(g)?,
            hair_size,
            bloom: Vec::new(),
            size,
            tier,
            map_size,
            shadow: fb()?,
            depth: texture(g)?,
            scene: fb()?,
            color_rb: None,
            depth_rb: rb()?,
            resolve: None,
            color: texture(g)?,
            output: fb()?,
            ldr: texture(g)?,
        };
        ensure!(
            attach(
                g,
                targets.shadow,
                targets.depth,
                gl::DEPTH_COMPONENT24,
                map_size,
                map_size
            ),
            "depth target"
        );
        ensure!(
            attach(g, targets.output, targets.ldr, gl::RGBA8, w, h),
            "output target"
        );
        ensure!(
            attach(
                g,
                targets.hair,
                targets.hair_depth,
                gl::DEPTH_COMPONENT24,
                hair_size,
                hair_size
            ),
            "hair depth target"
        );
        ensure!(
            attach(
                g,
                targets.locks,
                targets.lock_depth,
                gl::DEPTH_COMPONENT24,
                w,
                h
            ),
            "lock depth"
        );
        ensure!(
            attach(
                g,
                targets.surface,
                targets.surface_depth,
                gl::DEPTH_COMPONENT24,
                w,
                h
            ),
            "camera depth"
        );
        for samples in [8, 4, 2, 0] {
            if samples > [0, 8, 4, 2, 0][tier].min(caps.samples) {
                continue;
            }
            for format in [gl::R11F_G11F_B10F, gl::RGBA16F, gl::RGBA8] {
                #[cfg(target_arch = "wasm32")]
                if !caps.web_formats.contains(&(format, samples)) {
                    continue;
                }
                #[cfg(target_os = "android")]
                if (format == gl::R11F_G11F_B10F && !caps.es_float)
                    || (format == gl::RGBA16F && !caps.es_half)
                {
                    continue;
                }
                if tier == 4 && format != gl::RGBA8 {
                    continue;
                }
                let ok = if samples == 0 {
                    if !attach(g, targets.scene, targets.color, format, w, h) {
                        continue;
                    }
                    g.bind_renderbuffer(gl::RENDERBUFFER, Some(targets.depth_rb));
                    g.renderbuffer_storage(gl::RENDERBUFFER, gl::DEPTH24_STENCIL8, w, h);
                    g.framebuffer_renderbuffer(
                        gl::FRAMEBUFFER,
                        gl::DEPTH_STENCIL_ATTACHMENT,
                        gl::RENDERBUFFER,
                        Some(targets.depth_rb),
                    );
                    let status = g.check_framebuffer_status(gl::FRAMEBUFFER);
                    let complete =
                        g.get_error() == gl::NO_ERROR && status == gl::FRAMEBUFFER_COMPLETE;
                    while g.get_error() != gl::NO_ERROR {}
                    complete
                } else {
                    let resolve = match targets.resolve {
                        Some(f) => f,
                        None => {
                            let f = fb()?;
                            targets.resolve = Some(f);
                            f
                        }
                    };
                    let color_rb = match targets.color_rb {
                        Some(r) => r,
                        None => {
                            let r = rb()?;
                            targets.color_rb = Some(r);
                            r
                        }
                    };
                    if !attach(g, resolve, targets.color, format, w, h) {
                        continue;
                    }
                    g.bind_framebuffer(gl::FRAMEBUFFER, Some(targets.scene));
                    for (b, fmt, point) in [
                        (color_rb, format, gl::COLOR_ATTACHMENT0),
                        (
                            targets.depth_rb,
                            gl::DEPTH24_STENCIL8,
                            gl::DEPTH_STENCIL_ATTACHMENT,
                        ),
                    ] {
                        g.bind_renderbuffer(gl::RENDERBUFFER, Some(b));
                        g.renderbuffer_storage_multisample(gl::RENDERBUFFER, samples, fmt, w, h);
                        g.framebuffer_renderbuffer(
                            gl::FRAMEBUFFER,
                            point,
                            gl::RENDERBUFFER,
                            Some(b),
                        )
                    }
                    let status = g.check_framebuffer_status(gl::FRAMEBUFFER);
                    let complete =
                        g.get_error() == gl::NO_ERROR && status == gl::FRAMEBUFFER_COMPLETE;
                    while g.get_error() != gl::NO_ERROR {}
                    complete
                };
                if ok {
                    eprintln!(
                        "{} {w}x{h} MSAA {samples} format 0x{format:x} shadow {map_size}",
                        QUALITY[tier]
                    );
                    targets.samples = samples;
                    targets.format = format;
                    if format != gl::RGBA8 {
                        for i in 1..=5 {
                            let level = BloomLevel {
                                buffer: fb()?,
                                tex: texture(g)?,
                                w: (w >> i).max(1),
                                h: (h >> i).max(1),
                            };
                            ensure!(
                                attach(g, level.buffer, level.tex, format, level.w, level.h),
                                "bloom level {i}"
                            );
                            targets.bloom.push(level);
                        }
                    }
                    return Ok(targets);
                }
            }
        }
        bail!("no compatible framebuffer")
    }
    pub unsafe fn delete(self, g: &Context) {
        for l in self.bloom {
            g.delete_framebuffer(l.buffer);
            g.delete_texture(l.tex)
        }
        g.delete_texture(self.hair_depth);
        g.delete_texture(self.surface_depth);
        g.delete_framebuffer(self.surface);
        g.delete_texture(self.lock_depth);
        g.delete_framebuffer(self.locks);
        for f in [self.hair, self.shadow, self.scene, self.output] {
            g.delete_framebuffer(f)
        }
        if let Some(resolve) = self.resolve {
            g.delete_framebuffer(resolve);
        }
        for t in [self.depth, self.color, self.ldr] {
            g.delete_texture(t)
        }
        if let Some(color_rb) = self.color_rb {
            g.delete_renderbuffer(color_rb);
        }
        g.delete_renderbuffer(self.depth_rb);
    }
}
