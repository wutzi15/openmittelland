use super::super::stats::{Ink, StatYear, house_px, nice_range};
use super::*;

fn input(e: Event) -> Input {
    let mouse = if let Event::Left(x, y) = e { (x, y) } else { (630, 470) };
    Input { events: vec![e], mouse, ..Default::default() }
}

/// Clicks the item of the window in front whose action opens `m`.
fn click(g: &mut Game, ctx: &mut Ctx, m: Menu) {
    let Some(p @ Popup::Choice { acts, .. }) = g.popups.front() else { panic!("a window") };
    let k = acts.iter().position(|a| matches!(a, Action::Open(x) if *x == m)).unwrap_or_else(|| panic!("an item for {m:?}"));
    let r = p.window(ctx.assets, &[]).unwrap().item_rect(k);
    g.update(ctx, &input(Event::Left(r.x + r.w / 2, r.y + r.h / 2)), 0);
}

fn front_menu(g: &Game) -> Option<Menu> {
    match g.popups.front() {
        Some(Popup::Choice { menu, .. }) => *menu,
        _ => None,
    }
}

/// Ours (`prefs.stats`): the year-end record, the chart lines taken from it and the ledger, the pages by click and
/// arrow key, the note on short data, and the window from the Kontor only with the option on.
#[test]
fn stats_window() {
    let Some(assets) = test_assets() else { return };
    let second = mad_sim::world::HumanSetup { name: "Zweite".into(), colour: 2, hotkey: b'b', ..mad_sim::world::HumanSetup::test(6) };
    let mut g = Game::start(&assets, State::new_game(3, 3, &[mad_sim::world::HumanSetup::test(3), second]).unwrap());
    g.popups.clear();
    let h = g.me().unwrap();
    let other = g.st.humans().find(|&p| p != h).unwrap();
    let mut audio = crate::audio::Audio::new(false);
    let mut ctx = ctx_for(&assets, &mut audio);
    // off: the key does nothing; the year end is recorded all the same (as the ledger), a replayed year replaces it
    g.update(&mut ctx, &input(Event::Key(Key::Char(b'j'))), 0);
    assert!(g.popups.is_empty());
    for _ in 0..2 {
        g.report(&assets, vec![SimEvent::YearEnd { year: 1600 }], vec![]);
    }
    g.popups.clear();
    assert_eq!(g.stats.len(), 1);
    let s = &g.stats[0];
    assert_eq!((s.year, s.prices[3][5]), (1600, g.st.cities[3].price(5)));
    assert!(s.branches.contains(&(h as u8, 1)) && s.branches.contains(&(other as u8, 1)));
    assert!(s.rivals.iter().all(|r| !g.st.persons[r.0 as usize].human()));

    // sixteen years of made-up figures
    let rival = g.st.computers().next().unwrap() as u8;
    g.stats.clear();
    for (k, year) in (1600..1616u16).enumerate() {
        let k = k as i32;
        g.ledger.push(LedgerYear { person: h as u8, year, worth: 2_000 + k * k * 900, cash: 750 + k * 400 - (k % 4) * 900, branches: vec![] });
        g.ledger.push(LedgerYear { person: other as u8, year, worth: 2_500 + k * 3_000 - (k % 5) * 1_500, cash: 0, branches: vec![] });
        let prices = std::array::from_fn(|c| std::array::from_fn(|gd| (20 + gd as i32 * 7 + c as i32 * 3 + (k * (c as i32 + 1)) % 17) as u8));
        g.stats.push(StatYear { year, rivals: vec![(rival, "Graf Otto".into(), 9_000 + k * 1_800)], branches: vec![(h as u8, 1 + k as u8 / 4), (other as u8, 1 + k as u8 / 6), (rival, 0)], prices });
    }
    // an undone turn records its year again: the later entry wins
    g.ledger.push(LedgerYear { person: h as u8, year: 1615, worth: 250_000, cash: 1_000, branches: vec![] });
    let s0 = g.stats_series(&assets, h, 0, 0, false);
    assert_eq!(s0.iter().map(|s| (s.dashed, s.points.len())).collect::<Vec<_>>(), vec![(false, 16), (true, 16), (false, 16), (false, 16)]);
    assert_eq!((s0[0].ink, s0[2].ink), (Ink::House(g.st.persons[h].colour()), Ink::House(2)));
    assert_eq!((s0[0].points[15], s0[1].points[1], s0[3].name.as_str()), ((1615, 250_000), (1601, 250), "Graf Otto"));
    let mean = |year: usize, gd: usize| ((0..10).map(|c| g.stats[year].prices[c][gd] as i32).sum::<i32>() as f64 / 10.0).round() as i32;
    let s1 = g.stats_series(&assets, h, 1, 4, false);
    assert_eq!((s1.len(), s1[0].points[7]), (1, (1607, mean(7, 4))));
    let all = g.stats_series(&assets, h, 1, 4, true);
    assert_eq!((all.len(), all[9].points[2].1), (10, g.stats[2].prices[9][4] as i32));
    let s2 = g.stats_series(&assets, h, 2, 0, false);
    assert_eq!(s2.iter().map(|s| s.points[15].1).collect::<Vec<_>>(), vec![4, 3, 0]);
    assert_eq!(nice_range(-900, 230_000), (-50_000, 250_000, 50_000));
    assert_eq!(nice_range(0, 0), (0, 1, 1));
    // six house colours, as the flags show them
    let inks: Vec<u16> = (0..6).filter_map(|k| house_px(&assets, k)).collect();
    assert!(inks.len() == 6 && (1..6).all(|k| !inks[..k].contains(&inks[k])), "{inks:?}");

    // on: J opens the first page; clicks and the arrow keys turn the pages, Esc closes
    assets.prefs.borrow_mut().stats = true;
    g.update(&mut ctx, &input(Event::Key(Key::Char(b'J'))), 0);
    assert_eq!(front_menu(&g), Some(Menu::Stats(0, 0, false)));
    shot(&g, &assets, "stats_worth");
    g.update(&mut ctx, &input(Event::Key(Key::Right)), 0);
    assert_eq!((front_menu(&g), g.popups.len()), (Some(Menu::Stats(1, 0, false)), 1));
    shot(&g, &assets, "stats_prices");
    click(&mut g, &mut ctx, Menu::Stats(1, 4, false));
    assert_eq!(front_menu(&g), Some(Menu::Stats(1, 4, false)));
    click(&mut g, &mut ctx, Menu::Stats(1, 4, true));
    shot(&g, &assets, "stats_prices_all");
    click(&mut g, &mut ctx, Menu::Stats(2, 4, true));
    assert_eq!((front_menu(&g), g.popups.len()), (Some(Menu::Stats(2, 4, true)), 1));
    shot(&g, &assets, "stats_branches");
    g.update(&mut ctx, &input(Event::Key(Key::Right)), 0);
    assert_eq!(front_menu(&g), Some(Menu::Stats(0, 4, true)));
    g.update(&mut ctx, &input(Event::Key(Key::Left)), 0);
    assert_eq!(front_menu(&g), Some(Menu::Stats(2, 4, true)));
    g.update(&mut ctx, &input(Event::Key(Key::Escape)), 0);
    assert!(g.popups.is_empty());

    // a loaded game: the charts start at the first year recorded, and the window says so
    g.ledger.retain(|y| y.year >= 1609);
    g.stats.retain(|y| y.year >= 1609);
    g.open(&assets, Menu::Stats(0, 0, false));
    let Some(Popup::Choice { src, .. }) = g.popups.front() else { panic!() };
    assert!(plain(src).contains("Erst ab 1609"), "{}", plain(src));
    shot(&g, &assets, "stats_short");
    g.popups.clear();
    g.ledger.clear();
    g.stats.clear();
    g.open(&assets, Menu::Stats(1, 0, false));
    let Some(Popup::Choice { src, .. }) = g.popups.front() else { panic!() };
    assert!(plain(src).contains("Noch kein Jahr abgeschlossen"));
    shot(&g, &assets, "stats_empty");
    g.popups.clear();

    // the Extras' helpers page still fits with every window's opener
    {
        let mut p = assets.prefs.borrow_mut();
        (p.ledger, p.price_table, p.event_log) = (true, true, true);
    }
    g.open(&assets, Menu::Extras(1));
    let Some(p @ Popup::Choice { rect, .. }) = g.popups.front() else { panic!() };
    let lh = p.window(&assets, &[]).unwrap().laid.height;
    shot(&g, &assets, "stats_extras_page1");
    assert!(lh <= rect[3] - 2 * text::INSET, "fits: {lh}");
    click(&mut g, &mut ctx, Menu::Stats(0, 0, false));
    assert_eq!(front_menu(&g), Some(Menu::Stats(0, 0, false)));
    *assets.prefs.borrow_mut() = crate::prefs::Prefs::default();
}

