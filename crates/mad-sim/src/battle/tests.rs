use super::*;

/// A plain test field: border code 2, open ground, two anchor lines facing each other.
pub fn field() -> Vec<u8> {
    let mut c = vec![0u8; (W * H) as usize];
    for y in 0..H {
        for x in 0..W {
            if x < 1 || y < 1 || x >= W - 1 || y >= H - 1 {
                c[idx(x, y)] = 2;
            }
        }
    }
    // attacker class 0 anchor (code 8) at (5, 5), line to the right (d = 0 → dir 2)
    c[idx(5, 5)] = 8;
    for x in 6..12 {
        c[idx(x, 5)] = 7;
    }
    // defender class 0 anchor (code 14) at (5, 12)
    c[idx(5, 12)] = 14;
    for x in 6..12 {
        c[idx(x, 12)] = 7;
    }
    c
}

/// rules-07 §5.4 deployment along a code-7 line; §5.6 a fight ends with one side gone or
/// undecided, deterministically for a seed.
#[test]
fn rules07_s5_melee() {
    let run = |seed| {
        let mut b = Battle::new(0, &field());
        b.deploy(0, 5, 0, 0, 0, 80);
        b.deploy(5, 5, 1, 1, 0, 30);
        assert_eq!(b.men.len(), 10);
        assert_eq!((b.men[4].x, b.men[4].y), (9, 5));
        let mut rng = Rng::new(seed);
        b.fight(&mut rng);
        let (_, alive) = b.census();
        (alive, b.undecided, rng.s)
    };
    let r = run(3);
    assert_eq!(r, run(3));
    assert!(r.0[0] == 0 || r.0[1] == 0 || r.1);
    assert!(r.0[0] + r.0[1] < 10, "someone fell");
}

/// §5.8 availability masks: cannons shoot (1), others attack (0); storming only on fields 3, 4.
#[test]
fn rules07_s5_8_tactic_masks() {
    let b = Battle::new(0, &field());
    assert!(b.allowed(0, 0) & 1 != 0 && b.allowed(2, 0) & 1 == 0 && b.allowed(2, 0) & 2 != 0);
    assert!(b.allowed(0, 0) & (1 << 5) == 0 && b.allowed(0, 0) & (1 << 3) != 0 && b.allowed(0, 1) & (1 << 3) == 0);
    let b = Battle::new(3, &field());
    assert!(b.allowed(0, 0) & (1 << 5) != 0 && b.allowed(0, 1) & (1 << 6) != 0 && b.allowed(2, 0) & (1 << 2) != 0);
}

/// §5.8: a human side keeps the tactic it was given; "Flucht" (10) sends its men off the field.
#[test]
fn rules07_s5_8_human_tactics() {
    let mut f = field();
    f[idx(5, 8)] = 12; // attacker leader anchor (8 + class 4)
    let mut b = Battle::new(0, &f);
    b.deploy(0, 5, 0, 0, 0, 80);
    b.deploy(4, 1, 0, 0, 4, 80);
    b.deploy(5, 5, 1, 1, 0, 30);
    b.human[0] = true;
    let mut asked = vec![];
    let mut rng = Rng::new(3);
    b.music(&mut rng);
    b.fight_with(&mut rng, &mut |b, round, start| {
        if b.controls(0) && start {
            let g = b.groups(0);
            asked.push((round, g.len()));
            for g in g {
                b.set_tactic(0, g.typ, 10);
            }
        }
    });
    assert_eq!(asked[0], (0, 2), "two groups at the first menu");
    assert!(b.men.iter().filter(|m| m.side == 0).all(|m| m.left || m.fallen), "everyone fled or fell");
}

/// §5.13: a bomb centre hit on a man of the other side does 100 damage.
#[test]
fn rules07_s5_13_explosion_centre() {
    let mut b = Battle::new(0, &field());
    b.deploy(0, 1, 0, 0, 0, 0);
    let o = b.add_obj(19, b.men[0].x, b.men[0].y, 1, 1, 1);
    let mut rng = Rng::new(1);
    b.explode(o, &mut rng);
    assert!(b.men[0].fallen);
}

/// rules-42 §7.1: a dropped bomb advances in the same frame; §7.3: a captive turns into a
/// type-12 record of the captor's side, keeping his unit, when his fall ends.
#[test]
fn rules42_s7_bomb_and_captive() {
    let mut b = Battle::new(0, &field());
    b.deploy(0, 2, 0, 0, 0, 0);
    let m = &mut b.men[0];
    (m.state, m.frames, m.frame_idx) = (6, 5, 5);
    let m = &mut b.men[1];
    (m.state, m.frames, m.frame_idx, m.captured) = (4, 1, 0, true);
    b.advance(&mut Rng::new(1));
    assert_eq!(b.objs.last().map(|o| (o.typ, o.frames)), Some((19, 17)));
    let p = &b.men[1];
    assert_eq!((p.typ, p.side, p.unit, p.hp > 0), (12, 1, 0, true));
    // rules-71 §4: he keeps his unit slot; its next activation gives him no moves
    assert!(b.units[0].men.contains(&1));
    b.activate(0, &mut Rng::new(1));
    assert_eq!(b.men[1].moves, 0);
}

/// rules-40 §34: lowest score acts first; among equal scores the later-deployed unit first.
#[test]
fn rules40_s34_act_order() {
    let mut b = Battle::new(0, &field());
    for (typ, score) in [(0, 5), (0, 3), (0, 5), (20, 0)] {
        b.units.push(Unit { typ, part: 0, side: 0, tactic: 0, men: vec![], score });
    }
    assert_eq!(b.act_order(), vec![1, 2, 0]);
}

/// §5.8 path: r = 1 next to an enemy, direction toward it.
#[test]
fn rules07_s5_8_path_adjacent() {
    let mut b = Battle::new(0, &field());
    b.deploy(0, 1, 0, 0, 0, 50);
    let i = b.men.len();
    b.add_man(5, 6, 5, 1, 1, 0, 50, 0);
    let (r, d, c) = b.path(0, 0);
    assert_eq!((r, d, c as usize), (1, 4, i));
}

/// rules-73 §3.2: the walk-sound `rand(100)` at walk frames 2 and 5 is drawn in ESC mode too (only the sample pick
/// `rand(6)` is display-only): a six-frame step draws exactly two numbers.
#[test]
fn rules73_s3_2_walk_roll_in_esc_mode() {
    let mut b = Battle::new(0, &field());
    b.deploy(0, 1, 0, 0, 0, 0);
    let m = &mut b.men[0];
    let dest = (m.x + 1, m.y);
    (m.state, m.frames, m.frame_idx, m.dest) = (3, 6, 0, Some(dest));
    let (mut r, mut want) = (Rng::new(7), Rng::new(7));
    for _ in 0..6 {
        b.advance(&mut r);
    }
    want.n(100);
    want.n(100);
    assert_eq!((r.s, (b.men[0].x, b.men[0].y)), (want.s, dest));
}

/// rules-73 §3.1: a recorded fight marks its sound points (strikes, walks, a fall end per finished fall) without a
/// single extra draw: the RNG ends where the unrecorded (ESC-mode) fight ends.
#[test]
fn rules73_s3_1_sound_points_draw_nothing() {
    let run = |record: bool| {
        let mut b = Battle::new(0, &field());
        b.record = record;
        b.deploy(0, 5, 0, 0, 0, 80);
        b.deploy(5, 5, 1, 1, 0, 30);
        let mut rng = Rng::new(3);
        b.fight(&mut rng);
        let fx: Vec<Fx> = b.trace.iter().flat_map(|s| s.fx.iter().copied()).collect();
        (rng.s, fx, b.men.iter().filter(|m| m.fallen || m.captured).count())
    };
    let (plain, none, _) = run(false);
    let (shown, fx, fell) = run(true);
    assert_eq!((plain, none.len()), (shown, 0));
    let n = |f: fn(&Fx) -> bool| fx.iter().filter(|x| f(x)).count();
    assert!(n(|f| matches!(f, Fx::Strike(_))) > 0 && n(|f| *f == Fx::Walk) > 0, "{fx:?}");
    let ends = n(|f| *f == Fx::FallEnd);
    assert!(ends > 0 && ends <= fell, "{ends} fall ends, {fell} fallen");
}
