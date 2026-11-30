#[test]
fn forced_lines() {
    use jungle_core::search::*;
    use jungle_core::*;
    use std::collections::HashMap;
    let counts: HashMap<PositionKey, u32> = HashMap::new();
    // Mate in 1: red cat next to blue den must enter it.
    let mut b: [Option<Piece>; 63] = [None; 63];
    b[2] = Some(Piece { owner: Side::Red, kind: Animal::Cat });
    b[0] = Some(Piece { owner: Side::Blue, kind: Animal::Rat });
    let (s, _) = search_root_detailed(&b, Side::Red, &counts, 0, 5, 20000, 40);
    assert_eq!((s[0].0.src, s[0].0.dst), (2, 3));
    assert!(s[0].1 >= eval::WIN_SCORE - 100);
    // Free capture with no recapture: wolf takes the cat.
    let mut b: [Option<Piece>; 63] = [None; 63];
    b[42] = Some(Piece { owner: Side::Red, kind: Animal::Wolf });
    b[43] = Some(Piece { owner: Side::Blue, kind: Animal::Cat });
    b[6] = Some(Piece { owner: Side::Blue, kind: Animal::Dog });
    let (s, _) = search_root_detailed(&b, Side::Red, &counts, 0, 11, 20000, 40);
    assert_eq!((s[0].0.src, s[0].0.dst), (42, 43));
    // Poisoned capture (blue dog races to the red den): the capture loses.
    let mut b: [Option<Piece>; 63] = [None; 63];
    b[42] = Some(Piece { owner: Side::Red, kind: Animal::Wolf });
    b[43] = Some(Piece { owner: Side::Blue, kind: Animal::Cat });
    b[50] = Some(Piece { owner: Side::Blue, kind: Animal::Dog });
    let (s, _) = search_root_detailed(&b, Side::Red, &counts, 0, 11, 20000, 40);
    assert_ne!((s[0].0.src, s[0].0.dst), (42, 43));
}
