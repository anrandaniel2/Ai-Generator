//! Skies: a photographed panorama (Poly Haven's HDRIs, CC0) becomes the six
//! faces of a Roblox skybox.

use std::io::Write;

/// Pixels along a face.
const SIDE: usize = 512;

pub struct Panorama {
    w: usize,
    h: usize,
    px: Vec<[f32; 3]>,
}

/// Reads a Radiance `.hdr`.
pub fn read(b: &[u8]) -> Result<Panorama, String> {
    let bad = || "the panorama can't be read".to_string();
    if !b.starts_with(b"#?") {
        return Err(bad());
    }
    let mut at = 0;
    let mut line = || -> Option<String> {
        let n = b[at..].iter().position(|c| *c == b'\n')?;
        let s = String::from_utf8_lossy(&b[at..at + n]).trim().to_string();
        at += n + 1;
        Some(s)
    };
    while !line().ok_or_else(bad)?.is_empty() {}
    let size = line().ok_or_else(bad)?;
    let words: Vec<&str> = size.split_whitespace().collect();
    let (h, w) = match words[..] {
        ["-Y", h, "+X", w] => (h.parse::<usize>().map_err(|_| bad())?, w.parse::<usize>().map_err(|_| bad())?),
        _ => return Err(bad()),
    };
    if !(8..=8192).contains(&w) || !(4..=4096).contains(&h) {
        return Err(bad());
    }
    let mut px = Vec::with_capacity(w * h);
    let mut next = b.get(at..).ok_or_else(bad)?;
    for _ in 0..h {
        let mut row = vec![[0u8; 4]; w];
        if next.len() > 4 && next[0] == 2 && next[1] == 2 && (next[2] as usize) << 8 | next[3] as usize == w {
            next = &next[4..];
            for c in 0..4 {
                let mut x = 0;
                while x < w {
                    let (n, rest) = next.split_first().ok_or_else(bad)?;
                    next = rest;
                    let (n, same) = if *n > 128 { (*n as usize - 128, true) } else { (*n as usize, false) };
                    let need = if same { 1 } else { n };
                    if n == 0 || x + n > w || next.len() < need {
                        return Err(bad());
                    }
                    for i in 0..n {
                        row[x + i][c] = next[if same { 0 } else { i }];
                    }
                    next = &next[need..];
                    x += n;
                }
            }
        } else {
            if next.len() < w * 4 {
                return Err(bad());
            }
            for (x, p) in next[..w * 4].chunks_exact(4).enumerate() {
                row[x] = [p[0], p[1], p[2], p[3]];
            }
            next = &next[w * 4..];
        }
        px.extend(row.iter().map(|p| {
            let k = if p[3] == 0 { 0.0 } else { 2f32.powi(p[3] as i32 - 136) };
            [p[0] as f32 * k, p[1] as f32 * k, p[2] as f32 * k]
        }));
    }
    Ok(Panorama { w, h, px })
}

fn light(c: [f32; 3]) -> f32 {
    0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]
}

impl Panorama {
    fn sample(&self, d: [f32; 3]) -> [f32; 3] {
        let long = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
        let u = d[0].atan2(-d[2]) / std::f32::consts::TAU + 0.5;
        let v = (d[1] / long).clamp(-1.0, 1.0).acos() / std::f32::consts::PI;
        let (x, y) = (u * self.w as f32 - 0.5, (v * self.h as f32 - 0.5).clamp(0.0, self.h as f32 - 1.0));
        let (x0, y0) = (x.floor(), y.floor());
        let (fx, fy) = (x - x0, y - y0);
        let get = |i: f32, j: f32| self.px[(j as usize).min(self.h - 1) * self.w + (i as i64).rem_euclid(self.w as i64) as usize];
        let (a, b, c, e) = (get(x0, y0), get(x0 + 1.0, y0), get(x0, y0 + 1.0), get(x0 + 1.0, y0 + 1.0));
        [0, 1, 2].map(|i| (a[i] * (1.0 - fx) + b[i] * fx) * (1.0 - fy) + (c[i] * (1.0 - fx) + e[i] * fx) * fy)
    }

    /// How bright to show it, from what the sky half usually is.
    fn exposure(&self) -> f32 {
        let sky = &self.px[..self.w * self.h / 2];
        let mean = (sky.iter().step_by(7).map(|p| (light(*p) + 1e-4).ln()).sum::<f32>() / (sky.len() / 7).max(1) as f32).exp();
        (0.42 / mean).clamp(0.5, 2.5)
    }

    /// Degrees its brightest spot is above the horizon.
    pub fn sun(&self) -> f32 {
        let i = (0..self.px.len()).max_by(|a, b| light(self.px[*a]).total_cmp(&light(self.px[*b]))).unwrap_or(0);
        90.0 - ((i / self.w) as f32 + 0.5) / self.h as f32 * 180.0
    }

    /// One face (`Bk`, `Dn`, `Ft`, `Lf`, `Rt`, `Up`) as a PNG.
    pub fn face(&self, name: &str) -> Result<Vec<u8>, String> {
        let e = self.exposure();
        let mut out = Vec::with_capacity(SIDE * SIDE * 3);
        for j in 0..SIDE {
            for i in 0..SIDE {
                let a = (i as f32 + 0.5) / SIDE as f32 * 2.0 - 1.0;
                let b = (j as f32 + 0.5) / SIDE as f32 * 2.0 - 1.0;
                let d = match name {
                    "Lf" => [1.0, -b, a],
                    "Rt" => [-1.0, -b, -a],
                    "Bk" => [-a, -b, 1.0],
                    "Ft" => [a, -b, -1.0],
                    "Up" => [-b, 1.0, -a],
                    "Dn" => [b, -1.0, -a],
                    _ => return Err(format!("no face '{name}'")),
                };
                let c = self.sample(d).map(|v| v * e);
                // bright things roll off to white, dark ones stay
                let l = light(c).max(1e-6);
                let k = (1.0 + l / 9.0) / (1.0 + l);
                out.extend(c.map(|v| ((v * k * 1.15).clamp(0.0, 1.0).powf(1.0 / 2.2) * 255.0).round() as u8));
            }
        }
        png(SIDE, SIDE, &out)
    }
}

fn png(w: usize, h: usize, rgb: &[u8]) -> Result<Vec<u8>, String> {
    let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
    for row in rgb.chunks_exact(w * 3) {
        // each byte less the one of the pixel before it
        let mut line = vec![1u8];
        line.extend(row.iter().enumerate().map(|(i, v)| v.wrapping_sub(if i < 3 { 0 } else { row[i - 3] })));
        z.write_all(&line).map_err(|e| e.to_string())?;
    }
    let data = z.finish().map_err(|e| e.to_string())?;
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut chunk = |name: &[u8; 4], body: &[u8]| {
        out.extend((body.len() as u32).to_be_bytes());
        let mut crc = flate2::Crc::new();
        crc.update(name);
        crc.update(body);
        out.extend(name);
        out.extend(body);
        out.extend(crc.sum().to_be_bytes());
    };
    let mut head = Vec::new();
    head.extend((w as u32).to_be_bytes());
    head.extend((h as u32).to_be_bytes());
    head.extend([8, 2, 0, 0, 0]);
    chunk(b"IHDR", &head);
    chunk(b"IDAT", &data);
    chunk(b"IEND", &[]);
    Ok(out)
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// A small panorama: blue above, brown below, a sun ahead at 45 degrees.
    pub fn sample() -> Vec<u8> {
        let (w, h) = (64usize, 32usize);
        let mut b = format!("#?RADIANCE\nFORMAT=32-bit_rle_rgbe\n\n-Y {h} +X {w}\n").into_bytes();
        for y in 0..h {
            b.extend([2, 2, 0, w as u8]);
            for c in 0..4 {
                let v = if y < h / 2 { [40, 80, 200, 128] } else { [90, 60, 30, 127] }[c];
                if y == 8 {
                    // counted out: everything alike but the middle
                    b.push(w as u8);
                    b.extend((0..w).map(|x| if x == w / 2 { [255, 255, 255, 138][c] } else { v }));
                } else {
                    b.extend([128 + w as u8, v]);
                }
            }
        }
        b
    }

    #[test]
    fn a_panorama_has_six_faces() {
        let p = read(&sample()).unwrap();
        assert_eq!((p.w, p.h), (64, 32));
        assert!((p.sun() - 42.0).abs() < 4.0, "{}", p.sun());
        let up = p.sample([0.0, 1.0, 0.0]);
        let down = p.sample([0.3, -1.0, 0.1]);
        assert!(up[2] > up[0] && down[0] > down[2]);
        // ahead is -Z, the middle of the picture
        assert!(p.sample([0.0, 1.0, -1.0])[0] > 10.0 && p.sample([0.0, 1.0, 1.0])[0] < 1.0);
        for f in crate::textures::FACES {
            assert!(p.face(f).unwrap().starts_with(b"\x89PNG"));
        }
        assert!(read(b"#?RADIANCE\n\n-Y 9 +X 9\n").is_err() && read(b"no").is_err());
    }
}
