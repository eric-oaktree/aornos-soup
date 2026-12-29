# 0.2.0: deep into one world, fast

**Status:** the main decisions are made (see the end). Milestone 1 is done, and its [speed test](../spike/README.md) says to go on. So are milestones 2 and 3, in [engine](../engine/README.md), now with the
rules of 0.1.4. Of milestone 4, the parallel tick is there, and `run` and `batch` are still to come.

## Summary

**The goal is to get deep into the evolution of one world quickly.** The most interesting things happen after hundreds of thousands of ticks, and
getting there now takes hours.

- **Port the simulation to Rust**, not Go. The whole app becomes one program, and the web pages stay nearly as they are.
- **Change how a tick works**, so that one world can use many cores. This matters as much as the language: today each
  creature acts on what the one before it just did, and no language can run that in parallel.
- **Port first, then make it parallel.** A plain copy of today's rules is checked against Python number by number. Only
  then does the tick change, so a bug in the port can't be mistaken for a change in how life evolves.
- **The rules have moved to Rust for good,** now that the copy matches. The microbiome, once planned for 0.1.5, will be written in Rust after the parallel tick.
- **Bites come only from the mouth.** A creature that faces away can't bite back.
- **Nothing from 0.1 has to open in 0.2.0**, be it worlds, museum runs or zoo creatures.

## Where the time goes now

Measured on 27 December 2026 with the rules now on `main`, on a Linux desktop (i5-12600KF, 10 cores, 16 threads). `uv run` already uses
PyPy, which compiles as it runs, so a port will gain less than usual figures for "Python to Rust" suggest.

| Medium world, 1400×1000 | Alive | Can think | Ticks/s | Median tick | Slowest 1% |
|---|---|---|---|---|---|
| Tick 57,765 | 1,962 | 233 | 58 | 16.7 ms | over 32 ms |
| Tick 279,513 | 1,052 | 190 | 125 | 7.3 ms | over 18 ms |

An older test, before the last few rule changes, had a large world (2000×1400) with 4,640 creatures at 41 ticks/s.

- **The page can't keep its promise.** At 30× it asks for about 900 ticks/s. The first world above gives it 58.
- **Deep time is out of reach.** 300,000 ticks take almost an hour and a half at the first world's speed. New worlds can be slower: in three of ten
  run side by side, with statistics being gathered, speed samples between ticks 18,000 and 60,000 ranged from 8 to 67 ticks/s, with a median of 15. At that
  pace it takes over 5 hours, though old worlds may speed up again, as the second one above did.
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

These are targets, not predictions. Milestone 1 ran the largest part of the rules in Rust: 1,100 to 2,800 ticks/s on one thread, and up to 3,800 to 7,000 on several. With an
estimate for the parts it left out, the first three look within reach.

| | Now | Target |
|---|---|---|
| **A new medium world to tick 300,000, all cores** | about 1.5 to 5.5 hours | **under 10 minutes** |
| The first world above, one thread | 58 ticks/s | 600 ticks/s |
| The same world, all cores | 58 ticks/s | 900 ticks/s, so 30× is real |
| Ten worlds of 60,000 ticks, side by side | 47–60 min | under 6 min |
| Page while the world runs flat out | waits for the ticks | never holds the world back |
| Largest world | 3000×3000, up to 22,500 creatures | the same |

**Where it stands.** With the parallel tick, on a MacBook with an M5, a new medium world got to tick 300,000 in 141 seconds. Another at tick 20,000 did 1,564 ticks/s on one thread
and 2,914 on eight. The saved world in the table hasn't been timed with it yet.

**What to expect from threads.** For one medium world, most of the gain will come from the language and from how data is laid out. A tick
should take 1 to 2 ms on one thread, and each time threads are handed work and waited for costs some of that. So the tick has as
few such waits as possible, and speed is judged on medium worlds first. Big worlds gain more from threads, and many worlds at once
gain most, as they need no coordination.

### Must stay true

- The same seed, settings and version always give the same world, **whatever the number of threads**.
- Going on from a save gives exactly what would have happened without stopping.
- Opening somebody else's save can't run code.
- Starting it stays as easy as now, with nothing else to install.
- Origins is the default way to start, and every trait has a cost.

### Not in 0.2.0

- **New biology**, apart from balance changes and biting only with the mouth.
- **Opening anything made by 0.1.** It stays readable in the last 0.1 version. 0.2.0 keeps its files in a new folder, and never touches the old ones.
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
| 4. Decide | Sense and think, from a snapshot of how everyone was when the tick began | In parallel, by creature |
| 5. Live and move | Upkeep, breathing, healing, growing, drifting, swimming. Each only changes itself | In the same pass as step 4 |
| 6. Settle | Bites, fights, feeding the young, broth, soil | In parallel, by who or what is affected |
| 7. Breed | Choose mates, make children, pay for them, name them | Children in parallel, the rest in order of id |
| 8. Die | Remains, fossils, samples | One thread |

Steps 4 and 5 are where most of the time goes. As nobody can see what another is changing, they need no locks, and threads are waited for only once.

**Threads must not make things worse.** In the speed test, four threads on a computer busy with other programs were several times slower than one, as each tick waits for
whichever thread the system has paused. So the engine keeps timing itself, and uses fewer threads whenever that is faster. This can't change the results.

**Sorting comes next.** It ran on one thread in the speed test, which limited medium worlds and held big ones to a gain of two. It has to be made parallel, or updated
only for what has moved.

### Rules for when two things happen at once

These are the real changes to the simulation:

| When | Today | In 0.2.0 |
|---|---|---|
| Several bite one victim | First come, first served | If they would take more than there is, each gets a share in proportion to its bite |
| Several pick the same fruit | First come, first served | Split in proportion to their bites. Whoever takes the most carries the seeds, or the lower id if they take the same |
| Stings and bites on one victim | Each in turn, and the last one sets how far it is slowed | They share what there is as bites do. The strongest hold sets how far it is slowed, and whoever does the most harm gets the credit |
| Mouths and threads on the same remains | First come, first served | Flesh and wood are shared out separately, each in proportion, as only threads take wood |
| Mouths shift onto their food | Toward where it is by then | Toward where it was when the tick began. Then touching is judged |
| Two parents feed one child | The second fills what room is left | They share that room in proportion |
| Several soak up the same broth | Each takes a share of what the last one left | The same total is taken, split in proportion to how well each soaks |
| Two animals bite each other | The first may kill the other before it bites back | Both bites count, if each has its mouth on the other |
| Prey moves as it is bitten | Depends on whose turn came first | Touching is judged after everyone has moved |
| Hearing, and seeing what moves | Sometimes this tick's, sometimes the last one's | Always the last tick's |
| Two want the same mate | First come, first served | The lower id chooses first. Whoever loses out breeds alone |
| Two seeds land in the same spot | Both sprout, as neither sees the other yet | The lower id gets it |
| The world is nearly full | Older ones breed first | The same |
| A parent has bitten its own young | It may ram itself to defend them | It doesn't count as an attacker |

Worn ground, vents, swarms, pools and the weather need no such rules, as they change before anyone acts.

Shared amounts are always added up in order of id. Adding decimals in another order gives a slightly different
answer, and that would be enough to send two runs of one seed apart.

### Only the mouth bites

Today a bite works whenever two bodies touch, whichever way the biter faces. In 0.2.0 what it bites has to be **within reach of a mouth and in front of
its jaws**. DNA already says where each mouth sits and which way it points, so nothing new has to evolve.

- It goes for every meal: live prey, plants and remains, for mouths worked by nerves and by reflex alike.
- An animal attacked from behind has to turn before it can bite back. Spikes and ramming still work all round, so spikes become a real defense for whatever
  can't turn in time.
- A creature with several mouths can use any that has something in front of it. A mouth on the side or the tail bites there, and only there.
- How far to each side jaws reach is one number in the rules, to be tuned.

**What to watch.** No sense tells a creature which side it is touched on, so blind ones will miss food they bump into. That could delay the first mouths, which
every eater comes from. If it does, first try a wider reach for the smallest bodies, then a reflex that turns the head toward a touch.

This comes **after** the parallel tick has been compared with today's rules, as otherwise nobody could tell which of the two changed a world.

### Dice

One stream of random numbers forces everyone to take turns. Instead, each roll is worked out from **the seed, the tick, the
creature's id, what the roll is for, and how many such rolls it has made this tick**. Any thread can work out any roll, in any
order, and saves no longer need to hold the state of the dice.

Maps are made with the new dice too, so an old seed gives another world. That waits until the two ticks have been compared, for which it helps that
both start from the same maps.

### How data is laid out

- What most steps need (place, energy, health, size, flags) is kept in one plain array per value, sorted by grid square, so that neighbors
  in the world are neighbors in memory.
- What a creature sees is kept as one short record per eye: where it points, how wide it sees, and how far for each color. Today's table for each creature takes 34 kB.
- Senses that none of a creature's nerves listen to aren't worked out. With the records above and a quick test of distance before the costly one of direction, this made
  the speed test up to 39% faster without changing what anyone does.
- What rarely changes (DNA, parts, abilities, sight, wiring) is kept once per creature and worked out only at birth and at each step of growth.
- Creatures refer to each other by id, not by pointer.
- Numbers stay 64-bit at first, to compare with Python. Smaller ones may be faster, and can be tried once everything matches.

## The program

One program, `aornos-soup`, replaces the Python scripts:

| Command | Does | Replaces |
|---|---|---|
| `aornos-soup` | Opens the world in the browser | `viewer.py` |
| `aornos-soup run` | Runs one world without a display, to a tick or `--until` something first happens, such as hunters | `world.py` |
| `aornos-soup batch` | Runs many seeds, one per core, and writes a line of statistics for each every so often | Scripts written for each experiment |
| `aornos-soup report` | Describes a run in words. *Done.* | `chronicle.py` |

**Trying out balance changes.** `run` and `batch` take `--set name=value` for any number in the rules, with no need to rebuild. A save
remembers which it used. The 0.1.x experiments worked by patching Python as it ran, which a compiled program can't do, so this has to be there from
the start.

**Going deep.** Speed alone isn't enough to follow a world for hundreds of thousands of ticks, so:

- **Watching and skipping are apart.** A world that does 2,000 ticks/s is no good to look at. So *Speed* (1×, 2×, 10× and 30×) is for watching, at a steady
  30 ticks/s for each 1× however fast the engine is. *Fast-forward* skips ahead by a number of ticks, to a certain tick, or until you stop it. It uses every
  core, shows how far it is and how long it will take, and draws creatures as dots, about once a second. Then the world plays on from there at the speed that was chosen. A
  fast-forward goes on with the page hidden or closed, but one without an end stops when no page has been open for five minutes. *Done.*
- **Charts** show either the last 6,000 ticks or the whole run, as after a long skip the first says little about how things came to be. *Done.*
- **Keep going with the page closed** is a switch, off at first. Now the world always pauses.
- **Checkpoints.** The world is kept every 25,000 ticks, so that you can go back to any of them and look around, or take another path from there.
  They are 5 to 6 MB each. At most 40 are kept of one world: past that, every other one goes, so older ones get farther apart. *Done.* For now going back always leads along the same
  path. Once creatures can be released into a world, doing that after going back has to start a run of its own.
- **A longer memory.** The museum keeps 2,000 fossils, and after that each new one wears away an old one at random. One world had 1,573 by tick 276,513. It should keep at
  least 10,000, and thin them so that every age stays represented. *Done.* When there are more than 10,000, one goes from the most crowded hundredth of history, and the first and last of a
  species stay as long as there are others. As one page can't show that many, it starts with about 30 main branches, each of which can be opened. Pictures and measurements are worked out from DNA when a page asks for them, so 1,000 fossils add only about 7% to a save.

**The code** goes in this repo, in two parts: `engine`, which only knows the simulation, and `app`, with the server, files and
commands. Python is removed when 0.2.0 is released, and stays available under the last 0.1 tag.

**The page.** The world runs on its own thread, and sends its latest state up to 30 times a second over a WebSocket. A slow page skips
updates instead of holding the world back. Positions go as compact binary, about 12 bytes for each creature. The large world above now sends
over 230 kB of text each time.

`world.html` and `museum.html` keep their looks and only change how they get their data. The breeder and the zoo, whose pages are built in Python, are
ported as they are.

**Files.** Worlds, museum runs and zoo creatures get new formats, free of what older versions needed. They are still plain data, so opening one can't run
anything. Saves are written in the background, so the world no longer stops for them.

**Installing.** Ready-made programs for Mac, Linux and Windows on the releases page. The same program can also be published for `uv`, which
keeps a one-line start: `uvx aornos-soup`.

## Knowing that it is right

1. **Function by function.** Python writes out thousands of examples: DNA in, body, abilities, nerves, children and names out. Rust
   has to give the same. The dice are scripted, so that chance plays no part.
2. **Tick by tick.** First Rust gets a plain version of today's tick, taking turns and using today's dice. Both start from the same saved
   world, and every number has to agree. *Done, and more strictly than planned:* with the same sines and powers, Rust gets every bit the same, so
   long runs can be compared too. Twelve worlds, four of them saved ones, agreed over 40,200 ticks and 2.8 billion numbers.
3. **World by world.** The parallel tick can't match number for number, as its rules differ. So it is compared with the plain Rust version over
   at least 30 seeds of 60,000 ticks each: when leaves, eyes, grazers and hunters take hold, how many live each way of life, and how many worlds die out.
   Any clear difference has to be explained by the table of rules above, or fixed. *First done on one thread:* over 30 seeds, none of about 30
   measures differed clearly. Soakers were 13% fewer when all act at once, but 30 more seeds showed that to be luck: over all 60 they average 395 in turns and 393 together. A few seeds go on to 300,000 ticks, to see that life stays as varied.
4. **Always, in CI.** The same seed on 1, 2, 7 and 16 threads, and on Mac and Linux, has to give the same world. So does stopping, saving and going on.

The 244 tests in Python are ported along with what they test. The plain version of the tick is deleted once step 3 passes.

## Balance changes in the meantime

- **The rules are frozen in Python** since milestone 3 passed with those of 0.1.4, and changes are made only in Rust. Only bugs that spoil a world are still fixed in Python, and
  then ported: numbers by `export.py`, logic by hand.
- **The microbiome** (AOR-116) comes after the parallel tick, in Rust.
- Testing one should then take minutes, not an hour, so anything
  that isn't urgent is better left until then. AOR-84 and AOR-101 are likely to be.

## Milestones

Each can be merged by itself, and 0.1.x goes on working until the last.

1. **Prove it.** *Done.* Sensing, thinking and moving only, on a real saved world, with the new layout and threads.
   *Go on if* the measurements make 600 ticks/s on one thread and 900 on all cores believable for a medium world. If not, rethink before porting the rest.
2. **Bodies and DNA.** *Done.* Genes, bodies, metabolism, nerves, mating and names. *Done when* every example matches.
3. **The plain tick.** *Done.* Terrain, the world, and reading 0.1 worlds for tests. *Done when* it matches tick by tick. The rules then move to Rust.
4. **The parallel tick, `run` and `batch`.** *Done when* worlds compare well, thread counts don't matter, and the speed targets are met.
5. **Only the mouth bites**, and rebalancing. 0.1.4 already asks for a mouth to be on the food, so what is left is that it has to be in front of its jaws. *Done when* first mouths, grazers and hunters take hold about as often as before, or better.
6. **The app.** Server, pages, museum, breeder, zoo, saves, checkpoints and reports. *Done when* everything in the README works, and a world can be followed to tick 300,000.
7. **Release.** Programs to download, README with new timings, Python removed.

Milestones 5 and 6 don't depend on each other.

## Risks

| Risk | What we do about it |
|---|---|
| Acting all at once changes who thrives, such as hunters, which were only just made to work | The comparison in step 3 above, with time set aside to rebalance in milestone 5 |
| Biting only with the mouth starves the first eaters | Compare before and after over the same seeds, then the two remedies described above |
| Threads gain little in medium worlds, which matter most | They gained 2 to 3.7 times in the speed test, and one thread may be enough by itself |
| A busy computer makes several threads slower than one | The engine times itself and uses fewer |
| `sin`, `exp` and others differ slightly between Python and Rust, and now and then flip a decision | Allow for tiny differences, and look into each decision that flips |
| Python and Rust drift apart during the port | Fresh examples after each change, and a short time between milestones 2 and 3 |
| Many creatures crowd into a few grid squares, so some threads do most of the work | Hand out work in small pieces, and measure with a crowded world too |

## Decided on 27 December 2026

1. **Rust, for all of it**, server and pages included.
2. **Creatures act at once**, and both bites count when two bite each other. **Bites come only from the mouth.**
3. **Speed is for getting deep into one world.** Bigger worlds and batches come second.
4. **0.1 and 0.2.0 needn't be compatible.**
5. **3000×3000 stays the largest world.**
