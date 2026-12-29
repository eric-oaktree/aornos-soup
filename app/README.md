# The 0.2.0 app

Shows a world that runs on the [new engine](../engine/README.md), in the browser. Planned in [the spec](../docs/spec-0.2.0.md).

    cd app
    cargo run --release                 # a new world
    cargo run --release -- --seed 1     # the same world every time

**Watch** at 1×, 2×, 10× or 30×. That is a steady 30 ticks/s for each 1×, as long as the computer can keep up. The world waits while no page is open on it.

**Fast-forward** (S) skips ahead as fast as the computer can: by a number of ticks, to a certain tick, or until you stop it (Space). Then the world plays on from there at the speed you
chose. It goes on with the page hidden or closed, but one without an end stops when no page has been open for five minutes.

**Saves.** A running world is saved once a minute, when you leave it for another, and when you stop the program with Ctrl+C. It also gets a checkpoint every 25,000 ticks, and *Save* keeps it as it is
now. *Load…* goes on with another world, or back to an earlier point of this one. It also shows how much room the saves take, and deletes them: one at a time, all checkpoints of a world or of every
world, or a world altogether. Deleting checkpoints always leaves each world its latest save and those you made by hand. A loaded world goes on exactly as if it had never stopped. Each save takes 5 to 7 MB for a full medium
world, and at most 40 checkpoints are kept of each.

    cargo run --release -- --load latest        # go on with the last world
    cargo run --release -- --worlds FOLDER      # keep worlds somewhere else

Usually they are in `~/Library/Application Support/Aornos Soup/worlds` on a Mac, `~/.local/share/aornos-soup/worlds` on Linux and `%APPDATA%\Aornos Soup\worlds` on Windows.

**The museum** at `/museum` shows the family tree that the fossils of a world reveal, as single fossils or joined into species. It starts with
about 30 main ones from all of history. The rest are folded into those: open a branch to see what is in it, or choose more detail. It has the world that is running and every one with a save, as a
save holds its fossils too, so deleting a world deletes its museum. A world keeps up to 10,000 fossils, or about a million ticks of them. After that they are thinned so that every age stays represented.

**Reports** describe a world in words and tables, for a person or an LLM to read: its main species and fossils, when each ability first appeared, the record holders and its history. Save one from
the museum's side panel, or print one:

    cargo run --release -- report > world.md          # of the last world
    cargo run --release -- report --fossils RUN       # of another, with only what its fossils show

**The breeder** at `/breeder` lets you do the choosing: click an offspring to make it the next parent. The DNA is in the page's address, so the back button undoes a generation and a bookmark
saves a creature. *Breed from it* opens a living creature or a fossil there.

**The zoo** at `/zoo` keeps creatures for as long as you like, whatever happens to their world. Add them from the world, the museum or the breeder. There you can name them, breed from them, or
release up to 200 copies into the world that is running. Releasing into an earlier point of a world makes it go on as a world of its own, so the saves of what happened before stay as they were.
The zoo is a folder beside `worlds`, or wherever `--zoo FOLDER` says. Creatures kept in 0.1 can't be opened.

**World health** at `/health`, and in short beside the map (H), checks five signs: animals take hold, hunters last, nothing takes over, and new parts and senses find a use. The first two go by the
last while, the others by what is alive now. Most worlds need 20,000 ticks before these mean much.

**What changed?** compares the creature you picked with its last ancestor of another species, or with a typical one of any living species: why it has another name, and everything else that differs.
In worlds saved before 0.2.0 kept those ancestors, it can only do the second for species that are older than that.

**Without a display**, `run` follows one world and keeps it, checkpoints and all, so you can open it in the browser afterwards. Ctrl+C stops it and keeps what there is:

    cargo run --release -- run --to 300000
    cargo run --release -- run --until hunter           # or "10 hunters", for the first 10 at once
    cargo run --release -- run --load latest --ticks 50000

**Many worlds**, one on each core, are what it takes to tell a change from luck:

    cargo run --release -- batch --seeds 1-30 --to 60000 --out usual
    cargo run --release -- batch --seeds 1-30 --to 60000 --out dear-leaves --set body.upkeep.leaf=4

Every world writes `seed-N.jsonl`: a line of statistics every 1,000 ticks and a last one with how it did, from the averages to the signs of a healthy world. Worlds are judged from tick 20,000, or by
their second half if they are to end before 40,000. If you stop a batch, the same command goes on with the worlds that weren't finished. A folder only takes worlds of the same build, rules and
settings, so results can't get mixed up. On a computer that others use too, start it with `nice` and fewer `--jobs`. That may cost
little: on a desktop with 20 MB of shared cache, four worlds at a time got as much done as ten.

**Changing the rules.** `--set` changes any number in the rules for that world, without building anything again, and saves remember it. `rules` lists them all, or those with a word in their name, as in
`rules upkeep`. What each means is in [`rules.rs`](../engine/src/rules.rs). `--help` tells the rest.

**How it works.** The world runs on a thread of its own (`src/play.rs`), and pages ask how it looks when they are ready for it, so a slow page doesn't hold it back. While it
skips, creatures are dots. After that their drawings are filled in a few at a time, as thousands at once would hold up the page.

To run the tests, first draw some bodies in Python to compare with: `uv run app/export.py` from the main folder, then `cargo test` here.
