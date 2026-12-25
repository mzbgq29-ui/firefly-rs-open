use crate::{
    core::{
        interaction::Pointers,
        live_app::{Live, Scene},
        motion::{EXPRESSIONS, WIND_LABELS},
        pmx::Model,
    },
    renderer::draw_gl::Renderer,
    Options,
};
use anyhow::{Context, Result};
use glutin::{
    config::ConfigTemplateBuilder,
    context::{ContextApi, ContextAttributesBuilder, GlProfile, PossiblyCurrentContext, Version},
    display::GetGlDisplay,
    prelude::*,
    surface::{Surface, SwapInterval, WindowSurface},
};
use glutin_winit::{DisplayBuilder, GlWindow};
use raw_window_handle::HasWindowHandle;
use std::{
    ffi::CString,
    num::NonZeroU32,
    path::PathBuf,
    time::{Duration, Instant},
};
use winit::{
    application::ApplicationHandler,
    dpi::PhysicalSize,
    event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    keyboard::{KeyCode, PhysicalKey},
    window::{Window, WindowId},
};
pub fn asset(name: &str) -> PathBuf {
    std::env::var_os("FIREFLY_ASSETS")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("assets"))
        .join(name)
}
pub fn model() -> Result<Model> {
    let path = asset("流萤3.0.pmx");
    Model::parse(&std::fs::read(&path).with_context(|| format!("missing {}", path.display()))?)
        .context("流萤3.0.pmx")
}
struct Host {
    renderer: Option<Renderer>,
    ctx: PossiblyCurrentContext,
    surface: Surface<WindowSurface>,
    window: Window,
    live: Live,
    clock: Instant,
    size: (i32, i32),
    quality: usize,
    cursor: Option<(f32, f32)>,
    pointers: Pointers,
    origin: Instant,
    save: bool,
    frames: u32,
}
impl Drop for Host {
    fn drop(&mut self) {
        if let Some(renderer) = self.renderer.take() {
            // SAFETY: `ctx`, `surface`, and `window` drop after `Host::drop`, keeping GL current.
            unsafe { renderer.destroy() };
        }
    }
}
impl Host {
    fn open(events: &ActiveEventLoop, o: &Options) -> Result<Self> {
        let still = o.out.is_some() || o.sequence.is_some();
        let attr = Window::default_attributes()
            .with_title("Firefly")
            .with_visible(!still)
            .with_inner_size(PhysicalSize::new(o.size.0 as u32, o.size.1 as u32));
        let (window, cfg) = DisplayBuilder::new()
            .with_window_attributes(Some(attr))
            .build(events, ConfigTemplateBuilder::new(), |cs| {
                cs.min_by_key(|c| c.num_samples()).expect("no GL config")
            })
            .map_err(|e| anyhow::anyhow!("{e}"))?;
        let window = window.context("missing window")?;
        let display = cfg.display();
        let raw = window.window_handle()?.as_raw();
        let attrs = ContextAttributesBuilder::new()
            .with_profile(GlProfile::Core)
            .with_context_api(ContextApi::OpenGl(Some(Version::new(3, 3))))
            .build(Some(raw));
        let surface_attrs = window.build_surface_attributes(Default::default())?;
        // The window outlives both the surface and the context. Only the event thread issues GL.
        let (ctx, surface, g) = unsafe {
            let es = ContextAttributesBuilder::new()
                .with_context_api(ContextApi::Gles(Some(Version::new(3, 0))))
                .build(Some(raw));
            let base = display
                .create_context(&cfg, &attrs)
                .or_else(|_| display.create_context(&cfg, &es))?;
            let surface = display.create_window_surface(&cfg, &surface_attrs)?;
            let ctx = base.make_current(&surface)?;
            let gl = glow::Context::from_loader_function(|name| {
                display.get_proc_address(&CString::new(name).unwrap())
            });
            (ctx, surface, gl)
        };
        if !still {
            let _ = surface.set_swap_interval(&ctx, SwapInterval::Wait(NonZeroU32::MIN));
        }
        let dim = window.inner_size();
        let size = if still {
            o.size
        } else {
            (dim.width as i32, dim.height as i32)
        };
        let scene = Scene::load(model()?, o.face)?;
        let mut live = Live::new(scene, o.preset);
        if let Some(degrees) = o.azimuth {
            live.target.yaw = -degrees.to_radians()
        }
        live.particles = o.particles;
        live.scene.motion.breeze = o.wind;
        live.scene.lighting = o.lighting;
        let renderer = unsafe {
            Renderer::new(g, &live.scene, size, o.tier, |name| {
                let path = asset(name);
                Ok(image::open(&path)
                    .with_context(|| format!("texture {}", path.display()))?
                    .to_rgba8())
            })?
        };
        let aspect = size.0 as f32 / size.1 as f32;
        for _ in 0..=(o.time * 60.).round() as usize {
            live.advance(1. / 60., aspect);
        }
        let mut host = Self {
            renderer: Some(renderer),
            ctx,
            surface,
            window,
            live,
            clock: Instant::now(),
            size,
            quality: o.tier,
            cursor: None,
            pointers: Pointers::default(),
            origin: Instant::now(),
            save: false,
            frames: 0,
        };
        if let Some(dir) = &o.sequence {
            std::fs::create_dir_all(dir)?;
            let workers = std::thread::available_parallelism()
                .map_or(2, std::num::NonZeroUsize::get)
                .clamp(1, 8);
            let (tx, rx) =
                std::sync::mpsc::sync_channel::<(PathBuf, image::RgbaImage)>(workers * 2);
            let rx = std::sync::Arc::new(std::sync::Mutex::new(rx));
            let first_err = std::sync::Mutex::new(None::<anyhow::Error>);
            let mut render_err = Ok(());
            std::thread::scope(|s| {
                for _ in 0..workers {
                    let rx = std::sync::Arc::clone(&rx);
                    let first_err = &first_err;
                    s.spawn(move || loop {
                        let item = rx.lock().ok().and_then(|r| r.recv().ok());
                        let Some((path, mut img)) = item else { break };
                        image::imageops::flip_vertical_in_place(&mut img);
                        if let Err(e) = img.save(&path) {
                            if let Ok(mut slot) = first_err.lock() {
                                slot.get_or_insert_with(|| anyhow::Error::from(e));
                            }
                            break;
                        }
                        eprintln!("saved {}", path.display());
                    });
                }
                // Reproduce the same fixed-step history for every shard, without drawing skipped frames.
                let mut tick = -180_i64;
                for i in 0..o.end.unwrap_or(o.frames) {
                    let last = i64::from(i) * 60 / i64::from(o.fps);
                    while tick <= last {
                        let phase = (tick as f64 * f64::from(o.fps) / (60. * f64::from(o.frames)))
                            .rem_euclid(1.) as f32;
                        host.live.cycle_tick(phase, aspect);
                        tick += 1;
                    }
                    if i < o.start {
                        continue;
                    }
                    let view = host.live.cycle_view(i as f32 / o.frames as f32, aspect);
                    let renderer = host.renderer.as_mut().unwrap();
                    let frame_res = unsafe {
                        renderer
                            .frame(&host.live.scene, &view, true, host.live.particles, false)
                            .and_then(|()| renderer.read_rgba())
                    };
                    match frame_res {
                        Ok(img) => {
                            if tx
                                .send((dir.join(format!("frame_{i:04}.png")), img))
                                .is_err()
                            {
                                break;
                            }
                        }
                        Err(e) => {
                            render_err = Err(e);
                            break;
                        }
                    }
                }
                drop(tx);
            });
            render_err?;
            if let Some(e) = first_err.into_inner().ok().flatten() {
                return Err(e);
            }
        }
        if let Some(path) = &o.out {
            host.draw(false)?;
            unsafe { host.renderer.as_ref().unwrap().save(path)? }
        }
        Ok(host)
    }
    fn draw(&mut self, present: bool) -> Result<()> {
        let now = Instant::now();
        let dt = if present {
            (now - self.clock).as_secs_f32().min(0.2)
        } else {
            0.
        };
        self.clock = now;
        let v = self
            .live
            .advance(dt, self.size.0 as f32 / self.size.1 as f32);
        let renderer = self.renderer.as_mut().unwrap();
        unsafe {
            renderer.frame(
                &self.live.scene,
                &v,
                self.live.pose_dirty,
                self.live.particles,
                present,
            )?;
            if self.save {
                let file = format!("renders/frame_{:08}.png", self.frames);
                renderer.save(file.as_ref())?;
                self.save = false
            }
        }
        self.live.pose_dirty = false;
        if present {
            self.surface.swap_buffers(&self.ctx)?
        }
        self.frames += 1;
        Ok(())
    }
    fn key(&mut self, k: KeyCode) -> Result<()> {
        use KeyCode::*;
        let l = &mut self.live;
        if let Some(i) = [F1, F2, F3, F4].iter().position(|&x| x == k) {
            l.preset(i);
            return Ok(());
        }
        if let Some(i) = [F5, F6, F7, F8].iter().position(|&x| x == k) {
            self.quality = i + 1;
            unsafe {
                self.renderer
                    .as_mut()
                    .unwrap()
                    .resize(self.size, self.quality)?
            }
            return Ok(());
        }
        if let Some(i) = [Digit1, Digit2, Digit3, Digit4, Digit5, Digit6]
            .iter()
            .position(|&x| x == k)
        {
            l.apply_command("face", i);
        }
        match k {
            KeyR | Home | Digit0 => {
                l.preset(0);
                return Ok(());
            }
            KeyT => l.follow = !l.follow,
            KeyC => {
                l.apply_command("light", (l.scene.lighting + 1) % 3);
            }
            KeyE => {
                l.apply_command("motes", 0);
            }
            KeyS => self.save = true,
            Space | KeyP => {
                l.apply_command("pause", 0);
            }
            KeyV => {
                l.apply_command("wind", (l.scene.motion.breeze + 1) % 3);
            }
            KeyL => {
                l.apply_command("look", 0);
            }
            KeyA => {
                l.apply_command("auto", 0);
            }
            KeyB => {
                l.apply_command("blink", 0);
            }
            KeyM => {
                l.apply_command("vowel", 0);
            }
            KeyZ => self.window.set_decorations(!self.window.is_decorated()),
            _ => (),
        }
        let a = &l.scene.motion;
        self.window.set_title(&format!(
            "Firefly  |  {}  ·  {}  |  {}",
            EXPRESSIONS[a.face],
            WIND_LABELS[a.breeze],
            if l.paused { "Paused" } else { "Live" }
        ));
        Ok(())
    }
    fn event(&mut self, e: WindowEvent) -> Result<()> {
        let dims = glam::vec2(self.size.0 as f32, self.size.1 as f32);
        let ms = self.origin.elapsed().as_secs_f64() * 1000.;
        match e {
            WindowEvent::Resized(dim) if dim.width > 0 && dim.height > 0 => {
                self.window.resize_surface(&self.surface, &self.ctx);
                let size = (dim.width as i32, dim.height as i32);
                if size != self.size {
                    self.size = size;
                    unsafe { self.renderer.as_mut().unwrap().resize(size, self.quality)? }
                }
            }
            WindowEvent::RedrawRequested => self.draw(true)?,

            WindowEvent::KeyboardInput { event, .. }
                if !event.repeat && event.state == ElementState::Pressed =>
            {
                if let PhysicalKey::Code(code) = event.physical_key {
                    self.key(code)?
                }
            }
            WindowEvent::MouseInput { button, state, .. } => {
                if let Some((x, y)) = self.cursor {
                    let at = glam::vec2(x, y);
                    if state == ElementState::Pressed {
                        self.pointers.down(-1, at, ms, button != MouseButton::Left)
                    } else {
                        self.pointers.up(&mut self.live, -1, at, ms, dims);
                    }
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                let at = glam::vec2(position.x as f32, position.y as f32);
                self.cursor = Some((at.x, at.y));
                self.pointers.moved(&mut self.live, -1, at, dims)
            }
            WindowEvent::CursorLeft { .. } => {
                self.cursor = None;
                self.pointers.cancel(-1)
            }
            WindowEvent::Touch(touch) => {
                use winit::event::TouchPhase::*;
                let at = glam::vec2(touch.location.x as f32, touch.location.y as f32);
                let id = touch.id as i32;
                match touch.phase {
                    Started => self.pointers.down(id, at, ms, false),
                    Moved => self.pointers.moved(&mut self.live, id, at, dims),
                    Ended => {
                        self.pointers.up(&mut self.live, id, at, ms, dims);
                    }
                    Cancelled => self.pointers.cancel(id),
                }
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let n = match delta {
                    MouseScrollDelta::LineDelta(_, y) => y,
                    MouseScrollDelta::PixelDelta(d) => d.y as f32 / 70.,
                };
                let s = &mut self.live.target.span;
                *s = (*s * (-0.115 * n).exp()).clamp(1.5, 60.)
            }
            _ => (),
        }
        Ok(())
    }
}
struct App {
    host: Option<Host>,
    opts: Options,
    error: Option<anyhow::Error>,
}
impl ApplicationHandler for App {
    fn resumed(&mut self, events: &ActiveEventLoop) {
        if self.host.is_some() {
            return;
        }
        match Host::open(events, &self.opts) {
            Ok(host) => {
                self.host = Some(host);
                if self.opts.out.is_some() || self.opts.sequence.is_some() {
                    events.exit()
                }
            }
            Err(e) => {
                self.error = Some(e);
                events.exit()
            }
        }
    }
    fn window_event(&mut self, events: &ActiveEventLoop, _: WindowId, e: WindowEvent) {
        if self.opts.out.is_some() || self.opts.sequence.is_some() {
            return;
        }
        if matches!(&e, WindowEvent::CloseRequested)
            || matches!(&e,WindowEvent::KeyboardInput{event,..} if event.physical_key==KeyCode::Escape)
        {
            events.exit();
            return;
        }
        if let Some(h) = &mut self.host {
            let redraw = matches!(&e, WindowEvent::RedrawRequested);
            if let Err(err) = h.event(e) {
                self.error = Some(err);
                events.exit()
            }
            if self.opts.smoke && redraw {
                let change = match h.frames {
                    1 => h.key(KeyCode::KeyC).and_then(|_| h.key(KeyCode::F7)),
                    2 => h.key(KeyCode::KeyC).and_then(|_| h.key(KeyCode::F6)),
                    3 => h.key(KeyCode::F5),
                    4 => h.key(KeyCode::Space).and_then(|_| h.key(KeyCode::F4)),
                    _ => {
                        events.exit();
                        return;
                    }
                };
                if let Err(err) = change {
                    self.error = Some(err);
                    events.exit()
                }
            }
        }
    }
    fn about_to_wait(&mut self, events: &ActiveEventLoop) {
        if let Some(h) = &self.host {
            events.set_control_flow(ControlFlow::WaitUntil(
                Instant::now() + Duration::from_millis(if h.live.paused { 16 } else { 1 }),
            ));
            h.window.request_redraw()
        }
    }
}
pub fn run(opts: Options) -> Result<()> {
    let events = EventLoop::new()?;
    let mut app = App {
        host: None,
        opts,
        error: None,
    };
    events.run_app(&mut app)?;
    if let Some(e) = app.error {
        Err(e)
    } else {
        Ok(())
    }
}
