# The 0.2.0 engine

A port of the simulation to Rust, planned in [the spec](../docs/spec-0.2.0.md). It isn't used by the app yet. It does all that 0.1.4 does in a
tick, one creature at a time (`World::step`), and gets exactly the same worlds. It also has the tick of 0.2.0, in which everyone acts at once
(`World::step_together`), on one thread so far. It leaves out what only watches: the family tree, the chronicle, and all of a fossil but its name.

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

**Kept for now:** in 0.1, a parent that bit its own young may defend them by ramming itself. So it does here, until the comparison is no longer needed. Only the new tick has put that right.
The same goes for two slips with things that 0.1 tells apart by which object they are: until a creature has seen something still, it also passes over moving things that it
once found useless, and a root gene that has moved is compared with its copies after it has itself been changed.
