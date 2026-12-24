use crate::{
    core::{
        interaction::{Pointers, LINES},
        live_app::{Live, Scene},
        motion::{GESTURES, MOODS},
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
pub fn models() -> Result<Vec<Model>> {
    ["流萤3.0.pmx", "萨姆变身器.pmx", "武器.pmx"]
        .into_iter()
        .map(|name| {
            let path = asset(name);
            Model::parse(
                &std::fs::read(&path).with_context(|| format!("missing {}", path.display()))?,
            )
            .context(name)
        })
        .collect()
}
struct Host {
    renderer: Renderer,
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
    caption: Option<Instant>,
    expression: usize,
    shift: bool,
    selection: usize,
    save: bool,
    frames: u32,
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
        let scene = Scene::load(models()?, o.mood, o.prop, o.gesture)?;
        let mut live = Live::new(scene, o.preset);
        if let Some(degrees) = o.azimuth {
            live.target.yaw = -degrees.to_radians()
        }
        live.particles = o.particles;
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
            renderer,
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
            caption: None,
            expression: 0,
            shift: false,
            selection: o.gesture,
            save: false,
            frames: 0,
        };
        if let Some(dir) = &o.sequence {
            std::fs::create_dir_all(dir)?;
            // Reproduce the same fixed-step history for every shard, without drawing skipped frames.
            let mut tick = if o.action { 1 } else { -180_i64 };
            for i in 0..o.end.unwrap_or(o.frames) {
                let last = i64::from(i) * 60 / i64::from(o.fps);
                while tick <= last {
                    if o.action {
                        host.live.advance(1. / 60., aspect);
                    } else {
                        let phase = (tick as f64 * f64::from(o.fps) / (60. * f64::from(o.frames)))
                            .rem_euclid(1.) as f32;
                        host.live.cycle_tick(phase, aspect);
                    }
                    tick += 1;
                }
                if i < o.start {
                    continue;
                }
                let view = if o.action {
                    host.live.advance(0., aspect)
                } else {
                    host.live.cycle_view(i as f32 / o.frames as f32, aspect)
                };
                unsafe {
                    host.renderer.frame(
                        &host.live.scene,
                        &view,
                        true,
                        host.live.particles,
                        false,
                    )?;
                    host.renderer.save(&dir.join(format!("frame_{i:04}.png")))?;
                }
            }
        }
        if let Some(path) = &o.out {
            host.draw(false)?;
            unsafe { host.renderer.save(path)? }
        }
        Ok(host)
    }
    fn draw(&mut self, present: bool) -> Result<()> {
        let now = Instant::now();
        if self.caption.is_some_and(|until| now >= until) {
            self.caption = None;
            self.window.set_title("Firefly");
        }
        let dt = if present {
            (now - self.clock).as_secs_f32().min(0.2)
        } else {
            0.
        };
        self.clock = now;
        let v = self
            .live
            .advance(dt, self.size.0 as f32 / self.size.1 as f32);
        unsafe {
            self.renderer.frame(
                &self.live.scene,
                &v,
                self.live.pose_dirty,
                self.live.particles,
                present,
            )?;
            if self.save {
                let file = format!("renders/frame_{:08}.png", self.frames);
                self.renderer.save(file.as_ref())?;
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
        let a = &mut l.scene.motion;
        if let Some(i) = [F1, F2, F3, F4].iter().position(|&x| x == k) {
            l.preset(i);
            return Ok(());
        }
        if let Some(i) = [F5, F6, F7, F8].iter().position(|&x| x == k) {
            self.quality = i + 1;
            unsafe { self.renderer.resize(self.size, self.quality)? }
            return Ok(());
        }
        if let Some(i) = [Digit1, Digit2, Digit3, Digit4, Digit5, Digit6, Digit7]
            .iter()
            .position(|&x| x == k)
        {
            a.mood = i;
            a.eyes.face = 0;
            if a.prop == 0 {
                a.play([0, 2, 1, 4, 2, 2, 3][i], false)
            }
        }
        match k {
            KeyR | Home | Digit0 => {
                l.preset(0);
                return Ok(());
            }
            KeyT => l.follow = !l.follow,
            KeyC => {
                l.scene.lighting = (l.scene.lighting + 1) % 3;
            }
            KeyE => l.particles = !l.particles,
            KeyS => self.save = true,
            Space | KeyP => l.paused = !l.paused,
            KeyW => {
                a.prop = (a.prop + 1) % 3;
                a.play(a.rest(), true);
                l.pose_dirty = true
            }
            ArrowLeft => self.selection = (self.selection + GESTURES.len() - 1) % GESTURES.len(),
            ArrowRight => self.selection = (self.selection + 1) % GESTURES.len(),
            KeyG | Enter | NumpadEnter => {
                a.perform(self.selection, self.shift);
                l.paused = false;
                self.say(LINES[self.selection]);
                return Ok(());
            }
            KeyV => a.breeze = (a.breeze + 1) % 3,
            KeyY => {
                a.expression(self.expression);
                self.expression = (self.expression + 1) % 6
            }
            KeyZ => self.window.set_decorations(!self.window.is_decorated()),
            KeyI | KeyU | KeyX => a.play(a.rest(), true),
            KeyH => a.hand = !a.hand,
            KeyJ => a.forearm = !a.forearm,
            KeyL => a.eyes.look = !a.eyes.look,
            KeyA => a.eyes.auto = !a.eyes.auto,
            KeyB => a.eyes.manual = a.t,
            KeyK => a.eyes.squeeze = !a.eyes.squeeze,
            KeyO => a.eyes.micro = !a.eyes.micro,
            KeyF => a.eyes.face = (a.eyes.face + 1) % 15,
            KeyM => a.eyes.vowel = (a.eyes.vowel + 1) % 6,
            _ => (),
        }
        self.window.set_title(&format!(
            "Firefly  |  {}  ·  {}  |  {}",
            MOODS[a.mood],
            GESTURES[self.selection],
            if l.paused { "Paused" } else { "Live" }
        ));
        Ok(())
    }
    fn say(&mut self, line: &str) {
        self.window.set_title(&format!("流萤 · {line}"));
        self.caption = Some(Instant::now() + Duration::from_secs(3));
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
                    unsafe { self.renderer.resize(size, self.quality)? }
                }
            }
            WindowEvent::RedrawRequested => self.draw(true)?,
            WindowEvent::ModifiersChanged(m) => self.shift = m.state().shift_key(),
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
                    } else if let Some(line) = self.pointers.up(&mut self.live, -1, at, ms, dims) {
                        self.say(line)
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
                        if let Some(line) = self.pointers.up(&mut self.live, id, at, ms, dims) {
                            self.say(line)
                        }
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
