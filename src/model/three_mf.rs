//! 3MF geometry preview. Stream only the model parts reachable from the build.
//! Part names stay inside the ZIP and never become filesystem paths.
use super::{LIMIT, MAX_BYTES, MAX_TRIANGLES, Model, Progress, Result};
use glam::{Mat4, Vec3};
use quick_xml::{
    Reader, XmlVersion,
    events::{BytesStart, Event},
};
use std::{
    collections::HashMap,
    io::{BufReader, Read, Seek},
    rc::Rc,
};
use zip::ZipArchive;

const INVALID: &str = "Invalid or incomplete 3MF model.";
const MISSING: &str = "Missing 3MF model part.";
const MAX_OBJECTS: usize = 100_000;

#[derive(Default)]
struct Object {
    points: Vec<Vec3>,
    triangles: Vec<[u32; 3]>,
    components: Vec<Instance>,
}
struct Instance {
    id: u32,
    part: Option<String>,
    transform: Mat4,
}
#[derive(Default)]
struct Part {
    objects: HashMap<u32, Object>,
    build: Vec<Instance>,
}

fn attribute(tag: &BytesStart<'_>, key: &str) -> Result<Option<String>> {
    for a in tag.attributes() {
        let a = a.map_err(|_| INVALID)?;
        if a.key.local_name().as_ref() == key {
            return Ok(Some(
                a.normalized_value(XmlVersion::Implicit1_0)
                    .map_err(|_| INVALID)?
                    .into_owned(),
            ));
        }
    }
    Ok(None)
}

fn triple<T: std::str::FromStr + Copy + Default>(
    tag: &BytesStart<'_>,
    keys: [&str; 3],
) -> Result<[T; 3]> {
    let mut values = [T::default(); 3];
    let mut seen = 0;
    for attr in tag.attributes() {
        let attr = attr.map_err(|_| INVALID)?;
        if let Some(i) = keys.iter().position(|&k| k == attr.key.as_ref()) {
            values[i] = attr.value.trim().parse().map_err(|_| INVALID)?;
            seen |= 1 << i;
        }
    }
    if seen != 7 {
        return Err(INVALID.into());
    }
    Ok(values)
}

fn part_name(path: &str) -> Result<String> {
    let path = path.trim_start_matches('/');
    if path.len() > 1024
        || path.contains(['\\', ':'])
        || path.split('/').any(|c| matches!(c, "" | "." | ".."))
    {
        return Err(INVALID.into());
    }
    Ok(path.to_ascii_lowercase())
}

impl Instance {
    fn parse(tag: &BytesStart<'_>, scale: f32) -> Result<Self> {
        let id = attribute(tag, "objectid")?
            .ok_or(INVALID)?
            .parse()
            .map_err(|_| INVALID)?;
        let part = attribute(tag, "path")?.map(|s| part_name(&s)).transpose()?;
        let mut transform = Mat4::IDENTITY;
        if let Some(matrix) = attribute(tag, "transform")? {
            // 3MF uses row vectors. The twelve values form four columns in glam.
            let mut values = matrix.split_ascii_whitespace();
            let mut cols = Mat4::IDENTITY.to_cols_array();
            for i in [0, 1, 2, 4, 5, 6, 8, 9, 10, 12, 13, 14] {
                cols[i] = values
                    .next()
                    .ok_or(INVALID)?
                    .parse::<f32>()
                    .map_err(|_| INVALID)?
                    * if i >= 12 { scale } else { 1. };
            }
            transform = Mat4::from_cols_array(&cols);
            if !transform.is_finite() || values.next().is_some() {
                return Err(INVALID.into());
            }
        }
        Ok(Self {
            id,
            part,
            transform,
        })
    }
}

fn xml(
    input: impl Read,
    progress: &Progress,
    mut tag: impl FnMut(&BytesStart<'_>) -> Result<()>,
) -> Result<()> {
    let mut reader = Reader::from_reader(BufReader::with_capacity(128 << 10, input));
    let mut buf = Vec::new();
    let mut depth = 0usize;
    for i in 0usize.. {
        if i % 8192 == 0 {
            progress.mark(0, 0)?;
        }
        buf.clear();
        let event = reader.read_event_into(&mut buf).map_err(|_| INVALID)?;
        if event.len() > 8 << 20 {
            return Err(LIMIT.into());
        }
        match event {
            Event::Start(t) => {
                depth += 1;
                if depth > 128 {
                    return Err(LIMIT.into());
                }
                tag(&t)?;
            }
            Event::Empty(t) => tag(&t)?,
            Event::End(_) => depth = depth.checked_sub(1).ok_or(INVALID)?,
            Event::DocType(_) => return Err(INVALID.into()),
            Event::Eof if depth == 0 => return Ok(()),
            Event::Eof => return Err(INVALID.into()),
            _ => {}
        }
    }
    unreachable!()
}

fn parse(reader: impl Read, progress: &Progress) -> Result<Part> {
    let mut part = Part::default();
    let mut current = None;
    let mut scale = 1.;
    let mut refs = 0;
    xml(reader, progress, |tag| {
        match tag.local_name().as_ref() {
            "model" => {
                scale = match attribute(tag, "unit")?.as_deref().unwrap_or("millimeter") {
                    "micron" => 0.001,
                    "millimeter" => 1.,
                    "centimeter" => 10.,
                    "inch" => 25.4,
                    "foot" => 304.8,
                    "meter" => 1000.,
                    _ => return Err("Unsupported 3MF unit.".into()),
                }
            }
            "object" => {
                if part.objects.len() >= MAX_OBJECTS {
                    return Err(LIMIT.into());
                }
                let id = attribute(tag, "id")?
                    .ok_or(INVALID)?
                    .parse()
                    .map_err(|_| INVALID)?;
                if part.objects.insert(id, Object::default()).is_some() {
                    return Err(INVALID.into());
                }
                current = Some(id);
            }
            "vertex" | "triangle" | "component" => {
                let obj = part
                    .objects
                    .get_mut(&current.ok_or(INVALID)?)
                    .ok_or(INVALID)?;
                match tag.local_name().as_ref() {
                    "vertex" => {
                        if obj.points.len() >= MAX_TRIANGLES * 2 {
                            return Err(LIMIT.into());
                        }
                        let v = Vec3::from_array(triple(tag, ["x", "y", "z"])?) * scale;
                        if !v.is_finite() {
                            return Err(INVALID.into());
                        }
                        obj.points.push(v);
                    }
                    "triangle" => {
                        if obj.triangles.len() >= MAX_TRIANGLES {
                            return Err(LIMIT.into());
                        }
                        obj.triangles.push(triple(tag, ["v1", "v2", "v3"])?);
                    }
                    _ => {
                        refs += 1;
                        if refs > MAX_OBJECTS {
                            return Err(LIMIT.into());
                        }
                        obj.components.push(Instance::parse(tag, scale)?);
                    }
                }
            }
            "item" => {
                if part.build.len() >= MAX_OBJECTS {
                    return Err(LIMIT.into());
                }
                part.build.push(Instance::parse(tag, scale)?);
                current = None;
            }
            _ => {}
        }
        Ok(())
    })?;
    Ok(part)
}

struct Package<'a, R> {
    zip: ZipArchive<R>,
    names: HashMap<String, usize>,
    parts: HashMap<String, Rc<Part>>,
    budget: u64,
    visits: usize,
    triangles: usize,
    progress: &'a Progress,
    model: Model,
}
impl<R: Read + Seek> Package<'_, R> {
    fn load(&mut self, name: &str) -> Result<Rc<Part>> {
        if let Some(p) = self.parts.get(name) {
            return Ok(p.clone());
        }
        let index = *self.names.get(name).ok_or(MISSING)?;
        let mut file = self.zip.by_index(index).map_err(|_| INVALID)?;
        let size = file.size();
        self.budget = self.budget.checked_sub(size).ok_or(LIMIT)?;
        let mut input = file.by_ref().take(size + 1);
        let part = Rc::new(parse(&mut input, self.progress)?);
        if input.limit() != 1 {
            return Err(INVALID.into());
        }
        self.parts.insert(name.to_owned(), part.clone());
        Ok(part)
    }

    fn emit(&mut self, parent: &Part, item: &Instance, world: Mat4, depth: u32) -> Result<()> {
        self.visits += 1;
        if depth > 64 || self.visits > MAX_OBJECTS {
            return Err("Cyclic or overly complex 3MF assembly.".into());
        }
        let external;
        let part = if let Some(name) = &item.part {
            external = self.load(name)?;
            &*external
        } else {
            parent
        };
        let obj = part.objects.get(&item.id).ok_or(MISSING)?;
        let world = world * item.transform;
        self.triangles += obj.triangles.len();
        if self.triangles > MAX_TRIANGLES {
            return Err(LIMIT.into());
        }
        let mirror = world.determinant() < 0.;
        for (i, ids) in obj.triangles.iter().enumerate() {
            if i % 8192 == 0 {
                self.progress.mark(0, 0)?;
            }
            if ids.iter().any(|&j| j as usize >= obj.points.len()) {
                return Err(INVALID.into());
            }
            let mut points = ids.map(|j| world.transform_point3(obj.points[j as usize]));
            if mirror {
                points.swap(1, 2);
            }
            self.model.triangle(points, None)?;
        }
        for child in &obj.components {
            self.emit(part, child, world, depth + 1)?;
        }
        Ok(())
    }
}

pub fn read(reader: impl Read + Seek, progress: &Progress) -> Result<Model> {
    let mut zip = ZipArchive::new(reader).map_err(|_| "Could not read this 3MF archive.")?;
    if zip.len() > 16_384 {
        return Err(LIMIT.into());
    }
    let mut names = HashMap::new();
    for (i, entry) in zip.file_names().enumerate() {
        let entry = entry.map_err(|_| INVALID)?;
        if !entry.ends_with('/') && names.insert(part_name(&entry)?, i).is_some() {
            return Err(INVALID.into());
        }
    }
    let mut root = "3d/3dmodel.model".to_string();
    if let Some(&idx) = names.get("_rels/.rels") {
        let file = zip.by_index(idx).map_err(|_| INVALID)?;
        if file.size() > 1 << 20 {
            return Err(LIMIT.into());
        }
        xml(file.take((1 << 20) + 1), progress, |tag| {
            if tag.local_name().as_ref() == "Relationship"
                && attribute(tag, "Type")?.is_some_and(|s| s.ends_with("/3dmodel"))
            {
                root = part_name(&attribute(tag, "Target")?.ok_or(MISSING)?)?;
            }
            Ok(())
        })?;
    }
    let mut pkg = Package {
        zip,
        names,
        parts: HashMap::new(),
        budget: MAX_BYTES,
        visits: 0,
        triangles: 0,
        progress,
        model: Model::default(),
    };
    let main = pkg.load(&root)?;
    if main.build.is_empty() {
        return Err("No build items in this 3MF project.".into());
    }
    for item in &main.build {
        pkg.emit(&main, item, Mat4::IDENTITY, 0)?;
    }
    pkg.model.finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Cursor, Write};
    use zip::{ZipWriter, write::SimpleFileOptions};

    fn package(root: &str, object: &str) -> Result<Model> {
        let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
        for (name, xml) in [
            (
                "_rels/.rels",
                r#"<Relationships><Relationship Type="http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel" Target="/3D/main.model"/></Relationships>"#,
            ),
            ("3D/main.model", root),
            ("3D/Objects/part.model", object),
        ] {
            zip.start_file(
                name,
                SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated),
            )
            .unwrap();
            zip.write_all(xml.as_bytes()).unwrap();
        }
        read(zip.finish().unwrap(), &Progress::default())
    }

    const ROOT: &str = r#"<model unit="centimeter" xmlns:p="http://schemas.microsoft.com/3dmanufacturing/production/2015/06">
    <resources><object id="7"><components>
    <component p:path="/3D/Objects/part.model" objectid="1" transform="0 1 0 -1 0 0 0 0 1 1 0 0"/>
    </components></object></resources>
    <build><item objectid="7" transform="1 0 0 0 1 0 0 0 1 0 2 0"/><item objectid="7"/></build></model>"#;
    const PART: &str = r#"<model unit="inch"><resources><object id="1"><mesh><vertices>
    <vertex x="0" y="0" z="0"/><vertex x="1" y="0" z="0"/><vertex x="0" y="1" z="0"/>
    </vertices><triangles><triangle v1="0" v2="1" v3="2"/></triangles></mesh></object></resources></model>"#;

    #[test]
    fn split_assembly_and_units() {
        let m = package(ROOT, PART).unwrap();
        assert_eq!(m.vertices.len(), 6);
        assert_eq!(m.min, Vec3::new(10. - 25.4, 0., 0.));
        assert_eq!(m.max, Vec3::new(10., 20. + 25.4, 0.));
        let single = PART.replace("</model>", r#"<build><item objectid="1"/></build></model>"#);
        assert_eq!(package(&single, "").unwrap().vertices.len(), 3);
    }

    #[test]
    fn malformed_and_cyclic_assemblies() {
        let cycle = r#"<model><resources><object id="1"><components><component objectid="1"/></components></object></resources><build><item objectid="1"/></build></model>"#;
        assert!(package(cycle, "").is_err());
        assert!(package(ROOT, &PART.replace("v3=\"2\"", "v3=\"3\"")).is_err());
        assert!(package(&ROOT.replace("Objects/", "../"), PART).is_err());
        assert!(package(&ROOT.replace("part.model", "absent.model"), PART).is_err());
        assert!(package(ROOT, &PART.replace("</model>", "")).is_err());
    }
}
