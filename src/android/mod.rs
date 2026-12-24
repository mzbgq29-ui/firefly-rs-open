//! Native Android OpenGL ES 3.0 host driven directly from Rust via JNI.
//! Every GL and simulation call executes on GLSurfaceView's GLThread.
use crate::{
    core::{
        interaction::Pointers,
        live_app::{Live, Scene},
        motion::EXPRESSIONS,
        pmx::Model,
    },
    renderer::draw_gl::Renderer,
};
use anyhow::{anyhow, Context, Result};
use glam::vec2;
use std::{
    ffi::{c_char, c_int, c_void, CStr, CString},
    panic::{catch_unwind, AssertUnwindSafe},
    path::{Path, PathBuf},
    ptr,
    sync::{Mutex, OnceLock},
    time::Instant,
};

type JniEnv = *mut *const *const c_void;
type JObject = *mut c_void;
type JString = *mut c_void;

// Standard JNI JNINativeInterface table indices (verified against NDK <jni.h> in CI).
const JNI_NEW_STRING_UTF: usize = 167;
const JNI_GET_STRING_UTF_CHARS: usize = 169;
const JNI_RELEASE_STRING_UTF_CHARS: usize = 170;

type NewStringUtfFn = unsafe extern "C" fn(JniEnv, *const c_char) -> JString;
type GetStringUtfCharsFn = unsafe extern "C" fn(JniEnv, JString, *mut u8) -> *const c_char;
type ReleaseStringUtfCharsFn = unsafe extern "C" fn(JniEnv, JString, *const c_char);

#[link(name = "EGL")]
extern "C" {
    fn eglGetProcAddress(procname: *const c_char) -> *const c_void;
}
#[link(name = "dl")]
extern "C" {
    fn dlopen(filename: *const c_char, flags: c_int) -> *mut c_void;
    fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *const c_void;
}
#[link(name = "log")]
extern "C" {
    fn __android_log_write(prio: c_int, tag: *const c_char, text: *const c_char) -> c_int;
}

const LOG_INFO: c_int = 4;
const LOG_ERROR: c_int = 6;
const RTLD_LAZY: c_int = 1;

fn log(prio: c_int, msg: &str) {
    if let Ok(text) = CString::new(msg.replace('\0', " ")) {
        unsafe {
            __android_log_write(prio, c"FireflyRS".as_ptr(), text.as_ptr());
        }
    }
}

unsafe fn jni_to_string(env: JniEnv, s: JString) -> Result<String> {
    if env.is_null() || s.is_null() {
        return Err(anyhow!("null JNI string"));
    }
    let table = *env;
    let get = std::mem::transmute::<*const c_void, GetStringUtfCharsFn>(
        *table.add(JNI_GET_STRING_UTF_CHARS),
    );
    let release = std::mem::transmute::<*const c_void, ReleaseStringUtfCharsFn>(
        *table.add(JNI_RELEASE_STRING_UTF_CHARS),
    );
    let ptr = get(env, s, ptr::null_mut());
    if ptr.is_null() {
        return Err(anyhow!("GetStringUTFChars returned null"));
    }
    let out = CStr::from_ptr(ptr).to_string_lossy().into_owned();
    release(env, s, ptr);
    Ok(out)
}

unsafe fn string_to_jni(env: JniEnv, text: &str) -> JString {
    if env.is_null() {
        return ptr::null_mut();
    }
    // JNI NewStringUTF expects Modified UTF-8; keep ASCII and BMP characters safe.
    let clean: String = text
        .chars()
        .filter(|&c| c != '\0' && (c as u32) <= 0xFFFF)
        .collect();
    let Ok(cstr) = CString::new(clean) else {
        return ptr::null_mut();
    };
    let table = *env;
    let new_str =
        std::mem::transmute::<*const c_void, NewStringUtfFn>(*table.add(JNI_NEW_STRING_UTF));
    new_str(env, cstr.as_ptr())
}

fn load_gl_context() -> glow::Context {
    unsafe {
        let gles = dlopen(c"libGLESv3.so".as_ptr(), RTLD_LAZY);
        glow::Context::from_loader_function(move |name| {
            let Ok(cstr) = CString::new(name) else {
                return ptr::null();
            };
            let proc = eglGetProcAddress(cstr.as_ptr());
            if !proc.is_null() {
                return proc;
            }
            if !gles.is_null() {
                let sym = dlsym(gles, cstr.as_ptr());
                if !sym.is_null() {
                    return sym;
                }
            }
            dlsym(ptr::null_mut(), cstr.as_ptr())
        })
    }
}

fn scaled_resolution(w: i32, h: i32) -> (i32, i32) {
    let wf = w.max(1) as f64;
    let hf = h.max(1) as f64;
    let scale = 1.0_f64
        .min((2_200_000.0 / (wf * hf)).sqrt())
        .min(3072.0 / wf.max(hf));
    (
        (wf * scale).round().max(1.0) as i32,
        (hf * scale).round().max(1.0) as i32,
    )
}

struct AndroidApp {
    assets_dir: PathBuf,
    live: Live,
    renderer: Option<Renderer>,
    pointers: Pointers,
    surface_size: (i32, i32),
    render_size: (i32, i32),
    preset: usize,
    tier: usize,
    last_frame: Option<Instant>,
}

// GLSurfaceView serializes all Renderer callbacks and queued events onto one GLThread.
struct GlState(Option<AndroidApp>);
unsafe impl Send for GlState {}

fn global_state() -> &'static Mutex<GlState> {
    static STATE: OnceLock<Mutex<GlState>> = OnceLock::new();
    STATE.get_or_init(|| Mutex::new(GlState(None)))
}

impl AndroidApp {
    fn open(assets_dir: PathBuf) -> Result<Self> {
        let pmx_path = assets_dir.join("流萤3.0.pmx");
        let bytes = std::fs::read(&pmx_path)
            .with_context(|| format!("无法读取模型 {}", pmx_path.display()))?;
        let model = Model::parse(&bytes).context("解析流萤3.0.pmx失败")?;
        let scene = Scene::load(model, 0)?;
        let mut live = Live::new(scene, 0);
        live.advance(1. / 60., 9. / 16.);
        Ok(Self {
            assets_dir,
            live,
            renderer: None,
            pointers: Pointers::default(),
            surface_size: (1, 1),
            render_size: (1, 1),
            preset: 0,
            tier: 0,
            last_frame: None,
        })
    }

    fn ensure_renderer(&mut self, width: i32, height: i32) -> Result<()> {
        let surface = (width.max(1), height.max(1));
        let render = scaled_resolution(surface.0, surface.1);
        self.surface_size = surface;
        if let Some(renderer) = self.renderer.as_mut() {
            if render != self.render_size {
                unsafe {
                    renderer.resize(render, self.tier)?;
                }
                self.render_size = render;
            }
            renderer.set_present_size(surface);
            return Ok(());
        }
        let gl = load_gl_context();
        let dir = self.assets_dir.clone();
        let mut renderer = unsafe {
            Renderer::new(gl, &self.live.scene, render, self.tier, move |name| {
                let path = dir.join(name);
                Ok(image::open(&path)
                    .with_context(|| format!("读取贴图失败 {}", path.display()))?
                    .to_rgba8())
            })?
        };
        renderer.set_present_size(surface);
        log(
            LOG_INFO,
            &format!(
                "OpenGL ES 3.0 ready {}x{} (render {}x{}) · {}",
                surface.0,
                surface.1,
                render.0,
                render.1,
                renderer.profile()
            ),
        );
        self.render_size = render;
        self.live.pose_dirty = true;
        self.renderer = Some(renderer);
        Ok(())
    }

    fn draw(&mut self) -> Result<()> {
        let Some(renderer) = self.renderer.as_mut() else {
            return Ok(());
        };
        let now = Instant::now();
        let dt = self
            .last_frame
            .replace(now)
            .map_or(1. / 60., |prev| (now - prev).as_secs_f32().clamp(0., 0.1));
        let aspect = self.render_size.0 as f32 / self.render_size.1.max(1) as f32;
        let view = self.live.advance(dt, aspect);
        unsafe {
            renderer.frame(
                &self.live.scene,
                &view,
                self.live.pose_dirty,
                self.live.particles,
                true,
            )?;
        }
        self.live.pose_dirty = false;
        Ok(())
    }

    fn state_string(&self) -> String {
        let m = &self.live.scene.motion;
        let profile = self
            .renderer
            .as_ref()
            .map_or_else(|| "OpenGL ES 3.0".to_string(), Renderer::profile);
        format!(
            "{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}",
            self.preset,
            self.live.scene.lighting,
            m.face,
            m.breeze,
            self.tier,
            m.eyes.vowel,
            u8::from(m.eyes.look),
            u8::from(m.eyes.auto),
            u8::from(self.live.particles),
            u8::from(self.live.paused),
            profile
        )
    }

    fn command(&mut self, cmd: &str) -> Result<String> {
        let (key, n) = cmd.split_at(cmd.find(|c: char| c.is_ascii_digit()).unwrap_or(cmd.len()));
        let i = n.parse::<usize>().unwrap_or(0);
        let l = &mut self.live;
        let a = &mut l.scene.motion;
        match key {
            "face" if i < EXPRESSIONS.len() => {
                a.face = i;
                l.paused = false;
            }
            "wind" if i < 3 => {
                a.breeze = i;
                l.paused = false;
            }
            "light" if i < 3 => l.scene.lighting = i,
            "cam" | "reset" if i < 4 => {
                self.preset = i;
                l.preset(i);
            }
            "quality" if i < 5 => {
                self.tier = i;
                if let Some(renderer) = self.renderer.as_mut() {
                    unsafe {
                        renderer.resize(self.render_size, i)?;
                    }
                    renderer.set_present_size(self.surface_size);
                }
            }
            "auto" => a.eyes.auto = !a.eyes.auto,
            "look" => a.eyes.look = !a.eyes.look,
            "motes" => l.particles = !l.particles,
            "vowel" => {
                a.eyes.vowel = (a.eyes.vowel + 1) % 6;
                l.paused = false;
            }
            "blink" => {
                a.eyes.manual = a.t;
                l.paused = false;
            }
            "pause" => l.paused = !l.paused,
            "state" => (),
            _ => (),
        }
        Ok(self.state_string())
    }
}

fn finish_result(env: JniEnv, res: Result<String>) -> JString {
    match res {
        Ok(ok) => unsafe { string_to_jni(env, &ok) },
        Err(e) => {
            let msg = format!("ERR:{e:#}");
            log(LOG_ERROR, &msg);
            unsafe { string_to_jni(env, &msg) }
        }
    }
}

/// # Safety
/// Called by the Android ART runtime on the GLSurfaceView GLThread.
#[no_mangle]
pub unsafe extern "C" fn Java_com_firefly_viewer_FireflyNative_nativeSurfaceCreated(
    env: JniEnv,
    _class: JObject,
    assets_dir: JString,
) -> JString {
    let result = catch_unwind(AssertUnwindSafe(|| -> Result<String> {
        let dir = PathBuf::from(unsafe { jni_to_string(env, assets_dir)? });
        let mut guard = global_state()
            .lock()
            .map_err(|_| anyhow!("state mutex poisoned"))?;
        if let Some(app) = guard.0.as_mut() {
            // EGL context was recreated by Android; keep character pose and drop stale GL handle.
            app.assets_dir = dir;
            app.renderer = None;
            app.last_frame = None;
            app.pointers = Pointers::default();
            app.live.pose_dirty = true;
        } else {
            guard.0 = Some(AndroidApp::open(dir)?);
        }
        Ok(String::new())
    }));
    match result {
        Ok(res) => finish_result(env, res),
        Err(_) => finish_result(env, Err(anyhow!("Rust panic in nativeSurfaceCreated"))),
    }
}

/// # Safety
/// Called by the Android ART runtime on the GLSurfaceView GLThread.
#[no_mangle]
pub unsafe extern "C" fn Java_com_firefly_viewer_FireflyNative_nativeSurfaceChanged(
    env: JniEnv,
    _class: JObject,
    width: c_int,
    height: c_int,
) -> JString {
    let result = catch_unwind(AssertUnwindSafe(|| -> Result<String> {
        let mut guard = global_state()
            .lock()
            .map_err(|_| anyhow!("state mutex poisoned"))?;
        let app = guard
            .0
            .as_mut()
            .ok_or_else(|| anyhow!("app not initialized"))?;
        app.ensure_renderer(width, height)?;
        Ok(app.state_string())
    }));
    match result {
        Ok(res) => finish_result(env, res),
        Err(_) => finish_result(env, Err(anyhow!("Rust panic in nativeSurfaceChanged"))),
    }
}

/// # Safety
/// Called by the Android ART runtime on the GLSurfaceView GLThread.
#[no_mangle]
pub unsafe extern "C" fn Java_com_firefly_viewer_FireflyNative_nativeDrawFrame(
    env: JniEnv,
    _class: JObject,
) -> JString {
    let result = catch_unwind(AssertUnwindSafe(|| -> Result<()> {
        let mut guard = global_state()
            .lock()
            .map_err(|_| anyhow!("state mutex poisoned"))?;
        if let Some(app) = guard.0.as_mut() {
            app.draw()?;
        }
        Ok(())
    }));
    match result {
        Ok(Ok(())) => ptr::null_mut(),
        Ok(Err(e)) => finish_result(env, Err(e)),
        Err(_) => finish_result(env, Err(anyhow!("Rust panic in nativeDrawFrame"))),
    }
}

/// # Safety
/// Called by the Android ART runtime on the GLSurfaceView GLThread.
#[no_mangle]
#[allow(clippy::too_many_arguments)]
pub unsafe extern "C" fn Java_com_firefly_viewer_FireflyNative_nativePointer(
    _env: JniEnv,
    _class: JObject,
    action: c_int,
    id: c_int,
    x: f32,
    y: f32,
    ms: f64,
    width: f32,
    height: f32,
) -> c_int {
    let result = catch_unwind(AssertUnwindSafe(|| -> c_int {
        let Ok(mut guard) = global_state().lock() else {
            return 0;
        };
        let Some(app) = guard.0.as_mut() else {
            return 0;
        };
        let pos = vec2(x, y);
        let dims = vec2(width.max(1.0), height.max(1.0));
        match action {
            0 => {
                app.pointers.down(id, pos, ms, false);
                0
            }
            1 => {
                app.pointers.moved(&mut app.live, id, pos, dims);
                0
            }
            2 => c_int::from(app.pointers.up(&mut app.live, id, pos, ms, dims).is_some()),
            _ => {
                app.pointers.cancel(id);
                0
            }
        }
    }));
    result.unwrap_or(0)
}

/// # Safety
/// Called by the Android ART runtime on the GLSurfaceView GLThread.
#[no_mangle]
pub unsafe extern "C" fn Java_com_firefly_viewer_FireflyNative_nativeCommand(
    env: JniEnv,
    _class: JObject,
    cmd: JString,
) -> JString {
    let result = catch_unwind(AssertUnwindSafe(|| -> Result<String> {
        let text = unsafe { jni_to_string(env, cmd)? };
        let mut guard = global_state()
            .lock()
            .map_err(|_| anyhow!("state mutex poisoned"))?;
        let app = guard
            .0
            .as_mut()
            .ok_or_else(|| anyhow!("app not initialized"))?;
        app.command(&text)
    }));
    match result {
        Ok(res) => finish_result(env, res),
        Err(_) => finish_result(env, Err(anyhow!("Rust panic in nativeCommand"))),
    }
}

/// # Safety
/// Called by the Android ART runtime on the GLSurfaceView GLThread.
#[no_mangle]
pub unsafe extern "C" fn Java_com_firefly_viewer_FireflyNative_nativeSavePhoto(
    env: JniEnv,
    _class: JObject,
    path: JString,
) -> JString {
    let result = catch_unwind(AssertUnwindSafe(|| -> Result<String> {
        let target = unsafe { jni_to_string(env, path)? };
        let guard = global_state()
            .lock()
            .map_err(|_| anyhow!("state mutex poisoned"))?;
        let app = guard
            .0
            .as_ref()
            .ok_or_else(|| anyhow!("app not initialized"))?;
        let renderer = app
            .renderer
            .as_ref()
            .ok_or_else(|| anyhow!("renderer not ready"))?;
        unsafe {
            renderer.save(Path::new(&target))?;
        }
        Ok(String::new())
    }));
    match result {
        Ok(res) => finish_result(env, res),
        Err(_) => finish_result(env, Err(anyhow!("Rust panic in nativeSavePhoto"))),
    }
}

/// # Safety
/// Called by the Android ART runtime on the GLSurfaceView GLThread.
#[no_mangle]
pub unsafe extern "C" fn Java_com_firefly_viewer_FireflyNative_nativePause(
    _env: JniEnv,
    _class: JObject,
) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        if let Ok(mut guard) = global_state().lock() {
            if let Some(app) = guard.0.as_mut() {
                app.last_frame = None;
                app.pointers = Pointers::default();
            }
        }
    }));
}
