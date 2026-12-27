//! STL primitives shared by the viewer and the isolated thumbnail prototype.
use glam::Vec3;

pub fn vertices(t: &[u8; 50]) -> [Vec3; 3] {
    let f = |i: usize| f32::from_le_bytes(t[i..i + 4].try_into().unwrap());
    [12, 24, 36].map(|i| Vec3::new(f(i), f(i + 4), f(i + 8)))
}

pub fn vector(mut words: std::str::SplitAsciiWhitespace<'_>) -> Result<Vec3, &'static str> {
    let mut scalar = || {
        words
            .next()
            .and_then(|s| s.parse::<f32>().ok())
            .filter(|f| f.is_finite())
            .ok_or("Invalid vertex.")
    };
    Ok(Vec3::new(scalar()?, scalar()?, scalar()?))
}
