//! Inspection uses model-space axes. Picks are centered, radius-normalized
//! model coordinates so large world translations do not lose precision.
use crate::gpu::View;
use glam::{Vec2, Vec3};

pub const DEFAULT_UNIT: &str = "mm";
pub const UNITS: [(&str, &str); 6] = [
    ("Millimeters", "mm"),
    ("Centimeters", "cm"),
    ("Meters", "m"),
    ("Inches", "in"),
    ("Feet", "ft"),
    ("Model units", "units"),
];

fn preference_path() -> std::io::Result<std::path::PathBuf> {
    let root = std::env::var_os("LOCALAPPDATA")
        .ok_or_else(|| std::io::Error::other("Missing local app data folder."))?;
    Ok(std::path::PathBuf::from(root)
        .join("Facet")
        .join("model-unit"))
}
fn parse_unit(raw: &str) -> &'static str {
    UNITS
        .iter()
        .find(|(_, u)| *u == raw.trim())
        .map_or(DEFAULT_UNIT, |&(_, u)| u)
}
pub fn load_unit() -> &'static str {
    preference_path()
        .and_then(std::fs::read_to_string)
        .map_or(DEFAULT_UNIT, |s| parse_unit(&s))
}
pub fn save_unit(unit: &str) -> std::io::Result<()> {
    let path = preference_path()?;
    std::fs::create_dir_all(path.parent().unwrap())?;
    let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
    std::fs::write(&tmp, unit)?;
    std::fs::rename(tmp, path)
}

#[test]
fn unit_settings_only_accept_supported_values() {
    for (_, unit) in UNITS {
        assert_eq!(parse_unit(unit), unit)
    }
    assert_eq!(parse_unit("  ft\n"), "ft");
    assert_eq!(parse_unit(""), "mm");
    assert_eq!(parse_unit("invalid"), "mm");
}

pub fn number(x: f32) -> String {
    if x > 0. && x < 0.0001 {
        format!("{x:.3e}")
    } else if x > 0. && x < 0.1 {
        format!("{x:.4}")
    } else {
        format!("{x:.2}")
    }
}

#[derive(Clone, Copy, PartialEq)]
pub struct Plane {
    pub axis: usize,
    pub fraction: f32,
    pub flip: bool,
}
impl Plane {
    fn middle(span: Vec3) -> Self {
        let axis = if span.z > 0. {
            2
        } else if span.x >= span.y {
            0
        } else {
            1
        };
        Self {
            axis,
            fraction: 0.5,
            flip: false,
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Tool {
    Section,
    Measure,
}

pub struct Inspection {
    pub span: Vec3,
    pub radius: f32,
    pub unit: &'static str,
    uses_default: bool,
    tool: Option<Tool>,
    pub editing: bool,
    pub plane: Plane,
    travel: Option<(f32, f32, f32)>,
    pub groups: [Option<usize>; 2],
    pub diameter: bool,
    pub snap: bool,
    pub points: [Option<Vec3>; 2],
}
impl Inspection {
    pub fn new(span: Vec3, radius: f32, unit: &'static str) -> Self {
        Self {
            span,
            radius,
            unit: if unit.is_empty() { DEFAULT_UNIT } else { unit },
            uses_default: unit.is_empty(),
            tool: None,
            editing: false,
            plane: Plane::middle(span),
            travel: None,
            groups: [None; 2],
            diameter: false,
            snap: true,
            points: [None; 2],
        }
    }
    pub fn section(&self) -> bool {
        self.tool == Some(Tool::Section)
    }
    pub fn measuring(&self) -> bool {
        self.tool == Some(Tool::Measure)
    }
    pub fn toggle_section(&mut self) {
        self.toggle(Tool::Section)
    }
    pub fn toggle_measure(&mut self) {
        self.toggle(Tool::Measure)
    }
    fn toggle(&mut self, tool: Tool) {
        self.tool = (self.tool != Some(tool)).then_some(tool);
        self.plane.fraction = self.goal();
        self.stop_travel();
        self.editing = false;
        self.clear();
    }
    pub fn reset(&mut self) {
        let prev = self.plane.fraction;
        self.plane = Plane::middle(self.span);
        self.plane.fraction = prev;
        self.travel(0.5);
    }
    pub fn travel(&mut self, to: f32) {
        self.travel = (self.plane.fraction != to).then_some((self.plane.fraction, to, 0.));
    }
    pub fn stop_travel(&mut self) {
        self.travel = None
    }
    pub fn goal(&self) -> f32 {
        self.travel.map_or(self.plane.fraction, |(_, to, _)| to)
    }
    pub fn advance(&mut self, dt: f32, reduced: bool) -> bool {
        let Some((from, to, t)) = self.travel else {
            return false;
        };
        let t = if reduced { 1. } else { (t + dt / 0.16).min(1.) };
        self.plane.fraction = if t == 1. {
            to
        } else {
            from + (to - from) * t * t * (3. - 2. * t)
        };
        self.travel = (t < 1.).then_some((from, to, t));
        self.clear();
        self.travel.is_some()
    }
    pub fn offset(&self) -> f32 {
        self.span[self.plane.axis] * self.plane.fraction
    }
    pub fn clip(&self) -> [f32; 4] {
        let mut cut = [0.; 4];
        if self.section() {
            let axis = self.plane.axis;
            let sign = if self.plane.flip { -1. } else { 1. };
            cut[axis] = sign;
            cut[3] = sign * (self.span[axis] * 0.5 - self.offset()) / self.radius;
        }
        cut
    }
    pub fn clear(&mut self) {
        self.points = [None; 2];
        self.groups = [None; 2];
        self.diameter = false;
    }
    pub fn set_default_unit(&mut self, unit: &'static str) {
        if self.uses_default {
            self.unit = unit;
        }
    }
    pub fn dimensions(&self) -> String {
        let [x, y, z] = self.span.to_array().map(number);
        format!("{x} × {y} × {z} {}", self.unit)
    }
    pub fn escape(&mut self) -> bool {
        if self.measuring() {
            if matches!(self.points, [Some(_), None]) {
                self.clear()
            } else {
                self.toggle_measure()
            }
        } else if self.section() {
            self.toggle_section()
        } else {
            return false;
        }
        true
    }
    pub fn place(&mut self, p: Vec3, adjust: Option<usize>, target: Option<crate::snap::Target>) {
        let index = if let Some(i) = adjust {
            if self.points[i].is_none() {
                return;
            }
            i
        } else if matches!(self.points, [Some(_), None]) {
            1
        } else {
            self.clear();
            0
        };
        self.points[index] = Some(p);
        self.groups[index] = target.map(|t| t.group);
        self.diameter = target.is_some_and(|t| t.diameter);
    }
    #[cfg(test)]
    pub fn add(&mut self, p: Vec3) {
        self.place(p, None, None)
    }
    pub fn distance(&self) -> Option<f32> {
        Some(self.points[0]?.distance(self.points[1]?) * self.radius)
    }
}

// Keep these equations paired with model.vert. Screen offsets are logical
// points from the viewport center, positive down. Depth is GL window depth.
impl View {
    pub fn perspective_factor(self) -> f32 {
        self.perspective * 0.29
    }
    pub fn project(self, local: Vec3) -> (Vec2, f32) {
        let q = self.camera.matrix() * local;
        let w = 1. - q.z * self.perspective_factor();
        let xy = q.truncate() * Vec2::new(1., -1.) * (self.camera.zoom * self.span / w);
        (xy + self.camera.pan, 0.5 - 0.275 * q.z / w)
    }
    pub fn unproject(self, screen: Vec2, depth: f32) -> Option<Vec3> {
        if !(0.0..1.).contains(&depth) {
            return None;
        }
        let d = 0.5 - depth;
        let k = self.perspective_factor();
        let z = d / (0.275 + k * d);
        let xy = (screen - self.camera.pan)
            * Vec2::new(1., -1.)
            * ((1. - k * z) / (self.camera.zoom * self.span));
        let p = self.camera.matrix().transpose() * xy.extend(z);
        p.is_finite().then_some(p)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn section_is_relative_to_the_minimum() {
        let mut i = Inspection::new(Vec3::new(20., 30., 40.), 30., "mm");
        assert_eq!(i.clip(), [0.; 4]);
        i.toggle_section();
        assert_eq!(i.offset(), 20.);
        assert_eq!(i.clip(), [0., 0., 1., 0.]);
        i.plane.fraction = 0.25;
        let cut = i.clip();
        i.plane.flip = true;
        assert_eq!(i.clip(), cut.map(|v| -v));
        assert_eq!(i.offset(), 10.);
        i.reset();
        assert!(i.advance(0.08, false));
        assert_eq!(i.offset(), 15.);
        assert!(!i.advance(0., true));
        assert_eq!(i.offset(), 20.);
        assert_eq!(Plane::middle(Vec3::X).axis, 0);
        assert_eq!(Plane::middle(Vec3::Y).axis, 1);
    }
    #[test]
    fn pairs_and_cancellation() {
        let mut i = Inspection::new(Vec3::splat(10.), 5., "units");
        i.toggle_measure();
        i.add(Vec3::ZERO);
        i.add(Vec3::new(3., 4., 0.) / 5.);
        assert_eq!(i.distance(), Some(5.));
        i.add(Vec3::Y);
        assert_eq!(i.points, [Some(Vec3::Y), None]);
        assert!(i.escape() && i.measuring() && i.points[0].is_none());
        i.add(Vec3::Z);
        i.toggle_section();
        assert_eq!(i.points, [None; 2]);
        assert!(i.section() && !i.measuring());
        assert!(i.escape() && !i.measuring() && !i.section());
    }
    #[test]
    fn switching_tools_restores_the_whole_part_and_keeps_the_section_position() {
        let mut i = Inspection::new(Vec3::splat(20.), 10., "");
        i.toggle_section();
        i.travel(0.3);
        i.editing = true;
        i.toggle_measure();
        assert!(i.measuring() && !i.section() && !i.editing);
        assert_eq!(i.clip(), [0.; 4]);
        assert!(!i.advance(0.1, false));
        i.add(Vec3::ZERO);
        i.add(Vec3::X);
        assert_eq!(i.dimensions(), "20.00 × 20.00 × 20.00 mm");
        i.set_default_unit("in");
        assert_eq!(i.distance(), Some(10.));
        assert_eq!(i.dimensions(), "20.00 × 20.00 × 20.00 in");
        i.set_default_unit("units");
        assert_eq!(i.dimensions(), "20.00 × 20.00 × 20.00 units");
        i.toggle_section();
        assert!(i.section() && !i.measuring());
        assert_eq!(i.distance(), None);
        assert_eq!(i.offset(), 6.);
        i.toggle_section();
        assert!(!i.escape());
        let mut known = Inspection::new(Vec3::ONE, 1., "m");
        known.set_default_unit("mm");
        assert_eq!(known.unit, "m");
    }
    #[test]
    fn custom_projection_round_trip() {
        for perspective in [0., 0.4, 1.] {
            for zoom in [0.1, 1., 4., 75.] {
                for yaw in [0., 0.52, 2.8] {
                    let mut v = View {
                        span: 237.,
                        perspective,
                        ..Default::default()
                    };
                    v.camera.yaw = yaw;
                    v.camera.zoom = zoom;
                    v.camera.pan = Vec2::new(-43., 31.);
                    for p in [Vec3::ZERO, Vec3::X, Vec3::new(-0.5, 0.1, 0.32)] {
                        let (xy, d) = v.project(p);
                        assert!(v.unproject(xy, d).unwrap().distance(p) < 0.00001);
                    }
                    assert!(v.unproject(Vec2::ZERO, 1.).is_none());
                }
            }
        }
    }
}
