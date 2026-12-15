use super::*;

/// "Neuer Spieler" opens the creation screen before 1671 and refuses afterwards, in the box (140, 140, 360, 200)
/// (live 2026-12-14, `longrun/live-2026-12/late-orig.png`, `six5-orig.png`).
#[test]
fn real_new_player_guard() {
    let Some(assets) = test_assets() else { return };
    let mut g = Game::start(&assets, State::new_game(9, 3, &[mad_sim::world::HumanSetup::test(4)]).unwrap());
    g.popups.clear();
    let mut audio = crate::audio::Audio::new(false);
    let mut ctx = ctx_for(&assets, &mut audio);
    assert!(matches!(g.act(Action::NewPlayer, &mut ctx), Next::Go(_)));
    g.st.year = 1671;
    assert!(matches!(g.act(Action::NewPlayer, &mut ctx), Next::Stay) && !g.popups.is_empty());
    assert!(matches!(g.popups.front(), Some(Popup::Choice { rect: [140, 140, 360, 200], .. })));
    // no free start city (branches in all six start cities, before 1671): the text sits in the question's box
    // (160, 160, 320, 160) (live 2026-12-15, `mklive nostart`, `longrun/live-2026-12b/ns2.png`)
    g.st.year = 1601;
    g.popups.clear();
    let h = g.me().unwrap();
    for c in [2, 3, 5, 6, 8, 9] {
        g.st.persons[h].set_cash_raw(1_000_000);
        g.st.buy_branch(h, c);
    }
    assert!(g.st.clone().pick_start_city().is_none());
    assert!(matches!(g.act(Action::NewPlayer, &mut ctx), Next::Stay));
    let Some(Popup::Choice { rect, src, .. }) = g.popups.front() else { panic!("no refusal") };
    assert!(plain(src).contains("keinen Startort"), "{}", plain(src));
    assert_eq!(*rect, [160, 160, 320, 160]);
}

/// rules-42 §1, rules-43 §2: the Grafik screen's scrolling row is the text speed with the EXE's six labels.
#[test]
fn real_text_speed_labels() {
    let Some(assets) = test_assets() else { return };
    let labels = assets.name_table((0xB6E3C, 6));
    assert_eq!(labels.len(), 6);
    assert!(labels[2].contains("Normal") && labels[5].starts_with("T"), "{labels:?}");
}

/// rules-44 §1.2: volumes step by 8 between 0 and the top, the speech toggle is option bit 0x80, and leaving a
/// Musik change writes the bytes to CONFIG.DAT.
#[test]
fn real_music_options_stored() {
    let Some(assets) = test_assets() else { return };
    let mut g = Game::start(&assets, State::new_game(9, 3, &[mad_sim::world::HumanSetup::test(4)]).unwrap());
    let mut audio = crate::audio::Audio::new(false);
    let mut ctx = ctx_for(&assets, &mut audio);
    g.cfg.vol = [127, 5, 250];
    g.act(Action::Opt(Opt::Vol(0, 1), Menu::Music), &mut ctx);
    g.act(Action::Opt(Opt::Vol(1, -1), Menu::Music), &mut ctx);
    g.act(Action::Opt(Opt::Vol(2, 1), Menu::Music), &mut ctx);
    assert_eq!(g.cfg.vol, [127, 0, 255]);
    g.act(Action::Opt(Opt::Vol(1, 1), Menu::Music), &mut ctx);
    assert_eq!(g.cfg.vol[1], 8);
    let on = g.cfg.opts & 0x80;
    g.act(Action::Opt(Opt::Voice, Menu::Music), &mut ctx);
    assert_eq!(g.cfg.opts & 0x80, on ^ 0x80);
    let raw = std::fs::read(assets.user_saves.join("CONFIG.DAT")).unwrap();
    assert_eq!((raw[0x194], raw[0x195], raw[0x278], raw[0x17D] & 0x80), (127, 8, 255, (on ^ 0x80) as u8));
    let _ = std::fs::remove_dir_all(&assets.user_saves);
}

/// "Nein" after an accomplished mission asks "Spiel beenden?" (rules-39 §8): Ja rolls the credits, Nein plays on.
#[test]
fn real_mission_quit() {
    let Some(assets) = test_assets() else { return };
    let mut g = Game::start(&assets, State::new_game(9, 3, &[mad_sim::world::HumanSetup::test(4)]).unwrap());
    g.popups.clear();
    let h = g.me().unwrap() as u8;
    g.report(&assets, vec![SimEvent::MissionDone { person: h, mission: 1 }, SimEvent::GameOver], vec![]);
    let Some(Popup::Choice { acts, rect, .. }) = g.popups.back() else { panic!() };
    assert_eq!((rect, acts.len()), (&[160, 160, 320, 160], 2));
    let mut audio = crate::audio::Audio::new(false);
    let mut ctx = ctx_for(&assets, &mut audio);
    assert!(matches!(g.act(Action::Credits, &mut ctx), Next::Go(_)));
}

/// The privileges menu per rules-38 §1: entries, setting items and the settings acting on the sim.
#[test]
fn real_privileges_menu() {
    let Some(assets) = test_assets() else { return };
    let mut g = Game::start(&assets, State::new_game(9, 3, &[mad_sim::world::HumanSetup::test(4)]).unwrap());
    g.popups.clear();
    let h = g.me().unwrap();
    // Bürgermeister of city 3 (global office 6): Umsatzsteuer is a setting
    g.st.persons[h].set_loc(3);
    g.st.persons[h].set_idx(6);
    g.open(&assets, Menu::Privileges);
    shot(&g, &assets, "privileges_mayor");
    let tax = g.st.cities[3].tax();
    g.step(&assets, Field::Priv(22), 1);
    assert_eq!(g.st.cities[3].tax(), (tax + 1).min(33));
    // Kanzler of county 10 (global 16): Berater vertauschen, plus the self entries
    g.st.persons[h].set_loc(10);
    g.st.persons[h].set_idx(6);
    g.popups.clear();
    g.open(&assets, Menu::Privileges);
    shot(&g, &assets, "privileges_kanzler");
    assert!(matches!(g.popups.front(), Some(Popup::Choice { src, .. }) if !src.windows(2).any(|w| w == b"%d")));
}

/// Back-room refusals and outcomes (rules-04 §5) open the EXE boxes at the spec rects, with the person args filled.
#[test]
fn backroom_boxes() {
    let Some(assets) = test_assets() else { return };
    let mut g = Game::start(&assets, State::new_game(9, 3, &[mad_sim::world::HumanSetup::test(4)]).unwrap());
    g.popups.clear();
    let h = g.me().unwrap();
    let mut audio = crate::audio::Audio::new(false);
    let mut ctx = ctx_for(&assets, &mut audio);
    let mut cs = (0..mad_sim::state::PERSONS).filter(|&i| g.st.persons[i].used() && !g.st.persons[i].human() && g.st.persons[i].has_office());
    let (v, l) = (cs.next().unwrap() as u8, cs.next().unwrap() as u8);
    fn check(g: &mut Game, ctx: &mut Ctx, a: Action, rect: [i32; 4], has: &str) {
        g.popups.clear();
        g.act(a, ctx);
        let Some(Popup::Choice { src, rect: r, .. }) = g.popups.front() else { panic!("{has}: {:?}", g.popups.len()) };
        let s = String::from_utf8_lossy(src).into_owned();
        assert!(s.contains(has) && !s.contains('%') && *r == rect, "{has}: {s} {r:?}");
        assert!(!g.popups.iter().any(|p| matches!(p, Popup::Report(l) if l.iter().any(|s| s.contains("Nicht möglich")))));
    }
    g.st.persons[h].set_cash_raw(0);
    check(&mut g, &mut ctx, Action::Sim(Command::Bribe { target: v, amount: 0 }, None), [160, 160, 320, 160], "Geldbeutel");
    g.st.persons[h].set_cash_raw(5000);
    g.popups.clear();
    g.act(Action::Sim(Command::Bribe { target: v, amount: 0 }, None), &mut ctx);
    assert!(g.popups.is_empty(), "amount 0 closes silently");
    check(&mut g, &mut ctx, Action::Blackmail(v), [160, 160, 320, 160], "zu wenig");
    g.st.spies(h, v as usize, 0);
    let c = g.st.spy_contract(h, v as usize).unwrap();
    mad_sim::heap::w32(&mut g.st.heap.recs[c], 0x0B, 0b111);
    g.st.persons[v as usize].set_cash_raw(6);
    check(&mut g, &mut ctx, Action::Blackmail(v), [160, 140, 320, 200], " Verbrechen");
    check(&mut g, &mut ctx, Action::Blackmail(v), [160, 180, 320, 120], "schon");
    g.st.persons[l as usize].set_favour(h, 0);
    check(&mut g, &mut ctx, Action::Sim(Command::Denounce { victim: v, listener: l }, None), [160, 160, 320, 160], "kein Wort");
    g.st.globals.set_b(mad_sim::state::ga::DENOUNCE + l as usize, 1);
    check(&mut g, &mut ctx, Action::Sim(Command::Denounce { victim: v, listener: l }, None), [160, 160, 320, 160], "nichts mehr");
    check(&mut g, &mut ctx, Action::Sim(Command::Denounce { victim: v, listener: l }, None), [160, 160, 320, 160], "gereizt");
    check(&mut g, &mut ctx, Action::Sim(Command::Denounce { victim: v, listener: l }, None), [160, 140, 320, 200], "Miene");
    // Klage: refused for a higher office, else filed; an open one asks 0xBCB04
    g.st.persons[h].set_idx(0);
    g.st.persons[h].set_loc(0);
    g.st.persons[v as usize].set_loc(13);
    check(&mut g, &mut ctx, Action::Sim(Command::FileTrial { target: v }, None), [160, 160, 320, 160], "lacht");
    g.st.persons[v as usize].set_loc(1);
    check(&mut g, &mut ctx, Action::Sim(Command::FileTrial { target: v }, None), [160, 180, 320, 120], "Prozess gemacht");
    g.popups.clear();
    g.open(&assets, Menu::Tree(Plot::Trial, 1, false));
    let Some(Popup::Choice { acts, .. }) = g.popups.front() else { panic!() };
    let ask = acts.iter().find(|a| matches!(a, Action::Inline(..))).cloned().expect("the open trial asks");
    g.act(ask, &mut ctx);
    let Some(Popup::Choice { acts, .. }) = g.popups.front() else { panic!() };
    let drop = acts[0].clone();
    g.act(drop, &mut ctx);
    assert!(g.st.open_trial(h, v as usize, 0).is_none());
    // inquisition (rules-56 §6): an open one asks 0xBCCD4 at (120, 140, 400, 200)
    let i = g.st.heap.alloc(18, h as u8, mad_sim::state::NONE, 1).unwrap();
    (g.st.heap.recs[i][4], g.st.heap.recs[i][5]) = (v, 1);
    assert!(g.st.open_trial(h, v as usize, 1).is_some());
    g.popups.clear();
    g.open(&assets, Menu::Tree(Plot::Priv(81), 1, false));
    let Some(Popup::Choice { acts, .. }) = g.popups.front() else { panic!() };
    assert!(acts.iter().any(|a| matches!(a, Action::Inline(_, _, [120, 140, 400, 200]))));
}

/// The bribery map (rules-64 §1): a place opens its office tree, and the level toggle shows the church level in
/// the same window, in front of the map (playtest: the church level could not be reached).
#[test]
fn real_bribe_tree_church_level() {
    let Some(assets) = test_assets() else { return };
    let mut g = Game::start(&assets, State::new_game(9, 3, &[mad_sim::world::HumanSetup::test(4)]).unwrap());
    let mut audio = crate::audio::Audio::new(false);
    let mut ctx = ctx_for(&assets, &mut audio);
    g.popups.clear();
    g.open(&assets, Menu::Targets(Plot::Bribe));
    assert!(matches!(g.popups.front(), Some(Popup::Map(Plot::Bribe))));
    // what a click on a place does
    g.reopen(&assets, Menu::Tree(Plot::Bribe, 3, false));
    let Some(Popup::Choice { menu: Some(Menu::Tree(_, 3, false)), acts, .. }) = g.popups.front() else { panic!("the secular tree in front") };
    let toggle = acts.iter().find(|a| matches!(a, Action::Open(Menu::Tree(_, _, true)))).cloned().expect("the level toggle");
    g.act(toggle, &mut ctx);
    assert!(matches!(g.popups.front(), Some(Popup::Choice { menu: Some(Menu::Tree(_, 3, true)), .. })), "the church tree in front");
    assert_eq!(g.popups.iter().filter(|p| matches!(p, Popup::Choice { menu: Some(Menu::Tree(..)), .. })).count(), 1);
}

/// Privilege dialogs (rules-38 §2): insurance, bless a county, law editing, a donation, an army, a project.
#[test]
fn real_privilege_dialogs() {
    let Some(assets) = test_assets() else { return };
    let mut g = Game::start(&assets, State::new_game(9, 3, &[mad_sim::world::HumanSetup::test(4)]).unwrap());
    g.popups.clear();
    let h = g.me().unwrap();
    g.st.persons[h].set_cash_raw(5_000_000);
    let mut audio = crate::audio::Audio::new(false);
    let mut ctx = ctx_for(&assets, &mut audio);
    // Bischof of county 10 (global 22): insurance, bless, convert, miracle
    g.st.persons[h].set_loc(10);
    g.st.persons[h].set_idx(12);
    g.act(Action::Open(Menu::Insurance), &mut ctx);
    shot(&g, &assets, "priv_insurance");
    g.act(Action::Priv(25, 2, 0), &mut ctx);
    assert_eq!(g.st.persons[h].insurance() & 2, 2);
    assert!(matches!(g.popups.front(), Some(Popup::Choice { menu: Some(Menu::Insurance), .. })));
    g.popups.clear();
    g.act(Action::PrivView(53), &mut ctx);
    assert!(g.priv_cost > 0);
    shot(&g, &assets, "priv_bless");
    let cash = g.st.persons[h].cash();
    g.act(Action::Priv(53, 0, g.priv_cost), &mut ctx);
    assert_eq!(g.st.persons[h].cash(), cash - g.priv_cost);
    assert!(!g.st.heap.all(23, mad_sim::heap::ANY, mad_sim::heap::ANY).is_empty());
    g.popups.clear();
    // Finanzminister (global 28): the finance law book in edit mode, Projekte unterstützen
    g.st.persons[h].set_loc(13);
    g.st.persons[h].set_idx(5);
    g.open(&assets, Menu::LawEdit(0));
    shot(&g, &assets, "priv_lawedit");
    let tax = g.st.globals.law(0, 1);
    g.step(&assets, Field::Law(0, 1), 1);
    assert_eq!(g.st.globals.law(0, 1), (tax + 1).min(33));
    let before = g.st.globals.law(0, 0);
    g.act(Action::Sim(Command::EditLaw { book: 0, i: 0, delta: 0 }, None), &mut ctx);
    assert_eq!(g.st.globals.law(0, 0), before ^ 1);
    g.popups.clear();
    g.act(Action::Open(Menu::Project), &mut ctx);
    g.step(&assets, Field::PrivN(0, 9999), 100);
    shot(&g, &assets, "priv_project");
    assert_eq!(g.priv_n, 100);
    g.popups.clear();
    // a donation: city, then the building question with five prices
    g.act(Action::Open(Menu::PrivCity(9)), &mut ctx);
    shot(&g, &assets, "priv_city");
    g.act(Action::Priv(9, 3, 0), &mut ctx);
    assert!(matches!(g.pending.as_ref().map(|q| &q.ask), Some(Ask::Building { city: 3, .. })));
    shot(&g, &assets, "priv_building");
    // rules-38 §2.3 step 4: "Ihr stiftet ein..." is printed under the building menu, any click closes it
    let cash = g.st.persons[h].cash();
    g.act(Action::Answer(1), &mut ctx);
    assert!(g.st.persons[h].cash() < cash);
    let is_done = |p: &Popup| matches!(p, Popup::Choice { menu: Some(Menu::PrivAsk(9)), src, acts, .. } if plain(src).contains("Ihr stiftet eine Kirche") && plain(src).contains("Kathedrale") && acts.iter().all(|a| matches!(a, Action::Inert)));
    assert!(g.popups.front().is_some_and(is_done), "{:?}", g.popups.front().map(|p| if let Popup::Choice { src, menu, .. } = p { format!("{menu:?} {}", plain(src)) } else { String::new() }));
    shot(&g, &assets, "priv_building_done");
    g.update(&mut ctx, &crate::input::Input { events: vec![Event::Left(130, 130)], ..Default::default() }, 10);
    assert!(!g.popups.iter().any(is_done));
    g.popups.clear();
    // a siege: the army dialog starts at the city's minimum
    g.act(Action::Open(Menu::PrivCity(28)), &mut ctx);
    g.open(&assets, Menu::PrivArmy(28));
    shot(&g, &assets, "priv_army");
    assert!(g.priv_n >= 1);
    // rules-38 §2.6 step 6: the army text stays, "Euer Heer wird mit Waffen ausgerüstet..." under it
    g.act(Action::Priv(28, g.priv_city as i32, g.priv_n as i32), &mut ctx);
    assert!(matches!(g.popups.front(), Some(Popup::Choice { menu: Some(Menu::PrivArmy(28)), src, acts, .. }) if plain(src).contains("Landsknechte") && plain(src).contains("Euer Heer wird") && acts.iter().all(|a| matches!(a, Action::Inert))));
    shot(&g, &assets, "priv_army_done");
}

/// Ours (pref `sell_all`): off, V does nothing and the Handel map has no spot; on, the question, then one
/// `SellStock` per branch and the summary. The stock afterwards is what selling each branch by hand leaves.
#[test]
fn real_sell_all() {
    let Some(assets) = test_assets() else { return };
    let mut audio = crate::audio::Audio::new(false);
    let mut ctx = ctx_for(&assets, &mut audio);
    let mut g = Game::start(&assets, State::new_game(9, 3, &[mad_sim::world::HumanSetup::test(4)]).unwrap());
    g.popups.clear();
    let h = g.me().unwrap();
    let b = g.st.props_of(h, mad_sim::state::KIND_BRANCH).next().unwrap();
    g.st.props[b].set_stock(3, 20);
    let key = |g: &mut Game, ctx: &mut Ctx| g.update(ctx, &Input { events: vec![Event::Key(Key::Char(b'v'))], ..Default::default() }, 0);
    key(&mut g, &mut ctx);
    assert!(g.popups.is_empty());
    assert!(g.room_def(&assets, Room::Handel).hots.iter().all(|hs| !matches!(hs.act, Action::YesNo(_, _, ref a) if matches!(**a, Action::SellAll))));
    assets.prefs.borrow_mut().sell_all = true;
    g.room = Some(Room::Handel);
    shot_at(&g, &assets, "sell_all_spot", (300, 380));
    key(&mut g, &mut ctx);
    assert!(matches!(g.popups.front(), Some(Popup::Choice { .. })));
    shot(&g, &assets, "sell_all_ask");
    let mut by_hand = g.st.clone();
    for b in by_hand.props_of(h, mad_sim::state::KIND_BRANCH).collect::<Vec<_>>() {
        by_hand.apply(Command::SellStock { branch: b as u8, good: 0xFF, qty: 0 }, &mut mad_sim::Auto);
    }
    g.popups.clear();
    g.act(Action::SellAll, &mut ctx);
    shot(&g, &assets, "sell_all_done");
    assert_eq!(g.st.props[b].stock(3), 0);
    assert_eq!(g.st.persons[h].cash(), by_hand.persons[h].cash());
    assert_eq!(g.st.rng, by_hand.rng);
    assets.prefs.borrow_mut().sell_all = false;
}

/// rules-23 §7.2: selling and renovating a residence ask first, with the word and price filled in.
#[test]
fn real_residence_confirmations() {
    let Some(assets) = test_assets() else { return };
    let mut g = Game::start(&assets, State::new_game(4, 3, &[mad_sim::world::HumanSetup::test(4)]).unwrap());
    g.popups.clear();
    let h = g.me().unwrap();
    let b = (0..mad_sim::state::PROPS).find(|&p| g.st.props[p].kind() == mad_sim::state::KIND_BRANCH && g.st.props[p].owner() as usize == h).unwrap();
    g.st.set_residence(b, 0x3201);
    g.open(&assets, Menu::Residence(b));
    let texts: Vec<Vec<u8>> = g.popups.iter().filter_map(|p| if let Popup::Choice { acts, .. } = p { Some(acts) } else { None }).flatten().filter_map(|a| if let Action::ConfirmText(s, ..) = a { Some(s.clone()) } else { None }).collect();
    assert_eq!(texts.len(), 2);
    assert!(texts.iter().all(|s| !s.windows(2).any(|w| w == b"%d" || w == b"%l" || w == b"%4" || w == b"%2")));
    std::fs::remove_dir_all(&assets.user_saves).ok();
}

/// Castle/camp order book (rules-07 §3a) through the menu helpers: pick "Plündert", set men,
/// confirm; the garrison gives the men up.
#[test]
fn real_troop_order_book() {
    use mad_sim::state::{KIND_CAMP, PROPS};
    let Some(assets) = test_assets() else { return };
    let mut g = Game::start(&assets, State::new_game(4, 3, &[mad_sim::world::HumanSetup::test(4)]).unwrap());
    g.popups.clear();
    let h = g.me().unwrap();
    let camp = (0..PROPS).find(|&p| g.st.props[p].kind() == KIND_CAMP).unwrap();
    g.st.props[camp].set_owner(h as u8);
    g.st.props[camp].set_troops(0, 20);
    for _ in 0..3 {
        g.edit_troop_order(&assets, camp, 0, OrderField::TroopKind, 1); // none -> Überfallt -> Schickt -> Plündert
    }
    assert_eq!(g.st.props[camp].order(0)[0], 0x23);
    g.edit_troop_order(&assets, camp, 0, OrderField::Troop(0), 10);
    g.edit_troop_order(&assets, camp, 0, OrderField::Troop(0), 1);
    assert_eq!(g.st.props[camp].order(0)[3], 11);
    assert_eq!(g.st.props[camp].order(0)[7], mad_sim::economy::ST_POSSIBLE);
    g.sim(&assets, Command::ConfirmOrder { branch: camp as u8, slot: 0, on: true });
    assert_eq!((g.st.props[camp].order(0)[7], g.st.props[camp].troops(0)), (mad_sim::economy::ST_CONFIRMED, 9));
    g.open(&assets, Menu::Orders(camp));
    shot(&g, &assets, "camp_orders");
    g.popups.clear();
    let castle = (0..PROPS).find(|&p| g.st.props[p].kind() == mad_sim::state::KIND_CASTLE).unwrap();
    g.st.props[castle].set_owner(h as u8);
    let k = g.st.props[castle].loc() - 14;
    g.st.heap.alloc(17, 0, castle as u8, 4);
    g.open(&assets, Menu::CastleInfo(k));
    g.popups.clear();
    g.room = Some(Room::Burg(castle));
    g.st.props[castle].set_troops(0, 20);
    g.open(&assets, Menu::Orders(castle));
    shot(&g, &assets, "castle_screen");
    // held button (rules-26 §7.3): the ring toggle (544, 408) repeats, the order word does not
    assert!(g.repeatable(&assets, (560, 430)));
    assert!(!g.repeatable(&assets, (320, 345)));
    g.popups.clear();
    g.room = Some(Room::Burg(camp));
    g.open(&assets, Menu::Orders(camp));
    shot(&g, &assets, "camp_screen");
    g.room = None;
    g.popups.clear();
    for (n, m) in [("recruit", Menu::Recruit(castle)), ("manoeuvre", Menu::Manoeuvre(castle)), ("toll", Menu::Toll(castle)), ("expand", Menu::Expand(castle)), ("improve", Menu::Improve(castle, 1))] {
        g.open(&assets, m);
        shot(&g, &assets, n);
        g.popups.clear();
    }
    g.room = None;
    g.open(&assets, Menu::CastleInfo(k));
    shot(&g, &assets, "castle_info");
    g.popups.clear();
    g.open(&assets, Menu::CastleSell(k));
    shot(&g, &assets, "castle_sell");
    g.popups.clear();
    g.open(&assets, Menu::CastleInfo(g.st.props[camp].loc() - 14));
    shot(&g, &assets, "camp_info");
    g.popups.clear();
    let other = (0..PROPS).find(|&p| g.st.props[p].kind() == mad_sim::state::KIND_CASTLE && p != castle).unwrap();
    g.open(&assets, Menu::CastleInfo(g.st.props[other].loc() - 14));
    shot(&g, &assets, "castle_info_foreign");
    std::fs::remove_dir_all(&assets.user_saves).ok();
}
