<img src="static/logo.svg" width="120" alt="An owl-eyed soup pot with the first cell swimming out of it">

# Aornos Soup Kitchen

Artificial life that starts from floating specks and evolves from there. Nothing is scored or designed:
creatures grow from DNA, and spread only by gathering enough energy to breed.

You need [uv](https://docs.astral.sh/uv/). It fetches the right Python the first time you run something.

## Watch a world

Start it, from this folder:

    uv run viewer.py

This opens http://127.0.0.1:8017/world in your browser. The world only runs while that page is open.

Stop it with **Ctrl+C** in the same terminal. If you no longer have that terminal:

    kill -INT $(lsof -ti tcp:8017 -sTCP:LISTEN)

Both ways save the world's fossils and history to the museum, but not the world itself: the next start
is a new world.

**Theme**, at the top right of every page, switches between light, dark and your system's setting, which is the default.

Options: `--port N`, `--no-open` (don't open a browser), `--classic` (start with ready-made plants and animals).

## Other commands

    uv run chronicle.py                       # report on the latest saved run, for a person or an LLM to read
    uv run world.py --ticks 20000 --save      # run a world without a display
    uv run python -m unittest test_evolution  # run the tests

## Hiding, bluffing and listening in

Each sense has ways to beat it, and each of those has a price.

| Sense | Adaptation | Gains | Costs |
|---|---|---|---|
| Sight | Spots, speckles, dark tail end | Seen from less far, most of all when still | 4% more upkeep |
| | Stripes, bands | Hard to aim at among other striped creatures on the move | 4% more upkeep, and seen from further off |
| Smell | Mask gland | Fainter scent | Family lose track of it too |
| | Lure gland | Smells of leaves, which draws grazers | A stronger smell |
| | Stink gland | Drives off noses that are close | Smelled from further off |
| Taste | Poison gland | Hurts whatever bites it, and tastes bitter | The dearest gland |
| | Bitters gland | Tastes of poison without having any | Useless against eaters that don't mind bitterness |
| | Fussy mouth | Lets go of bitter food | Wastes meals on bluffs |
| | Antidote gland | Can eat poison | Digests everything less well |
| Hearing | Ears | Hear what moves, all round | Dear, and deaf to what keeps still |
| | Moving slowly | Hard to hear | Slow |
| | Calling | Warns family that have ears | Heard by everyone else |
| | Clicking | Echoes find animals that hide or keep still | Heard by everyone else |

Wounded animals also smell stronger. A gland's color says what it makes: pink lure, gray mask, white antidote,
green poison, orange bitters, brown stink. Calling and clicking cost energy, and take a wire in the nervous system.

## Metabolism

One gene sets how a body runs. The first specks have it at its ordinary values, and every part of it evolves.

| Trait | More of it gains | And costs |
|---|---|---|
| Metabolic pace | Feeds, moves and heals faster | Upkeep rises faster still, needs more water and air, ages sooner |
| Muscle power | Faster, and hits harder when defending | Every step costs more |
| Energy store | Outlasts lean times | Upkeep, and fat makes it heavy, slow and a richer meal |
| Breeding reserve | Less risk of starving after a birth | Breeds later |
| Child energy | Newborns start better fed | Fewer of them |
| Dormancy | Shuts down when starving, parched or stifled, and hardly ages meanwhile | Upkeep to stay ready; can't flee, breed or feed much |

## License

GPL-3.0-or-later; see [LICENSE](LICENSE). The bundled D3 library is under the ISC license; see [d3.LICENSE](d3.LICENSE).
The Marcellus and IBM Plex Sans fonts in `static/` are under the SIL Open Font License; their licenses are beside them.
