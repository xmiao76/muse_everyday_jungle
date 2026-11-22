//! Software RGBA renderer: 448x576, 64px squares, opaque alpha.
//! Used by the Arena component; the standalone Canvas board mirrors this
//! palette/geometry so both boards are recognizably the same game.
use crate::*;

pub const FRAME_W: usize = 448;
pub const FRAME_H: usize = 576;
pub const CELL: usize = 64;

pub type Rgba = [u8; 4];
pub const INK: Rgba = [32, 42, 36, 255];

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
        'J' => [0b00111, 0b00010, 0b00010, 0b00010, 0b00010, 0b10010, 0b01100],
        'K' => [0b10001, 0b10010, 0b10100, 0b11000, 0b10100, 0b10010, 0b10001],
        'L' => [0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b11111],
        'M' => [0b10001, 0b11011, 0b10101, 0b10101, 0b10001, 0b10001, 0b10001],
        'N' => [0b10001, 0b11001, 0b10101, 0b10011, 0b10001, 0b10001, 0b10001],
        'O' => [0b01110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110],
        'P' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10000, 0b10000, 0b10000],
        'Q' => [0b01110, 0b10001, 0b10001, 0b10001, 0b10101, 0b10010, 0b01101],
        'R' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10100, 0b10010, 0b10001],
        'S' => [0b01111, 0b10000, 0b10000, 0b01110, 0b00001, 0b00001, 0b11110],
        'T' => [0b11111, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100],
        'U' => [0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110],
        'V' => [0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01010, 0b00100],
        'W' => [0b10001, 0b10001, 0b10001, 0b10101, 0b10101, 0b11011, 0b10001],
        'X' => [0b10001, 0b01010, 0b00100, 0b00100, 0b00100, 0b01010, 0b10001],
        'Y' => [0b10001, 0b01010, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100],
        'Z' => [0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b10000, 0b11111],
        '0' => [0b01110, 0b10001, 0b10011, 0b10101, 0b11001, 0b10001, 0b01110],
        '1' => [0b00100, 0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110],
        '2' => [0b01110, 0b10001, 0b00001, 0b00110, 0b01000, 0b10000, 0b11111],
        '3' => [0b11111, 0b00010, 0b00100, 0b00010, 0b00001, 0b10001, 0b01110],
        '4' => [0b00010, 0b00110, 0b01010, 0b10010, 0b11111, 0b00010, 0b00010],
        '5' => [0b11111, 0b10000, 0b11110, 0b00001, 0b00001, 0b10001, 0b01110],
        '6' => [0b00110, 0b01000, 0b10000, 0b11110, 0b10001, 0b10001, 0b01110],
        '7' => [0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b01000, 0b01000],
        '8' => [0b01110, 0b10001, 0b10001, 0b01110, 0b10001, 0b10001, 0b01110],
        '9' => [0b01110, 0b10001, 0b10001, 0b01111, 0b00001, 0b00010, 0b01100],
        '-' => [0, 0, 0, 0b01110, 0, 0, 0],
        '.' => [0, 0, 0, 0, 0, 0b01100, 0b01100],
        ':' => [0, 0b01100, 0b01100, 0, 0b01100, 0b01100, 0],
        '/' => [0b00001, 0b00010, 0b00010, 0b00100, 0b01000, 0b01000, 0b10000],
        _ => [0; 7],
    }
}

pub fn text_width(text: &str, scale: usize) -> usize {
    if text.is_empty() { 0 } else { text.len() * 6 * scale - scale }
}

pub struct Canvas {
    pub px: Vec<u8>,
}
impl Canvas {
    pub fn new() -> Canvas {
        Canvas { px: vec![0u8; FRAME_W * FRAME_H * 4] }
    }
    pub fn set(&mut self, x: i32, y: i32, c: Rgba) {
        if x >= 0 && y >= 0 && (x as usize) < FRAME_W && (y as usize) < FRAME_H {
            let i = ((y as usize) * FRAME_W + x as usize) * 4;
            self.px[i..i + 4].copy_from_slice(&c);
        }
    }
    pub fn blend(&mut self, x: i32, y: i32, c: Rgba, alpha: f32) {
        if x >= 0 && y >= 0 && (x as usize) < FRAME_W && (y as usize) < FRAME_H {
            let i = ((y as usize) * FRAME_W + x as usize) * 4;
            for k in 0..3 {
                self.px[i + k] = ((self.px[i + k] as f32) * (1.0 - alpha) + (c[k] as f32) * alpha) as u8;
            }
            self.px[i + 3] = 255;
        }
    }
    pub fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: Rgba) {
        for yy in y..y + h {
            for xx in x..x + w {
                self.set(xx, yy, c);
            }
        }
    }
    pub fn circle(&mut self, cx: i32, cy: i32, r: i32, c: Rgba) {
        for yy in cy - r..=cy + r {
            for xx in cx - r..=cx + r {
                let (dx, dy) = (xx - cx, yy - cy);
                if dx * dx + dy * dy <= r * r {
                    self.set(xx, yy, c);
                }
            }
        }
    }
    pub fn ring(&mut self, cx: i32, cy: i32, r: i32, thick: i32, c: Rgba) {
        for yy in cy - r - thick..=cy + r + thick {
            for xx in cx - r - thick..=cx + r + thick {
                let (dx, dy) = (xx - cx, yy - cy);
                let d2 = dx * dx + dy * dy;
                if d2 <= (r + thick) * (r + thick) && d2 > (r - thick) * (r - thick) {
                    self.set(xx, yy, c);
                }
            }
        }
    }
    pub fn line(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, thick: i32, c: Rgba) {
        let steps = (x1 - x0).abs().max((y1 - y0).abs()).max(1);
        for i in 0..=steps {
            let x = x0 + (x1 - x0) * i / steps;
            let y = y0 + (y1 - y0) * i / steps;
            self.circle(x, y, thick, c);
        }
    }
    pub fn text(&mut self, x: i32, y: i32, text: &str, scale: i32, c: Rgba) {
        let mut cx = x;
        for ch in text.chars() {
            let g = glyph(ch.to_ascii_uppercase());
            for row in 0..7i32 {
                for col in 0..5i32 {
                    if (g[row as usize] >> (4 - col)) & 1 == 1 {
                        self.rect(cx + col * scale, y + row * scale, scale, scale, c);
                    }
                }
            }
            cx += 6 * scale;
        }
    }
    pub fn text_centered(&mut self, cx: i32, y: i32, text: &str, scale: i32, c: Rgba) {
        let w = text_width(text, scale as usize) as i32;
        self.text(cx - w / 2, y, text, scale, c);
    }
}

fn tile_base(sq: u8) -> Rgba {
    let (r, c) = ((sq / 7) as usize, (sq % 7) as usize);
    if is_water(sq) {
        if (r + c) % 2 == 0 { [58, 124, 165, 255] } else { [50, 112, 152, 255] }
    } else if is_den(sq) {
        [122, 84, 48, 255]
    } else if is_trap(sq) {
        if (r + c) % 2 == 0 { [232, 196, 128, 255] } else { [226, 188, 118, 255] }
    } else if (r + c) % 2 == 0 {
        [233, 216, 164, 255]
    } else {
        [222, 203, 144, 255]
    }
}

fn draw_animal_face(cv: &mut Canvas, kind: Animal, cx: i32, cy: i32, cream: Rgba, dark: Rgba) {
    match kind {
        Animal::Lion => {
            // mane
            for a in 0..12 {
                let ang = (a as f32) * std::f32::consts::PI / 6.0;
                let x = cx + (ang.cos() * 15.0) as i32;
                let y = cy + (ang.sin() * 15.0) as i32;
                cv.circle(x, y, 5, [176, 116, 44, 255]);
            }
        }
        Animal::Elephant => {
            cv.circle(cx - 13, cy - 2, 7, cream);
            cv.circle(cx + 13, cy - 2, 7, cream);
        }
        _ => {}
    }
    // ears
    match kind {
        Animal::Cat | Animal::Wolf | Animal::Leopard | Animal::Tiger => {
            // pointed ears (triangles approximated by shrinking rows)
            for i in 0..6 {
                cv.rect(cx - 12 + i / 2, cy - 16 + i, 3, 1, cream);
                cv.rect(cx + 9 - i / 2, cy - 16 + i, 3, 1, cream);
            }
        }
        Animal::Dog => {
            cv.rect(cx - 15, cy - 12, 5, 11, cream);
            cv.rect(cx + 10, cy - 12, 5, 11, cream);
        }
        Animal::Rat => {
            cv.circle(cx - 10, cy - 12, 5, cream);
            cv.circle(cx + 10, cy - 12, 5, cream);
        }
        Animal::Elephant | Animal::Lion => {}
    }
    // face
    cv.circle(cx, cy, 11, cream);
    // kind-specific markings
    match kind {
        Animal::Tiger => {
            cv.line(cx - 7, cy - 13, cx - 7, cy - 8, 1, dark);
            cv.line(cx, cy - 14, cx, cy - 9, 1, dark);
            cv.line(cx + 7, cy - 13, cx + 7, cy - 8, 1, dark);
        }
        Animal::Leopard => {
            cv.circle(cx - 7, cy - 6, 1, dark);
            cv.circle(cx + 5, cy - 9, 1, dark);
            cv.circle(cx + 8, cy, 1, dark);
            cv.circle(cx - 9, cy + 2, 1, dark);
        }
        Animal::Elephant => {
            cv.line(cx, cy - 2, cx, cy + 11, 2, cream);
            cv.line(cx, cy + 9, cx - 3, cy + 13, 1, cream);
            cv.line(cx - 6, cy + 6, cx - 8, cy + 10, 1, [255, 255, 255, 255]);
            cv.line(cx + 6, cy + 6, cx + 8, cy + 10, 1, [255, 255, 255, 255]);
        }
        Animal::Rat => {
            cv.line(cx + 10, cy + 6, cx + 19, cy + 11, 1, cream);
            cv.line(cx - 14, cy, cx - 18, cy - 1, 0, dark);
            cv.line(cx - 14, cy + 3, cx - 18, cy + 4, 0, dark);
        }
        Animal::Cat | Animal::Wolf => {
            cv.line(cx - 14, cy + 1, cx - 18, cy, 0, dark);
            cv.line(cx + 14, cy + 1, cx + 18, cy, 0, dark);
        }
        _ => {}
    }
    // eyes + nose/muzzle
    cv.circle(cx - 4, cy - 3, 1, dark);
    cv.circle(cx + 4, cy - 3, 1, dark);
    if kind != Animal::Elephant {
        cv.circle(cx, cy + 3, 2, dark);
        cv.line(cx - 4, cy + 8, cx + 4, cy + 8, 0, dark);
    }
}

fn draw_piece(cv: &mut Canvas, piece: Piece, x: i32, y: i32) {
    let (cx, cy) = (x + 32, y + 28);
    let (fill, edge, cream) = match piece.owner {
        Side::Red => ([192, 57, 43, 255], [120, 28, 20, 255], [250, 232, 205, 255]),
        Side::Blue => ([36, 103, 160, 255], [18, 54, 92, 255], [222, 238, 250, 255]),
    };
    // shadow
    cv.circle(cx + 2, cy + 3, 27, [0, 0, 0, 255]);
    // (shadow softened by drawing at low contrast color instead)
    cv.circle(cx, cy, 27, edge);
    cv.circle(cx, cy, 24, fill);
    draw_animal_face(cv, piece.kind, cx, cy - 4, cream, INK);
    // rank pips
    for i in 0..piece.kind.rank() {
        cv.set(cx - 21 + i * 3, y + 8, [255, 255, 255, 255]);
    }
    // label plate with the short English name — readable on both colours
    let label = piece.kind.short().to_ascii_uppercase();
    let w = text_width(&label, 1) as i32;
    cv.rect(cx - w / 2 - 3, cy + 13, w + 6, 11, [24, 30, 27, 255]);
    cv.text(cx - w / 2, cy + 15, &label, 1, [255, 255, 255, 255]);
}

pub struct FrameInfo {
    pub board: Board,
    pub last_move: Option<(u8, u8)>,
    pub status: Phase,
    pub winner: Option<Side>,
    pub reason: String,
}

/// Render one settled (or settled-fallback) frame. Flip maps square i to 62-i.
pub fn render_frame(info: &FrameInfo, flipped: bool, progress: u16) -> Vec<u8> {
    let mut cv = Canvas::new();
    for sq in 0u8..63 {
        let disp = if flipped { 62 - sq } else { sq };
        let (x, y) = (((disp % 7) as i32) * 64, ((disp / 7) as i32) * 64);
        cv.rect(x, y, 64, 64, tile_base(sq));
        if is_water(sq) {
            // waves
            for k in 0..8 {
                let wx = x + 8 + k * 6;
                let wy = y + 20 + ((k % 2) * 3);
                cv.line(wx, wy, wx + 4, wy, 0, [150, 200, 228, 255]);
                let wy2 = y + 42 + (((k + 1) % 2) * 3);
                cv.line(wx, wy2, wx + 4, wy2, 0, [150, 200, 228, 255]);
            }
        }
        if is_trap(sq) {
            cv.ring(x + 32, y + 32, 17, 1, [168, 92, 32, 255]);
            cv.line(x + 24, y + 24, x + 40, y + 40, 1, [168, 92, 32, 255]);
            cv.line(x + 40, y + 24, x + 24, y + 40, 1, [168, 92, 32, 255]);
        }
        if is_den(sq) {
            cv.rect(x + 12, y + 18, 40, 34, [84, 56, 30, 255]);
            cv.rect(x + 16, y + 22, 32, 26, [52, 36, 20, 255]);
            for i in 0..8 {
                cv.rect(x + 12 + i * 3, y + 14 - (i % 2), 20 - i, 3, [84, 56, 30, 255]);
            }
            cv.circle(x + 32, y + 32, 6, [240, 205, 120, 255]);
            cv.circle(x + 32, y + 32, 3, [84, 56, 30, 255]);
        }
        // grid
        cv.rect(x, y, 64, 1, [96, 110, 84, 255]);
        cv.rect(x, y, 1, 64, [96, 110, 84, 255]);
    }
    cv.rect(0, FRAME_H as i32 - 1, FRAME_W as i32, 1, [96, 110, 84, 255]);
    cv.rect(FRAME_W as i32 - 1, 0, 1, FRAME_H as i32, [96, 110, 84, 255]);
    // last-move highlights
    if let Some((src, dst)) = info.last_move {
        for (sq, col, thick) in [(src, [255, 235, 150, 255], 2), (dst, [255, 200, 40, 255], 3)] {
            let disp = if flipped { 62 - sq } else { sq };
            let (x, y) = (((disp % 7) as i32) * 64, ((disp / 7) as i32) * 64);
            let _ = progress;
            cv.rect(x + 1, y + 1, 62, thick, col);
            cv.rect(x + 1, y + 61 - thick, 62, thick, col);
            cv.rect(x + 1, y + 1, thick, 62, col);
            cv.rect(x + 61 - thick, y + 1, thick, 62, col);
        }
    }
    // pieces
    for sq in 0u8..63 {
        if let Some(p) = info.board[sq as usize] {
            let disp = if flipped { 62 - sq } else { sq };
            let (x, y) = (((disp % 7) as i32) * 64, ((disp / 7) as i32) * 64);
            draw_piece(&mut cv, p, x, y);
        }
    }
    // terminal banner
    if info.status != Phase::Playing {
        let title = match (info.status, info.winner) {
            (Phase::Won, Some(Side::Red)) => "RED WINS",
            (Phase::Won, Some(Side::Blue)) => "BLUE WINS",
            (Phase::Forfeited, Some(Side::Red)) => "RED WINS",
            (Phase::Forfeited, Some(Side::Blue)) => "BLUE WINS",
            _ => "DRAW",
        };
        cv.rect(0, 258, FRAME_W as i32, 62, [24, 34, 29, 255]);
        cv.rect(0, 258, FRAME_W as i32, 2, [240, 205, 120, 255]);
        cv.rect(0, 318, FRAME_W as i32, 2, [240, 205, 120, 255]);
        cv.text_centered(224, 272, title, 2, [255, 235, 180, 255]);
        if !info.reason.is_empty() {
            cv.text_centered(224, 300, &info.reason, 1, [220, 230, 220, 255]);
        }
    }
    cv.px
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_size_and_opaque_and_flip() {
        let info = FrameInfo { board: opening_board(), last_move: None, status: Phase::Playing, winner: None, reason: String::new() };
        let a = render_frame(&info, false, 1000);
        assert_eq!(a.len(), 448 * 576 * 4);
        assert!(a.chunks(4).all(|p| p[3] == 255));
        let b = render_frame(&info, false, 1000);
        assert_eq!(a, b, "settled frame must be byte-stable");
        let f = render_frame(&info, true, 1000);
        assert_ne!(a, f, "flip must change the frame");
    }

    #[test]
    fn terminal_frame_draws() {
        let mut pos = Position::new_game(Side::Red);
        pos.apply((42, 35));
        let info = FrameInfo { board: pos.board, last_move: Some((42, 35)), status: Phase::Won, winner: Some(Side::Red), reason: "den".into() };
        let a = render_frame(&info, false, 1000);
        assert_eq!(a.len(), 1_032_192);
    }
}
