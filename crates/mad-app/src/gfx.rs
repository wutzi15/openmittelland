//! 640x480 framebuffer (palette indices, or RGB555 in hicolor mode), sprite blitting, and window scaling math.

use crate::prefs::Look;
use mad_assets::{palette::Palette, sprite::Image};

pub const W: usize = 640;
pub const H: usize = 480;

pub struct Frame {
    /// Palette indices, or `0RRRRRGGGGGBBBBB` when `hicolor` (video mode 3, `ICONS3`).
    pub pixels: Vec<u16>,
    pub palette: Palette,
    pub hicolor: bool,
    /// Ours (Extras "Bild: Schrift"): which pixels a glyph drew last, so the presenter can smooth the text alone.
    pub text: Vec<bool>,
    /// Blits mark their pixels in `text` while this is set (`text::draw`).
    pub glyph: bool,
}

/// RGB555 of an 8-bit palette entry.
pub fn rgb555([r, g, b]: [u8; 3]) -> u16 {
    ((r as u16 >> 3) << 10) | ((g as u16 >> 3) << 5) | (b as u16 >> 3)
}

/// 0x00RRGGBB of an RGB555 value (low bits replicated).
pub fn rgb555_to_u32(v: u16) -> u32 {
    let e = |c: u16| ((c << 3) | (c >> 2)) as u32;
    e(v >> 10 & 31) << 16 | e(v >> 5 & 31) << 8 | e(v & 31)
}

impl Frame {
    pub fn new(palette: Palette) -> Self {
        Self { pixels: vec![0; W * H], palette, hicolor: false, text: vec![false; W * H], glyph: false }
    }

    /// Starts a screen drawn in the mode of `assets`: clears, takes its palette and colour depth.
    pub fn begin(&mut self, assets: &crate::assets::Assets) {
        self.palette = assets.palette;
        self.hicolor = assets.hicolor;
        self.pixels.fill(0);
        self.text.fill(false);
    }

    /// Solid rectangle `[x, y, w, h]` in the palette entry nearest `rgb` (or exact in hicolor).
    pub fn fill_rgb(&mut self, [x, y, w, h]: [i32; 4], rgb: [u8; 3]) {
        let v = if self.hicolor {
            rgb555(rgb)
        } else {
            let d = |c: &[u8; 3]| (0..3).map(|i| (c[i] as i32 - rgb[i] as i32).pow(2)).sum::<i32>();
            (0..256).min_by_key(|&i| d(&self.palette[i])).unwrap_or(0) as u16
        };
        for py in y.max(0)..(y + h).min(H as i32) {
            for px in x.max(0)..(x + w).min(W as i32) {
                self.pixels[py as usize * W + px as usize] = v;
                self.text[py as usize * W + px as usize] = false;
            }
        }
    }


    /// Darkens `[x, y, w, h]` to about half (a shadow): exact in hicolor, else to the nearest palette entry.
    pub fn shade(&mut self, [x, y, w, h]: [i32; 4]) {
        let dark: Vec<u16> = if self.hicolor {
            vec![]
        } else {
            let half = |c: [u8; 3]| c.map(|v| v / 2);
            let d = |a: &[u8; 3], b: [u8; 3]| (0..3).map(|i| (a[i] as i32 - b[i] as i32).pow(2)).sum::<i32>();
            (0..256).map(|i| (0..256).min_by_key(|&j| d(&self.palette[j], half(self.palette[i]))).unwrap_or(0) as u16).collect()
        };
        for py in y.max(0)..(y + h).min(H as i32) {
            for px in x.max(0)..(x + w).min(W as i32) {
                let v = &mut self.pixels[py as usize * W + px as usize];
                *v = if self.hicolor { (*v >> 1) & 0x3DEF } else { dark[*v as usize & 255] };
            }
        }
    }

    /// A 1 px rectangle border in the colour nearest `rgb`.
    pub fn outline_rgb(&mut self, [x, y, w, h]: [i32; 4], rgb: [u8; 3]) {
        for r in [[x, y, w, 1], [x, y + h - 1, w, 1], [x, y, 1, h], [x + w - 1, y, 1, h]] {
            self.fill_rgb(r, rgb);
        }
    }

    /// Switches an 8-bit frame to hicolor through its palette (lossless), so hicolor images can be drawn on it.
    pub fn make_hicolor(&mut self) {
        if !self.hicolor {
            for p in &mut self.pixels {
                *p = rgb555(self.palette[*p as usize & 255]);
            }
            self.hicolor = true;
        }
    }

    /// Draws an 8-bit (palette index) image in either mode: through the palette in hicolor.
    pub fn blit_idx(&mut self, img: &Image, x: i32, y: i32) {
        if !self.hicolor {
            return self.blit(img, x, y);
        }
        let conv = Image { pixels: img.pixels.iter().map(|&p| rgb555(self.palette[p as usize & 255])).collect(), ..img.clone() };
        self.blit(&conv, x, y);
    }


    /// Draws an 8-bit image with its top-left at (x, y), clipped, transparent where not opaque.
    pub fn blit(&mut self, img: &Image, x: i32, y: i32) {
        self.blit_clip(img, x, y, false, false, [0, 0, W as i32, H as i32]);
    }

    /// Blit mirrored horizontally (`fx`) and/or vertically (`fy`), clipped to `[x0, y0, x1, y1)`
    /// (which must lie on screen).
    pub fn blit_clip(&mut self, img: &Image, x: i32, y: i32, fx: bool, fy: bool, [x0, y0, x1, y1]: [i32; 4]) {
        for sy in 0..img.height {
            let dy = y + sy as i32;
            if !(y0..y1).contains(&dy) {
                continue;
            }
            let ry = if fy { img.height - 1 - sy } else { sy };
            for sx in 0..img.width {
                let dx = x + sx as i32;
                let rx = if fx { img.width - 1 - sx } else { sx };
                let i = ry * img.width + rx;
                if (x0..x1).contains(&dx) && img.opaque[i] {
                    self.pixels[dy as usize * W + dx as usize] = img.pixels[i];
                    self.text[dy as usize * W + dx as usize] = self.glyph;
                }
            }
        }
    }

    /// Blitter colour mode 1..0x7F (`formats.md` §8.4): every opaque pixel in palette index `c`.
    #[allow(dead_code)] // drawing aids for fidelity work
    pub fn blit_solid(&mut self, img: &Image, x: i32, y: i32, c: u8) {
        let v = if self.hicolor { rgb555(self.palette[c as usize]) } else { c as u16 };
        let solid = Image { pixels: vec![v; img.pixels.len()], ..img.clone() };
        self.blit(&solid, x, y);
    }

    /// Every opaque pixel in the colour `rgb` (the palette entry nearest to it in 8-bit mode).
    pub fn blit_rgb_solid(&mut self, img: &Image, x: i32, y: i32, rgb: [u8; 3]) {
        let v = if self.hicolor {
            rgb555(rgb)
        } else {
            let d = |c: &[u8; 3]| (0..3).map(|i| (c[i] as i32 - rgb[i] as i32).pow(2)).sum::<i32>();
            (0..256).min_by_key(|&i| d(&self.palette[i])).unwrap_or(0) as u16
        };
        let solid = Image { pixels: vec![v; img.pixels.len()], ..img.clone() };
        self.blit(&solid, x, y);
    }

    /// 1-px rectangle outline `[x, y, w, h]`, clipped.
    #[allow(dead_code)]
    pub fn outline(&mut self, [x, y, w, h]: [i32; 4], c: u8) {
        let c = if self.hicolor { rgb555(self.palette[c as usize]) } else { c as u16 };
        let mut put = |px: i32, py: i32| {
            if (0..W as i32).contains(&px) && (0..H as i32).contains(&py) {
                self.pixels[py as usize * W + px as usize] = c;
            }
        };
        for i in 0..w {
            put(x + i, y);
            put(x + i, y + h - 1);
        }
        for j in 0..h {
            put(x, y + j);
            put(x + w - 1, y + j);
        }
    }

    /// Converts to 0x00RRGGBB, scaled into a `dw`x`dh` buffer at [`fit`] (nearest neighbour); the rest is black.
    pub fn present(&self, out: &mut [u32], dw: usize, dh: usize, integer: bool) {
        if dw == 0 || dh == 0 {
            return;
        }
        let lut: Vec<u32> = if self.hicolor {
            (0..32768u16).map(rgb555_to_u32).collect()
        } else {
            self.palette.iter().map(|&[r, g, b]| u32::from_be_bytes([0, r, g, b])).collect()
        };
        let r = fit(dw, dh, integer);
        out.fill(0);
        for y in 0..r.h {
            let sy = y * H / r.h;
            let row = &mut out[(r.y + y) * dw + r.x..][..r.w];
            for (x, o) in row.iter_mut().enumerate() {
                *o = lut[self.pixels[sy * W + x * W / r.w] as usize];
            }
        }
    }

    pub fn to_rgb(&self) -> Vec<u8> {
        if self.hicolor {
            return self.pixels.iter().flat_map(|&v| rgb555_to_u32(v).to_be_bytes()[1..].to_vec()).collect();
        }
        self.pixels.iter().flat_map(|&i| self.palette[i as usize]).collect()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    pub x: usize,
    pub y: usize,
    pub w: usize,
    pub h: usize,
}

/// Where the 640x480 picture goes in a `dw`x`dh` window, centred: the largest 4:3 rectangle that fits, or
/// with `integer` (Extras) the largest whole multiple of 640x480 (sharp pixels; below 1x the 4:3 rectangle).
pub fn fit(dw: usize, dh: usize, integer: bool) -> Rect {
    let s = if integer { (dw / W).min(dh / H) } else { 0 };
    let (w, h) = if s >= 1 { (W * s, H * s) } else if dw * H < dh * W { (dw, dw * H / W) } else { (dh * W / H, dh) };
    let (w, h) = (w.max(1).min(dw.max(1)), h.max(1).min(dh.max(1)));
    Rect { x: (dw - w.min(dw)) / 2, y: (dh - h.min(dh)) / 2, w, h }
}

/// Window pixel to framebuffer pixel; `None` outside the picture.
pub fn to_frame(r: Rect, px: f64, py: f64) -> Option<(i32, i32)> {
    let (x, y) = (px - r.x as f64, py - r.y as f64);
    if x < 0.0 || y < 0.0 || x >= r.w as f64 || y >= r.h as f64 {
        return None;
    }
    Some(((x * W as f64 / r.w as f64) as i32, (y * H as f64 / r.h as f64) as i32))
}

/// Window pixel to framebuffer pixel, clamped to the picture's edge (the pointer over the letterbox bars).
pub fn to_frame_clamped(r: Rect, px: f64, py: f64) -> (i32, i32) {
    let x = (px - r.x as f64).clamp(0.0, r.w as f64 - 1.0);
    let y = (py - r.y as f64).clamp(0.0, r.h as f64 - 1.0);
    ((x * W as f64 / r.w as f64) as i32, (y * H as f64 / r.h as f64) as i32)
}

/// Ours (Extras "Bild"): brings the picture to the window smoothed. It keeps the last frame and its scaled picture
/// and redoes only the box that changed (the pointer, a line of text), so a still screen costs one copy.
#[derive(Default)]
pub struct Presenter {
    /// Picture size and look the buffers below were made for.
    key: (usize, usize, Look),
    /// MMPX factor (1: none; else 2 or 4).
    k: usize,
    /// Last frame as 0x00RRGGBB, with [`TEXT`] set on glyph pixels for `Look::Text`.
    src: Vec<u32>,
    /// `src` at `k` times its size.
    big: Vec<u32>,
    /// `big` resampled to the picture size: what goes to the window.
    pic: Vec<u32>,
}

const TEXT: u32 = 1 << 24;
/// How far (in frame pixels) a changed pixel reaches in the MMPX output: 3 for one 2x step, 5 for two
/// (`presenter_updates_the_changed_box_only`).
const REACH: usize = 5;

/// One MMPX 2x step: `src` (`sw` x `sh`, 0x00RRGGBB) to `2sw` x `2sh`, the edge pixels repeated outside.
///
/// MMPX ("MMPX Style-Preserving Pixel-Art Magnification", JCGT 2021), ported from the reference implementation.
/// Copyright 2020 Morgan McGuire & Mara Gagiu. Permission is hereby granted, free of charge, to any person obtaining
/// a copy of this software and associated documentation files (the "Software"), to deal in the Software without
/// restriction, including without limitation the rights to use, copy, modify, merge, publish, distribute,
/// sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is furnished to do so,
/// subject to the following conditions: The above copyright notice and this permission notice shall be included in
/// all copies or substantial portions of the Software. THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY
/// KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A
/// PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
/// CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR
/// IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.
fn mmpx2(src: &[u32], sw: usize, sh: usize) -> Vec<u32> {
    let at = |x: isize, y: isize| src[y.clamp(0, sh as isize - 1) as usize * sw + x.clamp(0, sw as isize - 1) as usize];
    let luma = |c: u32| (c >> 16 & 255) + (c >> 8 & 255) + (c & 255);
    let any = |v: u32, o: &[u32]| o.contains(&v);
    let all = |v: u32, o: &[u32]| o.iter().all(|&o| o == v);
    let mut out = vec![0; 4 * sw * sh];
    for (y, x) in (0..sh as isize).flat_map(|y| (0..sw as isize).map(move |x| (y, x))) {
        let (a, b, c) = (at(x - 1, y - 1), at(x, y - 1), at(x + 1, y - 1));
        let (d, e, f) = (at(x - 1, y), at(x, y), at(x + 1, y));
        let (g, h, i) = (at(x - 1, y + 1), at(x, y + 1), at(x + 1, y + 1));
        let (mut j, mut k, mut l, mut m) = (e, e, e, e);
        if !all(e, &[a, b, c, d, f, g, h, i]) {
            let (p, q, r, s) = (at(x, y - 2), at(x - 2, y), at(x + 2, y), at(x, y + 2));
            let (bl, dl, el, fl, hl) = (luma(b), luma(d), luma(e), luma(f), luma(h));
            // 1:1 slope rules
            if d == b && d != h && d != f && (el >= dl || e == a) && any(e, &[a, c, g]) && (el < dl || a != d || e != p || e != q) {
                j = d;
            }
            if b == f && b != d && b != h && (el >= bl || e == c) && any(e, &[a, c, i]) && (el < bl || c != b || e != p || e != r) {
                k = b;
            }
            if h == d && h != f && h != b && (el >= hl || e == g) && any(e, &[a, g, i]) && (el < hl || g != h || e != s || e != q) {
                l = h;
            }
            if f == h && f != b && f != d && (el >= fl || e == i) && any(e, &[c, g, i]) && (el < fl || i != h || e != r || e != s) {
                m = f;
            }
            // intersection rules
            if e != f && all(e, &[c, i, d, q]) && all(f, &[b, h]) && f != at(x + 3, y) {
                (k, m) = (f, f);
            }
            if e != d && all(e, &[a, g, f, r]) && all(d, &[b, h]) && d != at(x - 3, y) {
                (j, l) = (d, d);
            }
            if e != h && all(e, &[g, i, b, p]) && all(h, &[d, f]) && h != at(x, y + 3) {
                (l, m) = (h, h);
            }
            if e != b && all(e, &[a, c, h, s]) && all(b, &[d, f]) && b != at(x, y - 3) {
                (j, k) = (b, b);
            }
            if bl < el && all(e, &[g, h, i, s]) && !any(e, &[a, d, c, f]) {
                (j, k) = (b, b);
            }
            if hl < el && all(e, &[a, b, c, p]) && !any(e, &[d, g, i, f]) {
                (l, m) = (h, h);
            }
            if fl < el && all(e, &[a, d, g, q]) && !any(e, &[b, c, i, h]) {
                (k, m) = (f, f);
            }
            if dl < el && all(e, &[c, f, i, r]) && !any(e, &[b, a, g, h]) {
                (j, l) = (d, d);
            }
            // 2:1 slope rules
            if h != b {
                if !any(h, &[a, e, c]) {
                    if all(h, &[g, f, r]) && !any(h, &[d, at(x + 2, y - 1)]) {
                        l = m;
                    }
                    if all(h, &[i, d, q]) && !any(h, &[f, at(x - 2, y - 1)]) {
                        m = l;
                    }
                }
                if !any(b, &[i, g, e]) {
                    if all(b, &[a, f, r]) && !any(b, &[d, at(x + 2, y + 1)]) {
                        j = k;
                    }
                    if all(b, &[c, d, q]) && !any(b, &[f, at(x - 2, y + 1)]) {
                        k = j;
                    }
                }
            }
            if f != d {
                if !any(d, &[i, e, c]) {
                    if all(d, &[a, h, s]) && !any(d, &[b, at(x + 1, y + 2)]) {
                        j = l;
                    }
                    if all(d, &[g, b, p]) && !any(d, &[h, at(x + 1, y - 2)]) {
                        l = j;
                    }
                }
                if !any(f, &[e, a, g]) {
                    if all(f, &[c, h, s]) && !any(f, &[b, at(x - 1, y + 2)]) {
                        k = m;
                    }
                    if all(f, &[i, b, p]) && !any(f, &[h, at(x - 1, y - 2)]) {
                        m = k;
                    }
                }
            }
        }
        let o = 2 * y as usize * 2 * sw + 2 * x as usize;
        out[o..o + 2].copy_from_slice(&[j, k]);
        out[o + 2 * sw..o + 2 * sw + 2].copy_from_slice(&[l, m]);
    }
    out
}

/// `src` (`w` x `h`) at `k` (a power of two) times its size by repeated MMPX 2x steps.
fn mmpx(src: Vec<u32>, w: usize, h: usize, k: usize) -> Vec<u32> {
    (0..k.trailing_zeros()).fold(src, |s, n| mmpx2(&s, w << n, h << n))
}

/// Runs `f(first row, rows)` over `buf` (rows of `stride`) in bands, on several threads when there is enough to do.
fn bands(buf: &mut [u32], stride: usize, f: impl Fn(usize, &mut [u32]) + Sync) {
    let rows = buf.len() / stride;
    let n = std::thread::available_parallelism().map_or(1, |n| n.get()).min(8).min(rows * stride / 65536).max(1);
    if n == 1 {
        return f(0, buf);
    }
    let per = rows.div_ceil(n);
    std::thread::scope(|s| {
        for (i, c) in buf.chunks_mut(per * stride).enumerate() {
            let f = &f;
            s.spawn(move || f(i * per, c));
        }
    });
}

/// `a` and `b` mixed, `w` of 256 parts `b`.
fn mix(a: u32, b: u32, w: u32) -> u32 {
    let rb = (((a & 0xFF00FF) * (256 - w) + (b & 0xFF00FF) * w) >> 8) & 0xFF00FF;
    rb | ((((a & 0xFF00) * (256 - w) + (b & 0xFF00) * w) >> 8) & 0xFF00)
}

/// Bilinear taps of destination pixel `i` of `n` in a source of `m`: the two source pixels and the weight of the second.
fn taps(i: usize, n: usize, m: usize) -> (usize, usize, u32) {
    let pos = ((2 * i + 1) * m * 128 / n).saturating_sub(128);
    let a = (pos >> 8).min(m - 1);
    (a, (a + 1).min(m - 1), (pos & 255) as u32)
}

impl Presenter {
    /// As [`Frame::present`], in the chosen look. `Original` is that function itself.
    pub fn present(&mut self, frame: &Frame, out: &mut [u32], dw: usize, dh: usize, integer: bool, look: Look) {
        let r = fit(dw, dh, integer);
        // nothing to sharpen at 1x and below
        if look == Look::Original || dw == 0 || dh == 0 || (look != Look::Smooth && r.w <= W) {
            return frame.present(out, dw, dh, integer);
        }
        self.update(frame, r.w, r.h, look);
        if (r.w, r.h) != (dw, dh) {
            out.fill(0);
        }
        for (y, row) in self.pic.chunks(r.w).enumerate() {
            out[(r.y + y) * dw + r.x..][..r.w].copy_from_slice(row);
        }
    }

    fn update(&mut self, frame: &Frame, pw: usize, ph: usize, look: Look) {
        if self.key != (pw, ph, look) || self.src.is_empty() {
            self.key = (pw, ph, look);
            // MMPX goes in 2x steps: 2x up to 1280 wide, 4x above, resampled to the picture below
            // ponytail: 4x cap, an 8x step would add 78 MB and a third pass for 5x and 6x windows
            self.k = if look == Look::Smooth { 1 } else if pw > 2 * W { 4 } else { 2 };
            self.src = vec![!0; W * H];
            self.big = vec![0; W * H * self.k * self.k];
            self.pic = vec![0; pw * ph];
        }
        let flag = |i: usize| if look == Look::Text && frame.text[i] { TEXT } else { 0 };
        let cur: Vec<u32> = if frame.hicolor {
            frame.pixels.iter().enumerate().map(|(i, &v)| rgb555_to_u32(v & 0x7FFF) | flag(i)).collect()
        } else {
            let rgb = |v: u16| u32::from_be_bytes([0, frame.palette[v as usize & 255][0], frame.palette[v as usize & 255][1], frame.palette[v as usize & 255][2]]);
            frame.pixels.iter().enumerate().map(|(i, &v)| rgb(v) | flag(i)).collect()
        };
        // the box that changed, grown by the scaler's reach
        let old = &self.src;
        let differs = |y: usize| cur[y * W..][..W] != old[y * W..][..W];
        let Some(y0) = (0..H).find(|&y| differs(y)) else { return };
        let y1 = (0..H).rfind(|&y| differs(y)).unwrap_or(y0) + 1;
        let (mut x0, mut x1) = (W, 0);
        for (a, b) in cur[y0 * W..y1 * W].chunks(W).zip(old[y0 * W..y1 * W].chunks(W)) {
            if let Some(l) = (0..W).find(|&x| a[x] != b[x]) {
                (x0, x1) = (x0.min(l), x1.max((0..W).rfind(|&x| a[x] != b[x]).unwrap_or(l) + 1));
            }
        }
        self.src = cur;
        let k = self.k;
        let grow = if k > 1 { REACH } else { 0 };
        let (x0, y0, x1, y1) = (x0.saturating_sub(grow), y0.saturating_sub(grow), (x1 + grow).min(W), (y1 + grow).min(H));
        let (src, bw, bh) = (&self.src, W * k, H * k);
        if k > 1 {
            // MMPX of the box, read with a margin of the same reach; with `Look::Text` only on and next to glyph pixels
            let (ix0, ix1) = (x0.saturating_sub(REACH), (x1 + REACH).min(W));
            bands(&mut self.big[y0 * k * bw..y1 * k * bw], k * bw, |first, rows| {
                let (a, b) = (y0 + first, y0 + first + rows.len() / (k * bw));
                let (iy0, iy1) = (a.saturating_sub(REACH), (b + REACH).min(H));
                let near = |x: usize, y: usize| (y.saturating_sub(1)..(y + 2).min(H)).any(|v| (x.saturating_sub(1)..(x + 2).min(W)).any(|u| src[v * W + u] & TEXT != 0));
                let (iw, ih) = (ix1 - ix0, iy1 - iy0);
                let scaled = if look == Look::Text && !(iy0..iy1).any(|y| src[y * W + ix0..y * W + ix1].iter().any(|&v| v & TEXT != 0)) {
                    vec![]
                } else {
                    mmpx((iy0..iy1).flat_map(|y| &src[y * W + ix0..y * W + ix1]).map(|&v| v & 0xFFFFFF).collect(), iw, ih, k)
                };
                for (j, row) in rows.chunks_mut(bw).enumerate() {
                    let y = a + j / k;
                    for x in x0..x1 {
                        let o = &mut row[x * k..][..k];
                        if scaled.is_empty() || look == Look::Text && !near(x, y) {
                            o.fill(src[y * W + x] & 0xFFFFFF);
                        } else {
                            let at = (((y - iy0) * k + j % k) * iw + x - ix0) * k;
                            o.copy_from_slice(&scaled[at..at + k]);
                        }
                    }
                }
            });
        }
        // the box in the picture: a copy where the factor fits the window, else bilinear
        let big = if k > 1 { &self.big } else { src };
        let exact = (pw, ph) == (bw, bh);
        let (px0, px1) = if exact { (x0 * k, x1 * k) } else { ((x0 * k * pw / bw).saturating_sub(2), ((x1 * k * pw).div_ceil(bw) + 2).min(pw)) };
        let (py0, py1) = if exact { (y0 * k, y1 * k) } else { ((y0 * k * ph / bh).saturating_sub(2), ((y1 * k * ph).div_ceil(bh) + 2).min(ph)) };
        let tx: Vec<_> = (px0..px1).map(|x| taps(x, pw, bw)).collect();
        bands(&mut self.pic[py0 * pw..py1 * pw], pw, |first, rows| {
            for (j, row) in rows.chunks_mut(pw).enumerate() {
                let y = py0 + first + j;
                if exact {
                    row[px0..px1].copy_from_slice(&big[y * bw + px0..y * bw + px1]);
                    continue;
                }
                let (a, b, wy) = taps(y, ph, bh);
                let (ra, rb) = (&big[a * bw..][..bw], &big[b * bw..][..bw]);
                for (o, &(l, r, wx)) in row[px0..px1].iter_mut().zip(&tx) {
                    *o = mix(mix(ra[l], ra[r], wx), mix(rb[l], rb[r], wx), wy) & 0xFFFFFF;
                }
            }
        });
    }
}

/// Writes the frame as PNG or PPM. Test hook: with `MAD_SHOT_PRESENT="3840x2160 mmpx"` (window size, then
/// `original`, `smooth`, `text` or `mmpx`, then `fit` for Extras "Ganzzahlig skalieren" off) every screenshot is
/// the window's picture instead, as [`Presenter::present`] makes it.
pub fn write_screenshot(path: &str, frame: &Frame) -> std::io::Result<()> {
    if let Ok(spec) = std::env::var("MAD_SHOT_PRESENT") {
        let mut it = spec.split_whitespace();
        let (dw, dh) = it.next().and_then(|s| s.split_once('x')).and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?))).ok_or_else(|| std::io::Error::other("MAD_SHOT_PRESENT: WxH look [fit]"))?;
        let look = Look::parse(it.next().unwrap_or("original"));
        let mut out = vec![0u32; dw * dh];
        Presenter::default().present(frame, &mut out, dw, dh, it.next() != Some("fit"), look);
        let rgb: Vec<u8> = out.iter().flat_map(|v| v.to_be_bytes()[1..].to_vec()).collect();
        let mut enc = png::Encoder::new(std::io::BufWriter::new(std::fs::File::create(path)?), dw as u32, dh as u32);
        enc.set_color(png::ColorType::Rgb);
        enc.set_compression(png::Compression::Fast);
        return enc.write_header().and_then(|mut w| w.write_image_data(&rgb)).map_err(std::io::Error::other);
    }
    let rgb = frame.to_rgb();
    if path.to_ascii_lowercase().ends_with(".png") {
        let mut enc = png::Encoder::new(std::fs::File::create(path)?, W as u32, H as u32);
        enc.set_color(png::ColorType::Rgb);
        enc.write_header().and_then(|mut w| w.write_image_data(&rgb)).map_err(std::io::Error::other)
    } else {
        let mut out = format!("P6\n{W} {H}\n255\n").into_bytes();
        out.extend(rgb);
        std::fs::write(path, out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fit_integer_and_fractional() {
        assert_eq!(fit(640, 480, false), Rect { x: 0, y: 0, w: 640, h: 480 });
        assert_eq!(fit(1920, 1080, false), Rect { x: 240, y: 0, w: 1440, h: 1080 });
        assert_eq!(fit(1920, 1080, true), Rect { x: 320, y: 60, w: 1280, h: 960 });
        assert_eq!(fit(1300, 1000, false), Rect { x: 0, y: 12, w: 1300, h: 975 });
        assert_eq!(fit(1300, 1000, true), Rect { x: 10, y: 20, w: 1280, h: 960 });
        assert_eq!(fit(2560, 1440, true), Rect { x: 320, y: 0, w: 1920, h: 1440 });
        // below 1x both fall back to the 4:3 rectangle
        assert_eq!(fit(320, 480, false), Rect { x: 0, y: 120, w: 320, h: 240 });
        assert_eq!(fit(320, 480, true), Rect { x: 0, y: 120, w: 320, h: 240 });
        assert_eq!(fit(0, 0, true).w, 1);
    }

    #[test]
    fn window_to_frame() {
        let r = fit(1920, 1080, true);
        assert_eq!(to_frame(r, 320.0, 60.0), Some((0, 0)));
        assert_eq!(to_frame(r, 1599.9, 1019.9), Some((639, 479)));
        assert_eq!(to_frame(r, 319.0, 500.0), None);
        assert_eq!(to_frame(r, 1600.0, 500.0), None);
        // over the bars the pointer stays at the edge
        assert_eq!(to_frame_clamped(r, 100.0, 0.0), (0, 0));
        assert_eq!(to_frame_clamped(r, 1900.0, 1079.0), (639, 479));
        assert_eq!(to_frame_clamped(r, 1599.9, 1019.9), (639, 479));
    }

    #[test]
    fn blit_clips_and_flips() {
        let mut f = Frame::new([[0; 3]; 256]);
        let img = Image { width: 2, height: 1, pixels: vec![1, 2], opaque: vec![true, false] };
        f.blit(&img, -1, 0);
        f.blit(&img, 638, 479);
        f.blit_clip(&img, 10, 10, true, false, [0, 0, 640, 480]);
        f.blit_clip(&img, 20, 10, true, false, [0, 0, 21, 480]);
        assert_eq!(&f.pixels[..2], &[0, 0]);
        assert_eq!(f.pixels[479 * W + 638], 1);
        assert_eq!((f.pixels[10 * W + 10], f.pixels[10 * W + 11]), (0, 1));
        assert_eq!(f.pixels[10 * W + 21], 0);
    }

    #[test]
    fn hicolor_conversion_and_indexed_blit() {
        assert_eq!(rgb555([255, 0, 8]), 0b11111_00000_00001);
        assert_eq!(rgb555_to_u32(0b11111_00000_00001), 0x00FF0008);
        let mut pal = [[0u8; 3]; 256];
        pal[7] = [248, 8, 0];
        let mut f = Frame::new(pal);
        f.hicolor = true;
        f.blit_idx(&Image { width: 1, height: 1, pixels: vec![7], opaque: vec![true] }, 3, 0);
        assert_eq!(f.pixels[3], rgb555(pal[7]));
        let mut out = vec![0u32; 640 * 480];
        f.present(&mut out, 640, 480, false);
        assert_eq!(out[3], 0x00FF0800);
    }

    /// A frame of noise with a few solid shapes, some of them marked as text.
    fn noisy(seed: u32) -> Frame {
        let mut f = Frame::new([[0; 3]; 256]);
        f.hicolor = true;
        let mut s = seed;
        for (i, p) in f.pixels.iter_mut().enumerate() {
            s = s.wrapping_mul(1664525).wrapping_add(1013904223);
            let (x, y) = (i % W, i / W);
            let shape = (x / 7 + y / 5) % 9 == 0 || (x + y) % 61 < 3;
            *p = if shape { 0x7C00 } else { (s >> 17) as u16 & 0x0C63 };
            f.text[i] = shape && y % 40 < 20;
        }
        f
    }

    #[test]
    fn presenter_original_is_present() {
        let f = noisy(1);
        for (dw, dh, integer) in [(1920, 1080, true), (1300, 1000, false), (640, 480, true)] {
            let (mut a, mut b) = (vec![1u32; dw * dh], vec![2u32; dw * dh]);
            f.present(&mut a, dw, dh, integer);
            Presenter::default().present(&f, &mut b, dw, dh, integer, Look::Original);
            assert!(a == b);
            // the sharpening looks have nothing to do at 1x
            if dw == 640 {
                Presenter::default().present(&f, &mut b, dw, dh, integer, Look::Mmpx);
                assert!(a == b);
                Presenter::default().present(&f, &mut b, dw, dh, integer, Look::Smooth);
                assert!(a == b);
            }
        }
    }

    /// MMPX at 2x and 4x: a changed pixel moves the output no further than `REACH`, and a crop read with a margin of
    /// `REACH` scales its inside as the whole image does. Two colours, so the long rules fire often.
    #[test]
    fn mmpx_reach() {
        let n = 24;
        let mut seed = 5u32;
        for _ in 0..400 {
            let mut img: Vec<u32> = (0..n * n)
                .map(|_| {
                    seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                    [0x000000, 0xFFFFFF, 0x808080][(seed >> 29) as usize % 3]
                })
                .collect();
            for k in [2, 4] {
                let a = mmpx(img.clone(), n, n, k);
                let c = n / 2;
                img[c * n + c] ^= 0xFFFFFF;
                let b = mmpx(img.clone(), n, n, k);
                img[c * n + c] ^= 0xFFFFFF;
                for i in (0..a.len()).filter(|&i| a[i] != b[i]) {
                    let (x, y) = (i % (n * k) / k, i / (n * k) / k);
                    assert!(x.abs_diff(c) <= REACH && y.abs_diff(c) <= REACH, "k {k}: change at {x},{y}");
                }
                let (x0, x1) = (c - REACH, c + REACH);
                let crop: Vec<u32> = (x0..x1).flat_map(|y| img[y * n + x0..y * n + x1].to_vec()).collect();
                let m = mmpx(crop, x1 - x0, x1 - x0, k);
                assert_eq!(m[(REACH * k) * (x1 - x0) * k + REACH * k], a[(c * k) * n * k + c * k], "k {k}: crop");
            }
        }
    }

    /// After a small change the kept picture, with only the changed box redone, equals a picture made from scratch.
    #[test]
    fn presenter_updates_the_changed_box_only() {
        for look in [Look::Mmpx, Look::Text, Look::Smooth] {
            for (dw, dh, integer) in [(1280, 960, true), (1920, 1080, true), (1500, 1000, false), (3840, 2160, true)] {
                let mut f = noisy(7);
                let mut p = Presenter::default();
                let (mut a, mut b) = (vec![0u32; dw * dh], vec![0u32; dw * dh]);
                p.present(&f, &mut a, dw, dh, integer, look);
                // a "pointer" in the middle and a pixel in the corner
                for (x, y) in [(300, 200), (301, 200), (300, 201), (305, 207), (639, 479)] {
                    f.pixels[y * W + x] = 0x03E0;
                    f.text[y * W + x] ^= true;
                }
                p.present(&f, &mut a, dw, dh, integer, look);
                Presenter::default().present(&f, &mut b, dw, dh, integer, look);
                assert!(a == b, "{look:?} {dw}x{dh}");
                // the text look leaves pixels away from glyphs as blocks
                if look == Look::Text && (dw, dh) == (1280, 960) {
                    let mut o = vec![0u32; dw * dh];
                    f.present(&mut o, dw, dh, integer);
                    let far = |x: usize, y: usize| (y.saturating_sub(1)..(y + 2).min(H)).all(|v| (x.saturating_sub(1)..(x + 2).min(W)).all(|u| !f.text[v * W + u]));
                    assert!((0..dw * dh).all(|i| !far(i % dw / 2, i / dw / 2) || a[i] == o[i]));
                    assert!(a != o);
                }
            }
        }
    }
}
