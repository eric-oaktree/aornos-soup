# The 0.2.0 app

Shows a world that runs on the [new engine](../engine/README.md), in the browser. Planned in [the spec](../docs/spec-0.2.0.md).

    cd app
    cargo run --release                 # a new world
    cargo run --release -- --seed 1     # the same world every time

**Watch** at 1×, 2×, 10× or 30×. That is a steady 30 ticks/s for each 1×, as long as the computer can keep up. The world waits while no page is open on it.

**Fast-forward** (S) skips ahead as fast as the computer can: by a number of ticks, to a certain tick, or until you stop it (Space). Then the world plays on from there at the speed you
chose. It goes on with the page hidden or closed, but one without an end stops when no page has been open for five minutes.

**Not there yet:** saving and loading, the museum, the zoo, the breeder, world health, and comparing creatures. Until then, closing the program ends the world. The same seed and settings always
give the same one again. For the rest, use `uv run viewer.py`, which runs the 0.1 rules.

**How it works.** The world runs on a thread of its own (`src/play.rs`), and pages ask how it looks when they are ready for it, so a slow page doesn't hold it back. While it
skips, creatures are dots. After that their drawings are filled in a few at a time, as thousands at once would hold up the page.

To run the tests, first draw some bodies in Python to compare with: `uv run app/export.py` from the main folder, then `cargo test` here.
