//! CPU-side imports. Positions stay in source units. A flat STL needs only
//! one 16-byte stream, with no vertex hashing or second copy for upload.
use crate::scene;
mod material;
mod ply;
mod poly;
mod three_mf;
use glam::Vec3;
use std::{
    fs::File,
    io::{BufRead, BufReader, Read},
    path::Path,
    sync::atomic::{AtomicUsize, Ordering::Relaxed},
};

pub type Result<T> = std::result::Result<T, String>;
// Only individually registrable extensions. Gzip is a wrapper and MTL is a sidecar.
pub const TYPES: [&str; 8] = ["stl", "obj", "glb", "gltf", "ply", "off", "vtk", "3mf"];

#[test]
fn packaged_open_with_matches_viewer() {
    let mut reader = quick_xml::Reader::from_str(include_str!("../store/AppxManifest.xml"));
    let mut types = Vec::new();
    loop {
        match reader.read_event().unwrap() {
            quick_xml::events::Event::Start(e) if e.local_name().as_ref() == "FileType" => {
                types.push(reader.read_text(e.name()).unwrap().into_inner());
            }
            quick_xml::events::Event::Eof => break,
            _ => (),
        }
    }
    assert_eq!(types, TYPES.map(|ext| format!(".{ext}")));
}
pub const NAMES: [&str; TYPES.len()] = [
    "Stereolithography",
    "Wavefront",
    "Binary glTF",
    "glTF scene",
    "Polygon mesh",
    "Object File Format",
    "PolyData",
    "3D print",
];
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
    // Adjacent draws with the same texture and cutoff share a single draw call.
    pub fn batch(&mut self, start: i32, image: Option<usize>, alpha_cutoff: f32) -> Result<()> {
        let count = self.vertices.len() as i32 - start;
        if count > 0 {
            if let Some(last) = self.batches.last_mut()
                && last.image == image
                && last.alpha_cutoff == alpha_cutoff
            {
                last.count += count;
            } else {
                if self.batches.len() >= 100_000 {
                    return Err(LIMIT.into());
                }
                self.batches.push(Batch {
                    start,
                    count,
                    image,
                    alpha_cutoff,
                });
            }
        }
        Ok(())
    }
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
    let ext = |p: &Path| {
        p.extension()
            .unwrap_or_default()
            .to_string_lossy()
            .to_ascii_lowercase()
    };
    let mut kind = ext(path);
    let gzip = kind == "gz";
    if gzip {
        kind = ext(&path.with_extension(""));
    }
    if !TYPES.contains(&kind.as_str()) || gzip && !matches!(kind.as_str(), "stl" | "obj") {
        return Err("Choose STL, OBJ, GLB, glTF, PLY, OFF, VTK or 3MF.".into());
    }
    let file = File::open(path).map_err(|e| e.to_string())?;
    let len = file.metadata().map_err(|e| e.to_string())?.len();
    if len > MAX_BYTES {
        return Err(LIMIT.into());
    }
    let reader = BufReader::with_capacity(256 * 1024, file);
    if gzip {
        let decoder = flate2::bufread::MultiGzDecoder::new(reader);
        return mesh(
            path,
            BufReader::with_capacity(256 * 1024, decoder),
            kind == "obj",
            None,
            progress,
        );
    }
    match kind.as_str() {
        "obj" | "stl" => mesh(path, reader, kind == "obj", Some(len), progress),
        "ply" => ply::read(reader, progress),
        "off" => poly::off(reader, progress),
        "vtk" => poly::vtk(reader, progress),
        "3mf" => three_mf::read(reader, progress),
        _ => scene::read(path, reader, progress),
    }
}

fn mesh(
    path: &Path,
    mut reader: impl BufRead,
    obj: bool,
    len: Option<u64>,
    progress: &Progress,
) -> Result<Model> {
    let mut head = Vec::new();
    if !obj {
        // A gzip reader can return a short block at a member boundary.
        reader
            .by_ref()
            .take(84)
            .read_to_end(&mut head)
            .map_err(|e| e.to_string())?;
        if head.len() == 84 {
            let count = u32::from_le_bytes(head[80..84].try_into().unwrap()) as usize;
            let expected = 84 + count as u64 * 50;
            // A binary header may itself start with the word 'solid'.
            if Some(expected) == len || head.contains(&0) {
                if count > MAX_TRIANGLES {
                    return Err(LIMIT.into());
                }
                if len.is_some_and(|n| expected > n) {
                    return Err("The binary STL is incomplete.".into());
                }
                let model = binary(&mut reader, count, len.is_some(), progress)?;
                // Read through the trailer so a corrupt gzip CRC cannot pass.
                if len.is_none() && !reader.fill_buf().map_err(|e| e.to_string())?.is_empty() {
                    return Err("Unexpected data after gzip STL.".into());
                }
                return Ok(model);
            }
        }
    }
    text(
        head.as_slice().chain(reader),
        obj.then_some(path),
        len.unwrap_or(0) as usize,
        progress,
    )
}

fn binary(
    mut reader: impl Read,
    count: usize,
    verified_size: bool,
    progress: &Progress,
) -> Result<Model> {
    let mut m = Model::default();
    // Preserve one allocation for regular STL files. Gzip headers do not
    // establish the uncompressed size, so don't trust their triangle counts.
    let reserve = if verified_size {
        count
    } else {
        count.min(65536)
    };
    m.vertices
        .try_reserve_exact(reserve * 3)
        .map_err(|_| LIMIT)?;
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
fn lookup<T: Copy>(values: &[T], word: &str) -> Result<T> {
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
fn text(
    mut reader: impl BufRead,
    path: Option<&Path>,
    len: usize,
    progress: &Progress,
) -> Result<Model> {
    let mut m = Model::default();
    let (mut pts, mut ns, mut uv) = (Vec::new(), Vec::new(), Vec::new());
    let mut materials = material::Library::default();
    let mut current = None;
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
        let Some(path) = path else {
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
        };
        if pts.len() + ns.len() + uv.len() > MAX_TRIANGLES * 3 {
            return Err(LIMIT.into());
        }
        match key {
            "v" => pts.push(vector(words)?),
            "vn" => ns.push(vector(words)?.normalize_or_zero()),
            "vt" => {
                let mut coord = || {
                    words
                        .next()
                        .and_then(|s| s.parse::<f32>().ok())
                        .filter(|v| v.is_finite())
                };
                uv.push([coord().unwrap_or(0.), 1. - coord().unwrap_or(0.)]);
            }
            "mtllib" => materials.read(path, material::rest(&line), progress)?,
            "usemtl" => current = materials.select(material::rest(&line), &mut m)?,
            "f" => {
                let mut coords = [None; 3];
                let mut normals = [Vec3::ZERO; 3];
                let mut count = 0;
                for word in words {
                    let mut parts = word.split('/');
                    let k = count.min(2);
                    tri[k] = lookup(&pts, parts.next().unwrap_or(""))?;
                    coords[k] = match parts.next() {
                        Some(s) if !s.is_empty() && !uv.is_empty() => Some(lookup(&uv, s)?),
                        _ => None,
                    };
                    normals[k] = match parts.next() {
                        Some(s) if !s.is_empty() => lookup(&ns, s)?,
                        _ => Vec3::ZERO,
                    };
                    if k == 2 {
                        if m.triangle(
                            tri,
                            normals.iter().all(|n| *n != Vec3::ZERO).then_some(normals),
                        )? {
                            material::paint(&mut m, current, coords)?;
                        }
                        coords[1] = coords[2];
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
        let m = binary(&bytes[..], 2, true, &Progress::default()).unwrap();
        assert_eq!(m.vertices.len(), 3);
        assert_eq!(m.max, Vec3::new(2., 1., 0.));
        assert!(binary(&bytes[..], 3, true, &Progress::default()).is_err());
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
                text(
                    data.as_bytes(),
                    obj.then_some(Path::new("test.obj")),
                    data.len(),
                    &Progress::default()
                )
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
        assert!(
            text(
                obj.as_bytes(),
                Some(Path::new("test.obj")),
                obj.len(),
                &Progress::default()
            )
            .is_ok()
        );
        let too_long = BufReader::new(std::io::repeat(b' ').take(9 << 20));
        assert_eq!(
            text(too_long, None, 9 << 20, &Progress::default())
                .err()
                .as_deref(),
            Some(LIMIT)
        );
    }
    #[test]
    fn rejects_bad_input() {
        for s in ["f 0 0 0", "v NaN 1 1", "vertex 0 0 1", "v 1 2 3\nf -2 -1 1"] {
            assert!(
                text(
                    s.as_bytes(),
                    Some(Path::new("test.obj")),
                    s.len(),
                    &Progress::default()
                )
                .is_err()
            )
        }
        assert!(open(Path::new("part.gz"), &Progress::default()).is_err());
        let p = Progress::default();
        p.cancel();
        assert!(p.mark(0, 10).is_err());
    }

    #[test]
    fn gzip_meshes_and_material_sidecars() {
        use flate2::{Compression, write::GzEncoder};
        use std::{fs, io::Write};
        fn gz(data: &[u8]) -> Vec<u8> {
            let mut enc = GzEncoder::new(Vec::new(), Compression::fast());
            enc.write_all(data).unwrap();
            enc.finish().unwrap()
        }
        let dir = std::env::temp_dir().join(format!("Facet import test {}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let stl = dir.join("mesh.STL.Gz");
        let obj = dir.join("mesh.obj.gz");
        let progress = Progress::default();
        let mut binary = [0u8; 134];
        binary[80] = 1;
        binary[96..100].copy_from_slice(&1f32.to_le_bytes());
        binary[112..116].copy_from_slice(&1f32.to_le_bytes());
        let mut data = gz(&binary);
        fs::write(&stl, &data).unwrap();
        assert_eq!(open(&stl, &progress).unwrap().vertices.len(), 3);
        data.pop();
        fs::write(&stl, data).unwrap();
        assert!(open(&stl, &progress).is_err());
        fs::write(
            &stl,
            gz(b"solid\nvertex 0 0 0\nvertex 1 0 0\nvertex 0 1 0\nendsolid"),
        )
        .unwrap();
        assert_eq!(open(&stl, &progress).unwrap().vertices.len(), 3);
        let mesh=b"mtllib color chart.mtl\nv 0 0 0\nv 0 1 0\nv 1 0 0\nvt 0.5 0.25\nf 1 2 3\nusemtl coral\nf 1/1 2/1 3/1\nusemtl blue\nf 1 2 3";
        fs::write(&obj, gz(mesh)).unwrap();
        assert!(open(&obj, &progress).unwrap().paint.is_empty());
        fs::write(
            dir.join("color chart.mtl"),
            "newmtl coral\nKd 1 .5 .25\nmap_Kd tile.png\nnewmtl blue\nKd 0 0 1",
        )
        .unwrap();
        image::RgbaImage::from_pixel(1, 1, image::Rgba([32, 64, 128, 255]))
            .save(dir.join("tile.png"))
            .unwrap();
        let m = open(&obj, &progress).unwrap();
        assert_eq!(m.vertices.len(), 9);
        assert_eq!(m.paint.len(), 9);
        assert_eq!(m.paint[3][0..2], [0.5, 0.75]);
        assert_eq!(m.paint[3][2].to_le_bytes(), [255, 128, 64, 255]);
        assert_eq!(m.paint[8][2].to_le_bytes(), [0, 0, 255, 255]);
        assert_eq!(m.batches.len(), 3);
        assert_eq!(m.batches[1].image, Some(0));
        assert_eq!(m.images[0].as_raw(), &[32, 64, 128, 255]);
        fs::remove_dir_all(dir).unwrap();
    }
}
