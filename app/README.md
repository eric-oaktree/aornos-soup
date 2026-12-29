# The 0.2.0 app

Shows a world that runs on the [new engine](../engine/README.md), in the browser. Planned in [the spec](../docs/spec-0.2.0.md).

    cd app
    cargo run --release                 # a new world
    cargo run --release -- --seed 1     # the same world every time

**Watch** at 1×, 2×, 10× or 30×. That is a steady 30 ticks/s for each 1×, as long as the computer can keep up. The world waits while no page is open on it.

**Fast-forward** (S) skips ahead as fast as the computer can: by a number of ticks, to a certain tick, or until you stop it (Space). Then the world plays on from there at the speed you
chose. It goes on with the page hidden or closed, but one without an end stops when no page has been open for five minutes.

**Saves.** A running world is saved once a minute, when you leave it for another, and when you stop the program with Ctrl+C. It also gets a checkpoint every 25,000 ticks, and *Save* keeps it as it is
now. *Load…* goes on with another world, or back to an earlier point of this one. A loaded world goes on exactly as if it had never stopped. Each save takes 5 to 6 MB for a full medium
world, and at most 40 checkpoints are kept of each.

    cargo run --release -- --load latest        # go on with the last world
    cargo run --release -- --worlds FOLDER      # keep worlds somewhere else

Usually they are in `~/Library/Application Support/Aornos Soup/worlds` on a Mac, `~/.local/share/aornos-soup/worlds` on Linux and `%APPDATA%\Aornos Soup\worlds` on Windows.

**Not there yet:** the museum, the zoo, the breeder, world health, and comparing creatures. For those, use `uv run viewer.py`, which runs the 0.1 rules.

**How it works.** The world runs on a thread of its own (`src/play.rs`), and pages ask how it looks when they are ready for it, so a slow page doesn't hold it back. While it
skips, creatures are dots. After that their drawings are filled in a few at a time, as thousands at once would hold up the page.

To run the tests, first draw some bodies in Python to compare with: `uv run app/export.py` from the main folder, then `cargo test` here.
