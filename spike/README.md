# Speed test for 0.2.0

Can one world run fast enough in Rust to be worth the port? This runs part of the 0.1 rules on real saved worlds. It is throwaway code: the engine itself
will be written afresh, with what was learned here.

**Answer: yes, with room to spare.** The goal was 600 ticks/s on one thread and 900 on all cores, for the whole tick.

## Results

Measured on 27 December 2026 on a Linux desktop (i5-12600KF, 10 cores), before other work started on it. Medium worlds, 1400×1000.

| Saved world | Creatures | Can think | 1 thread | 4 threads | Best | With |
|---|---|---|---|---|---|---|
| 2026-12-27-114822 | 2,245 | 237 | 2,773 ticks/s | 5,028 | 5,912 | 10 threads |
| 2026-12-26-210624 | 1,082 | 239 | 1,922 | 5,470 | 7,059 | 6 threads |
| 2026-12-26-205044 | 2,030 | 863 | 1,095 | 2,824 | 3,797 | 10 threads |

- Python (PyPy) does **the same part of the rules** in the first world at 51 ticks/s, so one thread of Rust is about 50 times as fast. Python was timed beside five others like it, which may have slowed it a little.
- A MacBook with an M5 does the first world at 6,018 ticks/s on one thread and 10,400 on four.

### What this leaves out

Eating, birth, growth, death, weather and the museum. They take 13 to 20% of Python's tick in the first world, so up to 3.5 ms. **If those turn out
only 5 times as fast in Rust, and none of it runs in parallel, the whole tick would still do about 900 ticks/s on one thread and 1,100 on ten.** At 10 times it would be
about 1,400 and 1,900. That is an estimate, not a measurement.

Nobody is born or dies here, so the crowd stays as it was saved.

## Is it doing the right work?

`export.py` has Python write down what every creature that thinks senses and does. The Rust version agrees on all 75,950 values in four worlds, to within 6.3e-14.
Light, upkeep, broth and movement are ported too, but were **not** checked against Python.

## What was learned

- **One pass is enough.** If everyone looks at a snapshot of the world and changes only itself, sensing, thinking, moving and upkeep fit in one parallel pass,
  so threads are waited for once per tick.
- **Results don't depend on threads or on the machine.** Every number of threads gave the same world, to the last bit. So did the Mac and the Linux desktop, with
  sines and the like computed in plain Rust (`--features same-everywhere`), which cost no speed worth mentioning.
- **Threads help a medium world 2 to 3.7 times.** After that, sorting the world into squares is the limit, as it runs on one thread.
- **A big world only gains twice.** 20,205 creatures went from 137 to 285 ticks/s. A third of the time on one thread is sorting. Each eye's table of what it sees is 34 kB,
  which is too much to keep close at hand for thousands of creatures.
- **Threads suffer badly on a busy computer.** With ten other programs running on the Mac, four threads fell from 11,000 ticks/s to 230–420, while one thread still did 1,550.
  When the system pauses one thread, the rest wait for it. `rayon`, the usual library for this, was worse: 67–116, and about a third slower on a quiet Mac.

## Running it

    uv run spike/export.py worlds/NAME.json.gz /tmp/world.json      # only reads the save
    cd spike && cargo build --release
    ./target/release/spike check /tmp/world.json
    ./target/release/spike time /tmp/world.json 2000 1 1 4 8        # ticks, how many times to repeat the map each way, numbers of threads
