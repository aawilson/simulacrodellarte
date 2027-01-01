//! One exchange, resolved beat by beat.

pub type FighterId = usize;

/// Positions are in half-steps, so that two fighters stepping into the same gap can each
/// take half of it.
pub const STEP: i32 = 2;
pub const STRIP: i32 = 18;
const NARROW_GAP: i32 = 2;
const WIDE_GAP: i32 = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Line {
    Inside,
    Outside,
}

impl Line {
    pub fn other(self) -> Line {
        match self {
            Line::Inside => Line::Outside,
            Line::Outside => Line::Inside,
        }
    }
}

/// How far apart two fighters are, by what can reach.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Measure {
    /// A thrust reaches.
    Narrow,
    /// A lunge reaches.
    Wide,
    /// Nothing reaches.
    Out,
}

fn measure_for(gap: i32) -> Measure {
    if gap <= NARROW_GAP {
        Measure::Narrow
    } else if gap <= WIDE_GAP {
        Measure::Wide
    } else {
        Measure::Out
    }
}

/// What a player can pick. A strike becomes a thrust or a lunge depending on measure.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Choice {
    Hold,
    StepIn,
    StepOut,
    Gain(Line),
    Disengage,
    Parry(Line),
    Feint,
    Counter,
    Strike(Line),
}

impl Choice {
    pub const ALL: [Choice; 12] = [
        Choice::Strike(Line::Inside),
        Choice::Strike(Line::Outside),
        Choice::Parry(Line::Inside),
        Choice::Parry(Line::Outside),
        Choice::Gain(Line::Inside),
        Choice::Gain(Line::Outside),
        Choice::StepOut,
        Choice::StepIn,
        Choice::Disengage,
        Choice::Feint,
        Choice::Counter,
        Choice::Hold,
    ];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    Hold,
    StepIn,
    StepOut,
    Gain(Line),
    Disengage,
    Parry {
        line: Line,
        fooled: bool,
    },
    Feint,
    Counter,
    Strike {
        line: Line,
        lunge: bool,
        changes_line: bool,
    },
    /// Getting back on guard. `extended` means a lunge has left the body one step forward.
    Recover {
        extended: bool,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Busy {
    pub act: Act,
    pub target: FighterId,
    pub start: u32,
    /// The beat on which this action ends. It is in progress while `now < until`.
    pub until: u32,
}

/// Owning a line against one opponent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hold {
    pub against: FighterId,
    pub line: Line,
    pub since: u32,
}

#[derive(Clone, Debug)]
pub struct Fighter {
    pub pos: i32,
    pub blade: Line,
    pub hold: Option<Hold>,
    pub busy: Option<Busy>,
    pub down: bool,
    /// The beat on which this fighter's last feint ended.
    feinted_at: Option<u32>,
}

/// Beats each action takes before the fighter is free again.
pub mod cost {
    pub const SIMPLE: u32 = 1;
    pub const THRUST: u32 = 2;
    pub const LUNGE: u32 = 3;
    /// Added when a strike goes to the line your sword is not on.
    pub const CHANGE_LINE: u32 = 1;
    pub const LUNGE_RECOVERY: u32 = 2;
    pub const THRUST_RECOVERY: u32 = 1;
    /// Any strike that is parried or runs into an owned line.
    pub const STOPPED_RECOVERY: u32 = 2;
    pub const COUNTER_RECOVERY: u32 = 2;
    /// A parry drawn by a feint, counted from when the parry began.
    pub const FOOLED_PARRY: u32 = 3;
    /// Feinting into a real attack.
    pub const CAUGHT_FEINT: u32 = 1;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    Started {
        who: FighterId,
        choice: Choice,
    },
    /// `gainer` now owns `line` against `against`.
    Gained {
        who: FighterId,
        against: FighterId,
        line: Line,
    },
    Parried {
        who: FighterId,
        attacker: FighterId,
    },
    /// The strike ran into a line the defender owned.
    LineClosed {
        attacker: FighterId,
        defender: FighterId,
    },
    FellShort {
        attacker: FighterId,
        defender: FighterId,
        lunge: bool,
    },
    CounterMissed {
        who: FighterId,
        against_owned_line: bool,
    },
    Fooled {
        who: FighterId,
        by: FighterId,
    },
    FeintCaught {
        who: FighterId,
    },
    Hit {
        by: FighterId,
        on: FighterId,
        how: Blow,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Blow {
    Thrust,
    Lunge,
    /// A counter that caught an attack before it arrived.
    CounterAttack,
    /// A counter that caught the sword changing line.
    CounterDisengage,
}

/// What everybody can see of a fighter: which part of them is moving, never the details.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Seen {
    Ready,
    Foot,
    Blade,
    /// A strike or a feint. They look the same.
    Body,
    Recovering {
        extended: bool,
    },
    OffBalance,
    Down,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PublicFighter {
    pub pos: i32,
    pub blade: Line,
    pub hold: Option<Hold>,
    pub seen: Seen,
    /// Beats since the visible action began.
    pub elapsed: u32,
    /// Who the visible action is aimed at.
    pub target: FighterId,
}

#[derive(Clone, Debug)]
pub struct Duel {
    pub now: u32,
    fighters: Vec<Fighter>,
    public: Vec<PublicFighter>,
}

impl Duel {
    pub fn one_on_one() -> Duel {
        Duel::new(&[6, 12])
    }

    pub fn new(positions: &[i32]) -> Duel {
        let fighters: Vec<Fighter> = positions
            .iter()
            .map(|&pos| Fighter { pos, blade: Line::Inside, hold: None, busy: None, down: false, feinted_at: None })
            .collect();
        let public = positions
            .iter()
            .map(|&pos| PublicFighter {
                pos,
                blade: Line::Inside,
                hold: None,
                seen: Seen::Ready,
                elapsed: 0,
                target: 0,
            })
            .collect();
        let mut duel = Duel { now: 0, fighters, public };
        duel.refresh_public();
        duel
    }

    pub fn fighters(&self) -> &[Fighter] {
        &self.fighters
    }

    /// What may be shown to anyone. Online play should send only this.
    pub fn public(&self) -> &[PublicFighter] {
        &self.public
    }

    pub fn measure(&self, a: FighterId, b: FighterId) -> Measure {
        measure_for(self.gap(a, b))
    }

    fn gap(&self, a: FighterId, b: FighterId) -> i32 {
        (self.fighters[a].pos - self.fighters[b].pos).abs()
    }

    pub fn nearest_opponent(&self, me: FighterId) -> Option<FighterId> {
        (0..self.fighters.len()).filter(|&o| o != me && !self.fighters[o].down).min_by_key(|&o| self.gap(me, o))
    }

    pub fn standing(&self) -> impl Iterator<Item = FighterId> + '_ {
        (0..self.fighters.len()).filter(|&f| !self.fighters[f].down)
    }

    pub fn free(&self) -> Vec<FighterId> {
        self.standing().filter(|&f| self.fighters[f].busy.is_none()).collect()
    }

    pub fn is_over(&self) -> bool {
        self.standing().count() <= 1
    }

    /// True if `me` can see something that looks like an attack on them.
    pub fn sees_attack(&self, me: FighterId) -> bool {
        self.public.iter().enumerate().any(|(o, p)| o != me && p.seen == Seen::Body && p.target == me)
    }

    pub fn is_legal(&self, me: FighterId, target: FighterId, choice: Choice) -> bool {
        match choice {
            Choice::StepOut => self.step_out_pos(me, target) != self.fighters[me].pos,
            Choice::StepIn => self.gap(me, target) > NARROW_GAP,
            Choice::Gain(_) | Choice::Counter => self.measure(me, target) != Measure::Out,
            _ => true,
        }
    }

    fn step_out_pos(&self, me: FighterId, target: FighterId) -> i32 {
        let away = (self.fighters[me].pos - self.fighters[target].pos).signum();
        (self.fighters[me].pos + away * STEP).clamp(0, STRIP)
    }

    /// Beats until the action is complete. `None` if it cannot be chosen now.
    pub fn beats_for(&self, me: FighterId, target: FighterId, choice: Choice) -> Option<u32> {
        if !self.is_legal(me, target, choice) {
            return None;
        }
        Some(match choice {
            Choice::Strike(line) => {
                let base = if self.strike_is_lunge(me, target) { cost::LUNGE } else { cost::THRUST };
                base + if line != self.fighters[me].blade { cost::CHANGE_LINE } else { 0 }
            }
            _ => cost::SIMPLE,
        })
    }

    pub fn strike_is_lunge(&self, me: FighterId, target: FighterId) -> bool {
        self.measure(me, target) != Measure::Narrow
    }

    /// Commit a free fighter to an action. An illegal choice becomes a hold.
    pub fn start(&mut self, me: FighterId, target: FighterId, choice: Choice, events: &mut Vec<Event>) {
        debug_assert!(self.fighters[me].busy.is_none() && !self.fighters[me].down);
        let (choice, beats) = match self.beats_for(me, target, choice) {
            Some(beats) => (choice, beats),
            None => (Choice::Hold, cost::SIMPLE),
        };
        let act = match choice {
            Choice::Hold => Act::Hold,
            Choice::StepIn => Act::StepIn,
            Choice::StepOut => Act::StepOut,
            Choice::Gain(l) => Act::Gain(l),
            Choice::Disengage => Act::Disengage,
            Choice::Parry(line) => Act::Parry { line, fooled: false },
            Choice::Feint => Act::Feint,
            Choice::Counter => Act::Counter,
            Choice::Strike(line) => Act::Strike {
                line,
                lunge: self.strike_is_lunge(me, target),
                changes_line: line != self.fighters[me].blade,
            },
        };
        self.fighters[me].busy = Some(Busy { act, target, start: self.now, until: self.now + beats });
        events.push(Event::Started { who: me, choice });
    }

    /// Play one beat. Every standing fighter must be busy.
    ///
    /// The order inside a beat decides close calls: swords move, then blows land, then feet
    /// move. So a parry begun on the last beat is in time, and a step back is too late.
    pub fn advance(&mut self, events: &mut Vec<Event>) {
        debug_assert!(self.free().is_empty());
        let t = self.now + 1;
        self.move_blades(t);
        self.resolve_gains(t, events);
        let mut hits = Vec::new();
        self.resolve_counters(t, events, &mut hits);
        self.resolve_strikes(t, events, &mut hits);
        for &(by, on, how) in &hits {
            self.fighters[on].down = true;
            events.push(Event::Hit { by, on, how });
        }
        self.move_feet(t);
        self.resolve_feints(t, events);
        self.resolve_parries(t, events);
        self.now = t;
        for f in &mut self.fighters {
            if f.down || f.busy.is_some_and(|b| b.until <= t) {
                f.busy = None;
            }
        }
        self.refresh_public();
    }

    fn busy_acts(&self) -> Vec<(FighterId, Busy)> {
        self.standing().filter_map(|f| self.fighters[f].busy.map(|b| (f, b))).collect()
    }

    fn strike_start(b: &Busy) -> Option<u32> {
        match b.act {
            Act::Strike { changes_line, .. } => Some(b.start + if changes_line { cost::CHANGE_LINE } else { 0 }),
            _ => None,
        }
    }

    fn move_blades(&mut self, t: u32) {
        for (f, b) in self.busy_acts() {
            if b.start + 1 != t {
                continue;
            }
            let blade = &mut self.fighters[f].blade;
            match b.act {
                Act::Disengage => *blade = blade.other(),
                Act::Strike { line, .. } | Act::Parry { line, .. } | Act::Gain(line) => *blade = line,
                _ => {}
            }
        }
        self.drop_broken_holds();
    }

    /// A line is only owned while both swords are on it and within reach.
    fn drop_broken_holds(&mut self) {
        for f in 0..self.fighters.len() {
            if let Some(h) = self.fighters[f].hold {
                let other = &self.fighters[h.against];
                if other.down
                    || other.blade != h.line
                    || self.fighters[f].blade != h.line
                    || self.measure(f, h.against) == Measure::Out
                {
                    self.fighters[f].hold = None;
                }
            }
        }
    }

    fn resolve_gains(&mut self, t: u32, events: &mut Vec<Event>) {
        let gains: Vec<(FighterId, FighterId, Line)> = self
            .busy_acts()
            .into_iter()
            .filter_map(|(f, b)| match b.act {
                Act::Gain(line) if b.until == t => Some((f, b.target, line)),
                _ => None,
            })
            .collect();
        for &(f, target, line) in &gains {
            if self.fighters[target].down
                || self.fighters[target].blade != line
                || self.measure(f, target) == Measure::Out
            {
                continue;
            }
            if self.fighters[target].hold.is_some_and(|h| h.against == f) {
                self.fighters[target].hold = None;
            }
            // Both reaching for the same line cancel out.
            if gains.contains(&(target, f, line)) {
                continue;
            }
            self.fighters[f].hold = Some(Hold { against: target, line, since: t });
            events.push(Event::Gained { who: f, against: target, line });
        }
    }

    fn holds(&self, f: FighterId, against: FighterId, line: Line) -> Option<Hold> {
        self.fighters[f].hold.filter(|h| h.against == against && h.line == line)
    }

    fn resolve_counters(&mut self, t: u32, events: &mut Vec<Event>, hits: &mut Vec<(FighterId, FighterId, Blow)>) {
        for (f, b) in self.busy_acts() {
            if b.act != Act::Counter || b.until != t {
                continue;
            }
            let target = b.target;
            let in_reach = !self.fighters[target].down && self.measure(f, target) != Measure::Out;
            let mut owned = false;
            // A counter thrown at a feint has already been spent when the real attack starts.
            let drawn = b.start > 0 && self.fighters[target].feinted_at == Some(b.start);
            let blow = match self.fighters[target].busy.map(|tb| tb.act) {
                _ if drawn => None,
                Some(Act::Strike { line, .. }) => {
                    owned = self.holds(target, f, line).is_some();
                    (!owned).then_some(Blow::CounterAttack)
                }
                Some(Act::Disengage) => Some(Blow::CounterDisengage),
                _ => None,
            };
            match blow {
                Some(blow) if in_reach => hits.push((f, target, blow)),
                _ => {
                    self.recover(f, target, t, cost::COUNTER_RECOVERY, false);
                    events.push(Event::CounterMissed { who: f, against_owned_line: owned });
                }
            }
        }
    }

    fn recover(&mut self, f: FighterId, target: FighterId, t: u32, beats: u32, extended: bool) {
        self.fighters[f].busy = Some(Busy { act: Act::Recover { extended }, target, start: t, until: t + beats });
    }

    fn resolve_strikes(&mut self, t: u32, events: &mut Vec<Event>, hits: &mut Vec<(FighterId, FighterId, Blow)>) {
        // Judge every strike against the same moment, before any of them changes a fighter.
        let before = self.fighters.clone();
        for (f, b) in self.busy_acts() {
            let Act::Strike { line, lunge, .. } = b.act else { continue };
            if b.until != t {
                continue;
            }
            let target = b.target;
            let foe = &before[target];
            let extended = matches!(foe.busy, Some(Busy { act: Act::Recover { extended: true }, .. }));
            let gap = self.gap(f, target) - if extended { STEP } else { 0 };
            let reach = if lunge { WIDE_GAP } else { NARROW_GAP };

            if foe.down || gap > reach {
                let beats = if lunge { cost::LUNGE_RECOVERY } else { cost::THRUST_RECOVERY };
                self.recover(f, target, t, beats, lunge);
                events.push(Event::FellShort { attacker: f, defender: target, lunge });
                continue;
            }
            let parried = matches!(foe.busy, Some(Busy { act: Act::Parry { line: l, fooled: false }, target: pt, .. })
                if l == line && pt == f);
            let started = Duel::strike_start(&b).unwrap_or(b.start);
            let closed = foe.hold.is_some_and(|h| h.against == f && h.line == line && h.since <= started);
            if parried {
                self.fighters[target].hold = Some(Hold { against: f, line, since: t });
                self.fighters[f].hold = None;
                if let Some(pb) = &mut self.fighters[target].busy {
                    pb.until = t;
                }
                self.recover(f, target, t, cost::STOPPED_RECOVERY, lunge);
                events.push(Event::Parried { who: target, attacker: f });
            } else if closed {
                self.recover(f, target, t, cost::STOPPED_RECOVERY, lunge);
                events.push(Event::LineClosed { attacker: f, defender: target });
            } else {
                hits.push((f, target, if lunge { Blow::Lunge } else { Blow::Thrust }));
            }
        }
    }

    fn move_feet(&mut self, t: u32) {
        let steps: Vec<(FighterId, FighterId, bool)> = self
            .busy_acts()
            .into_iter()
            .filter(|(_, b)| b.until == t)
            .filter_map(|(f, b)| match b.act {
                Act::StepIn => Some((f, b.target, true)),
                Act::StepOut => Some((f, b.target, false)),
                _ => None,
            })
            .collect();
        // Give ground first, so that following a retreat works.
        for &(f, target, _) in steps.iter().filter(|s| !s.2) {
            self.fighters[f].pos = self.step_out_pos(f, target);
        }
        let before = self.fighters.clone();
        for &(f, target, _) in steps.iter().filter(|s| s.2) {
            let gap = (before[f].pos - before[target].pos).abs();
            let room = (gap - NARROW_GAP).max(0);
            let both = steps.contains(&(target, f, true));
            let dist = STEP.min(if both { room / 2 } else { room });
            self.fighters[f].pos += (before[target].pos - before[f].pos).signum() * dist;
        }
        self.drop_broken_holds();
    }

    /// A real strike by `by`, aimed at `on`, that is still on its way after beat `t`.
    fn strike_in_flight(&self, by: FighterId, on: FighterId, t: u32) -> Option<u32> {
        self.fighters[by]
            .busy
            .filter(|b| matches!(b.act, Act::Strike { .. }) && b.target == on && b.until > t && !self.fighters[by].down)
            .map(|b| b.until)
    }

    fn resolve_feints(&mut self, t: u32, events: &mut Vec<Event>) {
        for (f, b) in self.busy_acts() {
            if b.act != Act::Feint || b.until != t {
                continue;
            }
            if self.strike_in_flight(b.target, f, t).is_some() {
                self.recover(f, b.target, t, cost::CAUGHT_FEINT, false);
                events.push(Event::FeintCaught { who: f });
            } else {
                self.fighters[f].feinted_at = Some(t);
            }
        }
    }

    /// A parry stays up until the blow it is waiting for arrives. If there was no blow, only
    /// a feint, the sword has been drawn wide.
    fn resolve_parries(&mut self, t: u32, events: &mut Vec<Event>) {
        for (f, b) in self.busy_acts() {
            let Act::Parry { line, fooled: false } = b.act else { continue };
            if b.until != t || b.start + 1 != t {
                continue;
            }
            let foe = b.target;
            let feint = self.fighters[foe].feinted_at;
            if feint == Some(b.start) && b.start > 0 || feint == Some(t) {
                self.fighters[f].busy =
                    Some(Busy { act: Act::Parry { line, fooled: true }, until: b.start + cost::FOOLED_PARRY, ..b });
                events.push(Event::Fooled { who: f, by: foe });
            } else if let Some(lands) = self.strike_in_flight(foe, f, t) {
                self.fighters[f].busy = Some(Busy { until: lands, ..b });
            }
        }
    }

    fn refresh_public(&mut self) {
        let striking: Vec<bool> =
            self.fighters.iter().map(|f| matches!(f.busy, Some(Busy { act: Act::Strike { .. }, .. }))).collect();
        for (i, f) in self.fighters.iter().enumerate() {
            let old = self.public[i];
            let feint_showing = f.busy.is_none() && self.now > 0 && f.feinted_at == Some(self.now);
            let (seen, started) = match f.busy {
                _ if f.down => (Seen::Down, self.now),
                None if feint_showing => (Seen::Body, self.now - 1),
                None => (Seen::Ready, self.now),
                Some(b) => (
                    match b.act {
                        Act::Hold => Seen::Ready,
                        Act::StepIn | Act::StepOut => Seen::Foot,
                        Act::Gain(_) | Act::Disengage | Act::Counter => Seen::Blade,
                        Act::Parry { fooled: false, .. } => Seen::Blade,
                        Act::Parry { fooled: true, .. } => Seen::OffBalance,
                        Act::Feint | Act::Strike { .. } => Seen::Body,
                        Act::Recover { extended } => Seen::Recovering { extended },
                    },
                    b.start,
                ),
            };
            // A strike hides where the sword is going, including any change of ownership
            // that would give it away.
            let hidden_pair = f.hold.or(old.hold).is_some_and(|h| striking[h.against]);
            self.public[i] = PublicFighter {
                pos: f.pos,
                blade: if striking[i] { old.blade } else { f.blade },
                hold: if striking[i] || hidden_pair { old.hold } else { f.hold },
                seen,
                elapsed: self.now - started,
                target: f.busy.map(|b| b.target).or_else(|| self.nearest_opponent(i)).unwrap_or(i),
            };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Choice::*;
    use super::Line::*;
    use super::*;

    /// Play scripted choices. Each fighter's next choice is used whenever they are free.
    fn play(mut duel: Duel, scripts: &[&[Choice]]) -> (Duel, Vec<Event>) {
        let mut next = vec![0; scripts.len()];
        let mut events = Vec::new();
        for _ in 0..40 {
            if duel.is_over() {
                break;
            }
            for f in duel.free() {
                let choice = scripts[f].get(next[f]).copied().unwrap_or(Hold);
                next[f] += 1;
                let target = duel.nearest_opponent(f).unwrap();
                duel.start(f, target, choice, &mut events);
            }
            duel.advance(&mut events);
        }
        (duel, events)
    }

    fn wide() -> Duel {
        Duel::new(&[7, 11])
    }
    fn narrow() -> Duel {
        Duel::new(&[8, 10])
    }
    fn hits(events: &[Event]) -> Vec<(FighterId, FighterId, Blow)> {
        events
            .iter()
            .filter_map(|e| match *e {
                Event::Hit { by, on, how } => Some((by, on, how)),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn costs_follow_the_treatise() {
        assert_eq!(wide().beats_for(0, 1, Strike(Inside)), Some(3));
        assert_eq!(narrow().beats_for(0, 1, Strike(Inside)), Some(2));
        assert_eq!(wide().beats_for(0, 1, Counter), Some(1));
        assert_eq!(wide().beats_for(0, 1, Strike(Outside)), Some(4));
    }

    #[test]
    fn undefended_strikes_hit() {
        let (d, e) = play(wide(), &[&[Strike(Inside)], &[]]);
        assert_eq!(hits(&e), [(0, 1, Blow::Lunge)]);
        assert_eq!(d.now, 3);
        let (d, e) = play(narrow(), &[&[Strike(Inside)], &[]]);
        assert_eq!(hits(&e), [(0, 1, Blow::Thrust)]);
        assert_eq!(d.now, 2);
    }

    /// The worked example in the design document.
    #[test]
    fn design_document_example() {
        let (d, e) = play(wide(), &[&[Gain(Inside), Hold, Counter], &[Hold, Strike(Outside)]]);
        assert_eq!(hits(&e), [(0, 1, Blow::CounterAttack)]);
        assert_eq!(d.now, 3);
    }

    #[test]
    fn strike_into_an_owned_line_fails() {
        let (_, e) = play(wide(), &[&[Gain(Inside)], &[Hold, Strike(Inside)]]);
        assert!(hits(&e).is_empty());
        assert!(e.contains(&Event::LineClosed { attacker: 1, defender: 0 }));
    }

    #[test]
    fn gaining_is_too_slow_to_stop_a_strike_already_started() {
        let (_, e) = play(narrow(), &[&[Gain(Inside)], &[Strike(Inside)]]);
        assert_eq!(hits(&e), [(1, 0, Blow::Thrust)]);
    }

    #[test]
    fn counter_fails_against_an_owned_line() {
        let (_, e) = play(wide(), &[&[Gain(Inside), Strike(Inside)], &[Hold, Hold, Counter]]);
        assert_eq!(hits(&e), [(0, 1, Blow::Lunge)]);
        assert!(e.contains(&Event::CounterMissed { who: 1, against_owned_line: true }));
    }

    #[test]
    fn late_counter_is_a_double_hit() {
        let (d, e) = play(wide(), &[&[Strike(Inside)], &[Hold, Hold, Counter]]);
        assert_eq!(hits(&e).len(), 2);
        assert_eq!(d.standing().count(), 0);
    }

    #[test]
    fn disengage_escapes_and_can_be_countered() {
        let (d, _) = play(wide(), &[&[Gain(Inside)], &[Hold, Disengage]]);
        assert_eq!(d.fighters()[0].hold, None);
        let (_, e) = play(wide(), &[&[Gain(Inside), Counter], &[Hold, Disengage]]);
        assert_eq!(hits(&e), [(0, 1, Blow::CounterDisengage)]);
    }

    #[test]
    fn gaining_the_new_line_answers_a_disengage() {
        let (d, _) = play(wide(), &[&[Gain(Inside), Gain(Outside)], &[Hold, Disengage]]);
        assert_eq!(d.fighters()[0].hold.map(|h| h.line), Some(Outside));
    }

    #[test]
    fn right_parry_sets_up_a_riposte_and_wrong_parry_is_hit() {
        let (_, e) = play(wide(), &[&[Strike(Inside)], &[Hold, Parry(Inside), Strike(Inside)]]);
        assert!(e.contains(&Event::Parried { who: 1, attacker: 0 }));
        // From wide the riposte is a lunge, which leaves the attacker one beat to answer. From
        // narrow it is a thrust and lands before they recover.
        let (_, e2) = play(narrow(), &[&[Strike(Inside)], &[Hold, Parry(Inside), Strike(Inside)]]);
        assert_eq!(hits(&e2), [(1, 0, Blow::Thrust)]);
        assert_eq!(hits(&e), [(1, 0, Blow::Lunge)]);
        let (_, e) = play(wide(), &[&[Strike(Inside)], &[Hold, Parry(Outside)]]);
        assert_eq!(hits(&e), [(0, 1, Blow::Lunge)]);
    }

    #[test]
    fn feint_draws_a_parry_or_counter_then_the_lunge_lands() {
        for reply in [Parry(Inside), Counter] {
            let (_, e) = play(wide(), &[&[Feint, Strike(Inside)], &[Hold, reply]]);
            assert_eq!(hits(&e), [(0, 1, Blow::Lunge)], "{reply:?}");
        }
        // Parrying too early is fooled as well.
        let (_, e) = play(wide(), &[&[Feint], &[Parry(Inside)]]);
        assert!(e.contains(&Event::Fooled { who: 1, by: 0 }));
    }

    #[test]
    fn plain_attack_beats_a_feint_up_close() {
        let (_, e) = play(narrow(), &[&[Feint, Parry(Inside)], &[Strike(Inside)]]);
        assert_eq!(hits(&e), [(1, 0, Blow::Thrust)]);
    }

    #[test]
    fn feint_and_strike_look_the_same() {
        let after = |choice| {
            let mut d = wide();
            let mut e = Vec::new();
            d.start(0, 1, choice, &mut e);
            d.start(1, 0, Hold, &mut e);
            d.advance(&mut e);
            d.public().to_vec()
        };
        assert_eq!(after(Feint), after(Strike(Inside)));
        assert_eq!(after(Feint), after(Strike(Outside)));
    }

    #[test]
    fn changing_line_while_striking_stays_hidden() {
        let mut d = wide();
        let mut e = Vec::new();
        d.start(0, 1, Hold, &mut e);
        d.start(1, 0, Gain(Inside), &mut e);
        d.advance(&mut e);
        d.start(0, 1, Strike(Outside), &mut e);
        d.start(1, 0, Hold, &mut e);
        d.advance(&mut e);
        assert_eq!(d.fighters()[1].hold, None);
        assert!(d.public()[1].hold.is_some());
        assert_eq!(d.public()[0].blade, Inside);
    }

    #[test]
    fn stepping_back_in_time_makes_a_lunge_fall_short() {
        let (_, e) = play(wide(), &[&[Strike(Inside)], &[Hold, StepOut, Strike(Inside)]]);
        assert!(e.iter().any(|e| matches!(e, Event::FellShort { .. })));
        // Lunging at once catches the attacker still stretched out.
        assert_eq!(hits(&e), [(1, 0, Blow::Lunge)]);
        // On the last beat it is too late.
        let (_, e) = play(wide(), &[&[Strike(Inside)], &[Hold, Hold, StepOut]]);
        assert_eq!(hits(&e), [(0, 1, Blow::Lunge)]);
    }

    #[test]
    fn nobody_leaves_the_strip_or_passes_through() {
        let (d, _) = play(Duel::one_on_one(), &[&[StepOut; 9], &[StepIn; 30]]);
        assert_eq!(d.fighters()[0].pos, 0);
        assert_eq!(d.fighters()[1].pos, 2);
        let (d, _) = play(wide(), &[&[StepIn], &[StepIn]]);
        assert_eq!((d.fighters()[0].pos, d.fighters()[1].pos), (8, 10));
    }

    #[test]
    fn three_fighters_resolve() {
        let duel = Duel::new(&[4, 8, 12]);
        // The middle fighter strikes left and is struck from the right.
        let (d, e) = play(duel, &[&[Hold], &[Strike(Inside)], &[Strike(Inside)]]);
        assert!(hits(&e).contains(&(2, 1, Blow::Lunge)));
        assert!(!d.fighters()[2].down);
    }
}
