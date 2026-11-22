//! Software rasterizer: 448x576 RGBA8 Jungle board, shared by the Arena
//! component and the standalone shell. All pixels opaque.

use crate::font;
use crate::{is_water, Animal, Phase, Piece, PlyMove, Side, CELLS};

pub const WIDTH: usize = 448;
pub const HEIGHT: usize = 576;
pub const TILE: usize = 64;
pub const FRAME_LEN: usize = WIDTH * HEIGHT * 4;

pub mod font_mod {
    pub use crate::font::*;
}

// Palette (sRGB, straight alpha).
const LAND_A: [u8; 3] = [232, 214, 160];
const LAND_B: [u8; 3] = [221, 200, 141];
const WATER_A: [u8; 3] = [64, 155, 224];
const WATER_B: [u8; 3] = [48, 130, 200];
const WAVE: [u8; 3] = [140, 200, 245];
const TRAP_A: [u8; 3] = [196, 138, 92];
const TRAP_B: [u8; 3] = [182, 122, 78];
const TRAP_INK: [u8; 3] = [110, 62, 32];
const DEN_GOLD: [u8; 3] = [232, 185, 60];
const DEN_GOLD_D: [u8; 3] = [200, 150, 40];
const DEN_INK: [u8; 3] = [120, 70, 10];
const RED_MAIN: [u8; 3] = [192, 57, 43];
const RED_DARK: [u8; 3] = [140, 35, 24];
const BLUE_MAIN: [u8; 3] = [36, 113, 163];
const BLUE_DARK: [u8; 3] = [22, 78, 116];
const FACE: [u8; 3] = [255, 246, 227];
const FACE_SHADE: [u8; 3] = [238, 222, 190];
const INK: [u8; 3] = [44, 62, 80];
const GOLD: [u8; 3] = [241, 196, 15];
const LAST_SRC: [u8; 4] = [241, 196, 15, 90];
const LAST_DST: [u8; 4] = [241, 196, 15, 150];

pub fn short_label(kind: Animal) -> &'static str {
    match kind {
        Animal::Rat => "RAT",
        Animal::Cat => "CAT",
        Animal::Dog => "DOG",
        Animal::Wolf => "WOLF",
        Animal::Leopard => "LEOP",
        Animal::Tiger => "TIGR",
        Animal::Lion => "LION",
        Animal::Elephant => "ELEP",
    }
}

pub struct Frame {
    pub buf: Vec<u8>,
}

impl Frame {
    pub fn new() -> Frame {
        Frame {
            buf: vec![0; FRAME_LEN],
        }
    }
    #[inline]
    pub fn put(&mut self, x: usize, y: usize, rgb: [u8; 3]) {
        if x < WIDTH && y < HEIGHT {
            let i = (y * WIDTH + x) * 4;
            self.buf[i] = rgb[0];
            self.buf[i + 1] = rgb[1];
            self.buf[i + 2] = rgb[2];
            self.buf[i + 3] = 255;
        }
    }
    #[inline]
    pub fn blend(&mut self, x: usize, y: usize, rgba: [u8; 4]) {
        if x < WIDTH && y < HEIGHT {
            let i = (y * WIDTH + x) * 4;
            let a = rgba[3] as u32;
            let inv = 255 - a;
            self.buf[i] = ((rgba[0] as u32 * a + self.buf[i] as u32 * inv) / 255) as u8;
            self.buf[i + 1] = ((rgba[1] as u32 * a + self.buf[i + 1] as u32 * inv) / 255) as u8;
            self.buf[i + 2] = ((rgba[2] as u32 * a + self.buf[i + 2] as u32 * inv) / 255) as u8;
            self.buf[i + 3] = 255;
        }
    }
    pub fn fill_rect(&mut self, x: usize, y: usize, w: usize, h: usize, rgb: [u8; 3]) {
        for yy in y..(y + h).min(HEIGHT) {
            for xx in x..(x + w).min(WIDTH) {
                self.put(xx, yy, rgb);
            }
        }
    }
    pub fn fill_rect_blend(&mut self, x: usize, y: usize, w: usize, h: usize, rgba: [u8; 4]) {
        for yy in y..(y + h).min(HEIGHT) {
            for xx in x..(x + w).min(WIDTH) {
                self.blend(xx, yy, rgba);
            }
        }
    }
    pub fn circle(&mut self, cx: i32, cy: i32, r: i32, rgb: [u8; 3]) {
        let mut y = cy - r;
        while y <= cy + r {
            let mut x = cx - r;
            while x <= cx + r {
                let dx = x - cx;
                let dy = y - cy;
                if dx * dx + dy * dy <= r * r && x >= 0 && y >= 0 {
                    self.put(x as usize, y as usize, rgb);
                }
                x += 1;
            }
            y += 1;
        }
    }
    pub fn ring(&mut self, cx: i32, cy: i32, r_out: i32, r_in: i32, rgb: [u8; 3]) {
        let mut y = cy - r_out;
        while y <= cy + r_out {
            let mut x = cx - r_out;
            while x <= cx + r_out {
                let d2 = (x - cx) * (x - cx) + (y - cy) * (y - cy);
                if d2 <= r_out * r_out && d2 >= r_in * r_in && x >= 0 && y >= 0 {
                    self.put(x as usize, y as usize, rgb);
                }
                x += 1;
            }
            y += 1;
        }
    }
    pub fn text(&mut self, s: &str, x: usize, y: usize, scale: usize, rgb: [u8; 3]) {
        self.text_tracked(s, x, y, scale, 6 * scale, rgb);
    }
    pub fn text_tracked(
        &mut self,
        s: &str,
        x: usize,
        y: usize,
        scale: usize,
        advance: usize,
        rgb: [u8; 3],
    ) {
        let mut cx = x as i32;
        for ch in s.chars() {
            let upper = ch.to_ascii_uppercase();
            if let Some(g) = font::glyph(upper) {
                for row in 0..7 {
                    for col in 0..5 {
                        if (g[row] >> (4 - col)) & 1 == 1 {
                            for sy in 0..scale {
                                for sx in 0..scale {
                                    self.put(
                                        (cx + (col as i32) * scale as i32 + sx as i32) as usize,
                                        (y as i32 + (row as i32) * scale as i32 + sy as i32)
                                            as usize,
                                        rgb,
                                    );
                                }
                            }
                        }
                    }
                }
            }
            cx += advance as i32;
        }
    }
    pub fn text_centered(&mut self, s: &str, cx: usize, y: usize, scale: usize, rgb: [u8; 3]) {
        let w = font::text_width(s, scale);
        let x = cx.saturating_sub(w / 2);
        self.text(s, x, y, scale, rgb);
    }
}

fn tile_origin(cell: u8) -> (usize, usize) {
    let r = cell / 7;
    let c = cell % 7;
    ((c as usize) * TILE, (r as usize) * TILE)
}

fn draw_tile_at(f: &mut Frame, x0: usize, y0: usize, sq: u8) {
    let (r, c) = (sq / 7, sq % 7);
    let checker = (r + c) % 2 == 0;
    if is_water(sq) {
        let base = if checker { WATER_A } else { WATER_B };
        // vertical gradient: lighter at top
        for y in 0..TILE {
            let t = y as i32 * 24 / TILE as i32 - 12;
            let rgb = [
                (base[0] as i32 + t).clamp(0, 255) as u8,
                (base[1] as i32 + t).clamp(0, 255) as u8,
                (base[2] as i32 + t).clamp(0, 255) as u8,
            ];
            for x in 0..TILE {
                f.put(x0 + x, y0 + y, rgb);
            }
        }
        // deterministic wave dashes
        let wrow = ((sq as usize * 13) % 40) + 8;
        for k in 0..3 {
            let wx = (sq as usize * 17 + k * 19) % (TILE - 14);
            for dx in 0..10 {
                f.put(x0 + wx + dx, y0 + wrow + k * 12, WAVE);
                f.put(x0 + wx + dx, y0 + wrow + k * 12 + 1, WAVE);
            }
        }
    } else if sq == crate::RED_DEN || sq == crate::BLUE_DEN {
        for y in 0..TILE {
            let t = 10 - y as i32 * 20 / TILE as i32;
            let rgb = [
                (DEN_GOLD[0] as i32 + t).clamp(0, 255) as u8,
                (DEN_GOLD[1] as i32 + t).clamp(0, 255) as u8,
                (DEN_GOLD[2] as i32 + t).clamp(0, 255) as u8,
            ];
            for x in 0..TILE {
                f.put(x0 + x, y0 + y, rgb);
            }
        }
        // den star
        let (cx, cy) = (x0 as i32 + 32, y0 as i32 + 24);
        star(f, cx, cy, 16, 7, DEN_INK);
        f.text_centered("DEN", x0 + 32, y0 + 42, 1, DEN_INK);
        let _ = DEN_GOLD_D;
    } else if crate::is_trap_of(sq, Side::Red) || crate::is_trap_of(sq, Side::Red.opponent()) {
        let base = if checker { TRAP_A } else { TRAP_B };
        f.fill_rect(x0, y0, TILE, TILE, base);
        // pit ellipse
        let (cx, cy) = (x0 as i32 + 32, y0 as i32 + 30);
        for y in -14..15 {
            for x in -22..23 {
                if x * x * 49 + y * y * 121 <= 22 * 22 * 49 && cx + x >= 0 && cy + y >= 0 {
                    f.put((cx + x) as usize, (cy + y) as usize, TRAP_INK);
                }
            }
        }
        // crossed ropes
        for d in -16..17 {
            f.put((x0 as i32 + 32 + d) as usize, (y0 as i32 + 30 + d / 2) as usize, base);
            f.put((x0 as i32 + 32 + d) as usize, (y0 as i32 + 30 - d / 2) as usize, base);
        }
        f.text_centered("TRAP", x0 + 32, y0 + 50, 1, [70, 38, 18]);
    } else {
        let base = if checker { LAND_A } else { LAND_B };
        for y in 0..TILE {
            let t = 8 - y as i32 * 16 / TILE as i32;
            let rgb = [
                (base[0] as i32 + t).clamp(0, 255) as u8,
                (base[1] as i32 + t).clamp(0, 255) as u8,
                (base[2] as i32 + t).clamp(0, 255) as u8,
            ];
            for x in 0..TILE {
                f.put(x0 + x, y0 + y, rgb);
            }
        }
        // subtle grass specks
        let n = (sq as usize * 7 + 3) % 5 + 2;
        for k in 0..n {
            let gx = x0 + (sq as usize * 31 + k * 23) % (TILE - 4) + 2;
            let gy = y0 + (sq as usize * 11 + k * 37) % (TILE - 8) + 4;
            f.put(gx, gy, [188, 168, 112]);
            f.put(gx + 1, gy + 2, [188, 168, 112]);
        }
    }
    // grid line (bottom + right, plus outer frame handled by neighbors)
    for x in 0..TILE {
        f.put(x0 + x, y0 + TILE - 1, [120, 96, 60]);
    }
    for y in 0..TILE {
        f.put(x0 + TILE - 1, y0 + y, [120, 96, 60]);
    }
}

fn star(f: &mut Frame, cx: i32, cy: i32, r_out: i32, r_in: i32, rgb: [u8; 3]) {
    // 5-point star via 10 triangles fan — approximated with scanline circle mask modulated by angle.
    let mut y = cy - r_out;
    while y <= cy + r_out {
        let mut x = cx - r_out;
        while x <= cx + r_out {
            let dx = (x - cx) as f64;
            let dy = (y - cy) as f64;
            let dist = (dx * dx + dy * dy).sqrt();
            let mut ang = dy.atan2(dx) + std::f64::consts::FRAC_PI_2; // start at top
            while ang < 0.0 {
                ang += std::f64::consts::TAU;
            }
            let sector = (ang / (std::f64::consts::TAU / 10.0)).floor() as i32;
            let rr = if sector % 2 == 0 { r_out as f64 } else { r_in as f64 };
            if dist <= rr && x >= 0 && y >= 0 {
                f.put(x as usize, y as usize, rgb);
            }
            x += 1;
        }
        y += 1;
    }
}

pub fn draw_piece(f: &mut Frame, cx: i32, cy: i32, p: Piece) {
    let (main, dark) = match p.owner {
        Side::Red => (RED_MAIN, RED_DARK),
        Side::Blue => (BLUE_MAIN, BLUE_DARK),
    };
    // drop shadow
    f.circle(cx + 2, cy + 3, 27, [0, 0, 0]);
    // body
    f.circle(cx, cy, 27, dark);
    f.circle(cx, cy, 24, main);
    // face (slightly larger so short labels always fit)
    f.circle(cx, cy - 1, 21, FACE_SHADE);
    f.circle(cx, cy - 2, 21, FACE);
    // gloss
    for dx in -10..2 {
        let dy = -12 + (dx + 10) / 3;
        f.put((cx + dx) as usize, (cy + dy) as usize, [255, 255, 255]);
    }
    // ring highlight
    f.ring(cx, cy, 27, 24, dark);
    // label: tight-tracked at scale 2 with a cream halo so edge pixels that
    // spill onto the ring stay readable.
    let label = short_label(p.kind);
    let adv = if label.len() > 3 { 10 } else { 12 };
    let w = label.len() * adv - (adv - 5 * 2);
    let tx = (cx as usize).saturating_sub(w / 2);
    let ty = (cy as usize).saturating_sub(7);
    for (ox, oy) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
        f.text_tracked(
            label,
            (tx as i32 + ox).max(0) as usize,
            (ty as i32 + oy).max(0) as usize,
            2,
            adv,
            FACE,
        );
    }
    f.text_tracked(label, tx, ty, 2, adv, INK);
}

#[allow(clippy::too_many_arguments)]
pub fn render_frame(
    board: &[Option<Piece>; CELLS],
    to_play: Side,
    history: &[PlyMove],
    status: Phase,
    winner: Option<Side>,
    reason: &str,
    flipped: bool,
    progress: u16,
) -> Vec<u8> {
    let mut f = Frame::new();
    let disp = |sq: u8| -> u8 {
        if flipped {
            62 - sq
        } else {
            sq
        }
    };
    // tiles
    for sq in 0..CELLS as u8 {
        draw_tile_cell(&mut f, disp(sq), sq);
    }
    // last-move highlight
    let anim_mv: Option<(PlyMove, bool)> = if status == Phase::Playing {
        history.last().copied().map(|m| (m, true))
    } else {
        None
    };
    if let Some((m, _)) = anim_mv {
        let (sx, sy) = tile_origin(disp(m.src));
        let (dx, dy) = tile_origin(disp(m.dst));
        f.fill_rect_blend(sx + 3, sy + 3, TILE - 6, TILE - 6, LAST_SRC);
        f.fill_rect_blend(dx + 3, dy + 3, TILE - 6, TILE - 6, LAST_DST);
    } else if let Some(m) = history.last() {
        let (dx, dy) = tile_origin(disp(m.dst));
        f.fill_rect_blend(dx + 3, dy + 3, TILE - 6, TILE - 6, LAST_DST);
    }
    // pieces (with slide animation while playing)
    let mut sliding: Option<(Piece, i32, i32)> = None;
    if status == Phase::Playing && progress < 1000 {
        if let Some(m) = history.last() {
            // The piece now on dst slides from src.
            if let Some(p) = board[m.dst as usize] {
                let (sx, sy) = tile_origin(disp(m.src));
                let (dx, dy) = tile_origin(disp(m.dst));
                let t = progress as f64 / 1000.0;
                let e = 1.0 - (1.0 - t) * (1.0 - t);
                let cx = (sx as f64 + 32.0 + (dx as f64 - sx as f64) * e) as i32;
                let cy = (sy as f64 + 32.0 + (dy as f64 - sy as f64) * e) as i32;
                sliding = Some((p, cx, cy));
            }
        }
    }
    for sq in 0..CELLS as u8 {
        // Skip the destination piece while it slides; it is drawn later.
        if sliding.is_some() {
            if let Some(m) = history.last() {
                if sq == m.dst {
                    continue; // drawn later at interpolated spot
                }
            }
        }
        if let Some(p) = board[sq as usize] {
            let (x0, y0) = tile_origin(disp(sq));
            draw_piece(&mut f, x0 as i32 + 32, y0 as i32 + 32, p);
        }
    }
    if let Some((p, cx, cy)) = sliding {
        draw_piece(&mut f, cx, cy, p);
    }
    // side-to-move pip
    let pip = match to_play {
        Side::Red => RED_MAIN,
        Side::Blue => BLUE_MAIN,
    };
    if status == Phase::Playing {
        // bottom corner triangle in display space
        for k in 0..18 {
            for x in 0..(18 - k) {
                f.put(WIDTH - 1 - x, HEIGHT - 1 - k, pip);
            }
        }
    }
    // terminal banner
    if status != Phase::Playing {
        let line1 = match status {
            Phase::Won => match winner {
                Some(Side::Red) => "RED WINS",
                Some(Side::Blue) => "BLUE WINS",
                None => "WON",
            },
            Phase::Drawn => "DRAW",
            Phase::Forfeited => "FORFEIT",
            Phase::Playing => "",
        };
        let line2 = match reason {
            "den" => "DEN",
            "elimination" => "ELIMINATION",
            "immobilization" => "NO MOVES",
            "repetition" => "REPETITION",
            "no-capture" => "NO CAPTURE",
            "timeout" => "TIMEOUT",
            "trap" => "TRAP",
            "invalid-move" => "BAD MOVE",
            s => s,
        };
        let y0 = HEIGHT / 2 - 56;
        f.fill_rect_blend(28, y0, WIDTH - 56, 112, [20, 30, 25, 235]);
        // gold frame
        for x in 28..WIDTH - 28 {
            f.put(x, y0, GOLD);
            f.put(x, y0 + 1, GOLD);
            f.put(x, y0 + 111, GOLD);
            f.put(x, y0 + 110, GOLD);
        }
        for y in y0..y0 + 112 {
            f.put(28, y, GOLD);
            f.put(29, y, GOLD);
            f.put(WIDTH - 29, y, GOLD);
            f.put(WIDTH - 28, y, GOLD);
        }
        f.text_centered(line1, WIDTH / 2, y0 + 18, 3, [255, 250, 235]);
        if !line2.is_empty() && line2.len() * 6 * 2 - 2 < WIDTH - 80 {
            f.text_centered(line2, WIDTH / 2, y0 + 62, 2, GOLD);
        }
    } else {
        // reason-free settled frames stay clean; show quiet-draw countdown dot row? skip.
        let _ = (winner, reason);
    }
    f.buf
}

/// Draw terrain of wire square `sq` at display cell `cell`.
fn draw_tile_cell(f: &mut Frame, cell: u8, sq: u8) {
    let (x0, y0) = tile_origin(cell);
    draw_tile_at(f, x0, y0, sq);
}
