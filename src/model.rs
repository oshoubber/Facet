//! CPU-side imports. Positions stay in source units. A flat STL needs only
//! one 16-byte stream, with no vertex hashing or second copy for upload.
use crate::scene;
use glam::Vec3;
use std::{
    fs::File,
    io::{BufRead, BufReader, Read},
    path::Path,
    sync::atomic::{AtomicUsize, Ordering::Relaxed},
};

pub type Result<T> = std::result::Result<T, String>;
pub const TYPES: [&str; 4] = ["stl", "obj", "glb", "gltf"];
pub const MAX_TRIANGLES: usize = 20_000_000;
pub const MAX_BYTES: u64 = 1_200_000_000;
pub const LIMIT: &str = "This file exceeds the viewer’s memory limit.";
pub const EMPTY: &str = "No visible triangles in this model.";

#[derive(Default)]
pub struct Progress(pub AtomicUsize);
impl Progress {
    pub fn cancel(&self) {
        self.0.store(usize::MAX, Relaxed);
    }
    pub fn mark(&self, done: usize, total: usize) -> Result<()> {
        let pct = (done * 100)
            .checked_div(total)
            .map_or(0, |n| n.clamp(1, 100));
        self.0
            .try_update(Relaxed, Relaxed, |old| (old != usize::MAX).then_some(pct))
            .map_err(|_| "Cancelled".to_owned())?;
        Ok(())
    }
}

pub struct Batch {
    pub start: i32,
    pub count: i32,
    pub image: Option<usize>,
    pub alpha_cutoff: f32,
}
pub struct Model {
    pub vertices: Vec<[f32; 4]>,
    pub paint: Vec<[f32; 3]>,
    pub images: Vec<image::RgbaImage>,
    pub batches: Vec<Batch>,
    pub min: Vec3,
    pub max: Vec3,
    pub radius: f32,
}
impl Default for Model {
    fn default() -> Self {
        Self {
            vertices: vec![],
            paint: vec![],
            images: vec![],
            batches: vec![],
            min: Vec3::splat(f32::INFINITY),
            max: Vec3::splat(f32::NEG_INFINITY),
            radius: 0.,
        }
    }
}
impl Model {
    #[inline]
    pub fn triangle(&mut self, points: [Vec3; 3], normals: Option<[Vec3; 3]>) -> Result<bool> {
        if self.vertices.len() >= MAX_TRIANGLES * 3 {
            return Err(LIMIT.into());
        }
        let [a, b, c] = points;
        let face = (b - a).cross(c - a);
        if !face.is_finite() {
            return Err("Invalid or excessively large vertex coordinates.".into());
        }
        let Some(normal) = face.try_normalize() else {
            return Ok(false);
        };
        let encode = |n: Vec3| {
            let pack = |x: f32| (x * 127.).round() as i8 as u8;
            f32::from_le_bytes([pack(n.x), pack(n.y), pack(n.z), 0])
        };
        // Most STL faces share a single normal between all three corners.
        let packed = normals.map_or_else(|| [encode(normal); 3], |ns| ns.map(encode));
        for (v, xyz) in points.into_iter().zip(packed) {
            self.vertices.push([v.x, v.y, v.z, xyz]);
            self.min = self.min.min(v);
            self.max = self.max.max(v);
        }
        Ok(true)
    }
    pub fn finish(mut self) -> Result<Self> {
        if self.vertices.is_empty() {
            return Err(EMPTY.into());
        }
        if !(self.max - self.min).length().is_finite() {
            return Err("Invalid model dimensions.".into());
        }
        // Measure the occupied sphere on the worker. A tilted disk only occupies a fraction of its box.
        let center = self.min + (self.max - self.min) * 0.5;
        self.radius = self
            .vertices
            .iter()
            .map(|v| (Vec3::new(v[0], v[1], v[2]) - center).length_squared())
            .fold(0.0, f32::max)
            .sqrt();
        if self.batches.is_empty() {
            self.batches.push(Batch {
                start: 0,
                count: self.vertices.len() as i32,
                image: None,
                alpha_cutoff: 0.,
            });
        }
        Ok(self)
    }
}

pub fn open(path: &Path, progress: &Progress) -> Result<Model> {
    let kind = path
        .extension()
        .and_then(|x| x.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if !TYPES.contains(&kind.as_str()) {
        return Err("Choose an STL, OBJ, GLB or glTF file.".into());
    }
    let file = File::open(path).map_err(|e| e.to_string())?;
    let len = file.metadata().map_err(|e| e.to_string())?.len();
    if len > MAX_BYTES {
        return Err(LIMIT.into());
    }
    let mut reader = BufReader::with_capacity(256 * 1024, file);
    if kind == "stl" {
        let head = reader.fill_buf().map_err(|e| e.to_string())?;
        if head.len() >= 84 {
            let count = u32::from_le_bytes(head[80..84].try_into().unwrap()) as usize;
            let expected = 84 + count as u64 * 50;
            // A binary header may itself start with the word 'solid'.
            if expected == len || head[..84].contains(&0) {
                if count > MAX_TRIANGLES {
                    return Err(LIMIT.into());
                }
                if expected > len {
                    return Err("The binary STL is incomplete.".into());
                }
                reader.consume(84);
                return binary(reader, count, progress);
            }
        }
    }
    match kind.as_str() {
        "obj" | "stl" => text(reader, kind == "obj", len as usize, progress),
        _ => scene::read(path, reader, progress),
    }
}

fn binary(mut reader: impl Read, count: usize, progress: &Progress) -> Result<Model> {
    let mut m = Model::default();
    m.vertices.try_reserve_exact(count * 3).map_err(|_| LIMIT)?;
    let mut block = vec![0; 50 * 4096];
    for start in (0..count).step_by(4096) {
        progress.mark(start, count)?;
        let data = &mut block[..50 * (count - start).min(4096)];
        reader
            .read_exact(data)
            .map_err(|_| "Incomplete STL triangle data.")?;
        for t in data.as_chunks::<50>().0 {
            let f = |i: usize| f32::from_le_bytes(t[i..i + 4].try_into().unwrap());
            let p = |i: usize| Vec3::new(f(i), f(i + 4), f(i + 8));
            m.triangle([p(12), p(24), p(36)], None)?;
        }
    }
    m.finish()
}

fn vector(mut words: std::str::SplitAsciiWhitespace<'_>) -> Result<Vec3> {
    let mut scalar = || {
        words
            .next()
            .and_then(|s| s.parse::<f32>().ok())
            .filter(|f| f.is_finite())
            .ok_or("Invalid vertex.")
    };
    Ok(Vec3::new(scalar()?, scalar()?, scalar()?))
}
fn lookup(values: &[Vec3], word: &str) -> Result<Vec3> {
    let i = word.parse::<i32>().map_err(|_| "Invalid OBJ index.")? as i64;
    let index = if i < 0 {
        values.len() as i64 + i
    } else {
        i - 1
    };
    values
        .get(index as usize)
        .copied()
        .ok_or_else(|| "OBJ index out of range.".into())
}
fn text(mut reader: impl BufRead, obj: bool, len: usize, progress: &Progress) -> Result<Model> {
    let mut m = Model::default();
    let (mut pts, mut ns) = (Vec::new(), Vec::new());
    let mut tri = [Vec3::ZERO; 3];
    let mut n = 0;
    let mut done = 0;
    // Reuse the allocation for ordinary lines, and bound memory on malformed
    // text files with no newline. OBJ faces can span many thousands of points.
    const MAX_LINE: u64 = 8 << 20;
    let mut line = String::with_capacity(128);
    for idx in 0usize.. {
        if idx % 4096 == 0 {
            progress.mark(done, len)?;
        }
        line.clear();
        let bytes = reader
            .by_ref()
            .take(MAX_LINE + 1)
            .read_line(&mut line)
            .map_err(|_| "Invalid text or truncated model.")?;
        if bytes == 0 {
            break;
        }
        done += bytes;
        if bytes as u64 > MAX_LINE || done as u64 > MAX_BYTES {
            return Err(LIMIT.into());
        }
        let mut words = line
            .trim_start_matches('\u{feff}')
            .split('#')
            .next()
            .unwrap_or("")
            .split_ascii_whitespace();
        let Some(key) = words.next() else { continue };
        if !obj {
            if key.eq_ignore_ascii_case("vertex") {
                tri[n] = vector(words)?;
                n += 1;
                if n == 3 {
                    m.triangle(tri, None)?;
                    n = 0;
                }
            } else if n != 0 {
                return Err("Incomplete ASCII STL facet.".into());
            }
            continue;
        }
        if pts.len() + ns.len() > MAX_TRIANGLES * 2 {
            return Err(LIMIT.into());
        }
        match key {
            "v" => pts.push(vector(words)?),
            "vn" => ns.push(vector(words)?.normalize_or_zero()),
            "f" => {
                let mut normals = [Vec3::ZERO; 3];
                let mut count = 0;
                for word in words {
                    let mut parts = word.split('/');
                    let k = count.min(2);
                    tri[k] = lookup(&pts, parts.next().unwrap_or(""))?;
                    normals[k] = match parts.nth(1) {
                        Some(s) if !s.is_empty() => lookup(&ns, s)?,
                        _ => Vec3::ZERO,
                    };
                    if k == 2 {
                        m.triangle(
                            tri,
                            normals.iter().all(|n| *n != Vec3::ZERO).then_some(normals),
                        )?;
                        tri[1] = tri[2];
                        normals[1] = normals[2];
                    }
                    count += 1;
                }
                if count < 3 {
                    return Err("Incomplete OBJ face.".into());
                }
            }
            _ => {}
        }
    }
    if n != 0 {
        return Err("Incomplete ASCII STL facet.".into());
    }
    m.finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn binary_skips_empty_triangles() {
        let mut bytes = [0u8; 100];
        bytes[12..16].copy_from_slice(&2f32.to_le_bytes());
        bytes[28..32].copy_from_slice(&1f32.to_le_bytes());
        let m = binary(&bytes[..], 2, &Progress::default()).unwrap();
        assert_eq!(m.vertices.len(), 3);
        assert_eq!(m.max, Vec3::new(2., 1., 0.));
        assert!(binary(&bytes[..], 3, &Progress::default()).is_err());
    }
    #[test]
    fn ascii_and_obj() {
        for (data, obj, count) in [
            (
                "solid x\nfacet normal 0 0 1\nouter loop\nvertex 0 0 0\n vertex 0 1 0\nvertex 1 0 0\nendloop\nendfacet\nendsolid",
                false,
                3,
            ),
            (
                "v 0 0 0\nv 1 0 0\nv 1 1 0\nv 0 1 0\nvn 0 0 1\nf -4//1 -3//1 -2//1 -1//1",
                true,
                6,
            ),
        ] {
            assert_eq!(
                text(data.as_bytes(), obj, data.len(), &Progress::default())
                    .unwrap()
                    .vertices
                    .len(),
                count
            )
        }
    }
    #[test]
    fn obj_bom_and_oversized_lines() {
        let obj = "\u{feff}v 0 0 0\r\nv 1 0 0\r\nv 0 1 0\r\nf 1 2 3";
        assert!(text(obj.as_bytes(), true, obj.len(), &Progress::default()).is_ok());
        let too_long = BufReader::new(std::io::repeat(b' ').take(9 << 20));
        assert_eq!(
            text(too_long, false, 9 << 20, &Progress::default())
                .err()
                .as_deref(),
            Some(LIMIT)
        );
    }
    #[test]
    fn rejects_bad_input() {
        for s in ["f 0 0 0", "v NaN 1 1", "vertex 0 0 1", "v 1 2 3\nf -2 -1 1"] {
            assert!(text(s.as_bytes(), true, s.len(), &Progress::default()).is_err())
        }
        assert!(open(Path::new("part.3mf"), &Progress::default()).is_err());
        let p = Progress::default();
        p.cancel();
        assert!(p.mark(0, 10).is_err());
    }
}
