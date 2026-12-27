//! Fixed-cost CPU rasterizer. No file system, network, window or driver access.
use super::stl;
use glam::{Mat3, Vec2, Vec3};

pub const MAX_BYTES: usize = 16 * 1024 * 1024;
const MAX_FACES: usize = 300_000;
pub const MAX_EDGE: usize = 512;

fn faces(data: &[u8], mut visit: impl FnMut([Vec3; 3]) -> Option<()>) -> Option<()> {
    if data.len() > MAX_BYTES {
        return None;
    }
    if data.len() >= 84 {
        let n = u32::from_le_bytes(data[80..84].try_into().ok()?) as usize;
        if data[..84].contains(&0) || n.checked_mul(50) == Some(data.len() - 84) {
            if n == 0 || n > MAX_FACES || data.len() != 84 + 50 * n {
                return None;
            }
            for t in data[84..].as_chunks::<50>().0 {
                visit(stl::vertices(t))?;
            }
            return Some(());
        }
    }
    let mut lines = std::str::from_utf8(data)
        .ok()?
        .trim_start_matches('\u{feff}')
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(str::split_ascii_whitespace);
    let eq = |a: &str, b: &str| a.eq_ignore_ascii_case(b);
    if !eq(lines.next()?.next()?, "solid") {
        return None;
    }
    for n in 0..=MAX_FACES {
        let mut header = lines.next()?;
        let word = header.next()?;
        if eq(word, "endsolid") {
            return (n > 0 && lines.next().is_none()).then_some(());
        }
        if n == MAX_FACES || !eq(word, "facet") || !eq(header.next()?, "normal") {
            return None;
        }
        stl::vector(header).ok()?;
        let mut outer = lines.next()?;
        if !eq(outer.next()?, "outer") || !eq(outer.next()?, "loop") {
            return None;
        }
        let mut tri = [Vec3::ZERO; 3];
        for p in &mut tri {
            let mut line = lines.next()?;
            if !eq(line.next()?, "vertex") {
                return None;
            }
            *p = stl::vector(line).ok()?;
        }
        if !eq(lines.next()?.next()?, "endloop") || !eq(lines.next()?.next()?, "endfacet") {
            return None;
        }
        visit(tri)?;
    }
    None
}

pub fn render(data: &[u8], edge: usize) -> Option<Vec<u32>> {
    if !(1..=MAX_EDGE).contains(&edge) {
        return None;
    }
    let right = Vec3::new(0.8, 0.6, 0.);
    let eye = Vec3::new(0.6, -0.8, 0.65).normalize();
    let view = Mat3::from_cols(right, right.cross(eye), eye).transpose();
    let mut triangles = Vec::new();
    let mut lo = Vec3::splat(f32::INFINITY);
    let mut hi = -lo;
    faces(data, |tri| {
        if tri
            .iter()
            .any(|p| !p.is_finite() || p.abs().max_element() > 1e15)
        {
            return None;
        }
        let tri = tri.map(|p| view * p);
        if (tri[1] - tri[0]).cross(tri[2] - tri[0]) == Vec3::ZERO {
            return Some(());
        }
        for p in tri {
            lo = lo.min(p);
            hi = hi.max(p)
        }
        if triangles.len() == triangles.capacity() {
            triangles.try_reserve_exact(4096).ok()?
        }
        triangles.push(tri);
        Some(())
    })?;
    let extent = (hi - lo).truncate().max_element();
    if !extent.is_finite() || extent <= 1e-12 {
        return None;
    }
    let n = edge * 2;
    let mid = (lo + hi) * 0.5;
    let scale = n as f32 * 0.82 / extent;
    let mut depth = vec![f32::NEG_INFINITY; n * n];
    let mut pixels = vec![0u32; n * n];
    let mut budget = 24_000_000usize;
    let light = Vec3::new(-0.45, -0.75, 0.49).normalize();
    for tri in triangles {
        let [a, b, c] = tri.map(|p| (p - mid) * scale + Vec3::splat(n as f32 * 0.5));
        let u = b - a;
        let v = c - a;
        let normal = u.cross(v);
        if normal.z.abs() < 1e-6 {
            continue;
        }
        let norm = normal.normalize() * normal.z.signum();
        let bright = 0.46 + 0.52 * norm.dot(light).max(0.) + 0.10 * norm.z;
        let color = 0xff000000
            | ((179. * bright) as u32) << 16
            | ((210. * bright) as u32) << 8
            | ((231. * bright).min(255.) as u32);
        let [x0, y0] = a
            .min(b)
            .min(c)
            .truncate()
            .floor()
            .to_array()
            .map(|p| (p as usize).min(n));
        let [x1, y1] = a
            .max(b)
            .max(c)
            .truncate()
            .ceil()
            .to_array()
            .map(|p| (p as usize).min(n));
        budget = budget.checked_sub((x1 - x0) * (y1 - y0))?;
        for y in y0..y1 {
            for x in x0..x1 {
                let d = Vec2::new(x as f32 + 0.5, y as f32 + 0.5) - a.truncate();
                let s = d.perp_dot(v.truncate()) / normal.z;
                let t = u.truncate().perp_dot(d) / normal.z;
                if s < 0. || t < 0. || s + t > 1. {
                    continue;
                }
                let z = a.z + u.z * s + v.z * t;
                let i = y * n + x;
                if z > depth[i] {
                    depth[i] = z;
                    pixels[i] = color
                }
            }
        }
    }
    // Downsample transparent black and opaque BGRA together for premultiplied edges.
    let mut out = vec![0u32; edge * edge];
    for (i, pixel) in out.iter_mut().enumerate() {
        let j = 2 * (i / edge * n + i % edge);
        for shift in [0, 8, 16, 24] {
            let sum = [j, j + 1, j + n, j + n + 1]
                .map(|k| (pixels[k] >> shift) & 255u32)
                .iter()
                .sum::<u32>();
            *pixel |= ((sum + 2) / 4) << shift;
        }
    }
    out.iter().any(|p| *p != 0).then_some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    const ASCII:&[u8]=b"solid flat\nfacet normal 0 0 1\nouter loop\nvertex 0 0 0\nvertex 1 0 0\nvertex 0 1 0\nendloop\nendfacet\nendsolid flat";
    fn binary(n: usize) -> Vec<u8> {
        let mut bytes = vec![0; 84 + n * 50];
        bytes[80..84].copy_from_slice(&(n as u32).to_le_bytes());
        for t in bytes[84..].as_chunks_mut::<50>().0 {
            for k in [24, 40] {
                t[k..k + 4].copy_from_slice(&1f32.to_le_bytes());
            }
        }
        bytes
    }
    #[test]
    fn formats_sizes_and_alpha() {
        for n in [48, 96, 256, 512] {
            let px = render(ASCII, n).unwrap();
            assert_eq!(px, render(&binary(1), n).unwrap());
            assert_eq!(px[0], 0);
            assert!(px.iter().any(|p| p >> 24 == 255));
            assert!(px.iter().all(|p| (p & 255) <= p >> 24));
        }
    }
    #[test]
    fn bad_inputs() {
        let mut b = binary(1);
        assert!(render(&b[..133], 64).is_none());
        assert!(render(&ASCII[..62], 64).is_none());
        b[84..].fill(0);
        assert!(render(&b, 64).is_none());
        b[80..84].fill(255);
        assert!(render(&b, 64).is_none());
        assert!(render(ASCII, 513).is_none());
        assert!(render(&binary(1000), 128).is_none());
    }
    #[test]
    fn concurrent_shapes_and_replaced_content() {
        // Four simultaneous batches. Alter the same backing bytes each time,
        // including a long, flat part. Repeated renders should be identical.
        std::thread::scope(|scope| {
            for batch in 0..4 {
                scope.spawn(move || {
                    let mut data = binary(1);
                    let mut previous = None;
                    for i in 0..25 {
                        let length = (batch * 25 + i + 1) as f32 / 20.;
                        data[108..112].copy_from_slice(&length.to_le_bytes());
                        for size in [48, 96, 256] {
                            let image = render(&data, size).unwrap();
                            assert_eq!(image, render(&data, size).unwrap());
                            if size == 256 {
                                assert_ne!(previous.as_ref(), Some(&image));
                                previous = Some(image);
                            }
                        }
                    }
                });
            }
        });
    }
}
