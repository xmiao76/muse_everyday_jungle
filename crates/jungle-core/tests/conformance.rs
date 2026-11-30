//! Portable conformance cases + adjudication tests from jungle_prompt.md.
use jungle_core::*;

fn sparse(pairs: &[(&str, u8)]) -> [Option<Piece>; CELLS] {
    let mut b: [Option<Piece>; CELLS] = [None; CELLS];
    for (spec, sq) in pairs {
        let (owner, kind) = spec.split_once(':').unwrap();
        let owner = if owner == "red" { Side::Red } else { Side::Blue };
        let kind = match kind {
            "rat" => Animal::Rat,
            "cat" => Animal::Cat,
            "dog" => Animal::Dog,
            "wolf" => Animal::Wolf,
            "leopard" => Animal::Leopard,
            "tiger" => Animal::Tiger,
            "lion" => Animal::Lion,
            "elephant" => Animal::Elephant,
            _ => panic!("bad kind"),
        };
        b[*sq as usize] = Some(Piece { owner, kind });
    }
    b
}

fn check(name: &str, board: [Option<Piece>; CELLS], mv: (u8, u8), expected: bool) {
    let got = legal_moves(&board, Side::Red).contains(&PlyMove {
        src: mv.0,
        dst: mv.1,
    });
    assert_eq!(got, expected, "case {name}: {mv:?}");
}

#[test]
fn portable_cases() {
    let blue_rat_0 = sparse(&[("blue:rat", 0)]);
    let mut b = blue_rat_0;
    b[21] = Some(Piece { owner: Side::Red, kind: Animal::Lion });
    check("lion-short", b, (21, 24), true);

    let mut b = blue_rat_0;
    b[15] = Some(Piece { owner: Side::Red, kind: Animal::Lion });
    check("lion-long", b, (15, 43), true);

    let mut b = blue_rat_0;
    b[21] = Some(Piece { owner: Side::Red, kind: Animal::Tiger });
    check("tiger-short", b, (21, 24), true);

    let mut b = blue_rat_0;
    b[15] = Some(Piece { owner: Side::Red, kind: Animal::Tiger });
    check("tiger-long", b, (15, 43), false);

    check(
        "jump-own-rat",
        sparse(&[("red:lion", 15), ("red:rat", 29), ("blue:cat", 0)]),
        (15, 43),
        false,
    );
    check(
        "jump-enemy-rat",
        sparse(&[("red:tiger", 21), ("blue:rat", 23)]),
        (21, 24),
        false,
    );
    check(
        "jump-capture",
        sparse(&[("red:tiger", 21), ("blue:dog", 24)]),
        (21, 24),
        true,
    );
    check(
        "jump-stronger",
        sparse(&[("red:tiger", 21), ("blue:elephant", 24)]),
        (21, 24),
        false,
    );
    check(
        "rat-swims",
        sparse(&[("red:rat", 21), ("blue:cat", 0)]),
        (21, 22),
        true,
    );
    check(
        "cat-cannot-swim",
        sparse(&[("red:cat", 21), ("blue:rat", 0)]),
        (21, 22),
        false,
    );
    check(
        "water-to-land",
        sparse(&[("red:rat", 22), ("blue:elephant", 21)]),
        (22, 21),
        false,
    );
    check(
        "land-to-water",
        sparse(&[("red:rat", 21), ("blue:rat", 22)]),
        (21, 22),
        false,
    );
    check(
        "water-capture",
        sparse(&[("red:rat", 22), ("blue:rat", 23)]),
        (22, 23),
        true,
    );
    check(
        "rat-elephant",
        sparse(&[("red:rat", 42), ("blue:elephant", 43)]),
        (42, 43),
        true,
    );
    check(
        "elephant-rat",
        sparse(&[("red:elephant", 42), ("blue:rat", 43)]),
        (42, 43),
        false,
    );
    check(
        "equal-rank",
        sparse(&[("red:dog", 42), ("blue:dog", 43)]),
        (42, 43),
        true,
    );
    check(
        "trapped-elephant",
        sparse(&[("red:cat", 51), ("blue:elephant", 52)]),
        (51, 52),
        true,
    );
    check(
        "trapped-rat",
        sparse(&[("red:elephant", 51), ("blue:rat", 52)]),
        (51, 52),
        true,
    );
    check(
        "trapped-attacker",
        sparse(&[("red:tiger", 10), ("blue:cat", 11)]),
        (10, 11),
        false,
    );
    check(
        "leave-trap-empty",
        sparse(&[("red:tiger", 10), ("blue:cat", 0)]),
        (10, 11),
        true,
    );
    check(
        "own-den",
        sparse(&[("red:cat", 58), ("blue:rat", 0)]),
        (58, 59),
        false,
    );
    check(
        "enemy-den",
        sparse(&[("red:cat", 2), ("blue:rat", 0)]),
        (2, 3),
        true,
    );
    check(
        "friendly-occupied",
        sparse(&[("red:cat", 42), ("red:elephant", 43), ("blue:rat", 0)]),
        (42, 43),
        false,
    );
}

fn apply_expect(
    pairs: &[(&str, u8)],
    mv: (u8, u8),
    quiet_before: u32,
    quiet_after: u32,
    status: Phase,
    winner: Option<Side>,
    reason: &str,
) -> GameState {
    let mut st = GameState::synthetic(sparse(pairs), quiet_before);
    assert!(st.apply(PlyMove { src: mv.0, dst: mv.1 }), "move must be legal");
    assert_eq!(st.no_capture_plies, quiet_after, "quiet counter");
    assert_eq!(st.status, status, "status");
    assert_eq!(st.winner, winner, "winner");
    assert_eq!(st.reason, reason, "reason");
    assert_eq!(st.history.len(), 1, "one history item");
    assert_eq!(st.rev, 1, "rev 1");
    // For every committed legal move to-play is the opponent.
    assert_eq!(st.to_play, Side::Blue);
    st
}

#[test]
fn adjudication() {
    use Phase::*;
    apply_expect(
        &[("red:cat", 2), ("blue:rat", 0)],
        (2, 3),
        99,
        100,
        Won,
        Some(Side::Red),
        "den",
    );
    apply_expect(
        &[("red:rat", 42), ("blue:elephant", 43)],
        (42, 43),
        99,
        0,
        Won,
        Some(Side::Red),
        "elimination",
    );
    apply_expect(
        &[("red:dog", 2), ("red:cat", 7), ("blue:rat", 0)],
        (2, 1),
        99,
        100,
        Won,
        Some(Side::Red),
        "immobilization",
    );
    apply_expect(
        &[("red:cat", 42), ("blue:dog", 6)],
        (42, 43),
        98,
        99,
        Playing,
        None,
        "",
    );
    apply_expect(
        &[("red:cat", 42), ("blue:dog", 6)],
        (42, 43),
        99,
        100,
        Drawn,
        None,
        "no-capture",
    );
    // Capture resets the counter even at 99 -> stays playing.
    apply_expect(
        &[("red:wolf", 42), ("blue:cat", 43), ("blue:dog", 6)],
        (42, 43),
        99,
        0,
        Playing,
        None,
        "",
    );
}

#[test]
fn repetition_draw() {
    // Long loop without a third occurrence stays playing.
    let mut st = GameState::synthetic(sparse(&[("red:cat", 42), ("blue:dog", 6)]), 0);
    for (s, d) in [(42, 43), (6, 5), (43, 42), (5, 6), (42, 43), (6, 5), (43, 42)] {
        assert!(st.apply(PlyMove { src: s, dst: d }));
    }
    assert_eq!(st.status, Phase::Playing);
    assert_eq!(st.rev, 7);
    assert_eq!(st.no_capture_plies, 7);
    // Eighth ply recreates the starting position a third time -> repetition.
    assert!(st.apply(PlyMove { src: 5, dst: 6 }));
    assert_eq!(st.status, Phase::Drawn);
    assert_eq!(st.reason, "repetition");
    assert_eq!(st.rev, 8);
    assert_eq!(st.to_play, Side::Red);
    assert_eq!(st.no_capture_plies, 8);
}

#[test]
fn repetition_checked_before_no_capture() {
    let mut st = GameState::synthetic(sparse(&[("red:cat", 42), ("blue:dog", 6)]), 92);
    for (s, d) in [
        (42, 43),
        (6, 5),
        (43, 42),
        (5, 6),
        (42, 43),
        (6, 5),
        (43, 42),
        (5, 6),
    ] {
        assert!(st.apply(PlyMove { src: s, dst: d }));
    }
    assert_eq!(st.status, Phase::Drawn);
    assert_eq!(st.reason, "repetition");
    assert_eq!(st.no_capture_plies, 100);
}

#[test]
fn opening_handshake() {
    let st = GameState::new(Side::Red);
    let lm = st.legal();
    assert_eq!(lm.len(), 24);
    assert_eq!(lm[0], PlyMove { src: 42, dst: 35 });
    assert_eq!(lm[23], PlyMove { src: 62, dst: 61 });
    let stb = GameState::new(Side::Blue);
    let lm2 = stb.legal();
    assert_eq!(lm2.len(), 24);
    assert_eq!(lm2[0], PlyMove { src: 0, dst: 1 });

    // Apply red index 0 once.
    let mut st = GameState::new(Side::Red);
    assert!(st.apply(lm[0]));
    assert_eq!(st.rev, 1);
    assert!(st.board[42].is_none());
    let p = st.board[35].expect("elephant on 35");
    assert_eq!((p.owner, p.kind), (Side::Red, Animal::Elephant));
    assert_eq!(st.no_capture_plies, 1);
    assert_eq!(st.history, vec![PlyMove { src: 42, dst: 35 }]);
    assert_eq!(st.to_play, Side::Blue);

    // Flip preserves wire values.
    assert_eq!(flip_square(42), 20);
    assert_eq!(flip_square(flip_square(35)), 35);
}
