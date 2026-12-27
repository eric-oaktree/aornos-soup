"""What Python takes for the same part of the rules that the Rust speed test runs, and for all of them.

    uv run spike/subset.py CODE SAVE.json.gz TICKS part|all
"""
import sys
import time
from pathlib import Path

sys.path.insert(0, sys.argv[1])
import saves
import world as W
from creatures import Creature

source, ticks, part = Path(sys.argv[2]).resolve(), int(sys.argv[3]), sys.argv[4] == 'part'
saves.FOLDER = source.parent
w = saves.load(source.name.removesuffix(saves.ENDING))
if part:        # nobody is born, eaten, grows or dies, the weather stands still, and remains stay where they are
    W.World._eat = lambda self, c, target, strength=1.0: None
    W.World._fertile = staticmethod(lambda c: False)
    W.World._float = W.World._waste = lambda *a: None
    W.World._pile_up = W.World._sample = lambda self: None
    W.Remains.rot = lambda self, share: 0.0
    Creature.fight = Creature.feed = lambda *a: None
    Creature.grow_up = lambda self: None
    w.terrain.weather = lambda: None
    w.museum.chronicle.look = w.museum.forget = lambda *a: None
    live = W.World._live
    def _live(self, c, grid, n):
        live(self, c, grid, n)
        c.health, c.energy = max(c.health, c.vitals['health'] * 0.05), max(c.energy, c.build_cost * 0.05)
    W.World._live = _live
    for c in w.creatures:
        c.lifespan = max(c.lifespan, c.age + 10 * ticks)
for _ in range(ticks):
    w.step()
start = time.perf_counter()
for _ in range(ticks):
    w.step()
took = time.perf_counter() - start
print(f'{source.name} {sys.argv[4]}: {len(w.creatures)} creatures, {ticks / took:.0f} ticks/s, {took / ticks * 1e3:.2f} ms/tick')
