use super::*;

/// Live A/B screens of the 1600 capture (player "anna", 57 Taler, no office): Nächster Spieler, Kontor 1601, bill.
#[test]
fn real_live_ab_screens() {
    let Some(assets) = test_assets() else { return };
    let mut g = Game::start(&assets, State::new_game(9, 3, &[mad_sim::world::HumanSetup::test(4)]).unwrap());
    let h = g.me().unwrap();
    let slot = g.st.persons[h].name() as usize;
    g.st.set_name_str(slot, "anna");
    g.st.persons[h].set_cash_raw(57);
    g.st.year = 1601;
    g.popups.clear();
    let src = subst(&assets.text(addr::NEXT_PLAYER), b"%1N1", &t(&g.person_name(h as u8)));
    g.popups.push_back(Popup::NextPlayer(subst(&src, b"%1N4", &t(&g.rank(h)))));
    shot(&g, &assets, "ab_next");
    // the original shows the wait wheel on this page (live 2026-12-14, `longrun/live-2026-12/t7..t9.png`)
    g.tick_waits(&assets, 0);
    assert!(matches!(g.draw(&mut crate::gfx::Frame::new(assets.palette), &assets, (300, 300)), Some(Cursor::Wheel(_))));
    g.popups.clear();
    // the Kreditbuch without a loan waits with the wheel; with one it is a menu with the arrow
    // (live 2026-12-15, `longrun/live-2026-12b/kb3.png`, `kb6.png`)
    g.room = Some(Room::Kreditbuch);
    let cur = |g: &mut Game| {
        g.tick_waits(&assets, 0);
        g.draw(&mut crate::gfx::Frame::new(assets.palette), &assets, (400, 300))
    };
    assert!(matches!(cur(&mut g), Some(Cursor::Wheel(_))));
    let r = g.st.heap.alloc(56, h as u8, mad_sim::state::NONE, 9).unwrap();
    assert!(matches!(cur(&mut g), Some(Cursor::Arrow)));
    g.st.heap.delete(r);
    g.room = None;
    shot(&g, &assets, "ab_kontor");
    g.report_year = Some(1600);
    g.report(&assets, vec![SimEvent::Bill { wages: 281, troops: 0, robbers: 0, means: 412, transport: 0, toll: 0, directors: 0, tax: 0, tithe: 0, spies: 0, saboteurs: 0, interest: 0, insurance: 0, cash: 0 }], vec![]);
    shot(&g, &assets, "ab_bill");
    // Spieloptionen and its sub-pages (capture 2026-11-14, 750 Taler in 1600)
    g.popups.clear();
    g.report_year = None;
    g.st.year = 1600;
    g.st.persons[h].set_cash_raw(750);
    g.room = Some(Room::Optionen);
    shot(&g, &assets, "ab_opt");
    // the clicked spot's label stays under its page (the capture's click points)
    for (m, name, at) in [(Menu::Music, "ab_music", (235, 319)), (Menu::Graphics, "ab_graphics", (398, 234)), (Menu::Options, "ab_options", (296, 235))] {
        g.popups.clear();
        g.spot_click = Some(at);
        g.open(&assets, m);
        shot(&g, &assets, name);
    }
    // Kirchgang, Kerzen stiften (capture 2026-11-14)
    g.popups.clear();
    g.room = Some(Room::Kirchgang);
    g.spot_click = Some((510, 330));
    g.open(&assets, Menu::Candles);
    shot(&g, &assets, "ab_candles");
    g.popups.clear();
    g.spot_click = Some((267, 345));
    g.open(&assets, Menu::Alms);
    shot(&g, &assets, "ab_alms");
    // the Kontor rooms with the pointer where the capture clicked
    g.popups.clear();
    g.spot_click = None;
    for (r, name, at) in [(Room::Truppen, "ab_truppen", (364, 241)), (Room::Schreibstube, "ab_schreib", (461, 427)), (Room::Bezahlung, "ab_bezahlung", (199, 346)), (Room::Hinterzimmer, "ab_hinter", (81, 289)), (Room::Handel, "ab_handel", (60, 440))] {
        g.room = Some(r);
        shot_at(&g, &assets, name, at);
    }
    // Schreibstube: each spot clicked, then a right click (capture 2026-11-14)
    let mut audio = crate::audio::Audio::new(false);
    let mut ctx = ctx_for(&assets, &mut audio);
    let input = |e: Event| crate::input::Input { events: vec![e], ..Default::default() };
    for (name, at) in [("bewerbung", (275, 417)), ("lender", (86, 370)), ("gesetze", (569, 315)), ("privileg", (460, 414)), ("direktoren", (540, 180)), ("kreditbuch", (100, 180))] {
        g.room = Some(Room::Schreibstube);
        g.popups.clear();
        g.update(&mut ctx, &input(Event::Left(at.0, at.1)), 0);
        shot_at(&g, &assets, &format!("ab_s_{name}"), at);
        g.update(&mut ctx, &input(Event::Right(320, 470)), 0);
        shot_at(&g, &assets, &format!("ab_s_{name}_back"), (320, 470));
    }
    // Hinterzimmer plots and the church's Konvertieren / Austreten (capture 2026-11-15)
    // the capture's player is evangelical (she is offered the catholic faith)
    let rel = g.st.persons[h].religion();
    g.st.persons[h].set_religion(if rel == 0 { 1 } else { 0 });
    assert_ne!(rel, g.st.persons[h].religion());
    for (room, list) in [(Room::Hinterzimmer, [("spies", (424, 289)), ("sabot", (51, 233)), ("blackmail", (185, 447)), ("denounce", (199, 351))].as_slice()), (Room::Kirche, [("convert", (550, 402)), ("leave", (90, 402))].as_slice())] {
        for &(name, at) in list {
            g.room = Some(room);
            g.popups.clear();
            g.update(&mut ctx, &input(Event::Left(at.0, at.1)), 0);
            shot_at(&g, &assets, &format!("ab_h_{name}"), at);
            g.update(&mut ctx, &input(Event::Right(600, 470)), 0);
            shot_at(&g, &assets, &format!("ab_h_{name}_back"), (600, 470));
        }
    }
    // Kirchgang: Beten, then Ablass (capture 2026-11-15)
    for (name, at) in [("pray", (100, 260)), ("indulgence", (382, 317))] {
        g.room = Some(Room::Kirchgang);
        g.popups.clear();
        g.update(&mut ctx, &input(Event::Left(at.0, at.1)), 0);
        shot_at(&g, &assets, &format!("ab_k_{name}"), at);
    }
    // Handel: the city info of Fürstenbrück (capture 2026-11-15)
    g.room = Some(Room::Handel);
    g.popups.clear();
    g.update(&mut ctx, &input(Event::Left(333, 186)), 0);
    shot_at(&g, &assets, "ab_c0", (333, 186));
}

/// Live A/B on the original's own save (`MAD_ORIG_SAVE` = a GAMEn.DAT; skipped without it): the state-dependent
/// screens of the 2026-11-14/15 captures (Kontor, Handel with its flags, Spielstand, Kerzen, Spenden, Austreten).
#[test]
fn real_orig_save_screens() {
    let Some(assets) = test_assets() else { return };
    let Some(data) = std::env::var_os("MAD_ORIG_SAVE").and_then(|p| std::fs::read(p).ok()) else { return };
    let mut g = Game::start(&assets, State::from_game_dat(&data, 1).unwrap());
    g.popups.clear();
    let mut audio = crate::audio::Audio::new(false);
    let mut ctx = ctx_for(&assets, &mut audio);
    let input = |e: Event| crate::input::Input { events: vec![e], ..Default::default() };
    shot(&g, &assets, "os_kontor");
    for (room, name, at) in [(None, "os_spielstand", (200, 225)), (None, "os_handel", (60, 440)), (Some(Room::Kirchgang), "os_candles", (510, 330)), (Some(Room::Kirchgang), "os_alms", (267, 345)), (Some(Room::Kirche), "os_leave", (90, 402)), (Some(Room::Kirche), "os_convert", (550, 402))] {
        g.room = room;
        g.popups.clear();
        g.update(&mut ctx, &input(Event::Left(at.0, at.1)), 0);
        shot_at(&g, &assets, name, at);
    }
    // Handel: Greifenheim's city info, the branch in Bergstedt; Söldner & Räuber: Hohenfels and a camp
    for (room, name, at) in [(Room::Handel, "os_g4", (425, 110)), (Room::Handel, "os_b5", (564, 128)), (Room::Truppen, "os_c0", (456, 191)), (Room::Truppen, "os_c3", (283, 128))] {
        g.room = Some(room);
        g.branch = None;
        g.popups.clear();
        g.update(&mut ctx, &input(Event::Left(at.0, at.1)), 0);
        shot_at(&g, &assets, name, at);
    }
    // the Bergstedt branch's six controls (capture 2026-11-15): click, shot, right click
    g.room = Some(Room::Handel);
    g.branch = None;
    g.popups.clear();
    g.update(&mut ctx, &input(Event::Left(564, 128)), 0);
    for i in 0..6 {
        let at = (70 + 100 * i, 410);
        g.update(&mut ctx, &input(Event::Left(at.0, at.1)), 0);
        shot_at(&g, &assets, &format!("os_ctl{i}"), at);
        g.update(&mut ctx, &input(Event::Right(600, 200)), 0);
    }
    // the empty order slot clicked once: the first production verb (capture 2026-11-15)
    g.popups.clear();
    g.update(&mut ctx, &input(Event::Left(320, 332)), 0);
    shot_at(&g, &assets, "os_order1", (320, 332));
    for i in 1..=2 {
        g.update(&mut ctx, &input(Event::Left(60, 332)), 0);
        shot_at(&g, &assets, &format!("os_verb{i}"), (60, 332));
    }
    // the law book's three tabs (capture 2026-11-15)
    g.branch = None;
    g.popups.clear();
    g.room = Some(Room::Schreibstube);
    g.update(&mut ctx, &input(Event::Left(569, 315)), 0);
    for (name, at) in [("justiz", (300, 398)), ("kirche", (427, 398)), ("finanzen", (134, 398))] {
        g.update(&mut ctx, &input(Event::Left(at.0, at.1)), 0);
        shot_at(&g, &assets, &format!("os_law_{name}"), at);
    }
    // Privilegien: the Medicus and the certificate info by their gems (capture 2026-11-15)
    g.popups.clear();
    g.room = Some(Room::Schreibstube);
    g.update(&mut ctx, &input(Event::Left(460, 414)), 0);
    g.update(&mut ctx, &input(Event::Left(120, 108)), 0);
    shot_at(&g, &assets, "os_priv_medicus", (120, 108));
    g.update(&mut ctx, &input(Event::Right(600, 460)), 0);
    shot_at(&g, &assets, "os_priv_back", (600, 460));
    g.update(&mut ctx, &input(Event::Left(120, 132)), 0);
    shot_at(&g, &assets, "os_priv_zert", (120, 132));
    // Hinterzimmer: Spionage, then a click on the map (Bergenhöh's office tree, capture 2026-11-15)
    g.popups.clear();
    g.room = Some(Room::Hinterzimmer);
    g.update(&mut ctx, &input(Event::Left(424, 289)), 0);
    g.update(&mut ctx, &input(Event::Left(491, 145)), 0);
    shot_at(&g, &assets, "os_spy_tree", (491, 145));
    g.update(&mut ctx, &input(Event::Left(320, 112)), 0);
    shot_at(&g, &assets, "os_spy_person", (320, 112));
    // rules-55 §15: with Warnungen on and Runde bestätigen off, ending the turn without a branch visit warns (0xC0324)
    let cfg = g.cfg.end;
    (g.cfg.end, g.unvisited) = (0x10, true); // as at a turn start (earlier steps opened a branch)
    assert!(matches!(g.end_turn_dialog(&assets), Some(Popup::Choice { .. })));
    g.popups.clear();
    g.room = None;
    g.popups.extend(g.end_turn_dialog(&assets));
    shot_at(&g, &assets, "os_not_visited", (320, 300));
    g.popups.clear();
    let b = (0..mad_sim::state::CITIES).find_map(|c| g.st.branch_at(g.me().unwrap(), c)).unwrap();
    g.act_keep(Action::Branch(b), &mut ctx);
    assert!(g.end_turn_dialog(&assets).is_none());
    (g.cfg.end, g.branch) = (cfg, None);
    // Kirchgang: Spenden, then its first bullet, on a freshly loaded game
    // (capture 2026-11-16; the price standing(p, 40) is drawn at the turn start: 267 and 334 in two runs)
    {
        let mut g = Game::start(&assets, State::from_game_dat(&data, 1).unwrap());
        g.popups.clear();
        g.room = Some(Room::Kirchgang);
        for (k, at) in [(267, 345), (161, 256)].into_iter().enumerate() {
            g.update(&mut ctx, &input(Event::Left(at.0, at.1)), 0);
            shot_at(&g, &assets, &format!("os_alms{k}"), at);
        }
    }
    // Kirchgang: Kerzen stiften, then "Ja." on a fresh game (capture 2026-11-16)
    {
        let mut g = Game::start(&assets, State::from_game_dat(&data, 1).unwrap());
        g.popups.clear();
        g.room = Some(Room::Kirchgang);
        g.update(&mut ctx, &input(Event::Left(510, 330)), 0);
        if let Some(w) = g.popups.front().and_then(|p| p.window(&assets, &[])) {
            let it = w.item_rect(0);
            g.update(&mut ctx, &input(Event::Left(it.x + 9, it.y + 12)), 0);
            shot_at(&g, &assets, "os_candles1", (it.x + 9, it.y + 12));
        }
    }
    // Kirchgang: Beten and the confessional (Ablass) (capture 2026-11-16)
    for (name, at) in [("os_pray", (100, 260)), ("os_ablass", (380, 320))] {
        g.popups.clear();
        g.room = Some(Room::Kirchgang);
        g.update(&mut ctx, &input(Event::Left(at.0, at.1)), 0);
        shot_at(&g, &assets, name, at);
    }
    g.popups.clear();
    g.room = None;
    // banner gold display (capture 2026-11-16)
    g.popups.clear();
    g.room = None;
    g.update(&mut ctx, &input(Event::Left(70, 22)), 0);
    shot_at(&g, &assets, "os_gold", (70, 22));
    for (k, at) in [(491, 145), (320, 112)].into_iter().enumerate() {
        g.update(&mut ctx, &input(Event::Left(at.0, at.1)), 0);
        shot_at(&g, &assets, &format!("os_bribe{k}"), at);
    }
    // Kontor window spot "Geld zum Fenster hinauswerfen" (capture 2026-11-16)
    g.popups.clear();
    g.room = None;
    g.update(&mut ctx, &input(Event::Left(607, 257)), 0);
    shot_at(&g, &assets, "os_giveup", (607, 257));
    // Sabotage: Fürstenbrück on the small map, then Richter Gunther (capture 2026-11-16), on a freshly loaded game;
    // the price draws the RNG (rules-04 §2) and differs between runs of the original too (350, 370)
    {
        let mut g = Game::start(&assets, State::from_game_dat(&data, 1).unwrap());
        g.popups.clear();
        g.room = Some(Room::Hinterzimmer);
        for (k, at) in [(51, 233), (342, 221), (320, 215)].into_iter().enumerate() {
            g.update(&mut ctx, &input(Event::Left(at.0, at.1)), 0);
            shot_at(&g, &assets, &format!("os_sab{k}"), at);
        }
    }
    // Erpressung against Bergenhöh's Bürgermeister without evidence: 0xBC698 (rules-04 §5.2)
    g.popups.clear();
    g.room = Some(Room::Hinterzimmer);
    for at in [(180, 445), (491, 145), (320, 112)] {
        g.update(&mut ctx, &input(Event::Left(at.0, at.1)), 0);
    }
    shot_at(&g, &assets, "os_blackmail", (320, 112));
    // Anschwärzen: victim Vogt Benno (Bergenhöh), listener Kanzler Arnd (capture 2026-11-16)
    g.popups.clear();
    g.room = Some(Room::Hinterzimmer);
    for (k, at) in [(199, 351), (491, 145), (320, 112), (320, 186)].into_iter().enumerate() {
        g.update(&mut ctx, &input(Event::Left(at.0, at.1)), 0);
        shot_at(&g, &assets, &format!("os_denounce{k}"), at);
    }
    // formats §8.7: after a click the highlight stays off until the hovered index changes
    assert!(g.hover.off);
    g.update(&mut ctx, &crate::input::Input { mouse: (5, 5), ..Default::default() }, 0);
    assert!(!g.hover.off);
    // Fürstenbrück's Lager icon without the cash (capture 2026-11-16)
    g.popups.clear();
    g.room = Some(Room::Handel);
    g.update(&mut ctx, &input(Event::Left(333, 186)), 0);
    g.update(&mut ctx, &input(Event::Left(133, 365)), 0);
    shot_at(&g, &assets, "os_lager_nocash", (133, 365));
    // city info of anna's only branch city: the 0xBE4D4 line instead of a close item (rules-23 §7.1)
    g.popups.clear();
    g.room = Some(Room::Handel);
    if let Some(hs) = g.room_def(&assets, Room::Handel).hots.into_iter().find(|hs| matches!(hs.act, Action::Open(Menu::City(c)) if g.st.branch_at(g.me().unwrap(), c as usize).is_some())) {
        let pos = (hs.rect[0] + hs.rect[2] / 2, hs.rect[1] + hs.rect[3] / 2);
        eprintln!("OWN CITY at {pos:?}");
        g.update(&mut ctx, &input(Event::Left(pos.0, pos.1)), 0);
        shot_at(&g, &assets, "os_city_own", pos);
    }
    // Löhne (rules-54): the stacks are pictures, the percentage is a spinner (live: a stack click does nothing)
    g.popups.clear();
    g.room = Some(Room::Bezahlung);
    let pay = |g: &Game| g.st.persons[g.me().unwrap()].pay_workers();
    let before = pay(&g);
    g.wage_click(&assets, (270, 250));
    assert_eq!(pay(&g), before);
    let it = Game::wage_pct(&assets, 100, false).items[0];
    let (x0, y0) = (270 - 62 + it.x, 396 + it.y);
    g.wage_click(&assets, (x0 + it.w - 2, y0 + it.h - 2));
    assert_eq!(pay(&g), 98, "units digit down: −1, then even");
    g.wage_click(&assets, (x0 + 2, y0 + 2));
    assert_eq!(pay(&g), 150, "hundreds up, clamped");
    // the plus/minus pointer by half over a percentage (live 2026-12-14, `longrun/live-2026-12/spin-*.png`)
    let cur = |m| g.draw(&mut crate::gfx::Frame::new(assets.palette), &assets, m);
    assert!(matches!((cur((x0 + 2, y0 + 2)), cur((x0 + 2, y0 + it.h - 2)), cur((270, 250))), (Some(Cursor::Plus), Some(Cursor::Minus), Some(Cursor::Arrow))));
    shot_at(&g, &assets, "os_wages150", (x0 + 2, y0 + 2));
    g.sim(&assets, Command::SetPay { which: 1, pct: 94 });
    shot_at(&g, &assets, "os_wages94", (284, 418));
    g.sim(&assets, Command::SetPay { which: 1, pct: before });
    // Kreditbuch with the loan the capture took: Ratsherr Ingo, 391 Taler at 22 % until 1609 (2026-11-16)
    let h = g.me().unwrap();
    if let Some(ingo) = (0..mad_sim::state::PERSONS).find(|&p| g.st.persons[p].used() && g.st.persons[p].has_office() && g.first_name(p) == "Ingo") {
        let saved = (g.st.heap.clone(), g.st.persons[h].cash());
        let r = g.st.heap.alloc(56, h as u8, mad_sim::state::NONE, 9).unwrap();
        g.st.heap.recs[r][4] = ingo as u8;
        mad_sim::heap::w32(&mut g.st.heap.recs[r], 5, 391);
        g.st.heap.recs[r][9] = 22;
        g.st.persons[h].set_cash_raw(1141);
        g.popups.clear();
        g.room = Some(Room::Kreditbuch);
        shot_at(&g, &assets, "os_kreditbuch", (100, 180));
        g.st.heap = saved.0;
        g.st.persons[h].set_cash_raw(saved.1);
    }
    // Spielstand: a click on each row's gem (capture 2026-11-16)
    for (name, at) in [("os_score1", (60, 236)), ("os_score2", (60, 260))] {
        g.popups.clear();
        g.room = None;
        g.update(&mut ctx, &input(Event::Left(200, 225)), 0);
        g.update(&mut ctx, &input(Event::Left(at.0, at.1)), 0);
        shot_at(&g, &assets, name, at);
    }
}

/// Closing the window saves slot 5 and CONFIG.DAT; an unreadable save does not end the running game; an inert gem
/// keeps its window.
#[test]
fn real_close_load_inert() {
    use crate::screens::Screen;
    let Some(assets) = test_assets() else { return };
    let mut g = Game::start(&assets, State::new_game(9, 3, &[mad_sim::world::HumanSetup::test(4)]).unwrap());
    g.on_close(&assets);
    assert!(assets.user_saves.join("GAME5.DAT").is_file());
    std::fs::write(assets.user_saves.join("GAME3.DAT"), b"broken").unwrap();
    g.popups.clear();
    let mut audio = crate::audio::Audio::new(false);
    let mut ctx = ctx_for(&assets, &mut audio);
    assert!(matches!(g.act(Action::Load(3), &mut ctx), Next::Stay));
    assert!(matches!(g.popups.front(), Some(Popup::Choice { src, .. }) if plain(src).contains("GAME3.DAT")));
    assert!(matches!(g.act(Action::Inert, &mut ctx), Next::Stay) && g.popups.len() == 1);
    std::fs::remove_dir_all(&assets.user_saves).ok();
}

/// Ours (Extras "Spielstand-Vorschau"): off, a save leaves no sidecar; on, every save (manual, autosave, history)
/// gets one, the save's bytes are the same, overwriting and pruning keep the sidecars in step. Screenshots of the
/// save and load menus with the pointer on a slot.
#[test]
fn real_save_previews() {
    let Some(assets) = test_assets() else { return };
    let mut audio = crate::audio::Audio::new(false);
    let mut ctx = ctx_for(&assets, &mut audio);
    let ps = [mad_sim::world::HumanSetup { name: "Hinz".into(), ..mad_sim::world::HumanSetup::test(3) }, mad_sim::world::HumanSetup { name: "Kunz".into(), hotkey: b'b', ..mad_sim::world::HumanSetup::test(4) }];
    let mut g = Game::start(&assets, State::new_game(3, 3, &ps).unwrap());
    g.popups.clear();
    let save = |k: u8| assets.user_saves.join(format!("GAME{k}.DAT"));
    let side = |k: u8| crate::preview::sidecar(&save(k));
    let mut frame = crate::gfx::Frame::new(assets.palette);
    g.draw(&mut frame, &assets, (320, 240));
    assert!(g.view.borrow().is_none(), "a picture kept with the option off");
    g.act(Action::Save(1), &mut ctx);
    let off = std::fs::read(save(1)).unwrap();
    assert!(!side(1).exists(), "a sidecar with the option off");
    g.open(&assets, Menu::Load);
    assert!(g.previews.is_empty());
    g.popups.clear();

    assets.prefs.borrow_mut().save_preview = true;
    g.draw(&mut frame, &assets, (320, 240));
    assert!(g.view.borrow().is_some());
    // the Spieloptionen room is not what a save shows
    g.room = Some(Room::Optionen);
    *g.view.borrow_mut() = None;
    g.draw(&mut frame, &assets, (320, 240));
    assert!(g.view.borrow().is_none());
    g.room = None;
    g.draw(&mut frame, &assets, (320, 240));
    g.popups.clear();
    // slot 4 with a long typed name, cut beside the preview
    std::fs::write(assets.user_saves.join("GAME3.NAM"), b"Mein allerallerl\x84ngster Stand").unwrap();
    for k in [1, 2, 3] {
        g.act(Action::Save(k), &mut ctx);
        g.popups.clear();
    }
    assert_eq!(std::fs::read(save(1)).unwrap(), off, "the save's bytes changed with the option on");
    let p = crate::preview::read(&save(1)).unwrap();
    assert_eq!((p.year, p.houses.as_slice()), (1600, &["Hinz".to_string(), "Kunz".to_string()][..]));
    assert!(p.saved.is_some() && p.thumb.as_deref() == g.view.borrow().as_deref());
    // the menus: slot 2 under the pointer
    for (m, name) in [(Menu::Save, "preview_save"), (Menu::Load, "preview_load")] {
        g.open(&assets, m);
        assert_eq!(g.previews.len(), 5);
        assert!(g.previews[1].is_some() && g.previews[0].is_none());
        let r = g.popups.front().unwrap().window(&assets, &[]).unwrap().item_rect(1);
        shot_at(&g, &assets, name, (r.x + 40, r.y + 4));
        g.popups.clear();
    }
    // a slot being named shows its preview too
    g.act(Action::SaveName(2), &mut ctx);
    g.entry.buf = b"Neuer Name".to_vec();
    g.reopen(&assets, Menu::Save);
    shot_at(&g, &assets, "preview_naming", (630, 470));
    g.popups.clear();
    g.save_edit = None;
    // overwritten with the option off: the old sidecar goes
    assets.prefs.borrow_mut().save_preview = false;
    g.act(Action::Save(2), &mut ctx);
    g.popups.clear();
    assert!(!side(2).exists() && side(1).exists());
    // the year-end autosave and the history save
    {
        let mut p = assets.prefs.borrow_mut();
        (p.save_preview, p.autosave_years, p.history) = (true, 1, 1);
    }
    for y in [1601, 1602] {
        g.st.year = y;
        g.report(&assets, vec![SimEvent::YearEnd { year: y - 1 }], vec![]);
        g.popups.clear();
    }
    assert!(side(5).exists());
    let hist = |y: u16| crate::preview::sidecar(&assets.history_dir().join(format!("{y}.DAT")));
    assert!(hist(1602).exists() && !hist(1601).exists(), "the pruned history save's sidecar stayed");
    assert_eq!(crate::preview::read(&assets.history_dir().join("1602.DAT")).unwrap().year, 1602);
    std::fs::remove_dir_all(&assets.user_saves).ok();
}
