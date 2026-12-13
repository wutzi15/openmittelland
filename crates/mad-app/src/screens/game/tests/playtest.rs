//! Ours: a harness playtest of the house rules and helper Extras, all on, through the real game screen: a trader
//! bot plays each human turn by the UI actions, answers the turn-end questions, and the run is repeated with single
//! rules off for comparison. Run on demand:
//! `MAD_SHOT_DIR=... cargo test -p mad-app real_extras_playtest -- --ignored --nocapture`.

use super::*;
use mad_sim::economy::{MEANS_COST, means_needed, production_order};
use mad_sim::state::{CITIES, GOODS, KIND_BRANCH};

/// The bot's answer: decline what costs, accept what is free (as the sim's playbot).
fn answer(q: &Ask, me: u8) -> u32 {
    match q {
        Ask::Vote { candidates, .. } => candidates.iter().position(|&c| c == me).unwrap_or(0) as u32,
        Ask::Gift { .. } | Ask::GiveUpCourtship { .. } | Ask::LoanOffer { .. } => 1,
        Ask::AttendAuction { .. } | Ask::BuyCastle { .. } | Ask::AcceptDuel { .. } | Ask::FencingLesson { .. } => 1,
        Ask::ContinueSiege { .. } | Ask::ResidenceSwap { .. } | Ask::Plot { .. } | Ask::CanonVeto { .. } | Ask::BlackmailCanon { .. } => 1,
        Ask::WeddingFeast { .. } => 4,
        Ask::PickDirector { candidates, .. } => candidates.len() as u32,
        Ask::Building { .. } => 5,
        Ask::Plea => 7,
        Ask::SiegeWon { .. } => 2,
        _ => 0,
    }
}

/// One run's figures: best human, richest computer, median merchant computer, sales % of list, endowments, guards.
type Row = (i32, i32, i32, i64, u32, u32);

#[derive(Default, Debug)]
struct Run {
    /// (year, human net worths, richest computer, median computer with a branch)
    years: Vec<(u16, Vec<i32>, i32, i32)>,
    sold_list: i64,
    sold_paid: i64,
    endowed: u32,
    guards: u32,
}

/// The bot's Kontor turn: sell every store, order the most profitable production, a new branch when rich,
/// an endowment when very rich, carts through the cost guard.
fn kontor_turn(g: &mut Game, assets: &Assets, ctx: &mut Ctx, run: &mut Run, shots: Option<&str>) {
    let Some(h) = g.me() else { return };
    for b in g.st.props_of(h, KIND_BRANCH).collect::<Vec<_>>() {
        let c = g.st.props[b].loc() as usize;
        g.sim(assets, Command::SetOrder { branch: b as u8, slot: 1, order: [0; 8] });
        let list: i64 = (0..GOODS).map(|k| g.st.props[b].stock(k) as i64 * g.st.cities[c].price(k) as i64).sum();
        if list > 0 {
            if let Some(tag) = shots.filter(|_| run.sold_list == 0) {
                // the quote on the warehouse with slippage
                g.popups.clear();
                g.branch = Some(b);
                let (_, house) = g.goods_row(b);
                shot_at(g, assets, &format!("{tag}_sell_quote"), (house[0] + 5, house[1] + 5));
                g.branch = None;
            }
            let cash = g.st.persons[h].cash();
            g.act(Action::Sell(b, 0xFF, 0), ctx);
            run.sold_list += list;
            run.sold_paid += (g.st.persons[h].cash() - cash) as i64;
        }
        let budget = g.st.persons[h].cash() / (2 * g.st.branches(h).max(1) as i32);
        let mut best: Option<(i32, usize, i32, i32)> = None;
        for k in (0..GOODS).filter(|&k| g.st.production_feasible(b, k)) {
            for w in [5, 10, 20, 30, 40] {
                let m = means_needed(k, w);
                let cost = g.st.wage_cost(h, c, k, w) + m * MEANS_COST[k];
                if m > 99 || cost > budget {
                    continue;
                }
                let profit = g.st.production_estimate(b, k, w, m) * g.st.cities[c].price(k) as i32 * 75 / 100 - cost;
                if best.is_none_or(|x| profit > x.0) {
                    best = Some((profit, k, w, m));
                }
            }
        }
        if let Some((_, k, w, m)) = best.filter(|x| x.0 > 0) {
            g.sim(assets, Command::SetOrder { branch: b as u8, slot: 0, order: production_order(k as u8, w as u8, m as u8, 0) });
            g.sim(assets, Command::ConfirmOrder { branch: b as u8, slot: 0, on: true });
        }
    }
    let cash = g.st.persons[h].cash();
    if let Some(c) = (0..CITIES).filter(|&c| g.st.branch_at(h, c).is_none() && g.st.rights_holder(c).is_none()).max_by_key(|&c| g.st.cities[c].population())
        && cash > g.st.branch_price(c) * 3
        && g.st.branches(h) < 4
    {
        g.act(Action::Sim(Command::BuyBranch { city: c as u8 }, None), ctx);
        g.popups.clear();
    }
    // the endowment through the city window
    if let Some((cost, c)) = (0..CITIES).filter_map(|c| g.st.endow_check(h, c).ok().map(|x| (x, c))).min()
        && g.st.persons[h].cash() > 3 * cost
    {
        g.popups.clear();
        g.open(assets, Menu::City(c as u8));
        if let Some(tag) = shots.filter(|_| run.endowed == 0) {
            shot(g, assets, &format!("{tag}_endow_city"));
        }
        let Some(Popup::Choice { acts, .. }) = g.popups.front() else { panic!("the city window") };
        let ask = acts.last().unwrap().clone();
        g.act(ask, ctx);
        let Some(Popup::Choice { acts, .. }) = g.popups.front() else { panic!("the endowment question") };
        let yes = acts[0].clone();
        g.act(yes, ctx);
        if let Some(tag) = shots.filter(|_| run.endowed == 0) {
            shot(g, assets, &format!("{tag}_endow_done"));
        }
        run.endowed += 1;
        g.popups.clear();
    }
    // carts beyond the cash: the cost guard asks; Nein
    let b = g.st.props_of(h, KIND_BRANCH).next().unwrap();
    let n = (g.st.persons[h].cash().max(0) / 500 + 2).min(250) as u8;
    let carts = Action::Sim(Command::BuildTransporters { branch: b as u8, t: 0, n }, None);
    if g.cost_guard(assets, &carts).is_some() {
        g.popups.clear();
        g.act(carts, ctx);
        if let Some(tag) = shots.filter(|_| run.guards == 0) {
            shot(g, assets, &format!("{tag}_cost_guard"));
        }
        run.guards += 1;
        g.act(Action::Close, ctx);
    }
    g.popups.clear();
}

/// Ends the turn and answers every question; the first windows of the next turn are kept for a look.
fn end_turn(g: &mut Game, ctx: &mut Ctx) {
    g.popups.clear();
    g.act(Action::EndTurn, ctx);
    let mut guard = 0;
    while let Some(q) = g.pending.as_ref().map(|p| p.ask.clone()) {
        guard += 1;
        assert!(guard < 2000, "{q:?}");
        let me = g.turn_of.or(g.me()).unwrap_or(0) as u8;
        let v = answer(&q, me);
        g.popups.clear();
        g.act(Action::Answer(v), ctx);
        // a cost guard over the answer: Nein, then the free answer
        if g.pending.as_ref().is_some_and(|p| p.ask == q) && matches!(g.popups.front(), Some(Popup::Choice { src, .. }) if plain(src).contains("Trotzdem kaufen")) {
            g.act(Action::Close, ctx);
            g.act(Action::Answer(1), ctx);
        }
    }
}

fn play(assets: &Assets, seed: u32, humans: &[u8], years: u16, house: mad_sim::state::House, shots: Option<&str>) -> Run {
    let ps: Vec<_> = humans.iter().enumerate().map(|(k, &d)| mad_sim::world::HumanSetup { name: ["Hinz", "Kunz"][k].into(), hotkey: b"ab"[k], ..mad_sim::world::HumanSetup::test(d) }).collect();
    let mut st = State::new_game(seed, 3, &ps).unwrap();
    st.szenario = assets.read("SZENARIO.DAT").unwrap();
    let mut g = Game::start(assets, st);
    // the house rules as the Extras page sets them (Game::start takes them from the prefs)
    g.st.house = house;
    // the solo trader starts rich enough to endow
    if humans.len() == 1 {
        let h = g.me().unwrap();
        g.st.persons[h].set_cash_raw(150_000);
    }
    g.popups.clear();
    let mut audio = crate::audio::Audio::new(false);
    let mut ctx = ctx_for(assets, &mut audio);
    let mut run = Run::default();
    let y0 = g.st.year;
    let mut turn = 0;
    while g.st.year < y0 + years && g.me().is_some() {
        let year = g.st.year;
        kontor_turn(&mut g, assets, &mut ctx, &mut run, shots);
        if let Some(tag) = shots
            && turn == 3
        {
            g.room = Some(Room::Kreditbuch);
            shot(&g, assets, &format!("{tag}_kreditbuch"));
            g.room = None;
        }
        end_turn(&mut g, &mut ctx);
        if let Some(tag) = shots
            && turn < 3
            && let Some(k) = g.popups.iter().position(|p| matches!(p, Popup::Report(_) | Popup::YearReport(_)))
        {
            g.popups.drain(..k);
            shot(&g, assets, &format!("{tag}_report{turn}"));
        }
        g.popups.clear();
        if g.st.year != year {
            let humans: Vec<i32> = g.st.humans().map(|p| g.st.net_worth(p)).collect();
            let mut comp: Vec<(i32, bool)> = (0..mad_sim::state::PERSONS).filter(|&p| g.st.persons[p].used() && !g.st.persons[p].human()).map(|p| (g.st.net_worth(p), g.st.branches(p) > 0)).collect();
            comp.sort();
            let merchants: Vec<i32> = comp.iter().filter(|c| c.1).map(|c| c.0).collect();
            run.years.push((g.st.year, humans, comp.last().map_or(0, |c| c.0), merchants.get(merchants.len() / 2).copied().unwrap_or(0)));
        }
        turn += 1;
    }
    if let Some(tag) = shots {
        g.popups.clear();
        g.open(assets, Menu::Spielstand);
        shot(&g, assets, &format!("{tag}_standings"));
    }
    let _ = std::fs::remove_dir_all(&assets.user_saves);
    run
}

#[test]
#[ignore]
fn real_extras_playtest() {
    let Some(assets) = test_assets() else { return };
    {
        let mut p = assets.prefs.borrow_mut();
        (p.cost_guard, p.loan_summary, p.report_header) = (true, true, true);
    }
    let all = mad_sim::state::House { auto_heir: true, slippage: true, rival_traders: true, late_sinks: true, ..Default::default() };
    let years = std::env::var("MAD_PLAYTEST_YEARS").ok().and_then(|v| v.parse().ok()).unwrap_or(16);
    for (tag, humans) in [("solo", &[3u8][..]), ("hotseat", &[3, 4][..])] {
        for (name, house) in [("all on", all), ("no rival_traders", mad_sim::state::House { rival_traders: false, ..all }), ("no slippage", mad_sim::state::House { slippage: false, ..all }), ("house rules off", mad_sim::state::House::default())] {
            let mut rows = vec![];
            for seed in 1..=8 {
                let run = play(&assets, seed, humans, years, house, (name == "all on" && seed == 5).then_some(tag));
                let last = run.years.last().cloned().unwrap_or_default();
                rows.push((last.1.iter().copied().max().unwrap_or(0), last.2, last.3, if run.sold_list > 0 { run.sold_paid * 100 / run.sold_list } else { 0 }, run.endowed, run.guards));
            }
            let med = |f: &dyn Fn(&Row) -> i64| {
                let mut v: Vec<i64> = rows.iter().map(f).collect();
                v.sort();
                v[v.len() / 2]
            };
            eprintln!(
                "{tag:8} {name:17} medians of 8 seeds after {years} years: best human {} richest computer {} merchant computer {} | sales paid {}% of list | endowments {} | cost guards {}",
                med(&|r| r.0 as i64),
                med(&|r| r.1 as i64),
                med(&|r| r.2 as i64),
                med(&|r| r.3),
                med(&|r| r.4 as i64),
                med(&|r| r.5 as i64)
            );
        }
    }
}
