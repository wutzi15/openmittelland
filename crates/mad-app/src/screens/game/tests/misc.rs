use super::*;

#[test]
fn escape_and_subst() {
    assert_eq!(t("a$b%ü"), b"a$$b%%\x81");
    assert_eq!(subst(b"x%1N1, %1N4$N", b"%1N1", b"Anna"), b"xAnna, %1N4$N");
}

#[test]
fn form_inline_and_digits() {
    let mut f = Form::new(b"");
    f.inline(b"$LFor %d?$Z%aJa.%aNein!$|", vec![Action::EndTurn, Action::Close]);
    // `%a`: the bullet is the item, the label plain text after it (rules-28 §4)
    assert_eq!(f.src, b"$LFor %d?$Z$L$2>%m$E$B$6>Ja.$N$L$2>%m$E$B$6>Nein!$N$|");
    assert_eq!(f.items, [b"   ".to_vec(), b"   ".to_vec()]);
    let mut f = Form::new(b"");
    f.digits(407, 4, Field::Bribe);
    assert_eq!(f.items.concat(), b"0.407");
    assert!(matches!(f.acts[1], Action::Step(Field::Bribe, 100)));
}

/// App soak: late-game states from the sim soak (`mad_sim::soak`), then random clicks, right clicks and
/// keys on the game screen for many ticks, drawing every frame. Reports every panic with seed, tick and the
/// last input. `MAD_APP_SOAK=<seeds>:<sim years>:<ticks>` (default 6:40:2000); the sim part cheats the
/// humans solvent, so the Kontor rooms have something to show.
#[test]
#[ignore]
fn real_random_input_soak() {
    use mad_sim::soak::{Rnd, Setup, play};
    let Some(assets) = test_assets() else { return };
    let (seeds, years, ticks) = std::env::var("MAD_APP_SOAK")
        .ok()
        .and_then(|v| {
            let mut it = v.split(':').map(|x| x.parse::<u32>().ok());
            Some((it.next()??, it.next()?? as u16, it.next()??))
        })
        .unwrap_or((6, 40, 2000));
    let szenario = assets.read("SZENARIO.DAT").unwrap();
    let mut fails = vec![];
    for seed in 1..=seeds {
        let setup = Setup::from_seed(seed);
        let st = match play(&setup, years, 8, &szenario, &mut |_, _| {}) {
            Ok((_, st)) => st,
            Err(f) => {
                fails.push(format!("sim seed {seed}: {f:?}"));
                continue;
            }
        };
        if st.current >= NOBODY {
            continue;
        }
        let mut rnd = Rnd((seed as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0x5EED);
        let mut last = String::from("start");
        let mut t = 0;
        let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let mut g = Game::start(&assets, st);
            let mut audio = crate::audio::Audio::new(false);
            let mut ctx = ctx_for(&assets, &mut audio);
            let mut frame = Frame::new(assets.palette);
            while t < ticks {
                let (x, y) = (rnd.n(640) as i32, rnd.n(480) as i32);
                let ev = match rnd.n(12) {
                    0..=3 => Some(Event::Left(x, y)),
                    4 => Some(Event::Right(x, y)),
                    5 => Some(Event::Key(match rnd.n(4) {
                        0 => Key::Escape,
                        1 => Key::Enter,
                        2 => Key::Backspace,
                        _ => Key::Char(b'a' + rnd.n(26) as u8),
                    })),
                    _ => None,
                };
                if let Some(e) = ev {
                    last = format!("tick {t}: {e:?}");
                }
                let input = Input { mouse: (x, y), events: ev.into_iter().collect(), ..Default::default() };
                if !matches!(g.update(&mut ctx, &input, 10), Next::Stay) {
                    break;
                }
                g.draw(&mut frame, &assets, (x, y));
                t += 1;
            }
        }));
        if let Err(p) = res {
            let msg = p.downcast_ref::<String>().cloned().or_else(|| p.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_default();
            fails.push(format!("seed {seed} after {last}: {msg}"));
        }
    }
    let _ = std::fs::remove_dir_all(&assets.user_saves);
    assert!(fails.is_empty(), "{fails:#?}");
}

/// New game → both players end their turn → year 1601, back in the first player's Kontor,
/// with the year-end autosave written to the app's own save directory.
#[test]
fn real_new_game_year_cycle() {
    let Some(assets) = test_assets() else { return };
    let ps: Vec<_> = [3, 5].map(mad_sim::world::HumanSetup::test).into_iter().collect();
    let mut g = Game::start(&assets, State::new_game(7, 3, &ps).unwrap());
    let first = g.me();
    let mut audio = crate::audio::Audio::new(false);
    let mut ctx = ctx_for(&assets, &mut audio);
    for _ in 0..2 {
        g.act(Action::EndTurn, &mut ctx);
    }
    assert_eq!((g.st.year, g.me()), (1601, first));
    assert!(g.popups.iter().any(|p| matches!(p, Popup::Ertraege { .. })));
    // the year's own windows still show 1600 (live A/B); the Kontor after them shows 1601
    g.popups.retain(|p| matches!(p, Popup::Ertraege { .. }));
    assert!(g.banner_text(b"Kontor").windows(4).any(|w| w == b"1601"));
    let auto = assets.user_saves.join("GAME5.DAT");
    assert_eq!(State::from_game_dat(&std::fs::read(&auto).unwrap(), 1).unwrap().year, 1601);
    // ours: no history without the option; with it, the year lands in HISTORY/<year>.DAT
    assert!(crate::assets::history_years(&assets.history_dir()).is_empty());
    assets.prefs.borrow_mut().autosave_years = 5;
    g.report(&assets, vec![SimEvent::YearEnd { year: 1600 }], vec![]);
    assert!(crate::assets::history_years(&assets.history_dir()).is_empty());
    g.st.year = 1605;
    g.report(&assets, vec![SimEvent::YearEnd { year: 1604 }], vec![]);
    assert_eq!(crate::assets::history_years(&assets.history_dir()), [1605]);
    assert_eq!(State::from_game_dat(&std::fs::read(assets.history_dir().join("1605.DAT")).unwrap(), 1).unwrap().year, 1605);
    std::fs::remove_dir_all(&assets.user_saves).unwrap();
}

/// Ours: with the Rückgängig option the turn end can be taken back once; off, nothing is kept.
#[test]
fn real_undo_restores_turn() {
    let Some(assets) = test_assets() else { return };
    let ps: Vec<_> = [3, 5].map(mad_sim::world::HumanSetup::test).into_iter().collect();
    let mut audio = crate::audio::Audio::new(false);
    let mut ctx = ctx_for(&assets, &mut audio);
    let mut g = Game::start(&assets, State::new_game(7, 3, &ps).unwrap());
    g.seed = Some(7);
    g.act(Action::EndTurn, &mut ctx);
    assert!(g.undo.is_none() && g.undo_game(&assets).is_none());
    assets.prefs.borrow_mut().undo = true;
    let before = g.st.clone();
    g.act(Action::EndTurn, &mut ctx);
    assert_ne!(g.st.current, before.current);
    g.popups.clear();
    g.open(&assets, Menu::Options);
    shot(&g, &assets, "options_undo");
    let back = g.undo_game(&assets).unwrap();
    assert_eq!((back.st.current, back.st.year, back.seed), (before.current, before.year, Some(7)));
    assert!(g.undo.is_none());
    std::fs::remove_dir_all(&assets.user_saves).ok();
}

/// A speech marker names its WAV and does not show in the caption.
#[test]
fn speech_marker() {
    let src = [speech(229906), b"$CHallo".to_vec()].concat();
    assert_eq!(speech_of(&src).as_deref(), Some("0229906"));
    assert_eq!(speech_of(&voice([11, 0, 0, 2], 74)).as_deref(), Some("B002074"));
    assert_eq!(speech_of(b"$CHallo"), None);
    assert_eq!(speech_of(&[speech(224_900), speech(224_901)].concat()).as_deref(), Some("0224900+0224901"));
    let Some(assets) = test_assets() else { return };
    let glyphs = |s: &[u8]| text::layout(&assets.font, s, &[], &[], 640, &[]).glyphs.len();
    assert_eq!(glyphs(&src), glyphs(b"$CHallo"), "the marker draws nothing");
    assert!(assets.speech_wav("0229906").is_some());
    for f in ["B002074", "C022080", "1022081", "0222924"] {
        assert!(assets.speech_wav(f).is_some(), "{f}");
    }
    for n in [213_900, 223_901, 223_902, 223_903, 223_904, 223_905, 223_906, 223_907, 225_900, 225_901, 225_902] {
        assert!(assets.speech_wav(&format!("0{n}")).is_some(), "{n}");
    }
}

#[test]
fn plain_strips_codes() {
    assert_eq!(plain(b"$C1601 - Ihr bekamt $$ einen Sohn...$N"), format!("1601 - Ihr bekamt $ einen Sohn...{NL}"));
    assert_eq!(plain(b"-$E$6>5 m$18c Lagerraum$|"), "-5 m² Lagerraum");
    // the breaks at both ends come back in the report window, one `$N` when the text has none (0xAC911 "...ab...")
    assert_eq!(plain(b"$Z$LDie Belagerung wird fortgesetzt.$N$N"), format!("{HALF}Die Belagerung wird fortgesetzt.{NL}{NL}"));
    assert_eq!(plain(b"$LA$N$H"), format!("A{NL}"));
    assert_eq!(plain(b"$LA$Nnein$N$$N"), "A nein $N");
    let src = |l: &str| String::from_utf8(report_src(&[l.to_string()])).unwrap();
    assert_eq!(src(&format!("{HALF}Die Belagerung.{NL}{NL}")), "$L$ZDie Belagerung.$N$N");
    assert_eq!(src("Nichts"), "$LNichts$N");
    assert_eq!(src(&format!("A{NL} B{NL}")), "$LA B$N");
}

/// Of the §9.2 rectangles only Bezahlung and Handel overlap (143..255 × 350..385). The first
/// table entry wins there (Bezahlung); the original's priority is [UNVERIFIED].
/// rules-29 §2 against the live hover probes (screen coordinates).
#[test]
fn plot_map_hits() {
    let Some(assets) = test_assets() else { return };
    let g = Game::start(&assets, State::new_game(4, 3, &[mad_sim::world::HumanSetup::test(4)]).unwrap());
    for (p, want) in [((330, 240), Some(0)), ((300, 150), Some(10)), ((130, 290), Some(10)), ((470, 140), Some(11)), ((500, 250), Some(11)), ((460, 350), Some(12)), ((160, 380), None), ((215, 320), None), ((200, 100), None)] {
        assert_eq!(g.map_hit(&assets, p), want, "{p:?}");
    }
}

#[test]
fn speech_gain_scales_around_silence() {
    let mut wav = vec![0u8; 44];
    wav[..4].copy_from_slice(b"RIFF");
    wav[34] = 8;
    wav[36..40].copy_from_slice(b"data");
    wav.extend([128, 138, 118, 250, 0]);
    assert_eq!(&speech_gain(wav, 160)[44..], [128, 144, 112, 255, 0]);
}

#[test]
fn spot_table() {
    let overlaps = |a: [i32; 4], b: [i32; 4]| a[0] < b[0] + b[2] && b[0] < a[0] + a[2] && a[1] < b[1] + b[3] && b[1] < a[1] + a[3];
    for (i, a) in SPOTS.iter().enumerate() {
        for b in &SPOTS[i + 1..] {
            let known = (a.0, b.0) == (Spot::Bezahlung, Spot::Handel);
            assert_eq!(overlaps(a.3, b.3), known, "{:?} {:?}", a.0, b.0);
        }
    }
}

/// Network game: another machine's player gets the Kontor but not the host's menus. With remote input the banner
/// (Spieloptionen), Tab (Extras), the save and load windows and a save itself do nothing; the host's own input
/// opens them.
#[test]
fn real_remote_player_cannot_use_host_menus() {
    let Some(assets) = test_assets() else { return };
    let mut g = Game::start(&assets, State::new_game(9, 3, &[mad_sim::world::HumanSetup::test(4)]).unwrap());
    g.popups.clear();
    let mut audio = crate::audio::Audio::new(false);
    let mut ctx = ctx_for(&assets, &mut audio);
    let input = |e: Event| crate::input::Input { events: vec![e], ..Default::default() };
    let save = |k: u8| assets.user_saves.join(format!("GAME{k}.DAT"));
    g.set_remote(true);
    g.update(&mut ctx, &input(Event::Left(320, 30)), 0);
    assert_eq!(g.room, None, "the banner entered Spieloptionen");
    g.update(&mut ctx, &input(Event::Key(Key::Tab)), 0);
    for m in [Menu::Save, Menu::Load, Menu::Quit, Menu::Options] {
        g.open(&assets, m);
    }
    assert!(g.popups.is_empty(), "a host menu opened for a remote player");
    g.popups.push_front(Popup::Report(vec![]));
    assert!(matches!(g.act(Action::Save(1), &mut ctx), Next::Stay));
    assert!(!save(1).exists(), "a remote player saved");
    // the host's own player
    g.set_remote(false);
    g.popups.clear();
    g.update(&mut ctx, &input(Event::Key(Key::Tab)), 0);
    assert!(matches!(g.popups.front(), Some(Popup::Choice { menu: Some(Menu::Extras(0)), .. })));
    g.popups.clear();
    g.update(&mut ctx, &input(Event::Left(320, 30)), 0);
    assert_eq!(g.room, Some(Room::Optionen));
    g.room = None;
    g.open(&assets, Menu::Save);
    assert!(matches!(g.popups.front(), Some(Popup::Choice { menu: Some(Menu::Save), .. })));
}
