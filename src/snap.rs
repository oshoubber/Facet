//! Geometric features for the measurement tool. Only the worker sees triangles.
//! A view stores short visible runs in screen tiles, never the depth image.
use crate::gpu::View;
use glam::{Vec2, Vec3};
use std::collections::HashMap;

pub const MAX_TRIANGLES: usize = 300_000;
const MAX_EDGES: usize = 50_000;
const TILE: f32 = 32.;
const RANGE: f32 = 8.;
const COS: f32 = 0.9063078; // 25 degrees

type Key = [i32; 3];
fn key(p: Vec3) -> Key {
    (p * 1_000_000.).round().to_array().map(|v| v as i32)
}
#[derive(Clone, Copy)]
pub struct Edge {
    ends: [Vec3; 2],
    corner: [bool; 2],
    group: usize,
}

pub fn features(vertices: &[[f32; 4]], center: Vec3, radius: f32) -> Vec<Edge> {
    let mut sides = Vec::with_capacity(vertices.len());
    for tri in vertices.as_chunks::<3>().0 {
        let [a, b, c] = [0, 1, 2].map(|i| (Vec3::from_slice(&tri[i]) - center) / radius);
        let Some(n) = (b - a).cross(c - a).try_normalize() else {
            continue;
        };
        for (mut p, mut q) in [(a, b), (b, c), (c, a)] {
            if key(p) > key(q) {
                std::mem::swap(&mut p, &mut q)
            }
            if key(p) != key(q) {
                sides.push(([p, q], n));
            }
        }
    }
    // Match across duplicate STL vertices, independent of face winding.
    sides.sort_unstable_by_key(|s| s.0.map(key));
    let mut edges = Vec::new();
    let mut joints: HashMap<Key, Vec<(usize, usize)>> = HashMap::new();
    for faces in sides.chunk_by(|a, b| a.0.map(key) == b.0.map(key)) {
        let (ends, n) = faces[0];
        if faces.len() > 1 && faces[1..].iter().all(|(_, m)| n.dot(*m).abs() >= COS) {
            continue;
        }
        if edges.len() >= MAX_EDGES {
            return vec![];
        }
        for (i, p) in ends.iter().enumerate() {
            joints.entry(key(*p)).or_default().push((edges.len(), i));
        }
        edges.push(Edge {
            ends,
            corner: [true; 2],
            group: usize::MAX,
        });
    }
    // Trace a smooth rim as one feature. Only real turns and junctions
    // attract the cursor as corners, not each tiny facet along a circle.
    // Preserve traversal order so the overlay can stroke joined paths.
    let mut order = Vec::with_capacity(edges.len());
    for seed in 0..edges.len() {
        if edges[seed].group != usize::MAX {
            continue;
        }
        edges[seed].group = seed;
        let start = order.len();
        for end in 0..2 {
            if end == 1 {
                order[start..].reverse();
                order.push((seed, false));
            }
            let (mut i, mut k) = (seed, end);
            loop {
                let p = edges[i].ends[k];
                let [a, b] = joints[&key(p)].as_slice() else {
                    break;
                };
                let (j, l) = if a.0 == i { *b } else { *a };
                let dir = (p - edges[i].ends[1 - k]).normalize_or_zero();
                if dir.dot((edges[j].ends[1 - l] - p).normalize_or_zero()) < COS {
                    break;
                }
                edges[i].corner[k] = false;
                edges[j].corner[l] = false;
                if edges[j].group != usize::MAX {
                    break;
                }
                edges[j].group = seed;
                // The first arm runs toward the seed, the second away from it.
                order.push((j, l == end));
                (i, k) = (j, 1 - l);
            }
        }
    }
    order
        .into_iter()
        .map(|(i, flip)| {
            let mut e = edges[i];
            if flip {
                e.ends.reverse();
                e.corner.reverse();
            }
            e
        })
        .collect()
}

#[derive(Clone, Copy)]
struct Run {
    ends: [Vec3; 2], // logical screen coordinates and window depth
    corner: [bool; 2],
    group: usize,
}
#[derive(Clone, Copy)]
pub struct Target {
    pub pos: Vec2,
    pub point: Vec3,
    pub corner: bool,
    pub group: usize,
    pub diameter: bool,
}
struct Circle {
    center: Vec3,
    normal: Vec3,
}
impl Circle {
    // Use well-spaced vertices of a closed, smooth chain. Reject partial
    // arcs, ellipses and nonplanar paths before offering a diameter.
    fn fit(rim: &[Edge]) -> Option<Self> {
        if rim.len() < 15 || rim.iter().any(|e| e.corner != [false; 2]) {
            return None;
        }
        let points = || rim.iter().flat_map(|e| e.ends);
        let a = rim[0].ends[0];
        let far = |metric: &dyn Fn(Vec3) -> f32| {
            points()
                .map(|p| p - a)
                .max_by(|&l, &r| metric(l).total_cmp(&metric(r)))
        };
        let b = far(&|v| v.length_squared())?;
        let c = far(&|v| b.cross(v).length_squared())?;
        let n = b.cross(c);
        let normal = n.try_normalize()?;
        let center = a
            + (c.cross(n) * b.length_squared() + n.cross(b) * c.length_squared())
                / (2. * n.length_squared());
        let radius = a.distance(center);
        let tol = radius * 0.001 + 1e-6;
        if radius < 1e-5
            || !points().all(|p| {
                let v = p - center;
                v.dot(normal).abs() <= tol && (v.length() - radius).abs() <= tol
            })
        {
            return None;
        }
        Some(Self { center, normal })
    }
}

pub struct Map {
    pub view: View,
    pub size: Vec2,
    stride: usize,
    cells: Vec<Vec<u32>>,
    runs: Vec<Run>,
    circles: HashMap<usize, Circle>,
}

pub struct Depth<'a> {
    pub pixels: &'a [u16],
    pub width: usize,
    pub height: usize,
}
// The projected edge can land just outside the rasterized surface. At a
// shallow viewing angle even the first covered pixel may be too close to
// pass a fixed depth test. Allow up to one pixel of the local depth slope,
// never extrapolating from clear pixels, flat occluders or large depth jumps.
pub(crate) fn visible_at(depth: f32, sample: impl Fn(i32, i32) -> f32) -> bool {
    const EPS: f32 = 0.0015;
    const MAX_SLOPE: f32 = 0.008;
    let continues = |a: f32, b: f32| {
        let delta = a - depth;
        let slope = b - a;
        b < 1.
            && slope.abs() <= MAX_SLOPE
            && delta * slope > 0.
            && delta.abs() <= slope.abs() + 0.0001
    };
    let center = sample(0, 0);
    let center_near = center < 1. && (center - depth).abs() <= MAX_SLOPE;
    if center < 1. && (center - depth).abs() <= EPS {
        return true;
    }
    for (x, y) in [
        (0, 1),
        (0, -1),
        (1, 0),
        (-1, 0),
        (1, 1),
        (-1, 1),
        (1, -1),
        (-1, -1),
    ] {
        let near = sample(x, y);
        if near >= 1. {
            continue;
        }
        if (near - depth).abs() <= EPS
            || (center_near && continues(center, near))
            || ((near - depth).abs() <= MAX_SLOPE && continues(near, sample(2 * x, 2 * y)))
        {
            return true;
        }
    }
    false
}

impl Depth<'_> {
    fn visible(&self, p: Vec3, size: Vec2) -> bool {
        let xy = (p.truncate() / size + 0.5) * Vec2::new(self.width as f32, self.height as f32);
        let (x, y) = (xy.x.floor() as i32, xy.y.floor() as i32);
        visible_at(p.z, |dx, dy| {
            let (col, row) = ((x + dx) as usize, (y + dy) as usize);
            if col >= self.width || row >= self.height {
                return 1.;
            }
            self.pixels[(self.height - 1 - row) * self.width + col] as f32 / 65535.
        })
    }
}

impl Map {
    pub fn build(view: View, size: Vec2, edges: &[Edge], depth: Depth<'_>) -> Option<Self> {
        let dims = (size / TILE).ceil().max(Vec2::ONE);
        let mut map = Self {
            view,
            size,
            stride: dims.x as usize,
            cells: vec![vec![]; (dims.x * dims.y) as usize],
            runs: vec![],
            circles: edges
                .chunk_by(|a, b| a.group == b.group)
                .filter_map(|rim| Circle::fit(rim).map(|c| (rim[0].group, c)))
                .collect(),
        };
        let mut budget = 1_000_000usize;
        for edge in edges {
            let mut corners = edge.corner;
            let mut ends = edge.ends;
            let cut = |p: Vec3| Vec3::from_slice(&view.cut).dot(p) + view.cut[3];
            let [a, b] = ends.map(cut);
            if a > 1e-7 && b > 1e-7 {
                continue;
            }
            if (a > 1e-7) != (b > 1e-7) {
                let i = usize::from(b > 1e-7);
                ends[i] = ends[0].lerp(ends[1], (a / (a - b)).clamp(0., 1.));
                corners[i] = false;
            }
            let [p, q] = ends.map(|v| {
                let (xy, z) = view.project(v);
                xy.extend(z)
            });
            let d = q - p;
            let mut start = 0f32;
            let mut end = 1f32;
            // Clip before stepping, including at extreme zoom.
            for axis in 0..2 {
                let bound = size[axis] * 0.5;
                if d[axis].abs() < 1e-6 {
                    if p[axis].abs() > bound {
                        end = -1.;
                    }
                } else {
                    let l = (-bound - p[axis]) / d[axis];
                    let h = (bound - p[axis]) / d[axis];
                    start = start.max(l.min(h));
                    end = end.min(l.max(h));
                }
            }
            if end < start {
                continue;
            }
            let steps = ((end - start) * d.truncate().length() / 2.).ceil().max(1.) as usize;
            budget = budget.checked_sub(steps)?;
            let mut first = None;
            let mut last = p;
            for n in 0..=steps {
                let t = start + (end - start) * (n as f32 / steps as f32);
                let pt = p + d * t;
                let visible = depth.visible(pt, size);
                if visible {
                    first.get_or_insert((pt, n == 0 && start == 0. && corners[0]));
                    last = pt;
                }
                if (!visible || n == steps)
                    && let Some((from, corner)) = first.take()
                {
                    let run = Run {
                        ends: [from, last],
                        corner: [corner, visible && end == 1. && corners[1]],
                        group: edge.group,
                    };
                    map.insert(run)?;
                }
            }
        }
        Some(map)
    }
    fn cell(&self, p: Vec2) -> usize {
        let ij = (p + self.size * 0.5) / TILE;
        (ij.y as usize).min(self.cells.len() / self.stride - 1) * self.stride
            + (ij.x as usize).min(self.stride - 1)
    }
    fn insert(&mut self, run: Run) -> Option<()> {
        if self.runs.len() >= 100_000 {
            return None;
        }
        let [a, b] = run.ends.map(Vec3::truncate);
        let count = (a.distance(b) / TILE).ceil().max(1.) as usize;
        for n in 0..=count {
            let c = self.cell(a.lerp(b, n as f32 / count as f32));
            let (x, y) = (c % self.stride, c / self.stride);
            for j in y.saturating_sub(1)..=(y + 1).min(self.cells.len() / self.stride - 1) {
                for i in x.saturating_sub(1)..=(x + 1).min(self.stride - 1) {
                    let cell = &mut self.cells[j * self.stride + i];
                    let id = self.runs.len() as u32;
                    if cell.last() != Some(&id) {
                        if cell.len() >= 4096 {
                            return None;
                        }
                        cell.push(id);
                    }
                }
            }
        }
        self.runs.push(run);
        Some(())
    }
    pub fn nearest(&self, cursor: Vec2) -> Option<Target> {
        let mut best = None;
        let mut score = f32::INFINITY;
        for &idx in &self.cells[self.cell(cursor)] {
            let run = self.runs[idx as usize];
            let [a, b] = run.ends;
            let d = (b - a).truncate();
            let t = ((cursor - a.truncate()).dot(d) / d.length_squared().max(1e-10)).clamp(0., 1.);
            for (i, p) in [a, b, a.lerp(b, t)].into_iter().enumerate() {
                let corner = i < 2;
                if corner && !run.corner[i] {
                    continue;
                }
                let pos = p.truncate();
                let dist = cursor.distance(pos);
                let cost = dist - if corner { RANGE } else { 0. };
                if dist <= RANGE
                    && cost < score
                    && let Some(point) = self.view.unproject(pos, p.z)
                {
                    best = Some(Target {
                        pos,
                        point,
                        corner,
                        group: run.group,
                        diameter: false,
                    });
                    score = cost;
                }
            }
        }
        best
    }
    // Intersect the diameter line with the actual opposite facet. Restrict
    // to visible runs on the same rim, never a nearby concentric edge.
    pub fn opposite(&self, anchor: Vec3, group: usize) -> Option<Target> {
        let circle = self.circles.get(&group)?;
        let radial = anchor - circle.center;
        let side = circle.normal.cross(radial).try_normalize()?;
        let start = self.runs.partition_point(|r| r.group < group);
        for run in self.runs[start..].iter().take_while(|r| r.group == group) {
            let [Some(a), Some(b)] = run.ends.map(|p| self.view.unproject(p.truncate(), p.z))
            else {
                continue;
            };
            let [l, h] = [a, b].map(|p| (p - circle.center).dot(side));
            if l.min(h) > 1e-6 || l.max(h) < -1e-6 {
                continue;
            }
            let t = if (l - h).abs() < 1e-8 {
                0.
            } else {
                (l / (l - h)).clamp(0., 1.)
            };
            let point = a.lerp(b, t);
            if (point - circle.center).dot(radial) >= 0. {
                continue;
            }
            let pos = self.view.project(point).0;
            if pos.distance(self.view.project(anchor).0) < 22. {
                continue;
            }
            return Some(Target {
                point,
                pos,
                corner: false,
                group,
                diameter: true,
            });
        }
        None
    }
    pub fn highlight(&self, target: Target) -> impl Iterator<Item = [Vec2; 2]> + '_ {
        let start = self.runs.partition_point(|r| r.group < target.group);
        self.runs[start..]
            .iter()
            .take_while(move |r| r.group == target.group)
            .map(|r| r.ends.map(Vec3::truncate))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::camera::Pose;
    fn sheet() -> Vec<Edge> {
        let a = [-0.5, 0., -0.5, 0.];
        let b = [0.5, 0., -0.5, 0.];
        let c = [0.5, 0., 0.5, 0.];
        let d = [-0.5, 0., 0.5, 0.];
        features(&[a, b, c, a, c, d], Vec3::ZERO, 1.)
    }
    fn project(edges: &[Edge], cut: [f32; 4], z: u16) -> Map {
        let view = View {
            camera: Pose::axis(0),
            span: 100.,
            cut,
            ..Default::default()
        };
        Map::build(
            view,
            Vec2::splat(200.),
            edges,
            Depth {
                pixels: &vec![z; 40_000],
                width: 200,
                height: 200,
            },
        )
        .unwrap()
    }
    #[test]
    fn corners_win_over_edges_and_flat_seams_are_ignored() {
        let edges = sheet();
        assert_eq!(edges.len(), 4);
        let map = project(&edges, [0.; 4], 32768);
        assert!(map.nearest(Vec2::ZERO).is_none());
        let hit = map.nearest(Vec2::new(46., -48.)).unwrap();
        assert!(hit.corner);
        assert!(hit.point.distance(Vec3::new(0.5, 0., 0.5)) < 1e-5);
        let edge = map.nearest(Vec2::new(52., 10.)).unwrap();
        assert!(!edge.corner);
        assert!(edge.point.distance(Vec3::new(0.5, 0., -0.1)) < 1e-5);
        assert!(map.nearest(Vec2::new(59., 10.)).is_none());
    }
    #[test]
    fn clipping_and_depth_reject_hidden_targets() {
        let edges = sheet();
        let cursor = Vec2::new(50., 0.);
        let map = project(&edges, [1., 0., 0., 0.], 32768);
        assert!(map.nearest(cursor).is_none());
        assert!(map.nearest(-cursor).is_some());
        for z in [0, 20000, 65535] {
            assert!(project(&edges, [0.; 4], z).nearest(cursor).is_none());
        }
    }
    fn ring() -> Vec<Edge> {
        let mut vertices = vec![];
        let at = |i: usize| {
            let a = (i % 64) as f32 * std::f32::consts::TAU / 64.;
            [a.cos() * 0.5, 0., a.sin() * 0.5, 0.]
        };
        for i in 0..64 {
            vertices.extend([[0.; 4], at(i), at(i + 1)]);
        }
        features(&vertices, Vec3::ZERO, 1.)
    }
    #[test]
    fn a_round_rim_lights_as_one_edge_without_false_corners() {
        let edges = ring();
        assert_eq!(edges.len(), 64);
        assert!(edges.iter().all(|e| e.corner == [false, false]));
        let map = project(&edges, [0.; 4], 32768);
        let target = map.nearest(Vec2::new(52., 0.)).unwrap();
        assert_eq!(map.highlight(target).count(), 64);
        let opposite = map.opposite(target.point, target.group).unwrap();
        assert!(opposite.diameter);
        assert!((opposite.point + target.point).length() < 1e-5);
        // The far side is clipped or occluded.
        let half = project(&edges, [-1., 0., 0., 0.], 32768);
        assert!(half.opposite(target.point, target.group).is_none());
    }
    #[test]
    fn depth_fallback_rejects_background_flat_occluders_and_discontinuities() {
        let visible = |a, b| {
            visible_at(0.5, |x, y| match (x, y) {
                (0, 1) => a,
                (0, 2) => b,
                _ => 1.,
            })
        };
        assert!(visible(0.497, 0.494));
        assert!(!visible(0.497, 0.497));
        assert!(!visible(0.497, 1.));
        assert!(!visible(0.497, 0.43));
        assert!(!visible(0.497, 0.503));
    }

    #[test]
    fn shallow_rim_is_continuous_but_still_stops_at_occluders() {
        let edges = ring();
        let size = Vec2::new(400., 200.);
        let view = View {
            camera: Pose {
                pitch: 1.28,
                ..Pose::axis(0)
            },
            span: 280.,
            perspective: 1.,
            ..Default::default()
        };
        // Rasterize a tilted disk with an off-center sample per pixel.
        // On its plane (model Y = 0), projected depth is linear in screen Y.
        let mut pixels = vec![u16::MAX; 400 * 200];
        for row in 0..200 {
            let y = row as f32 + 0.875 - size.y * 0.5;
            let d = 0.5 + 0.275 * y * view.camera.pitch.tan() / view.span;
            for col in 0..400 {
                let x = col as f32 + 0.375 - size.x * 0.5;
                if view
                    .unproject(Vec2::new(x, y), d)
                    .is_some_and(|p| p.length_squared() <= 0.25)
                {
                    pixels[(199 - row) * 400 + col] = (d * 65535.).round() as u16;
                }
            }
        }
        let build = |pixels: &[u16]| {
            Map::build(
                view,
                size,
                &edges,
                Depth {
                    pixels,
                    width: 400,
                    height: 200,
                },
            )
            .unwrap()
        };
        let map = build(&pixels);
        assert_eq!(map.runs.len(), edges.len());
        for (i, run) in map.runs.iter().enumerate() {
            let next = map.runs[(i + 1) % map.runs.len()];
            assert!(
                run.ends[1].distance(next.ends[0]) < 0.001,
                "gap at {:?} to {:?}",
                run.ends[1],
                next.ends[0]
            );
        }
        let far = view.project(-0.5 * Vec3::Z).0;
        let near = view.project(0.5 * Vec3::Z).0;
        let hit = map.nearest(near).unwrap();
        assert!(map.opposite(hit.point, hit.group).is_some());
        for row in pixels.chunks_mut(400).take(100) {
            row[170..230].fill(15000);
        }
        let blocked = build(&pixels);
        assert!(blocked.nearest(far).is_none());
        assert!(blocked.opposite(hit.point, hit.group).is_none());
        assert!(blocked.nearest(near).is_some());
    }
    #[test]
    fn an_ellipse_or_open_chain_is_not_a_circle() {
        let mut oval = ring();
        for e in &mut oval {
            for p in &mut e.ends {
                p.x *= 1.03
            }
        }
        assert!(Circle::fit(&oval).is_none());
        let mut arc = ring();
        arc[0].corner[0] = true;
        assert!(Circle::fit(&arc).is_none());
    }
    #[test]
    fn tilted_diameter_stays_on_the_mesh_in_perspective() {
        let edges = ring();
        let mut map = project(&edges, [0.; 4], 32768);
        map.view.camera = Pose::default();
        map.view.perspective = 1.;
        for (run, e) in map.runs.iter_mut().zip(&edges) {
            run.ends = e.ends.map(|v| {
                let (xy, d) = map.view.project(v);
                xy.extend(d)
            });
        }
        for e in &edges {
            let p = e.ends[0].lerp(e.ends[1], 0.2);
            let target = map.opposite(p, e.group).unwrap();
            assert!((target.point + p).length() < 1e-5);
            assert!(map.view.project(-p).0.distance(target.pos) < 0.001);
        }
    }
    #[test]
    fn snap_hover_is_idle_on_plain_faces_and_within_one_corner() {
        use crate::pointer;
        use eframe::egui::{Pos2, Rect, Vec2 as Size};
        let map = project(&sheet(), [0.; 4], 32768);
        pointer::leave();
        pointer::begin(1.);
        pointer::features(
            Rect::from_min_size(Pos2::ZERO, Size::splat(200.)),
            std::sync::Arc::new(map),
        );
        pointer::finish();
        let motion = |x: isize, y: isize| pointer::forward((y << 16) | x, false);
        for i in 0..1000 {
            assert!(!motion(70 + i % 60, 100))
        }
        assert!(motion(148, 50));
        for i in 0..1000 {
            assert!(!motion(146 + i % 9, 50))
        }
        assert!(motion(150, 80));
        assert!(motion(150, 85));
        assert!(motion(100, 100));
        assert!(!motion(110, 110));
        pointer::leave();
    }
}
