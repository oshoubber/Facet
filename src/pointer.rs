//! Wake only on hover changes, active drags, or a new welcome dial target.
use eframe::egui::{Id, Pos2, Rect, pos2};
use std::cell::RefCell;
use windows_sys::Win32::Foundation::LPARAM;

#[derive(Default)]
struct Regions {
    scale: f32,
    items: Vec<(Rect, Id)>,
    dial: Option<(Pos2, f32)>,
    tilt_pending: bool,
    features: Option<(Rect, std::sync::Arc<crate::snap::Map>)>,
}
impl Regions {
    fn position(&self, packed: LPARAM) -> Pos2 {
        pos2(packed as i16 as f32, (packed >> 16) as i16 as f32) / self.scale
    }
    fn dial_offset(&self, p: Pos2) -> Option<glam::Vec2> {
        let (center, radius) = self.dial?;
        let delta = p - center;
        (delta.length_sq() <= radius * radius).then(|| glam::Vec2::new(delta.x, delta.y) / radius)
    }
    fn at(&self, packed: LPARAM) -> Option<Id> {
        let p = self.position(packed);
        self.items
            .iter()
            .rev()
            .find(|(r, _)| r.contains(p))
            .map(|(_, id)| *id)
            .or_else(|| {
                let (r, map) = self.features.as_ref()?;
                if !r.contains(p) {
                    return None;
                }
                let delta = p - r.center();
                let target = map.nearest(glam::Vec2::new(delta.x, delta.y))?;
                // Repaint only on entering/leaving a feature or changing
                // the suggested target. A fixed corner stays asleep.
                Some(Id::unique((
                    "snap",
                    target.corner,
                    target.pos.round().to_array().map(|v| v as i32),
                )))
            })
            .or_else(|| self.dial_offset(p).map(|_| Id::unique("welcome-dial")))
    }
}
#[derive(Default)]
struct Pointer {
    live: Regions,
    building: Regions,
    latest: Option<LPARAM>,
    forwarded: Option<LPARAM>,
}
impl Pointer {
    fn movement(&mut self, point: LPARAM, dragging: bool) -> bool {
        // A first move over empty space has no hover to enter or leave.
        // Let the next press, scroll or control entry supply the exact position.
        let target = self.live.at(point);
        if !dragging && self.forwarded.is_none() && target.is_none() {
            return false;
        }
        let changed = self.latest.replace(point) != Some(point);
        // During an active tilt the next scheduled frame samples the newest
        // point. A mouse reporting at 1000 Hz cannot drive 1000 repaints.
        let start_tilt =
            changed && !self.live.tilt_pending && target == Some(Id::unique("welcome-dial"));
        if !dragging
            && !start_tilt
            && let Some(previous) = self.forwarded
            && target == self.live.at(previous)
        {
            return false;
        }
        self.forwarded = Some(point);
        true
    }
    fn stale(&self) -> bool {
        if let (Some(a), Some(b)) = (self.latest, self.forwarded) {
            self.live.at(a) != self.live.at(b)
        } else {
            false
        }
    }
}
thread_local! {static STATE:RefCell<Pointer>=RefCell::new(Pointer::default());}

pub fn begin(scale: f32) {
    STATE.with_borrow_mut(|s| {
        s.building.scale = scale;
        s.building.items.clear();
        s.building.dial = None;
        s.building.features = None;
        s.building.tilt_pending = false;
    })
}
pub fn dial(center: Pos2, radius: f32) -> glam::Vec2 {
    STATE.with_borrow_mut(|s| {
        s.building.dial = Some((center, radius));
        s.latest
            .and_then(|p| s.building.dial_offset(s.building.position(p)))
            .unwrap_or_default()
    })
}
pub fn tilt_pending() {
    STATE.with_borrow_mut(|s| s.building.tilt_pending = true)
}
pub fn features(rect: Rect, map: std::sync::Arc<crate::snap::Map>) {
    STATE.with_borrow_mut(|s| s.building.features = Some((rect, map)))
}
pub fn control(rect: Rect, key: Id) {
    STATE.with_borrow_mut(|s| s.building.items.push((rect, key)))
}
pub fn finish() -> bool {
    STATE.with_borrow_mut(|s| {
        std::mem::swap(&mut s.live, &mut s.building);
        s.stale()
    })
}
pub fn leave() {
    STATE.with_borrow_mut(|s| {
        s.latest = None;
        s.forwarded = None;
    })
}
pub fn forward(p: LPARAM, dragging: bool) -> bool {
    STATE.with_borrow_mut(|s| s.movement(p, dragging))
}
pub fn sync(point: Option<LPARAM>) -> Option<LPARAM> {
    STATE.with_borrow_mut(|s| {
        let p = point.or(s.latest)?;
        if s.forwarded == Some(p) {
            return None;
        }
        s.movement(p, true);
        Some(p)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::vec2;
    fn point(x: i32, y: i32) -> LPARAM {
        ((y << 16) | (x & 65535)) as LPARAM
    }
    #[test]
    fn steady_motion_does_not_wake_a_frame() {
        leave();
        begin(1.25);
        control(
            Rect::from_min_size(pos2(40., 40.), vec2(60., 30.)),
            Id::unique("tool"),
        );
        assert!(!finish());
        assert!(!forward(point(1, 1), false));
        for x in 0..1500 {
            assert!(!forward(point(x, 400), false))
        }
        assert!(forward(point(55, 55), false));
        assert!(!forward(point(76, 55), false));
        assert!(forward(point(130, 55), false));
        assert!(!forward(point(202, 55), false));
        assert_eq!(sync(None), Some(point(202, 55)));
        assert_eq!(sync(None), None);
        assert!(forward(point(249, 55), true));
        assert!(forward(point(250, 55), true));
        leave();
        assert!(!forward(point(249, 55), false));
    }
    #[test]
    fn welcome_dial_samples_motion_only_inside_and_coalesces_events() {
        leave();
        let c = pos2(100., 100.);
        begin(1.25);
        dial(c, 40.);
        finish();
        assert!(!forward(point(170, 170), false));
        assert!(forward(point(135, 125), false));
        begin(1.25);
        assert_eq!(dial(c, 40.), glam::Vec2::new(0.2, 0.));
        tilt_pending();
        finish();
        for x in 136..166 {
            assert!(!forward(point(x, 125), false));
        }
        begin(1.25);
        assert_eq!(dial(c, 40.), glam::Vec2::new(0.8, 0.));
        finish();
        assert!(!forward(point(165, 125), false));
        assert!(forward(point(155, 125), false));
        assert!(forward(point(185, 125), false));
        assert!(!forward(point(186, 125), false));
        begin(1.25);
        assert_eq!(dial(c, 40.), glam::Vec2::ZERO);
        finish();
        leave();
    }
    #[test]
    fn layout_changes_resync_a_stationary_pointer() {
        leave();
        begin(1.);
        finish();
        assert!(forward(point(23, 29), true));
        assert!(!forward(point(56, 32), false));
        begin(1.);
        control(
            Rect::from_min_size(pos2(45., 24.), vec2(65., 26.)),
            Id::unique("appeared"),
        );
        assert!(finish());
        assert_eq!(sync(None), Some(point(56, 32)));
    }
}
