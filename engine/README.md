# The 0.2.0 engine

A port of the simulation to Rust, planned in [the spec](../docs/spec-0.2.0.md). [The app](../app/README.md) runs on it. It does all that 0.1.4 does in a
tick, one creature at a time (`World::step`), and gets exactly the same worlds. It also has the tick of 0.2.0, in which everyone acts at once
(`World::step_together`), on as many threads as you give it. It leaves out what only watches: the family tree, the chronicle, and all of a fossil but its name.

    uv run engine/export.py     # from the main folder, first: the rules and examples from Python
    cd engine
    cargo test
    cargo run --release --example births

And to compare whole worlds with Python, also from the main folder:

    uv run engine/trace.py --all
    cd engine
    cargo run --release --features system-maths --example follow -- target/traces/*

**The rules are frozen in Python** since 0.1.4, but for bugs that spoil a world. `export.py` carries the numbers over into `rules.json` and `src/rules.rs`, and writes examples of what Python makes of
thousands of strands of DNA. The tests check that Rust makes the same of them. So after a change to the numbers, run it again and commit what it wrote.
After a change to the logic, a test fails until that has been ported too.

`tests/machines.rs` checks that every machine gets the same results, to the last bit. That is why sines and powers go through `maths.rs`. `cargo clippy` complains
about any that don't.

**How worlds are compared.** `trace.py` runs worlds in Python and writes down a fingerprint of every number after each tick. `follow` runs them again in Rust and stops at
the first tick where any differs, even in its last bit. That works because this engine can throw Python's own dice (`mersenne.rs`), and with `system-maths` takes its
sines and powers from the same place. The standard set has young worlds of every sort, and two crowds of oddities, as stripes, echoes and traps are rare in young
worlds. The crowds also start with ripe fruit, worn ground and vents on the move, which would take thousands of ticks to come about. After porting a rule, break it on
purpose and see that a trace notices, or it isn't tested. `trace.py` also takes a save, and `--dump` shows the numbers that differ.

On a Mac, `trace.py` turns off PyPy's compiler, which makes it slow. With it on, PyPy 8.0.1 sometimes got numbers wrong there, and differently from run to run. On Linux it
didn't.

**The tick in which everyone acts at once** is in `src/world/together.rs`. Each creature sees how things were when the tick began and changes only itself. What it
does to others is settled after everyone has moved, by the table in the spec. It is held against the other tick in two ways:

- `tests/together.rs` lets a single creature act under each. With nobody to act at the same time, everything has to come out the same but for rounding. That is
  tried for every creature in two young worlds, and in one full of oddities.
- `examples/compare.rs` runs whole worlds under both, and `compare.py` sums up how they differ. Here only the averages over many seeds can agree.

      cargo run --release --example compare -- 60000 1 30 6 > worlds.jsonl
      python3 compare.py worlds.jsonl

**Threads** (`src/threads.rs`, which has all of the unsafe code) share out the snapshot, everyone's turns, what each deed asks for and the search for mates. Light, the
grid and the sharing out itself still run on one. `World::use_threads` sets the most to use. The engine times itself and takes fewer when that is faster, which never
changes what happens: `tests/together.rs` compares worlds on 1, 2, 7 and 16. On a MacBook with an M5, in ticks/s:

| World | 1 thread | 4 | 8 |
|---|---|---|---|
| Medium, 1,605 creatures | 1,564 | 2,776 | 2,914 |
| 2002×1430, 1,122 creatures | 1,249 | 2,306 | 2,499 |

A new medium world got to tick 300,000 in 141 seconds there. To measure these again:

    cargo run --release --example pace -- 1 1 20000 1 4 8
    cargo run --release --example deep -- 1 300000

**Saves** (`src/keep.rs`) hold everything a world needs to go on exactly as if it had never stopped, the numbers in its rules included. `tests/keep.rs` checks that. After a change to the logic,
raise `FORMAT` there, as older saves would go on differently.

**The museum** (`src/museum.rs`) holds what is known of each fossil, and the family tree. That is pruned every 500 ticks to the living, the fossils and the ancestors in whom their lines meet.

**The chronicle** (`src/chronicle.rs`) records what really happened: counts over time, the first of each ability, and record holders.

**Kept for now:** in 0.1, a parent that bit its own young may defend them by ramming itself. So it does here, until the comparison is no longer needed. Only the new tick has put that right.
The same goes for two slips with things that 0.1 tells apart by which object they are: until a creature has seen something still, it also passes over moving things that it
once found useless, and a root gene that has moved is compared with its copies after it has itself been changed.
