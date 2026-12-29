# The 0.2.0 engine

The simulation, in Rust, planned in [the spec](../docs/spec-0.2.0.md). [The app](../app/README.md) runs on it. In a tick everyone acts at once
(`World::step_together`), on as many threads as you give it. There is also the tick of 0.1, in which creatures take turns (`World::step`). Only the tests use that.

    cd engine
    cargo test
    cargo run --release --example births

**The rules** are here and nowhere else. `rules.json` has the numbers, and `src/rules.rs` says what each means. To add one, put it in both. The app can also change any of
them for one world, with `--set`.

**After changing a rule**, some tests fail, as they compare with what was recorded before. That shows what else the change touched:

- `tests/recorded.rs` has the bodies, abilities, nerves, children and names that some DNA makes, and says which values differ. If they are meant to, record them again with
  `RECORD=1 cargo test --test recorded`. The app's pictures of bodies work the same way: `RECORD=1 cargo test pictures`, in `app`.
- `tests/machines.rs` has fingerprints of whole worlds. Put the new ones in by hand.

The first recordings were made when this engine still got the same as 0.1.4, in Python, to the last bit. How that was checked is in the spec, and the tools for it are under the tag `v0.2.0`.

`tests/machines.rs` checks that every machine gets the same results, to the last bit. That is why sines and powers go through `maths.rs`. `cargo clippy` complains
about any that don't.

**The tick in which everyone acts at once** is in `src/world/together.rs`. Each creature sees how things were when the tick began and changes only itself. What it
does to others is settled after everyone has moved, by the table in the spec. `tests/together.rs` holds it against the other tick, by letting a single creature act under
each. With nobody to act at the same time, everything has to come out the same but for rounding. That is tried for every creature in two young worlds, and in one full of
oddities.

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

**Slips of 0.1** that the old tick still has: a parent that bit its own young may defend them by ramming itself, which the new tick has put right. Two more are in both
ticks, and have to do with things that 0.1 told apart by which object they were: until a creature has seen something still, it also passes over moving things that it
once found useless, and a root gene that has moved is compared with its copies after it has itself been changed.
