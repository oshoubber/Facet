//! Suppress passive motion before it can wake the renderer. A cursor move
//! only affects the UI when it crosses a control, unless a drag is in progress.
use eframe::egui::{Id, Rect, pos2};
use std::cell::RefCell;
use windows_sys::Win32::Foundation::LPARAM;

#[derive(Default)]
struct Regions {
    scale: f32,
    items: Vec<(Rect, Id)>,
}
impl Regions {
    fn at(&self, packed: LPARAM) -> Option<Id> {
        let p = pos2(packed as i16 as f32, (packed >> 16) as i16 as f32) / self.scale;
        self.items
            .iter()
            .rev()
            .find(|(r, _)| r.contains(p))
            .map(|(_, id)| *id)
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
        if !dragging && self.forwarded.is_none() && self.live.at(point).is_none() {
            return false;
        }
        self.latest = Some(point);
        if !dragging
            && let Some(previous) = self.forwarded
            && self.live.at(point) == self.live.at(previous)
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
        s.building.items.clear()
    })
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
