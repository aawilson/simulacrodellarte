//! Small drawing and input helpers on top of macroquad.

use macroquad::prelude::*;

pub const INK: Color = Color::new(0.13, 0.07, 0.16, 1.0);
pub const PANEL: Color = Color::new(0.16, 0.09, 0.20, 1.0);
pub const RAISED: Color = Color::new(0.27, 0.17, 0.33, 1.0);
pub const PAPER: Color = Color::new(1.0, 0.97, 0.90, 1.0);
pub const SKY: Color = Color::new(0.97, 0.74, 0.22, 1.0);
pub const ALARM: Color = Color::new(0.93, 0.30, 0.16, 1.0);
pub const CRIMSON: Color = Color::new(0.80, 0.10, 0.20, 1.0);
pub const NAVY: Color = Color::new(0.09, 0.33, 0.60, 1.0);

pub fn mix(a: Color, b: Color, t: f32) -> Color {
    let t = t.clamp(0.0, 1.0);
    Color::new(a.r + (b.r - a.r) * t, a.g + (b.g - a.g) * t, a.b + (b.b - a.b) * t, a.a + (b.a - a.a) * t)
}

pub fn fade(c: Color, a: f32) -> Color {
    Color::new(c.r, c.g, c.b, c.a * a)
}

pub struct Ui {
    pub text: Font,
    pub title: Font,
    /// Where the screen was pressed this frame.
    pub taps: Vec<Vec2>,
    pub touch_seen: bool,
}

/// Turns a panel round for a player sitting on the far side of a phone.
#[derive(Clone, Copy)]
pub struct Turn {
    pub on: bool,
    pub center: Vec2,
}

impl Turn {
    pub const NONE: Turn = Turn { on: false, center: Vec2::ZERO };

    pub fn rect(&self, r: Rect) -> Rect {
        if !self.on {
            return r;
        }
        Rect::new(2.0 * self.center.x - r.x - r.w, 2.0 * self.center.y - r.y - r.h, r.w, r.h)
    }

    pub fn point(&self, p: Vec2) -> Vec2 {
        if self.on {
            2.0 * self.center - p
        } else {
            p
        }
    }
}

impl Ui {
    pub fn new() -> Ui {
        let load = |bytes: &[u8]| load_ttf_font_from_bytes(bytes).expect("bundled font");
        let text = load(include_bytes!("../assets/AlegreyaSans-ExtraBold.ttf"));
        // Draw common letters ahead of time, so text never blinks in the middle of a fight.
        let letters: Vec<char> = (' '..='~').collect();
        for size in 14..=21 {
            text.populate_font_cache(&letters, (size as f32 * screen_dpi_scale()).ceil() as u16);
        }
        Ui { text, title: load(include_bytes!("../assets/IMFell.ttf")), taps: Vec::new(), touch_seen: false }
    }

    pub fn read_input(&mut self) {
        self.taps.clear();
        for t in touches() {
            self.touch_seen = true;
            if t.phase == TouchPhase::Started {
                self.taps.push(t.position);
            }
        }
        if is_mouse_button_pressed(MouseButton::Left) && self.taps.is_empty() {
            self.taps.push(mouse_position().into());
        }
    }

    pub fn tapped(&mut self, r: Rect) -> bool {
        match self.taps.iter().position(|p| r.contains(*p)) {
            Some(i) => {
                self.taps.remove(i);
                true
            }
            None => false,
        }
    }

    pub fn width(&self, s: &str, size: f32) -> f32 {
        measure_text(s, Some(&self.text), size as u16, 1.0).width
    }

    fn draw(&self, font: &Font, s: &str, center: Vec2, size: f32, color: Color, turn: Turn) -> f32 {
        let w = measure_text(s, Some(font), size as u16, 1.0).width;
        let c = turn.point(center);
        let drop = size * 0.31;
        let (x, y, rotation) =
            if turn.on { (c.x + w / 2.0, c.y - drop, std::f32::consts::PI) } else { (c.x - w / 2.0, c.y + drop, 0.0) };
        draw_text_ex(
            s,
            x,
            y,
            TextParams { font: Some(font), font_size: size as u16, color, rotation, ..Default::default() },
        );
        w
    }

    pub fn centered(&self, s: &str, center: Vec2, size: f32, color: Color, turn: Turn) -> f32 {
        self.draw(&self.text, s, center, size, color, turn)
    }

    pub fn heading(&self, s: &str, center: Vec2, size: f32, color: Color) -> f32 {
        self.draw(&self.title, s, center, size, color, Turn::NONE)
    }

    pub fn left(&self, s: &str, x: f32, mid_y: f32, size: f32, color: Color) {
        let w = self.width(s, size);
        self.centered(s, vec2(x + w / 2.0, mid_y), size, color, Turn::NONE);
    }

    pub fn right(&self, s: &str, x: f32, mid_y: f32, size: f32, color: Color) {
        let w = self.width(s, size);
        self.centered(s, vec2(x - w / 2.0, mid_y), size, color, Turn::NONE);
    }

    pub fn wrap(&self, s: &str, size: f32, max: f32) -> Vec<String> {
        let mut lines = vec![String::new()];
        for word in s.split(' ') {
            let last = lines.last_mut().unwrap();
            let joined = if last.is_empty() { word.to_string() } else { format!("{last} {word}") };
            if last.is_empty() || self.width(&joined, size) <= max {
                *last = joined;
            } else {
                lines.push(word.to_string());
            }
        }
        lines
    }

    /// Centered, wrapped text whose first line is centered on `top`. Returns the height used.
    pub fn paragraph(&self, s: &str, top: Vec2, size: f32, max: f32, color: Color, turn: Turn) -> f32 {
        let lines = self.wrap(s, size, max);
        for (i, line) in lines.iter().enumerate() {
            self.centered(line, top + vec2(0.0, i as f32 * size * 1.12), size, color, turn);
        }
        lines.len() as f32 * size * 1.12
    }

    pub fn button(&mut self, r: Rect, label: &str, size: f32, fill: Color, ink: Color) -> bool {
        round_rect(r, 8.0, fill);
        self.centered(label, r.center(), size, ink, Turn::NONE);
        self.tapped(r)
    }
}

pub fn round_rect(r: Rect, radius: f32, c: Color) {
    let q = radius.min(r.w / 2.0).min(r.h / 2.0);
    draw_rectangle(r.x + q, r.y, r.w - 2.0 * q, r.h, c);
    draw_rectangle(r.x, r.y + q, q, r.h - 2.0 * q, c);
    draw_rectangle(r.x + r.w - q, r.y + q, q, r.h - 2.0 * q, c);
    for (x, y, a) in [
        (r.x + q, r.y + q, 180.0),
        (r.x + r.w - q, r.y + q, 270.0),
        (r.x + r.w - q, r.y + r.h - q, 0.0),
        (r.x + q, r.y + r.h - q, 90.0),
    ] {
        let point = |deg: f32| vec2(x + q * deg.to_radians().cos(), y + q * deg.to_radians().sin());
        for i in 0..6 {
            let d = a + i as f32 * 15.0;
            draw_triangle(vec2(x, y), point(d), point(d + 15.0), c);
        }
    }
}

/// A limb: a thick line with round ends, tapering from `wa` to `wb`.
pub fn limb(a: Vec2, b: Vec2, wa: f32, wb: f32, c: Color) {
    let n = (b - a).normalize_or_zero().perp();
    let (p, q, r, s) = (a + n * wa / 2.0, a - n * wa / 2.0, b - n * wb / 2.0, b + n * wb / 2.0);
    draw_triangle(p, q, r, c);
    draw_triangle(p, r, s, c);
    draw_circle(a.x, a.y, wa / 2.0, c);
    draw_circle(b.x, b.y, wb / 2.0, c);
}

pub fn quad(a: Vec2, b: Vec2, c: Vec2, d: Vec2, col: Color) {
    draw_triangle(a, b, c, col);
    draw_triangle(a, c, d, col);
}
