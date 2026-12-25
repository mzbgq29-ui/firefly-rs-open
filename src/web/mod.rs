//! Browser host. All DOM events, loading and animation stay on the browser thread.
mod controls;
use crate::{
    core::{
        live_app::{clamped_render_size, Live, Scene},
        pmx::Model,
    },
    renderer::draw_gl::Renderer,
};
use controls::Controls;
use js_sys::{Object, Reflect, Uint8Array};
use std::{cell::RefCell, collections::HashMap, rc::Rc};
use wasm_bindgen::{prelude::*, JsCast};
use wasm_bindgen_futures::JsFuture;
use web_sys::{
    Blob, Document, Element, HtmlCanvasElement, ImageBitmap, Response, WebGl2RenderingContext,
    Window,
};

type Result<T> = std::result::Result<T, JsValue>;
fn message(e: impl std::fmt::Display) -> JsValue {
    JsValue::from_str(&e.to_string())
}
fn node(doc: &Document, id: &str) -> Result<Element> {
    doc.get_element_by_id(id)
        .ok_or_else(|| message(format!("missing #{id}")))
}
fn fail(doc: &Document, e: &JsValue) {
    web_sys::console::error_1(e);
    if let Ok(status) = node(doc, "loading") {
        status.set_class_name("error");
        status.set_text_content(Some(&format!(
            "加载失败 · {}",
            e.as_string().unwrap_or_else(|| format!("{e:?}"))
        )));
    }
}
async fn read_response(request: js_sys::Promise, name: &str) -> Result<Vec<u8>> {
    let r = JsFuture::from(request).await?.dyn_into::<Response>()?;
    if !r.ok() {
        return Err(message(format!("{name} HTTP {}", r.status())));
    }
    Ok(Uint8Array::new(&JsFuture::from(r.array_buffer()?).await?).to_vec())
}
async fn read_bitmap(window: &Window, request: js_sys::Promise, name: &str) -> Result<ImageBitmap> {
    let r = JsFuture::from(request).await?.dyn_into::<Response>()?;
    if !r.ok() {
        return Err(message(format!("{name} HTTP {}", r.status())));
    }
    let blob = JsFuture::from(r.blob()?).await?.dyn_into::<Blob>()?;
    let opts = Object::new();
    Reflect::set(&opts, &"premultiplyAlpha".into(), &"none".into())?;
    Reflect::set(&opts, &"colorSpaceConversion".into(), &"none".into())?;
    let promise = window
        .create_image_bitmap_with_blob_and_image_bitmap_options(&blob, opts.unchecked_ref())?;
    JsFuture::from(promise).await?.dyn_into::<ImageBitmap>()
}
struct Player {
    window: Window,
    document: Document,
    canvas: HtmlCanvasElement,
    live: Live,
    renderer: Renderer,
    controls: Controls,
    size: (i32, i32),
    last: Option<f64>,
    frames: u32,
    web: WebGl2RenderingContext,
    pending: Option<web_sys::WebGlSync>,
}
fn resolution(window: &Window, canvas: &HtmlCanvasElement) -> (i32, i32) {
    clamped_render_size(
        canvas.client_width() as f64,
        canvas.client_height() as f64,
        window.device_pixel_ratio().min(2.),
        2_100_000.,
        3072.,
    )
}
impl Player {
    fn frame(&mut self, now: f64) -> Result<()> {
        // Backpressure: do not submit more skinning, shadows and MSAA while the
        // previous WebGL frame is still queued. Poll without blocking browser input.
        if let Some(sync) = self.pending.take() {
            match self.web.client_wait_sync_with_u32(&sync, 0, 0) {
                glow::TIMEOUT_EXPIRED => {
                    self.pending = Some(sync);
                    return Ok(());
                }
                glow::WAIT_FAILED => {
                    self.web.delete_sync(Some(&sync));
                    return Err(message("WebGL fence failed"));
                }
                _ => self.web.delete_sync(Some(&sync)),
            }
        }
        let dt = self
            .last
            .replace(now)
            .map_or(1. / 60., |t| ((now - t) * 0.001).clamp(0., 0.125) as f32);
        let size = resolution(&self.window, &self.canvas);
        if size != self.size {
            self.canvas.set_width(size.0 as u32);
            self.canvas.set_height(size.1 as u32);
            unsafe {
                self.renderer
                    .resize(size, self.controls.tier)
                    .map_err(message)?
            }
            self.size = size;
            self.sync()?;
        }
        let view = self.live.advance(dt, size.0 as f32 / size.1 as f32);
        // The canvas, context and RAF callback all live on this thread.
        unsafe {
            self.renderer
                .frame(
                    &self.live.scene,
                    &view,
                    self.live.pose_dirty,
                    self.live.particles,
                    true,
                )
                .map_err(message)?
        }
        self.live.pose_dirty = false;
        self.after_frame()?;
        self.pending = self.web.fence_sync(glow::SYNC_GPU_COMMANDS_COMPLETE, 0);
        self.web.flush();
        self.frames = self.frames.wrapping_add(1);
        if self.frames == 1 {
            self.sync()?;
            node(&self.document, "loading")?.set_class_name("done");
            node(&self.document, "interface")?.set_class_name("ready");
        }
        if self.frames <= 6 || self.frames % 4 == 0 {
            self.canvas
                .set_attribute("data-frame", &self.frames.to_string())?;
        }
        Ok(())
    }
}
type FrameCallback = Rc<RefCell<Option<Closure<dyn FnMut(f64)>>>>;
fn animate(player: Rc<RefCell<Player>>) -> Result<()> {
    let callback: FrameCallback = Rc::new(RefCell::new(None));
    let next = callback.clone();
    let window = player.borrow().window.clone();
    let raf = window.clone();
    *callback.borrow_mut() = Some(Closure::new(move |now: f64| {
        let result = player.borrow_mut().frame(now);
        if let Err(e) = result {
            fail(&player.borrow().document, &e);
            return;
        }
        if let Err(e) =
            raf.request_animation_frame(next.borrow().as_ref().unwrap().as_ref().unchecked_ref())
        {
            fail(&player.borrow().document, &e)
        }
    }));
    window.request_animation_frame(callback.borrow().as_ref().unwrap().as_ref().unchecked_ref())?;
    Ok(())
}
async fn launch(window: Window, document: Document) -> Result<()> {
    let canvas = node(&document, "stage")?.dyn_into::<HtmlCanvasElement>()?;
    let size = resolution(&window, &canvas);
    canvas.set_width(size.0 as u32);
    canvas.set_height(size.1 as u32);
    let opts = Object::new();
    for key in ["alpha", "antialias", "depth", "stencil"] {
        Reflect::set(&opts, &key.into(), &JsValue::FALSE)?;
    }
    let web = canvas
        .get_context_with_context_options("webgl2", &opts)?
        .ok_or_else(|| message("此浏览器不支持 WebGL 2"))?
        .dyn_into::<WebGl2RenderingContext>()?;
    let gl = glow::Context::from_webgl2_context(web.clone());
    let mut model = None;
    let mut bitmaps = HashMap::new();
    let assets = [
        "流萤3.0.pmx",
        "脸.png",
        "头发.png",
        "衣服.png",
        "表情.png",
        "toon2.png",
        "toon3.png",
        "mc1.png",
        "mc3.png",
    ];
    // Start HTTP requests together, decode PNGs natively via browser ImageBitmap.
    let requests = assets.map(|name| window.fetch_with_str(&format!("./assets/{name}")));
    for (i, (name, request)) in assets.iter().zip(requests).enumerate() {
        if i == 0 {
            let data = read_response(request, name).await?;
            model = Some(Model::parse(&data).map_err(message)?);
        } else {
            let bitmap = read_bitmap(&window, request, name).await?;
            bitmaps.insert(*name, bitmap);
        }
        let progress = (i + 1) * 95 / assets.len();
        node(&document, "meter")?.set_attribute("style", &format!("width:{progress}%"))?;
        node(&document, "progress")?.set_text_content(Some(&format!("{progress:02}%  ·  {name}")));
    }
    let scene = Scene::load(model.ok_or_else(|| message("缺少流萤模型"))?, 0).map_err(message)?;
    let mut live = Live::new(scene, 0);
    live.advance(1. / 60., size.0 as f32 / size.1 as f32);
    let bitmaps = RefCell::new(bitmaps);
    let renderer = unsafe {
        Renderer::new(gl, &web, &live.scene, size, 0, |name| {
            bitmaps
                .borrow_mut()
                .remove(name)
                .ok_or_else(|| anyhow::anyhow!("missing texture {name}"))
        })
        .map_err(message)?
    };
    for (_, bitmap) in bitmaps.into_inner() {
        bitmap.close();
    }
    node(&document, "meter")?.set_attribute("style", "width:100%")?;
    let controls = Controls::new(
        &document,
        window.inner_width()?.as_f64().unwrap_or(800.) < 850.,
    )?;
    let player = Rc::new(RefCell::new(Player {
        window,
        document,
        canvas,
        live,
        renderer,
        controls,
        size,
        last: None,
        frames: 0,
        web,
        pending: None,
    }));
    controls::listen(&player)?;
    animate(player)
}
#[wasm_bindgen]
pub async fn start() -> Result<()> {
    let window = web_sys::window().ok_or_else(|| message("window"))?;
    let document = window.document().ok_or_else(|| message("document"))?;
    std::panic::set_hook(Box::new(|e| web_sys::console::error_1(&message(e))));
    if let Err(e) = launch(window, document.clone()).await {
        fail(&document, &e);
        return Err(e);
    }
    Ok(())
}
