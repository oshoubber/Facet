//! Optional Wavefront sidecars. Keep geometry usable when a material or texture is missing.
use super::{LIMIT, MAX_BYTES, Model, Progress, Result, scene, vector};
use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
};

pub fn rest(line: &str) -> &str {
    line.trim_start_matches('\u{feff}')
        .split('#')
        .next()
        .unwrap_or_default()
        .trim()
        .split_once(char::is_whitespace)
        .map_or("", |(_, s)| s.trim().trim_matches('"'))
}

#[derive(Clone, Copy)]
pub struct Material {
    tint: [u8; 4],
    image: Option<usize>,
}

#[derive(Default)]
pub struct Library {
    seen: HashSet<String>,
    defs: HashMap<String, (Material, Option<PathBuf>)>,
    cache: HashMap<PathBuf, Option<usize>>,
    root: PathBuf,
    spent: u64,
}

impl Library {
    pub fn read(&mut self, path: &Path, name: &str, progress: &Progress) -> Result<()> {
        if name.is_empty() || self.seen.contains(name) {
            return Ok(());
        }
        if self.seen.len() >= 128 || name.len() > 4096 {
            return Err(LIMIT.into());
        }
        self.seen.insert(name.to_string());
        if self.root.as_os_str().is_empty() {
            let Ok(file) = path.canonicalize() else {
                return Ok(());
            };
            self.root = file.parent().ok_or("Missing model folder.")?.to_owned();
        }
        let mut limit = (MAX_BYTES - self.spent).min(16 << 20);
        let Ok(data) = scene::local_asset(&self.root, name, &mut limit) else {
            return Ok(());
        };
        self.spent += data.len() as u64;
        let folder = Path::new(name).parent().unwrap_or(Path::new(""));
        let mut entry = None;
        for (i, line) in String::from_utf8_lossy(&data)
            .trim_start_matches('\u{feff}')
            .lines()
            .enumerate()
        {
            if i % 4096 == 0 {
                progress.mark(0, 0)?;
            }
            let mut words = line.split_ascii_whitespace();
            match words.next() {
                Some("newmtl") => {
                    if self.defs.len() >= 65536 {
                        return Err(LIMIT.into());
                    }
                    entry = Some(self.defs.entry(rest(line).to_owned()).or_insert((
                        Material {
                            tint: [255; 4],
                            image: None,
                        },
                        None,
                    )));
                }
                Some("Kd") => {
                    if let Some((mat, _)) = &mut entry
                        && let Ok(rgb) = vector(words)
                    {
                        mat.tint[..3].copy_from_slice(
                            &rgb.to_array()
                                .map(|x| (x.clamp(0., 1.) * 255.).round() as u8),
                        );
                    }
                }
                Some("map_Kd") => {
                    if let Some((_, map)) = &mut entry {
                        let rel = rest(line);
                        if !rel.starts_with('-') && rel.len() <= 4096 {
                            *map = Some(folder.join(rel));
                        }
                    }
                }
                _ => {}
            }
        }
        Ok(())
    }

    pub fn select(&mut self, name: &str, model: &mut Model) -> Result<Option<Material>> {
        let Some((base, map)) = self.defs.get(name) else {
            return Ok(None);
        };
        let mut mat = *base;
        if let Some(path) = map {
            if let Some(&id) = self.cache.get(path) {
                mat.image = id;
            } else {
                if self.cache.len() >= 2048 {
                    return Err(LIMIT.into());
                }
                let mut budget = MAX_BYTES - self.spent;
                if let Ok(data) =
                    scene::local_asset(&self.root, &path.to_string_lossy(), &mut budget)
                    && let Ok(rgba) = scene::decode_texture(&data, &mut budget)
                {
                    mat.image = Some(model.images.len());
                    model.images.push(rgba);
                }
                self.spent = MAX_BYTES - budget;
                self.cache.insert(path.clone(), mat.image);
            }
        }
        Ok(Some(mat))
    }
}

pub fn paint(
    m: &mut Model,
    material: Option<Material>,
    coords: [Option<[f32; 2]>; 3],
) -> Result<()> {
    // Preserve the original unpainted fast path. A late usemtl can follow plain faces.
    if material.is_none() && m.paint.is_empty() {
        return Ok(());
    }
    let start = m.vertices.len() - 3;
    let neutral = Material {
        tint: [154, 174, 200, 255],
        image: None,
    };
    if m.paint.is_empty() && start > 0 {
        m.paint
            .resize(start, [0., 0., f32::from_le_bytes(neutral.tint)]);
        m.batches.push(super::Batch {
            start: 0,
            count: start as i32,
            image: None,
            alpha_cutoff: 0.,
        });
    }
    let mat = material.unwrap_or(neutral);
    let image = mat.image.filter(|_| coords.iter().all(Option::is_some));
    for c in coords {
        let [u, v] = c.unwrap_or_default();
        m.paint.push([u, v, f32::from_le_bytes(mat.tint)]);
    }
    m.batch(start as i32, image, if image.is_some() { 0.3 } else { 0. })
}
