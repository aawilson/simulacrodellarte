//! Drawing a fencer from a handful of joint positions, in units of body height.

use crate::ui::*;
use duel_core::{Act, Blow, Line, Seen};
use macroquad::prelude::*;

#[derive(Clone, Copy)]
pub struct Pose {
    front: f32,
    back: f32,
    hip: Vec2,
    lean: f32,
    hand: Vec2,
    /// Sword angle in radians. Zero points straight at the opponent, positive is up.
    angle: f32,
}

const fn pose(front: f32, back: f32, hip: (f32, f32), lean: f32, hand: (f32, f32), angle: f32) -> Pose {
    Pose { front, back, hip: Vec2::new(hip.0, hip.1), lean, hand: Vec2::new(hand.0, hand.1), angle }
}

const LUNGE: Pose = pose(0.64, -0.30, (0.34, 0.36), 0.20, (0.88, 0.70), 0.0);
const THRUST: Pose = pose(0.34, -0.20, (0.10, 0.45), 0.13, (0.54, 0.70), 0.0);
const WINDUP: Pose = pose(0.30, -0.20, (0.07, 0.45), 0.07, (0.36, 0.69), 0.04);
const ADVANCE: Pose = pose(0.44, -0.24, (0.18, 0.42), 0.12, (0.56, 0.69), 0.02);
const COUNTER: Pose = pose(0.20, -0.24, (-0.02, 0.45), 0.10, (0.45, 0.78), -0.08);
const DOWN: Pose = pose(0.18, -0.26, (-0.06, 0.24), 0.17, (0.30, 0.22), -0.35);
const SALUTE: Pose = pose(0.10, -0.10, (0.0, 0.50), -0.02, (0.17, 0.80), 1.40);

pub fn guard(line: Line) -> Pose {
    match line {
        Line::Inside => pose(0.22, -0.20, (0.0, 0.46), 0.02, (0.29, 0.56), 0.20),
        Line::Outside => pose(0.22, -0.20, (0.0, 0.46), 0.02, (0.29, 0.74), 0.02),
    }
}

/// The pose for an action in progress. `landing` is true only on the beat a strike arrives,
/// and `elapsed` counts finished beats, so a feint and a strike start out identical.
pub fn for_act(act: Act, elapsed: u32, landing: bool, blade: Line) -> Pose {
    match act {
        Act::Hold => guard(blade),
        Act::StepIn => Pose { front: 0.32, lean: 0.05, ..guard(blade) },
        Act::StepOut => Pose { back: -0.32, lean: -0.03, ..guard(blade) },
        Act::Gain(Line::Inside) => pose(0.24, -0.20, (0.03, 0.46), 0.06, (0.40, 0.60), 0.16),
        Act::Gain(Line::Outside) => pose(0.24, -0.20, (0.03, 0.46), 0.06, (0.40, 0.76), 0.0),
        Act::Disengage => pose(0.22, -0.20, (0.0, 0.46), 0.03, (0.31, 0.65), -0.40),
        Act::Parry { fooled: true, .. } => pose(0.16, -0.24, (-0.04, 0.46), -0.06, (0.10, 0.66), 1.75),
        Act::Parry { line: Line::Inside, .. } => pose(0.20, -0.22, (-0.02, 0.45), 0.0, (0.28, 0.54), 0.85),
        Act::Parry { line: Line::Outside, .. } => pose(0.20, -0.22, (-0.02, 0.45), 0.0, (0.30, 0.78), 0.60),
        Act::Feint => WINDUP,
        Act::Counter => COUNTER,
        Act::Strike { lunge: true, .. } if landing => LUNGE,
        Act::Strike { .. } if landing => THRUST,
        Act::Strike { .. } if elapsed < 2 => WINDUP,
        Act::Strike { .. } => ADVANCE,
        Act::Recover { extended: true } => Pose { hand: vec2(0.78, 0.52), angle: -0.25, ..LUNGE },
        Act::Recover { extended: false } => pose(0.22, -0.20, (0.0, 0.45), 0.04, (0.30, 0.48), -0.45),
    }
}

pub fn for_blow(blow: Blow) -> Pose {
    match blow {
        Blow::Lunge => LUNGE,
        Blow::Thrust => THRUST,
        Blow::CounterAttack | Blow::CounterDisengage => COUNTER,
    }
}

pub fn down() -> Pose {
    DOWN
}
pub fn salute() -> Pose {
    SALUTE
}
pub fn showing(seen: Seen, blade: Line) -> Pose {
    match seen {
        Seen::Body => WINDUP,
        _ => guard(blade),
    }
}

impl Pose {
    pub fn toward(&mut self, to: Pose, k: f32) {
        let l = |a: f32, b: f32| a + (b - a) * k;
        *self = Pose {
            front: l(self.front, to.front),
            back: l(self.back, to.back),
            hip: self.hip.lerp(to.hip, k),
            lean: l(self.lean, to.lean),
            hand: self.hand.lerp(to.hand, k),
            angle: l(self.angle, to.angle),
        };
    }
}

fn joint(a: Vec2, b: Vec2, len: f32, side: f32) -> Vec2 {
    let mid = (a + b) / 2.0;
    let d = b - a;
    let half = d.length() / 2.0;
    let out = (len * len - half * half).max(0.0).sqrt();
    mid + d.normalize_or_zero().perp() * out * side
}

/// `foot` is the point on the ground under the fencer, `h` the body height in pixels and
/// `dir` is 1 when facing right.
pub fn draw(p: &Pose, foot: Vec2, h: f32, dir: f32, coat: Color, t: f32) {
    let at = |v: Vec2| vec2(foot.x + v.x * h * dir, foot.y - v.y * h);
    let breathe = (t * 2.2 + dir).sin() * 0.004;
    let hip = p.hip + vec2(0.0, breathe);
    let shoulder = hip + vec2(p.lean, (0.30f32.powi(2) - p.lean * p.lean).max(0.0).sqrt());
    let head = shoulder + vec2(0.03 + p.lean * 0.25, 0.115);
    let (front, back) = (vec2(p.front, 0.03), vec2(p.back, 0.03));
    let dark = mix(coat, INK, 0.55);
    let deep = mix(coat, INK, 0.28);
    let skin = Color::new(0.93, 0.72, 0.56, 1.0);
    let boot = Color::new(0.22, 0.12, 0.12, 1.0);

    draw_ellipse(
        foot.x + (p.front + p.back) / 2.0 * h * dir,
        foot.y,
        h * (0.16 + (p.front - p.back) / 2.0),
        h * 0.03,
        0.0,
        fade(INK, 0.28),
    );

    // Cape, behind everything.
    let sway = (t * 1.7).sin() * 0.012;
    quad(
        at(shoulder + vec2(0.05, 0.02)),
        at(shoulder + vec2(-0.08, 0.0)),
        at(hip + vec2(-0.24 + sway, -0.08)),
        at(hip + vec2(-0.05, -0.10)),
        dark,
    );

    // Back arm, raised for balance.
    let off_elbow = shoulder + vec2(-0.13, -0.02);
    let off_hand = off_elbow + vec2(-0.05, 0.13);
    limb(at(shoulder), at(off_elbow), h * 0.07, h * 0.055, dark);
    limb(at(off_elbow), at(off_hand), h * 0.05, h * 0.038, dark);
    draw_circle(at(off_hand).x, at(off_hand).y, h * 0.024, skin);

    let s = -dir;
    for (foot_pos, near) in [(back, false), (front, true)] {
        let ankle = foot_pos + vec2(0.0, 0.03);
        let (ha, aa) = (at(hip), at(ankle));
        let knee = joint(ha, aa, h * 0.25, s);
        let breeches = if near { deep } else { dark };
        limb(ha, knee, h * 0.13, h * 0.085, breeches);
        limb(knee, aa, h * 0.07, h * 0.05, if near { PAPER } else { mix(PAPER, INK, 0.25) });
        limb(aa.lerp(knee, 0.45), aa, h * 0.068, h * 0.055, boot);
        limb(aa + vec2(0.0, h * 0.012), at(foot_pos + vec2(0.075, 0.005)), h * 0.05, h * 0.032, boot);
    }

    // Doublet.
    limb(at(hip + vec2(0.0, 0.02)), at(shoulder - vec2(0.0, 0.03)), h * 0.125, h * 0.155, coat);
    limb(at(hip + vec2(-0.055, 0.035)), at(hip + vec2(0.06, 0.03)), h * 0.035, h * 0.035, boot);
    for i in 1..4 {
        let b = hip.lerp(shoulder, i as f32 * 0.25) + vec2(0.045, 0.0);
        draw_circle(at(b).x, at(b).y, h * 0.008, PAPER);
    }

    // Head, ruff, hat and feather.
    limb(at(head - vec2(0.065, 0.062)), at(head + vec2(0.055, -0.068)), h * 0.045, h * 0.045, PAPER);
    draw_circle(at(head).x, at(head).y, h * 0.058, skin);
    limb(at(head + vec2(0.045, -0.035)), at(head + vec2(0.055, -0.06)), h * 0.025, h * 0.01, boot);
    draw_circle(at(head + vec2(0.035, 0.008)).x, at(head + vec2(0.035, 0.008)).y, h * 0.007, INK);
    limb(at(head + vec2(-0.10, 0.035)), at(head + vec2(0.11, 0.045)), h * 0.022, h * 0.016, boot);
    limb(at(head + vec2(-0.035, 0.06)), at(head + vec2(0.035, 0.062)), h * 0.065, h * 0.06, boot);
    let tip = head + vec2(-0.19, 0.10 + sway);
    limb(at(head + vec2(-0.02, 0.07)), at(head + vec2(-0.11, 0.125)), h * 0.02, h * 0.036, PAPER);
    limb(at(head + vec2(-0.11, 0.125)), at(tip), h * 0.036, h * 0.012, PAPER);

    // Sword, then the arm over its hilt.
    let (c, sn) = (p.angle.cos(), p.angle.sin());
    let along = vec2(c, sn);
    let across = vec2(-sn, c);
    let hand = p.hand;
    let point = hand + along * 0.62;
    draw_line(at(hand).x, at(hand).y, at(point).x, at(point).y, (h * 0.022).max(3.5), INK);
    draw_line(at(hand).x, at(hand).y, at(point).x, at(point).y, (h * 0.010).max(1.6), WHITE);
    let sh = at(shoulder - vec2(0.0, 0.02));
    let ha = at(hand);
    let elbow = joint(sh, ha, h * 0.185, dir);
    limb(sh, elbow, h * 0.082, h * 0.062, deep);
    limb(elbow, ha, h * 0.06, h * 0.042, deep);
    draw_circle(ha.x, ha.y, h * 0.027, PAPER);
    let guard_at = hand + along * 0.03;
    limb(at(guard_at + across * 0.06), at(guard_at - across * 0.06), h * 0.014, h * 0.014, INK);
    draw_circle_lines(at(guard_at).x, at(guard_at).y, h * 0.034, (h * 0.01).max(1.5), INK);
}
