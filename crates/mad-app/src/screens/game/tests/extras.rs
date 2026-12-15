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
    let Some(p @ Popup::Choice { rect, src, .. }) = g.popups.front() else { panic!() };
    let lh = p.window(&assets, &[]).unwrap().laid.height;
    assert!(plain(src).contains("niedrigster") && lh <= rect[3] - 2 * text::INSET, "the legend fits: {lh}");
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

/// Ours (prefs `midi_music`): switched on without a SoundFont, the Extras page says the soundtrack plays and
/// where the SoundFont goes; switched off, the line is gone.
#[test]
fn real_extras_missing_soundfont() {
    let Some(assets) = test_assets() else { return };
    let mut g = Game::start(&assets, State::new_game(9, 3, &[mad_sim::world::HumanSetup::test(4)]).unwrap());
    g.popups.clear();
    let mut audio = crate::audio::Audio::new(false);
    audio.set_midi(crate::midi::Midi::new(assets.root.join("MIDSONGS"), None));
    let mut ctx = ctx_for(&assets, &mut audio);
    let src = |g: &Game| match g.popups.front() { Some(p @ Popup::Choice { src, rect, .. }) => (String::from_utf8_lossy(src).into_owned(), (p.window(&assets, &[]).unwrap().laid.height, rect[3] - 2 * text::INSET)), _ => panic!("the page") };
    g.act_keep(Action::Opt(Opt::Pref(Pref::MidiMusic), Menu::Extras(0)), &mut ctx);
    shot(&g, &assets, "extras_no_soundfont");
    let (s, fits) = src(&g);
    assert!(s.contains("Keine SoundFont:") && s.contains("soundfont.sf2") && fits.0 <= fits.1, "{s} {fits:?}");
    g.popups.clear();
    // a file that is no SoundFont: its load error in short
    let bad = assets.user_saves.join("bad.sf2");
    std::fs::write(&bad, b"no soundfont").unwrap();
    let mut m = crate::midi::Midi::new(assets.root.join("MIDSONGS"), Some(bad));
    assert!(m.source(1).is_none());
    g.midi_problem = m.problem().map(|e| e.map(str::to_string));
    g.open(&assets, Menu::Extras(0));
    shot(&g, &assets, "extras_bad_soundfont");
    let (s, fits) = src(&g);
    assert!(s.contains("SoundFont unlesbar") && fits.0 <= fits.1, "{s} {fits:?}");
    g.popups.clear();
    g.act_keep(Action::Opt(Opt::Pref(Pref::MidiMusic), Menu::Extras(0)), &mut ctx);
    assert!(!src(&g).0.contains("SoundFont"));
    let _ = std::fs::remove_dir_all(&assets.user_saves);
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

/// Ours (prefs `auto_heir`, `slippage`, `rival_traders`, `late_sinks`, `cost_guard`, `loan_summary`,
/// `report_header`): all off, nothing shows and `State::house` is the original's; a toggle reaches the sim at once.
/// On: the endowment in the city window (question, report line, refusal), the revenue quote on the branch screen,
/// the question before a purchase into the red and the red costs, the Kreditbuch summary, the hot-seat header.
#[test]
fn real_extras_house_rules_and_guards() {
    let Some(assets) = test_assets() else { return };
    let mut audio = crate::audio::Audio::new(false);
    let mut ctx = ctx_for(&assets, &mut audio);
    let ps = [mad_sim::world::HumanSetup { name: "Hinz".into(), ..mad_sim::world::HumanSetup::test(3) }, mad_sim::world::HumanSetup { name: "Kunz".into(), hotkey: b'b', ..mad_sim::world::HumanSetup::test(4) }];
    let mut g = Game::start(&assets, State::new_game(3, 3, &ps).unwrap());
    g.popups.clear();
    let h = g.me().unwrap();
    let b = g.st.props_of(h, mad_sim::state::KIND_BRANCH).next().unwrap();
    let c = g.st.props[b].loc();
    // the front window's text, its item labels after it
    let front = |g: &Game| match g.popups.front() { Some(Popup::Choice { src, items, .. }) => format!("{} {}", plain(src), items.iter().map(|i| plain(i)).collect::<Vec<_>>().join(" ")), Some(Popup::Report(l)) => l.join(" "), _ => String::new() };
    // off: no endowment item, no question, no summary, no header
    g.open(&assets, Menu::City(c));
    assert!(!front(&g).contains("stiften"));
    g.popups.clear();
    g.st.persons[h].set_cash_raw(0);
    let build = Action::Sim(Command::BuildTransporters { branch: b as u8, t: 0, n: 1 }, None);
    assert!(g.cost_guard(&assets, &build).is_none() && g.loan_summary(&assets).is_none() && g.report_header(&assets).is_none());
    // the three pages; a house rule toggled there reaches the sim and prefs.txt, nothing else
    {
        let mut p = assets.prefs.borrow_mut();
        (p.ledger, p.price_table, p.event_log) = (true, true, true);
    }
    g.seed = Some(1234);
    for page in 0..3 {
        g.open(&assets, Menu::Extras(page));
        let Some(p @ Popup::Choice { rect, .. }) = g.popups.front() else { panic!("the page") };
        let lh = p.window(&assets, &[]).unwrap().laid.height;
        assert!(lh <= rect[3] - 2 * text::INSET, "page {page} fits: {lh}");
        shot(&g, &assets, &format!("extras_page{page}"));
        g.popups.clear();
    }
    // the Kostenwarnung tooltip: title and two lines
    assets.prefs.borrow_mut().tooltips = true;
    g.open(&assets, Menu::Extras(1));
    assert_eq!(g.popups.len(), 1);
    let r = g.popups.front().unwrap().window(&assets, &[]).unwrap().item_rect(2);
    let at = (r.x + 2, r.y + 2);
    g.tip = Rest { at, ms: tips::TIP_MS };
    let tip = g.tooltip(&assets, at).unwrap();
    assert!(tip.starts_with("Kostenwarnung") && tip.lines().count() == 3, "{tip}");
    shot_at(&g, &assets, "cost_guard_tip", at);
    g.popups.clear();
    {
        let mut p = assets.prefs.borrow_mut();
        (p.ledger, p.price_table, p.event_log, p.tooltips) = (false, false, false, false);
    }
    for k in [Pref::AutoHeir, Pref::Slippage, Pref::RivalTraders, Pref::LateSinks, Pref::AutoRepair, Pref::Reactivate, Pref::CostGuard, Pref::LoanSummary, Pref::ReportHeader] {
        g.act_keep(Action::Opt(Opt::Pref(k), Menu::Extras(2)), &mut ctx);
        g.popups.clear();
    }
    let on = mad_sim::state::House { auto_heir: true, slippage: true, rival_traders: true, late_sinks: true, auto_repair: true, reactivate: true, ..Default::default() };
    assert!(g.st.house == on && crate::prefs::Prefs::load(&assets.user_saves) == *assets.prefs.borrow());
    g.open(&assets, Menu::Extras(2));
    shot_at(&g, &assets, "extras_page2_on", (200, 232));
    g.popups.clear();
    // the house rules are no part of a save
    assert!(State::from_game_dat(&g.st.to_game_dat(), 1).unwrap().house == mad_sim::state::House::default());

    // the endowment: too dear, then asked, paid and reported
    let cost = g.st.endow_cost(c as usize);
    g.open(&assets, Menu::City(c));
    assert!(front(&g).contains(&format!("Bauwerk für {} Taler stiften", dotted(cost))), "{}", front(&g));
    let Some(Popup::Choice { acts, .. }) = g.popups.front() else { panic!() };
    let poor = acts.last().unwrap().clone();
    assert!(matches!(poor, Action::Boxed(..)));
    g.act(poor, &mut ctx);
    assert!(front(&g).contains("So viel habt Ihr nicht"));
    shot(&g, &assets, "endow_refused");
    g.popups.clear();
    g.st.persons[h].set_cash_raw(cost + 100);
    g.open(&assets, Menu::City(c));
    shot(&g, &assets, "endow_city");
    // the only branch: the endowment half a line under the Lager text, inside the frame; none under siege
    let Some(p @ Popup::Choice { rect, .. }) = g.popups.front() else { panic!() };
    assert!(p.window(&assets, &[]).unwrap().laid.height <= rect[3] - text::INSET);
    g.st.cities[c as usize].set_siege(1);
    g.popups.clear();
    g.open(&assets, Menu::City(c));
    let Some(p @ Popup::Choice { rect, .. }) = g.popups.front() else { panic!() };
    assert!(!front(&g).contains("stiften") && p.window(&assets, &[]).unwrap().laid.height <= rect[3] - text::INSET);
    shot(&g, &assets, "endow_city_siege");
    g.st.cities[c as usize].set_siege(0);
    g.popups.clear();
    // with a second branch the Lager line is the close item: both lines stand in the window
    let other = (0..10u8).find(|&x| x != c && g.st.rights_holder(x as usize).is_none()).unwrap();
    g.popups.clear();
    g.st.persons[h].set_cash_raw(1_000_000);
    g.sim(&assets, Command::BuyBranch { city: other });
    g.st.persons[h].set_cash_raw(cost + 100);
    g.popups.clear();
    g.open(&assets, Menu::City(c));
    let Some(p @ Popup::Choice { rect, acts, .. }) = g.popups.front() else { panic!() };
    assert!(acts.len() == 2 && p.window(&assets, &[]).unwrap().laid.height <= rect[3] - 2 * text::INSET);
    shot(&g, &assets, "endow_city2");
    let Some(Popup::Choice { acts, .. }) = g.popups.front() else { panic!() };
    g.act(acts.last().unwrap().clone(), &mut ctx);
    assert!(front(&g).contains("stiften?"));
    shot(&g, &assets, "endow_ask");
    let Some(Popup::Choice { acts, .. }) = g.popups.front() else { panic!() };
    let wealth = g.st.cities[c as usize].wealth();
    g.act(acts[0].clone(), &mut ctx);
    assert_eq!((g.st.persons[h].cash(), g.st.cities[c as usize].wealth()), (100, wealth + 5));
    assert!(g.popups.iter().any(|p| matches!(p, Popup::Report(l) if l.len() == 1 && l[0].contains("Ihr stiftet der Stadt"))));
    g.popups.retain(|p| matches!(p, Popup::Report(_)));
    shot(&g, &assets, "endow_report");
    g.popups.clear();

    // slippage: the quote for the good under the pointer, the warehouse and "Alles verkaufen"
    let good = g.city_goods(b)[0] as usize;
    g.st.props[b].set_stock(good, 3000);
    let (rev, list) = g.sale_quote(b, Some(good));
    assert!(rev < list && rev == g.st.sale_revenue(c as usize, good, 3000, g.st.sale_bonus(h)));
    g.branch = Some(b);
    let (row, house) = g.goods_row(b);
    shot_at(&g, &assets, "slippage_quote", (row[0].1[0] + 10, row[0].1[1] + 10));
    assert_eq!(g.hover_quote(&assets, b, (house[0] + 5, house[1] + 5)), Some(format!("Erlös: {} (Liste {})", dotted(rev), dotted(list))));
    // a sell order's row quotes its quantity in its market
    let dest = (0..10u8).find(|&x| x != c).unwrap();
    let mut o = [0u8; 8];
    (o[0], o[1], o[3], o[4], o[6]) = (2, 200, good as u8, 2, dest);
    g.st.props[b].set_order(1, o);
    let (w, acts) = g.branch_window(&assets, b, &[]);
    let k = acts.iter().position(|a| matches!(a, Action::Step(Field::Order(_, 1, _), _))).unwrap();
    let r = w.item_rect(k);
    let there = g.st.sale_revenue(dest as usize, good, 200, 0);
    assert_eq!(g.hover_quote(&assets, b, (r.x + 2, r.y + 2)), Some(format!("Erlös: {} (Liste {})", dotted(there), dotted(200 * g.st.cities[dest as usize].price(good) as u32))));
    shot_at(&g, &assets, "slippage_order", (r.x + 2, r.y + 2));
    g.st.props[b].set_order(1, [0; 8]);
    g.branch = None;
    let Action::YesNo(q, ..) = g.sell_all_ask(&assets) else { panic!() };
    assert!(plain(&q).contains(&format!("Erlös: {} Taler", dotted(rev))), "{}", plain(&q));
    g.act(g.sell_all_ask(&assets), &mut ctx);
    shot(&g, &assets, "slippage_sell_all");
    g.popups.clear();
    g.act(Action::Sell(b, good as u8, 0), &mut ctx);
    assert_eq!(g.st.persons[h].cash(), 100 + rev as i32, "the quote is what the sale pays");
    g.popups.clear();
    g.st.house.slippage = false;
    assert!(g.hover_quote(&assets, b, (house[0] + 5, house[1] + 5)).is_none());

    // cost guard: a purchase into the red asks first, Nein leaves the cash, Ja buys; red costs on the panel
    g.st.persons[h].set_cash_raw(10);
    g.act(build.clone(), &mut ctx);
    assert!(front(&g).contains("Trotzdem kaufen?") && g.st.persons[h].cash() == 10, "{}", front(&g));
    assert!(front(&g).contains("geduldet"), "a tolerated overdraft: the mild text");
    shot(&g, &assets, "cost_guard_ask");
    // deep in the red: the seizure text
    g.popups.clear();
    let deep = -g.st.net_worth(h).max(0) / 20;
    g.st.persons[h].set_cash_raw(deep);
    g.act(build.clone(), &mut ctx);
    assert!(front(&g).contains("Pfändung"), "{}", front(&g));
    shot(&g, &assets, "cost_guard_seizure");
    // the last branch at stake (on a copy with the other branches freed)
    let saved = g.st.clone();
    for o in g.st.props_of(h, mad_sim::state::KIND_BRANCH).filter(|&o| o != b).collect::<Vec<_>>() {
        g.st.free_property(o);
    }
    g.popups.clear();
    g.st.persons[h].set_cash_raw(-50_000);
    g.act(build.clone(), &mut ctx);
    assert!(front(&g).contains("letzte Niederlassung"), "{}", front(&g));
    shot(&g, &assets, "cost_guard_last");
    g.st = saved;
    g.popups.clear();
    g.st.persons[h].set_cash_raw(10);
    g.act(build.clone(), &mut ctx);
    let Some(Popup::Choice { acts, .. }) = g.popups.front() else { panic!() };
    let yes = acts[0].clone();
    g.act(Action::Close, &mut ctx);
    assert!(g.popups.is_empty() && g.st.persons[h].cash() == 10);
    g.popups.push_front(Popup::Report(vec![]));
    g.act(yes, &mut ctx);
    assert!(g.st.persons[h].cash() < 0);
    g.popups.clear();
    g.st.persons[h].set_cash_raw(1_000_000);
    assert!(g.cost_guard(&assets, &build).is_none(), "affordable: no question");
    // the castle offer and the gift ask at their answers; declining does not
    g.turn_end.pending_cash = Some(3000);
    g.pending = Some(Pending { cmd: None, answers: vec![], ask: Ask::BuyCastle { prop: 0, price: 4000 } });
    assert!(g.cost_guard(&assets, &Action::Answer(0)).is_some() && g.cost_guard(&assets, &Action::Answer(1)).is_none());
    g.pending = Some(Pending { cmd: None, answers: vec![], ask: Ask::Gift { target: 0, prices: [100, 2000, 5000], names: [0; 3] } });
    assert_eq!([0, 1, 2, 3].map(|k| g.cost_guard(&assets, &Action::Answer(k)).is_some()), [false, false, true, false]);
    (g.pending, g.turn_end.pending_cash) = (None, None);
    g.st.persons[h].set_cash_raw(10);
    g.branch = Some(b);
    assert!(g.order_cost(b) > 10, "the uncle's order");
    shot(&g, &assets, "cost_guard_red");
    g.branch = None;

    // Kreditbuch: the summary in the banner
    let lender = (0..mad_sim::state::PERSONS).find(|&p| g.st.persons[p].used() && !g.st.persons[p].human()).unwrap() as u8;
    for (years, amount) in [(5u8, 12000u32), (2, 3000), (7, 450), (4, 80000)] {
        let i = g.st.heap.alloc(56, h as u8, 0xFF, years).unwrap();
        let r = &mut g.st.heap.recs[i];
        (r[4], r[9]) = (lender, 8);
        mad_sim::heap::w32(r, 5, amount);
    }
    assert_eq!(plain(&g.loan_summary(&assets).unwrap()).replace('\u{1}', ""), format!("Schulden 95.450, Zinsen 7.636, fällig {}", g.st.year + 2));
    g.room = Some(Room::Kreditbuch);
    shot(&g, &assets, "kreditbuch_summary");
    g.room = None;

    // hot seat: the turn-end window names its reader; one human alone gets no header
    let other = g.st.humans().find(|&p| p != h).unwrap();
    g.turn_of = Some(h);
    g.report(&assets, vec![SimEvent::Fine { person: h as u8, amount: 120 }], vec![]);
    assert!(matches!(g.popups.front(), Some(Popup::Report(l)) if l.len() == 1), "a report during the turn has no header");
    g.popups.clear();
    g.report(&assets, vec![SimEvent::Fine { person: h as u8, amount: 120 }, SimEvent::TurnStart { person: other as u8, year: 1600 }], vec![]);
    let Some(Popup::Report(l)) = g.popups.front() else { panic!() };
    assert!(l.len() == 2 && l[0].contains("Bericht f") && l[0].contains("Hinz"), "{l:?}");
    shot(&g, &assets, "report_header");
    g.popups.clear();
    mad_sim::family::person_clear(&mut g.st, other);
    assert!(g.report_header(&assets).is_none());
}
