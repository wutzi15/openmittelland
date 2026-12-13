use super::*;

/// Soak regression: the plague aftermath's `pop * 95 / 100` on a late-game population (over 45 million)
/// must not overflow (found in year 1993, seed 35 of `soak`). Counter 100: the record outlives the loop.
#[test]
fn rules06_s2_aftermath_large_population() {
    let mut st = State::new_world(1);
    st.cities[3].set_population(160_000_000);
    let i = st.heap.alloc(2, NOBODY, 3, 100).unwrap();
    st.heap.recs[i][4] = 2;
    for _ in 0..40 {
        st.disaster_aftermath();
    }
    assert!(st.cities[3].population() < 160_000_000);
}

/// rules-06 §2: a disaster removes population (floor 1000), sets bit 7 and a type-2 record.
#[test]
fn rules06_s2_disaster() {
    let mut st = State::new_world(1);
    let mut ev = vec![];
    for _ in 0..50 {
        st.disaster(&mut ev);
    }
    let hit: Vec<usize> = (0..CITIES).filter(|&c| st.cities[c].fire() & 0x80 != 0).collect();
    assert!(!hit.is_empty());
    for c in hit {
        assert!(st.cities[c].population() >= 1000);
        assert!(st.heap.find(2, NOBODY, c as u8).is_some());
    }
    // aftermath: at least two year ends, then bit 7 clears
    for _ in 0..30 {
        st.disaster_aftermath();
    }
    assert!((0..CITIES).all(|c| st.cities[c].fire() & 0x80 == 0));
}

/// rules-06 §4 residence value formula (0x44230): Kate, condition 0, levels 50, wealth 50.
#[test]
fn rules06_s4_residence_value() {
    let mut st = State::new_world(1);
    let b = st.property_create(KIND_BRANCH, 0, 0).unwrap();
    st.props[b].set_residence(0x0000);
    st.cities[0].set_building_level(50);
    st.cities[0].set_wealth(50);
    // V0 = 150 * (600*500/600)/250 = 300; V = 200*300/200
    assert_eq!(st.residence_value_of(b), 300);
    st.props[b].set_residence(0x0020);
    assert_eq!(st.residence_value_of(b), 360);
}

/// The fate table runs for all 101 k without panicking.
#[test]
fn rules06_s4_fate_smoke() {
    let mut st = State::new_game(3, 3, &[crate::world::HumanSetup::test(1), crate::world::HumanSetup::test(2)]).unwrap();
    st.year = 1650;
    let h = st.current as usize;
    let mut ev = vec![];
    for _ in 0..2000 {
        st.fate(h, &mut ev);
    }
    assert!(ev.len() > 100);
}

/// rules-72 §2: gains add on the byte; a wrapped life is rescued to 100 unless the add passes 255.
#[test]
fn rules72_s2_life_gain_byte() {
    let mut st = State::new_game(1, 3, &[crate::world::HumanSetup::test(1)]).unwrap();
    for (l, x, want) in [(252, 3, 100), (253, 4, 1), (255, 2, 1), (252, 5, 1), (98, 5, 100), (40, 3, 43)] {
        st.persons[5].set_life(l);
        st.life_gain(5, x);
        assert_eq!(st.persons[5].life(), want, "{l} + {x}");
    }
}
