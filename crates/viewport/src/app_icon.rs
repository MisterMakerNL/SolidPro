//! Application mark: the SolidPro S in its red and white frame, shared by desktop, packaging
//! and CLI. Drawn from `docs/solidpro/solidpro-icon.svg` (its author's own artwork): the same
//! frames, the same S outline and the same 9-unit black strokes, in that SVG's 332-unit square.
//! Geometry and colours are supplied here without reading application environment variables.
type P = (f32, f32);

/// The mark's side in SVG units: it is square.
const SIDE: f32 = 332.0;
/// The frames' and the S's red, and the outline black and the field white.
const RED: [u8; 3] = [0xed, 0x1c, 0x24];
const BLACK: [u8; 3] = [0, 0, 0];
const WHITE: [u8; 3] = [0xff, 0xff, 0xff];
/// The strokes' width in SVG units.
const STROKE: f32 = 9.0;
/// Where the S sits in the square (the SVG's `translate`).
const S_OFFSET: P = (19.5, -3.2);
/// The S's outline, as the SVG gives it: absolute moves, lines and cubic curves.
const S_PATH: &str = "M145.834 282.288 C131.181 282.288 116.917 279.735 103.041 274.629 C89.165 269.523 76.677 261.53 65.576 250.651 L91.552 218.681 C99.322 225.564 108.147 230.837 118.027 234.5 C127.906 238.163 137.619 239.995 147.166 239.995 C157.379 239.995 164.983 238.108 169.978 234.333 C174.973 230.559 177.471 225.453 177.471 219.014 C177.471 212.132 174.64 207.081 168.979 203.862 C163.318 200.643 155.714 197.035 146.167 193.039 L117.86 181.383 C110.534 178.275 103.54 174.057 96.88 168.728 C90.219 163.4 84.78 156.851 80.562 149.08 C76.344 141.31 74.234 132.207 74.234 121.772 C74.234 109.784 77.509 98.905 84.059 89.136 C90.608 79.368 99.711 71.597 111.366 65.825 C123.022 60.052 136.398 57.166 151.495 57.166 C164.594 57.166 177.193 59.553 189.293 64.326 C201.393 69.099 212.105 75.815 221.43 84.474 L195.454 116.111 C188.35 111.005 181.079 106.953 173.641 103.956 C166.204 100.958 158.822 99.46 151.495 99.46 C143.059 99.46 136.343 101.181 131.348 104.622 C126.352 108.063 123.855 112.892 123.855 119.108 C123.855 125.769 127.018 130.764 133.346 134.094 C139.673 137.424 147.499 140.977 156.824 144.751 L184.797 156.073 C198.118 161.402 208.608 168.728 216.268 178.053 C223.927 187.377 227.757 199.699 227.757 215.018 C227.757 227.007 224.538 238.108 218.1 248.32 C211.661 258.533 202.337 266.747 190.126 272.964 C177.915 279.18 163.151 282.288 145.834 282.288 Z";

/// The S's outline as one closed polygon in SVG units, its curves cut into short straight pieces;
/// none when the path can't be read.
fn s_outline() -> Option<Vec<P>> {
    // Commands are letters that may touch their first number ("M145.8"): split them off.
    let spaced: String = S_PATH.chars().flat_map(|c| if c.is_ascii_alphabetic() { vec![' ', c, ' '] } else { vec![c] }).collect();
    let tokens: Vec<&str> = spaced.split_whitespace().collect();
    let number = |i: usize| -> Option<f32> { tokens.get(i)?.parse().ok() };
    let point = |i: usize| -> Option<P> { Some((number(i)? + S_OFFSET.0, number(i + 1)? + S_OFFSET.1)) };
    let mut points: Vec<P> = Vec::new();
    let mut i = 0;
    while let Some(command) = tokens.get(i) {
        match *command {
            "M" | "L" => {
                points.push(point(i + 1)?);
                i += 3;
            }
            "C" => {
                let start = *points.last()?;
                let (c1, c2, end) = (point(i + 1)?, point(i + 3)?, point(i + 5)?);
                const PIECES: usize = 16;
                for k in 1..=PIECES {
                    let t = k as f32 / PIECES as f32;
                    let u = 1.0 - t;
                    let (a, b, c, d) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
                    points.push((a * start.0 + b * c1.0 + c * c2.0 + d * end.0, a * start.1 + b * c1.1 + c * c2.1 + d * end.1));
                }
                i += 7;
            }
            "Z" => break,
            _ => return None,
        }
    }
    (points.len() >= 3).then_some(points)
}

/// Fill polygon `v` (samples) with `colour`: even-odd spans per row, so concave outlines work.
fn fill(buf: &mut [[u8; 4]], n: usize, v: &[P], colour: [u8; 3]) {
    let (top, bottom) = v.iter().fold((f32::MAX, f32::MIN), |(a, b), p| (a.min(p.1), b.max(p.1)));
    let mut xs = Vec::with_capacity(v.len());
    for y in ((top - 0.5).ceil() as i32).max(0)..=((bottom - 0.5).floor() as i32).min(n as i32 - 1) {
        let cy = y as f32 + 0.5;
        xs.clear();
        for i in 0..v.len() {
            let (a, b) = (v[i], v[(i + 1) % v.len()]);
            if (a.1 <= cy) != (b.1 <= cy) {
                xs.push(a.0 + (cy - a.1) / (b.1 - a.1) * (b.0 - a.0));
            }
        }
        xs.sort_by(f32::total_cmp);
        for &[from, to] in xs.as_chunks::<2>().0 {
            for x in ((from - 0.5).ceil() as i32).max(0)..=((to - 0.5).floor() as i32).min(n as i32 - 1) {
                if let Some(px) = buf.get_mut(y as usize * n + x as usize) {
                    *px = [colour[0], colour[1], colour[2], 255];
                }
            }
        }
    }
}

/// An axis-aligned rectangle from `(x0, y0)` to `(x1, y1)`.
fn rect(x0: f32, y0: f32, x1: f32, y1: f32) -> Vec<P> {
    vec![(x0, y0), (x1, y0), (x1, y1), (x0, y1)]
}

/// Draw a closed outline `v` (samples) as a line `width` wide: each piece a quad, each corner a
/// disc, as an SVG stroke with round joins looks.
fn stroke(buf: &mut [[u8; 4]], n: usize, v: &[P], width: f32, colour: [u8; 3]) {
    let r = width / 2.0;
    for i in 0..v.len() {
        let (a, b) = (v[i], v[(i + 1) % v.len()]);
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let len = (dx * dx + dy * dy).sqrt();
        if len > 0.0 {
            let (nx, ny) = (-dy / len * r, dx / len * r);
            fill(buf, n, &[(a.0 + nx, a.1 + ny), (b.0 + nx, b.1 + ny), (b.0 - nx, b.1 - ny), (a.0 - nx, a.1 - ny)], colour);
        }
        let disc: Vec<P> = (0..16).map(|k| k as f32 * std::f32::consts::TAU / 16.0).map(|t| (a.0 + r * t.cos(), a.1 + r * t.sin())).collect();
        fill(buf, n, &disc, colour);
    }
}

/// Render the application mark as row-major, straight-alpha RGBA pixels.
///
/// Returns an error unless `size` is in `1..=2048`; the image is `size` pixels square.
pub fn rgba(size: usize) -> Result<Vec<u8>, String> {
    if !(1..=2048).contains(&size) {
        return Err("icon size must be 1..=2048".into());
    }
    let s_outline = s_outline().ok_or("icon: the S outline can't be read")?;
    // Coverage buffer at 4x4 samples per pixel (2x2 for big sizes), averaged down at the end.
    let ss = if size > 512 { 2 } else { 4 };
    let n = size * ss;
    let mut buf = vec![[0u8; 4]; n * n];
    let s = n as f32 / SIDE; // SVG units -> samples: the mark fills the square
    let at = |p: &P| (p.0 * s, p.1 * s);
    let scaled = |v: Vec<P>| v.iter().map(at).collect::<Vec<P>>();
    let h = STROKE / 2.0;
    // The outer frame: black edge, red band, black edge, white field (the SVG's two rects with
    // their strokes, painted in order).
    fill(&mut buf, n, &scaled(rect(0.0, 0.0, SIDE, SIDE)), BLACK);
    fill(&mut buf, n, &scaled(rect(4.5 + h, 4.5 + h, 327.5 - h, 327.5 - h)), RED);
    fill(&mut buf, n, &scaled(rect(31.5 - h, 31.5 - h, 300.5 + h, 300.5 + h)), BLACK);
    fill(&mut buf, n, &scaled(rect(31.5 + h, 31.5 + h, 300.5 - h, 300.5 - h)), WHITE);
    // The S: filled red, then its black stroke over the edge.
    let outline = scaled(s_outline);
    fill(&mut buf, n, &outline, RED);
    stroke(&mut buf, n, &outline, STROKE * s, BLACK);
    // Average each ss x ss block down to one pixel (straight alpha = covered share).
    let mut rgba = Vec::with_capacity(size * size * 4);
    for y in 0..size {
        for x in 0..size {
            let (mut sum, mut cnt) = ([0u32; 3], 0u32);
            for j in 0..ss {
                for i in 0..ss {
                    let p = buf[(y * ss + j) * n + x * ss + i];
                    if p[3] != 0 {
                        cnt += 1;
                        for k in 0..3 {
                            sum[k] += u32::from(p[k]);
                        }
                    }
                }
            }
            if cnt == 0 {
                rgba.extend_from_slice(&[0, 0, 0, 0]);
            } else {
                let a = 255 * cnt / (ss * ss) as u32;
                rgba.extend_from_slice(&[(sum[0] / cnt) as u8, (sum[1] / cnt) as u8, (sum[2] / cnt) as u8, a as u8]);
            }
        }
    }
    Ok(rgba)
}

#[cfg(test)]
mod tests {
    /// The mark at window and package sizes: a square of the right size, opaque edge to edge,
    /// with the red frame, the white field and the red S where the SVG draws them.
    #[test]
    fn the_solidpro_mark_draws_its_frame_field_and_s() {
        for size in [16, 24, 32, 48, 64, 128, 256] {
            let pixels = super::rgba(size).expect("valid size");
            assert_eq!(pixels.len(), size * size * 4);
            assert!(pixels.as_chunks::<4>().0.iter().all(|p| p[3] > 0), "{size}: opaque to the edges");
        }
        let size = 332;
        let pixels = super::rgba(size).expect("valid size");
        let px = |x: usize, y: usize| pixels.as_chunks::<4>().0[y * size + x];
        assert_eq!(px(16, 166)[..3], super::RED, "the red frame band");
        assert_eq!(px(1, 166)[..3], super::BLACK, "the outer black edge");
        assert_eq!(px(50, 50)[..3], super::WHITE, "the white field");
        let red_in_field = (40..292).flat_map(|y| (40..292).map(move |x| (x, y))).filter(|&(x, y)| px(x, y)[..3] == super::RED).count();
        assert!(red_in_field > 252 * 252 / 6, "the S fills part of the field: {red_in_field} red pixels");
        assert!(super::rgba(0).is_err());
        assert!(super::rgba(2049).is_err());
    }
}
