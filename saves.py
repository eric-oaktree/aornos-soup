"""Saved worlds: everything needed to go on from where one stopped, exactly as if it never had.

A save is compressed JSON, not a Python pickle, so opening one from somebody else can't run
anything. Bodies and nerves are grown again from DNA, so only what has changed since birth is kept.
"""
import gzip
import json
import os
import random
import re
import time
import zlib
from pathlib import Path

import creatures
import museum
from creatures import Creature, Remains
from genome import FIELDS, GENE_SIZE, join, split
from museum import Line, Museum, Species
from nerves import SLOTS, SOURCES, is_wire
from settings import Settings
from terrain import HEIGHT, WIDTH, Terrain
from world import World

FOLDER = Path(__file__).with_name('worlds')
ENDING = '.json.gz'
FORMAT = 2      # raise this when a change to the simulation means that older saves can't go on without help from `_update`

# What a creature has that isn't worked out from its DNA and size.
LIVED = ('id', 'x', 'y', 'facing', 'generation', 'age', 'children', 'dead', 'eaten', 'lost', 'leafy_line', 'first_leaf', 'held',
         'clinging', 'habit', 'grows_at', 'dormant', 'activity', 'rest_until', 'energy_then', 'flow', 'earned', 'income',
         'usual_income', 'last_moved', 'water', 'last_smell', 'fed', 'strain', 'pace', 'calling', 'clicking', 'choking', 'parentage',
         'bitten_at', 'health', 'last_health', 'ache', 'energy', 'lifespan', 'next_breeding')
WORLD = ('tick', 'lit', 'light_found', 'arrivals', 'history', 'births', 'paired')


def _dice(rng):
    version, state, spare = rng.getstate()
    return [version, list(state), spare]


def _set_dice(state):
    rng = random.Random()
    rng.setstate((state[0], tuple(state[1]), state[2]))
    return rng


def freeze(world):
    """The whole world as plain lists and dicts."""
    lines, species = {}, {}     # each with its place in the list; parents come before their children

    def place(thing, places):
        path = []
        while thing and thing not in places:
            path.append(thing)
            thing = thing.parent
        for found in reversed(path):
            places[found] = len(places)
        return places[path[0]] if path else places.get(thing)

    living = {c.id for c in world.creatures}
    bodies = [{**{name: getattr(c, name) for name in LIVED}, 'dna': c.dna, 'size': c.size, 'nerves': c.nerves.state,
               'line': place(c.line, lines), 'parents': [p.id for p in c.parents], 'young': [y.id for y in c.young],
               'bitten_by': c.bitten_by.id if c.bitten_by and c.bitten_by.id in living else None} for c in world.creatures]
    fossils = [[place(line, lines), fossil] for line, fossil in world.museum.fossils.items()]
    niches = [[*niche, dna, place(line, lines)] for niche, (dna, line) in world.niches.items()]
    for line in lines:
        place(line.species, species)
    record = world.museum.chronicle
    return {
        'format': FORMAT, 'settings': world.settings.as_dict(), 'dice': _dice(world.rng),
        **{name: getattr(world, name) for name in WORLD},
        'terrain': {name: value for name, value in vars(world.terrain).items() if name != 'rng'},
        'creatures': bodies,
        'remains': [{name: value for name, value in vars(r).items() if name not in ('bitten_by', 'bitten_at')} for r in world.remains],
        'niches': niches,
        'species': [[s.name, s.born, s.generation, species.get(s.parent), s.before] for s in species],
        'lines': [[line.id, lines.get(line.parent), line.born, line.origin, species.get(line.species)] for line in lines],
        'fossils': fossils, 'museum dice': _dice(world.museum.rng),
        'chronicle': vars(record),
    }


def thaw(data):
    """The world that `freeze` was given."""
    if not isinstance(data, dict) or data.get('format') not in (1, FORMAT):
        raise ValueError('that world was saved by another version, so it can’t go on in this one')
    try:
        if data['format'] == 1:
            _update(data)
        return _thaw(data)
    except (KeyError, TypeError, IndexError, AttributeError) as error:
        raise ValueError('that saved world is damaged') from error


NEW_SENSES = ('danger near', 'danger side')     # which came in with format 2


def _update(data):
    """Bring a save from format 1 up to date. A wire's source is read as a share of the way down the list of them,
    which has since grown, so each is pointed at what it was plugged into before."""
    before = [source for source in SOURCES if source not in NEW_SENSES]
    attach = FIELDS.index('attach')

    def replug(dna):
        genes = split(dna)
        for g in genes[1:]:
            if is_wire(g):
                place = g[attach] * len(before)
                g[attach] = (SOURCES.index(before[int(place)]) + place % 1) / len(SOURCES)
        return join(genes) + dna[len(genes) * GENE_SIZE:]

    for body in data['creatures']:
        body['dna'] = replug(body['dna'])
    for niche in data['niches']:
        niche[2] = replug(niche[2])
    for kind in data['species']:
        kind[4] = kind[4] and replug(kind[4])
    # It was at peace before, and blooms come up by and by.
    data['terrain'].update(blooms=[], most_blooms=round(Settings.make(data['settings']).blooms * data['settings'].get('width', WIDTH)
                                                       * data['settings'].get('height', HEIGHT) / (WIDTH * HEIGHT))
                           if data['settings']['start'] == 'origins' else 0)


def _thaw(data):
    world = World.__new__(World)
    world.settings = Settings.make(data['settings'])
    world.prepare()
    world.rng = _set_dice(data['dice'])
    for name in WORLD:
        setattr(world, name, data[name])
    world.terrain = Terrain.__new__(Terrain)
    world.terrain.lay_out(world.width, world.height, world.wraps)       # which the first saves leave out
    vars(world.terrain).update(data['terrain'], rng=world.rng)
    world.turn()

    species = []
    for name, born, generation, parent, before in data['species']:
        species.append(Species(name, born, generation, None if parent is None else species[parent], before))
    lines = []
    for key, parent, born, origin, kind in data['lines']:
        line = Line(key, None if parent is None else lines[parent], born, origin)
        line.species = None if kind is None else species[kind]
        lines.append(line)

    world.creatures = []
    for body in data['creatures']:
        c = Creature(body['dna'], size=body['size'])
        for name in LIVED:
            if name in body or name not in ('fed', 'strain', 'ache'):       # which the first saves leave out
                setattr(c, name, body[name])
        if len(body['nerves']) != SLOTS:
            raise ValueError('that saved world is damaged')
        c.nerves.state, c.line = body['nerves'], lines[body['line']]
        world.creatures.append(c)
    known = {c.id: c for c in world.creatures}
    for c, body in zip(world.creatures, data['creatures']):
        c.parents = [known[i] for i in body['parents'] if i in known]
        c.young = [known[i] for i in body['young'] if i in known]
        c.bitten_by = known.get(body['bitten_by'])
    creatures.reserve_ids(max((line.id for line in lines), default=0))

    world.remains = []
    for body in data['remains']:
        r = Remains.__new__(Remains)
        vars(r).update(body, bitten_by=None, bitten_at=0)
        world.remains.append(r)
    world.niches = {(role, water): (dna, lines[line]) for role, water, dna, line in data['niches']}
    world.museum = Museum(_set_dice(data['museum dice']))
    world.museum.fossils = {lines[line]: fossil for line, fossil in data['fossils']}
    vars(world.museum.chronicle).update(data['chronicle'])
    return world


# A world is kept under the name of its run, and each save made by hand beside it with the tick added.
NAME = re.compile(r'(\d{4}-\d\d-\d\d-\d{6}(?:-\d+)?)(-t\d+)?')


def new_run():
    """A name for a run that no other has."""
    stamp = time.strftime('%Y-%m-%d-%H%M%S')
    taken, name, n = {*museum.saved_runs(), *saved()}, stamp, 1
    while name in taken:
        n += 1
        name = f'{stamp}-{n}'
    return name


def by_hand(run, world):
    """The name for a save of a run that going on with it won't overwrite."""
    return f'{run}-t{world.tick}'


def run_of(name):
    """The run that a loaded world goes on as. One saved by hand branches off, so that nothing of the first is lost."""
    return new_run() if NAME.fullmatch(name)[2] else name


def _path(name):
    if not NAME.fullmatch(name):
        raise ValueError('that is not the name of a saved world')
    return FOLDER / (name + ENDING)


def save(name, world):
    FOLDER.mkdir(exist_ok=True)
    path = _path(name)
    partial = path.with_suffix('.partial')
    # The summary comes first, so that a list of saves needn't read them whole.
    summary = {'tick': world.tick, 'alive': len(world.creatures), 'settings': world.settings.as_dict()}
    with gzip.open(partial, 'wt', encoding='utf-8', compresslevel=3) as file:
        file.write(json.dumps(summary) + '\n')
        file.write(json.dumps(freeze(world)))
    os.replace(partial, path)   # so a crash can't leave half a world behind


def load(name):
    path = _path(name)
    if not path.exists():
        raise ValueError('there is no saved world of that name')
    try:
        with gzip.open(path, 'rt', encoding='utf-8') as file:
            file.readline()
            data = json.loads(file.read())
    except (OSError, EOFError, zlib.error, ValueError) as error:
        raise ValueError('that saved world can’t be read') from error
    return thaw(data)


def saved():
    """Names of saved worlds, newest first."""
    files = [p for p in FOLDER.glob('*' + ENDING) if NAME.fullmatch(p.name.removesuffix(ENDING))]
    return [p.name.removesuffix(ENDING) for p in sorted(files, key=lambda p: (p.stat().st_mtime, p.name), reverse=True)]


def summaries():
    """What the page lists: [{'name', 'tick', 'alive', 'settings'}], newest first. Any that can't be read are left out."""
    found = []
    for name in saved():
        try:
            with gzip.open(_path(name), 'rt', encoding='utf-8') as file:
                found.append({'name': name, **json.loads(file.readline())})
        except (OSError, EOFError, zlib.error, ValueError, TypeError):
            continue
    return found
