"""Write a saved 0.1 world as JSON for the Rust speed test, with what Python senses and does in it as a check.

    uv run spike/export.py SAVE.json.gz OUT.json
"""
import json
import math
import sys
from collections import defaultdict
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))
import saves
import world as W
from body import HUE_BINS, color_match, eye_reach, scaled

VITALS = ('mass health leafiness woody leafage buried digest_leaf digest_flesh flesh_jaws bite attack bitter fussy tolerant_gut masked lure '
          'stink light roots soak sealed tank speed swim grip breathe_air breathe_water metabolic_pace muscle_power energy_store hearing '
          'vision_range smell_range smell_sides smell_leaf smell_flesh feels_current leaf_focus height').split()
BODY = ('radius hue color tiny upkeep leaf_upkeep build_cost adult_cost breed_at appetite thirst is_plant camouflaged dazzles simple can_act').split()
LIVE = ('id x y facing age health last_health ache energy lost water fed earned income usual_income last_moved last_smell pace calling clicking '
        'clinging held dormant activity bitten_at seized lifespan bleeding venom parentage choking').split()


def eyes(c):
    """[the first degree each eye sees, how many it sees, how far it sees each color], leaving out copies that see no more."""
    found = []
    for eye in (p for p in (c.parts if c.size == 1 else scaled(c.parts, c.scale)) if p.kind == 'eye'):
        reach, half = eye_reach(eye)
        found.append([(round(math.degrees(eye.angle)) - round(half)) % 360, 2 * round(half),
                      [reach * (0.3 + 0.7 * color_match(eye.hue, (color + 0.5) / HUE_BINS)) for color in range(HUE_BINS)]])
    return [eye for i, eye in enumerate(found) if eye not in found[:i]]


def main(source, target):
    source = Path(source).resolve()
    saves.FOLDER = source.parent
    w = saves.load(source.name.removesuffix(saves.ENDING))
    w.rng.gauss = lambda middle, spread: middle      # chance plays no part in the check
    at = {c.id: i for i, c in enumerate(w.creatures)}
    slot = lambda c: at.get(c.id, -1) if c else -1
    creatures = []
    for c in w.creatures:
        n = c.nerves
        kinds = {slot_: list(W_ACTIVATIONS).index(name) for slot_, (_, name) in n.neurons.items()}
        creatures.append({
            **{k: float(c.vitals[k]) for k in VITALS}, **{'v_health': c.vitals['health']},
            **{k: getattr(c, k) for k in BODY}, **{'is_plant': bool(c.is_plant)},
            **{k: getattr(c, k) for k in LIVE},
            'eaten': sum(c.eaten.values()), 'bitten_by': slot(c.bitten_by),
            'young': [slot(y) for y in c.young], 'parents': [slot(p) for p in c.parents],
            'plan': [[s, bias, kinds[s], inputs] for s, bias, _, inputs in n._plan], 'outputs': n._outputs, 'state': n.state,
            'touches': bool(n.touches), 'bites': bool(n.bites),
            'eyes': eyes(c),
        })
    remains = [{'x': r.x, 'y': r.y, 'radius': r.radius, 'hue': r.hue, 'color': r.color, 'is_plant': bool(r.is_plant), 'v_health': r.vitals['health'],
                'health': r.health, 'mass': r.vitals['mass'], 'leafiness': r.vitals['leafiness'], 'woody': r.vitals['woody']} for r in w.remains]

    # What everyone senses and does from this very state, all at once. Nobody moves, so nobody's turn matters.
    grid = defaultdict(list)
    for thing in [*w.creatures, *w.remains]:
        grid[int(thing.x // W.CELL), int(thing.y // W.CELL)].append(thing)
    place = {id(thing): i for i, thing in enumerate([*w.creatures, *w.remains])}
    expected = []
    for c in w.creatures:
        if c.can_act and not c.dormant and not c.simple:
            ticks = W.ROOTED_EVERY if c.held else 1
            senses, touched, family = w._sense(c, grid, w.terrain.depth[w.terrain.tile(c.x, c.y)], ticks)
            actions = c.nerves.think(senses)
            expected.append([at[c.id], senses, place.get(id(touched), -1), place.get(id(family), -1), [float(a) for a in actions]])
    t = w.terrain
    Path(target).write_text(json.dumps({
        'name': source.name, 'tick': w.tick, 'width': w.width, 'height': w.height, 'wraps': w.wraps, 'light': w.light, 'daylight': w.daylight,
        'sight': w.sight, 'columns': t.columns, 'rows': t.rows, 'depth': t.depth, 'rock': t.rock, 'moisture': t.moisture, 'fertility': t.fertility,
        'broth': t.broth, 'currents': [c or [0.0] * 4 for c in t.currents],
        'blooms': [[b[0], b[1], b[2], t.bloom_strength(b)] for b in t.blooms],
        'creatures': creatures, 'remains': remains, 'expected': expected}))
    print(f'{source.name}: {len(creatures)} creatures, {len(remains)} remains, {len(expected)} that think')


from nerves import ACTIVATIONS as W_ACTIVATIONS

if __name__ == '__main__':
    main(*sys.argv[1:])
