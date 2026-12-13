//! A beveled ribbon trefoil for the empty viewport. The moving frame is
//! periodic, so the seam closes cleanly. Built once, rendered by the model shader.
use crate::model::Model;
use glam::Vec3;
use std::f32::consts::TAU;
fn center(t: f32) -> Vec3 {
    Vec3::new(
        t.sin() + 2. * (2. * t).sin(),
        t.cos() - 2. * (2. * t).cos(),
        -0.94 * (3. * t).sin(),
    )
}
pub fn knot() -> Model {
    const N: usize = 192;
    let ring = |i: usize| {
        let t = i as f32 * TAU / N as f32;
        let tangent = (center(t + 0.001) - center(t - 0.001)).normalize();
        let radial = tangent.cross(Vec3::Z).normalize();
        let up = radial.cross(tangent);
        let (s, c) = (0.45 + 0.42 * (3. * t).sin()).sin_cos();
        [
            (0.42, 0.51),
            (0.55, 0.38),
            (0.55, -0.38),
            (0.42, -0.51),
            (-0.42, -0.51),
            (-0.55, -0.38),
            (-0.55, 0.38),
            (-0.42, 0.51),
        ]
        .map(|(x, y)| center(t) + radial * (x * c - y * s) + up * (y * c + x * s))
    };
    let rings: Vec<_> = (0..N).map(ring).collect();
    let mut m = Model::default();
    m.vertices.reserve_exact(N * 8 * 6);
    for i in 0..N {
        let (a, b) = (&rings[i], &rings[(i + 1) % N]);
        for j in 0..8 {
            let k = (j + 1) % 8;
            let n = |i: usize| {
                (rings[(i + 1) % N][j] - rings[(i + N - 1) % N][j])
                    .cross(rings[i][k] - rings[i][j])
                    .normalize()
            };
            let p = n(i);
            let q = n((i + 1) % N);
            m.triangle([a[j], b[j], b[k]], Some([p, q, q])).unwrap();
            m.triangle([a[j], b[k], a[k]], Some([p, q, p])).unwrap();
        }
    }
    let mut m = m.finish().unwrap();
    m.radius = (m.max - m.min).length() * 0.5;
    m
}
