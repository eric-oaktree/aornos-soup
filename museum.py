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
from drawing import SHADES, decode, encode, svg
from genome import FIELDS, split
from mating import chance, likeness
from metabolism import TRAITS as METABOLIC

FOLDER = Path(__file__).with_name('museum')
MAX_FOSSILS = 2000
# Chance that a death leaves a fossil. Wet ground buries bodies before they rot, and
# animals are favored because plants outnumber them about twenty to one.
DRY_CHANCE = 0.0003
WET_CHANCE = 0.0012
ANIMAL_BONUS = 6
HUE = FIELDS.index('hue')
APART = 0.1             # chance of a child, per try, below which two creatures can't be one species
NAMES = 2               # raise this when names change, so that those in older runs are brought up to date
MIN_AGE = 60            # newborns that starve at once would fill the museum

STATS = ('mass', 'speed', 'swim', 'grip', 'breathe_air', 'breathe_water', 'attack', 'bite', 'digest_leaf',
         'digest_flesh', 'armor', 'light', 'roots', 'buried', 'height', 'scales', 'poison', 'antidote', 'bitter', 'fussy', 'masked', 'lure', 'stink', 'hearing', 'vision_range', 'vision_angle', 'smell_range', 'smell_sides', 'feels_current',
         *METABOLIC)
# Names once ended in a color, and runs saved then still do.
COLORS = ('ruber', 'aurantius', 'flavus', 'viridis', 'cyaneus', 'caeruleus', 'violaceus', 'roseus')


# A species comes in varieties, named for their color, one for each of SHADES.
# When animals of one body can no longer interbreed they are two species, and the newer has its first member's color as a third word.
VARIETIES = ('ruber', 'flavus', 'viridis', 'thalassinus', 'caeruleus', 'cyaneus', 'violaceus', 'roseus')


def variety(hue):
    """The variety that a color, from 0 to 1, makes a creature: (its name, the color in words)."""
    at = int(hue * len(VARIETIES)) % len(VARIETIES)
    return VARIETIES[at], SHADES[at]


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
    ('Lepido', lambda c, v: v['scales'] and v['sealed'] > 0.25, 'scales seal over a quarter of its skin'),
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
# The end of a name is what it could live by, going by its parts. What it really eats is left out, as that changes with what
# there is to eat, and the same animals would keep changing name.
SUFFIXES = {
    'monas': 'has leaves and a mouth',
    'phyton': 'has leaves and roots, but no mouth',
    'phycus': 'has leaves, but no roots or mouth',
    'ichthys': 'an animal with a mouth and fins, but no limbs',
    'therium': 'an animal with a mouth',
    'bacter': 'has no leaves or mouth',
}
# Names once told of diet. Those that ended so are changed when an old run is opened.
OLD_SUFFIXES = 'saprus', 'pristis', 'raptor'
# The middle of a name lists its parts, as in 'flagellobranchiatus': part -> (stem, what it means).
ORGANS = {
    'flagellum': ('flagell', 'a flagellum'), 'fin': ('pinn', 'fins'), 'limb': ('ped', 'limbs'), 'claw': ('ungul', 'claws'),
    'gill': ('branchi', 'gills'), 'mouth': ('stom', 'a mouth'), 'filter': ('ethm', 'a filter'), 'spike': ('spin', 'spikes'), 'eye': ('ocul', 'eyes'),
    'antenna': ('antenn', 'antennae'), 'leaf': ('foli', 'leaves'), 'root': ('radic', 'roots'), 'wood': ('lign', 'wood'),
    'scales': ('squam', 'scales'), 'gland': ('glandul', 'glands'), 'armor': ('loric', 'armor'),
    'ear': ('aur', 'ears'), 'whisker': ('vibriss', 'whiskers'), 'tentacle': ('tentacul', 'tentacles'),
    'threads': ('hyph', 'threads'), 'fruit': ('carp', 'fruit'), 'holdfast': ('hapt', 'a holdfast'),
}
LEAFLESS = 'aphyll', 'no leaves of its own'       # only in old names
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


def ending(kinds):
    """The end of the first word of a name, for a body with these kinds of part."""
    if 'leaf' in kinds:
        return 'monas' if 'mouth' in kinds else 'phyton' if 'root' in kinds else 'phycus'
    if 'mouth' not in kinds:
        return 'bacter'
    return 'ichthys' if 'fin' in kinds and 'limb' not in kinds else 'therium'


def compose(prefix, kinds):
    """The name of a body with these kinds of part, whose most striking feature is `prefix`."""
    suffix = ending(kinds)
    stems = [stem for kind, (stem, _) in ORGANS.items() if kind in kinds and kind not in IMPLIED.get(suffix, ())]
    return f"{prefix}{suffix} {'o'.join(stems) + 'atus' if stems else BARE[0]}"


def name(creature):
    """A mock-Latin name: its most striking feature with what it could live by, then its parts.

    It goes by the body alone. Color and markings are left out, as they vary within a species, and so is what it eats.
    The young are named for what they will be.
    """
    prefix = next((word for word, fits, _ in PREFIXES if fits(creature, creature.adult)), PLAIN[0])
    return compose(prefix, {part.kind for part in creature.parts})


def body_of(species):
    """The name without the word that tells it from others of the same body."""
    return ' '.join(species.split(' ')[:2])


def called(creature):
    """The name of a creature's species, or of its body if it has never lived in a world."""
    line = getattr(creature, 'line', None)
    kind = line and line.species
    return kind.name if kind else name(creature)


def modern(species):
    """The name that a species from an older run would have now, which is the same one if it is up to date."""
    genus, organs = species.split(' ')
    suffix, stems = _suffix(genus), _stems(organs)
    kinds = {kind for kind, (stem, _) in ORGANS.items() if stem in stems}
    kinds |= IMPLIED.get(suffix, set()) - ({'leaf'} if LEAFLESS[0] in stems else set())
    return compose(genus.removesuffix(suffix), kinds)


def meanings(species):
    """What a name says, as {'prefix', 'suffix' or 'organs': (word, meaning)}."""
    genus, organs = species.split(' ')[:2]
    suffix = _suffix(genus)
    words = {'prefix': genus.removesuffix(suffix), 'suffix': suffix}
    said = {part: (word, WORDS[part][word]) for part, word in words.items()}
    said['organs'] = organs, ', '.join(WORDS['organs'][stem] for stem in _stems(organs)) or BARE[1]
    return said


def _stems(organs):
    """The stems in the middle of a name. Some have an o in them, so they are looked for rather than split off."""
    found, rest = [], '' if organs == BARE[0] else organs.removesuffix('atus')
    while rest:
        found.append(next(s for s in WORDS['organs'] if rest == s or rest.startswith(s + 'o')))
        rest = rest[len(found[-1]) + 1:]
    return found


def _suffix(genus):
    return next(word for word in (*SUFFIXES, *OLD_SUFFIXES) if genus.endswith(word))


class Species:
    """A run of one name down a family line: where it began, and in whose child."""
    __slots__ = ('name', 'born', 'generation', 'parent', 'before')

    def __init__(self, name, born, generation, parent, before):
        self.name = name
        self.born = born
        self.generation = generation
        self.parent = parent    # the Species it came from, or None
        self.before = before    # DNA of the parent whose child was the first of it, or None


def cause_of_death(creature, depth):
    if creature.energy <= 0:
        return 'starved'
    if creature.health <= 0:
        killer = creature.attacker or creature.bitten_by
        if killer:
            return f'killed by {called(killer)}'
        if creature.choking > 0.1:
            return 'drowned' if depth else 'suffocated on land'
        return 'died of its wounds'
    return 'old age'


class Museum:
    def __init__(self, rng):
        self.rng = rng
        self.fossils = {}   # Line -> what is known about the fossil
        self.chronicle = Chronicle()
        self.types = {}     # body -> {name of a species with it: DNA of its first member, which all others are held against}

    def classify(self, creature, born, parent_line=None, parent_dna=None):
        """The Species of a newborn: its parent's, unless its body is another or it couldn't breed with the first of them.

        If not its parent's, it may still be one that is known already, and has evolved again.
        """
        body, known = name(creature), parent_line and parent_line.species
        types = self.types.setdefault(body, {})

        def fits(label):
            return chance(likeness(creature.dna, types[label]))

        same = known and body_of(known.name) == body
        if same:
            types.setdefault(known.name, creature.dna)      # an older save doesn't tell who was first
            if fits(known.name) >= APART:
                return known
        label = max((other for other in types if not same or other != known.name), key=fits, default=None)
        if label is None or fits(label) < APART:
            label = body
            if types:
                color, n = variety(creature.hue)[0], 1
                label = f'{body} {color}'
                while label in types:
                    n += 1
                    label = f'{body} {color}-{n}'
            types[label] = creature.dna
        return Species(label, born, creature.generation, known, parent_dna if known else None)

    def forget(self, living):
        """Drop the types of species that have died out and left no fossils, so a long run stays small."""
        kept = {called(c) for c in living} | {f['name'] for f in self.fossils.values()}
        self.types = {body: left for body, types in self.types.items()
                      if (left := {label: dna for label, dna in types.items() if label in kept})}

    def consider(self, creature, tick, depth, rock, moisture):
        """Give a dead creature its chance to become a fossil."""
        if creature.age < MIN_AGE:
            return
        self.chronicle.consider(creature, tick, called)
        chance = DRY_CHANCE + (WET_CHANCE - DRY_CHANCE) * moisture
        if not creature.lives_on_light:
            chance *= ANIMAL_BONUS
        if self.rng.random() >= chance:
            return
        if len(self.fossils) >= MAX_FOSSILS:    # the oldest rocks wear away unevenly
            del self.fossils[self.rng.choice(list(self.fossils))]
        self.fossils[creature.line] = {
            'name': called(creature),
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
            species[called(creature)] += 1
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
        return {'names': NAMES, 'tick': tick, 'fossils': len(self.fossils), 'most': MAX_FOSSILS, 'species': species,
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
    ('fruit eaters', lambda f: f['role'] == 'fruiter'),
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
    and `times` how often it evolved from another body. Splitting off from others of its body counts as once, however many
    of the young were born across the line. This is the true history, which the fossils only hint at.
    """
    starts, seen = defaultdict(list), set()
    for line, fossil in fossils.items():
        kind = line.species or Species(fossil['name'], line.born, 0, None, None)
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
                          'times': len({None if not k.parent else 'split' if body_of(k.parent.name) == body_of(label) else id(k)
                                        for k in starts[label]})}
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
            changes[label].add('split' if above and body_of(above) == body_of(label) else n['parent'])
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
                'hues': (hues := _hues(found)),
                'varieties': [seen for seen, _ in Counter(variety(hue / 360) for hue in hues).most_common()],       # the usual one first
                'roles': Counter(n['fossil']['role'] for n in found).most_common(),      # what they lived on, which varies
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
    return {'settings': world.settings.as_dict(), **world.museum.tree(world.creatures, world.tick), 'truth': world.museum.chronicle.truth(world, called)}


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
    """Bring runs up to date that were saved when names ended in a color, didn't tell of parts, or told of diet."""
    def renew(holder, name):
        genus, organs = name.split(' ', 1)
        if organs.split(' ')[-1] in COLORS:
            return compose(genus.removesuffix(_suffix(genus)), holder['parts'])
        return modern(name)

    if tree.get('names') == NAMES:
        return tree
    changed = False
    for node in tree['nodes']:
        if node['kind'] == 'origin' and 'soaker' in node['label']:
            node['label'] = 'First broth feeders'
        if node['kind'] == 'fossil':
            label = renew(node['fossil'], node['label'])
            changed |= label != node['label']
            node['label'] = node['fossil']['name'] = label
    if not changed:
        return tree
    tree.pop('lineage', None)       # it tells of names that are gone, so the fossils have to do
    counts = Counter()
    for name, count in tree.pop('species', {}).items():
        if name.split(' ')[-1] in COLORS:       # their parts aren't known
            break
        counts[modern(name)] += count
    else:
        if counts:
            tree['species'] = dict(counts)
    for holders in tree.get('truth', {}).get('champions', {}).values():
        for holder in holders:
            holder['name'] = renew(holder, holder['name'])
    return tree


def saved_runs():
    """Names of saved museums, newest first."""
    return sorted((p.stem for p in FOLDER.glob('*.json')), reverse=True)
