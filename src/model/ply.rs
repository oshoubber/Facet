//! Read properties in declared order, including extra scalar and list properties.
use super::{
    LIMIT, MAX_TRIANGLES, Model, Progress, Result,
    poly::{self, Mesh},
};
use glam::Vec3;
use std::{
    io::{BufRead, Read},
    str::SplitAsciiWhitespace,
};

const INVALID: &str = "Invalid or incomplete PLY mesh.";
#[derive(Clone, Copy, PartialEq)]
enum Format {
    Text,
    Little,
    Big,
}
#[derive(Clone, Copy)]
enum Scalar {
    I8,
    U8,
    I16,
    U16,
    I32,
    U32,
    F32,
    F64,
}
impl Scalar {
    fn parse(name: &str) -> Result<Self> {
        Ok(match name {
            "char" | "int8" => Self::I8,
            "uchar" | "uint8" => Self::U8,
            "short" | "int16" => Self::I16,
            "ushort" | "uint16" => Self::U16,
            "int" | "int32" => Self::I32,
            "uint" | "uint32" => Self::U32,
            "float" | "float32" => Self::F32,
            "double" | "float64" => Self::F64,
            _ => return Err("Unsupported PLY property type.".into()),
        })
    }
    fn read(
        self,
        reader: &mut impl Read,
        words: &mut SplitAsciiWhitespace<'_>,
        format: Format,
    ) -> Result<f64> {
        if format == Format::Text {
            return words
                .next()
                .and_then(|w| w.parse().ok())
                .ok_or_else(|| INVALID.into());
        }
        macro_rules! number {
            ($t:ty) => {{
                let mut b = [0; size_of::<$t>()];
                reader.read_exact(&mut b).map_err(|_| INVALID)?;
                if format == Format::Big {
                    b.reverse();
                }
                <$t>::from_le_bytes(b) as f64
            }};
        }
        Ok(match self {
            Self::I8 => number!(i8),
            Self::U8 => number!(u8),
            Self::I16 => number!(i16),
            Self::U16 => number!(u16),
            Self::I32 => number!(i32),
            Self::U32 => number!(u32),
            Self::F32 => number!(f32),
            Self::F64 => number!(f64),
        })
    }
}
fn index(value: f64, limit: usize) -> Result<usize> {
    if !(0.0..=limit as f64).contains(&value) || value.fract() != 0. {
        return Err(INVALID.into());
    }
    Ok(value as usize)
}
struct Property {
    count: Option<Scalar>,
    value: Scalar,
    name: String,
}
struct Element {
    name: String,
    rows: usize,
    props: Vec<Property>,
}

pub fn read(mut reader: impl BufRead, progress: &Progress) -> Result<Model> {
    let mut buf = String::new();
    poly::line(&mut reader, &mut buf)?;
    if buf.trim() != "ply" {
        return Err(INVALID.into());
    }
    let mut format = None;
    let mut elements: Vec<Element> = vec![];
    let mut total = 0;
    let mut header_size = 0;
    loop {
        poly::line(&mut reader, &mut buf)?;
        header_size += buf.len();
        if header_size > 1 << 20 || elements.len() > 256 {
            return Err(LIMIT.into());
        }
        let words: Vec<_> = buf.split_ascii_whitespace().collect();
        match words.as_slice() {
            ["format", kind, "1.0"] => {
                format = Some(match *kind {
                    "ascii" => Format::Text,
                    "binary_little_endian" => Format::Little,
                    "binary_big_endian" => Format::Big,
                    _ => return Err(INVALID.into()),
                })
            }
            ["element", name, n] => {
                let rows = poly::count(
                    Some(n),
                    if *name == "face" {
                        MAX_TRIANGLES
                    } else {
                        poly::MAX_POINTS
                    },
                )?;
                total += rows;
                elements.push(Element {
                    name: name.to_string(),
                    rows,
                    props: vec![],
                });
            }
            ["property", decl @ .., name] => {
                let element = elements.last_mut().ok_or(INVALID)?;
                if element.props.len() >= 256 {
                    return Err(LIMIT.into());
                }
                let (count, value) = match decl {
                    [v] => (None, Scalar::parse(v)?),
                    ["list", n, v] => (Some(Scalar::parse(n)?), Scalar::parse(v)?),
                    _ => return Err(INVALID.into()),
                };
                element.props.push(Property {
                    count,
                    value,
                    name: name.to_string(),
                });
            }
            ["comment" | "obj_info", ..] | [] => {}
            ["end_header"] => break,
            _ => return Err(INVALID.into()),
        }
    }
    let format = format.ok_or(INVALID)?;
    if !elements.iter().any(|e| e.name == "face" && e.rows > 0) {
        return Err("This PLY has no faces. Point clouds aren’t supported.".into());
    }
    let mut mesh = Mesh::default();
    let mut face = Vec::new();
    let mut done = 0;
    let mut seen = false;
    for e in elements {
        let vertex = e.name == "vertex";
        let polygon = e.name == "face";
        if e.props.is_empty() || vertex && seen || polygon && !seen {
            return Err(INVALID.into());
        }
        seen |= vertex;
        let names = ["x", "y", "z", "nx", "ny", "nz", "red", "green", "blue"];
        let slots: Vec<_> = e
            .props
            .iter()
            .map(|p| {
                if vertex && p.count.is_none() {
                    names.iter().position(|&name| p.name == name)
                } else if polygon
                    && p.count.is_some()
                    && matches!(p.name.as_str(), "vertex_indices" | "vertex_index")
                {
                    Some(9)
                } else {
                    None
                }
            })
            .collect();
        let has = |start| (start..start + 3).all(|j| slots.contains(&Some(j)));
        if vertex && !has(0) || polygon && !slots.contains(&Some(9)) {
            return Err(INVALID.into());
        }
        let normals = has(3);
        let colors = has(6);
        for _ in 0..e.rows {
            if done % 4096 == 0 {
                progress.mark(done, total)?;
            }
            done += 1;
            if format == Format::Text {
                poly::line(&mut reader, &mut buf)?;
            }
            let mut words = buf.split_ascii_whitespace();
            let mut v = [0f32; 9];
            face.clear();
            for (p, &slot) in e.props.iter().zip(&slots) {
                if let Some(n) = p.count {
                    let len = index(n.read(&mut reader, &mut words, format)?, 1 << 20)?;
                    for _ in 0..len {
                        let x = p.value.read(&mut reader, &mut words, format)?;
                        if slot == Some(9) {
                            face.push(index(x, mesh.points.len())?);
                        }
                    }
                } else {
                    let value = p.value.read(&mut reader, &mut words, format)? as f32;
                    if let Some(j) = slot {
                        if !value.is_finite() {
                            return Err(INVALID.into());
                        }
                        v[j] = if j < 6 {
                            value
                        } else {
                            let range = match p.value {
                                Scalar::F32 | Scalar::F64 => 1.,
                                Scalar::U16 => 65535.,
                                _ => 255.,
                            };
                            (value / range).clamp(0., 1.)
                        };
                    }
                }
            }
            if vertex {
                mesh.points.push(Vec3::from_slice(&v));
                if normals {
                    mesh.normals
                        .push(Vec3::from_slice(&v[3..]).normalize_or_zero());
                }
                if colors {
                    // The shader expects a linear tint. Scan colors are usually sRGB.
                    let linear = |c: f32| (255. * c.powf(2.2)).round() as u8;
                    mesh.colors.push(f32::from_le_bytes([
                        linear(v[6]),
                        linear(v[7]),
                        linear(v[8]),
                        255,
                    ]));
                }
            } else if polygon {
                mesh.face(&face)?;
            }
        }
    }
    mesh.model.finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn property_order_colors_and_skipped_lists() {
        let bytes=b"ply\nformat ascii 1.0\nelement vertex 3\nproperty float z\nproperty float x\nproperty float y\nproperty uchar red\nproperty uchar blue\nproperty uchar green\nelement face 1\nproperty list uchar float texcoord\nproperty list uchar int vertex_indices\nend_header\n0 0 0 255 0 0\n0 1 0 0 0 255\n0 0 1 0 255 0\n2 0 1 3 0 1 2";
        let m = read(&bytes[..], &Progress::default()).unwrap();
        assert_eq!(m.max, Vec3::new(1., 1., 0.));
        assert_eq!(m.paint[1][2].to_le_bytes(), [0, 255, 0, 255]);
    }
    #[test]
    fn binary_endianness_and_truncation() {
        for order in ["little", "big"] {
            let mut data=format!("ply\nformat binary_{order}_endian 1.0\nelement vertex 3\nproperty float x\nproperty float y\nproperty float z\nelement face 1\nproperty list uchar uint vertex_indices\nend_header\n").into_bytes();
            let push = |v: u32| {
                if order == "little" {
                    v.to_le_bytes()
                } else {
                    v.to_be_bytes()
                }
            };
            for x in [0f32, 0., 0., 1., 0., 0., 0., 1., 0.] {
                data.extend(push(x.to_bits()));
            }
            data.push(3);
            for i in 0..3 {
                data.extend(push(i));
            }
            assert_eq!(
                read(data.as_slice(), &Progress::default())
                    .unwrap()
                    .vertices
                    .len(),
                3
            );
            data.pop();
            assert!(read(data.as_slice(), &Progress::default()).is_err());
        }
    }
}
