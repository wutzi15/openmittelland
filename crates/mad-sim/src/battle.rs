//! Tactical battle engine (docs/re/rules-07-castles-bandits-combat.md §5.2, §5.4, §5.6-§5.13).
//! Pure grid simulation over one `SZENARIO.DAT` field; setup and outcome live in `fight.rs`.
//! All units are computer-controlled (the original's ESC mode), and only ESC-mode RNG draws are
//! made (rules-07 §5.11 recommendation): presentation-only `rand` calls are skipped.
//!
//! Display-only draws (rules-73 §3.1, the [disp] entries) are the sample picks; the trace marks each point with an
//! [`Fx`] in frame order (cannon fired, walk frames 2 and 5 when the shared walk roll is below 60, strike and parry
//! frame 3, operate-cannon frame 5, bomb laid, hit, explosion with the outcome of its shared `rand(100)`, end of a
//! fall) and the app draws the picks from its own RNG, never from `State::rng`. Everything else, including the walk
//! and explosion `rand(100)`, the ambience and the music groups, is drawn in both modes and stays here.

use crate::rng::Rng;

pub const W: i32 = 30;
pub const H: i32 = 46;
const EMPTY: u8 = 0xFF;
const BLOCK: u8 = 0xFE; // obstacle, rubble or a reserved destination
const WALL: u8 = 0xFB;
const MARK2: u8 = 0xFD; // right half of a goods marker (banner slot)

pub const DX: [i32; 9] = [0, 1, 1, 1, 0, -1, -1, -1, 0];
pub const DY: [i32; 9] = [-1, -1, 0, 1, 1, 1, 0, -1, 0];
/// Neighbour order of the path search (`0x858C0`).
const NB: [usize; 8] = [0, 4, 6, 2, 7, 1, 5, 3];
/// Musket rays (`0x85000` / `0x85100`), 32 directions x 4 steps (§5.10).
const RAY: [([i32; 4], [i32; 4]); 32] = [
    ([-1, -1, -1, -1], [-1, -1, -1, -1]),
    ([-1, -1, 0, -1], [-1, -1, -1, -1]),
    ([-1, 0, -1, 0], [-1, -1, -1, -1]),
    ([0, 0, -1, 0], [-1, -1, -1, -1]),
    ([0, 0, 0, 0], [-1, -1, -1, -1]),
    ([0, 0, 1, 0], [-1, -1, -1, -1]),
    ([1, 0, 1, 0], [-1, -1, -1, -1]),
    ([1, 1, 0, 1], [-1, -1, -1, -1]),
    ([1, 1, 1, 1], [-1, -1, -1, -1]),
    ([1, 1, 1, 1], [-1, -1, 0, -1]),
    ([1, 1, 1, 1], [-1, 0, -1, 0]),
    ([1, 1, 1, 1], [0, 0, -1, 0]),
    ([1, 1, 1, 1], [0, 0, 0, 0]),
    ([1, 1, 1, 1], [0, 0, 1, 0]),
    ([1, 1, 1, 1], [1, 0, 1, 0]),
    ([1, 1, 1, 1], [1, 1, 0, 1]),
    ([1, 1, 1, 1], [1, 1, 1, 1]),
    ([1, 1, 0, 1], [1, 1, 1, 1]),
    ([1, 0, 1, 0], [1, 1, 1, 1]),
    ([0, 0, 1, 0], [1, 1, 1, 1]),
    ([0, 0, 0, 0], [1, 1, 1, 1]),
    ([0, 0, -1, 0], [1, 1, 1, 1]),
    ([-1, 0, -1, 0], [1, 1, 1, 1]),
    ([-1, -1, 0, -1], [1, 1, 1, 1]),
    ([-1, -1, -1, -1], [1, 1, 1, 1]),
    ([-1, -1, -1, -1], [1, 1, 0, 1]),
    ([-1, -1, -1, -1], [1, 0, 1, 0]),
    ([-1, -1, -1, -1], [0, 0, 1, 0]),
    ([-1, -1, -1, -1], [0, 0, 0, 0]),
    ([-1, -1, -1, -1], [0, 0, -1, 0]),
    ([-1, -1, -1, -1], [-1, 0, -1, 0]),
    ([-1, -1, -1, -1], [-1, -1, 0, -1]),
];
/// Animation lengths by man type and state 0..6 (`0x855C8`); 0 = unused.
const ANIM: [[i32; 7]; 12] = [
    [1, 8, 7, 6, 7, 0, 0],
    [1, 14, 7, 6, 6, 0, 0],
    [1, 0, 0, 6, 8, 14, 0],
    [1, 8, 8, 6, 6, 0, 0],
    [1, 8, 8, 6, 6, 0, 0],
    [1, 8, 6, 6, 7, 0, 0],
    [1, 14, 7, 6, 6, 0, 0],
    [1, 0, 0, 6, 8, 14, 0],
    [1, 7, 8, 6, 10, 0, 10],
    [1, 8, 7, 6, 7, 0, 0],
    [1, 10, 7, 6, 6, 0, 0],
    [1, 10, 7, 6, 6, 0, 0],
];
pub const MOVES: [i32; 12] = [6, 5, 6, 7, 6, 6, 5, 6, 9, 6, 6, 6];
const HP_BASE: [i32; 12] = [40, 30, 20, 60, 70, 40, 30, 20, 40, 70, 30, 30];
/// Default tactic by type (`0x857D8`).
fn default_tactic(t: u8) -> u8 {
    match t {
        2 | 7 => 1,
        4 | 9 => 8,
        _ => 0,
    }
}
/// Unit class (`0x85847`): 0..4 by type mod 5 for 0..9, 5 for carters and sailors.
pub fn class(t: u8) -> u8 {
    if t >= 10 { 5 } else { t % 5 }
}
fn is_cannon(t: u8) -> bool {
    t == 2 || t == 7
}
/// Computer tactic weights (`0x84E4E`) by side and strength.
const WEIGHTS: [[(u32, u32, u32); 5]; 2] = [
    [(20, 30, 50), (50, 20, 30), (80, 20, 0), (90, 10, 0), (100, 0, 0)],
    [(70, 20, 10), (60, 30, 10), (80, 10, 10), (80, 0, 20), (50, 0, 50)],
];

#[derive(Clone, Debug)]
pub struct Man {
    pub x: i32,
    pub y: i32,
    pub hp: i32,
    /// hit points at deployment (for the condition percentage of the tactic menu)
    pub max_hp: i32,
    pub cond: i32,
    pub typ: u8,
    pub part: u8,
    pub side: u8,
    /// troop slot 0..3 of the participant's order/garrison, 4 leader, 0xFF other
    pub slot: u8,
    pub unit: usize,
    state: u8,
    frames: i32,
    frame_idx: i32,
    moves: i32,
    /// target man; `Some(self)` = bomber fleeing his bomb
    target: Option<usize>,
    dest: Option<(i32, i32)>,
    pub fallen: bool,
    pub captured: bool,
    /// participant of the man who captured him (rules-42 §7.3: the prisoner's +0x10 at the fall's end)
    pub captor: u8,
    pub left: bool,
    marker_hit: bool,
    cannon: Option<usize>,
    op: (i32, i32),
    manned: bool,
    fired: bool,
    shots: i32,
    /// 0..7 (N, NE, ...); presentation only, no rule reads it
    facing: u8,
}

#[derive(Clone, Debug)]
struct Obj {
    typ: u8,
    x: i32,
    y: i32,
    part: u8,
    side: u8,
    frames: i32,
    frame_idx: i32,
    target: (i32, i32),
    facing: u8,
    alive: bool,
}

#[derive(Clone, Debug)]
pub struct Unit {
    pub typ: u8,
    pub part: u8,
    pub side: u8,
    pub tactic: u8,
    pub men: Vec<usize>,
    score: i32,
}

pub struct Battle {
    /// field 0..4 (rules-07 §5.1)
    pub field: usize,
    terrain: Vec<u8>,
    men_layer: Vec<u8>,
    obj_layer: Vec<Option<usize>>,
    pub men: Vec<Man>,
    objs: Vec<Obj>,
    pub units: Vec<Unit>,
    influence: Vec<i32>,
    pub idle: i32,
    ambience: u32,
    /// the battle song drawn at setup (group 0x1B)
    pub song: u8,
    pending_fx: Vec<Fx>,
    /// captured goods markers per participant (`0xDB800`)
    pub banners: [i32; 4],
    /// prisoners per participant (`0xDB804`)
    pub prisoners: [i32; 4],
    pub bombard: i32,
    pub wagons_lost: i32,
    pub markers_lost: i32,
    pub undecided: bool,
    pub held: i32,
    /// Picture of the fight, one entry per frame tick (`record` must be set before `fight`).
    pub record: bool,
    pub trace: Vec<Snap>,
    /// trace frames already handed out by `take_new_frames`
    shown: usize,
    /// Participants under human control (0 attacker owner, 1 defender owner; helpers never).
    pub human: [bool; 4],
}

/// One man in a [`Snap`]; (tx, ty) is the cell he is walking to (equal to (x, y) otherwise).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SnapMan {
    pub x: i8,
    pub y: i8,
    pub tx: i8,
    pub ty: i8,
    pub typ: u8,
    pub side: u8,
    /// participant whose colour he is drawn in (`0xDB7FC[+0x10]`): a prisoner shows his captor's (rules-42 §7.3)
    pub part: u8,
    pub state: u8,
    pub facing: u8,
    pub frame: u8,
    /// walk progress 0..=255
    pub progress: u8,
    pub fallen: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SnapObj {
    pub typ: u8,
    pub x: i8,
    pub y: i8,
    pub tx: i8,
    pub ty: i8,
    pub facing: u8,
    pub frame: u8,
    /// flight progress 0..=255
    pub progress: u8,
    pub side: u8,
    /// owner participant: cannons take its colour (rules-51 §1)
    pub part: u8,
}

/// A sound point of a frame (presentation only, rules-73 §3.1), in the frame's order; the app draws each one's
/// display-only sample pick from its own RNG.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fx {
    /// a man took damage (scream, `0x39 + rand(9)`)
    Hit,
    /// a bomb or cannon ball exploded (`0x33 + rand(6)`); `again`: the shared `rand(100)` was below 90, a second report
    Explosion { again: bool },
    /// the crowd/wind ambience roll fired (rules-07 §5.11)
    Ambience,
    /// a cannon fired (step logic, after the scatter: `0x33 + rand(6)`)
    Fire,
    /// walk frame 2 or 5 with the shared walk roll below 60 (`0x59 + rand(6)`)
    Walk,
    /// strike frame 3 of a man of this type
    Strike(u8),
    /// parry frame 3 of a man of this type
    Parry(u8),
    /// operate-cannon frame 5 (`0x58 + rand(1)`)
    Operate,
    /// a bomb laid, lay frame 6 (`0x58 + rand(1)`)
    Bomb,
    /// the end of a fall, death or capture (`0x43 + rand(2)`)
    FallEnd,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Snap {
    pub men: Vec<SnapMan>,
    pub objs: Vec<SnapObj>,
    pub fx: Vec<Fx>,
}

/// Frame cap of a recording (about an hour of game time at 20 frames per second).
const TRACE_CAP: usize = 72_000;

/// Tactic availability masks (`0x84E38`, rules-07 §5.8): bit `side + 6`, bit `class`, bit `field + 8`.
const TACTIC_MASK: [u16; 11] = [0x1FFB, 0x1FC4, 0x1C44, 0x077B, 0x07BB, 0x187B, 0x18BB, 0x1FFB, 0x1FFF, 0x1FFB, 0x1FFF];

/// One group of the tactic menu: the units of one troop type of a participant.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Group {
    pub typ: u8,
    pub men: u8,
    /// average hit points as a percentage of the deployment value
    pub strength: u8,
    pub tactic: u8,
    /// bit t set = tactic t may be chosen
    pub allowed: u16,
}

fn idx(x: i32, y: i32) -> usize {
    (y * W + x) as usize
}
fn inside(x: i32, y: i32) -> bool {
    (0..W).contains(&x) && (0..H).contains(&y)
}

impl Battle {
    /// `cells` = the 46 x 30 bytes of one field of SZENARIO.DAT.
    pub fn new(field: usize, cells: &[u8]) -> Self {
        let terrain = cells.to_vec();
        let men_layer = terrain
            .iter()
            .map(|&c| match c & 0x1F {
                1 => BLOCK,
                6 => WALL,
                _ => EMPTY,
            })
            .collect();
        Self {
            field,
            terrain,
            men_layer,
            obj_layer: vec![None; (W * H) as usize],
            men: vec![],
            objs: vec![],
            units: vec![],
            influence: vec![0; (W * H) as usize],
            idle: 10,
            ambience: 0,
            song: 0x10,
            pending_fx: vec![],
            banners: [0; 4],
            prisoners: [0; 4],
            bombard: 0,
            wagons_lost: 0,
            markers_lost: 0,
            undecided: false,
            held: 0,
            record: false,
            trace: vec![],
            shown: 0,
            human: [false; 4],
        }
    }

    fn code(&self, x: i32, y: i32) -> u8 {
        self.terrain[idx(x, y)] & 0x1F
    }
    fn is_edge(&self, x: i32, y: i32) -> bool {
        self.code(x, y) == 2
    }
    fn is_entrance(&self, x: i32, y: i32) -> bool {
        self.code(x, y) == 3
    }
    fn free(&self, x: i32, y: i32) -> bool {
        inside(x, y) && self.men_layer[idx(x, y)] == EMPTY && self.obj_layer[idx(x, y)].is_none()
    }
    fn walkable(&self, x: i32, y: i32) -> bool {
        self.free(x, y) && !self.is_edge(x, y)
    }
    fn first_entrance(&self) -> Option<(i32, i32)> {
        (0..W * H).map(|i| (i % W, i / W)).find(|&(x, y)| self.is_entrance(x, y))
    }
    fn living(&self, m: &Man) -> bool {
        !m.fallen && !m.left && m.typ < 12
    }

    // ---- deployment (§5.4) ----

    fn anchor(&self, code: u8, side: u8) -> Option<(i32, i32, i32)> {
        let cand = (0..W * H).map(|i| (i % W, i / W)).filter(|&(x, y)| self.code(x, y) == code && self.free(x, y));
        let score = |x: i32, y: i32| (y - 20) * (y - 20) + 4 * (x - 15) * (x - 15);
        // rules-40 §30: every type on side 1, field >= 2 goes to the cell nearest the first entrance
        // ((30, 46) if none); the unit score stays the far-from-centre maximum of all candidates.
        let (ex, ey) = self.first_entrance().unwrap_or((W, H));
        let mut best: Option<(i32, i32, i32)> = None;
        let mut close: Option<(i32, i32, i32)> = None;
        for (x, y) in cand {
            let s = score(x, y);
            if best.is_none_or(|b| s > b.2) {
                best = Some((x, y, s));
            }
            let e = (x - ex) * (x - ex) + (y - ey) * (y - ey);
            if close.is_none_or(|c| e < c.2) {
                close = Some((x, y, e));
            }
        }
        let (bx, by, s) = best?;
        let (x, y, _) = if side == 1 && self.field >= 2 { close? } else { (bx, by, 0) };
        Some((x, y, s))
    }

    #[allow(clippy::too_many_arguments)]
    fn add_man(&mut self, x: i32, y: i32, typ: u8, part: u8, side: u8, slot: u8, training: i32, unit: usize) -> usize {
        let hp = if typ >= 20 { 100 } else { HP_BASE[typ as usize] + training / 4 };
        let i = self.men.len();
        self.men.push(Man {
            x,
            y,
            hp,
            max_hp: hp,
            cond: training,
            typ,
            part,
            side,
            slot,
            unit,
            state: 0,
            frames: 0,
            frame_idx: 0,
            moves: 0,
            target: None,
            dest: None,
            fallen: false,
            captured: false,
            captor: 0,
            left: false,
            marker_hit: false,
            cannon: None,
            op: (x, y),
            manned: false,
            fired: false,
            shots: training / 20 + 1,
            facing: 0,
        });
        self.men_layer[idx(x, y)] = i as u8;
        i
    }

    fn add_obj(&mut self, typ: u8, x: i32, y: i32, part: u8, side: u8, frames: i32) -> usize {
        let i = self.objs.len();
        self.objs.push(Obj { typ, x, y, part, side, frames, frame_idx: 0, target: (x, y), facing: 0, alive: true });
        if typ != 17 {
            self.obj_layer[idx(x, y)] = Some(i);
        }
        i
    }

    /// `deploy(field, type, n, participant, side, training)`.
    pub fn deploy(&mut self, typ: u8, mut n: u32, part: u8, side: u8, slot: u8, training: i32) {
        while n > 0 && self.men.len() < 200 && self.units.len() < 100 {
            let code = match typ {
                20 => 4,
                21 => 5,
                _ => 8 + class(typ) + 6 * side,
            };
            let Some((ax, ay, score)) = self.anchor(code, side) else { return };
            let u = self.units.len();
            self.units.push(Unit { typ, part, side, tactic: default_tactic(typ), men: vec![], score });
            let d = (self.terrain[idx(ax, ay)] >> 5) as usize;
            let line = (self.terrain[idx(ax, ay)] & 0xE0) + 7;
            let step = if is_cannon(typ) { 2 } else { 1 };
            let dir = (d + 2) % 8;
            let (mut x, mut y) = (ax, ay);
            let mut placed = 0;
            loop {
                if is_cannon(typ) {
                    let (cx, cy) = (x + DX[dir], y + DY[dir]);
                    // rules-40 §31: the line stops; the rest goes on at a new anchor (§33).
                    if !self.free(cx, cy) {
                        break;
                    }
                    let m = self.add_man(x, y, typ, part, side, slot, training, u);
                    // every man and his cannon face the anchor's direction (rules-51 §3)
                    self.men[m].facing = d as u8;
                    let c = self.add_obj(16, cx, cy, part, side, 0);
                    self.objs[c].facing = d as u8;
                    self.men[m].cannon = Some(c);
                    self.units[u].men.push(m);
                } else {
                    let m = self.add_man(x, y, typ, part, side, slot, training, u);
                    self.men[m].facing = d as u8;
                    self.units[u].men.push(m);
                    // rules-40 §32: a goods marker's right cell takes 0xFD unconditionally.
                    if typ == 20 {
                        self.men_layer[idx(x + 1, y)] = MARK2;
                    }
                }
                placed += 1;
                n -= 1;
                if n == 0 || placed == 10 || typ >= 20 {
                    break;
                }
                let (nx, ny) = (x + step * DX[dir], y + step * DY[dir]);
                if !inside(nx, ny) || self.terrain[idx(nx, ny)] != line || !self.free(nx, ny) {
                    // rules-40 §33: men left over start a new unit at a new anchor.
                    break;
                }
                x = nx;
                y = ny;
            }
            if placed == 0 {
                self.units.pop();
                return;
            }
        }
    }

    /// Act order (rules-40 §34): ascending score, ties later-deployed first. Goods markers and
    /// wagons are not in the list.
    fn act_order(&self) -> Vec<usize> {
        let mut v: Vec<usize> = (0..self.units.len()).filter(|&u| self.units[u].typ < 12).collect();
        v.sort_by_key(|&u| (self.units[u].score, std::cmp::Reverse(u)));
        v
    }

    // ---- frame loop (§5.11) ----

    fn advance(&mut self, rng: &mut Rng) -> bool {
        #[derive(Clone, Copy)]
        enum E {
            M(usize),
            O(usize),
        }
        // rules-40 §39: by row, then pass (0 men moving up, 1 men level, 2 objects, 3 men moving
        // down), then x; a walking man stays in his origin cell's row. A cannon ball in flight
        // stays at its launch cell (pass 2 of the launch row) until it lands (rules-42 §7.2).
        let mut order: Vec<(i32, u8, i32, E)> = vec![];
        for (i, m) in self.men.iter().enumerate() {
            if !m.left && m.frames > 0 {
                let pass = match m.facing {
                    _ if m.state != 3 || m.frame_idx == 0 => 1,
                    0 | 1 | 7 => 0,
                    3..=5 => 3,
                    _ => 1,
                };
                order.push((m.y, pass, m.x, E::M(i)));
            }
        }
        for (i, o) in self.objs.iter().enumerate() {
            if o.alive && o.frames > 0 {
                order.push((o.y, 2, o.x, E::O(i)));
            }
        }
        order.sort_by_key(|e| (e.0, e.1, e.2));
        let active = !order.is_empty();
        let mut k = 0;
        while k < order.len() {
            let e = order[k].3;
            k += 1;
            match e {
                E::M(i) => {
                    let m = &mut self.men[i];
                    // rules-40 §39: walk-sound roll at walk frames 2 and 5, in ESC mode too
                    let walk = m.state == 3 && matches!(m.frame_idx, 2 | 5) && rng.n(100) < 60;
                    // rules-73 §3.1 P2 a: the state sounds by the frame index before the increment, only while it
                    // is below the animation length
                    let sound = match (m.state, m.frame_idx) {
                        _ if m.typ >= 12 || m.frame_idx >= ANIM[m.typ as usize][m.state as usize % 7] => None,
                        (3, _) if walk => Some(Fx::Walk),
                        (1, 3) => Some(Fx::Strike(m.typ)),
                        (2, 3) => Some(Fx::Parry(m.typ)),
                        (5, 5) => Some(Fx::Operate),
                        _ => None,
                    };
                    m.frame_idx += 1;
                    m.frames -= 1;
                    let (state, idx6, fall_end) = (m.state, m.frame_idx == 6, m.frames == 0 && m.state == 4);
                    if let Some(f) = sound {
                        self.fx(f);
                    }
                    // the end of a fall (death or capture), after the body is stamped into the background
                    if fall_end {
                        self.fx(Fx::FallEnd);
                    }
                    if state == 6 && idx6 {
                        self.fx(Fx::Bomb);
                        let m = &self.men[i];
                        // facing is not tracked; 18 vs 19 only picks the sprite, both behave the same
                        let (x, y, p, s) = (m.x, m.y, m.part, m.side);
                        let b = self.add_obj(19, x, y, p, s, 18);
                        // rules-42 §7.1: the bomb runs in pass 2 of this row in the same frame
                        let at = order.partition_point(|e| (e.0, e.1, e.2) <= (y, 2, x));
                        order.insert(at.max(k), (y, 2, x, E::O(b)));
                    }
                    let m = &mut self.men[i];
                    if m.frames == 0 && m.state == 3 {
                        if let Some((x, y)) = m.dest.take() {
                            let (ox, oy) = (m.x, m.y);
                            m.x = x;
                            m.y = y;
                            m.state = 0;
                            self.men_layer[idx(ox, oy)] = EMPTY;
                            self.men_layer[idx(x, y)] = i as u8;
                            if self.is_edge(x, y) {
                                self.men[i].left = true;
                                self.men_layer[idx(x, y)] = EMPTY;
                            }
                        }
                    } else if m.frames == 0 && m.typ == 12 {
                        // end of the wave: frame 5 held (rules-43 §1)
                        m.frame_idx = 5;
                    } else if m.frames == 0 && m.state == 2 {
                        m.state = 0;
                    } else if m.frames == 0 && m.state == 4 && m.captured && !m.fallen {
                        // rules-42 §7.3: at the fall's end the captive becomes type 12 of the
                        // captor's side, keeping his old unit index (so path mode 5 counts him as a
                        // same-side record of another unit). He stays in his unit's slot (rules-71 §4):
                        // his HP keeps the unit activated, with no moves. His participant stays (colour
                        // is presentation; the end counts skip type 12, fight.rs books him as a loss).
                        m.typ = 12;
                        m.side ^= 1;
                        m.state = 0;
                        // drawn as a banner: one 6-frame wave, facing 0 (rules-43 §1)
                        (m.facing, m.frame_idx, m.frames) = (0, 0, 6);
                    }
                }
                E::O(i) => {
                    let o = &mut self.objs[i];
                    if o.typ != 18 && o.typ != 19 {
                        o.frame_idx += 1;
                    }
                    o.frames -= 1;
                    if o.frames == 0 {
                        match o.typ {
                            17..=19 => self.explode(i, rng),
                            13..=15 => {
                                self.objs[i].alive = false;
                                let c = idx(self.objs[i].x, self.objs[i].y);
                                if self.obj_layer[c] == Some(i) {
                                    self.obj_layer[c] = None;
                                }
                            }
                            _ => {}
                        }
                    }
                }
            }
        }
        active
    }

    fn strength(&self, s: u8) -> u32 {
        let (mut a, mut b) = (0i64, 0i64);
        for m in self.men.iter().filter(|m| self.living(m)) {
            if m.side == s { a += m.hp as i64 } else { b += m.hp as i64 }
        }
        if a > 3 * b {
            0
        } else if a > 2 * b {
            1
        } else if 2 * a < b {
            3
        } else if 3 * a < b {
            4
        } else {
            2
        }
    }

    pub(crate) fn leader_alive(&self, side: u8) -> bool {
        self.men.iter().any(|m| m.side == side && matches!(m.typ, 4 | 9) && self.living(m))
    }

    /// Whether the tactic menu of participant `part` is open to a human (§5.8: his leader lives).
    pub fn controls(&self, part: u8) -> bool {
        self.human.get(part as usize).copied().unwrap_or(false) && self.leader_alive(part & 1)
    }

    /// Tactic ids allowed for a unit of type `typ` on `side` on this field (§5.8 masks).
    pub fn allowed(&self, typ: u8, side: u8) -> u16 {
        let need = (1u16 << (side + 6)) | (1 << class(typ)) | (1 << (self.field + 8));
        (0..11).filter(|&t| TACTIC_MASK[t] & need == need).fold(0, |a, t| a | 1 << t)
    }

    /// The groups of participant `part`, one per troop type present, in type order.
    pub fn groups(&self, part: u8) -> Vec<Group> {
        let mut typs: Vec<u8> = self.units.iter().filter(|u| u.part == part).map(|u| u.typ).collect();
        typs.sort_unstable();
        typs.dedup();
        typs.into_iter()
            .filter_map(|typ| {
                let us: Vec<&Unit> = self.units.iter().filter(|u| u.part == part && u.typ == typ).collect();
                let men: Vec<&Man> = us.iter().flat_map(|u| u.men.iter().map(|&i| &self.men[i])).filter(|m| self.living(m)).collect();
                if men.is_empty() {
                    return None;
                }
                let (hp, max): (i32, i32) = men.iter().fold((0, 0), |a, m| (a.0 + m.hp, a.1 + m.max_hp));
                Some(Group { typ, men: men.len().min(255) as u8, strength: (hp * 100 / max.max(1)).clamp(0, 100) as u8, tactic: us[0].tactic, allowed: self.allowed(typ, us[0].side) })
            })
            .collect()
    }

    /// Sets the tactic of every unit of type `typ` of participant `part` if the masks allow it.
    pub fn set_tactic(&mut self, part: u8, typ: u8, t: u8) {
        if t > 10 {
            return;
        }
        for u in 0..self.units.len() {
            let un = &self.units[u];
            if un.part == part && un.typ == typ && self.allowed(typ, un.side) & (1 << t) != 0 {
                self.units[u].tactic = t;
            }
        }
    }

    /// Trace frames recorded since the last call.
    pub fn take_new_frames(&mut self) -> Vec<Snap> {
        let v = self.trace[self.shown.min(self.trace.len())..].to_vec();
        self.shown = self.trace.len();
        v
    }

    /// §5.7 computer tactic choice.
    fn choose_tactic(&mut self, u: usize, rng: &mut Rng) {
        let unit = self.units[u].clone();
        let men: Vec<&Man> = unit.men.iter().map(|&i| &self.men[i]).filter(|m| self.living(m)).collect();
        let n = men.len() as i32;
        let hsum: i32 = men.iter().map(|m| m.hp).sum();
        let cannon = class(unit.typ) == 2;
        let mut shots: i32 = men.iter().map(|m| m.shots).sum();
        if cannon && rng.n(100) < 50 && men.iter().any(|m| (0..8).any(|d| self.enemy_at(m.x + DX[d], m.y + DY[d], m.side))) {
            shots = 0;
        }
        let p = if self.field <= 1 || cannon {
            -100
        } else {
            match self.first_entrance() {
                Some((ex, ey)) => self
                    .men
                    .iter()
                    .filter(|m| self.living(m) && !is_cannon(m.typ) && (ex - 5..ex + 5).contains(&m.x) && (ey - 5..ey + 5).contains(&m.y))
                    .map(|m| if m.side == 0 { 1 } else { -1 })
                    .sum(),
                None => -100,
            }
        };
        let t = &mut self.units[u].tactic;
        if hsum <= 10 * n || (cannon && shots == 0) {
            *t = 10;
        } else if hsum <= 20 * n && rng.n(100) < 50 {
            *t = 9;
        } else if unit.side == 1 && p >= -2 {
            *t = 6;
        } else if unit.side == 0 && p >= 0 {
            *t = 5;
        } else if rng.n(100) < 50 {
            let r = self.strength(unit.side) as usize;
            let (a, b0, c0) = WEIGHTS[unit.side as usize][r];
            let b = if self.field <= 2 { b0 } else { 0 };
            let c = if self.field >= 2 { c0 } else { 0 };
            let x = rng.n(a + b + c + 1);
            let t = &mut self.units[u].tactic;
            if x <= a {
                *t = if cannon {
                    1
                } else if rng.n(100) < 10 {
                    7
                } else {
                    0
                };
            } else if x <= a + b {
                if !cannon {
                    *t = if unit.side == 0 { 3 } else { 4 };
                }
            } else if cannon {
                if unit.side == 0 {
                    *t = 2;
                }
            } else {
                *t = if unit.side == 0 { 5 } else { 6 };
            }
        }
    }

    fn enemy_at(&self, x: i32, y: i32, side: u8) -> bool {
        inside(x, y) && {
            let v = self.men_layer[idx(x, y)] as usize;
            v < self.men.len() && self.men[v].side != side && self.living(&self.men[v])
        }
    }

    fn activate(&mut self, u: usize, rng: &mut Rng) {
        // the "men left" test sums the slots' HP (rules-71 §4): a converted prisoner keeps his, so a unit of
        // prisoners is still activated (its tactic is still chosen) and does nothing
        if !self.units[u].men.iter().any(|&m| self.living(&self.men[m]) || (self.men[m].captured && !self.men[m].fallen && !self.men[m].left)) {
            return;
        }
        // §5.7: a unit is computer-controlled unless its participant is a human whose leader lives
        if !self.controls(self.units[u].part) {
            self.choose_tactic(u, rng);
        }
        for &m in &self.units[u].men.clone() {
            let mm = &mut self.men[m];
            // MOVES ends after type 11; the bytes after it are 0, so a prisoner (type 12) never moves (rules-71 §4)
            mm.moves = MOVES.get(mm.typ as usize).copied().unwrap_or(0);
            mm.frames = 0;
            mm.target = None;
        }
        if matches!(self.units[u].tactic, 1 | 2) {
            self.build_influence(u);
        }
        // ponytail: iteration cap guards against a non-terminating frame loop; the original has none.
        for _ in 0..100_000 {
            for &m in &self.units[u].men.clone() {
                let me = &self.men[m];
                if me.frames == 0 && me.moves > 0 && self.living(me) {
                    self.step(m, rng);
                }
            }
            let more = self.advance(rng);
            self.snap();
            if !more {
                break;
            }
        }
    }

    fn fx(&mut self, f: Fx) {
        if self.record {
            self.pending_fx.push(f);
        }
    }

    /// One trace frame of the field as it stands (no draws); the defender-only picture under the intro captions
    /// (rules-50 §1.2).
    pub fn snap(&mut self) {
        if !self.record || self.trace.len() >= TRACE_CAP {
            return;
        }
        let men = self
            .men
            .iter()
            .filter(|m| !m.left)
            .map(|m| {
                let (tx, ty) = m.dest.unwrap_or((m.x, m.y));
                let total = m.frame_idx + m.frames;
                SnapMan {
                    x: m.x as i8,
                    y: m.y as i8,
                    tx: tx as i8,
                    ty: ty as i8,
                    typ: m.typ,
                    side: m.side,
                    part: if m.captured && m.typ == 12 { m.captor } else { m.part },
                    state: m.state,
                    facing: m.facing,
                    frame: m.frame_idx.clamp(0, 255) as u8,
                    progress: if m.dest.is_some() && total > 0 { (m.frame_idx * 255 / total) as u8 } else { 0 },
                    fallen: m.fallen,
                }
            })
            .collect();
        let objs = self
            .objs
            .iter()
            .filter(|o| o.alive)
            .map(|o| {
                let total = o.frame_idx + o.frames;
                SnapObj {
                    typ: o.typ,
                    x: o.x as i8,
                    y: o.y as i8,
                    tx: o.target.0 as i8,
                    ty: o.target.1 as i8,
                    facing: o.facing,
                    frame: o.frame_idx.clamp(0, 255) as u8,
                    progress: if total > 0 { (o.frame_idx * 255 / total) as u8 } else { 255 },
                    side: o.side,
                    part: o.part,
                }
            })
            .collect();
        let fx = std::mem::take(&mut self.pending_fx);
        self.trace.push(Snap { men, objs, fx });
    }

    /// (entrance squares held by attackers, living fighters per side)
    fn census(&self) -> (i32, [i32; 2]) {
        let mut alive = [0; 2];
        let mut held = 0;
        for m in self.men.iter().filter(|m| self.living(m)) {
            alive[m.side as usize & 1] += 1;
            if m.side == 0 && self.is_entrance(m.x, m.y) {
                held += 1;
            }
        }
        (held, alive)
    }

    /// The round loop. Returns when the battle ends.
    pub fn fight(&mut self, rng: &mut Rng) {
        self.music(rng);
        self.fight_with(rng, &mut |_, _, _| {});
    }

    /// `music(0x1B)` after the defender deployment draws its group's `rand(3)`, in ESC mode too (rules-39 §5,
    /// rules-50 §1.3 step 7).
    pub fn music(&mut self, rng: &mut Rng) {
        self.song = [0x10, 6, 3][rng.n(3) as usize];
    }

    /// `fight` (after [`Battle::music`]) with a hook called at the start of every round (round 0 = before the first), where
    /// the human sides set their tactics (§5.8, formats §11.5).
    /// `hook(b, round, start)`: at each round start (`start`), and after every unit's activation, where the original
    /// polls the tactics hotkeys and opens a queued menu (rules-44 §2).
    pub fn fight_with(&mut self, rng: &mut Rng, hook: &mut dyn FnMut(&mut Battle, u8, bool)) {
        self.idle = 10;
        self.snap();
        let mut round = 0u8;
        loop {
            hook(self, round, true);
            let r = round;
            round = round.saturating_add(1);
            for u in self.act_order() {
                // music(0x1C) before every unit's ambience step: rand(4), drawn in ESC mode too (rules-39 §5)
                rng.n(4);
                if self.ambience < 7 {
                    self.ambience += 1;
                } else if rng.n(100) < 20 {
                    self.ambience = 0;
                    self.fx(Fx::Ambience);
                }
                self.activate(u, rng);
                hook(self, r, false);
                let (held, alive) = self.census();
                self.held = held;
                if held >= 3 || alive[0] == 0 || alive[1] == 0 {
                    return;
                }
            }
            self.idle -= 1;
            if self.idle <= 0 {
                self.undecided = true;
                return;
            }
        }
    }

    /// living men per side (rules-59 §0: men0, men1)
    pub fn alive(&self) -> [i32; 2] {
        self.census().1
    }

    pub fn defender_alive(&self) -> bool {
        self.census().1[1] > 0
    }

    pub fn total_hp(&self, side: u8) -> i64 {
        self.men.iter().filter(|m| self.living(m) && m.side == side).map(|m| m.hp as i64).sum()
    }

    pub fn strength_of(&self, side: u8) -> u32 {
        self.strength(side)
    }
}

mod actions;

#[cfg(test)]
pub mod tests;

#[cfg(test)]
mod real {
    use super::*;
    /// `$MAD_DATA`: a fight on each of the five real fields deploys both sides and costs men.
    #[test]
    fn rules07_s5_real_fields() {
        let Some(d) = std::env::var("MAD_DATA").ok().and_then(|p| std::fs::read(std::path::Path::new(&p).join("SZENARIO.DAT")).ok()) else { return };
        for f in 0..5 {
            let mut b = Battle::new(f, &d[f * 1380..(f + 1) * 1380]);
            if f <= 2 {
                b.deploy(20, 5, 1, 1, 0xFF, 0);
                b.deploy(10, 3, 1, 1, 0xFF, 50);
                b.deploy(21, 3, 1, 1, 0xFF, 0);
            } else {
                for k in 0..4 { b.deploy(k, 6, 1, 1, k, 50); }
                b.deploy(4, 1, 1, 1, 4, 87);
            }
            for k in 5..9 { b.deploy(k, 6, 0, 0, k - 5, 50); }
            b.deploy(9, 1, 0, 0, 4, 0);
            let n0: Vec<usize> = (0..2).map(|s| b.men.iter().filter(|m| m.side == s && m.typ < 12).count()).collect();
            let mut rng = Rng::new(5);
            b.fight(&mut rng);
            let n1: Vec<usize> = (0..2).map(|s| b.men.iter().filter(|m| m.side == s && b.living(m)).count()).collect();
            assert!(n0[0] > 0 && n0[1] > 0, "field {f} deploys both sides");
            if f >= 2 {
                // RE: every attacker anchor reaches the entrances without breaching (codes 3..5,
                // 7..19 walkable; 1, 2, 6 not)
                let clean = Battle::new(f, &d[f * 1380..(f + 1) * 1380]);
                let mut goals = vec![false; (W * H) as usize];
                for i in 0..(W * H) as usize {
                    goals[i] = clean.is_entrance(i as i32 % W, i as i32 / W);
                }
                let dist = clean.bfs(&goals, &|x, y| clean.walkable(x, y));
                for i in 0..(W * H) as usize {
                    if (8..14).contains(&(clean.terrain[i] & 0x1F)) {
                        assert!(dist[i] != EMPTY, "field {f}: attacker anchor {i} cut off");
                    }
                }
            }
            assert!(n1[0] + n1[1] < n0[0] + n0[1], "field {f}: someone falls");
        }
    }
}
