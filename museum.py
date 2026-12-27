"""The museum: fossils from one run, and the family tree they reveal.

Every creature has a Line, which links to its parent's Line and nothing else. A line
is only kept in memory while something living or fossilized descends from it, so dead
ends vanish by themselves and a long run stays small.
"""
import json
import os
import re
from collections import Counter, defaultdict
from pathlib import Path

from body import KINDS, body_plan
from chronicle import Chronicle, diet, parts_of, wiring
from drawing import decode, encode, svg
from genome import FIELDS, split
from metabolism import TRAITS as METABOLIC

FOLDER = Path(__file__).with_name('museum')
MAX_FOSSILS = 2000
# Chance that a death leaves a fossil. Wet ground buries bodies before they rot, and
# animals are favored because plants outnumber them about twenty to one.
DRY_CHANCE = 0.0003
WET_CHANCE = 0.0012
ANIMAL_BONUS = 6
HUE = FIELDS.index('hue')
MIN_AGE = 60            # newborns that starve at once would fill the museum

STATS = ('mass', 'speed', 'swim', 'grip', 'breathe_air', 'breathe_water', 'attack', 'bite', 'digest_leaf',
         'digest_flesh', 'armor', 'light', 'roots', 'buried', 'height', 'scales', 'poison', 'antidote', 'bitter', 'fussy', 'masked', 'lure', 'stink', 'hearing', 'vision_range', 'vision_angle', 'smell_range', 'smell_sides', 'feels_current',
         *METABOLIC)
# Names once ended in a color, and runs saved then still do.
COLORS = ('ruber', 'aurantius', 'flavus', 'viridis', 'cyaneus', 'caeruleus', 'violaceus', 'roseus')


class Line:
    """One creature's place in the family tree."""
    __slots__ = ('id', 'parent', 'born', 'origin', 'species', '__weakref__')

    def __init__(self, creature_id, parent, born, origin):
        self.id = creature_id
        self.parent = parent
        self.born = born
        self.origin = parent.origin if parent else origin
        self.species = None     # set by whoever adds the creature to the world


def is_amphibian(creature):
    """Whether it is an animal that can breathe and get about both in water and on land."""
    v = creature.adult
    return (not creature.is_plant and min(v['breathe_air'], v['breathe_water']) > 0.8
            and min(v['speed'], v['swim']) > 0.3)


# The start of a name is the first of these that fits: (word, test, what it means).
PREFIXES = (
    ('Amphi', lambda c, v: is_amphibian(c), 'an animal at home both in water and on land'),
    ('Dendro', lambda c, v: v['woody'] > 0.25, 'over a quarter of its body is wood'),
    ('Toxo', lambda c, v: v['poison'] > 1, 'poisonous (poison over 1)'),
    ('Theco', lambda c, v: v['armor'] > 2, 'well armored (armor over 2)'),
    ('Lepido', lambda c, v: v['sealed'] > 0.25, 'scales seal over a quarter of its skin'),
    ('Acantho', lambda c, v: v['attack'] > 5, 'long spikes (attack over 5)'),
    ('Onycho', lambda c, v: v['grip'] > 0.3, 'claws (grip over 0.3)'),
    ('Kerato', lambda c, v: v['smell_range'] > 0, 'has antennae to smell with'),
    ('Myria', lambda c, v: _limbs(c) > 7, 'more than 7 limbs'),
    ('Poly', lambda c, v: _limbs(c) > 3, '4 to 7 limbs'),
    ('Mega', lambda c, v: v['vision_range'] > 130, 'sees far (over 130)'),
    ('Oxy', lambda c, v: v['attack'] > 0, 'small spikes (attack up to 5)'),
    ('Rhizo', lambda c, v: v['roots'] > 4, 'big roots (roots over 4)'),
    ('Macro', lambda c, v: v['light'] > 45, 'gathers a lot of light (over 45)'),
    ('Titano', lambda c, v: v['mass'] > 20, 'a big body (mass over 20)'),
    ('Micro', lambda c, v: v['mass'] < 4, 'a tiny body (mass under 4)'),
)
PLAIN = 'Proto', 'nothing striking about its body'
# The end of a name is its way of life.
SUFFIXES = {
    'monas': 'lives mainly on light, but eats too',
    'phyton': 'lives on light, with roots',
    'phycus': 'lives on light, without roots',
    'bacter': 'soaks up broth',
    'saprus': 'lives on remains',
    'pristis': 'hunts, and breathes best in water',
    'raptor': 'hunts, and breathes well in air',
    'ichthys': 'grazes on plants, and breathes best in water',
    'therium': 'grazes on plants, and breathes well in air',
}
# The middle of a name lists its parts, as in 'flagellobranchiatus': part -> (stem, what it means).
ORGANS = {
    'flagellum': ('flagell', 'a flagellum'), 'fin': ('pinn', 'fins'), 'limb': ('ped', 'limbs'), 'claw': ('ungul', 'claws'),
    'gill': ('branchi', 'gills'), 'mouth': ('stom', 'a mouth'), 'filter': ('ethm', 'a filter'), 'spike': ('spin', 'spikes'), 'eye': ('ocul', 'eyes'),
    'antenna': ('antenn', 'antennae'), 'leaf': ('foli', 'leaves'), 'root': ('radic', 'roots'), 'wood': ('lign', 'wood'),
    'scales': ('squam', 'scales'), 'gland': ('glandul', 'glands'), 'armor': ('loric', 'armor'),
    'ear': ('aur', 'ears'), 'whisker': ('vibriss', 'whiskers'),
}
LEAFLESS = 'aphyll', 'no leaves of its own'
BARE = 'simplex', 'no other parts'
# Parts that the end of a name already tells of, so the middle leaves them out.
IMPLIED = {'monas': {'leaf'}, 'phycus': {'leaf'}, 'phyton': {'leaf', 'root'}}
# What every word in a name means, for the pages to explain.
WORDS = {
    'prefix': {word: meaning for word, _, meaning in (*PREFIXES, (PLAIN[0], None, PLAIN[1]))},
    'suffix': SUFFIXES,
    'organs': dict([*ORGANS.values(), LEAFLESS]),
    'bare': BARE,
}


def _limbs(creature):
    return body_plan(creature.parts)[KINDS.index('limb')]


def organs_word(kinds, suffix):
    """The middle of a name, for a body with these kinds of part and a name ending in `suffix`."""
    implied = IMPLIED.get(suffix, set())
    stems = [stem for kind, (stem, _) in ORGANS.items() if kind in kinds and kind not in implied]
    if 'leaf' in implied and 'leaf' not in kinds:   # born to plants, but without the leaves
        stems.append(LEAFLESS[0])
    return 'o'.join(stems) + 'atus' if stems else BARE[0]


def name(creature):
    """A mock-Latin name: its most striking feature with its way of life, then its parts.

    Color and markings are left out, as they vary within a species. The young are named for what they will be.
    """
    v = creature.adult
    water = v['breathe_water'] > v['breathe_air']
    prefix = next((word for word, fits, _ in PREFIXES if fits(creature, v)), PLAIN[0])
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
    organs = organs_word({part.kind for part in creature.parts}, suffix)
    return f'{prefix}{suffix} {organs}'


def meanings(species):
    """What a name says, as {'prefix', 'suffix' or 'organs': (word, meaning)}."""
    genus, organs = species.split(' ')
    suffix = _suffix(genus)
    words = {'prefix': genus.removesuffix(suffix), 'suffix': suffix}
    said = {part: (word, WORDS[part][word]) for part, word in words.items()}
    # Some stems have an o in them, so they are looked for rather than split off.
    found, rest = [], '' if organs == BARE[0] else organs.removesuffix('atus')
    while rest:
        stem = next(s for s in WORDS['organs'] if rest == s or rest.startswith(s + 'o'))
        found.append(WORDS['organs'][stem])
        rest = rest[len(stem) + 1:]
    said['organs'] = organs, ', '.join(found) or BARE[1]
    return said


def _suffix(genus):
    return next(word for word in SUFFIXES if genus.endswith(word))


class Species:
    """A run of one name down a family line: where it began, and in whose child."""
    __slots__ = ('name', 'born', 'generation', 'parent', 'before')

    def __init__(self, name, born, generation, parent, before):
        self.name = name
        self.born = born
        self.generation = generation
        self.parent = parent    # the Species it came from, or None
        self.before = before    # DNA of the parent whose child was the first of it, or None


def classify(creature, born, parent_line=None, parent_dna=None):
    """The Species of a newborn: its parent's, unless it was born with another name."""
    label, known = name(creature), parent_line and parent_line.species
    if known and known.name == label:
        return known
    return Species(label, born, creature.generation, known, parent_dna if known else None)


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
            'size': round(creature.size, 2),
            'genes': len(split(creature.dna)),
            'neurons': len(creature.nerves.neurons),
            'parts': parts_of(creature),
            'diet': diet(creature),
            'wiring': wiring(creature.nerves),
            'stats': {key: round(creature.adult[key], 2) for key in STATS},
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
        species = defaultdict(int)
        for creature in living:
            species[name(creature)] += 1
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
        return {'tick': tick, 'fossils': len(self.fossils), 'most': MAX_FOSSILS, 'species': species,
                'lineage': lineage(self.fossils), 'nodes': nodes}


def _hues(found, most=60):
    """The body colors of some fossils in degrees, oldest first, to show how they varied."""
    found = sorted(found, key=lambda n: (n['born'], n['id']))
    some = [found[i * len(found) // most] for i in range(most)] if len(found) > most else found
    return [round(decode(n['fossil']['dna'])[HUE] * 360) for n in some]


# What a fossil can be the first to show: (what a tag says, test on what is known of the fossil).
# The most telling come first, since a crowded page can't show every tag.
NEWS = (
    ('plants', lambda f: f['role'] == 'plant'),
    ('grazers', lambda f: f['role'] == 'grazer'),
    ('hunters', lambda f: f['role'] == 'hunter'),
    ('scavengers', lambda f: f['role'] == 'scavenger'),
    ('mixed feeders', lambda f: f['role'] == 'mixed'),
    ('on land', lambda f: f['found'] in ('dry ground', 'damp ground', 'rock')),
    ('amphibians', lambda f: f['name'].startswith('Amphi')),
    *((meaning.removeprefix('a '), lambda f, kind=kind: kind in f['parts']) for kind, (_, meaning) in ORGANS.items()),
    *((what, lambda f, trait=trait: f['stats'].get(trait, 0) > 0) for what, trait in (
        ('poison', 'poison'), ('antidote', 'antidote'), ('scent mask', 'masked'), ('scent lure', 'lure'), ('stink', 'stink'))),
    ('bluffers', lambda f: f['stats'].get('bitter', 0) > 0 and not f['stats']['poison']),
    ('evolved nerves', lambda f: bool(f.get('wiring'))),
    ('extra neuron', lambda f: f['neurons'] > 1),
)
RECORDS = (
    ('Biggest body', lambda f: f['stats']['mass']),
    ('Longest life', lambda f: f['died'] - f['born']),
    ('Most children', lambda f: f['children']),
    ('Most neurons', lambda f: f['neurons'] if f['neurons'] > 2 else 0),
)


def add_tags(tree):
    """Give the notable fossils 'tags', as [importance, text] with 0 the most important.

    What the oldest fossil already had is not news, so it is only tagged as the oldest.
    """
    fossils = sorted((n for n in tree['nodes'] if n['kind'] == 'fossil'), key=lambda n: (n['born'], n['id']))
    if not fossils:
        return tree
    tags = defaultdict(list)
    tags[fossils[0]['id']].append([0, 'Oldest fossil'])
    for rank, (what, shows) in enumerate(NEWS, 1):
        first = next((n for n in fossils if shows(n['fossil'])), None)
        if first and first is not fossils[0]:
            tags[first['id']].append([rank, f'First {what}'])
    for rank, (what, measure) in enumerate(RECORDS, len(NEWS) + 1):
        best = max(fossils, key=lambda n: measure(n['fossil']))
        if measure(best['fossil']):
            tags[best['id']].append([rank, what])
    return {**tree, 'nodes': [{**n, 'tags': tags[n['id']]} if n['id'] in tags else n for n in tree['nodes']]}


def lineage(fossils):
    """Where each species found came from, as {name: {'from', 'since', 'times'}}, given {Line: fossil}.

    `from` is the nearest species above it that was also found, or None. `since` is when it split off,
    and `times` how often the name evolved. This is the true history, which the fossils only hint at.
    """
    starts, seen = defaultdict(list), set()
    for line, fossil in fossils.items():
        kind = line.species
        if not kind or kind.name != fossil['name']:     # it came to live another way than it was born to
            kind = Species(fossil['name'], line.born, 0, kind, None)
        while kind and id(kind) not in seen:
            seen.add(id(kind))
            starts[kind.name].append(kind)
            kind = kind.parent
    found, history = {f['name'] for f in fossils.values()}, {}
    for label in found:
        first = min(starts[label], key=lambda kind: (kind.born, kind.parent is not None))
        above = first.parent
        while above and above.name not in found:
            above = above.parent
        history[label] = {'from': above.name if above else None, 'since': first.born,
                          'times': sum(k.parent is not None for k in starts[label]) + any(k.parent is None for k in starts[label])}
    return history


def _guess_lineage(tree):
    """What `lineage` would say, for runs saved without it. The unfound are taken to be what needs the fewest changes."""
    nodes = [n for n in tree['nodes'] if n['kind'] != 'life']       # parents come before their children
    age = {}
    for n in nodes:
        if n['kind'] == 'fossil':
            age[n['label']] = min(n['born'], age.get(n['label'], n['born']))
    votes, could = defaultdict(Counter), {}
    for n in reversed(nodes):
        tally = votes[n['id']]
        could[n['id']] = {n['label']} if n['kind'] == 'fossil' else {k for k, v in tally.items() if v == max(tally.values())}
        votes[n['parent']].update(could[n['id']])
    kind, history, changes = {}, {}, defaultdict(set)
    born = {n['id']: n['born'] for n in nodes}
    for n in nodes:
        above = kind.get(n['parent'])
        options = could[n['id']]
        if not options:
            continue
        label = kind[n['id']] = above if above in options else min(options, key=lambda name: (age[name], name))
        if label != above:
            changes[label].add(n['parent'])
            history.setdefault(label, {'from': above, 'since': born.get(n['parent'], 0)})
    return {label: {**h, 'times': len(changes[label])} for label, h in history.items()}


def by_species(tree):
    """The tree with all fossils of a name joined into one node, from the first of them to the last.

    Its parent is the species it came from. That one arose earlier, so no two can each come from the other.
    """
    nodes = {n['id']: n for n in tree['nodes']}
    groups = defaultdict(list)
    for node in tree['nodes']:
        if node['kind'] == 'fossil':
            groups[node['label']].append(node)
    history = tree['lineage'] if 'lineage' in tree else _guess_lineage(tree)

    def origin(node):
        while node['kind'] != 'origin':
            node = nodes[node['parent']]
        return node['id']

    joined = [n for n in tree['nodes'] if n['kind'] in ('life', 'origin')]
    for label, found in groups.items():
        first, last = min(found, key=lambda n: n['born']), max(found, key=lambda n: n['fossil']['died'])
        past = history[label]
        node = {'id': label, 'label': label, 'kind': 'species', 'parent': past['from'] or origin(first), 'born': first['born'],
                'last': last['fossil']['died'], 'finds': len(found), 'first': first['id'],
                'hues': _hues(found),
                'tags': sorted(tag for n in found for tag in n.get('tags', ())),
                'living': tree.get('species', {}).get(label, 0), 'fossil': first['fossil'], 'latest': last['fossil'],
                'arose': past['times']}
        if past['from']:
            # Of the species it came from, the find closest in time to the split.
            above = min(groups[past['from']], key=lambda n: abs(n['born'] - past['since']))
            node.update(branch=past['since'],
                        before={key: above['fossil'][key] for key in ('parts', 'stats', 'neurons', 'genes')})
        joined.append(node)
    return {**tree, 'nodes': joined}


def record(world):
    """All there is to save about a run: the fossil tree, and what really happened."""
    return {'settings': world.settings.as_dict(), **world.museum.tree(world.creatures, world.tick), 'truth': world.museum.chronicle.truth(world, name)}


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
    return _rename(json.loads(path.read_text(encoding='utf-8')))


def _rename(tree):
    """Bring runs saved when names ended in a color, or didn't tell of parts, up to date."""
    def full(name, parts):
        genus = name.split(' ')[0]
        return f'{genus} {organs_word(parts, _suffix(genus))}'

    for node in tree['nodes']:
        if node['kind'] == 'origin' and 'soaker' in node['label']:
            node['label'] = 'First broth feeders'
    old = [n for n in tree['nodes'] if n['kind'] == 'fossil' and n['label'].split(' ')[-1] in COLORS]
    for node in old:
        node['label'] = node['fossil']['name'] = full(node['label'], node['fossil']['parts'])
    if old:
        tree.pop('species', None)   # the living were counted under their old names
        for holders in tree.get('truth', {}).get('champions', {}).values():
            for holder in holders:
                holder['name'] = full(holder['name'], holder['parts'])
    return tree


def saved_runs():
    """Names of saved museums, newest first."""
    return sorted((p.stem for p in FOLDER.glob('*.json')), reverse=True)
