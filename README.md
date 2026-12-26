# Evolution sim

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

Options: `--port N`, `--no-open` (don't open a browser), `--classic` (start with ready-made plants and animals).

## Other commands

    uv run chronicle.py                       # report on the latest saved run, for a person or an LLM to read
    uv run world.py --ticks 20000 --save      # run a world without a display
    uv run python -m unittest test_evolution  # run the tests
