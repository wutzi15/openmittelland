//! Path search (rules-07 §5.8, §5.11), the men's actions and explosions (§5.13).

use super::*;

impl Battle {
    // ---- path search (§5.8, §5.11) ----

    pub(super) fn bfs(&self, goals: &[bool], pass: &dyn Fn(i32, i32) -> bool) -> Vec<u8> {
        let mut dist = vec![EMPTY; (W * H) as usize];
        let mut q = std::collections::VecDeque::new();
        for i in 0..(W * H) as usize {
            if goals[i] {
                dist[i] = 0;
                q.push_back(i);
            }
        }
        while let Some(i) = q.pop_front() {
            let (x, y) = (i as i32 % W, i as i32 / W);
            for &d in &NB {
                let (nx, ny) = (x + DX[d], y + DY[d]);
                if inside(nx, ny) && dist[idx(nx, ny)] == EMPTY && pass(nx, ny) && dist[i] < 0xFD {
                    dist[idx(nx, ny)] = dist[i] + 1;
                    q.push_back(idx(nx, ny));
                }
            }
        }
        dist
    }

    fn enemy_goals(&self, m: usize) -> Vec<bool> {
        let mut g = vec![false; (W * H) as usize];
        for o in &self.men {
            if self.living(o) && o.side != self.men[m].side {
                g[idx(o.x, o.y)] = true;
            }
        }
        g
    }

    /// `path(mode, man)` → (r, first-step direction, content of that neighbour cell).
    pub(super) fn path(&self, mode: u8, m: usize) -> (u8, usize, u8) {
        let me = &self.men[m];
        let n = (W * H) as usize;
        let walk = |x: i32, y: i32| self.walkable(x, y);
        let (goals, dist) = match mode {
            1 | 2 => {
                let mut g = vec![false; n];
                for i in 0..n {
                    let (x, y) = (i as i32 % W, i as i32 / W);
                    let flag = if mode == 1 { self.is_edge(x, y) } else { self.is_entrance(x, y) };
                    if flag && (self.free(x, y) || (x, y) == (me.x, me.y)) {
                        g[i] = true;
                    }
                }
                let d = self.bfs(&g, &walk);
                (g, d)
            }
            4 => {
                let ed = self.bfs(&self.enemy_goals(m), &walk);
                let g: Vec<bool> = (0..n).map(|i| ed[i] == 4 && (walk(i as i32 % W, i as i32 / W) || i == idx(me.x, me.y))).collect();
                let d = self.bfs(&g, &|x, y| walk(x, y) && ed[idx(x, y)] < 4);
                (g, d)
            }
            6 => {
                let mut g = vec![false; n];
                g[idx(me.op.0, me.op.1)] = true;
                let d = self.bfs(&g, &walk);
                (g, d)
            }
            8 | 9 => {
                let mut g = vec![false; n];
                for o in &self.men {
                    if o.typ == 20 && !o.fallen {
                        let banner = self.banner_at(o.x + 1, o.y).map(|b| self.objs[b].side);
                        let goal = if mode == 8 { banner != Some(me.side) } else { banner.is_some_and(|s| s != me.side) };
                        if goal {
                            g[idx(o.x, o.y)] = true;
                        }
                    }
                }
                let d = self.bfs(&g, &walk);
                (g, d)
            }
            // rules-40 §35: mode 5 also blocks goal neighbours next to a same-side record of another unit
            5 => {
                let g = self.enemy_goals(m);
                let own = |x: i32, y: i32| {
                    inside(x, y) && {
                        let v = self.men_layer[idx(x, y)] as usize;
                        let man = v < self.men.len() && {
                            let o = &self.men[v];
                            o.side == me.side && o.unit != me.unit && !o.fallen && !o.left
                        };
                        man || self.obj_layer[idx(x, y)].is_some_and(|o| matches!(self.objs[o].typ, 12 | 16) && self.objs[o].side == me.side)
                    }
                };
                let mut blocked = vec![false; n];
                for i in (0..n).filter(|&i| g[i]) {
                    let (gx, gy) = (i as i32 % W, i as i32 / W);
                    for d in 0..8 {
                        let (ax, ay) = (gx + DX[d], gy + DY[d]);
                        if walk(ax, ay) && (0..8).any(|e| own(ax + DX[e], ay + DY[e])) {
                            blocked[idx(ax, ay)] = true;
                        }
                    }
                }
                let d = self.bfs(&g, &|x, y| walk(x, y) && !blocked[idx(x, y)]);
                (g, d)
            }
            _ => {
                let g = self.enemy_goals(m);
                let d = self.bfs(&g, &walk);
                (g, d)
            }
        };
        if goals[idx(me.x, me.y)] {
            return (0, 0, EMPTY);
        }
        let mut best = EMPTY;
        for &d in &NB {
            let (nx, ny) = (me.x + DX[d], me.y + DY[d]);
            if inside(nx, ny) && dist[idx(nx, ny)] < best {
                best = dist[idx(nx, ny)];
            }
        }
        if best == EMPTY {
            return (EMPTY, 0, EMPTY);
        }
        let r = best + 1;
        let d = *NB.iter().find(|&&d| {
            let (nx, ny) = (me.x + DX[d], me.y + DY[d]);
            inside(nx, ny) && dist[idx(nx, ny)] == best
        })
        .unwrap();
        (r, d, self.men_layer[idx(me.x + DX[d], me.y + DY[d])])
    }

    fn banner_at(&self, x: i32, y: i32) -> Option<usize> {
        if !inside(x, y) {
            return None;
        }
        self.obj_layer[idx(x, y)].filter(|&o| self.objs[o].typ == 12)
    }

    // ---- actions ----

    fn go_idle(&mut self, m: usize) {
        let me = &mut self.men[m];
        me.state = 0;
        me.moves = 0;
        me.frames = 1;
        me.frame_idx = 0;
    }

    /// Turns man `m` toward (x, y) for the picture.
    fn face(&mut self, m: usize, x: i32, y: i32) {
        let (dx, dy) = ((x - self.men[m].x).signum(), (y - self.men[m].y).signum());
        if let Some(d) = (0..8).find(|&d| DX[d] == dx && DY[d] == dy) {
            self.men[m].facing = d as u8;
        }
    }

    fn walk(&mut self, m: usize, d: usize, extra: i32) {
        let (x, y) = (self.men[m].x + DX[d], self.men[m].y + DY[d]);
        let ok = self.free(x, y) && (!self.is_edge(x, y) || self.units[self.men[m].unit].tactic == 10);
        if !ok {
            // rules-40 §36: dead in the original (path just checked the cell); kept as a safety net.
            self.go_idle(m);
            return;
        }
        self.men_layer[idx(x, y)] = BLOCK;
        let me = &mut self.men[m];
        me.dest = Some((x, y));
        me.facing = d as u8;
        me.state = 3;
        me.frames = ANIM[me.typ as usize][3] + extra;
        me.frame_idx = 0;
        me.moves -= 1;
    }

    fn strike(&mut self, m: usize, t: usize) {
        self.face(m, self.men[t].x, self.men[t].y);
        let ty = self.men[m].typ as usize;
        let me = &mut self.men[m];
        me.state = 1;
        me.frames = ANIM[ty][1].max(1);
        me.frame_idx = 0;
        me.target = Some(t);
        // a captive's fall is not interrupted (rules-42 §7.3 converts him when it ends)
        if !is_cannon(self.men[t].typ) && self.men[t].typ < 12 && !self.men[t].captured {
            let tt = self.men[t].typ as usize;
            let tm = &mut self.men[t];
            tm.state = 2;
            tm.frames = ANIM[tt][2];
            tm.frame_idx = 0;
        }
    }

    fn fall(&mut self, t: usize) {
        let ty = self.men[t].typ as usize;
        let tm = &mut self.men[t];
        tm.hp = 0;
        tm.fallen = true;
        tm.state = 4;
        tm.frames = if ty < 12 { ANIM[ty][4] } else { 0 };
        tm.frame_idx = 0;
        tm.target = None;
    }

    fn set_idle_passive(&mut self, t: usize) {
        let tm = &mut self.men[t];
        tm.state = 0;
        tm.frames = 0;
    }

    fn adjacent_enemy(&self, content: u8) -> Option<usize> {
        let c = content as usize;
        (c < self.men.len()).then_some(c)
    }

    fn musket(&mut self, m: usize, d: usize) -> bool {
        let a0 = (4 * d as i32 + 4) % 32;
        let me = self.men[m].clone();
        for k in 0..32i32 {
            let a = ((a0 + 32 + (1 - 2 * (k % 2)) * ((k + 1) / 2)) % 32) as usize;
            let (mut x, mut y) = (me.x, me.y);
            for j in 0..4 {
                x += RAY[a].0[j];
                y += RAY[a].1[j];
                if !(1..W - 1).contains(&x) || !(1..H - 1).contains(&y) {
                    break;
                }
                let v = self.men_layer[idx(x, y)];
                if v == EMPTY {
                    continue;
                }
                let t = v as usize;
                if t < self.men.len() && self.men[t].side != me.side && self.living(&self.men[t]) {
                    self.strike(m, t);
                    return true;
                }
                break;
            }
        }
        false
    }

    fn plant_banner(&mut self, m: usize, marker: usize) {
        let (bx, by) = (self.men[marker].x + 1, self.men[marker].y);
        let (part, side) = (self.men[m].part, self.men[m].side);
        match self.banner_at(bx, by) {
            None if inside(bx, by) => {
                let b = self.add_obj(12, bx, by, part, side, 6);
                self.objs[b].part = part;
            }
            Some(b) => {
                self.banners[self.objs[b].part as usize] -= 1;
                self.objs[b].part = part;
                self.objs[b].side = side;
                self.objs[b].frames = 6;
            }
            None => return,
        }
        self.banners[part as usize] += 1;
        self.go_idle(m);
    }

    /// Melee/musket resolution when a strike's animation has ended (§5.9 step 1).
    fn resolve_strike(&mut self, m: usize, t: usize, rng: &mut Rng) {
        self.men[m].target = None;
        self.go_idle(m);
        if self.men[t].fallen || self.men[t].typ >= 12 || self.men[t].left || self.men[t].captured {
            return;
        }
        let cm = self.men[m].cond;
        if self.units[self.men[m].unit].tactic == 7 {
            if (rng.n((5 * self.men[t].cond + 1) as u32) as i32) < cm {
                // rules-42 §7.3: fall with HP untouched; still an enemy goal until the fall ends
                let ty = self.men[t].typ as usize;
                let captor = self.men[m].part;
                let tm = &mut self.men[t];
                tm.state = 4;
                tm.frames = ANIM[ty][4];
                tm.frame_idx = 0;
                tm.target = None;
                tm.captured = true;
                tm.captor = captor;
                self.prisoners[self.men[m].part as usize] += 1;
            } else {
                self.set_idle_passive(t);
            }
            return;
        }
        let hit = (rng.n(100) as i32) < cm;
        let dmg = hit as i32 * rng.n((self.men[m].hp + 1) as u32) as i32;
        if dmg > 0 {
            self.idle = 10;
            self.fx(Fx::Hit);
        }
        if dmg < self.men[t].hp {
            self.men[t].hp -= dmg;
            self.set_idle_passive(t);
        } else {
            self.fall(t);
        }
    }

    /// §5.9 / §5.12 step logic of one man whose animation has run out.
    pub(super) fn step(&mut self, m: usize, rng: &mut Rng) {
        let me = self.men[m].clone();
        if let Some(t) = me.target {
            if t != m {
                self.resolve_strike(m, t, rng);
                return;
            }
            let (r, d, _) = self.path(4, m);
            if r == EMPTY || r == 0 {
                self.go_idle(m);
            } else {
                self.walk(m, d, 0);
            }
            if self.men[m].moves <= 0 {
                self.men[m].target = None;
            }
            return;
        }
        let tactic = self.units[me.unit].tactic;
        match tactic {
            1 | 2 => self.cannon_step(m, rng),
            0 | 7 => {
                let (r, d, c) = self.path(if me.typ == 8 { 5 } else { 0 }, m);
                if matches!(me.typ, 1 | 6) && tactic == 0 && (1..=3).contains(&r) {
                    if !self.musket(m, d) {
                        self.go_idle(m);
                    }
                } else if r == EMPTY || r == 0 {
                    self.go_idle(m);
                } else if r >= 2 {
                    self.walk(m, d, 0);
                } else if me.typ == 8 && tactic == 0 && me.moves >= 3 {
                    let mm = &mut self.men[m];
                    mm.state = 6;
                    mm.frames = ANIM[8][6];
                    mm.frame_idx = 0;
                    mm.target = Some(m);
                } else if let Some(t) = self.adjacent_enemy(c) {
                    self.strike(m, t);
                } else {
                    self.go_idle(m);
                }
            }
            8 => {
                let (r, _, c) = self.path(0, m);
                match self.adjacent_enemy(c).filter(|_| r == 1 && !is_cannon(me.typ)) {
                    Some(t) => self.strike(m, t),
                    None => self.go_idle(m),
                }
            }
            9 | 10 => {
                let (r, d, _) = self.path(if tactic == 9 { 4 } else { 1 }, m);
                if r == EMPTY || r == 0 {
                    self.go_idle(m);
                } else {
                    self.walk(m, d, (tactic == 10 && r == 1) as i32);
                }
            }
            3..=6 => {
                let mode = match tactic {
                    3 => 8,
                    4 => 9,
                    _ => 2,
                };
                let (r, d, c) = self.path(mode, m);
                if r == 1 && mode != 2 {
                    match self.adjacent_enemy(c) {
                        Some(mk) if self.men[mk].typ == 20 => self.plant_banner(m, mk),
                        // the goal neighbour is the marker's right half (0xFD)
                        _ => {
                            let (mx, my) = (self.men[m].x + DX[d] - 1, self.men[m].y + DY[d]);
                            match inside(mx, my).then(|| self.men_layer[idx(mx, my)] as usize).filter(|&k| k < self.men.len() && self.men[k].typ == 20) {
                                Some(mk) => self.plant_banner(m, mk),
                                None => self.go_idle(m),
                            }
                        }
                    }
                } else if r != EMPTY && r != 0 {
                    self.walk(m, d, 0);
                } else {
                    let (r2, _, c2) = self.path(0, m);
                    match self.adjacent_enemy(c2).filter(|_| r2 == 1 && !is_cannon(me.typ)) {
                        Some(t) => self.strike(m, t),
                        None => self.go_idle(m),
                    }
                }
            }
            _ => self.go_idle(m),
        }
    }

    fn cannon_step(&mut self, m: usize, rng: &mut Rng) {
        let me = self.men[m].clone();
        let Some(c) = me.cannon.filter(|_| is_cannon(me.typ)) else {
            self.go_idle(m);
            return;
        };
        if me.fired {
            self.go_idle(m);
            let mm = &mut self.men[m];
            mm.manned = false;
            mm.fired = false;
            return;
        }
        let (r, d, _) = self.path(6, m);
        if !me.manned {
            // the condition roll is only drawn when the cannon can still be reached and has shots
            if r == EMPTY || me.shots == 0 || rng.n(100) as i32 >= me.cond {
                self.go_idle(m);
            } else if r > 0 {
                self.walk(m, d, 0);
            } else {
                let mm = &mut self.men[m];
                mm.state = 5;
                mm.frames = 14;
                mm.frame_idx = 0;
                mm.manned = true;
            }
            return;
        }
        if r == EMPTY {
            self.go_idle(m);
            return;
        }
        if r > 0 {
            self.walk(m, d, 0);
            return;
        }
        let (cx, cy, f) = (self.objs[c].x, self.objs[c].y, self.objs[c].facing as usize);
        let (mut best, mut bk) = (-10000, 0);
        for k in 5..=24 {
            let (x, y) = (cx + k * DX[f], cy + 2 * k * DY[f]);
            if inside(x, y) && self.influence[idx(x, y)] > best {
                best = self.influence[idx(x, y)];
                bk = k;
            }
        }
        self.go_idle(m);
        if best > 0 {
            self.men[m].fired = true;
            self.men[m].shots -= 1;
            let (mut tx, mut ty) = (cx + bk * DX[f], cy + 2 * bk * DY[f]);
            if bk < 10 {
                tx += rng.n(3) as i32 - 1;
                ty += rng.n(3) as i32 - 1;
            } else {
                tx += rng.n(5) as i32 - 2;
                ty += rng.n(5) as i32 - 2;
            }
            tx = tx.clamp(1, 28);
            ty = ty.clamp(1, 44);
            let fl = ((24 * (cx - tx).abs()).max(12 * (cy - ty).abs()) / 10).max(1);
            let b = self.add_obj(17, cx, cy, me.part, me.side, fl);
            self.objs[b].target = (tx, ty);
            self.fx(Fx::Fire);
        }
    }

    pub(super) fn build_influence(&mut self, u: usize) {
        let (side, tactic) = (self.units[u].side, self.units[u].tactic);
        self.influence.iter_mut().for_each(|v| *v = 0);
        // rules-40 §37: living fighters (type < 12).
        let men: Vec<(i32, i32, i32)> =
            self.men.iter().filter(|m| self.living(m)).map(|m| (m.x, m.y, if m.side != side { m.hp } else { -m.hp })).collect();
        for (mx, my, s) in men {
            for y in my - 2..=my + 2 {
                for x in mx - 2..=mx + 2 {
                    if inside(x, y) {
                        self.influence[idx(x, y)] += s;
                    }
                }
            }
        }
        if tactic == 2 {
            for i in 0..(W * H) as usize {
                if self.men_layer[i] == WALL {
                    let (wx, wy) = (i as i32 % W, i as i32 / W);
                    for y in wy - 2..=wy + 2 {
                        for x in wx - 2..=wx + 2 {
                            if inside(x, y) {
                                self.influence[idx(x, y)] += 100;
                            }
                        }
                    }
                }
            }
        }
    }

    // ---- explosions (§5.13) ----

    pub(super) fn explode(&mut self, o: usize, rng: &mut Rng) {
        if self.objs[o].typ == 17 {
            let (tx, ty) = self.objs[o].target;
            self.objs[o].x = tx;
            self.objs[o].y = ty;
            let v = self.men_layer[idx(tx, ty)];
            self.objs[o].typ = if (0xFB..=0xFE).contains(&v) { 14 + rng.n(2) as u8 } else { 13 };
            // rules-42 §7.2: the explosion enters the object layer at the target cell
            self.obj_layer[idx(tx, ty)].get_or_insert(o);
        } else {
            self.objs[o].typ = 13;
        }
        // the shared roll of the second report (rules-73 §3.1)
        let again = rng.n(100) < 90;
        self.fx(Fx::Explosion { again });
        // rules-40 §38: table value 8 + 1.
        self.objs[o].frames = 9;
        self.objs[o].frame_idx = 0;
        let (x0, y0, side) = (self.objs[o].x, self.objs[o].y, self.objs[o].side);
        for k in 0..9 {
            let (mut x, y) = (x0 + DX[k], y0 + DY[k]);
            if !(1..W - 1).contains(&x) || !(1..H - 1).contains(&y) {
                continue;
            }
            if self.men_layer[idx(x, y)] == MARK2 {
                x -= 1;
            }
            let v = self.men_layer[idx(x, y)];
            if v == WALL {
                self.men_layer[idx(x, y)] = BLOCK;
                self.bombard += 1;
                continue;
            }
            let t = v as usize;
            if t >= self.men.len() {
                continue;
            }
            let tm = self.men[t].clone();
            if tm.typ == 20 || tm.typ == 21 {
                if tm.hp > 50 {
                    self.men[t].hp = 50;
                    if !self.men[t].marker_hit {
                        self.men[t].marker_hit = true;
                        if tm.typ == 20 { self.markers_lost += 1 } else { self.wagons_lost += 1 }
                    }
                }
                continue;
            }
            if tm.typ >= 12 || tm.fallen || tm.left {
                continue;
            }
            // rules-40 §38: the centre takes 100 on both sides; halving and dodge only off-centre
            let mut dmg = 100;
            if k != 8 {
                dmg = if k % 2 == 0 { rng.n(80) as i32 } else { rng.n(60) as i32 };
                if (rng.n(100) as i32) < self.men[t].cond {
                    dmg = 0;
                }
                if self.men[t].side == side {
                    dmg >>= 1;
                }
            }
            if dmg > 0 {
                self.idle = 10;
            }
            if self.men[t].hp <= dmg {
                self.fall(t);
            } else {
                self.men[t].hp -= dmg;
            }
        }
        // rules-40 §38: crater decal loop, drawn in ESC mode too; only its rand calls matter here
        let (px, py) = (24 * x0 - 28, 12 * y0 - 34);
        for dx in (-36).max(-px)..36.min(640 - px) {
            for dy in (-18).max(-py)..18.min(479 - py) {
                if rng.n(5) < 2 && rng.n(300) as i32 > dx * dx / 2 + dy * dy {
                    rng.n(2);
                }
            }
        }
    }
}
