//! Springs, and blurring done on the CPU: egui can't blur, so blurred text and pictures are made
//! once as small textures and then drawn like any other image.

use crate::ui::*;

/// A value pulled towards a target, with momentum.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Spring {
    pub(crate) x: f32,
    v: f32,
}

impl Spring {
    pub(crate) fn at(x: f32) -> Self {
        Spring { x, v: 0.0 }
    }

    /// Move for `dt` seconds. Returns whether it's still moving.
    pub(crate) fn pull(&mut self, to: f32, stiffness: f32, damping: f32, dt: f32) -> bool {
        // Small steps keep it stable when a frame took long.
        let n = (dt / 0.004).ceil().clamp(1.0, 60.0);
        let h = dt.min(0.24) / n;
        for _ in 0..n as u32 {
            self.v += (stiffness * (to - self.x) - damping * self.v) * h;
            self.x += self.v * h;
        }
        let range = to.abs().max(1.0);
        if (to - self.x).abs() < 0.0005 * range && self.v.abs() < 0.005 * range {
            *self = Spring::at(to);
            return false;
        }
        true
    }
}

pub(crate) fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Gaussian blur of `n`-channel pixels, in place. Edges repeat outwards.
pub(crate) fn gaussian(px: &mut [f32], w: usize, h: usize, n: usize, sigma: f32) {
    if w == 0 || h == 0 || sigma < 0.1 {
        return;
    }
    let r = (sigma * 3.0).ceil() as usize;
    let k: Vec<f32> = (0..=r).map(|i| (-((i * i) as f32) / (2.0 * sigma * sigma)).exp()).collect();
    let total = k[0] + 2.0 * k[1..].iter().sum::<f32>();
    let k: Vec<f32> = k.into_iter().map(|v| v / total).collect();
    let mut line = vec![0.0f32; w.max(h) * n];
    // Along one row or column: `step` floats from one pixel to the next.
    let mut pass = |px: &mut [f32], start: usize, step: usize, len: usize| {
        for i in 0..len {
            for c in 0..n {
                let get = |j: usize| px[start + j * step + c];
                let mut v = get(i) * k[0];
                for (d, kd) in k.iter().enumerate().skip(1) {
                    v += (get(i.saturating_sub(d)) + get((i + d).min(len - 1))) * kd;
                }
                line[i * n + c] = v;
            }
        }
        for i in 0..len {
            px[start + i * step..][..n].copy_from_slice(&line[i * n..][..n]);
        }
    };
    for y in 0..h {
        pass(px, y * w * n, n, w);
    }
    for x in 0..w {
        pass(px, x * n, w * n, h);
    }
}

/// A picture blurred to soft shapes; `sigma` is a fraction of its width.
pub(crate) fn blurred(img: &egui::ColorImage, sigma: f32) -> egui::ColorImage {
    let [w, h] = img.resolution();
    let mut px: Vec<f32> = img.pixels().iter().flat_map(|c| [c.r(), c.g(), c.b()]).map(|v| v as f32).collect();
    gaussian(&mut px, w, h, 3, sigma * w as f32);
    let out = px.chunks_exact(3).map(|c| Color32::from_rgb(c[0].round() as u8, c[1].round() as u8, c[2].round() as u8));
    egui::ColorImage::new([w, h], out.collect())
}

/// Text drawn out of focus: the same line at a few strengths of blur, to fade between.
pub(crate) struct SoftText {
    levels: Vec<egui::TextureHandle>,
    /// Where the textures go relative to the galley's origin, in points.
    rect: Rect,
}

impl SoftText {
    /// Blur strengths, as fractions of the text size.
    const SIGMA: [f32; 3] = [0.04, 0.08, 0.125];
    pub(crate) const LEVELS: f32 = Self::SIGMA.len() as f32;

    /// `atlas` is the font atlas's image, taken after `g` was laid out. `g` can be laid out larger
    /// than it's shown: `shrink` pixels of it become one.
    pub(crate) fn new(
        ctx: &egui::Context,
        g: &Galley,
        size: f32,
        shrink: usize,
        atlas: &egui::ColorImage,
    ) -> Option<Self> {
        let ppp = g.pixels_per_point;
        let b = g.mesh_bounds;
        if !b.is_positive() {
            return None;
        }
        let n = shrink.max(1);
        let pad = (Self::SIGMA[2] * size * ppp * 3.0).ceil() / ppp;
        let origin = ((b.min - vec2(pad, pad)) * ppp).floor();
        let far = ((b.max + vec2(pad, pad)) * ppp).ceil();
        let part = |v: f32| (v / n as f32).ceil() as usize;
        let (w, h) = (part(far.x - origin.x), part(far.y - origin.y));
        if w > 4096 || h > 4096 {
            return None;
        }
        // The glyphs' coverage, copied out of the atlas at full resolution.
        let (fw, fh) = (w * n, h * n);
        let mut full = vec![0u8; fw * fh];
        for row in &g.rows {
            for glyph in row.glyphs.iter().filter(|g| !g.uv_rect.is_nothing()) {
                let Some(v) = row.visuals.mesh.vertices.get(glyph.first_vertex as usize) else { continue };
                let at = ((row.pos + v.pos.to_vec2()) * ppp - origin).round();
                let (min, max) = (glyph.uv_rect.min, glyph.uv_rect.max);
                for y in min[1]..max[1] {
                    for x in min[0]..max[0] {
                        let (dx, dy) = (at.x as isize + (x - min[0]) as isize, at.y as isize + (y - min[1]) as isize);
                        if dx < 0 || dy < 0 || dx >= fw as isize || dy >= fh as isize {
                            continue;
                        }
                        let a = atlas.pixels()[y as usize * atlas.width() + x as usize].a();
                        // Where letters overlap (joined scripts) they don't add up.
                        let to = &mut full[dy as usize * fw + dx as usize];
                        *to = (*to).max(a);
                    }
                }
            }
        }
        let mut small = vec![0.0f32; w * h];
        for (y, row) in full.chunks_exact(fw).enumerate() {
            for (x, v) in row.iter().enumerate() {
                small[y / n * w + x / n] += *v as f32 / (n * n) as f32;
            }
        }
        let mut levels = Vec::new();
        let mut done = 0.0f32;
        for s in Self::SIGMA {
            // Blurring what's already blurred adds up: only the difference is needed.
            let s = s * size * ppp / n as f32;
            gaussian(&mut small, w, h, 1, (s * s - done * done).max(0.0).sqrt());
            done = s;
            let px = small.iter().map(|v| Color32::from_white_alpha(v.round().clamp(0.0, 255.0) as u8)).collect();
            levels.push(ctx.load_texture("soft-text", egui::ColorImage::new([w, h], px), egui::TextureOptions::LINEAR));
        }
        Some(SoftText { levels, rect: Rect::from_min_size(origin / ppp, vec2(fw as f32, fh as f32) / ppp) })
    }

    /// Paint at `origin`, scaled by `scale` about it, `level` blurred (from 0, where the caller's
    /// sharp text takes over, to `LEVELS`).
    pub(crate) fn paint(&self, p: &Painter, origin: Pos2, scale: f32, level: f32, alpha: f32) {
        let r = Rect::from_min_size(origin + self.rect.min.to_vec2() * scale, self.rect.size() * scale);
        let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        let level = level.clamp(0.0, Self::LEVELS);
        for (i, t) in self.levels.iter().enumerate() {
            let weight = 1.0 - (level - (i + 1) as f32).abs();
            let a = (alpha * weight * 255.0).round();
            if a >= 1.0 {
                p.image(t.id(), r, uv, Color32::from_white_alpha(a as u8));
            }
        }
    }
}

/// Paint a texture in horizontal strips whose opacity is `alpha(y)`, with `y` from 0 at the top of
/// `rect` to 1 at its bottom. `tint` colours it (white leaves a picture as it is).
pub(crate) fn strips(
    p: &Painter,
    rect: Rect,
    tex: egui::TextureId,
    uv: Rect,
    tint: Color32,
    alpha: impl Fn(f32) -> f32,
) {
    const N: u32 = 40;
    let mut m = egui::Mesh::with_texture(tex);
    for i in 0..=N {
        let t = i as f32 / N as f32;
        let c = tint.gamma_multiply(alpha(t).clamp(0.0, 1.0));
        let (y, v) = (egui::lerp(rect.y_range(), t), egui::lerp(uv.y_range(), t));
        for (x, u) in [(rect.left(), uv.left()), (rect.right(), uv.right())] {
            m.vertices.push(egui::epaint::Vertex { pos: pos2(x, y), uv: pos2(u, v), color: c });
        }
        if i > 0 {
            let n = i * 2;
            m.add_triangle(n - 2, n - 1, n);
            m.add_triangle(n - 1, n + 1, n);
        }
    }
    p.add(m);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blur_keeps_the_total_and_spreads_out() {
        let (w, h) = (41, 31);
        let mut px = vec![0.0; w * h];
        px[15 * w + 20] = 100.0;
        gaussian(&mut px, w, h, 1, 2.0);
        assert!((px.iter().sum::<f32>() - 100.0).abs() < 0.5);
        assert!(px[15 * w + 20] < 10.0 && px[15 * w + 22] > 1.0);
        // The same in every direction.
        assert!((px[15 * w + 23] - px[12 * w + 20]).abs() < 1e-3);
        // A flat picture stays flat, edges included.
        let mut flat = vec![7.0; 9 * 5 * 3];
        gaussian(&mut flat, 9, 5, 3, 3.0);
        assert!(flat.iter().all(|v| (v - 7.0).abs() < 1e-3));
    }

    #[test]
    fn springs_settle() {
        for dt in [0.001, 0.016, 0.1, 5.0] {
            let mut s = Spring::at(0.0);
            let mut n = 0;
            while s.pull(300.0, 210.0, 24.0, dt) {
                n += 1;
                assert!(n < 5000 && s.x.is_finite() && s.x < 400.0, "dt {dt}: {s:?}");
            }
            assert_eq!(s.x, 300.0);
        }
    }
}
