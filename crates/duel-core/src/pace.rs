//! The clock around the rules: who may choose, for how long, and who is winning.

use crate::rules::*;

/// Every timing in the game, in milliseconds. These are guesses to tune by feel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pace {
    /// Time to choose when nothing is coming at you.
    pub choice_ms: u32,
    /// Time to choose when an attack is on its way.
    pub reaction_ms: u32,
    /// How long one beat of action takes to play.
    pub beat_ms: u32,
    /// Pause between exchanges, long enough to read what happened.
    pub pause_ms: u32,
    /// Exchanges needed to win. 3 is a best of five.
    pub target_score: u32,
}

impl Default for Pace {
    fn default() -> Self {
        Pace { choice_ms: 2000, reaction_ms: 1000, beat_ms: 300, pause_ms: 2400, target_score: 3 }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    /// Before each exchange.
    Salute {
        left: u32,
    },
    Deciding {
        left: u32,
        total: u32,
        reaction: bool,
    },
    Beat {
        left: u32,
    },
    ExchangeOver {
        left: u32,
        winner: Option<FighterId>,
    },
    MatchOver {
        winner: FighterId,
    },
}

/// How one player coped with the pace.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stats {
    pub choices: u32,
    pub choice_ms: u32,
    pub reactions: u32,
    pub reaction_ms: u32,
    /// Windows that ran out before this player chose.
    pub missed: u32,
}

#[derive(Clone, Debug)]
pub struct Match {
    pub duel: Duel,
    pub pace: Pace,
    pub phase: Phase,
    pub scores: Vec<u32>,
    pub stats: Vec<Stats>,
    pub exchanges: u32,
    /// Time spent deciding or fighting, without the pauses between exchanges.
    pub fighting_ms: u32,
    /// Choices locked in during this window. Never show these to the other player.
    pending: Vec<Option<Choice>>,
}

const SALUTE_MS: u32 = 900;

impl Match {
    pub fn one_on_one(pace: Pace) -> Match {
        let duel = Duel::one_on_one();
        let n = duel.fighters().len();
        Match {
            duel,
            pace,
            phase: Phase::Salute { left: SALUTE_MS },
            scores: vec![0; n],
            stats: vec![Stats::default(); n],
            exchanges: 0,
            fighting_ms: 0,
            pending: vec![None; n],
        }
    }

    pub fn can_choose(&self, me: FighterId) -> bool {
        matches!(self.phase, Phase::Deciding { .. })
            && self.pending[me].is_none()
            && self.duel.fighters()[me].busy.is_none()
            && !self.duel.fighters()[me].down
    }

    pub fn chosen(&self, me: FighterId) -> Option<Choice> {
        self.pending[me]
    }

    /// Lock in a choice. Returns false if it is not this fighter's moment or not possible.
    pub fn commit(&mut self, me: FighterId, choice: Choice) -> bool {
        let Phase::Deciding { left, total, reaction } = self.phase else { return false };
        let Some(target) = self.duel.nearest_opponent(me) else { return false };
        if !self.can_choose(me) || !self.duel.is_legal(me, target, choice) {
            return false;
        }
        self.pending[me] = Some(choice);
        let s = &mut self.stats[me];
        if reaction {
            s.reactions += 1;
            s.reaction_ms += total - left;
        } else {
            s.choices += 1;
            s.choice_ms += total - left;
        }
        true
    }

    /// Move the clock on. Call with small steps, one frame at a time.
    pub fn tick(&mut self, ms: u32, events: &mut Vec<Event>) {
        match self.phase {
            Phase::Salute { left } if left > ms => self.phase = Phase::Salute { left: left - ms },
            Phase::Salute { .. } => self.open_window(),
            Phase::Deciding { left, total, reaction } => {
                self.fighting_ms += ms;
                let waiting = self.duel.free().into_iter().any(|f| self.pending[f].is_none());
                if waiting && left > ms {
                    self.phase = Phase::Deciding { left: left - ms, total, reaction };
                } else {
                    self.close_window(events);
                }
            }
            Phase::Beat { left } if left > ms => {
                self.fighting_ms += ms;
                self.phase = Phase::Beat { left: left - ms };
            }
            Phase::Beat { .. } => {
                self.fighting_ms += ms;
                self.duel.advance(events);
                if self.duel.is_over() {
                    self.finish_exchange();
                } else {
                    self.open_window();
                }
            }
            Phase::ExchangeOver { left, winner } if left > ms => {
                self.phase = Phase::ExchangeOver { left: left - ms, winner };
            }
            Phase::ExchangeOver { .. } => {
                let winner = (0..self.scores.len()).find(|&f| self.scores[f] >= self.pace.target_score);
                if let Some(winner) = winner {
                    self.phase = Phase::MatchOver { winner };
                } else {
                    self.duel = Duel::one_on_one();
                    self.phase = Phase::Salute { left: SALUTE_MS };
                }
            }
            Phase::MatchOver { .. } => {}
        }
    }

    fn open_window(&mut self) {
        let free = self.duel.free();
        if free.is_empty() {
            self.phase = Phase::Beat { left: self.pace.beat_ms };
            return;
        }
        // One window for everyone. If the lengths differed, a fighter who had feinted would
        // be given away by still having time left.
        let reaction = free.iter().any(|&f| self.duel.sees_attack(f));
        let total = if reaction { self.pace.reaction_ms } else { self.pace.choice_ms };
        self.phase = Phase::Deciding { left: total, total, reaction };
    }

    fn close_window(&mut self, events: &mut Vec<Event>) {
        for f in self.duel.free() {
            let choice = self.pending[f].take().unwrap_or_else(|| {
                self.stats[f].missed += 1;
                Choice::Hold
            });
            if let Some(target) = self.duel.nearest_opponent(f) {
                self.duel.start(f, target, choice, events);
            }
        }
        self.phase = Phase::Beat { left: self.pace.beat_ms };
    }

    fn finish_exchange(&mut self) {
        self.exchanges += 1;
        let winner = self.duel.standing().next();
        if let Some(w) = winner {
            self.scores[w] += 1;
        }
        self.phase = Phase::ExchangeOver { left: self.pace.pause_ms, winner };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(m: &mut Match, ms: u32) -> Vec<Event> {
        let mut e = Vec::new();
        for _ in 0..ms / 10 {
            m.tick(10, &mut e);
        }
        e
    }

    #[test]
    fn window_closes_as_soon_as_everyone_has_chosen() {
        let mut m = Match::one_on_one(Pace::default());
        run(&mut m, 900);
        assert!(matches!(m.phase, Phase::Deciding { total: 2000, .. }));
        assert!(m.commit(0, Choice::StepIn));
        assert!(!m.commit(0, Choice::Hold), "a choice cannot be changed");
        run(&mut m, 100);
        assert!(matches!(m.phase, Phase::Deciding { .. }));
        assert!(m.commit(1, Choice::Hold));
        run(&mut m, 20);
        assert!(matches!(m.phase, Phase::Beat { .. }));
    }

    #[test]
    fn running_out_of_time_holds_guard() {
        let mut m = Match::one_on_one(Pace::default());
        let e = run(&mut m, 2950);
        assert!(e.contains(&Event::Started { who: 0, choice: Choice::Hold }));
        assert_eq!(m.stats[0].missed, 1);
    }

    #[test]
    fn incoming_attack_shortens_the_window() {
        let mut m = Match::one_on_one(Pace::default());
        run(&mut m, 900);
        m.commit(0, Choice::Strike(Line::Inside));
        m.commit(1, Choice::Hold);
        run(&mut m, 320);
        assert!(matches!(m.phase, Phase::Deciding { total: 1000, reaction: true, .. }));
    }

    #[test]
    fn match_ends_at_the_target_score() {
        let mut m = Match::one_on_one(Pace::default());
        let mut e = Vec::new();
        for _ in 0..100_000 {
            if m.can_choose(0) {
                let choice =
                    if m.duel.measure(0, 1) == Measure::Out { Choice::StepIn } else { Choice::Strike(Line::Inside) };
                m.commit(0, choice);
            }
            m.tick(16, &mut e);
        }
        assert_eq!(m.phase, Phase::MatchOver { winner: 0 });
        assert_eq!(m.scores, [3, 0]);
    }
}
