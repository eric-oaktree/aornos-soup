"""Run worlds in Python and write down what happens, for `cargo run --example follow` to do again in Rust.

    uv run engine/trace.py OUT TICKS NAME=VALUE...                a new world with these settings
    ... crowd=200                                                 stocked with that many families of oddities, as young worlds have none
    ... leaf=yes                                                  about to grow its first leaf
    uv run engine/trace.py OUT TICKS SAVE.json.gz                 or a saved one
    ... --dump TICK                                               with all values at that tick, to find what differs
    uv run engine/trace.py --all                                  a few short ones of every sort, into engine/target/traces

The first line of OUT is how the world began. Each line after that has a fingerprint of every value of all creatures, of the remains, the ground
and the dice after one tick. If the fingerprints agree, so does every bit.
"""
import json
import math
import random
import struct
import sys
import zlib
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))
if sys.platform == 'darwin' and sys.implementation.name == 'pypy':
    # On Macs, its compiler (seen with 8.0.1) now and then gets a number wrong, and differently each time. Slow, but right.
    import pypyjit
    pypyjit.set_param('off')
# PyPy works this out in a way of its own, whose last digit differs. This means the same.
math.hypot = lambda x, y: math.sqrt(x * x + y * y)
import body
import creatures
import genome
import museum
import nerves
import saves
import terrain
import world
from settings import Settings

PLAIN = ('id', 'x', 'y', 'facing', 'generation', 'age', 'children', 'lost', 'leafy_line', 'first_leaf', 'held', 'clinging', 'grows_at', 'dormant',
         'activity', 'rest_until', 'energy_then', 'earned', 'income', 'usual_income', 'last_moved', 'water', 'last_smell', 'fed', 'strain',
         'pace', 'calling', 'clicking', 'choking', 'bitten_at', 'health', 'last_health', 'ache', 'ordeal', 'energy', 'lifespan',
         'next_breeding', 'bleeding', 'venom', 'seized', 'ripe', 'carried_at', 'worn', 'reeling', 'size', 'radius', 'upkeep', 'build_cost')
WORLDS = {      # name: ticks and settings
    'origins': (900, 'seed=1'),
    'classic': (700, 'seed=2 start=classic'),
    'walls': (900, 'seed=3 start=classic wrap=no width=1000 height=700'),
    'dry': (900, 'seed=4 water=0.4 tide=0.1 blooms=20 seasons=0.9'),
    'wild': (1500, 'seed=5 width=1000 height=700 mutation=3 light=2 wrap=no'),
    'crowd': (150, 'seed=7 crowd=500 width=1000 height=700 water=0.6 blooms=20'),
    'classic crowd': (150, 'seed=8 crowd=600 start=classic width=1000 height=700 blooms=20 wrap=no'),
    'leaf': (300, 'seed=9 leaf=yes width=1000 height=700'),
    'blank': (300, 'seed=6 start=blank'),
}
DEAD = 'x', 'y', 'facing', 'radius', 'hue', 'is_plant', 'build_cost', 'energy', 'health', 'lost'
GROUND = 'depth', 'fertility', 'moisture', 'broth'


def oddity(rng):
    """DNA for a creature that has a bit of everything: one of the usual, with a pattern, more organs and wires, and a metabolism of its own."""
    start = rng.choice((creatures.ANCESTOR, creatures.FISH, creatures.HUNTER, creatures.HUNTER, creatures.PLANT, creatures.WATER_PLANT, creatures.SOAKER))
    genes = genome.split(start)
    genes[0][genome.FIELDS.index('angle')] = rng.random()       # its pattern
    # Mouths, and glands, whose hue says what they make, are worth trying twice as often.
    for part in rng.sample((*body.KINDS[2:], 'mouth', 'gland'), 7):
        genes.append(genome.gene(part=part, attach=0.1, position=rng.random(), angle=rng.random(), length=rng.random(), width=rng.random(),
                                 mirror=0.8, repeat=0.2, hue=rng.random()))
    genes.append([rng.random() for _ in genes[0]])
    dna = genome.join(genes)
    for action in ('call', 'click', 'defend', 'feed young', 'bite family', 'bite'):
        if rng.random() < 0.5:
            dna = dna + nerves.wire(rng.choice(nerves.SENSES), action, rng.uniform(-1, 4))
    return dna


def stock(w, count):
    """Fill a world with oddities of all ages, ripe fruit, worn ground, poison blooms, vents on the move and a full museum, all of which would take long to come about."""
    rng = random.Random(w.settings.seed)
    for _ in range(3000):
        if len(w.terrain.blooms) < 3:
            w.terrain.weather()
    for _ in range(count):
        first = w.add(oddity(rng))
        for c in (first, *(w.add(nerves.inherit(first.dna, rng)) for _ in range(2))):       # some family
            c.age = rng.randrange(int(c.longevity))
            c.ripe = rng.random() * c.vitals['fruit'] * creatures.FRUIT_HOLDS
    w.terrain.updates = max(w.terrain.updates, terrain.VENTS_WAIT // terrain.WEATHER_EVERY)
    w.terrain.pools += [[x + 60, y, 50, 0.0, 0.0, terrain.BLOOM_FADES, 1e12] for x, y, _ in w.terrain.vents]      # which they shy away from
    kinds = sorted({c.line.species.name.split()[0] for c in w.creatures})
    w.wear = [{kind: rng.uniform(0, 9) for kind in kinds} for _ in w.wear]
    while len(w.museum.fossils) < museum.MAX_FOSSILS:
        c = rng.choice(w.creatures)
        line = museum.Line(creatures.Creature(c.dna).id, None, 0, 'the crowd')
        line.species = c.line.species
        w.museum.fossils[line] = {'name': museum.called(c)}


def look(w):
    """{what: numbers}, for everything in a world that can change."""
    cs, rs, t = w.creatures, w.remains, w.terrain
    who = {id(c): c.id for c in cs if c.alive} | {id(r): -1 - i for i, r in enumerate(rs)}     # what is gone by now counts as nobody
    found = {name: [getattr(c, name) for c in cs] for name in PLAIN}
    found['eaten'] = [v for c in cs for v in c.eaten.values()]
    found['memory'] = [v for c in cs for v in c.nerves.state]
    found['kin'] = [v for c in cs for v in (*c.parentage, -1, *(p.id for p in c.parents), -2, *(y.id for y in c.young), -3, *c.wounded_by, -4)]
    found['minding'] = [v for c in cs for minded, seen in c.minding for v in ((who[id(minded)], seen) if id(minded) in who else (0, 0))]
    found['bored'] = [v for c in cs for v in (*(v for thing, until in c.bored if id(thing) in who for v in (who[id(thing)], until)), 0)]
    found['carrier'] = [who.get(id(c.carrier), 0) for c in cs]
    found['newborn dna'] = [v for c in cs if c.age == 0 for v in c.dna]
    found['species'] = [b for c in cs for b in c.line.species.name.encode()]
    found['role'] = [list(world.WAYS).index(c.role) for c in cs]
    found |= {f'dead {name}': [getattr(r, name) for r in rs] for name in DEAD}
    found |= {f'dead {name}': [r.vitals[name] for r in rs] for name in ('mass', 'leafiness', 'green', 'woody')}
    found['dead full health'] = [r.vitals['health'] for r in rs]
    found['hunters'] = [v for r in rs for v in (*r.hunters, -1)]
    found |= {name: getattr(t, name) for name in GROUND}
    found['storms'] = [v for s in t.storms for v in s]
    found['blooms'] = [v for b in t.blooms for v in b]
    found |= {name: [v for thing in getattr(t, name) for v in thing] for name in ('pools', 'swarms', 'vents')}
    found['wells'] = t.wells
    found['wear'] = [v for i, patch in enumerate(w.wear) for kind in sorted(patch) for v in (i, patch[kind])]
    found['world'] = [w.tick, w.births, w.paired, w.lit, w.light_found or 0]
    found['fossils'] = [b for f in w.museum.fossils.values() for b in f['name'].encode()]
    for name, rng in (('dice', w.rng), ('museum dice', w.museum.rng)):
        _, state, spare = rng.getstate()
        found[name] = [*state, spare or 0]
    return found


def fingerprint(values):
    return zlib.crc32(struct.pack(f'<{len(values)}d', *[v + 0.0 for v in values]))


def main(out, ticks, *how):
    dump = int(how[how.index('--dump') + 1]) if '--dump' in how else None
    how = how[:how.index('--dump')] if dump is not None else how
    if how and how[0].endswith(saves.ENDING):
        saves.FOLDER = Path(how[0]).resolve().parent
        w = saves.load(Path(how[0]).name.removesuffix(saves.ENDING))
        start = {'save': json.dumps(saves.freeze(w))}
    else:
        how = dict(pair.split('=') for pair in how)
        crowd, leaf = int(how.pop('crowd', 0)), how.pop('leaf', None)
        settings = Settings.make(how)
        w = world.World(settings=settings)
        start = {'settings': settings.as_dict(), 'ground': fingerprint([v for name in GROUND for v in getattr(w.terrain, name)])}
        if crowd:
            stock(w, crowd)
        for c in w.creatures if leaf else ():
            c.first_leaf = True     # its next child gets one
        if crowd or leaf:
            start = {'save': json.dumps(saves.freeze(w))}
    w.museum.chronicle.look = lambda _: None      # it only watches, and takes time
    names = list(look(w))
    with open(out, 'w', encoding='utf-8') as file:
        file.write(json.dumps({**start, 'names': names}) + '\n')
        for _ in range(int(ticks)):
            w.step()
            seen = look(w)
            line = {'tick': w.tick, 'alive': len(w.creatures), 'prints': [fingerprint(v) for v in seen.values()]}
            if w.tick == dump:
                line['values'] = seen
            file.write(json.dumps(line) + '\n')
    counts = {way: n for way, n in w.counts().items() if n}
    print(f'{Path(out).name}: tick {w.tick}, {len(w.creatures)} alive {counts}, {w.births} births, {len(w.remains)} remains')


if __name__ == '__main__':
    if sys.argv[1:] != ['--all']:
        main(*sys.argv[1:])
    else:
        folder = Path(__file__).with_name('target') / 'traces'
        folder.mkdir(parents=True, exist_ok=True)
        with ProcessPoolExecutor(4, max_tasks_per_child=1) as pool:      # a fresh process for each, as ids go on counting within one
            for job in [pool.submit(main, folder / name, ticks, *how.split()) for name, (ticks, how) in WORLDS.items()]:
                job.result()
