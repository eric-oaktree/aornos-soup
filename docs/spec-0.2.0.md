# 0.2.0: a compiled engine that uses every core

**Status:** draft, for review. Nothing is built yet.

## Summary

- **Port the simulation to Rust**, not Go. The whole app becomes one program, and the web pages stay nearly as they are.
- **Change how a tick works**, so that one world can use many cores. This matters as much as the language: today each
  creature acts on what the one before it just did, and no language can run that in parallel.
- **Port first, then make it parallel.** A plain copy of today's rules is checked against Python number by number. Only
  then does the tick change, so a bug in the port can't be mistaken for a change in how life evolves.
- **Balance changes can go on in Python** until the copy matches. Then the rules move to Rust for good.

## Where the time goes now

Measured on 27 December 2026 with the rules now on `main`, on a Linux desktop (i5-12600KF, 10 cores, 16 threads). `uv run` already uses
PyPy, which compiles as it runs, so a port will gain less than usual figures for "Python to Rust" suggest.

| Medium world, 1400×1000 | Alive | Can think | Ticks/s | Median tick | Slowest 1% |
|---|---|---|---|---|---|
| Tick 57,765 | 1,962 | 233 | 58 | 16.7 ms | over 32 ms |
| Tick 279,513 | 1,052 | 190 | 125 | 7.3 ms | over 18 ms |

An older test, before the last few rule changes, had a large world (2000×1400) with 4,640 creatures at 41 ticks/s.

- **The page can't keep its promise.** At 30× it asks for about 900 ticks/s. The first world above gives it 58.
- **Experiments are slow.** Ten worlds of 60,000 ticks, side by side, take 47 to 60 minutes, statistics included.
- **Only one core is used** per world, however many there are.

Share of each tick in those two worlds (timed with extra measuring code, which exaggerates small functions):

| Work | First world | Second world | Can it run in parallel? |
|---|---|---|---|
| Sensing, thinking and acting | 34% | 72% | Yes, once it only reads |
| Upkeep, breath, drifting, broth | 28% | 15% | Yes, apart from shared broth |
| Sharing light | 14% | 5% | Yes, by grid square |
| Grid, remains, deaths | 9% | 3% | Mostly |
| Making children | 7% | 2% | Yes, apart from paying for them |
| Naming species, sampling counts | 1% | under 1% | No, but it is small |

## Goals

These are targets, not predictions. Milestone 1 tests the first two before most of the work is done.

| | Now | Target |
|---|---|---|
| The first world above, one thread | 58 ticks/s | 600 ticks/s |
| The same world, all cores | 58 ticks/s | 900 ticks/s, so 30× is real |
| 20,000 creatures, 10 cores against 1 | no gain | at least 5 times as fast |
| Ten worlds of 60,000 ticks, side by side | 47–60 min | under 6 min |
| Page while the world runs flat out | waits for the ticks | 30 updates/s, never waits |

**What to expect from threads.** In a medium world most of the gain will come from the language and from how data is laid
out. If a tick takes about 1 ms, handing work to threads and waiting for them costs a noticeable part of it. Threads pay off in
two places: **big worlds**, and **many worlds at once**, which needs no coordination at all.

### Must stay true

- The same seed, settings and version always give the same world, **whatever the number of threads**.
- Going on from a save gives exactly what would have happened without stopping.
- Opening somebody else's save can't run code.
- Starting it stays as easy as now, with nothing else to install.
- Origins is the default way to start, and every trait has a cost.

### Not in 0.2.0

- **New biology**, apart from balance changes.
- **Running on a GPU.** Each creature has its own wiring and takes its own branches, which suits GPUs badly, and results would
  depend on the hardware.
- **Several computers sharing one world.**
- **Running in the browser** without a server. Rust leaves that open for later, so the engine must not touch files, clocks or
  the network.

## Go or Rust

Both would work, and both would be far ahead of today. Rust fits this better.

| | Rust | Go |
|---|---|---|
| Sharing memory between threads | The compiler rejects data races in safe code | Found only when a test happens to trigger one |
| Splitting a loop over cores | `rayon`: usually a small change to the loop | Goroutines, with chunks and waiting written by hand |
| Memory | Laid out as we choose, no garbage collector | Good control, but the collector runs beside the ticks |
| Using wide CPU instructions | The compiler does it for simple loops | Little, without assembly |
| Same results on Mac and PC | Arithmetic is the same. `sin`, `exp` and so on need the `libm` package | The compiler may merge a multiply and an add on some chips, which rounds differently, unless prevented each time |
| Running in a browser later | Well supported | Possible, but bigger and slower |
| Learning, and build times | **Worse** | **Better** |
| Web server | Needs packages | **Built in** |

Two rows decide it. This project promises that a seed can be shared, so results have to match exactly across thread counts and
machines. And most of the code will be written by AI, so it helps a lot to have a compiler that refuses unsafe sharing.

Go would win if this were mainly a server, or if quick builds and easy reading mattered more than speed.

**Also considered: Rust for the engine, Python for the rest.** It is less to port at first, but leaves two languages and a
boundary between them for good, and makes installing harder. The engine is 3,500 lines of Python and the rest is 2,250, so finishing the job is
worth it.

## How a tick works

Today creatures take turns. Each sees, moves, bites and breeds before the next one looks, so the older ones, first
in the list, also get to act first.

In 0.2.0 everyone decides at once from the same picture of the world, and then it all happens:

| Step | What happens | Runs |
|---|---|---|
| 1. World | Time, light, weather, tides, blooms | One thread, or by rows on big maps |
| 2. Sort | Put creatures and remains in order of grid square, then id | In parallel |
| 3. Light | Share out each square's light | In parallel, by square |
| 4. Decide | Sense, think, and write down what to do. **Changes nothing that others can see** | In parallel, by creature |
| 5. Live and move | Upkeep, breathing, healing, growing, drifting, swimming | In parallel, each only changes itself |
| 6. Settle | Bites, fights, feeding the young, broth, soil | In parallel, by who or what is affected |
| 7. Breed | Choose mates, make children, pay for them, name them | Children in parallel, the rest in order of id |
| 8. Die | Remains, fossils, samples | One thread |

Step 4 is where thinking worlds spend most of their time, and it needs no locks at all.

### Rules for when two things happen at once

These are the real changes to the simulation, so they need agreement before any code:

| When | Today | In 0.2.0 |
|---|---|---|
| Several bite one victim | First come, first served | If they would take more than there is, each gets a share in proportion to its bite |
| Several soak up the same broth | Each takes a share of what the last one left | The same total is taken, split in proportion to how well each soaks |
| Two animals bite each other | The first may kill the other before it bites back | Both bites count |
| Prey moves as it is bitten | Depends on whose turn came first | Touching is judged after everyone has moved |
| Hearing, and seeing what moves | Sometimes this tick's, sometimes the last one's | Always the last tick's |
| Two want the same mate | First come, first served | The lower id chooses first. Whoever loses out breeds alone |
| The world is nearly full | Older ones breed first | The same |

Shared amounts are always added up in order of id. Adding decimals in another order gives a slightly different
answer, and that would be enough to send two runs of one seed apart.

### Dice

One stream of random numbers forces everyone to take turns. Instead, each roll is worked out from **the seed, the tick, the
creature's id, what the roll is for, and how many such rolls it has made this tick**. Any thread can work out any roll, in any
order, and saves no longer need to hold the state of the dice.

Making the map keeps today's generator, so an old seed should give the same land as before. What evolves there will differ.

### How data is laid out

- What most steps need (place, energy, health, size, flags) is kept in one plain array per value, sorted by grid square, so that neighbors
  in the world are neighbors in memory.
- What rarely changes (DNA, parts, abilities, sight, wiring) is kept once per creature and worked out only at birth and at each step of growth.
- Creatures refer to each other by id, not by pointer.
- Numbers stay 64-bit at first, to compare with Python. Smaller ones may be faster, and can be tried once everything matches.

## The program

One program, `aornos-soup`, replaces the Python scripts:

| Command | Does | Replaces |
|---|---|---|
| `aornos-soup` | Opens the world in the browser | `viewer.py` |
| `aornos-soup run` | Runs one world without a display | `world.py` |
| `aornos-soup batch` | Runs many seeds, one per core, and writes a line of statistics for each every so often | Scripts written for each experiment |
| `aornos-soup report` | Describes a run in words | `chronicle.py` |

**Trying out balance changes.** `run` and `batch` take `--set name=value` for any number in the rules, with no need to rebuild. A save
remembers which it used. The 0.1.x experiments worked by patching Python as it ran, which a compiled program can't do, so this has to be there from
the start.

**The code** goes in this repo, in two parts: `engine`, which only knows the simulation, and `app`, with the server, files and
commands. Python is removed when 0.2.0 is released, and stays available under the last 0.1 tag.

**The page.** The world runs on its own thread, and sends its latest state up to 30 times a second over a WebSocket. A slow page skips
updates instead of holding the world back. Positions go as compact binary, about 12 bytes for each creature. The large world above now sends
over 230 kB of text each time. As now, the world pauses when no page is open.

`world.html` and `museum.html` keep their looks and only change how they get their data. The breeder and the zoo, whose pages are built in Python, are
ported as they are. Whether the page can draw 20,000 creatures smoothly isn't known, and is tested in milestone 4.

**Files.**

- 0.1 worlds of the current format can be opened and gone on with, but not exactly as Python would have.
- Museum runs and zoo creatures keep their format, so all of them still open.
- New saves are written in the background, so the world no longer stops for them.

**Installing.** Ready-made programs for Mac, Linux and Windows on the releases page. The same program can also be published for `uv`, which
keeps a one-line start: `uvx aornos-soup`.

## Knowing that it is right

1. **Function by function.** Python writes out thousands of examples: DNA in, body, abilities, nerves, children and names out. Rust
   has to give the same. The dice are scripted, so that chance plays no part.
2. **Tick by tick.** First Rust gets a plain version of today's tick, taking turns and using today's dice. Both start from the same saved
   world and run one tick, and every number has to agree to within one part in a billion. This is repeated from hundreds of saved moments. Long
   runs can't be compared like this, as the least difference grows until they part.
3. **World by world.** The parallel tick can't match number for number, as its rules differ. So it is compared with the plain Rust version over
   at least 30 seeds of 60,000 ticks each: when leaves, eyes, grazers and hunters take hold, how many live each way of life, and how many worlds die out.
   Any clear difference has to be explained by the table of rules above, or fixed.
4. **Always, in CI.** The same seed on 1, 2, 7 and 16 threads, and on Mac and Linux, has to give the same world. So does stopping, saving and going on.

The 244 tests in Python are ported along with what they test. The plain version of the tick is deleted once step 3 passes.

## Balance changes in the meantime

- **Until milestone 3 passes, Python is where the rules live.** Change them there as usual.
- **Numbers** carry over by themselves. A script writes all of the nearly 300 constants to one file, which Rust reads.
- **Logic** has to be ported by hand. The examples are written out afresh after each change, so a Rust test fails until it has been.
- **After that the rules are frozen in Python**, and changes are made only in Rust. Testing one should then take minutes, not an hour, so anything
  that isn't urgent is better left until then. AOR-84 and AOR-101 are likely to be.

## Milestones

Each can be merged by itself, and 0.1.x goes on working until the last.

1. **Prove it.** Sensing, thinking and moving only, on a real saved world, with the new layout and threads.
   *Go on if* the measurements make 600 ticks/s on one thread, and 5 times that on 10 cores with 20,000 creatures, believable. If not, rethink before porting the rest.
2. **Bodies and DNA.** Genes, bodies, metabolism, nerves, mating and names. *Done when* every example matches.
3. **The plain tick.** Terrain, the world, and opening 0.1 saves. *Done when* it matches tick by tick. The rules then move to Rust.
4. **The parallel tick, and `batch`.** *Done when* worlds compare well, thread counts don't matter, and the speed targets are met. Includes testing how many creatures
   the page can draw.
5. **The app.** Server, pages, museum, breeder, zoo, saves and reports. *Done when* everything in the README works.
6. **Release.** Programs to download, README with new timings, Python removed.

## Risks

| Risk | What we do about it |
|---|---|
| Acting all at once changes who thrives, such as hunters, which were only just made to work | The comparison in step 3 above, with time set aside to rebalance in milestone 4 |
| Threads gain little in medium worlds | Expected. Use fewer threads for small worlds, and judge them by big ones |
| `sin`, `exp` and others differ slightly between Python and Rust, and now and then flip a decision | Allow for tiny differences, and look into each decision that flips |
| Python and Rust drift apart during the port | Fresh examples after each change, and a short time between milestones 2 and 3 |
| Many creatures crowd into a few grid squares, so some threads do most of the work | Hand out work in small pieces, and measure with a crowded world too |

## To decide

1. **Rust, and all of it?** Recommended: yes to both.
2. **Are the rules for acting at once right?** The one that matters most is that both bites count when two animals bite each other.
3. **What is speed for?** This assumes all three uses matter: watching at 30×, bigger worlds and faster experiments. If one matters most, it should set
   the order of work. Experiments alone could stop after `batch` in milestone 4.
4. **How big should worlds get?** The longest side is now 3,000, which allows about 22,500 creatures. Recommended: keep that for 0.2.0, and raise it once the page
   is known to cope.
5. **Is it fine that an old seed gives the same land but another history?** There is no way round it with a parallel tick.
