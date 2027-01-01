//! A computer opponent. It reads only public information plus its own sword, so it can be
//! fooled by feints just like a player.

use crate::rules::*;

/// Small deterministic random source, so matches can be replayed from a seed.
#[derive(Clone, Debug)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Rng {
        Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }

    pub fn unit(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 40) as f32 / (1u64 << 24) as f32
    }
}

/// `skill` runs from 0 (often picks badly) to 1 (always plays the situation).
pub fn choose(duel: &Duel, me: FighterId, foe: FighterId, skill: f32, rng: &mut Rng) -> Choice {
    use Choice::*;
    let mine = &duel.fighters()[me];
    let them = duel.public()[foe];
    let blade = mine.blade;
    let off = blade.other();
    let their = them.blade;
    let i_own = mine.hold.is_some_and(|h| h.against == foe);
    let they_own = them.hold.is_some_and(|h| h.against == me);
    let measure = duel.measure(me, foe);

    let my_feint_shows = duel.public()[me].seen == Seen::Body;

    let table: Vec<(Choice, f32)> = if my_feint_shows && them.seen != Seen::Body && measure != Measure::Out {
        vec![(Strike(blade), 62.0), (Strike(off), 10.0), (Hold, 16.0), (Gain(their), 12.0)]
    } else if them.seen == Seen::Body && them.target == me {
        let guess = [(Parry(their), 24.0), (Parry(their.other()), 20.0)];
        let mut t = guess.to_vec();
        match measure {
            Measure::Narrow => t.extend([(Counter, 14.0), (Hold, 14.0), (StepOut, 8.0), (Strike(blade), 8.0)]),
            Measure::Wide => t.extend([(StepOut, 22.0), (Hold, 20.0), (Counter, if they_own { 2.0 } else { 26.0 })]),
            Measure::Out => t = vec![(Hold, 50.0), (StepOut, 15.0), (Strike(blade), 20.0)],
        }
        t
    } else if matches!(them.seen, Seen::Recovering { .. } | Seen::OffBalance) {
        match (measure, them.seen) {
            (Measure::Out, Seen::Recovering { extended: true }) => vec![(Strike(blade), 70.0), (StepIn, 30.0)],
            (Measure::Out, _) => vec![(StepIn, 1.0)],
            _ => vec![(Strike(blade), 80.0), (Gain(their), 20.0)],
        }
    } else {
        match measure {
            Measure::Out => vec![(StepIn, 62.0), (Hold, 30.0), (Disengage, 4.0), (Strike(blade), 4.0)],
            _ if they_own => vec![
                (Disengage, 28.0),
                (StepOut, 22.0),
                (Gain(their), 18.0),
                (Strike(off), 12.0),
                (Parry(their), 10.0),
                (Hold, 10.0),
            ],
            _ if i_own => vec![
                (Strike(blade), 28.0),
                (Strike(off), 16.0),
                (Hold, 14.0),
                (Counter, 10.0),
                (Feint, 22.0),
                (Gain(off), 8.0),
                (StepIn, 8.0),
            ],
            Measure::Wide => vec![
                (Gain(their), 30.0),
                (Feint, 24.0),
                (Hold, 12.0),
                (Strike(blade), 7.0),
                (Strike(off), 8.0),
                (StepIn, 9.0),
                (Disengage, 6.0),
                (Counter, 6.0),
                (StepOut, 2.0),
            ],
            Measure::Narrow => vec![
                (Strike(blade), 22.0),
                (Strike(off), 18.0),
                (Feint, 10.0),
                (Gain(their), 16.0),
                (StepOut, 14.0),
                (Parry(their), 14.0),
                (Counter, 12.0),
                (Hold, 6.0),
            ],
        }
    };

    let careless = rng.unit() > skill;
    let options: Vec<(Choice, f32)> = if careless {
        // A weak player hesitates or does something unhelpful, but still walks up to fight.
        [Hold, Hold, StepIn, Disengage, Gain(blade), Parry(off), Strike(blade)].map(|c| (c, 1.0)).to_vec()
    } else {
        table
    };
    let options: Vec<_> = options.into_iter().filter(|&(c, _)| duel.is_legal(me, foe, c)).collect();
    let mut roll = rng.unit() * options.iter().map(|o| o.1).sum::<f32>();
    for &(choice, weight) in &options {
        roll -= weight;
        if roll <= 0.0 {
            return choice;
        }
    }
    Hold
}
