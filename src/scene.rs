//! Static glTF 2.0 scenes, including embedded and neighboring buffers.
//! Never fetch URLs or follow paths outside the model directory.
use crate::model::{Batch, LIMIT, MAX_BYTES, MAX_TRIANGLES, Model, Progress, Result};
use base64::prelude::*;
use glam::{Mat3, Mat4, Vec3};
use std::{
    collections::HashMap,
    io::Read,
    path::{Component, Path},
};

fn asset(root: &Path, uri: &str, remaining: &mut u64) -> Result<Vec<u8>> {
    let bytes = if uri.starts_with("data:") {
        let (head, data) = uri.split_once(',').ok_or("Invalid embedded data.")?;
        if !head.ends_with(";base64") {
            return Err("Only base64 data URIs are supported.".into());
        }
        if data.len() as u64 / 4 * 3 > *remaining + 2 {
            return Err(LIMIT.into());
        }
        BASE64_STANDARD
            .decode(data)
            .map_err(|_| "Invalid embedded base64 data.")?
    } else {
        let mut raw = uri.bytes();
        let mut name = Vec::new();
        while let Some(ch) = raw.next() {
            if ch == b'%' {
                let mut digit = || {
                    raw.next()
                        .and_then(|b| (b as char).to_digit(16))
                        .ok_or("Invalid URI escape.")
                };
                name.push((digit()? * 16 + digit()?) as u8)
            } else {
                name.push(ch)
            }
        }
        let rel = String::from_utf8(name).map_err(|_| "Invalid resource name.")?;
        let path = Path::new(&rel);
        if rel.contains(':')
            || path
                .components()
                .any(|c| !matches!(c, Component::Normal(_) | Component::CurDir))
        {
            return Err("Keep glTF resources in the model folder.".into());
        }
        let file = root
            .join(path)
            .canonicalize()
            .map_err(|_| format!("Missing glTF resource  {rel}"))?;
        if !file.starts_with(root) || !file.is_file() {
            return Err("Invalid glTF resource path.".into());
        }
        let mut bytes = Vec::new();
        std::fs::File::open(file)
            .map_err(|e| e.to_string())?
            .take(*remaining + 1)
            .read_to_end(&mut bytes)
            .map_err(|e| e.to_string())?;
        bytes
    };
    *remaining = remaining.checked_sub(bytes.len() as u64).ok_or(LIMIT)?;
    Ok(bytes)
}

struct Scene<'a> {
    root: &'a Path,
    buffers: Vec<Vec<u8>>,
    textures: HashMap<usize, usize>,
    model: Model,
    budget: u64,
    progress: &'a Progress,
    visited: usize,
    primitive_count: usize,
    triangles_left: usize,
}
impl Scene<'_> {
    fn texture(&mut self, img: gltf::Image<'_>) -> Result<usize> {
        if let Some(&i) = self.textures.get(&img.index()) {
            return Ok(i);
        }
        let data;
        let bytes = match img.source() {
            gltf::image::Source::View { view, .. } => {
                let end = view.offset().checked_add(view.length()).ok_or(LIMIT)?;
                self.buffers[view.buffer().index()]
                    .get(view.offset()..end)
                    .ok_or("Invalid image buffer.")?
            }
            gltf::image::Source::Uri { uri, .. } => {
                data = asset(self.root, uri, &mut self.budget)?;
                &data
            }
        };
        let mut reader = image::ImageReader::new(std::io::Cursor::new(bytes))
            .with_guessed_format()
            .map_err(|e| e.to_string())?;
        let mut limits = image::Limits::default();
        limits.max_image_width = Some(8192);
        limits.max_image_height = Some(8192);
        limits.max_alloc = Some(self.budget.min(384 << 20));
        reader.limits(limits);
        let rgba = reader
            .decode()
            .map_err(|_| "Could not read a glTF texture. Use PNG or JPEG up to 8192 px.")?
            .into_rgba8();
        self.budget = self.budget.checked_sub(rgba.len() as u64).ok_or(LIMIT)?;
        let id = self.model.images.len();
        self.model.images.push(rgba);
        self.textures.insert(img.index(), id);
        Ok(id)
    }

    fn primitive(&mut self, prim: gltf::Primitive<'_>, world: Mat4) -> Result<()> {
        use gltf::mesh::Mode;
        self.progress.mark(0, 0)?;
        self.primitive_count += 1;
        if self.primitive_count > 100_000 {
            return Err(LIMIT.into());
        }
        let mode = prim.mode();
        if !matches!(
            mode,
            Mode::Triangles | Mode::TriangleFan | Mode::TriangleStrip
        ) {
            return Ok(());
        }
        // Bound the *expanded* scene even when the same mesh is instanced
        // repeatedly or every face in a primitive turns out degenerate.
        let vertices = prim
            .get(&gltf::Semantic::Positions)
            .ok_or("Missing glTF positions.")?
            .count();
        let elements = prim.indices().map_or(vertices, |a| a.count());
        if vertices == 0
            || elements < 3
            || (mode == Mode::Triangles && !elements.is_multiple_of(3))
            || prim.attributes().any(|(_, a)| a.count() != vertices)
        {
            return Err("Inconsistent glTF primitive counts.".into());
        }
        let count = if mode == Mode::Triangles {
            elements / 3
        } else {
            elements - 2
        };
        self.triangles_left = self.triangles_left.checked_sub(count).ok_or(LIMIT)?;
        if vertices > MAX_TRIANGLES * 3 {
            return Err(LIMIT.into());
        }
        let alpha_cutoff = match prim.material().alpha_mode() {
            gltf::material::AlphaMode::Opaque => 0.,
            gltf::material::AlphaMode::Mask => prim.material().alpha_cutoff().unwrap_or(0.5),
            // Single-pass preview approximation for translucent materials.
            gltf::material::AlphaMode::Blend => 0.3,
        };
        let material = prim.material().pbr_metallic_roughness();
        let tint = material.base_color_factor();
        let tex = material.base_color_texture();
        let image = tex
            .as_ref()
            .map(|tex| self.texture(tex.texture().source()))
            .transpose()?;
        let reader = prim.reader(|b| self.buffers.get(b.index()).map(Vec::as_slice));
        let normal = Mat3::from_mat4(world).inverse().transpose();
        let positions: Vec<Vec3> = reader
            .read_positions()
            .ok_or("Missing glTF vertex data.")?
            .map(|p| world.transform_point3(p.into()))
            .collect();
        let ns = reader.read_normals().map(|iter| {
            iter.map(|n| (normal * Vec3::from_array(n)).normalize_or_zero())
                .collect::<Vec<_>>()
        });
        let colors = reader
            .read_colors(0)
            .map(|iter| iter.into_rgba_f32().collect::<Vec<_>>());
        let uv = tex
            .and_then(|t| reader.read_tex_coords(t.tex_coord()))
            .map(|iter| iter.into_f32().collect::<Vec<_>>());
        let indices = reader
            .read_indices()
            .map(|it| it.into_u32().collect::<Vec<_>>());
        if positions.len() != vertices
            || (indices.is_none() && prim.indices().is_some())
            || indices.as_ref().is_some_and(|v| v.len() != elements)
            || (image.is_some() && uv.is_none())
        {
            return Err("Invalid glTF triangle or texture data.".into());
        }
        let index = |i: usize| indices.as_ref().map_or(i, |v| v[i] as usize);
        let m = &mut self.model;
        m.vertices.try_reserve(3 * count).map_err(|_| LIMIT)?;
        m.paint.try_reserve(3 * count).map_err(|_| LIMIT)?;
        let start = m.vertices.len() as i32;
        for i in 0..count {
            if i % 8192 == 0 {
                self.progress.mark(0, 0)?;
            }
            let ids = match mode {
                Mode::Triangles => [3 * i, 3 * i + 1, 3 * i + 2],
                Mode::TriangleFan => [0, i + 1, i + 2],
                _ if i % 2 == 0 => [i, i + 1, i + 2],
                _ => [i + 1, i, i + 2],
            }
            .map(index);
            if ids.iter().any(|&j| j >= positions.len()) {
                return Err("glTF index out of range.".into());
            }
            let normals = ns
                .as_ref()
                .map(|ns| ids.map(|j| ns.get(j).copied().unwrap_or_default()))
                .filter(|ns| ns.iter().all(|n| *n != Vec3::ZERO));
            if m.triangle(ids.map(|j| positions[j]), normals)? {
                for j in ids {
                    let [u, v] = uv
                        .as_ref()
                        .and_then(|t| t.get(j))
                        .copied()
                        .unwrap_or_default();
                    let color = colors
                        .as_ref()
                        .and_then(|c| c.get(j))
                        .copied()
                        .unwrap_or([1.; 4]);
                    let packed = std::array::from_fn(|k| {
                        (255. * (color[k] * tint[k]).clamp(0., 1.)).round() as u8
                    });
                    m.paint.push([u, v, f32::from_le_bytes(packed)]);
                }
            }
        }
        let count = m.vertices.len() as i32 - start;
        if count > 0 {
            // Vertex colors are already packed, so matching neighbors can be
            // submitted together even when base color factors differ.
            if let Some(last) = m.batches.last_mut()
                && last.image == image
                && last.alpha_cutoff == alpha_cutoff
            {
                last.count += count;
            } else {
                m.batches.push(Batch {
                    start,
                    count,
                    image,
                    alpha_cutoff,
                });
            }
        }
        Ok(())
    }

    fn node(&mut self, node: gltf::Node<'_>, parent: Mat4, depth: u32) -> Result<()> {
        self.visited += 1;
        if depth > 128 || self.visited > 100_000 {
            return Err("Invalid or excessively deep glTF scene.".into());
        }
        let world = parent * Mat4::from_cols_array_2d(&node.transform().matrix());
        if let Some(mesh) = node.mesh() {
            for p in mesh.primitives() {
                self.primitive(p, world)?
            }
        }
        for child in node.children() {
            self.node(child, world, depth + 1)?
        }
        Ok(())
    }
}

pub fn read(path: &Path, reader: impl Read, progress: &Progress) -> Result<Model> {
    let mut file = Vec::new();
    reader
        .take(MAX_BYTES + 1)
        .read_to_end(&mut file)
        .map_err(|e| e.to_string())?;
    if file.len() as u64 > MAX_BYTES {
        return Err(LIMIT.into());
    }
    let gltf::Gltf { document, mut blob } =
        gltf::Gltf::from_slice(&file).map_err(|e| format!("Invalid glTF. {e}"))?;
    drop(file);
    let root = path.canonicalize().map_err(|e| e.to_string())?;
    let mut data = Scene {
        root: root.parent().ok_or("Missing model directory.")?,
        buffers: vec![],
        textures: HashMap::new(),
        model: Model::default(),
        progress,
        budget: MAX_BYTES,
        visited: 0,
        primitive_count: 0,
        triangles_left: MAX_TRIANGLES,
    };
    for view in document.views() {
        if view
            .offset()
            .checked_add(view.length())
            .is_none_or(|end| end > view.buffer().length())
        {
            return Err("Invalid glTF buffer view.".into());
        }
    }
    for a in document.accessors() {
        if let Some(view) = a.view() {
            check_range(&view, a.offset(), a.count(), a.size())?;
        }
        if let Some(s) = a.sparse() {
            if s.count() > a.count() {
                return Err("Invalid sparse glTF count.".into());
            }
            check_range(
                &s.indices().view(),
                s.indices().offset(),
                s.count(),
                s.indices().index_type().size(),
            )?;
            check_range(&s.values().view(), s.values().offset(), s.count(), a.size())?;
        }
    }
    for b in document.buffers() {
        progress.mark(0, 0)?;
        let bytes = match b.source() {
            gltf::buffer::Source::Bin => blob.take().ok_or("Missing GLB binary data.")?,
            gltf::buffer::Source::Uri(uri) => asset(data.root, uri, &mut data.budget)?,
        };
        if bytes.len() < b.length() {
            return Err("A glTF buffer is incomplete.".into());
        }
        data.buffers.push(bytes);
    }
    // glTF uses Y up. Rotate into the viewer's Z-up coordinate system.
    let up = Mat4::from_cols(
        Vec3::X.extend(0.),
        Vec3::Z.extend(0.),
        (-Vec3::Y).extend(0.),
        glam::Vec4::W,
    );
    if let Some(scene) = document
        .default_scene()
        .or_else(|| document.scenes().next())
    {
        for n in scene.nodes() {
            data.node(n, up, 0)?;
        }
    } else {
        for m in document.meshes() {
            for p in m.primitives() {
                data.primitive(p, up)?;
            }
        }
    }
    data.model.finish()
}

fn check_range(
    view: &gltf::buffer::View<'_>,
    offset: usize,
    count: usize,
    size: usize,
) -> Result<()> {
    let stride = view.stride().unwrap_or(size);
    let end = count
        .checked_sub(1)
        .and_then(|n| n.checked_mul(stride))
        .and_then(|n| n.checked_add(offset))
        .and_then(|n| n.checked_add(size));
    if stride < size || end.is_none_or(|n| n > view.length()) {
        return Err("Invalid glTF accessor range.".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    const SCENE: &str = r#"{
        "asset":{"version":"2.0"},
        "buffers":[{"uri":"data:application/octet-stream;base64,DATA","byteLength":36}],
        "bufferViews":[{"buffer":0,"byteLength":36}],
        "accessors":[{"bufferView":0,"componentType":5126,"count":3,"type":"VEC3","min":[0,0,0],"max":[1,1,0]}],
        "materials":[{"pbrMetallicRoughness":{"baseColorFactor":[1,0,0,0]}},{"alphaMode":"MASK","alphaCutoff":0.7}],
        "meshes":[{"primitives":[
            {"attributes":{"POSITION":0},"material":0},
            {"attributes":{"POSITION":0}},
            {"attributes":{"POSITION":0},"material":1}]}],
        "nodes":[{"translation":[5,2,0],"children":[1]},{"mesh":0}],
        "scenes":[{"nodes":[0]}]
    }"#;
    fn decode(scene: &str) -> Result<Model> {
        let positions = [0f32, 0., 0., 1., 0., 0., 0., 1., 0.];
        let data = BASE64_STANDARD.encode(bytemuck::cast_slice::<_, u8>(&positions));
        let file = scene.replace("DATA", &data);
        read(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("Cargo.toml")
                .as_path(),
            file.as_bytes(),
            &Progress::default(),
        )
    }
    #[test]
    fn transforms_materials_and_batching() {
        let m = decode(SCENE).unwrap();
        assert_eq!(m.min, Vec3::new(5., 0., 2.));
        assert_eq!(m.max, Vec3::new(6., 0., 3.));
        assert_eq!(m.vertices.len(), 9);
        assert_eq!(m.paint.len(), 9);
        assert_eq!(m.batches.len(), 2);
        assert_eq!(m.batches[0].count, 6);
        assert_eq!(m.batches[0].alpha_cutoff, 0.);
        assert_eq!(m.batches[1].alpha_cutoff, 0.7);
        assert_eq!(
            decode(&SCENE.replace(r#","alphaCutoff":0.7"#, ""))
                .unwrap()
                .batches[1]
                .alpha_cutoff,
            0.5
        );
    }
    #[test]
    fn invalid_ranges_and_incomplete_faces_fail_before_rendering() {
        for bad in [
            SCENE.replace(r#""buffer":0"#, r#""buffer":0,"byteOffset":4"#),
            SCENE.replace(r#""bufferView":0"#, r#""bufferView":0,"byteOffset":4"#),
            SCENE.replace(r#""count":3"#, r#""count":2"#),
            SCENE.replace(r#""count":3"#, r#""count":60000003"#),
        ] {
            assert!(decode(&bad).is_err());
        }
    }
    #[test]
    fn resource_scope() {
        for uri in [
            "../bad",
            "%2e%2e/bad",
            "/bad",
            r"\\host\bad",
            "https://bad",
            "C%3a/bad",
        ] {
            assert!(asset(Path::new("."), uri, &mut 99).is_err())
        }
        assert_eq!(
            asset(
                Path::new("."),
                "data:application/octet-stream;base64,QUJD",
                &mut 8
            )
            .unwrap(),
            b"ABC"
        );
    }
}
