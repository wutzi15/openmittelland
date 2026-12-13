use super::*;

/// Ours: the ledger pages, the price table, the warnings and the production help (all behind their options),
/// the ledger's recording from the sim events, and the Kontor keys only with the option on.
#[test]
fn real_extras_windows() {
    let Some(assets) = test_assets() else { return };
    let mut g = Game::start(&assets, State::new_game(3, 3, &[mad_sim::world::HumanSetup::test(3)]).unwrap());
    g.popups.clear();
    let h = g.me().unwrap();
    let b = g.st.branch_at(h, 3).unwrap();
    let loc = g.st.props[b].loc();
    let mut audio = crate::audio::Audio::new(false);
    let mut ctx = ctx_for(&assets, &mut audio);
    // the keys do nothing while the options are off
    g.update(&mut ctx, &Input { events: vec![Event::Key(Key::Char(b'b')), Event::Key(Key::Char(b'p'))], ..Default::default() }, 0);
    assert!(g.popups.is_empty());
    {
        let mut p = assets.prefs.borrow_mut();
        (p.ledger, p.price_table, p.warnings, p.production_help) = (true, true, true, true);
    }
    // a turn end's costs and the next turn start's sales make the year's line
    let sold = SimEvent::Sold { branch: b as u8, good: 0, city: 0, qty: 10, revenue: 300 };
    g.report(&assets, vec![SimEvent::BranchCosts { branch: b as u8, wages: 100, means: 50, transport: 0 }], vec![]);
    g.report(&assets, vec![SimEvent::TurnStart { person: h as u8, year: 1601 }, sold], vec![]);
    assert_eq!(g.ledger.last().map(|y| (y.year, y.branches.clone())), Some((1600, vec![(loc, 300, 150)])));
    g.popups.clear();
    for (year, worth, cash) in [(1601, 12_500, 900), (1602, 9_800, -400), (1603, 21_000, 3_100)] {
        g.ledger.push(LedgerYear { person: h as u8, year, worth, cash, branches: vec![(loc, worth / 10, worth / 20), (0, 500, 900)] });
    }
    g.update(&mut ctx, &Input { events: vec![Event::Key(Key::Char(b'b'))], ..Default::default() }, 0);
    assert!(matches!(g.popups.front(), Some(Popup::Choice { menu: Some(Menu::Ledger(0)), .. })));
    shot(&g, &assets, "ledger0");
    g.popups.clear();
    g.open(&assets, Menu::Ledger(1));
    shot(&g, &assets, "ledger1");
    g.popups.clear();
    g.update(&mut ctx, &Input { events: vec![Event::Key(Key::Char(b'p'))], ..Default::default() }, 0);
    assert!(matches!(g.popups.front(), Some(Popup::Choice { menu: Some(Menu::Prices), .. })));
    shot(&g, &assets, "prices");
    g.popups.clear();
    // warnings: nothing while solvent (the uncle's 802 Taler order exceeds the 750 start cash: a warning);
    // then a loan due this year, orders over the cash and a seizure ahead
    assert!(g.warnings(&assets, h).is_some());
    g.st.persons[h].set_cash_raw(5000);
    assert!(g.warnings(&assets, h).is_none());
    let i = g.st.heap.alloc(56, h as u8, mad_sim::state::NONE, 1).unwrap();
    g.st.heap.recs[i][4] = 20;
    mad_sim::heap::w32(&mut g.st.heap.recs[i], 5, 4000);
    g.st.persons[h].set_cash_raw(-3000);
    let w = g.warnings(&assets, h).expect("warnings");
    g.popups.push_back(w);
    shot(&g, &assets, "warnings");
    g.popups.clear();
    // the same warnings ask before the turn ends (a branch bought during the turn; playtest)
    let Some(p @ Popup::Choice { .. }) = g.end_turn_dialog(&assets) else { panic!("the end-turn warning") };
    g.popups.push_back(p);
    shot(&g, &assets, "end_turn_warning");
    g.popups.clear();
    // production help on the branch screen
    g.st.persons[h].set_cash_raw(750);
    g.branch = Some(b);
    shot(&g, &assets, "branch_help");
    g.update(&mut ctx, &Input { events: vec![Event::Key(Key::Char(b'h'))], ..Default::default() }, 0);
    assert!(matches!(g.popups.front(), Some(Popup::Choice { menu: Some(Menu::ProdHelp(_)), .. })));
    shot(&g, &assets, "prodhelp");
    g.popups.clear();
    // playtest: a big order of a good with a long means name; the window grows with the wrapped lines
    let k = (0..4).find(|&k| g.st.props[b].order(k)[0] == mad_sim::economy::ORDER_PRODUCE).unwrap_or(0);
    let mut o = g.st.props[b].order(k);
    (o[0], o[3], o[4], o[5]) = (mad_sim::economy::ORDER_PRODUCE, 13, 36, 4);
    g.st.props[b].set_order(k, o);
    g.open(&assets, Menu::ProdHelp(b));
    let Some(p @ Popup::Choice { rect, .. }) = g.popups.front() else { panic!("the help") };
    assert!(p.window(&assets, &[]).unwrap().laid.height <= rect[3] - 2 * text::INSET, "the text fits");
    shot(&g, &assets, "prodhelp_big");
    g.popups.clear();
    assets.prefs.borrow_mut().production_help = false;
    g.update(&mut ctx, &Input { events: vec![Event::Key(Key::Char(b'h'))], ..Default::default() }, 0);
    assert!(g.popups.is_empty());
}

/// Ours: the Extras window (modern options) and one toggle written to prefs.txt.
#[test]
fn real_extras_window() {
    let Some(assets) = test_assets() else { return };
    let mut g = Game::start(&assets, State::new_game(9, 3, &[mad_sim::world::HumanSetup::test(4)]).unwrap());
    g.popups.clear();
    g.seed = Some(1234);
    // Tab opens it from the Kontor
    let mut audio = crate::audio::Audio::new(false);
    let mut ctx = ctx_for(&assets, &mut audio);
    let mut input = crate::input::Input::default();
    input.events.push(Event::Key(Key::Tab));
    g.update(&mut ctx, &input, 10);
    assert!(g.popups.iter().any(|p| matches!(p, Popup::Choice { menu: Some(Menu::Extras(0)), .. })));
    g.popups.clear();
    g.open(&assets, Menu::Extras(0));
    shot(&g, &assets, "extras");
    g.popups.clear();
    g.open(&assets, Menu::Extras(1));
    shot(&g, &assets, "extras1");
    assert!(g.st.house == mad_sim::state::House::default());
}

/// Ours (prefs `event_log`, `order_copy`, `confirmations`): off, nothing is collected and the keys and actions
/// behave as before; on, the Chronik holds the report lines of turn-end and year-end windows (key L shows them
/// newest first), C/E copy a branch's orders through the sim, and a plot asks Ja/Nein first.
#[test]
fn real_extras_log_orders_confirm() {
    let Some(assets) = test_assets() else { return };
    let mut audio = crate::audio::Audio::new(false);
    let mut ctx = ctx_for(&assets, &mut audio);
    let mut g = Game::start(&assets, State::new_game(3, 3, &[mad_sim::world::HumanSetup::test(3)]).unwrap());
    g.popups.clear();
    let h = g.me().unwrap();
    let key = |g: &mut Game, ctx: &mut Ctx, c: u8| g.update(ctx, &Input { events: vec![Event::Key(Key::Char(c))], ..Default::default() }, 0);
    let fine = |n: i32| SimEvent::Fine { person: h as u8, amount: n };
    // off: no log, no key
    g.report(&assets, vec![fine(100)], vec![]);
    g.popups.clear();
    key(&mut g, &mut ctx, b'l');
    assert!(g.log.is_empty() && g.popups.is_empty());
    {
        let mut p = assets.prefs.borrow_mut();
        (p.event_log, p.order_copy, p.confirmations) = (true, true, true);
    }
    // a turn-end window and a year-end window, then a continued window: only its new lines are logged
    g.report(&assets, vec![fine(120), SimEvent::YearEnd { year: 1600 }, fine(130)], vec![]);
    g.popups.clear();
    g.turn_end.window = vec!["Ihr zahlt Eure jährliche Geldstrafe von 120 Talern.".into()];
    g.report(&assets, vec![fine(140)], vec![]);
    g.popups.clear();
    let amounts: Vec<String> = g.log.iter().map(|(_, l)| l.split(" von ").nth(1).unwrap_or(l).to_string()).collect();
    assert_eq!(amounts, ["120 Talern.", "130 Talern.", "140 Talern."], "{:?}", g.log);
    for n in 0..30 {
        g.log.push((1601 + n / 10, format!("Eintrag {n}: {}", "lange Zeile ".repeat(n as usize % 4 + 1))));
    }
    key(&mut g, &mut ctx, b'l');
    assert!(matches!(g.popups.front(), Some(Popup::Choice { menu: Some(Menu::Log(0)), .. })));
    shot(&g, &assets, "log0");
    let pages = g.log_pages(&assets);
    assert!(pages.len() > 1 && pages[0].start == 0 && pages.last().unwrap().end == g.log.len());
    g.popups.clear();
    g.open(&assets, Menu::Log(1));
    shot(&g, &assets, "log1");
    g.popups.clear();
    // long words wrap early: every page still fits its window with the page links
    for n in 0..40 {
        g.log.push((1604, format!("Eintrag {n}: {}", "Handelsniederlassungen Ab ".repeat(n as usize % 7 + 1))));
    }
    for k in 0..g.log_pages(&assets).len() {
        g.open(&assets, Menu::Log(k as u16));
        let h = g.popups.front().unwrap().window(&assets, &[]).unwrap().laid.height;
        assert!(h <= 420 - crate::text::INSET, "page {k}: {h}");
        if k == 0 {
            shot(&g, &assets, "log_long");
        }
        g.popups.clear();
    }
    // orders: the uncle's production order copied, pasted into another branch (or the same one, cleared)
    let b = g.st.branch_at(h, 3).unwrap();
    let b2 = g.st.props_of(h, mad_sim::state::KIND_BRANCH).find(|&p| p != b).unwrap_or(b);
    g.branch = Some(b);
    key(&mut g, &mut ctx, b'c');
    let clip = g.clip.expect("copied");
    assert_eq!(clip[0][0], 1);
    g.popups.clear();
    if b2 == b {
        g.sim(&assets, Command::SetOrder { branch: b as u8, slot: 0, order: [0; 8] });
    }
    g.branch = Some(b2);
    key(&mut g, &mut ctx, b'E');
    let pasted = g.st.props[b2].order(0);
    assert_eq!(pasted[..7], clip[0][..7]);
    assert!(matches!(pasted[7], mad_sim::economy::ST_POSSIBLE | mad_sim::economy::ST_IMPOSSIBLE), "the sim sets the status");
    shot(&g, &assets, "orders_pasted");
    g.branch = None;
    g.popups.clear();
    // confirmations: the bribe waits for Ja; Nein leaves the cash alone
    let v = (0..mad_sim::state::PERSONS).find(|&i| g.st.persons[i].used() && !g.st.persons[i].human() && g.st.persons[i].has_office()).unwrap() as u8;
    g.st.persons[h].set_cash_raw(0);
    g.act(Action::Sim(Command::Bribe { target: v, amount: 0 }, None), &mut ctx);
    let Some(Popup::Choice { src, acts, .. }) = g.popups.front() else { panic!("question") };
    assert!(String::from_utf8_lossy(src).contains("bestechen") && matches!(acts[0], Action::Sure(_)) && g.popups.len() == 1);
    shot(&g, &assets, "confirm_bribe");
    let yes = acts[0].clone();
    g.act(Action::Close, &mut ctx);
    assert!(g.popups.is_empty());
    g.act(yes, &mut ctx);
    assert!(g.popups.iter().any(|p| matches!(p, Popup::Choice { src, .. } if String::from_utf8_lossy(src).contains("Geldbeutel"))), "the bribe ran");
    g.popups.clear();
    {
        let mut p = assets.prefs.borrow_mut();
        (p.event_log, p.order_copy, p.confirmations) = (false, false, false);
    }
    g.act(Action::Sim(Command::Bribe { target: v, amount: 0 }, None), &mut ctx);
    assert!(g.popups.iter().any(|p| matches!(p, Popup::Choice { src, .. } if String::from_utf8_lossy(src).contains("Geldbeutel"))), "off: no question");
}
