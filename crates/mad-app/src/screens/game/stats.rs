//! Ours (`prefs.stats`): the Statistik window, line charts over the years of this session (Kontor key J). Net worth
//! and cash come from the ledger (`LedgerYear`); what it lacks (the rivals, the branch counts, the prices) is taken
//! at every year end into `StatYear`. Both live in memory only, like the ledger: a loaded game starts with none.

use super::*;
use mad_sim::state::{CITIES, GOODS};

/// Ours: a year's end as the charts need it beyond the ledger.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct StatYear {
    pub(super) year: u16,
    /// (person, name, net worth) of each human's rival as the Spielstand picks him (rules-28).
    pub(super) rivals: Vec<(u8, String, i32)>,
    /// (person, branches) of the humans and the rivals.
    pub(super) branches: Vec<(u8, u8)>,
    pub(super) prices: [[u8; GOODS]; CITIES],
}

/// A line's colour: a house colour (the flags' remap, rules-30 §1) or the palette entry nearest an RGB.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Ink {
    House(u8),
    Rgb([u8; 3]),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Series {
    pub(super) name: String,
    pub(super) ink: Ink,
    pub(super) dashed: bool,
    pub(super) points: Vec<(u16, i32)>,
}

/// Rivals have no house colour: dark inks that read on the parchment.
const RIVAL_INK: [[u8; 3]; 6] = [[60, 60, 60], [130, 70, 30], [70, 90, 140], [120, 120, 120], [40, 110, 60], [140, 50, 100]];
/// One ink per city on the price page.
const CITY_INK: [[u8; 3]; CITIES] = [[190, 30, 30], [30, 70, 190], [30, 130, 40], [210, 140, 0], [120, 40, 160], [0, 140, 150], [140, 80, 20], [220, 80, 160], [50, 50, 50], [120, 140, 0]];

/// Window, plot box (screen pixels) and the top of the legend / goods rows (window pixels).
const RECT: [i32; 4] = [10, 4, 620, 472];
const PLOT: [i32; 4] = [150, 100, 448, 220];
const BOTTOM: i32 = 352;

impl Game {
    /// Ours: the year `year` just ended; kept whatever the option (as the ledger), a replayed year replaces its entry.
    pub(super) fn stats_record(&mut self, year: u16) {
        let humans: Vec<usize> = self.st.humans().collect();
        let mut rivals: Vec<(u8, String, i32)> = vec![];
        for &h in &humans {
            // on a copy, as the Spielstand: the pick rolls dice
            if let Some(r) = self.st.clone().rival_of(h)
                && !rivals.iter().any(|x| x.0 as usize == r)
            {
                rivals.push((r as u8, self.person_name(r as u8), self.st.net_worth(r)));
            }
        }
        let branches = humans.iter().copied().chain(rivals.iter().map(|r| r.0 as usize)).map(|p| (p as u8, self.st.branches(p).min(255) as u8)).collect();
        let prices = std::array::from_fn(|c| std::array::from_fn(|g| self.st.cities[c].price(g)));
        self.stats.retain(|s| s.year != year);
        self.stats.push(StatYear { year, rivals, branches, prices });
    }

    /// The lines of chart `page` for the viewer `h`: 0 net worth and cash, 1 the prices of good `good` (every city or
    /// their mean), 2 the branches per house.
    pub(super) fn stats_series(&self, assets: &Assets, h: usize, page: u8, good: u8, all: bool) -> Vec<Series> {
        let humans = || {
            let mut v: Vec<u8> = vec![];
            for p in self.ledger.iter().map(|y| y.person).chain(self.stats.iter().flat_map(|s| s.branches.iter().map(|b| b.0)).filter(|&p| self.st.persons[p as usize].human())) {
                if !v.contains(&p) {
                    v.push(p);
                }
            }
            v.sort_by_key(|&p| (p as usize != h, p));
            v
        };
        let house = |p: u8| Ink::House(self.st.persons[p as usize].colour());
        // later entries win: an undone turn records its year again
        let by_year = |pts: &mut Vec<(u16, i32)>| {
            pts.reverse();
            pts.sort_by_key(|p| p.0);
            pts.dedup_by_key(|p| p.0);
        };
        let rivals = || {
            let mut v: Vec<(u8, String)> = vec![];
            for s in self.stats.iter().rev() {
                for r in &s.rivals {
                    if !v.iter().any(|x| x.0 == r.0) {
                        v.push((r.0, r.1.clone()));
                    }
                }
            }
            v.sort_by_key(|r| r.0);
            v
        };
        let mut out = vec![];
        match page {
            0 => {
                for p in humans() {
                    let mut worth: Vec<(u16, i32)> = self.ledger.iter().filter(|y| y.person == p).map(|y| (y.year, y.worth)).collect();
                    by_year(&mut worth);
                    out.push(Series { name: self.person_name(p), ink: house(p), dashed: false, points: worth });
                    if p as usize == h {
                        let mut cash: Vec<(u16, i32)> = self.ledger.iter().filter(|y| y.person == p).map(|y| (y.year, y.cash)).collect();
                        by_year(&mut cash);
                        out.push(Series { name: assets.prefs.borrow().tr("Kasse", "Cash").to_string(), ink: house(p), dashed: true, points: cash });
                    }
                }
                for (k, (r, name)) in rivals().into_iter().enumerate() {
                    let mut pts: Vec<(u16, i32)> = self.stats.iter().filter_map(|s| s.rivals.iter().find(|x| x.0 == r).map(|x| (s.year, x.2))).collect();
                    by_year(&mut pts);
                    out.push(Series { name, ink: Ink::Rgb(RIVAL_INK[k % RIVAL_INK.len()]), dashed: false, points: pts });
                }
            }
            1 => {
                let g = good as usize % GOODS;
                let mut years: Vec<&StatYear> = self.stats.iter().collect();
                years.sort_by_key(|s| s.year);
                if all {
                    for c in 0..CITIES {
                        let pts = years.iter().map(|s| (s.year, s.prices[c][g] as i32)).collect();
                        out.push(Series { name: self.loc(c as u8).to_string(), ink: Ink::Rgb(CITY_INK[c]), dashed: false, points: pts });
                    }
                } else {
                    // the mean of the ten cities, rounded
                    let pts = years.iter().map(|s| (s.year, ((0..CITIES).map(|c| s.prices[c][g] as i32).sum::<i32>() * 2 + CITIES as i32) / (2 * CITIES as i32))).collect();
                    out.push(Series { name: self.good(g as u8).to_string(), ink: Ink::Rgb([40, 30, 20]), dashed: false, points: pts });
                }
            }
            _ => {
                let count = |p: u8| {
                    let mut pts: Vec<(u16, i32)> = self.stats.iter().filter_map(|s| s.branches.iter().find(|b| b.0 == p).map(|b| (s.year, b.1 as i32))).collect();
                    by_year(&mut pts);
                    pts
                };
                for p in humans() {
                    out.push(Series { name: self.person_name(p), ink: house(p), dashed: false, points: count(p) });
                }
                for (k, (r, name)) in rivals().into_iter().enumerate() {
                    out.push(Series { name, ink: Ink::Rgb(RIVAL_INK[k % RIVAL_INK.len()]), dashed: false, points: count(r) });
                }
            }
        }
        out.retain(|s| !s.points.is_empty());
        out
    }

    /// The window: title, the three page tabs, a note on short data, the chart's space (drawn in `draw_stats`) and on
    /// the price page the goods and the city choice.
    pub(super) fn open_stats(&mut self, assets: &Assets, m: Menu, h: usize) {
        let Menu::Stats(page, good, all) = m else { return };
        let pr = assets.prefs.borrow().clone();
        let tr = |de: &'static str, en: &'static str| pr.tr(de, en).to_string();
        let mut f = Form::default();
        f.raw(b"$C^ ").txt(&tr("Statistik", "Statistics")).raw(b" _$N$C");
        let tabs = [tr("Vermögen", "Net worth"), tr("Preise", "Prices"), tr("Niederlassungen", "Branches")];
        for (k, name) in tabs.iter().enumerate() {
            if k > 0 {
                f.raw(b"     ");
            }
            // the page shown in gold, the others are the items
            if k as u8 == page {
                f.raw(b"$g").txt(name).raw(b"$t");
            } else {
                f.item(t(name), Action::Open(Menu::Stats(k as u8, good, all)));
            }
        }
        f.raw(b"$N$C");
        let series = self.stats_series(assets, h, page, good, all);
        let first = series.iter().filter_map(|s| s.points.first()).map(|p| p.0).min();
        match first {
            None => {
                f.txt(&tr("Noch kein Jahr abgeschlossen.", "No year finished yet."));
            }
            Some(y) if y > 1600 => {
                f.txt(&format!("{} {y}: {}", tr("Erst ab", "Only from"), tr("Spielstände haben keinen Verlauf.", "a save holds no history.")));
            }
            _ => {}
        }
        f.raw(format!("$N${BOTTOM}{{").as_bytes());
        if page == 1 {
            // the fifteen goods in three rows of five, the chosen one in gold; then every city or their mean
            for row in 0..3 {
                for col in 0..5 {
                    let g = (row * 5 + col) as u8;
                    f.raw(format!("$|${}[$L", 24 + 118 * col).as_bytes());
                    if g == good {
                        f.raw(b"$g").txt(self.good(g)).raw(b"$t");
                    } else {
                        let name = self.good(g).to_string();
                        f.item(t(&name), Action::Open(Menu::Stats(page, g, all)));
                    }
                    f.raw(b"$E");
                }
                f.raw(b"$|$N");
            }
            f.raw(b"$C");
            for (k, name) in [tr("Durchschnitt", "Average"), tr("Alle Städte", "All cities")].iter().enumerate() {
                if k > 0 {
                    f.raw(b"     ");
                }
                if all == (k == 1) {
                    f.raw(b"$g").txt(name).raw(b"$t");
                } else {
                    f.item(t(name), Action::Open(Menu::Stats(page, good, k == 1)));
                }
            }
            f.raw(b"$N");
        }
        self.popups.push_back(f.popup_at(RECT).with_menu(m));
    }

    /// The chart of the Statistik window in front: axes, grid, the lines and (but on the price page with one line)
    /// the legend.
    pub(super) fn draw_stats(&self, frame: &mut Frame, assets: &Assets, m: Menu) {
        let (Menu::Stats(page, good, all), Some(h)) = (m, self.me()) else { return };
        let series = self.stats_series(assets, h, page, good, all);
        let [px, py, mut pw, ph] = PLOT;
        // every city: their names in a column right of a narrower chart (the goods take the space below)
        if page == 1 && all {
            pw -= 160;
        }
        let dark = ink_px(frame, [40, 30, 20]);
        let faint = ink_px(frame, [150, 120, 80]);
        // the box
        for (x, y, w, hh) in [(px, py, pw, 1), (px, py + ph, pw + 1, 1), (px, py, 1, ph), (px + pw, py, 1, ph)] {
            fill(frame, [x, y, w, hh], if y == py + ph || x == px { dark } else { faint });
        }
        let Some((y0, y1)) = series.iter().flat_map(|s| s.points.iter().map(|p| p.0)).fold(None, |r: Option<(u16, u16)>, y| Some(r.map_or((y, y), |(a, b)| (a.min(y), b.max(y))))) else {
            return;
        };
        // the value axis' unit left of the year labels
        label(frame, assets, if page == 2 { assets.prefs.borrow().tr("Anzahl", "Count") } else { "Taler" }, RECT[0] + 14, py + ph + 7, 0);
        let (lo, hi) = series.iter().flat_map(|s| s.points.iter().map(|p| p.1)).fold((0, 0), |(a, b), v| (a.min(v), b.max(v)));
        let (lo, hi, step) = nice_range(lo as i64, hi as i64);
        // a single year sits in the middle
        let (ya, yb) = if y0 == y1 { (y0 as i32 - 1, y1 as i32 + 1) } else { (y0 as i32, y1 as i32) };
        let sx = |y: i32| px + 6 + ((y - ya) as i64 * (pw - 12) as i64 / (yb - ya) as i64) as i32;
        let sy = |v: i64| py + ph - ((v - lo) * ph as i64 / (hi - lo)) as i32;
        // value grid and labels in Taler (prices: Taler per unit)
        let mut v = lo;
        while v <= hi {
            let y = sy(v);
            if y > py && y < py + ph {
                dots(frame, px + 1, y, pw - 1, if v == 0 { dark } else { faint });
            }
            label(frame, assets, &dotted(v), px - 8, y - 11, 2);
            v += step;
        }
        // years: a tick and a label every 1, 2, 5, 10, 20, 25 or 50 years, at most seven labels
        let span = (y1 - y0) as i32;
        let ystep = [1, 2, 5, 10, 20, 25, 50, 100].into_iter().find(|&s| span / s <= 6).unwrap_or(100);
        // the first year too when the first regular label is far from it
        let first = (y0 as i32 + ystep - 1) / ystep * ystep;
        for y in y0 as i32..=y1 as i32 {
            if y % ystep != 0 && !(y == y0 as i32 && first - y > ystep / 2) {
                continue;
            }
            let x = sx(y);
            fill(frame, [x, py + ph + 1, 1, 4], dark);
            label(frame, assets, &y.to_string(), x, py + ph + 7, 1);
        }
        // the lines, then a dot on every year
        for s in &series {
            let c = self.ink(frame, assets, s.ink);
            for w in s.points.windows(2) {
                line(frame, (sx(w[0].0 as i32), sy(w[0].1 as i64)), (sx(w[1].0 as i32), sy(w[1].1 as i64)), c, s.dashed);
            }
            for &(y, v) in &s.points {
                fill(frame, [sx(y as i32) - 1, sy(v as i64) - 1, 3, 3], c);
            }
        }
        if page == 1 {
            if all {
                for (k, s) in series.iter().enumerate() {
                    let (x, y) = (px + pw + 10, py + 22 * k as i32);
                    let c = self.ink(frame, assets, s.ink);
                    fill(frame, [x, y + 10, 18, 3], c);
                    label(frame, assets, &s.name, x + 24, y, 0);
                }
            }
            return;
        }
        // legend: a sample of the line and the name, a house's in its colour, wrapped over three lines
        let (mut x, mut y) = (RECT[0] + 24, RECT[1] + BOTTOM + 2);
        for s in &series {
            let name: String = s.name.chars().take(24).collect();
            let w = 30 + text_width(assets, &name) + 18;
            if x + w > RECT[0] + RECT[2] - 12 {
                (x, y) = (RECT[0] + 24, y + 26);
            }
            if y > RECT[1] + RECT[3] - 30 {
                break;
            }
            let c = self.ink(frame, assets, s.ink);
            line(frame, (x, y + 11), (x + 22, y + 11), c, s.dashed);
            fill(frame, [x + 10, y + 10, 3, 3], c);
            // the rivals have no house colour: plain text
            if matches!(s.ink, Ink::House(_)) {
                inked(frame, assets, &name, x + 30, y, c);
            } else {
                label(frame, assets, &name, x + 30, y, 0);
            }
            x += w;
        }
    }

    fn ink(&self, frame: &Frame, assets: &Assets, ink: Ink) -> u16 {
        match ink {
            Ink::Rgb(rgb) => ink_px(frame, rgb),
            Ink::House(k) => house_px(assets, k).unwrap_or_else(|| ink_px(frame, [40, 30, 20])),
        }
    }
}

/// A house colour as the owner flags show it: the cloth's main shade (the most frequent pixel the colour remap changes,
/// leaving out the shadow, black in colour 0) remapped to colour `k`.
pub(super) fn house_px(assets: &Assets, k: u8) -> Option<u16> {
    let flags = assets.icon8(0x196);
    let img = flags.first()?;
    let maps: Vec<Vec<u16>> = (0..6).map(|j| assets.remap(img, 5 * j).pixels).collect();
    let rgb = |v: u16| if assets.hicolor { crate::gfx::rgb555_to_u32(v).to_be_bytes()[1..].to_vec() } else { assets.palette[v as usize & 255].to_vec() };
    let mut count: Vec<(usize, usize)> = vec![];
    for i in (0..img.pixels.len()).filter(|&i| img.opaque[i] && maps.iter().any(|m| m[i] != maps[0][i]) && rgb(maps[0][i]).iter().map(|&c| c as u32).sum::<u32>() >= 96) {
        match count.iter_mut().find(|c| img.pixels[c.0] == img.pixels[i]) {
            Some(c) => c.1 += 1,
            None => count.push((i, 1)),
        }
    }
    count.into_iter().max_by_key(|c| c.1).map(|c| maps[k.min(5) as usize][c.0])
}

/// The frame value nearest `rgb`: exact in hicolor, else the nearest palette entry.
fn ink_px(frame: &Frame, rgb: [u8; 3]) -> u16 {
    if frame.hicolor {
        return crate::gfx::rgb555(rgb);
    }
    let d = |c: &[u8; 3]| (0..3).map(|i| (c[i] as i32 - rgb[i] as i32).pow(2)).sum::<i32>();
    (0..256).min_by_key(|&i| d(&frame.palette[i])).unwrap_or(0) as u16
}

fn put(frame: &mut Frame, x: i32, y: i32, v: u16) {
    if (0..crate::gfx::W as i32).contains(&x) && (0..crate::gfx::H as i32).contains(&y) {
        let i = y as usize * crate::gfx::W + x as usize;
        frame.pixels[i] = v;
        frame.text[i] = false;
    }
}

fn fill(frame: &mut Frame, [x, y, w, h]: [i32; 4], v: u16) {
    for yy in y..y + h {
        for xx in x..x + w {
            put(frame, xx, yy, v);
        }
    }
}

/// A dotted horizontal grid line.
fn dots(frame: &mut Frame, x: i32, y: i32, w: i32, v: u16) {
    for xx in (x..x + w).step_by(3) {
        put(frame, xx, y, v);
    }
}

/// A 1 px line (Bresenham); dashed: 5 px on, 3 off.
fn line(frame: &mut Frame, (x0, y0): (i32, i32), (x1, y1): (i32, i32), v: u16, dashed: bool) {
    let (dx, dy) = ((x1 - x0).abs(), -(y1 - y0).abs());
    let (sx, sy) = (if x0 < x1 { 1 } else { -1 }, if y0 < y1 { 1 } else { -1 });
    let (mut x, mut y, mut err, mut n) = (x0, y0, dx + dy, 0);
    loop {
        if !dashed || n % 8 < 5 {
            put(frame, x, y, v);
        }
        n += 1;
        if x == x1 && y == y1 {
            break;
        }
        let e2 = 2 * err;
        if e2 >= dy {
            err += dy;
            x += sx;
        }
        if e2 <= dx {
            err += dx;
            y += sy;
        }
    }
}

/// Lower bound, upper bound and step of a value axis with at most six steps of 1, 2 or 5 times a power of ten;
/// zero always on it.
pub(super) fn nice_range(lo: i64, hi: i64) -> (i64, i64, i64) {
    let lo = lo.min(0);
    let hi = hi.max(lo + 1);
    let raw = ((hi - lo) as f64 / 5.0).max(1.0);
    let p = 10f64.powi(raw.log10().floor() as i32);
    let step = [1.0, 2.0, 5.0, 10.0].into_iter().map(|m| m * p).find(|&s| s >= raw).unwrap_or(10.0 * p) as i64;
    (lo.div_euclid(step) * step, (hi + step - 1).div_euclid(step) * step, step)
}

fn text_width(assets: &Assets, s: &str) -> i32 {
    t(s).iter().filter_map(|&b| mad_assets::font::glyph_for_cp437(b)).map(|g| assets.font.advance[g as usize | 0x80] as i32).sum()
}

/// Dark text with its top-left (align 0), top centre (1) or top-right (2) at (x, y).
fn label(frame: &mut Frame, assets: &Assets, s: &str, x: i32, y: i32, align: i32) {
    let laid = text::layout(&assets.font, &[b"$L".as_slice(), &t(s)].concat(), &[], &[], 640, &[]);
    text::draw(frame, &assets.font, &laid, x - text::INSET - text_width(assets, s) * align / 2, y - text::INSET);
}

/// Text in ink `v` with the dark outline of the gold font (as the hovered gold items, rules-42 §3).
fn inked(frame: &mut Frame, assets: &Assets, s: &str, x: i32, y: i32, v: u16) {
    let laid = text::layout(&assets.font, &[b"$L$g".as_slice(), &t(s)].concat(), &[], &[], 640, &[]);
    frame.glyph = true;
    for &(gx, gy, g) in &laid.glyphs {
        if g == text::SPACE || g >= 0x80 {
            continue;
        }
        let (gx, gy) = (x + gx - text::INSET, y + gy - text::INSET);
        for (dx, dy) in [(-1, -1), (0, -1), (1, -1), (-1, 0), (1, 0), (-1, 1), (0, 1), (1, 1)] {
            frame.blit(&assets.font.glyphs[g as usize | 0x80], gx + dx, gy + dy);
        }
        let img = &assets.font.glyphs[g as usize];
        frame.blit(&mad_assets::sprite::Image { pixels: vec![v; img.pixels.len()], ..img.clone() }, gx, gy);
    }
    frame.glyph = false;
}
