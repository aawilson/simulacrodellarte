//! Plays many computer matches to check that no single habit wins.
//! Run with `cargo run --release --example balance`.

use duel_core::ai::{choose, Rng};
use duel_core::*;
use std::collections::BTreeMap;

type Policy<'a> = &'a dyn Fn(&Duel, usize, usize, &mut Rng) -> Choice;

fn exchange(policies: [Policy; 2], rng: &mut Rng, tally: &mut BTreeMap<String, u32>) -> (Option<usize>, u32, u32, u32) {
    let mut d = Duel::one_on_one();
    let (mut events, mut windows, mut reactions) = (Vec::new(), 0, 0);
    while !d.is_over() && d.now < 400 {
        let free = d.free();
        if !free.is_empty() {
            windows += 1;
            reactions += free.iter().any(|&f| d.sees_attack(f)) as u32;
        }
        let picks: Vec<_> = free.iter().map(|&f| (f, policies[f](&d, f, 1 - f, rng))).collect();
        for (f, c) in picks {
            d.start(f, 1 - f, c, &mut events);
        }
        d.advance(&mut events);
    }
    for e in &events {
        if let Event::Hit { how, .. } = e {
            *tally.entry(format!("{how:?}")).or_default() += 1;
        }
    }
    let w = d.standing().collect::<Vec<_>>();
    (if w.len() == 1 { Some(w[0]) } else { None }, d.now, windows, reactions)
}

fn main() {
    let n = 20_000;
    let mut rng = Rng::new(7);
    let blade = |d: &Duel, me: usize| d.fighters()[me].blade;
    let approach = |d: &Duel, me: usize, foe: usize| d.measure(me, foe) == Measure::Out;
    let good = |d: &Duel, a: usize, b: usize, r: &mut Rng| choose(d, a, b, 1.0, r);
    let weak = |d: &Duel, a: usize, b: usize, r: &mut Rng| choose(d, a, b, 0.45, r);
    let middling = |d: &Duel, a: usize, b: usize, r: &mut Rng| choose(d, a, b, 0.75, r);
    let lunge = |d: &Duel, a: usize, b: usize, _: &mut Rng| {
        if approach(d, a, b) {
            Choice::StepIn
        } else {
            Choice::Strike(blade(d, a))
        }
    };
    let rush = |d: &Duel, a: usize, b: usize, _: &mut Rng| {
        if d.measure(a, b) != Measure::Narrow {
            Choice::StepIn
        } else {
            Choice::Strike(blade(d, a))
        }
    };
    let react_counter = |d: &Duel, a: usize, b: usize, _: &mut Rng| {
        if approach(d, a, b) {
            Choice::StepIn
        } else if d.sees_attack(a) {
            Choice::Counter
        } else {
            Choice::Hold
        }
    };
    let react_parry = |d: &Duel, a: usize, b: usize, _: &mut Rng| {
        if approach(d, a, b) {
            Choice::StepIn
        } else if d.sees_attack(a) {
            Choice::Parry(d.public()[b].blade)
        } else if matches!(d.public()[b].seen, Seen::Recovering { .. }) {
            Choice::Strike(blade(d, a))
        } else {
            Choice::Hold
        }
    };
    let react_step = |d: &Duel, a: usize, b: usize, _: &mut Rng| {
        if matches!(d.public()[b].seen, Seen::Recovering { .. }) {
            Choice::Strike(blade(d, a))
        } else if d.sees_attack(a) {
            Choice::StepOut
        } else if approach(d, a, b) {
            Choice::StepIn
        } else {
            Choice::Hold
        }
    };
    let gain_lunge = |d: &Duel, a: usize, b: usize, _: &mut Rng| {
        if approach(d, a, b) {
            Choice::StepIn
        } else if d.fighters()[a].hold.is_some() {
            Choice::Strike(blade(d, a))
        } else {
            Choice::Gain(d.public()[b].blade)
        }
    };
    let feint_lunge = |d: &Duel, a: usize, b: usize, r: &mut Rng| {
        if approach(d, a, b) {
            Choice::StepIn
        } else if r.unit() < 0.5 {
            Choice::Feint
        } else {
            Choice::Strike(blade(d, a))
        }
    };
    let always_counter =
        |d: &Duel, a: usize, b: usize, _: &mut Rng| if approach(d, a, b) { Choice::StepIn } else { Choice::Counter };
    let list: [(&str, Policy); 11] = [
        ("strong", &good),
        ("fair", &middling),
        ("easy", &weak),
        ("only lunge", &lunge),
        ("rush and thrust", &rush),
        ("wait and counter", &react_counter),
        ("wait, parry, riposte", &react_parry),
        ("wait, step back, lunge", &react_step),
        ("gain then lunge", &gain_lunge),
        ("feint or lunge", &feint_lunge),
        ("only counter", &always_counter),
    ];
    println!("{:24} {:>6} {:>6} {:>6} | beats windows reactions", "habit vs strong", "win%", "lose%", "none%");
    for (name, p) in list {
        let (mut w, mut l, mut beats, mut wins, mut reacts) = (0, 0, 0, 0, 0);
        let mut tally = BTreeMap::new();
        for _ in 0..n {
            let (r, b, k, x) = exchange([p, &good], &mut rng, &mut tally);
            w += (r == Some(0)) as u32;
            l += (r == Some(1)) as u32;
            beats += b;
            wins += k;
            reacts += x;
        }
        let f = |x: u32| x as f32 * 100.0 / n as f32;
        println!(
            "{name:24} {:6.1} {:6.1} {:6.1} | {:5.1} {:5.1} {:5.1}  {}",
            f(w),
            f(l),
            100.0 - f(w) - f(l),
            beats as f32 / n as f32,
            wins as f32 / n as f32,
            reacts as f32 / n as f32,
            if name == "strong" { format!("{tally:?}") } else { String::new() }
        );
    }
}
