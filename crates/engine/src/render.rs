//! Procedural 448x576 RGBA8 renderer (7x9 squares, 64 px each).
//! Same emerald palette and piece design as the standalone board.

use crate::rules::*;

pub const FRAME_W: usize = 448;
pub const FRAME_H: usize = 576;
pub const CELL: usize = 64;

type Rgb = (u8, u8, u8);
const INK: Rgb = (24, 42, 32);
const LAND_A: Rgb = (231, 210, 154);
const LAND_B: Rgb = (220, 197, 132);
const WATER_A: Rgb = (47, 127, 168);
const WATER_B: Rgb = (41, 114, 154);
const RED: Rgb = (198, 52, 45);
const BLUE: Rgb = (38, 94, 178);
const CREAM: Rgb = (250, 244, 222);
const GOLD: Rgb = (255, 201, 64);

pub struct Frame {
    pub px: Vec<u8>,
}
impl Frame {
    fn new() -> Frame {
        Frame { px: vec![255; FRAME_W * FRAME_H * 4] }
    }
    fn set(&mut self, x: i32, y: i32, c: Rgb) {
        if x < 0 || y < 0 || x >= FRAME_W as i32 || y >= FRAME_H as i32 {
            return;
        }
        let i = ((y as usize * FRAME_W) + x as usize) * 4;
        self.px[i] = c.0;
        self.px[i + 1] = c.1;
        self.px[i + 2] = c.2;
        self.px[i + 3] = 255;
    }
    fn blend_black(&mut self, x: i32, y: i32, num: usize, den: usize) {
        if x < 0 || y < 0 || x >= FRAME_W as i32 || y >= FRAME_H as i32 {
            return;
        }
        let i = ((y as usize * FRAME_W) + x as usize) * 4;
        for k in 0..3 {
            self.px[i + k] = ((self.px[i + k] as usize * (den - num)) / den) as u8;
        }
    }
    fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: Rgb) {
        for yy in y..y + h {
            for xx in x..x + w {
                self.set(xx, yy, c);
            }
        }
    }
    fn ellipse(&mut self, cx: i32, cy: i32, rx: i32, ry: i32, c: Rgb) {
        for yy in (cy - ry)..=(cy + ry) {
            for xx in (cx - rx)..=(cx + rx) {
                let dx = (xx - cx) as f32 / rx.max(1) as f32;
                let dy = (yy - cy) as f32 / ry.max(1) as f32;
                if dx * dx + dy * dy <= 1.0 {
                    self.set(xx, yy, c);
                }
            }
        }
    }
    fn triangle(&mut self, a: (i32, i32), b: (i32, i32), c: (i32, i32), col: Rgb) {
        let minx = a.0.min(b.0).min(c.0);
        let maxx = a.0.max(b.0).max(c.0);
        let miny = a.1.min(b.1).min(c.1);
        let maxy = a.1.max(b.1).max(c.1);
        let sign = |p: (i32, i32), q: (i32, i32), r: (i32, i32)| (p.0 - r.0) * (q.1 - r.1) - (q.0 - r.0) * (p.1 - r.1);
        for y in miny..=maxy {
            for x in minx..=maxx {
                let p = (x, y);
                let d1 = sign(p, a, b);
                let d2 = sign(p, b, c);
                let d3 = sign(p, c, a);
                let neg = d1 < 0 || d2 < 0 || d3 < 0;
                let pos = d1 > 0 || d2 > 0 || d3 > 0;
                if !(neg && pos) {
                    self.set(x, y, col);
                }
            }
        }
    }
    fn ring(&mut self, cx: i32, cy: i32, r: i32, thick: i32, c: Rgb) {
        for yy in (cy - r - thick)..=(cy + r + thick) {
            for xx in (cx - r - thick)..=(cx + r + thick) {
                let d = (((xx - cx).pow(2) + (yy - cy).pow(2)) as f32).sqrt();
                if (d - r as f32).abs() <= thick as f32 / 2.0 {
                    self.set(xx, yy, c);
                }
            }
        }
    }
    fn line(&mut self, mut x0: i32, mut y0: i32, x1: i32, y1: i32, thick: i32, c: Rgb) {
        let dx = (x1 - x0).abs();
        let sx = if x0 < x1 { 1 } else { -1 };
        let dy = -(y1 - y0).abs();
        let sy = if y0 < y1 { 1 } else { -1 };
        let mut err = dx + dy;
        loop {
            self.ellipse(x0, y0, thick, thick, c);
            if x0 == x1 && y0 == y1 {
                break;
            }
            let e2 = 2 * err;
            if e2 >= dy {
                err += dy;
                x0 += sx;
            }
            if e2 <= dx {
                err += dx;
                y0 += sy;
            }
        }
    }
}

fn glyph(ch: char) -> [u8; 7] {
    match ch {
        'A' => [0b01110, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001],
        'B' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10001, 0b10001, 0b11110],
        'C' => [0b01110, 0b10001, 0b10000, 0b10000, 0b10000, 0b10001, 0b01110],
        'D' => [0b11100, 0b10010, 0b10001, 0b10001, 0b10001, 0b10010, 0b11100],
        'E' => [0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b11111],
        'F' => [0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b10000],
        'G' => [0b01110, 0b10001, 0b10000, 0b10111, 0b10001, 0b10001, 0b01111],
        'H' => [0b10001, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001],
        'I' => [0b01110, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110],
        'L' => [0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b11111],
        'M' => [0b10001, 0b11011, 0b10101, 0b10101, 0b10001, 0b10001, 0b10001],
        'N' => [0b10001, 0b11001, 0b10101, 0b10011, 0b10001, 0b10001, 0b10001],
        'O' => [0b01110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110],
        'P' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10000, 0b10000, 0b10000],
        'R' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10100, 0b10010, 0b10001],
        'S' => [0b01111, 0b10000, 0b10000, 0b01110, 0b00001, 0b00001, 0b11110],
        'T' => [0b11111, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100],
        'U' => [0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110],
        'V' => [0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01010, 0b00100],
        'W' => [0b10001, 0b10001, 0b10001, 0b10101, 0b10101, 0b10101, 0b01010],
        'Y' => [0b10001, 0b10001, 0b01010, 0b00100, 0b00100, 0b00100, 0b00100],
        _ => [0; 7],
    }
}

pub fn text_width(text: &str, scale: i32) -> i32 {
    text.chars().count() as i32 * 6 * scale - scale
}

fn draw_text(f: &mut Frame, cx: i32, y: i32, text: &str, scale: i32, c: Rgb) {
    let w = text_width(text, scale);
    let mut x = cx - w / 2;
    for ch in text.chars() {
        if ch == ' ' {
            x += 6 * scale;
            continue;
        }
        let g = glyph(ch.to_ascii_uppercase());
        for row in 0..7 {
            for col in 0..5 {
                if (g[row] >> (4 - col)) & 1 == 1 {
                    f.rect(x + col as i32 * scale, y + row as i32 * scale, scale, scale, c);
                }
            }
        }
        x += 6 * scale;
    }
}

fn hash2(a: usize, b: usize) -> usize {
    let mut x = (a.wrapping_mul(2654435761)) ^ (b.wrapping_mul(40503));
    x ^= x >> 13;
    x.wrapping_mul(0x5bd1e995) >> 8
}

fn draw_cell(f: &mut Frame, disp: usize, sq: usize) {
    let x = (disp % 7) as i32 * CELL as i32;
    let y = (disp / 7) as i32 * CELL as i32;
    let water = is_water(sq);
    let base = if water {
        if (disp / 7 + disp % 7) % 2 == 0 { WATER_A } else { WATER_B }
    } else if (disp / 7 + disp % 7) % 2 == 0 {
        LAND_A
    } else {
        LAND_B
    };
    f.rect(x, y, CELL as i32, CELL as i32, base);
    if water {
        // Stylised waves.
        for w in 0..3 {
            let wy = y + 14 + w * 18;
            for xx in 6..58 {
                let yy = wy + (((xx + w * 9) % 18) as f32 / 18.0 * std::f32::consts::PI).sin() as i32 * 2;
                f.set(x + xx, yy, (130, 195, 225));
                f.set(x + xx, yy + 1, (130, 195, 225));
            }
        }
    } else {
        // Sparse leaf flecks, deterministic per square.
        for k in 0..3 {
            let h = hash2(sq, k);
            let lx = x + 6 + (h % 50) as i32;
            let ly = y + 6 + ((h / 50) % 50) as i32;
            f.ellipse(lx, ly, 3, 2, (198, 180, 116));
        }
        if TRAPS[0].contains(&sq) || TRAPS[1].contains(&sq) {
            // Trap: rust ring and spokes.
            f.ring(x + 32, y + 32, 17, 3, (176, 92, 58));
            f.line(x + 21, y + 21, x + 43, y + 43, 1, (176, 92, 58));
            f.line(x + 43, y + 21, x + 21, y + 43, 1, (176, 92, 58));
        }
        if sq == DEN[0] || sq == DEN[1] {
            let owner = if sq == DEN[0] { RED } else { BLUE };
            f.ellipse(x + 32, y + 34, 24, 21, (52, 66, 46));
            f.ring(x + 32, y + 34, 23, 3, owner);
            f.ellipse(x + 32, y + 38, 14, 12, (24, 32, 24));
            draw_text(f, x + 32, y + 52, "DEN", 1, owner);
        }
    }
    // Grid line
    f.rect(x, y, CELL as i32, 1, (160, 140, 92));
    f.rect(x, y, 1, CELL as i32, (160, 140, 92));
}

fn species_color(a: Animal) -> Rgb {
    match a {
        Animal::Rat => (128, 128, 138),
        Animal::Cat => (232, 161, 92),
        Animal::Dog => (169, 116, 63),
        Animal::Wolf => (122, 134, 153),
        Animal::Leopard => (217, 164, 65),
        Animal::Tiger => (224, 123, 42),
        Animal::Lion => (217, 164, 65),
        Animal::Elephant => (154, 163, 173),
    }
}

fn draw_animal(f: &mut Frame, cx: i32, cy: i32, a: Animal) {
    let col = species_color(a);
    let dark: Rgb = (52, 44, 36);
    let scale: i32 = match a {
        Animal::Rat => 11,
        Animal::Cat => 13,
        Animal::Dog => 14,
        Animal::Wolf => 15,
        Animal::Leopard => 15,
        Animal::Tiger => 16,
        Animal::Lion => 16,
        Animal::Elephant => 18,
    };
    if a == Animal::Lion {
        f.ellipse(cx, cy, scale + 6, scale + 6, (140, 88, 38)); // mane
    }
    if a == Animal::Elephant {
        f.ellipse(cx - scale - 2, cy - 2, 8, 11, (138, 148, 158)); // ear L
        f.ellipse(cx + scale + 2, cy - 2, 8, 11, (138, 148, 158)); // ear R
    }
    // Ears
    match a {
        Animal::Cat | Animal::Wolf | Animal::Tiger | Animal::Leopard | Animal::Lion => {
            f.triangle((cx - scale, cy - scale + 4), (cx - scale + 3, cy - scale - 6), (cx - 3, cy - scale), col);
            f.triangle((cx + scale, cy - scale + 4), (cx + scale - 3, cy - scale - 6), (cx + 3, cy - scale), col);
        }
        Animal::Dog => {
            f.ellipse(cx - scale, cy - 4, 5, 9, (128, 84, 44));
            f.ellipse(cx + scale, cy - 4, 5, 9, (128, 84, 44));
        }
        Animal::Rat => {
            f.ellipse(cx - 8, cy - scale, 5, 5, col);
            f.ellipse(cx + 8, cy - scale, 5, 5, col);
            f.ellipse(cx - 8, cy - scale, 2, 2, (230, 170, 180));
            f.ellipse(cx + 8, cy - scale, 2, 2, (230, 170, 180));
        }
        _ => {}
    }
    f.ellipse(cx, cy, scale, scale - 1, col); // head
    if a == Animal::Tiger {
        for s in [-10, -4, 3, 9] {
            f.line(cx + s, cy - scale + 2, cx + s, cy - scale + 8, 1, dark);
        }
    }
    if a == Animal::Leopard {
        for (dx, dy) in [(-8, -4), (6, -7), (0, 2), (-4, 7), (9, 4)] {
            f.ellipse(cx + dx, cy + dy, 2, 2, (120, 78, 28));
        }
    }
    if a == Animal::Elephant {
        f.rect(cx - 3, cy + 2, 7, 17, col); // trunk
        f.ellipse(cx, cy + 19, 4, 3, (138, 148, 158));
        f.triangle((cx - 10, cy + 5), (cx - 5, cy + 5), (cx - 8, cy + 14), (245, 245, 240));
        f.triangle((cx + 10, cy + 5), (cx + 5, cy + 5), (cx + 8, cy + 14), (245, 245, 240));
    }
    // Muzzle / nose, eyes
    f.ellipse(cx, cy + scale / 2, 5, 4, (245, 238, 220));
    f.ellipse(cx, cy + scale / 2 - 1, 2, 1, dark);
    f.ellipse(cx - scale / 2, cy - 2, 2, 2, dark);
    f.ellipse(cx + scale / 2, cy - 2, 2, 2, dark);
    if a == Animal::Rat {
        f.line(cx + scale, cy + 6, cx + scale + 10, cy + 10, 1, (180, 140, 150)); // tail
        f.line(cx - scale / 2, cy + 4, cx - scale - 6, cy + 5, 0, dark);
        f.line(cx + scale / 2, cy + 4, cx + scale + 6, cy + 5, 0, dark);
    }
}

fn draw_piece(f: &mut Frame, cx: i32, cy: i32, p: Piece) {
    let side_col = if p.owner == Side::Red { RED } else { BLUE };
    f.ellipse(cx + 2, cy + 3, 27, 27, (90, 74, 50)); // shadow
    f.ellipse(cx, cy, 27, 27, side_col);
    f.ellipse(cx, cy, 23, 23, CREAM);
    draw_animal(f, cx, cy - 5, p.kind);
    // Name label strip
    let label = p.kind.name().to_ascii_uppercase();
    let w = text_width(&label, 1);
    f.rect(cx - w / 2 - 2, cy + 15, w + 4, 10, side_col);
    draw_text(f, cx, cy + 17, &label, 1, (255, 255, 255));
}

fn disp_of(sq: usize, flipped: bool) -> usize {
    if flipped { 62 - sq } else { sq }
}
fn center_of(sq: usize, flipped: bool) -> (i32, i32) {
    let d = disp_of(sq, flipped);
    ((d % 7) as i32 * CELL as i32 + 32, (d / 7) as i32 * CELL as i32 + 32)
}

/// Render one frame. `prev` (previous revision's game) enables mid-animation
/// interpolation when progress < 1000; settled frames ignore it.
pub fn render(game: &Game, flipped: bool, progress: u16, prev: Option<&Game>) -> Vec<u8> {
    let mut f = Frame::new();
    for sq in 0..63usize {
        let d = disp_of(sq, flipped);
        draw_cell(&mut f, d, sq);
    }
    // Last-move highlight
    if let Some(m) = game.history.last() {
        for (sq, col) in [(m.src as usize, (245, 230, 160)), (m.dst as usize, GOLD)] {
            let d = disp_of(sq, flipped);
            let x = (d % 7) as i32 * CELL as i32;
            let y = (d / 7) as i32 * CELL as i32;
            f.rect(x, y, CELL as i32, 3, col);
            f.rect(x, y + CELL as i32 - 3, CELL as i32, 3, col);
            f.rect(x, y, 3, CELL as i32, col);
            f.rect(x + CELL as i32 - 3, y, 3, CELL as i32, col);
        }
    }

    let t = (progress.min(1000) as f32) / 1000.0;
    let anim_move = if progress < 1000 { game.history.last().copied() } else { None };
    let animating = anim_move.is_some() && prev.is_some();

    // Settled pieces (skip the moving piece's destination while animating)
    for sq in 0..63usize {
        if let Some(p) = game.board[sq] {
            if animating && sq == anim_move.unwrap().dst as usize {
                continue;
            }
            let (cx, cy) = center_of(sq, flipped);
            draw_piece(&mut f, cx, cy, p);
        }
    }
    // Captured piece shrinks under the mover during animation
    if animating {
        let m = anim_move.unwrap();
        let prev_game = prev.unwrap();
        if let Some(cap) = prev_game.board[m.dst as usize] {
            if game.board[m.dst as usize].map(|p| p.owner) != Some(cap.owner) {
                let (cx, cy) = center_of(m.dst as usize, flipped);
                if t < 0.7 {
                    draw_piece(&mut f, cx, cy, cap);
                }
            }
        }
        if let Some(p) = game.board[m.dst as usize] {
            let (sx, sy) = center_of(m.src as usize, flipped);
            let (dx, dy) = center_of(m.dst as usize, flipped);
            let ease = t * t * (3.0 - 2.0 * t);
            let cx = sx + ((dx - sx) as f32 * ease) as i32;
            let cy = sy + ((dy - sy) as f32 * ease) as i32 - ((std::f32::consts::PI * t).sin() * 10.0) as i32;
            draw_piece(&mut f, cx, cy, p);
        }
    }

    // Outer frame in the side-to-move colour
    let turn_col = if game.to_play == Side::Red { RED } else { BLUE };
    f.rect(0, 0, FRAME_W as i32, 4, turn_col);
    f.rect(0, FRAME_H as i32 - 4, FRAME_W as i32, 4, turn_col);
    f.rect(0, 0, 4, FRAME_H as i32, turn_col);
    f.rect(FRAME_W as i32 - 4, 0, 4, FRAME_H as i32, turn_col);
    let _ = INK;

    // Terminal banner
    if game.status != Phase::Playing {
        for y in 0..FRAME_H as i32 {
            for x in 0..FRAME_W as i32 {
                f.blend_black(x, y, 2, 5);
            }
        }
        let msg = match game.status {
            Phase::Drawn => "DRAW".to_string(),
            _ => match game.winner {
                Some(Side::Red) => "RED WINS".to_string(),
                Some(Side::Blue) => "BLUE WINS".to_string(),
                None => "FORFEIT".to_string(),
            },
        };
        // Band
        f.rect(0, 258, FRAME_W as i32, 60, (18, 34, 26));
        draw_text(&mut f, 224, 276, &msg, 4, GOLD);
        let sub = match game.reason.as_str() {
            "den" => "DEN",
            "elimination" => "ELIMINATION",
            "immobilization" => "IMMOBILIZATION",
            "repetition" => "REPETITION",
            "no-capture" => "NO CAPTURE",
            "timeout" => "TIMEOUT",
            "trap" => "TRAP",
            "invalid-move" => "INVALID MOVE",
            _ => "",
        };
        if !sub.is_empty() {
            draw_text(&mut f, 224, 330, sub, 2, (220, 235, 220));
        }
    }
    f.px
}
