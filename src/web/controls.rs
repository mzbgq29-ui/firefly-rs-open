use super::{node, Player, Result};
use crate::core::{interaction::Pointers, motion::EXPRESSIONS};
use glam::vec2;
use std::{cell::RefCell, rc::Rc};
use wasm_bindgen::{prelude::*, JsCast};
use web_sys::{
    Document, Element, Event, EventTarget, HtmlElement, KeyboardEvent, PointerEvent, WheelEvent,
};

const LIGHTS: [&str; 3] = ["星穹展示厅", "匹诺康尼黄金时刻", "秘密基地萤火夜"];
const CAM: [&str; 4] = ["全身", "半身", "面部", "背面"];
const QUALITY: [&str; 5] = ["自动", "Ultra", "High", "Medium", "Low"];
const WIND: [&str; 3] = ["静谧", "柔风", "夜风"];
fn group(id: &str, title: &str, labels: &[&str]) -> String {
    let mut out = format!(r#"<section><h3>{title}</h3><div class="grid {id}">"#);
    for (i, label) in labels.iter().enumerate() {
        out.push_str(&format!(
            r#"<button id="{id}{i}" data-cmd="{id}{i}">{label}</button>"#
        ));
    }
    out.push_str("</div></section>");
    out
}
pub(super) struct Controls {
    pub tier: usize,
    tab: usize,
    preset: usize,

    folded: bool,
    hidden: bool,
    pointers: Pointers,
    active: Vec<Element>,

    photo: bool,
}
impl Controls {
    pub fn new(document: &Document, folded: bool) -> Result<Self> {
        let hud = node(document, "interface")?;
        let markup = include_str!("panel.html")
            .replace("@CAM", &group("cam", "取景", &CAM))
            .replace("@LIGHT", &group("light", "灯光", &LIGHTS))
            .replace("@FACE", &group("face", "神情", &EXPRESSIONS))
            .replace("@WIND", &group("wind", "微风", &WIND))
            .replace("@QUALITY", &group("quality", "画质", &QUALITY));
        hud.set_inner_html(&markup);
        Ok(Self {
            tier: 0,
            tab: 0,
            preset: 0,

            folded,
            hidden: false,
            pointers: Pointers::default(),
            active: vec![],

            photo: false,
        })
    }
}
impl Player {
    pub(super) fn sync(&mut self) -> Result<()> {
        let d = &self.document;
        let c = &mut self.controls;
        let a = &self.live.scene.motion;
        for item in c.active.drain(..) {
            item.remove_attribute("aria-pressed")?
        }

        for (key, i) in [
            ("tab", c.tab),
            ("cam", c.preset),
            ("light", self.live.scene.lighting),
            ("face", a.face),
            ("quality", c.tier),
            ("wind", a.breeze),
        ] {
            let el = node(d, &format!("{key}{i}"))?;
            el.set_attribute("aria-pressed", "true")?;
            c.active.push(el)
        }
        for (id, on) in [
            ("look", a.eyes.look),
            ("auto", a.eyes.auto),
            ("motes", self.live.particles),
            ("pause", self.live.paused),
            ("vowel", a.eyes.vowel != 0),
        ] {
            node(d, id)?.set_attribute("aria-pressed", if on { "true" } else { "false" })?;
        }
        node(d, "pause")?.set_text_content(Some(if self.live.paused {
            "▶  继续"
        } else {
            "Ⅱ  暂停"
        }));
        node(d, "vowel")?.set_text_content(Some(
            [
                "元音口型",
                "口型 · あ",
                "口型 · い",
                "口型 · う",
                "口型 · え",
                "口型 · お",
            ][a.eyes.vowel],
        ));
        node(d, "body")?.set_attribute("data-tab", &c.tab.to_string())?;
        node(d, "panel")?.set_attribute("data-fold", if c.folded { "yes" } else { "no" })?;
        node(d, "fold")?.set_attribute("aria-expanded", if c.folded { "false" } else { "true" })?;
        node(d, "interface")?.set_attribute("data-hidden", if c.hidden { "yes" } else { "no" })?;
        node(d, "status")?.set_text_content(Some(&format!(
            "{}  /  {}",
            LIGHTS[self.live.scene.lighting], EXPRESSIONS[a.face]
        )));
        node(d, "gpu")?.set_text_content(Some(&self.renderer.profile()));
        self.canvas
            .set_attribute("data-face", &a.face.to_string())?;
        self.canvas
            .set_attribute("data-gpu", &self.renderer.profile())?;
        Ok(())
    }
    fn command(&mut self, cmd: &str) -> Result<()> {
        let (key, n) = cmd.split_at(cmd.find(|c: char| c.is_ascii_digit()).unwrap_or(cmd.len()));
        let i = n.parse::<usize>().unwrap_or(0);
        let l = &mut self.live;
        let a = &mut l.scene.motion;
        let c = &mut self.controls;

        match key {
            "tab" if i < 3 => c.tab = i,
            "face" if i < EXPRESSIONS.len() => {
                a.face = i;
                l.paused = false;
            }
            "wind" if i < 3 => {
                a.breeze = i;
                l.paused = false
            }
            "light" if i < 3 => l.scene.lighting = i,
            "cam" | "reset" if i < 4 => {
                c.preset = i;
                l.preset(i)
            }
            "quality" if i < 5 => {
                unsafe { self.renderer.resize(self.size, i).map_err(super::message)? }
                c.tier = i;
            }
            "auto" => a.eyes.auto = !a.eyes.auto,
            "look" => a.eyes.look = !a.eyes.look,
            "motes" => l.particles = !l.particles,
            "vowel" => {
                a.eyes.vowel = (a.eyes.vowel + 1) % 6;
                l.paused = false
            }
            "blink" => {
                a.eyes.manual = a.t;
                l.paused = false
            }
            "pause" => l.paused = !l.paused,
            "fold" => c.folded = !c.folded,
            "hide" => c.hidden = !c.hidden,
            "photo" => c.photo = true,
            "screen" => {
                if self.document.fullscreen_element().is_some() {
                    self.document.exit_fullscreen()
                } else {
                    self.document
                        .document_element()
                        .unwrap()
                        .request_fullscreen()?
                }
            }
            _ => return Ok(()),
        }
        self.sync()
    }
    pub(super) fn after_frame(&mut self) -> Result<()> {
        if self.controls.photo {
            self.controls.photo = false;
            // Capture in the same RAF callback, before WebGL discards its drawing buffer.
            let a = self
                .document
                .create_element("a")?
                .dyn_into::<HtmlElement>()?;
            a.set_attribute(
                "download",
                &format!("Firefly-{}.png", js_sys::Date::now() as u64),
            )?;
            a.set_attribute("href", &self.canvas.to_data_url_with_type("image/png")?)?;
            a.click();
            self.canvas.set_attribute("data-photo", "saved")?;
        }
        Ok(())
    }
    fn pointer(&mut self, e: &PointerEvent) -> Result<()> {
        let pos = vec2(e.client_x() as f32, e.client_y() as f32);
        let size = vec2(
            self.canvas.client_width() as f32,
            self.canvas.client_height() as f32,
        );
        let id = e.pointer_id();
        let p = &mut self.controls.pointers;
        match e.type_().as_str() {
            "pointerdown" => {
                self.canvas.set_pointer_capture(id)?;
                p.down(id, pos, e.time_stamp(), e.button() != 0)
            }
            "pointermove" => p.moved(&mut self.live, id, pos, size),
            "pointerup" => {
                if p.up(&mut self.live, id, pos, e.time_stamp(), size)
                    .is_some()
                {
                    self.sync()?;
                }
            }
            _ => p.cancel(id),
        }
        Ok(())
    }
    fn key(&mut self, k: &KeyboardEvent) -> Result<()> {
        if k.repeat() || k.ctrl_key() || k.meta_key() || k.alt_key() {
            return Ok(());
        }
        let a = &self.live.scene.motion;
        let cmd = match k.code().as_str() {
            "KeyC" => format!("light{}", (self.live.scene.lighting + 1) % 3),
            "KeyV" => format!("wind{}", (a.breeze + 1) % 3),
            "KeyR" | "Home" => "reset".into(),
            "KeyS" => "photo".into(),
            "KeyB" => "blink".into(),
            "KeyL" => "look".into(),
            "KeyA" => "auto".into(),
            "KeyM" => "vowel".into(),
            "KeyE" => "motes".into(),
            "KeyZ" => "hide".into(),
            "Space" | "KeyP" => "pause".into(),
            code if code.starts_with("Digit") => match code[5..].parse::<usize>() {
                Ok(i @ 1..=6) => format!("face{}", i - 1),
                _ => return Ok(()),
            },
            code if code.starts_with('F') => match code[1..].parse::<usize>() {
                Ok(i @ 1..=4) => format!("cam{}", i - 1),
                Ok(i @ 5..=8) => format!("quality{}", i - 4),
                _ => return Ok(()),
            },
            _ => return Ok(()),
        };
        k.prevent_default();
        self.command(&cmd)
    }
}

fn on(
    target: &EventTarget,
    name: &str,
    player: &Rc<RefCell<Player>>,
    mut f: impl FnMut(&mut Player, Event) -> Result<()> + 'static,
) -> Result<()> {
    let weak = Rc::downgrade(player);
    let cb = Closure::<dyn FnMut(Event)>::new(move |e| {
        if let Some(rc) = weak.upgrade() {
            let mut p = rc.borrow_mut();
            if let Err(err) = f(&mut p, e) {
                super::fail(&p.document, &err)
            }
        }
    });
    target.add_event_listener_with_callback(name, cb.as_ref().unchecked_ref())?;
    cb.forget();
    Ok(())
}
pub(super) fn listen(player: &Rc<RefCell<Player>>) -> Result<()> {
    let p = player.borrow();
    for key in [
        "pointerdown",
        "pointerup",
        "pointermove",
        "pointercancel",
        "lostpointercapture",
    ] {
        on(&p.canvas, key, player, |p, e| p.pointer(e.unchecked_ref()))?;
    }
    on(&p.canvas, "wheel", player, |p, e| {
        e.prevent_default();
        let w = e.unchecked_ref::<WheelEvent>();
        let rate = if w.delta_mode() == 0 { 0.0012 } else { 0.045 };
        Pointers::zoom(&mut p.live, (w.delta_y() as f32 * rate).exp());
        Ok(())
    })?;
    on(&p.canvas, "contextmenu", player, |_, e| {
        e.prevent_default();
        Ok(())
    })?;
    on(&p.window, "keydown", player, |p, e| {
        p.key(e.unchecked_ref::<KeyboardEvent>())
    })?;
    on(&p.document, "click", player, |p, e| {
        if let Some(el) = e.target().and_then(|x| x.dyn_into::<Element>().ok()) {
            if let Some(button) = el.closest("[data-cmd]")? {
                p.command(&button.get_attribute("data-cmd").unwrap_or_default())?
            }
        }
        Ok(())
    })?;
    Ok(())
}
