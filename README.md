# Simulacro dell'Arte

A quick, tactical rapier duel based on the ideas in Ridolfo Capo Ferro's *Gran Simulacro
dell'Arte e dell'Uso della Scherma* (1610): distance, time, and who controls the line.

This is a prototype. Its job is to show whether the pace feels right.

## Run it

Desktop:

    cargo run --release -p duel-game

On Linux you also need the usual X11 and OpenGL libraries.

Browser, including phones (needs `rustup target add wasm32-unknown-unknown` and Python 3):

    ./web/build.sh

That writes `dist/index.html`, a single file that you can open or host anywhere.

## Change the pace

The menu has a control for each timing. The defaults are in `Pace::default()` in
[`crates/duel-core/src/pace.rs`](crates/duel-core/src/pace.rs), and the cost of each action in
beats is in the `cost` module of [`crates/duel-core/src/rules.rs`](crates/duel-core/src/rules.rs).

## How it is laid out

| Part | What it does |
| --- | --- |
| `duel-core/rules.rs` | Resolves one exchange, a beat at a time. Deterministic, no dependencies. |
| `duel-core/pace.rs` | Decision windows, score, and timing statistics. |
| `duel-core/ai.rs` | The computer opponent. It sees only what a player can see. |
| `duel-game` | Drawing, touch and keyboard input, using [macroquad](https://macroquad.rs). |

Rules worth knowing before changing them:

- Inside a beat, swords move first, then blows land, then feet move. A parry on the last beat is
  in time; a step back is not.
- `Duel::public()` is everything a player may see of the others. A feint and a strike look
  identical there. Online play should send only this.
- `Duel` takes any number of fighters. Distance is worked out per pair, and a sword can own a line
  against one opponent at a time. The clock and the screen are still one-on-one.

## Check it

    cargo test
    cargo run --release -p duel-core --example balance

The second command plays thousands of computer matches, to show whether one simple habit beats
everything else.

## Licences

The code is released into the public domain (see `LICENSE`). The fonts in
`crates/duel-game/assets` are Alegreya Sans and IM Fell Double Pica SC, under the SIL Open Font
License; their licence texts sit beside them.
