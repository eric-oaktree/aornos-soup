<img src="static/logo.svg" width="120" alt="An owl-eyed soup pot with the first cell swimming out of it">

# Aornos Soup

An artificial life simulation you watch in your browser. It starts with a few specks drifting in the sea, living on
free soup. Leave it running and their descendants may grow leaves, mouths, eyes and nerves, hunt each other,
and crawl ashore.

This was built by AI with guidance from a HI.

![The world: islands in a shallow sea, scattered with creatures, beside charts of how many live each way of life](docs/world.png)

Nobody designs the creatures, and nothing scores them. Each one grows its body and its nervous system from DNA, and
its DNA is copied, with mistakes, only if it gathers enough energy to breed before it starves, is eaten or grows old.
Every world is different, and some never get far.

## Quick start

Download the program for your computer from the [latest release](https://github.com/eric-oaktree/aornos-soup/releases/latest) and unpack it. It is one file, with
nothing to install.

| Computer | Download |
|---|---|
| Mac with an M chip | `aornos-soup-mac-apple-silicon.tar.gz` |
| Mac with an Intel chip | `aornos-soup-mac-intel.tar.gz` |
| Windows | `aornos-soup-windows-x64.zip` |
| Linux | `aornos-soup-linux-x64.tar.gz`, or `aornos-soup-linux-arm64.tar.gz` for ARM |

Then run it in a terminal, from the folder you unpacked:

    ./aornos-soup

The programs aren't signed, so a Mac refuses to open one that a browser downloaded until you run `xattr -d com.apple.quarantine aornos-soup` in that folder. Windows may
warn you too: choose **More info**, then **Run anyway**.

**Or build it yourself.** You need [Rust](https://rustup.rs):

    git clone https://github.com/eric-oaktree/aornos-soup.git
    cd aornos-soup/app
    cargo run --release

With this, write `cargo run --release --` wherever it says `./aornos-soup` below.

Either way, http://127.0.0.1:8017/world opens in your browser. The beginning is slow, so press **Fast-forward…** and skip the first 20,000 ticks or so.
The world waits while no page is open on it, unless it is skipping ahead.

Stop it with **Ctrl+C** in the terminal. That saves the world, and you can go on with it later:

    ./aornos-soup --load latest

If port 8017 is taken, the next free one is used. The terminal says which.

### Watching and skipping ahead

**Speed** is 1×, 2×, 10× or 30×, for watching. **Fast-forward…** (S) runs as fast as your computer can, by a number of ticks, to a certain tick or until you stop it, and
then plays on at the speed you chose. Life gets more interesting after tens or hundreds of thousands of ticks, and these are the times for a new medium world:

| Computer | To tick 300,000 |
|---|---|
| MacBook with an M5 | 2 min 21 s |
| Linux desktop (i5-12600KF), at the lowest priority | 4 min 39 s |

### Saving, loading and sharing worlds

- **New world…** opens a pop-up where you can pick a seed and change the land, the light and how fast life mutates.
  The map can be small (half of medium), medium, large (twice medium) or any size you type in. Bigger worlds hold more
  life and run slower.
  The same seed and settings always give the same world, on any computer, so you can share one by sharing those. Releasing your own
  creatures into it changes what follows.
  A world can also start with nothing alive, for you to fill from the zoo and the breeder.
- **Save** keeps the world as it is at that moment. Going on from there never overwrites it.
- **Load…** lists your saves. Every world is saved once a minute and when you leave it, and has a checkpoint every 25,000 ticks to go back to. You can also delete
  worlds and checkpoints there.

A save only opens in a version of the simulation that can go on with it exactly, so a big update may turn old ones away. Nothing kept in 0.1 opens in 0.2.

## Finding your way around

**The world** is the live map. Its edges wrap around, unless you start it with walls.

- Scroll to zoom, and drag to move. **Space** pauses.
- **Panel** picks what is beside the map: the counts, the world's health in short, or nothing, so that the map has the window to itself. Creatures you click still show. **H** switches between them.
- Click a creature to see its body, what it eats, its abilities and its nervous system, where whatever it lacks the parts for
  is faded. **F** follows it.
- **What changed?** compares it with the species it came from, or with any other living species.
- Under each chart, open the species list and click a name to visit one.
- **Map** switches the view to soil moisture, fertility, rainfall or broth, the dissolved food that rises from vents on
  the sea floor.
- Small creatures may be young. Click one to see how far it has grown.
- At 1× speed you can watch night fall. Faster than that it would flicker, so only the season is shown, beside the clock.
- Faint streaks in the water show the currents, which never change. The *Currents* map shows them best: a main current winds
  right round the world, with eddies beside it and still water in between.
- Purple patches are poison blooms. They drift about for a while, and hurt any animal inside. Yellow pools are worse, but never move.
- Brown circles are remains. They feed scavengers, then rot into the soil and the broth.

![A close-up of a grazer among its neighbors, with a panel of facts about it](docs/creature.png)

**World health** checks the running world for five signs: animals take hold, hunters last, nothing takes over, new parts find a use, and senses spread. Each shows its goal. Give a world about 20,000 ticks before you judge it, and don't expect every world to have all five.

**The museum** is the family tree, worked out from fossils. Only a few of the dead become fossils, so it has gaps, as a
real fossil record does. Choose **Species as bars** for the clearest picture, and click anything to see what
changed. It starts with the main branches: open one to see what is in it. You can also open past runs here, and save a report in words.

![The museum: species as bars through layers of rock, with tags such as "First hunters"](docs/museum.png)

**The breeder** lets you do the choosing. Click an offspring to make it the next parent, then release your creation
into the world.

**The zoo** keeps creatures for as long as you like. Click one in the world and choose **Add to zoo**, or do so in the breeder. In the
zoo you can look at each closely, name it, open it in the breeder, or release copies into the world that is running, even if that isn't the one
it came from. A few ready-made creatures are always there, such as the first cell and a water plant.

To build a world by hand, choose **New world…** and start from **Nothing**, then release what you want in it. Start with
something that lives on light or broth, as the rest need something to eat.

**Theme**, at the top right of every page, switches between light, dark and your system's setting, which is the default.

## What to look for

Time is counted in ticks, and the first creatures live about 1,500. The ranges below show when each thing took hold,
meaning ten or more alive at once, in five runs made while 0.1 was being developed. The rules have changed since, so they are only
a rough guide.

| Watch for | Took hold at tick | How to spot it |
|---|---|---|
| The first mouths | 2,700–6,800 | Red jaws at the front of a speck, then the first hunters and scavengers |
| The first leaf | 4,100–39,200 | A note under the charts, then a boom in plants |
| Eyes | 3,900–41,200 | Click a creature and look for eyes among its parts |
| Grazers | 11,700–44,200 | Their chart leaves zero, once there are plants to eat |
| Hunters in numbers | 10,100–48,800 | Their chart jumps about and often crashes |
| Roots, and plants ashore | 11,300–46,600 | Names ending in *-phyton* |
| Walking | 15,800 and 33,600, in two of the five | *Speed* in a creature's facts |

Some things to ask while you watch:

- **Who depends on whom?** Compare the charts. When plants boom, do grazers follow, and then hunters?
- **What does the tide do?** The sea rises and falls every 500 ticks, and the *Living in water* chart rises and falls with it.
  Creatures at the shore have to cope with both.
- **Is anyone bluffing?** Some creatures taste of poison without having any. That only works while eaters avoid bitter food.
- **What is it thinking?** The wiring diagram shows which senses drive which actions. Every creature starts with one
  neuron, for whether things are getting better or worse. Any more had to evolve.
- **What got lost?** Evolution also removes things. Lines often drop their gills or tail when those don't pay.

If there are still no plants after about 10,000 ticks, you can wait, or press **New world…** for another try.

### Reading the names

Names are mock Latin that describes the body. *Microtherium flagellostomatus* is a tiny (*Micro-*) animal with a mouth
(*-therium*), and has a flagellum as well (*flagello-stom-*). The end of the first word is what it could live by:

| Ending | Body |
|---|---|
| *-bacter* | No leaves or mouth. Most live on broth |
| *-phycus*, *-phyton* | Leaves without roots, leaves with roots |
| *-monas* | Leaves and a mouth |
| *-ichthys* | A mouth and fins, but no limbs |
| *-therium* | Any other animal with a mouth |

What it really eats is not in its name, as the same animals change diet with what there is. Click one to see.

A species here is a group with the same kinds of parts whose members can interbreed. When some have less than a 10% chance of
young with the first of their kind, they become a species of their own, with a color as a third word: *Microphyton ethmatus
viridis*. Neighboring species can often still interbreed, as losing a fin gives another name at once. Colors and markings vary
within a species, and each color has a variety name, such as *viridis* for green.

## How it works

- **DNA** is a list of numbers. Each gene adds a body part, a nerve or a wire, or sets the metabolism. Any list makes
  a valid creature, so mutation can try anything. Mutation rates evolve too, and the children of parents that have lately
  been starving, parched, stifled or wounded mutate up to three times as much. After a hard enough time, the
  next child is also sure to have at least one change to its nerves.
- **The map of parts.** Each body part's gene has a place on a square with a region for every kind of part, and small mutations move it about.
  The trunk is near the middle, with ways out on every side, and the edges join up, so whatever goes off one side comes back on the other.
  A part is full size around the middle of its region and next to nothing at the border. So a gill can't become a whisker at a stroke: it
  has to dwindle first, and whatever it turns into starts tiny and cheap. A mouth borders eyes, antennae, whiskers, tentacles, flagella, spikes,
  claws and roots. Genes for nerves and metabolism are walled off, and never turn into parts or each other.
- **Bodies** decide abilities. Fins swim, limbs walk, gills breathe water,
  a flagellum pushes a speck along but a bunch of them gets tangled, and a mouth's shape decides what it digests.
- **Growing up.** Young are born small, weak and cheap. They have to earn the energy to grow, in steps, and can't breed
  until they are full-grown.
- **One parent or two.** There are no sexes. A creature ready to breed first tries with whoever nearby is most like it,
  and the child gets a mix of both parents' genes. The less their genes have in common, the less often it works. If
  it doesn't, or nobody is near, it copies itself instead. That costs a quarter more than two parents pay between them.
- **Drifting or swimming.** A steady current carries everything in the water, broth as well, and whatever drifts stays among the same neighbors.
  Only what can move by itself gets to meet others, or can hold on to its food. A first flagellum just beats the current.
  Leaves send seeds far off, but everything else has its young at its side. The vents that life starts at are in calm water.
- **Living on broth** takes a filter, which the first cells have, and a small body, as what it catches only soaks so far in. A
  small mutation turns part of a filter into jaws. The more jaws a body has, the less broth its filter catches, so a first tiny mouth
  costs some broth and full-grown ones nearly all of it.
  Even the least mouth has a fair bite, and each bit more adds less. The smallest cells also breed cheaply and fast, so there is nearly always something at the
  bottom of the food chain.
- **Food has to be touched.** Mouths, tentacles and threads only work on what they reach. A creature that stops at food shifts over it until a
  mouth is there, so a mouth in front starts eating sooner than one underneath or behind.
- **Each food needs its own tools.** Leaves are easy to find but hard to use: only broad, grinding jaws get much out of them. Flesh and
  fruit give more and need little preparing, but have to be caught or found. No jaws can use wood.
- **A kill is a feast for any mouth.** Even broad jaws get nearly half of what is in flesh, so grazers take it when they get the chance. The
  narrower its jaws, the better an animal hunts, but the less it gets from leaves and broth.
- **Stems and flesh.** The leafier a body, the more of it is stem. Stem is cheap to keep, but stiff and slow, and poor food for hunters.
- **Leaves or a mouth.** A plant with a mouth loses light to neighbors without one, and only holds prey much smaller than
  itself. Rooted ones eat like a sundew, mostly for fertilizer, so it pays best on poor soil.
- **Taking the land.** Seeds only sprout on the surface they came from, land or water, except on the shore, which counts as
  both. Plants without roots die when they dry out, so the way inland is through the tides.
- **Senses start small.** The least eye is a mere spot that costs next to nothing and sees about 25 units. A big one sees six
  times as far, for a price. Nothing looks at a plant that has been eaten to a stump.
- **Grazers eat the leaves first.** A stripped plant has only its buds to catch light with, but needs little to live on while its leaves grow back.
  Its stem is poor food and its wood is none, so grazers move on. Specks are so soft that they are eaten whole.
  Bitten leaves have ragged edges, and a chewed stem has pale bite marks.
- **Hunting takes narrow jaws.** They bite deep into flesh, hold prey back, and leave wounds that bleed until they clot, so a hunter can
  strike once and follow. Broad jaws hardly hurt anything alive but the smallest specks, even with spikes. A poison gland behind narrow
  jaws makes venom. Hunters also lunge at prey they touch, and stay to finish what they have killed. One kill lasts: a full hunter
  leaves live prey alone, and its close family can share the carcass.
- **Tentacles wait for a meal.** They sting and hold small animals that touch them in the water, and feed their owner without a mouth, eyes or
  nerves. They slow it down, get in the way of a filter, and are no use on land.
- **Holdfasts keep a place in the current,** which brings a filter more broth, but whatever has one can hardly move.
- **Threads live on the dead,** as a fungus does, and send out spores. Scavengers pick the flesh from what has died and leave the wood, which rots
  very slowly and shades what grows there. Only threads can feed on it.
- **Fruit is payment.** A plant puts energy into it, animals pick it without harming the plant, and its seeds come up wherever they have carried them. An animal that
  gets most of its energy this way counts as a fruit eater.
- **The old slow down.** Animals lose up to half their speed and healing over the last 40% of their lives, hunters too.
- **Poison pools** stay where they are, on land and in water, and kill an animal that stays near the middle. Plants grow in them unharmed.
  They look and smell to animals as blooms do, so senses that spot one spot both.
- **Good ground comes in patches,** with poor ground between, so food is plentiful in some places and scarce in others.
- **Vents creep about the sea floor** once life has had 5,000 ticks to get going, so nothing can live in one spot for good.
- **Ground wears out for whatever stays on it.** Where one kind is packed together for thousands of ticks, staying alive there costs that
  kind more and more, until it moves on, thins out or turns into something else. The first word of its name is its kind. Others don't mind, so they can take its place.
- **Filters work best on the move.** One that hangs still in still water catches little. Swimming brings it more, at a cost, and so does a
  holdfast in a strong current.
- **Life starts with a simple animal brain.** It searches when hungry, rests when full, bolts from what hurts it, and turns to food as soon as it
  has anything to see or smell with. It is all in genes that cost upkeep, so a line with no use for it, like a plant's, can lose it.
- **Threads rot things slowly,** far more slowly than jaws eat, but they are all that can live on wood. They also overgrow leaves, so a body with
  plenty of both catches little light.
- **Mouths do best in front.** Creatures get straight ahead to their food much faster than sideways, and new mouths mostly start at the front.
- **Animals pay attention.** Once one turns to something it sees, it keeps after it for a little while, even through a gap between its eyes,
  unless something else is much nearer. What it touches and can't eat, such as dead wood, it then ignores for a while. Small bodies turn on the spot, and big ones take time to come about.
  Whatever has roots in the ground doesn't turn at all.
- **Krill** is what broth gathers into away from the vents: swarms that swim about the sea. The *Broth* map shows them.
- **Big plants overshadow small ones.** The more leaf a plant has, the more light each of its leaves gets, so a crowd of seedlings thins out.
- **Poison blooms** drift over land and sea, so there is no place that is always safe. Eyes see them coming, noses find them
  foul, and an antidote gland makes them harmless. Plants don't mind them.
- **Most parts have a second use,** much weaker than that of the part made for it. Claws scratch, wood and spikes guard, roots and fruit store water,
  threads and holdfasts draw a little water and goodness from the ground, and antennae, ears and
  tentacles feel the current a little.
- **Everything has a cost.** Each part and trait takes energy to grow or keep, so nothing is simply better.
- **The world pushes back.** Plants shade each other and use up the soil, the dead feed it, and storms and tides move
  the water around. Days last 200 ticks and years 3,000. Leaves earn nothing at midnight and less in winter, and eyes
  see only a third as far in the dark.

There is one nudge. While nothing lives on light, each birth has a small chance of bringing the first leaf. Mutation can find
it unaided, but may take 40,000 ticks. Once anything has leaves, the help stops. Every eye, ear, antenna and
whisker of a creature that can move also has at least one weak wire to how it moves, and gets a new one if the last is lost.
Whether it goes toward what it feels or away is left to chance, and whether that is any use is up to evolution.

### Hiding, bluffing and listening in

Each sense has ways to beat it, and each of those has a price.

| Sense | Adaptation | Gains | Costs |
|---|---|---|---|
| Sight | Spots, speckles, dark tail end | Seen from less far, most of all when still | 4% more upkeep |
| | Stripes, bands | Hard to aim at among other striped creatures on the move | 4% more upkeep, and seen from further off |
| Smell | Mask gland | Fainter scent | Family lose track of it too |
| | Lure gland | Smells of leaves, which draws grazers | A stronger smell |
| | Antennae on both sides | Tell which way a smell comes from | Twice the upkeep of one |
| | Stink gland | Drives off noses that are close | Smelled from further off |
| Taste | Poison gland | Hurts whatever bites it, tastes bitter, and is venom behind narrow jaws | The dearest gland |
| | Bitters gland | Tastes of poison without having any | Useless against eaters that don't mind bitterness |
| | Fussy mouth | Lets go of bitter food | Wastes meals on bluffs |
| | Antidote gland | Can eat poison, and stand poison blooms | Digests everything less well |
| Current | Whiskers | Feel how fast the water flows and where from, so their owner can hold its place where food drifts by | Upkeep, for nothing on land or in still water |
| Hearing | Ears | Hear what moves, all round | Dear, and deaf to what keeps still |
| | Moving slowly | Hard to hear | Slow |
| | Calling | Warns family that have ears | Heard by everyone else |
| | Clicking | Echoes find animals that hide or keep still | Heard by everyone else |

Wounded animals also smell stronger, and grazed plants fainter. A gland's color says what it makes: pink lure, gray mask, white antidote,
green poison, orange bitters, brown stink. Calling and clicking cost energy, and take a wire in the nervous system.

### Metabolism

One gene sets how a body runs. The first specks have it at its ordinary values, and every part of it evolves.

| Trait | More of it gains | And costs |
|---|---|---|
| Metabolic pace | Feeds, moves and heals faster | Upkeep rises faster still, needs more water and air, ages sooner |
| Muscle power | Faster, and hits harder when defending | Every step costs more |
| Energy store | Outlasts lean times | Upkeep, and fat makes it heavy, slow and a richer meal |
| Breeding reserve | Less risk of starving after a birth | Breeds later |
| Child energy | Newborns start better fed | Fewer of them |
| Birth size | Young are safer, and grown up sooner | Fewer of them |
| Dormancy | Shuts down when starving, parched or stifled, and hardly ages meanwhile | Upkeep to stay ready; can't flee, breed or feed much |

## More commands

    ./aornos-soup report > world.md                  # describe the last world in words, for a person or an LLM to read
    ./aornos-soup run --to 300000                    # run a world without a display, and keep it
    ./aornos-soup run --until hunter                 # or until something first happens
    ./aornos-soup batch --seeds 1-10 --to 60000 --out usual    # run many side by side, and compare them
    ./aornos-soup rules upkeep                       # list numbers in the rules, to change with --set
    ./aornos-soup --help                             # everything else

The [app's README](app/README.md) tells more about each, and where your worlds and zoo are kept. The [engine's](engine/README.md) is about the simulation itself, and
[the spec](docs/spec-0.2.0.md) about why it was built this way.

**The old version** in Python, 0.1.4, is still here while the two are being compared. With [uv](https://docs.astral.sh/uv/), `uv run viewer.py` starts it. It is many times slower,
keeps its worlds in this folder, and gets no new features.

## License

GPL-3.0-or-later; see [LICENSE](LICENSE). The bundled D3 library is under the ISC license; see [d3.LICENSE](d3.LICENSE).
The Marcellus and IBM Plex Sans fonts in `static/` are under the SIL Open Font License; their licenses are beside them.
