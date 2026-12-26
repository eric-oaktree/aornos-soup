"""The museum: fossils from one run, and the family tree they reveal.

Every creature has a Line, which links to its parent's Line and nothing else. A line
is only kept in memory while something living or fossilized descends from it, so dead
ends vanish by themselves and a long run stays small.
"""
import json
import os
import re
from collections import defaultdict
from pathlib import Path

from body import KINDS, body_plan
from chronicle import Chronicle, diet, parts_of, wiring
from drawing import encode, svg
from genome import split

FOLDER = Path(__file__).with_name('museum')
MAX_FOSSILS = 400
# Chance that a death leaves a fossil. Wet ground buries bodies before they rot, and
# animals are favored because plants outnumber them about twenty to one.
DRY_CHANCE = 0.002
WET_CHANCE = 0.008
ANIMAL_BONUS = 6
MIN_AGE = 60            # newborns that starve at once would fill the museum

STATS = ('mass', 'speed', 'swim', 'grip', 'breathe_air', 'breathe_water', 'attack', 'bite', 'digest_leaf',
         'digest_flesh', 'armor', 'light', 'roots', 'buried', 'height', 'scales', 'poison', 'vision_range', 'vision_angle', 'smell_range')
COLORS = ('ruber', 'aurantius', 'flavus', 'viridis', 'cyaneus', 'caeruleus', 'violaceus', 'roseus')


class Line:
    """One creature's place in the family tree."""
    __slots__ = ('id', 'parent', 'born', 'origin', '__weakref__')

    def __init__(self, creature_id, parent, born, origin):
        self.id = creature_id
        self.parent = parent
        self.born = born
        self.origin = parent.origin if parent else origin


def is_amphibian(creature):
    """Whether it is an animal that can breathe and get about both in water and on land."""
    v = creature.vitals
    return (not creature.is_plant and min(v['breathe_air'], v['breathe_water']) > 0.8
            and min(v['speed'], v['swim']) > 0.3)


def name(creature):
    """A mock-Latin name from its most striking feature, way of life and color."""
    v = creature.vitals
    legs = body_plan(creature.parts)[KINDS.index('limb')]
    water = v['breathe_water'] > v['breathe_air']
    features = (
        (is_amphibian(creature), 'Amphi'),
        (v['woody'] > 0.25, 'Dendro'), (v['poison'] > 1, 'Toxo'), (v['armor'] > 2, 'Theco'),
        (v['sealed'] > 0.25, 'Lepido'), (v['attack'] > 5, 'Acantho'), (v['grip'] > 0.3, 'Onycho'),
        (v['smell_range'] > 0, 'Kerato'), (legs > 7, 'Myria'), (legs > 3, 'Poly'),
        (v['vision_range'] > 130, 'Mega'), (v['attack'] > 0, 'Oxy'), (v['roots'] > 4, 'Rhizo'),
        (v['light'] > 45, 'Macro'), (v['mass'] > 20, 'Titano'), (v['mass'] < 4, 'Micro'))
    prefix = next((word for fits, word in features if fits), 'Proto')
    if creature.role == 'mixed':
        suffix = 'monas'
    elif creature.role == 'plant':
        suffix = 'phyton' if v['roots'] else 'phycus'
    elif creature.role == 'soaker':
        suffix = 'bacter'
    elif creature.role == 'scavenger':
        suffix = 'saprus'
    elif creature.role == 'hunter':
        suffix = 'pristis' if water else 'raptor'
    else:
        suffix = 'ichthys' if water else 'therium'
    return f'{prefix}{suffix} {COLORS[int(creature.hue * len(COLORS))]}'


def cause_of_death(creature, depth):
    if creature.energy <= 0:
        return 'starved'
    if creature.health <= 0:
        killer = creature.attacker or creature.bitten_by
        if killer:
            return f'killed by {name(killer)}'
        if creature.choking > 0.1:
            return 'drowned' if depth else 'suffocated on land'
        return 'died of its wounds'
    return 'old age'


class Museum:
    def __init__(self, rng):
        self.rng = rng
        self.fossils = {}   # Line -> what is known about the fossil
        self.chronicle = Chronicle()

    def consider(self, creature, tick, depth, rock, moisture):
        """Give a dead creature its chance to become a fossil."""
        if creature.age < MIN_AGE:
            return
        self.chronicle.consider(creature, tick, name)
        chance = DRY_CHANCE + (WET_CHANCE - DRY_CHANCE) * moisture
        if not creature.lives_on_light:
            chance *= ANIMAL_BONUS
        if self.rng.random() >= chance:
            return
        if len(self.fossils) >= MAX_FOSSILS:    # the oldest rocks wear away unevenly
            del self.fossils[self.rng.choice(list(self.fossils))]
        self.fossils[creature.line] = {
            'name': name(creature),
            'role': creature.role,
            'found': 'deep water' if depth > 0.5 else 'shallow water' if depth else 'rock' if rock
                     else 'damp ground' if moisture > 0.5 else 'dry ground',
            'born': creature.line.born,
            'died': tick,
            'cause': cause_of_death(creature, depth),
            'generation': creature.generation,
            'children': creature.children,
            'longevity': round(creature.longevity),
            'genes': len(split(creature.dna)),
            'neurons': len(creature.nerves.neurons),
            'parts': parts_of(creature),
            'diet': diet(creature),
            'wiring': wiring(creature.nerves),
            'stats': {key: round(creature.vitals[key], 2) for key in STATS},
            'dna': encode(creature.dna),
            'svg': svg(creature.parts),
        }

    def tree(self, living, tick):
        """The tree that can be worked out from the fossils, as a flat list of nodes.

        Besides fossils it holds the common ancestors where found lines meet, which
        were never dug up themselves, and the kinds of life the world began with.
        """
        branches = defaultdict(set)
        for line in self.fossils:
            while line.parent and line not in branches[line.parent]:
                branches[line.parent].add(line)
                line = line.parent
        kept = set(self.fossils) | {line for line, below in branches.items() if len(below) > 1}

        above = {}  # line -> nearest kept line at or above it, or None

        def nearest(line):
            path = []
            while line and line not in above and line not in kept:
                path.append(line)
                line = line.parent
            found = line if line is None or line in kept else above[line]
            for passed in path:
                above[passed] = found
            return found

        survivors = defaultdict(int)
        for creature in living:
            survivors[nearest(creature.line)] += 1

        nodes = [{'id': 'life', 'parent': None, 'kind': 'life', 'label': 'Origin of life', 'born': 0}]
        for origin in sorted({line.origin for line in kept}):
            nodes.append({'id': origin, 'parent': 'life', 'kind': 'origin', 'label': f'First {origin}', 'born': 0})
        for line in sorted(kept, key=lambda line: line.id):
            ancestor = nearest(line.parent)
            node = {'id': line.id, 'parent': ancestor.id if ancestor else line.origin, 'born': line.born,
                    'living': survivors[line]}
            fossil = self.fossils.get(line)
            node.update({'kind': 'fossil', 'label': fossil['name'], 'fossil': fossil} if fossil
                        else {'kind': 'inferred', 'label': 'Common ancestor, never found'})
            nodes.append(node)
        return {'tick': tick, 'fossils': len(self.fossils), 'nodes': nodes}


def record(world):
    """All there is to save about a run: the fossil tree, and what really happened."""
    return {**world.museum.tree(world.creatures, world.tick), 'truth': world.museum.chronicle.truth(world, name)}


# --- museums of past runs, on disk ---

def _path(run):
    if not re.fullmatch(r'\d{4}-\d\d-\d\d-\d{6}(-\d+)?', run):
        raise ValueError('that is not a museum name')
    return FOLDER / f'{run}.json'


def save(run, tree):
    FOLDER.mkdir(exist_ok=True)
    path = _path(run)
    partial = path.with_suffix('.partial')
    partial.write_text(json.dumps(tree), encoding='utf-8')
    os.replace(partial, path)   # so a crash can't leave half a museum behind


def load(run):
    path = _path(run)
    if not path.exists():
        raise ValueError('there is no museum for that run')
    return json.loads(path.read_text(encoding='utf-8'))


def saved_runs():
    """Names of saved museums, newest first."""
    return sorted((p.stem for p in FOLDER.glob('*.json')), reverse=True)
