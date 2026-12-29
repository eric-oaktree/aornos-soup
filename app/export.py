"""Draw bodies in Python, for the tests to compare the Rust drawings with.

    uv run app/export.py        writes app/tests/pictures.json
"""
import json
import random
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))
if sys.platform == 'darwin' and sys.implementation.name == 'pypy':
    import pypyjit
    pypyjit.set_param('off')    # it gets numbers wrong there: see engine/trace.py
from body import KINDS, grow
from creatures import ANCESTOR
from drawing import GRAZED_STEPS, looks, svg
from genome import random_dna

random.seed(1)
seen, pictures = dict.fromkeys(KINDS, 0), []
while len(pictures) < 200 or min(seen.values()) < 5:
    dna = random_dna() if pictures else ANCESTOR
    parts = grow(dna)
    for kind in {part.kind for part in parts}:
        seen[kind] += 1
    eaten = len(pictures) % (2 * GRAZED_STEPS + 1)
    pictures.append({'dna': dna, 'eaten': eaten, 'svg': svg(parts, eaten), 'looks': looks(parts)})
(HERE / 'tests').mkdir(exist_ok=True)
(HERE / 'tests/pictures.json').write_text(json.dumps(pictures))
print(f'{len(pictures)} pictures')
