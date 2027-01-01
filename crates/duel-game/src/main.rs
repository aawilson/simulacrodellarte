//! Screens, input and drawing for the duel. All rules live in `duel-core`.

mod fencer;
mod ui;

use duel_core::ai::{self, Rng};
use duel_core::*;
use fencer::Pose;
use macroquad::prelude::*;
use ui::*;

fn window_conf() -> Conf {
    Conf {
        window_title: "Sword mastery".into(),
        window_width: 960,
        window_height: 640,
        high_dpi: true,
        sample_count: 4,
        ..Default::default()
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Computer,
    TwoPlayers,
}

enum Screen {
    Menu,
    Help,
    Play(Box<Play>),
}

struct Settings {
    pace: Pace,
    level: usize,
}

const LEVELS: [(&str, f32); 3] = [("Easy", 0.35), ("Fair", 0.75), ("Strong", 1.0)];

struct Play {
    mode: Mode,
    game: Match,
    skill: f32,
    rng: Rng,
    /// Milliseconds left in the window when the computer will commit.
    ai_at: Option<u32>,
    poses: Vec<Pose>,
    /// Smoothed drawing positions, in half-steps.
    shown: Vec<f32>,
    zoom: f32,
    alarm: f32,
    /// A press just before a window opens still counts.
    early: Vec<Option<(Choice, f64)>>,
    /// What each side last did, for the fighter's label.
    choices: Vec<Choice>,
    blows: Vec<(FighterId, Blow)>,
    note: Option<(String, f64)>,
    verdict: String,
    /// What went wrong for each fighter just before, to explain why they were open.
    slips: Vec<Option<&'static str>>,
}

/// Plain-language name of a choice, in two short lines.
fn label(choice: Choice, lunge: bool) -> (&'static str, &'static str) {
    let side = |l| if l == Line::Inside { "inside" } else { "outside" };
    match choice {
        Choice::Hold => ("Wait", "on guard"),
        Choice::StepIn => ("Step", "in"),
        Choice::StepOut => ("Step", "back"),
        Choice::Gain(l) => ("Gain", side(l)),
        Choice::Disengage => ("Switch", "line"),
        Choice::Parry(l) => ("Parry", side(l)),
        Choice::Feint => ("Feint", "an attack"),
        Choice::Counter => ("Counter", "the arm"),
        Choice::Strike(l) => (if lunge { "Lunge" } else { "Thrust" }, side(l)),
    }
}

fn key_for(player: usize, choice: Choice) -> (KeyCode, &'static str) {
    use Choice::*;
    use Line::*;
    if player == 0 {
        match choice {
            Strike(Inside) => (KeyCode::Q, "Q"),
            Strike(Outside) => (KeyCode::W, "W"),
            Parry(Inside) => (KeyCode::A, "A"),
            Parry(Outside) => (KeyCode::S, "S"),
            Gain(Inside) => (KeyCode::Z, "Z"),
            Gain(Outside) => (KeyCode::X, "X"),
            StepOut => (KeyCode::E, "E"),
            StepIn => (KeyCode::R, "R"),
            Disengage => (KeyCode::D, "D"),
            Feint => (KeyCode::F, "F"),
            Counter => (KeyCode::C, "C"),
            Hold => (KeyCode::V, "V"),
        }
    } else {
        match choice {
            Strike(Inside) => (KeyCode::U, "U"),
            Strike(Outside) => (KeyCode::I, "I"),
            Parry(Inside) => (KeyCode::J, "J"),
            Parry(Outside) => (KeyCode::K, "K"),
            Gain(Inside) => (KeyCode::M, "M"),
            Gain(Outside) => (KeyCode::Comma, ","),
            StepOut => (KeyCode::O, "O"),
            StepIn => (KeyCode::P, "P"),
            Disengage => (KeyCode::L, "L"),
            Feint => (KeyCode::Semicolon, ";"),
            Counter => (KeyCode::Period, "."),
            Hold => (KeyCode::Slash, "/"),
        }
    }
}

fn tint(choice: Choice) -> Color {
    match choice {
        Choice::Strike(_) => Color::new(0.82, 0.22, 0.20, 1.0),
        Choice::Parry(_) => Color::new(0.13, 0.42, 0.72, 1.0),
        Choice::Gain(_) => Color::new(0.80, 0.52, 0.08, 1.0),
        Choice::Counter | Choice::Feint => Color::new(0.52, 0.25, 0.60, 1.0),
        _ => Color::new(0.38, 0.30, 0.45, 1.0),
    }
}

impl Play {
    fn new(mode: Mode, settings: &Settings) -> Play {
        let game = Match::one_on_one(settings.pace);
        let seed = (macroquad::miniquad::date::now() * 1000.0) as u64;
        Play {
            mode,
            skill: LEVELS[settings.level].1,
            rng: Rng::new(seed),
            ai_at: None,
            poses: vec![fencer::salute(); 2],
            shown: game.duel.fighters().iter().map(|f| f.pos as f32).collect(),
            zoom: 0.0,
            alarm: 0.0,
            early: vec![None; 2],
            choices: vec![Choice::Hold; 2],
            blows: Vec::new(),
            note: None,
            verdict: String::new(),
            slips: vec![None; 2],
            game,
        }
    }

    fn humans(&self) -> usize {
        if self.mode == Mode::TwoPlayers {
            2
        } else {
            1
        }
    }

    /// Subject and possessive for a fighter.
    fn name(&self, f: FighterId) -> (&'static str, &'static str) {
        match (self.mode, f) {
            (Mode::Computer, 0) => ("You", "Your"),
            (_, 0) => ("Red", "Red's"),
            _ => ("Blue", "Blue's"),
        }
    }

    fn press(&mut self, me: FighterId, choice: Choice) {
        if self.game.can_choose(me) {
            self.game.commit(me, choice);
        } else if matches!(self.game.phase, Phase::Beat { left } if left < 120) {
            self.early[me] = Some((choice, get_time()));
        }
    }

    fn update(&mut self, dt: f32) {
        for me in 0..self.humans() {
            for choice in Choice::ALL {
                if is_key_pressed(key_for(me, choice).0) {
                    self.press(me, choice);
                }
            }
            if self.game.can_choose(me) {
                if let Some((choice, when)) = self.early[me].take() {
                    if get_time() - when < 0.2 {
                        self.game.commit(me, choice);
                    }
                }
            }
        }
        if self.mode == Mode::Computer {
            self.think();
        }
        let mut events = Vec::new();
        let fresh_exchange = matches!(self.game.phase, Phase::ExchangeOver { .. });
        self.game.tick(((dt * 1000.0).round() as u32).clamp(1, 50), &mut events);
        if fresh_exchange && matches!(self.game.phase, Phase::Salute { .. }) {
            self.blows.clear();
            self.note = None;
            self.choices = vec![Choice::Hold; 2];
            self.slips = vec![None; 2];
        }
        self.explain(&events);
        self.animate(dt);
    }

    fn think(&mut self) {
        const ME: FighterId = 1;
        if !self.game.can_choose(ME) {
            self.ai_at = None;
            return;
        }
        let Phase::Deciding { left, total, reaction } = self.game.phase else { return };
        let at = *self.ai_at.get_or_insert_with(|| {
            // A person needs a moment, so the computer takes one too.
            let (least, spread) = if reaction { (180.0, 320.0) } else { (250.0, 550.0) };
            let delay = (least + self.rng.unit() * spread).min(total as f32 * 0.7);
            total - delay as u32
        });
        if left <= at {
            let choice = ai::choose(&self.game.duel, ME, 0, self.skill, &mut self.rng);
            self.game.commit(ME, choice);
            self.ai_at = None;
        }
    }

    /// Turn what happened into a sentence, so a lost point teaches something.
    fn explain(&mut self, events: &[Event]) {
        let mut note = None;
        let mut hits = Vec::new();
        for e in events {
            match *e {
                Event::Started { who, choice } => {
                    self.choices[who] = choice;
                    self.slips[who] = None;
                }
                Event::Gained { who, line, .. } => {
                    let side = if line == Line::Inside { "inside" } else { "outside" };
                    let verb = if self.name(who).0 == "You" { "own" } else { "owns" };
                    note = Some(format!("{} {verb} the {side} line", self.name(who).0));
                }
                Event::Parried { who, attacker } => {
                    self.slips[attacker] = Some("strike was parried");
                    note =
                        Some(format!("{} parry stops {} blade. Strike back!", self.name(who).1, self.whose(attacker)));
                }
                Event::LineClosed { attacker, defender } => {
                    self.slips[attacker] = Some("strike ran into an owned line");
                    note = Some(format!(
                        "{} strike runs into the line {} owned",
                        self.name(attacker).1,
                        self.object(defender)
                    ));
                }
                Event::FellShort { attacker, lunge, .. } => {
                    self.slips[attacker] = Some(if lunge { "lunge fell short" } else { "thrust fell short" });
                    note = Some(format!("{} strike falls short", self.name(attacker).1));
                }
                Event::CounterMissed { who, against_owned_line } => {
                    self.slips[who] =
                        Some(if against_owned_line { "counter met an owned line" } else { "counter met nothing" });
                    note = Some(if against_owned_line {
                        format!("{} counter fails: that line was owned", self.name(who).1)
                    } else {
                        format!("{} counter meets nothing", self.name(who).1)
                    });
                }
                Event::Fooled { who, .. } => {
                    self.slips[who] = Some("parry fell for a feint");
                    note = Some(format!("The feint draws {} parry wide", self.whose(who)));
                }
                Event::FeintCaught { who } => {
                    self.slips[who] = Some("feint met a real attack");
                    note = Some(format!("{} feint meets a real attack", self.name(who).1));
                }
                Event::Hit { by, on, how } => hits.push((by, on, how)),
            }
        }
        match hits.as_slice() {
            [] => {}
            &[(by, on, how)] => {
                let what = match how {
                    Blow::Thrust => "thrust went home up close",
                    Blow::Lunge => "lunge landed",
                    Blow::CounterAttack => "counter caught the arm before the attack arrived",
                    Blow::CounterDisengage => "counter struck while the sword was changing line",
                };
                let verb = if self.name(by).0 == "You" { "score" } else { "scores" };
                let why = match self.slips[on] {
                    Some(slip) => format!("{} {slip}, and {} {what}.", self.name(on).1, self.whose(by)),
                    None => format!("{} {what}.", self.name(by).1),
                };
                self.verdict = format!("{} {verb}|{why}", self.name(by).0);
            }
            _ => self.verdict = "Double hit|Both blades landed on the same beat, so nobody scores.".into(),
        }
        if !hits.is_empty() {
            self.blows = hits.iter().map(|h| (h.0, h.2)).collect();
            self.note = None;
        } else if let Some(n) = note {
            self.note = Some((n, get_time()));
        }
    }

    /// Possessive in the middle of a sentence.
    fn whose(&self, f: FighterId) -> &'static str {
        if self.name(f).0 == "You" {
            "your"
        } else {
            self.name(f).1
        }
    }

    fn object(&self, f: FighterId) -> &'static str {
        if self.name(f).0 == "You" {
            "you"
        } else {
            self.name(f).0
        }
    }

    fn animate(&mut self, dt: f32) {
        let duel = &self.game.duel;
        for f in 0..self.poses.len() {
            let public = duel.public()[f];
            let fighter = &duel.fighters()[f];
            let blow = self.blows.iter().find(|b| b.0 == f).map(|b| b.1);
            let in_beat = matches!(self.game.phase, Phase::Beat { .. });
            let (target, speed) = match self.game.phase {
                Phase::Salute { left } if left > 450 => (fencer::salute(), 10.0),
                Phase::MatchOver { winner } if winner == f => (fencer::salute(), 6.0),
                Phase::ExchangeOver { left, .. } if !fighter.down && left + 900 < self.game.pace.pause_ms => {
                    (fencer::salute(), 6.0)
                }
                _ if fighter.down => match (blow, self.game.phase) {
                    // In a double hit both blades are seen to land first.
                    (Some(b), Phase::ExchangeOver { left, .. }) if left + 350 > self.game.pace.pause_ms => {
                        (fencer::for_blow(b), 24.0)
                    }
                    _ => (fencer::down(), 7.0),
                },
                _ if blow.is_some() => (fencer::for_blow(blow.unwrap()), 24.0),
                _ => match fighter.busy {
                    Some(b) => {
                        let landing = in_beat && duel.now + 1 == b.until;
                        let speed = if landing { 20.0 } else { 15.0 };
                        (fencer::for_act(b.act, duel.now - b.start, landing, public.blade), speed)
                    }
                    None => (fencer::showing(public.seen, public.blade), 13.0),
                },
            };
            self.poses[f].toward(target, 1.0 - (-dt * speed).exp());

            // Feet travel during the beat, not after it.
            let mut goal = fighter.pos as f32;
            if let (Some(b), true) = (fighter.busy, in_beat) {
                let dir = (duel.fighters()[b.target].pos - fighter.pos).signum() as f32;
                let gap = duel.fighters()[b.target].pos - fighter.pos;
                match b.act {
                    Act::StepIn => goal += dir * (gap.abs() as f32 - 2.0).clamp(0.0, 2.0),
                    Act::StepOut => goal = (goal - dir * 2.0).clamp(0.0, STRIP as f32),
                    _ => {}
                }
            }
            self.shown[f] += (goal - self.shown[f]) * (1.0 - (-dt * 11.0).exp());
        }
        // Only alarm a person who has to react, not the computer.
        let reacting = matches!(self.game.phase, Phase::Deciding { .. })
            && (0..self.humans()).any(|f| duel.fighters()[f].busy.is_none() && duel.sees_attack(f));
        let k = if reacting { 22.0 } else { 7.0 };
        self.alarm += (reacting as u8 as f32 - self.alarm) * (1.0 - (-dt * k).exp());
    }
}

// ---------------------------------------------------------------- scene

fn backdrop(scene: Rect, ground: f32, alarm: f32, scroll: f32) {
    let sky = mix(SKY, ALARM, alarm);
    draw_rectangle(scene.x, scene.y, scene.w, ground - scene.y, sky);
    let far = mix(sky, INK, 0.13);
    let near = mix(sky, INK, 0.24);
    let u = ((ground - scene.y) * 0.2).min(90.0);
    // Skyline: houses and two towers, drifting slower than the fencers.
    let base = ground - u * 0.9;
    let drift = -scroll * 0.15;
    let n = (scene.w / (u * 1.3)) as i32 + 4;
    for i in -2..n {
        let k = (i * 37 + 11).rem_euclid(7) as f32;
        let x = scene.x + i as f32 * u * 1.3 + drift;
        let h = u * (0.5 + k * 0.10);
        draw_rectangle(x, base - h, u * 1.32, h + u, far);
        draw_triangle(
            vec2(x - 3.0, base - h),
            vec2(x + u * 1.35, base - h),
            vec2(x + u * 0.66, base - h - u * 0.28),
            far,
        );
    }
    for (fx, th) in [(0.20, 3.1), (0.84, 2.3)] {
        let (x, w) = (scene.x + scene.w * fx + drift, u * 0.42);
        let top = base - u * th;
        draw_rectangle(x, top, w, u * th, far);
        draw_rectangle(x - w * 0.18, top - u * 0.34, w * 1.36, u * 0.4, far);
        for j in 0..3 {
            draw_rectangle(x - w * 0.18 + j as f32 * w * 0.53, top - u * 0.46, w * 0.3, u * 0.14, far);
        }
        draw_rectangle(x + w * 0.38, top - u * 0.24, w * 0.24, u * 0.2, sky);
    }
    // Striped wall with arches.
    let wall = ground - u * 1.05;
    draw_rectangle(scene.x, wall, scene.w, u * 1.05, near);
    let bands = 5;
    for i in 0..bands {
        if i % 2 == 0 {
            draw_rectangle(scene.x, wall + i as f32 * u * 0.21, scene.w, u * 0.21, mix(near, PAPER, 0.50));
        }
    }
    draw_rectangle(scene.x, wall - u * 0.07, scene.w, u * 0.09, mix(near, INK, 0.25));
    // Ground.
    let floor = mix(Color::new(0.72, 0.36, 0.27, 1.0), INK, alarm * 0.25);
    draw_rectangle(scene.x, ground - u * 0.12, scene.w, scene.y + scene.h - ground + u * 0.12, floor);
    draw_rectangle(scene.x, ground - u * 0.12, scene.w, u * 0.05, mix(floor, INK, 0.35));
}

fn title_scene(ui: &Ui, scene: Rect) {
    let t = get_time() as f32;
    let ground = scene.y + scene.h * 0.90;
    backdrop(scene, ground, 0.0, (t * 0.15).sin() * 40.0);
    let size = (scene.w * 0.145).min(scene.h * 0.22).min(76.0);
    ui.heading("Sword mastery", vec2(scene.center().x, scene.y + scene.h * 0.09 + size * 0.5), size, INK);
    let sub = (size * 0.34).max(15.0);
    ui.centered(
        "A duel of distance, time and line",
        vec2(scene.center().x, scene.y + scene.h * 0.09 + size * 1.22),
        sub,
        INK,
        Turn::NONE,
    );
    let h = (scene.w / 2.7).min(scene.h * 0.60);
    let c = scene.center().x;
    fencer::draw(
        &fencer::for_act(Act::Gain(Line::Outside), 0, false, Line::Outside),
        vec2(c - h * 0.72, ground),
        h,
        1.0,
        CRIMSON,
        t,
    );
    fencer::draw(&fencer::guard(Line::Inside), vec2(c + h * 0.72, ground), h, -1.0, NAVY, t);
}

impl Play {
    fn draw_scene(&mut self, ui: &Ui, scene: Rect, dt: f32) {
        let t = get_time() as f32;
        let duel = &self.game.duel;
        let public = duel.public();
        let below = 64.0f32.min(scene.h * 0.24);
        let ground = scene.y + scene.h - below;
        let gap = (self.shown[1] - self.shown[0]).abs();
        // Distance on screen in body heights: bodies need room even at their closest.
        let apart = 0.35 + gap * 0.30;
        let fit = (scene.w / (apart + 1.35)).min((ground - scene.y) * 0.60);
        self.zoom = if self.zoom == 0.0 { fit } else { self.zoom + (fit - self.zoom) * (1.0 - (-dt * 5.0).exp()) };
        let h = self.zoom;
        let mid = (self.shown[0] + self.shown[1]) / 2.0;
        let cx = scene.center().x;
        backdrop(scene, ground, self.alarm, mid * h * 0.3);

        // Ends of the strip: there is no stepping back past these.
        for (end, dir) in [(0.0, -1.0), (STRIP as f32, 1.0)] {
            let x = cx + (end - mid) * h * 0.30 + dir * h * 0.50;
            draw_rectangle(x - h * 0.05, ground - h * 0.50, h * 0.10, h * 0.54, mix(INK, SKY, 0.15));
            draw_circle(x, ground - h * 0.53, h * 0.075, mix(INK, SKY, 0.15));
        }

        let left = if self.shown[0] <= self.shown[1] { 0 } else { 1 };
        let foot = |f: usize| {
            let dir = if f == left { 1.0 } else { -1.0 };
            (vec2(cx + (self.shown[f] - mid) * h * 0.30 - dir * h * 0.175, ground), dir)
        };
        // Measure, drawn on the ground between the fencers.
        let (a, b) = (foot(0).0, foot(1).0);
        let (text, col) = match duel.measure(0, 1) {
            Measure::Out => ("Out of reach", PAPER),
            Measure::Wide => ("Lunge distance", Color::new(1.0, 0.86, 0.35, 1.0)),
            Measure::Narrow => ("Thrust distance", Color::new(1.0, 0.66, 0.50, 1.0)),
        };
        let y = ground + h * 0.03 + 9.0;
        draw_line(a.x, y, b.x, y, 3.0, col);
        for p in [a, b] {
            draw_line(p.x, y - 6.0, p.x, y + 6.0, 3.0, col);
        }
        ui.centered(text, vec2(cx, y + 15.0), 17.0, col, Turn::NONE);

        // The one striking is drawn in front.
        let front = self.blows.first().map(|b| b.0).unwrap_or(0);
        for f in [1 - front, front] {
            let (p, dir) = foot(f);
            fencer::draw(&self.poses[f], p, h, dir, if f == 0 { CRIMSON } else { NAVY }, t);
        }

        // What each fighter is doing, under their feet.
        for f in 0..2 {
            let own = self.mode == Mode::Computer && f == 0;
            let p = public[f];
            let (text, total, done) = match (own, duel.fighters()[f].busy) {
                (true, Some(b)) => {
                    let words = match b.act {
                        Act::Recover { .. } => "Recovering".to_string(),
                        Act::Parry { fooled: true, .. } => "Off balance".to_string(),
                        Act::Strike { line, lunge, .. } => {
                            let (a, b) = label(Choice::Strike(line), lunge);
                            format!("{a} {b}")
                        }
                        _ => {
                            let (a, b) = label(self.choices[f], false);
                            format!("{a} {b}")
                        }
                    };
                    (words, (b.until - b.start) as usize, (duel.now - b.start) as usize)
                }
                _ => {
                    let words = match p.seen {
                        Seen::Ready | Seen::Down => "",
                        Seen::Foot => "Moving feet",
                        Seen::Blade => "Moving blade",
                        Seen::Body => "Attacking!",
                        Seen::Recovering { .. } => "Recovering",
                        Seen::OffBalance => "Off balance",
                    };
                    (words.to_string(), p.elapsed as usize, p.elapsed as usize)
                }
            };
            let y = scene.y + scene.h - 15.0;
            let side = f == left;
            let edge = if side { scene.x + 14.0 } else { scene.x + scene.w - 14.0 };
            if side {
                ui.left(&text, edge, y, 18.0, PAPER)
            } else {
                ui.right(&text, edge, y, 18.0, PAPER)
            }
            let w = ui.width(&text, 18.0) + 12.0;
            for i in 0..total {
                let x = edge + (w + i as f32 * 13.0) * if side { 1.0 } else { -1.0 };
                draw_circle(x, y, 5.0, if i < done { PAPER } else { fade(PAPER, 0.30) });
            }
        }
        self.draw_header(ui, scene);
    }

    fn draw_header(&self, ui: &Ui, scene: Rect) {
        let cx = scene.center().x;
        let y = scene.y + 24.0;
        // Names and points.
        for f in 0..2 {
            let side = f == 0;
            let col = if side { CRIMSON } else { NAVY };
            let inset = if side { 14.0 } else { 62.0 };
            let x = if side { scene.x + inset } else { scene.x + scene.w - inset };
            let name = self.name(f).0;
            if side {
                ui.left(name, x, y, 24.0, INK)
            } else {
                ui.right(name, x, y, 24.0, INK)
            }
            for i in 0..self.game.pace.target_score {
                let px = x + (8.0 + i as f32 * 21.0) * if side { 1.0 } else { -1.0 };
                draw_circle(px, y + 24.0, 8.0, INK);
                draw_circle(px, y + 24.0, 5.5, if i < self.game.scores[f] { col } else { mix(SKY, PAPER, 0.5) });
            }
        }
        // Who owns which line.
        let public = self.game.duel.public();
        let w = (scene.w * 0.36).min(210.0);
        for (row, line) in [Line::Outside, Line::Inside].into_iter().enumerate() {
            let r = Rect::new(cx - w / 2.0, scene.y + 12.0 + row as f32 * 27.0, w, 23.0);
            let owner = (0..2).find(|&f| public[f].hold.is_some_and(|h| h.line == line));
            let fill = match owner {
                Some(0) => CRIMSON,
                Some(_) => NAVY,
                None => fade(PAPER, 0.55),
            };
            round_rect(r, 5.0, fill);
            for (f, fighter) in public.iter().enumerate() {
                if fighter.blade == line && owner != Some(f) {
                    let bw = w * 0.10;
                    let x = if f == 0 { r.x } else { r.x + r.w - bw };
                    round_rect(Rect::new(x, r.y, bw, r.h), 5.0, if f == 0 { CRIMSON } else { NAVY });
                }
            }
            let name = if row == 0 { "Outside" } else { "Inside" };
            ui.centered(name, r.center(), 17.0, if owner.is_some() { PAPER } else { INK }, Turn::NONE);
        }
        // News.
        let y = scene.y + 84.0;
        let max = scene.w - 28.0;
        match self.game.phase {
            Phase::ExchangeOver { .. } => {
                let (head, why) = self.verdict.split_once('|').unwrap_or((&self.verdict, ""));
                ui.heading(head, vec2(cx, y + 10.0), 40.0, INK);
                ui.paragraph(why, vec2(cx, y + 42.0), 19.0, max.min(460.0), INK, Turn::NONE);
            }
            Phase::Salute { .. } => {
                ui.heading("On guard", vec2(cx, y + 10.0), 40.0, INK);
            }
            _ => {
                if let Some((note, when)) = &self.note {
                    if get_time() - when < 2.2 {
                        ui.paragraph(note, vec2(cx, y), 20.0, max.min(460.0), INK, Turn::NONE);
                    }
                }
            }
        }
    }

    fn hint(&self, me: FighterId) -> &'static str {
        let duel = &self.game.duel;
        let foe = 1 - me;
        let them = duel.public()[foe];
        if them.seen == Seen::Body {
            if them.hold.is_some() && duel.measure(me, foe) != Measure::Out {
                return "Attack or feint on a line they own! Parry or step back";
            }
            return match duel.measure(me, foe) {
                Measure::Narrow => "Attack or feint! Parry, or trust it is false",
                Measure::Wide => "Attack or feint! Parry, counter or step back",
                Measure::Out => "They attack from too far away",
            };
        }
        if matches!(them.seen, Seen::Recovering { .. } | Seen::OffBalance) {
            return "They are open. Strike!";
        }
        if them.hold.is_some() {
            return "They own your line. Switch line or step back";
        }
        if duel.fighters()[me].hold.is_some() {
            return "You own the line. Strike along it";
        }
        match duel.measure(me, foe) {
            Measure::Out => "Too far to hit. Step in, or wait for them",
            Measure::Wide => "Gain their line, or feint to draw them",
            Measure::Narrow => "Close enough to thrust",
        }
    }

    fn draw_panel(&mut self, ui: &mut Ui, r: Rect, me: FighterId, turned: bool, wide: bool) {
        let turn = Turn { on: turned, center: r.center() };
        draw_rectangle(r.x, r.y, r.w, r.h, PANEL);
        let can = self.game.can_choose(me);
        let pad = 8.0;
        let free = self.game.duel.fighters()[me].busy.is_none();

        // The clock: the most important thing on the panel.
        let bar = Rect::new(r.x + pad, r.y + pad, r.w - 2.0 * pad, 12.0);
        let t = turn.rect(bar);
        round_rect(t, 6.0, RAISED);
        let locked = self.game.chosen(me).is_some();
        let (text, col) = match self.game.phase {
            Phase::Deciding { left, total, reaction } if free => {
                let col = if reaction { Color::new(1.0, 0.42, 0.25, 1.0) } else { Color::new(1.0, 0.80, 0.30, 1.0) };
                let mut fill = bar;
                fill.w *= left as f32 / total as f32;
                if fill.w > 2.0 {
                    round_rect(turn.rect(fill), 6.0, if locked { fade(col, 0.4) } else { col });
                }
                (if locked { "Locked in" } else { self.hint(me) }, if locked { fade(PAPER, 0.7) } else { col })
            }
            _ if !free => ("Committed", fade(PAPER, 0.6)),
            _ => ("", PAPER),
        };
        let size = if r.w < 360.0 { 16.0 } else { 19.0 };
        ui.centered(text, vec2(r.center().x, r.y + pad + 27.0), size, col, turn);

        let top = r.y + pad + 42.0;
        let (cols, rows) = if wide { (6, 2) } else { (3, 4) };
        use Choice::*;
        use Line::*;
        let order: [Choice; 12] = if wide {
            [
                Gain(Inside),
                Parry(Inside),
                Strike(Inside),
                Strike(Outside),
                Parry(Outside),
                Gain(Outside),
                StepOut,
                StepIn,
                Disengage,
                Feint,
                Counter,
                Hold,
            ]
        } else {
            [
                Gain(Inside),
                Parry(Inside),
                Strike(Inside),
                Gain(Outside),
                Parry(Outside),
                Strike(Outside),
                StepOut,
                StepIn,
                Disengage,
                Feint,
                Counter,
                Hold,
            ]
        };
        let gap = 6.0;
        let cw = (r.w - 2.0 * pad - gap * (cols - 1) as f32) / cols as f32;
        let ch = (r.y + r.h - pad - top - gap * (rows - 1) as f32) / rows as f32;
        let foe = 1 - me;
        let show_keys = !ui.touch_seen && screen_width() > 700.0;
        for (i, &choice) in order.iter().enumerate() {
            let cell =
                Rect::new(r.x + pad + (i % cols) as f32 * (cw + gap), top + (i / cols) as f32 * (ch + gap), cw, ch);
            let legal = self.game.duel.is_legal(me, foe, choice);
            let chosen = self.mode == Mode::Computer
                && (self.game.chosen(me) == Some(choice)
                    || !free
                        && self.choices[me] == choice
                        && matches!(self.game.phase, Phase::Beat { .. } | Phase::Deciding { .. }));
            let base = tint(choice);
            let fill = if chosen {
                mix(base, PAPER, 0.35)
            } else if can && legal {
                base
            } else {
                mix(base, PANEL, if legal { 0.62 } else { 0.85 })
            };
            let ink = if chosen || can && legal { WHITE } else { fade(PAPER, if legal { 0.55 } else { 0.25 }) };
            round_rect(turn.rect(cell), 8.0, fill);
            let lunge = self.game.duel.strike_is_lunge(me, foe);
            let (a, b) = label(choice, lunge);
            let beats = self.game.duel.beats_for(me, foe, choice).unwrap_or(1);
            let c = cell.center();
            let one_line = ch < 44.0;
            if one_line {
                let s = format!("{a} {b}");
                let size = if ui.width(&s, 17.0) > cw - 8.0 { 14.0 } else { 17.0 };
                ui.centered(&s, c - vec2(0.0, 4.0), size, ink, turn);
            } else {
                ui.centered(a, c - vec2(0.0, 13.0), 21.0, ink, turn);
                ui.centered(b, c + vec2(0.0, 6.0), 17.0, ink, turn);
            }
            // One dot for each beat it will cost.
            let dots = vec2(c.x - (beats - 1) as f32 * 4.5, cell.y + ch - 7.0);
            for d in 0..beats {
                let p = turn.point(dots + vec2(d as f32 * 9.0, 0.0));
                draw_circle(p.x, p.y, 2.6, fade(ink, 0.9));
            }
            if show_keys {
                ui.centered(key_for(me, choice).1, vec2(cell.x + 12.0, cell.y + 12.0), 15.0, fade(ink, 0.75), turn);
            }
            if ui.tapped(turn.rect(cell)) && legal {
                self.press(me, choice);
            }
        }
    }
}

// ---------------------------------------------------------------- screens

enum Go {
    Stay,
    Menu,
    Help,
    Play(Mode),
}

fn stepper(ui: &mut Ui, r: Rect, name: &str, value: &str) -> i32 {
    round_rect(r, 8.0, RAISED);
    let b = r.h.max(44.0).min(r.w * 0.16);
    let minus = Rect::new(r.x + r.w - b * 2.0 - 62.0, r.y, b, r.h);
    let plus = Rect::new(r.x + r.w - b, r.y, b, r.h);
    let light = mix(RAISED, PAPER, 0.18);
    ui.left(name, r.x + 12.0, r.center().y, 19.0, PAPER);
    ui.centered(value, vec2(r.x + r.w - b - 31.0, r.center().y), 19.0, PAPER, Turn::NONE);
    let down = ui.button(minus, "-", 28.0, light, PAPER);
    let up = ui.button(plus, "+", 28.0, light, PAPER);
    up as i32 - down as i32
}

fn bump(v: &mut u32, dir: i32, step: u32, min: u32, max: u32) {
    *v = (*v as i32 + dir * step as i32).clamp(min as i32, max as i32) as u32;
}

/// Splits the screen into a picture and a panel, whichever way the device is held.
fn split(share: f32) -> (Rect, Rect) {
    let (w, h) = (screen_width(), screen_height());
    if w > h * 1.15 {
        let p = (w * 0.44).clamp(300.0, 480.0);
        (Rect::new(0.0, 0.0, w - p, h), Rect::new(w - p, 0.0, p, h))
    } else {
        let s = h * share;
        (Rect::new(0.0, 0.0, w, s), Rect::new(0.0, s, w, h - s))
    }
}

/// A centered column inside a panel.
fn column(panel: Rect, max: f32) -> Rect {
    let w = (panel.w - 28.0).min(max);
    Rect::new(panel.center().x - w / 2.0, panel.y + 12.0, w, panel.h - 24.0)
}

fn menu(ui: &mut Ui, settings: &mut Settings) -> Go {
    let (scene, panel) = split(0.42);
    title_scene(ui, scene);
    draw_rectangle(panel.x, panel.y, panel.w, panel.h, PANEL);
    let c = column(panel, 440.0);
    let gap = 7.0;
    let rh = ((c.h - 7.0 * gap) / 8.0).clamp(26.0, 54.0);
    let mut y = c.y + ((c.h - 8.0 * rh - 7.0 * gap) / 2.0).max(0.0);
    let mut row = || {
        let r = Rect::new(c.x, y, c.w, rh);
        y += rh + gap;
        r
    };

    let r = row();
    let w = (r.w - 2.0 * gap) / 3.0;
    for (i, (name, _)) in LEVELS.iter().enumerate() {
        let on = settings.level == i;
        let b = Rect::new(r.x + i as f32 * (w + gap), r.y, w, r.h);
        if ui.button(b, name, 19.0, if on { PAPER } else { RAISED }, if on { INK } else { PAPER }) {
            settings.level = i;
        }
    }
    let mut go = Go::Stay;
    if ui.button(row(), "Duel the computer", 23.0, tint(Choice::Strike(Line::Inside)), WHITE) {
        go = Go::Play(Mode::Computer);
    }
    if ui.button(row(), "Two players, one screen", 21.0, tint(Choice::Parry(Line::Inside)), WHITE) {
        go = Go::Play(Mode::TwoPlayers);
    }
    let p = &mut settings.pace;
    let secs = |ms: u32| format!("{}.{:02} s", ms / 1000, ms % 1000 / 10);
    let d = stepper(ui, row(), "Time to choose", &secs(p.choice_ms));
    bump(&mut p.choice_ms, d, 250, 500, 6000);
    let d = stepper(ui, row(), "Time to react", &secs(p.reaction_ms));
    bump(&mut p.reaction_ms, d, 100, 300, 4000);
    let d = stepper(ui, row(), "Length of a beat", &secs(p.beat_ms));
    bump(&mut p.beat_ms, d, 50, 100, 1000);
    let d = stepper(ui, row(), "Hits to win", &p.target_score.to_string());
    bump(&mut p.target_score, d, 1, 1, 5);
    if ui.button(row(), "How to play", 21.0, RAISED, PAPER) {
        go = Go::Help;
    }
    go
}

const HELP: [(&str, &str); 6] = [
    ("Take time", "Each dot on a button is one beat. You cannot change your mind until it ends, and a busy opponent is your opening."),
    ("Mind the distance", "A lunge reaches from two steps away, a thrust only up close. Stepping back early makes a lunge fall short."),
    ("Own the line", "Gain puts your sword over theirs. Their strikes on that line fail, and yours cannot be countered. They can switch line to escape."),
    ("React", "When the sky turns red, something is coming. Parry the line you expect, or counter a lunge early."),
    ("Lie", "A feint looks just like an attack. It draws out a parry or a counter, and then you strike for real."),
    ("Win", "One clean hit wins the exchange. If both of you land on the same beat, nobody scores."),
];

fn help(ui: &mut Ui) -> Go {
    clear_background(PANEL);
    let (w, h) = (screen_width(), screen_height());
    let two = w > 760.0;
    let cols = if two { 2 } else { 1 };
    let margin = 20.0;
    let cw = ((w - margin * (cols + 1) as f32) / cols as f32).min(460.0);
    let x0 = (w - cw * cols as f32 - margin * (cols - 1) as f32) / 2.0;
    let small = h / cols as f32 > 640.0;
    let size = if two && h > 500.0 {
        21.0
    } else if small {
        18.0
    } else {
        16.0
    };
    ui.heading("How to play", vec2(w / 2.0, 34.0), 36.0, SKY);
    let mut ys = [72.0f32; 2];
    for (i, (head, body)) in HELP.iter().enumerate() {
        let c = if two { i % 2 } else { 0 };
        let x = x0 + c as f32 * (cw + margin);
        ui.left(head, x, ys[c], size + 4.0, SKY);
        ys[c] += size + 7.0;
        for line in ui.wrap(body, size, cw) {
            ui.left(&line, x, ys[c], size, PAPER);
            ys[c] += size * 1.15;
        }
        ys[c] += 12.0;
    }
    let b = Rect::new(w / 2.0 - 110.0, h - 58.0, 220.0, 46.0);
    if ui.button(b, "Back", 21.0, tint(Choice::Strike(Line::Inside)), WHITE) {
        Go::Menu
    } else {
        Go::Stay
    }
}

fn play(ui: &mut Ui, p: &mut Play, dt: f32) -> Go {
    p.update(dt);
    let (w, h) = (screen_width(), screen_height());
    let landscape = w > h * 1.15;
    let over = matches!(p.game.phase, Phase::MatchOver { .. });
    let scene;
    if p.mode == Mode::TwoPlayers && !landscape {
        let ph = (h * 0.31).min(300.0);
        scene = Rect::new(0.0, ph, w, h - 2.0 * ph);
        p.draw_scene(ui, scene, dt);
        if !over {
            p.draw_panel(ui, Rect::new(0.0, 0.0, w, ph), 1, true, false);
            p.draw_panel(ui, Rect::new(0.0, h - ph, w, ph), 0, false, false);
        }
    } else if p.mode == Mode::TwoPlayers {
        let ph = (h * 0.46).min(300.0);
        scene = Rect::new(0.0, 0.0, w, h - ph);
        p.draw_scene(ui, scene, dt);
        if !over {
            p.draw_panel(ui, Rect::new(0.0, h - ph, w / 2.0 - 2.0, ph), 0, false, false);
            p.draw_panel(ui, Rect::new(w / 2.0 + 2.0, h - ph, w / 2.0 - 2.0, ph), 1, false, false);
        }
    } else {
        let ph = if landscape { (h * 0.38).clamp(140.0, 210.0) } else { (h * 0.44).min(360.0) };
        scene = Rect::new(0.0, 0.0, w, h - ph);
        p.draw_scene(ui, scene, dt);
        if !over {
            p.draw_panel(ui, Rect::new(0.0, h - ph, w, ph), 0, false, landscape);
        }
    }
    if over {
        return match_over(ui, p);
    }
    // Leave.
    let r = Rect::new(w - 50.0, scene.y + 8.0, 42.0, 42.0);
    round_rect(r, 8.0, fade(INK, 0.85));
    for s in [-1.0, 1.0] {
        let c = r.center();
        draw_line(c.x - 8.0, c.y - 8.0 * s, c.x + 8.0, c.y + 8.0 * s, 3.0, PAPER);
    }
    if ui.tapped(r) {
        Go::Menu
    } else {
        Go::Stay
    }
}

fn match_over(ui: &mut Ui, p: &Play) -> Go {
    let Phase::MatchOver { winner } = p.game.phase else { return Go::Stay };
    let (w, h) = (screen_width(), screen_height());
    draw_rectangle(0.0, 0.0, w, h, fade(INK, 0.55));
    let bw = (w - 24.0).min(460.0);
    let humans = p.humans();
    let bh = 236.0 + humans as f32 * 44.0;
    let b = Rect::new(w / 2.0 - bw / 2.0, h / 2.0 - bh / 2.0, bw, bh);
    round_rect(b, 14.0, PANEL);
    let cx = b.center().x;
    let name = p.name(winner).0;
    let head = format!("{name} {} the match", if name == "You" { "win" } else { "wins" });
    ui.heading(&head, vec2(cx, b.y + 38.0), 36.0, SKY);
    let secs = p.game.fighting_ms as f32 / 1000.0;
    let line = format!(
        "{} to {} after {secs:.0} s of fighting, exchanges: {}",
        p.game.scores[winner],
        p.game.scores[1 - winner],
        p.game.exchanges
    );
    ui.centered(&line, vec2(cx, b.y + 74.0), 18.0, PAPER, Turn::NONE);
    for f in 0..humans {
        let s = p.game.stats[f];
        let avg =
            |ms: u32, n: u32| if n == 0 { "-".to_string() } else { format!("{:.1} s", ms as f32 / n as f32 / 1000.0) };
        let y = b.y + 108.0 + f as f32 * 44.0;
        ui.centered(
            &format!(
                "{} average choice: {}, reaction: {}",
                p.name(f).1,
                avg(s.choice_ms, s.choices),
                avg(s.reaction_ms, s.reactions)
            ),
            vec2(cx, y),
            18.0,
            PAPER,
            Turn::NONE,
        );
        let of = s.missed + s.choices + s.reactions;
        ui.centered(
            &format!("Ran out of time {} of {of} times", s.missed),
            vec2(cx, y + 20.0),
            18.0,
            fade(PAPER, 0.75),
            Turn::NONE,
        );
    }
    let half = (bw - 42.0) / 2.0;
    let y = b.y + bh - 66.0;
    if ui.button(Rect::new(b.x + 14.0, y, half, 50.0), "Rematch", 21.0, tint(Choice::Strike(Line::Inside)), WHITE) {
        return Go::Play(p.mode);
    }
    if ui.button(Rect::new(b.x + 28.0 + half, y, half, 50.0), "Change the pace", 19.0, RAISED, PAPER) {
        return Go::Menu;
    }
    Go::Stay
}

#[macroquad::main(window_conf)]
async fn main() {
    let mut ui = Ui::new();
    let mut settings = Settings { pace: Pace::default(), level: 0 };
    let mut screen = Screen::Menu;
    loop {
        ui.read_input();
        let dt = get_frame_time().min(0.05);
        clear_background(PANEL);
        let go = match &mut screen {
            Screen::Menu => menu(&mut ui, &mut settings),
            Screen::Help => help(&mut ui),
            Screen::Play(p) => play(&mut ui, p, dt),
        };
        match go {
            Go::Stay => {}
            Go::Menu => screen = Screen::Menu,
            Go::Help => screen = Screen::Help,
            Go::Play(mode) => screen = Screen::Play(Box::new(Play::new(mode, &settings))),
        }
        next_frame().await;
    }
}
