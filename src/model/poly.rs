//! Mesh-only OFF and legacy ASCII VTK PolyData. Reuse the same bounded
//! indexed polygon path for PLY, OFF and VTK.
use super::{LIMIT, MAX_BYTES, MAX_TRIANGLES, Model, Progress, Result, vector};
use glam::Vec3;
use std::io::{BufRead, Read};

const INVALID: &str = "Invalid or incomplete polygon data.";
pub const MAX_POINTS: usize = MAX_TRIANGLES * 2;

#[derive(Default)]
pub struct Mesh {
    pub points: Vec<Vec3>,
    pub normals: Vec<Vec3>,
    pub colors: Vec<f32>,
    pub model: Model,
}
impl Mesh {
    pub fn face(&mut self, face: &[usize]) -> Result<()> {
        if face.len() < 3 || face.iter().any(|&i| i >= self.points.len()) {
            return Err(INVALID.into());
        }
        for edge in face[1..].windows(2) {
            let ids = [face[0], edge[0], edge[1]];
            let normals = (!self.normals.is_empty())
                .then(|| ids.map(|i| self.normals[i]))
                .filter(|ns| ns.iter().all(|n| *n != Vec3::ZERO));
            if self.model.triangle(ids.map(|i| self.points[i]), normals)? && !self.colors.is_empty()
            {
                self.model
                    .paint
                    .extend(ids.map(|i| [0., 0., self.colors[i]]));
            }
        }
        Ok(())
    }
}

pub fn count(s: Option<&str>, limit: usize) -> Result<usize> {
    let n = s.ok_or(INVALID)?.parse().map_err(|_| INVALID)?;
    if n > limit {
        return Err(LIMIT.into());
    }
    Ok(n)
}
pub fn line(reader: &mut impl BufRead, buf: &mut String) -> Result<()> {
    buf.clear();
    if reader
        .by_ref()
        .take(8 << 20)
        .read_line(buf)
        .map_err(|_| INVALID)?
        == 0
    {
        return Err(INVALID.into());
    }
    if buf.len() >= 8 << 20 {
        return Err(LIMIT.into());
    }
    Ok(())
}
fn row<'a>(
    reader: &mut impl BufRead,
    buf: &'a mut String,
) -> Result<std::str::SplitAsciiWhitespace<'a>> {
    loop {
        line(reader, buf)?;
        if !buf.trim().is_empty() && !buf.trim_start().starts_with('#') {
            break;
        }
    }
    Ok(buf
        .trim_start_matches('\u{feff}')
        .split('#')
        .next()
        .unwrap_or_default()
        .split_ascii_whitespace())
}
pub fn off(mut reader: impl BufRead, progress: &Progress) -> Result<Model> {
    let mut buf = String::new();
    let mut header = row(&mut reader, &mut buf)?;
    if header.next() != Some("OFF") {
        return Err("Expected an ASCII OFF mesh.".into());
    }
    if header.clone().next().is_none() {
        header = row(&mut reader, &mut buf)?;
    }
    let points = count(header.next(), MAX_POINTS)?;
    let faces = count(header.next(), MAX_TRIANGLES)?;
    let mut mesh = Mesh::default();
    let mut face = Vec::new();
    for i in 0..points + faces {
        if i % 4096 == 0 {
            progress.mark(i, points + faces)?;
        }
        let mut words = row(&mut reader, &mut buf)?;
        if i < points {
            mesh.points.push(vector(words)?);
        } else {
            face.clear();
            for _ in 0..count(words.next(), 1 << 20)? {
                face.push(count(words.next(), points)?);
            }
            mesh.face(&face)?;
        }
    }
    mesh.model.finish()
}

// VTK permits arbitrary line breaks, including multiple cells per line.
// Keep one bounded line of tokens in memory.
struct Tokens<R> {
    reader: R,
    buf: String,
    offset: usize,
}
impl<R: BufRead> Tokens<R> {
    fn next(&mut self) -> Result<&str> {
        while self.buf[self.offset..].trim_start().is_empty() {
            line(&mut self.reader, &mut self.buf)?;
            self.offset = 0;
        }
        let rest = self.buf[self.offset..].trim_start();
        let word = rest.split_whitespace().next().ok_or(INVALID)?;
        self.offset = self.buf.len() - rest.len() + word.len();
        Ok(word)
    }
    fn number(&mut self, max: usize) -> Result<usize> {
        count(Some(self.next()?), max)
    }
    fn scalar(&mut self) -> Result<f32> {
        self.next()?
            .parse::<f32>()
            .ok()
            .filter(|x| x.is_finite())
            .ok_or_else(|| INVALID.into())
    }
}

pub fn vtk(mut reader: impl BufRead, progress: &Progress) -> Result<Model> {
    let mut buf = String::new();
    line(&mut reader, &mut buf)?;
    if !buf
        .trim()
        .to_ascii_lowercase()
        .starts_with("# vtk datafile version")
    {
        return Err("Expected a legacy VTK file.".into());
    }
    let offsets = buf
        .split_whitespace()
        .last()
        .and_then(|s| s.parse::<f32>().ok())
        .is_some_and(|v| v >= 5.1);
    line(&mut reader, &mut buf)?; // title
    line(&mut reader, &mut buf)?;
    if !buf.trim().eq_ignore_ascii_case("ASCII") {
        return Err("Use ASCII VTK PolyData.".into());
    }
    let mut t = Tokens {
        reader,
        buf: String::new(),
        offset: 0,
    };
    if t.next()? != "DATASET" || t.next()? != "POLYDATA" || t.next()? != "POINTS" {
        return Err("Use VTK PolyData with polygon faces.".into());
    }
    let points = t.number(MAX_POINTS)?;
    t.next()?; // coordinate type
    let mut mesh = Mesh::default();
    for i in 0..points {
        if i % 4096 == 0 {
            progress.mark(i, points * 2)?;
        }
        mesh.points
            .push(Vec3::new(t.scalar()?, t.scalar()?, t.scalar()?));
    }
    // Ignore legacy point and line cells preceding the polygon section.
    loop {
        match t.next()? {
            "POLYGONS" => break,
            "LINES" | "VERTICES" if !offsets => {
                t.number(MAX_POINTS)?;
                for i in 0..t.number(MAX_BYTES as usize)? {
                    if i % 4096 == 0 {
                        progress.mark(0, 0)?;
                    }
                    t.next()?;
                }
            }
            _ => return Err("Expected VTK polygons after points.".into()),
        }
    }
    let rows = t.number(MAX_TRIANGLES + 1)?;
    let mut left = t.number(MAX_BYTES as usize)?;
    let mut lengths = Vec::new();
    let faces = if offsets {
        if t.next()? != "OFFSETS" {
            return Err(INVALID.into());
        }
        t.next()?;
        if t.number(left)? != 0 || rows == 0 {
            return Err(INVALID.into());
        }
        let mut prev = 0;
        for i in 1..rows {
            if i % 4096 == 0 {
                progress.mark(0, 0)?;
            }
            let end = t.number(left)?;
            lengths.push(end.checked_sub(prev).ok_or(INVALID)?);
            prev = end;
        }
        if prev != left || t.next()? != "CONNECTIVITY" {
            return Err(INVALID.into());
        }
        t.next()?;
        rows - 1
    } else {
        rows
    };
    let mut face = Vec::new();
    let mut lengths = lengths.into_iter();
    for i in 0..faces {
        if i % 4096 == 0 {
            progress.mark(faces + i, faces * 2)?;
        }
        let n = if offsets {
            lengths.next().ok_or(INVALID)?
        } else {
            left = left.checked_sub(1).ok_or(INVALID)?;
            t.number(1 << 20)?
        };
        if n > 1 << 20 {
            return Err(LIMIT.into());
        }
        left = left.checked_sub(n).ok_or(INVALID)?;
        face.clear();
        for _ in 0..n {
            face.push(t.number(points)?);
        }
        mesh.face(&face)?;
    }
    if left != 0 {
        return Err(INVALID.into());
    }
    mesh.model.finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn off_quad_and_invalid_index() {
        let data = "OFF\n# comments\n4 1 0\n0 0 0\n1 0 0\n1 1 0\n0 1 0\n4 0 1 2 3";
        assert_eq!(
            off(data.as_bytes(), &Progress::default())
                .unwrap()
                .vertices
                .len(),
            6
        );
        assert!(off(data.replace("2 3", "2 4").as_bytes(), &Progress::default()).is_err());
    }
    #[test]
    fn legacy_and_offsets() {
        for (version, cells) in [
            ("3.0", "1 4\n3 0 1 2"),
            (
                "5.1",
                "2 3\nOFFSETS vtktypeint64\n0 3\nCONNECTIVITY vtktypeint64\n0 1 2",
            ),
        ] {
            let data = format!(
                "# vtk DataFile Version {version}\nPlate\nASCII\nDATASET POLYDATA\nPOINTS 3 float\n0 0 0 1 0\n0 0 1 0\nPOLYGONS {cells}"
            );
            assert_eq!(
                vtk(data.as_bytes(), &Progress::default())
                    .unwrap()
                    .vertices
                    .len(),
                3
            );
            assert!(
                vtk(
                    data.replace("ASCII", "BINARY").as_bytes(),
                    &Progress::default()
                )
                .is_err()
            );
        }
    }
}
