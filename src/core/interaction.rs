//! Pixel-space gestures shared by winit and browser Pointer Events.
use super::live_app::Live;
use glam::*;
use std::collections::BTreeMap;

pub const LINES: [&str; 14] = [
    "在这里，我们可以慢一点。",
    "嗨，又见面了。",
    "这份光，我想和你一起守护。",
    "让我再看看这里。",
    "我准备好了。",
    "这一次，由我点亮夜空！",
    "陪我转一圈，好吗？",
    "风带来的，是花的香气吗？",
    "刚才在想什么呢？",
    "这一刻，我会好好记住。",
    "不用担心，交给我。",
    "那颗星星，今晚也在呢。",
    "那天在天台上，风也这么轻。",
    "风起了……一起在这里待一会儿吧。",
];
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Hit {
    Crown,
    Cheek,
    Hands,
    Cloth,
}
#[derive(Default)]
pub struct Pointers {
    contacts: BTreeMap<i32, Vec2>,
    tap: Option<(Vec2, f64)>,
    pan: bool,
    reply: bool,
}
impl Pointers {
    pub fn down(&mut self, id: i32, at: Vec2, ms: f64, pan: bool) {
        self.contacts.insert(id, at);
        self.pan = pan;
        self.tap = (self.contacts.len() == 1 && !pan).then_some((at, ms));
    }
    pub fn cancel(&mut self, id: i32) {
        self.tap = None;
        self.contacts.remove(&id);
    }
    pub fn zoom(live: &mut Live, scale: f32) {
        let o = &mut live.target;
        o.span = (o.span * scale).clamp(1.5, 60.);
    }
    pub fn moved(&mut self, l: &mut Live, id: i32, at: Vec2, dims: Vec2) {
        let motion = &mut l.scene.motion;
        motion.cursor = (at / dims * 2. - Vec2::ONE).clamp(-Vec2::ONE, Vec2::ONE);
        motion.cursor_time = motion.t;
        let Some(pos) = self.contacts.get_mut(&id) else {
            return;
        };
        let last = std::mem::replace(pos, at);
        if let Some((start, _)) = self.tap {
            if start.distance(at) < 7. {
                return;
            }
            self.tap = None;
        }
        let mut delta = at - last;
        if let Some((_, other)) = self.contacts.iter().find(|(key, _)| **key != id) {
            Self::zoom(
                l,
                last.distance(*other).max(5.) / at.distance(*other).max(5.),
            );
            delta *= 0.5;
        }
        let o = &mut l.target;
        if self.pan || self.contacts.len() > 1 {
            let right = vec3(o.yaw.cos(), o.yaw.sin(), 0.);
            let up = vec3(
                -o.yaw.sin() * o.pitch.sin(),
                o.yaw.cos() * o.pitch.sin(),
                o.pitch.cos(),
            );
            o.center += (up * delta.y - right * delta.x) * o.span / dims.y;
        } else {
            o.yaw -= delta.x * 0.007;
            o.pitch = (o.pitch + delta.y * 0.006).clamp(-1.45, 1.45);
        }
    }
    pub fn up(
        &mut self,
        l: &mut Live,
        id: i32,
        at: Vec2,
        ms: f64,
        size: Vec2,
    ) -> Option<&'static str> {
        self.contacts.remove(&id)?;
        let (start, then) = self.tap.take()?;
        if ms - then > 420. || start.distance(at) > 7. {
            return None;
        }
        let hit = l.hit(at, size)?;
        l.paused = false;
        let m = &mut l.scene.motion;
        match hit {
            Hit::Crown => {
                m.react(hit, at.x / size.x);
                Some("嗯……好暖和。")
            }
            Hit::Cheek => {
                m.react(hit, at.x / size.x);
                Some("诶？你在看我吗？")
            }
            Hit::Hands => {
                self.reply = !self.reply;
                let i = if self.reply { 1 } else { 9 };
                m.perform(i, false);
                Some(LINES[i])
            }
            Hit::Cloth => {
                m.react(hit, at.x / size.x);
                Some("风里好像有花的香气。")
            }
        }
    }
}
