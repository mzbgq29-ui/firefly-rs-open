//! Pixel-space gestures shared by winit, Android and browser Pointer Events.
use super::live_app::Live;
use glam::*;

const MAX_CONTACTS: usize = 8;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Hit {
    Crown,
    Cheek,
    Hands,
    Cloth,
}

#[derive(Default)]
pub struct Pointers {
    contacts: [(i32, Vec2); MAX_CONTACTS],
    count: usize,
    tap: Option<(Vec2, f64)>,
    pan: bool,
}

impl Pointers {
    fn index_of(&self, id: i32) -> Option<usize> {
        self.contacts[..self.count]
            .iter()
            .position(|(k, _)| *k == id)
    }

    fn remove(&mut self, id: i32) -> Option<Vec2> {
        let idx = self.index_of(id)?;
        let pos = self.contacts[idx].1;
        self.count -= 1;
        self.contacts[idx] = self.contacts[self.count];
        Some(pos)
    }

    pub fn down(&mut self, id: i32, at: Vec2, ms: f64, pan: bool) {
        if let Some(idx) = self.index_of(id) {
            self.contacts[idx].1 = at;
        } else if self.count < MAX_CONTACTS {
            self.contacts[self.count] = (id, at);
            self.count += 1;
        }
        self.pan = pan;
        self.tap = (self.count == 1 && !pan).then_some((at, ms));
    }

    pub fn cancel(&mut self, id: i32) {
        self.tap = None;
        self.remove(id);
    }

    pub fn zoom(live: &mut Live, scale: f32) {
        let o = &mut live.target;
        o.span = (o.span * scale).clamp(1.5, 60.);
    }

    pub fn moved(&mut self, l: &mut Live, id: i32, at: Vec2, dims: Vec2) {
        let motion = &mut l.scene.motion;
        motion.cursor = (at / dims * 2. - Vec2::ONE).clamp(-Vec2::ONE, Vec2::ONE);
        motion.cursor_time = motion.t;
        let Some(idx) = self.index_of(id) else {
            return;
        };
        let last = std::mem::replace(&mut self.contacts[idx].1, at);
        if let Some((start, _)) = self.tap {
            if start.distance(at) < 7. {
                return;
            }
            self.tap = None;
        }
        let mut delta = at - last;
        if let Some((_, other)) = self.contacts[..self.count]
            .iter()
            .find(|(key, _)| *key != id)
        {
            let other = *other;
            Self::zoom(l, last.distance(other).max(5.) / at.distance(other).max(5.));
            delta *= 0.5;
        }
        let o = &mut l.target;
        if self.pan || self.count > 1 {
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

    pub fn up(&mut self, l: &mut Live, id: i32, at: Vec2, ms: f64, size: Vec2) -> Option<Hit> {
        self.remove(id)?;
        let (start, then) = self.tap.take()?;
        if ms - then > 420. || start.distance(at) > 7. {
            return None;
        }
        let hit = l.hit(at, size)?;
        l.paused = false;
        let m = &mut l.scene.motion;
        m.cursor = (at / size * 2. - Vec2::ONE).clamp(-Vec2::ONE, Vec2::ONE);
        m.cursor_time = m.t;
        m.react(hit, at.x / size.x);
        Some(hit)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fixed_slots_handle_capacity_cancel_and_swap_remove() {
        let mut p = Pointers::default();
        for i in 0..10 {
            p.down(i, vec2(i as f32, 0.), 0., false);
        }
        assert_eq!(p.count, MAX_CONTACTS);
        assert!(p.index_of(7).is_some());
        assert!(p.index_of(9).is_none());
        p.cancel(2);
        assert_eq!(p.count, MAX_CONTACTS - 1);
        assert!(p.index_of(2).is_none());
        assert!(p.index_of(7).is_some());
        assert!(p.remove(0).is_some());
        assert!(p.remove(0).is_none());
        assert_eq!(p.count, MAX_CONTACTS - 2);
    }
}
