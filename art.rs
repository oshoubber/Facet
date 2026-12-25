//! Rasterize the six triangular cuts of the mark at each native icon size.
use std::{fs, path::PathBuf};

fn mark(n: u32) -> Vec<u8> {
    let mut rgba = Vec::new();
    let colors = [
        [185, 255, 249],
        [78, 225, 235],
        [51, 156, 255],
        [94, 98, 239],
        [114, 186, 255],
        [116, 254, 228],
    ];
    let points = [
        (50., 1.),
        (93., 25.),
        (93., 74.),
        (50., 99.),
        (7., 74.),
        (7., 25.),
        (50., 1.),
    ];
    for y in 0..n {
        for x in 0..n {
            let mut sum = [0u32; 3];
            let mut hits = 0;
            for j in 0..4 {
                for i in 0..4 {
                    let sample = |v| (v as f32 + 0.5) * 25. / n as f32;
                    let p = (sample(x * 4 + i), sample(y * 4 + j));
                    for (k, edge) in points.windows(2).enumerate() {
                        let q = (50., 47.);
                        let side = |a: (f32, f32), b: (f32, f32)| {
                            (b.0 - a.0) * (p.1 - a.1) - (b.1 - a.1) * (p.0 - a.0)
                        };
                        if side(edge[0], edge[1]) >= 0.
                            && side(q, edge[0]) > 75.
                            && side(edge[1], q) > 75.
                        {
                            for (v, c) in sum.iter_mut().zip(colors[k]) {
                                *v += c;
                            }
                            hits += 1;
                            break;
                        }
                    }
                }
            }
            rgba.extend(sum.map(|v| (v / hits.max(1)) as u8));
            rgba.push((hits * 255 / 16) as u8);
        }
    }
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, n, n);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder
        .write_header()
        .unwrap()
        .write_image_data(&rgba)
        .unwrap();
    bytes
}

pub fn generate() -> PathBuf {
    let dir = PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    let sizes = [16, 20, 24, 32, 40, 48, 64, 128, 256];
    let mut ico = vec![0, 0, 1, 0, sizes.len() as u8, 0];
    let mut images = Vec::new();
    for n in sizes {
        let p = mark(n);
        if n == 128 {
            fs::write(dir.join("mark.png"), &p).unwrap();
        }
        ico.extend([n as u8, n as u8, 0, 0, 1, 0, 32, 0]);
        ico.extend((p.len() as u32).to_le_bytes());
        ico.extend(((6 + 16 * sizes.len() + images.len()) as u32).to_le_bytes());
        images.extend(p);
    }
    ico.extend(images);
    let path = dir.join("facet.ico");
    fs::write(&path, ico).unwrap();
    // Reuse the native icon geometry, including at high DPI, without resampling the ICO.
    #[cfg(not(feature = "portable"))]
    {
        for scale in [100, 125, 150, 200, 400] {
            for (name, size) in [
                ("Square44x44Logo", 44),
                ("Square150x150Logo", 150),
                ("StoreLogo", 50),
            ] {
                fs::write(
                    dir.join(format!("{name}.scale-{scale}.png")),
                    mark((size * scale + 50) / 100),
                )
                .unwrap();
            }
        }
        for size in [16, 20, 24, 32, 40, 48, 64, 96, 256] {
            let name = format!("Square44x44Logo.targetsize-{size}_altform-unplated.png");
            fs::write(dir.join(name), mark(size)).unwrap();
        }
    }
    path
}
