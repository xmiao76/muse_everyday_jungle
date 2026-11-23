use jungle_engine::ai::{choose_index, choose_index_budget, Level};
use jungle_engine::render::{render, FRAME_H, FRAME_W};
use jungle_engine::rules::*;
use std::collections::HashMap;

fn board_from(pieces: &[(usize, Side, Animal)]) -> Board {
    let mut b: Board = [None; 63];
    for &(sq, owner, kind) in pieces {
        b[sq] = Some(Piece { owner, kind });
    }
    b
}
use Animal::*;
use Side::*;

#[test]
fn rules_digest_matches_file() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../rules/desktop-jungle-v2.json");
    let bytes = std::fs::read(path).unwrap();
    // SHA-256 implemented via system-independent check: use known digest by
    // re-hashing with the std-only mini implementation below.
    assert_eq!(sha256_hex(&bytes), "a457bbc009e975a9eafe5ff1f8fa40ca2548f2a689b121c8c4ed99dd0f3fdc57");
}

fn sha256_hex(data: &[u8]) -> String {
    // Minimal SHA-256 (test-only) to verify the canonical profile bytes.
    const K: [u32; 64] = [
        0x428a2f98,0x71374491,0xb5c0fbcf,0xe9b5dba5,0x3956c25b,0x59f111f1,0x923f82a4,0xab1c5ed5,
        0xd807aa98,0x12835b01,0x243185be,0x550c7dc3,0x72be5d74,0x80deb1fe,0x9bdc06a7,0xc19bf174,
        0xe49b69c1,0xefbe4786,0x0fc19dc6,0x240ca1cc,0x2de92c6f,0x4a7484aa,0x5cb0a9dc,0x76f988da,
        0x983e5152,0xa831c66d,0xb00327c8,0xbf597fc7,0xc6e00bf3,0xd5a79147,0x06ca6351,0x14292967,
        0x27b70a85,0x2e1b2138,0x4d2c6dfc,0x53380d13,0x650a7354,0x766a0abb,0x81c2c92e,0x92722c85,
        0xa2bfe8a1,0xa81a664b,0xc24b8b70,0xc76c51a3,0xd192e819,0xd6990624,0xf40e3585,0x106aa070,
        0x19a4c116,0x1e376c08,0x2748774c,0x34b0bcb5,0x391c0cb3,0x4ed8aa4a,0x5b9cca4f,0x682e6ff3,
        0x748f82ee,0x78a5636f,0x84c87814,0x8cc70208,0x90befffa,0xa4506ceb,0xbef9a3f7,0xc67178f2];
    let mut h: [u32; 8] = [0x6a09e667,0xbb67ae85,0x3c6ef372,0xa54ff53a,0x510e527f,0x9b05688c,0x1f83d9ab,0x5be0cd19];
    let mut msg = data.to_vec();
    let bitlen = (data.len() as u64) * 8;
    msg.push(0x80);
    while msg.len() % 64 != 56 { msg.push(0); }
    msg.extend_from_slice(&bitlen.to_be_bytes());
    for chunk in msg.chunks_exact(64) {
        let mut w = [0u32; 64];
        for i in 0..16 { w[i] = u32::from_be_bytes([chunk[4*i],chunk[4*i+1],chunk[4*i+2],chunk[4*i+3]]); }
        for i in 16..64 {
            let s0 = w[i-15].rotate_right(7) ^ w[i-15].rotate_right(18) ^ (w[i-15] >> 3);
            let s1 = w[i-2].rotate_right(17) ^ w[i-2].rotate_right(19) ^ (w[i-2] >> 10);
            w[i] = w[i-16].wrapping_add(s0).wrapping_add(w[i-7]).wrapping_add(s1);
        }
        let (mut a,mut b,mut c,mut d,mut e,mut f,mut g,mut hh) = (h[0],h[1],h[2],h[3],h[4],h[5],h[6],h[7]);
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = hh.wrapping_add(s1).wrapping_add(ch).wrapping_add(K[i]).wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh=g; g=f; f=e; e=d.wrapping_add(t1); d=c; c=b; b=a; a=t1.wrapping_add(t2);
        }
        h[0]=h[0].wrapping_add(a); h[1]=h[1].wrapping_add(b); h[2]=h[2].wrapping_add(c); h[3]=h[3].wrapping_add(d);
        h[4]=h[4].wrapping_add(e); h[5]=h[5].wrapping_add(f); h[6]=h[6].wrapping_add(g); h[7]=h[7].wrapping_add(hh);
    }
    h.iter().map(|x| format!("{:08x}", x)).collect()
}

#[test]
fn portable_conformance_cases() {
    // [name, pieces, src, dst, expected] — Red to move (brief § Portable conformance cases)
    let cases: Vec<(&str, Vec<(usize, Side, Animal)>, u8, u8, bool)> = vec![
        ("lion-short", vec![(21,Red,Lion),(0,Blue,Rat)], 21,24,true),
        ("lion-long", vec![(15,Red,Lion),(0,Blue,Rat)], 15,43,true),
        ("tiger-short", vec![(21,Red,Tiger),(0,Blue,Rat)], 21,24,true),
        ("tiger-long", vec![(15,Red,Tiger),(0,Blue,Rat)], 15,43,false),
        ("jump-own-rat", vec![(15,Red,Lion),(29,Red,Rat),(0,Blue,Cat)], 15,43,false),
        ("jump-enemy-rat", vec![(21,Red,Tiger),(23,Blue,Rat)], 21,24,false),
        ("jump-capture", vec![(21,Red,Tiger),(24,Blue,Dog)], 21,24,true),
        ("jump-stronger", vec![(21,Red,Tiger),(24,Blue,Elephant)], 21,24,false),
        ("rat-swims", vec![(21,Red,Rat),(0,Blue,Cat)], 21,22,true),
        ("cat-cannot-swim", vec![(21,Red,Cat),(0,Blue,Rat)], 21,22,false),
        ("water-to-land", vec![(22,Red,Rat),(21,Blue,Elephant)], 22,21,false),
        ("land-to-water", vec![(21,Red,Rat),(22,Blue,Rat)], 21,22,false),
        ("water-capture", vec![(22,Red,Rat),(23,Blue,Rat)], 22,23,true),
        ("rat-elephant", vec![(42,Red,Rat),(43,Blue,Elephant)], 42,43,true),
        ("elephant-rat", vec![(42,Red,Elephant),(43,Blue,Rat)], 42,43,false),
        ("equal-rank", vec![(42,Red,Dog),(43,Blue,Dog)], 42,43,true),
        ("trapped-elephant", vec![(51,Red,Cat),(52,Blue,Elephant)], 51,52,true),
        ("trapped-rat", vec![(51,Red,Elephant),(52,Blue,Rat)], 51,52,true),
        ("trapped-attacker", vec![(10,Red,Tiger),(11,Blue,Cat)], 10,11,false),
        ("leave-trap-empty", vec![(10,Red,Tiger),(0,Blue,Cat)], 10,11,true),
        ("own-den", vec![(58,Red,Cat),(0,Blue,Rat)], 58,59,false),
        ("enemy-den", vec![(2,Red,Cat),(0,Blue,Rat)], 2,3,true),
        ("friendly-occupied", vec![(42,Red,Cat),(43,Red,Elephant),(0,Blue,Rat)], 42,43,false),
    ];
    assert_eq!(cases.len(), 23);
    for (name, pieces, src, dst, expected) in &cases {
        let b = board_from(pieces);
        let legal = legal_moves(&b, Red);
        let got = legal.contains(&Move { src: *src, dst: *dst });
        assert_eq!(got, *expected, "case {name}");
    }
}

#[test]
fn opening_handshake() {
    let g = Game::new(Red);
    let legal = g.legal();
    assert_eq!(legal.len(), 24);
    assert_eq!(legal[0], Move { src: 42, dst: 35 });
    assert_eq!(legal[23], Move { src: 62, dst: 61 });
    let mut g2 = g.clone();
    g2.apply(legal[0]);
    assert_eq!(g2.rev, 1);
    assert_eq!(g2.board[42], None);
    assert_eq!(g2.board[35], Some(Piece { owner: Red, kind: Elephant }));
    assert_eq!(g2.quiet, 1);
    assert_eq!(g2.history, vec![Move { src: 42, dst: 35 }]);
    assert_eq!(g2.to_play, Blue);
    // Blue first
    let gb = Game::new(Blue);
    let lb = gb.legal();
    assert_eq!(lb.len(), 24);
    assert_eq!(lb[0], Move { src: 0, dst: 1 });
}

#[test]
fn adjudication_rows() {
    // den before no-capture
    let mut g = Game::synthetic(board_from(&[(2,Red,Cat),(0,Blue,Rat)]), Red, 99);
    g.apply(Move{src:2,dst:3});
    assert_eq!((g.status, g.winner, g.reason.as_str(), g.quiet), (Phase::Won, Some(Red), "den", 100));
    // elimination, quiet resets
    let mut g = Game::synthetic(board_from(&[(42,Red,Rat),(43,Blue,Elephant)]), Red, 99);
    g.apply(Move{src:42,dst:43});
    assert_eq!((g.status, g.winner, g.reason.as_str(), g.quiet), (Phase::Won, Some(Red), "elimination", 0));
    // immobilization
    let mut g = Game::synthetic(board_from(&[(2,Red,Dog),(7,Red,Cat),(0,Blue,Rat)]), Red, 99);
    g.apply(Move{src:2,dst:1});
    assert_eq!((g.status, g.winner, g.reason.as_str()), (Phase::Won, Some(Red), "immobilization"));
    // playing at 99, drawn at 100
    let mut g = Game::synthetic(board_from(&[(42,Red,Cat),(6,Blue,Dog)]), Red, 98);
    g.apply(Move{src:42,dst:43});
    assert_eq!((g.status, g.quiet), (Phase::Playing, 99));
    let mut g = Game::synthetic(board_from(&[(42,Red,Cat),(6,Blue,Dog)]), Red, 99);
    g.apply(Move{src:42,dst:43});
    assert_eq!((g.status, g.reason.as_str(), g.quiet), (Phase::Drawn, "no-capture", 100));
    // capture resets and keeps playing
    let mut g = Game::synthetic(board_from(&[(42,Red,Wolf),(43,Blue,Cat),(6,Blue,Dog)]), Red, 99);
    g.apply(Move{src:42,dst:43});
    assert_eq!((g.status, g.quiet), (Phase::Playing, 0));
}

#[test]
fn adjudication_repetition_rows() {
    let seq: [(u8,u8);8] = [(42,43),(6,5),(43,42),(5,6),(42,43),(6,5),(43,42),(5,6)];
    let run = |plies: usize, quiet0: u32| {
        let mut g = Game::synthetic(board_from(&[(42,Red,Cat),(6,Blue,Dog)]), Red, quiet0);
        for &(s,d) in &seq[..plies] { g.apply(Move{src:s,dst:d}); }
        g
    };
    let g7 = run(7, 0);
    assert_eq!((g7.status, g7.quiet, g7.rev), (Phase::Playing, 7, 7));
    let g8 = run(8, 0);
    assert_eq!((g8.status, g8.reason.as_str(), g8.rev, g8.to_play), (Phase::Drawn, "repetition", 8, Red));
    // repetition is checked before the no-capture limit
    let g8b = run(8, 92);
    assert_eq!((g8b.status, g8b.reason.as_str(), g8b.quiet), (Phase::Drawn, "repetition", 100));
}

#[test]
fn ai_opening_deterministic_and_legal() {
    let g = Game::new(Red);
    let legal = g.legal();
    let a = choose_index(&g, &legal, Level::Hard, 42, 20_000, &|| false);
    let b = choose_index(&g, &legal, Level::Hard, 42, 20_000, &|| false);
    assert_eq!(a, b);
    assert!(a < legal.len());
    for level in [Level::Easy, Level::Medium, Level::Hard] {
        let i = choose_index_budget(&g, level, 7, 1_000);
        assert!(i < legal.len(), "{level:?}");
    }
    // budget zero still returns a legal fallback
    let z = choose_index(&g, &legal, Level::Hard, 1, 0, &|| false);
    assert!(z < legal.len());
}

#[test]
fn ai_full_game_terminates() {
    let mut g = Game::new(Red);
    let mut plies = 0;
    while g.status == Phase::Playing && plies < 600 {
        let idx = choose_index_budget(&g, Level::Medium, 20261120, 3_000);
        let m = g.legal()[idx];
        g.apply(m);
        plies += 1;
    }
    assert_ne!(g.status, Phase::Playing, "game did not terminate in 600 plies");
    assert!(["den","elimination","immobilization","repetition","no-capture"].contains(&g.reason.as_str()));
}

#[test]
fn render_settled_frames() {
    let g = Game::new(Red);
    let f1 = render(&g, false, 1000, None);
    assert_eq!(f1.len(), FRAME_W * FRAME_H * 4);
    assert!(f1.chunks_exact(4).all(|p| p[3] == 255), "alpha must be opaque");
    let f2 = render(&g, false, 1000, None);
    assert_eq!(f1, f2, "settled render must be deterministic");
    let ff = render(&g, true, 1000, None);
    assert_ne!(f1, ff, "flipped frame must differ");
    // rendering must not affect strategy
    let legal = g.legal();
    let before = choose_index(&g, &legal, Level::Medium, 3, 5_000, &|| false);
    let _ = render(&g, true, 500, None);
    let after = choose_index(&g, &legal, Level::Medium, 3, 5_000, &|| false);
    assert_eq!(before, after);
    let _: HashMap<u8, u8> = HashMap::new();
}
