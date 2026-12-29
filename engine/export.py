"""Carry the rules over from Python while it is still where they are changed.

    uv run engine/export.py                  numbers into rules.json and src/rules.rs, and examples for the tests
    uv run engine/export.py SAVE.json.gz...  the same, with creatures from saved worlds among the examples

Run it after any change to the Python rules. If the logic changed too, a Rust test fails until it has been ported.
"""
import ast
import io
import json
import math
import random
import sys
import tokenize
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))
if sys.platform == 'darwin' and sys.implementation.name == 'pypy':
    import pypyjit
    pypyjit.set_param('off')    # it gets numbers wrong there: see trace.py
math.hypot = lambda x, y: math.sqrt(x * x + y * y)      # as in trace.py. The map of parts already uses it while it is imported
import body
import chronicle
import creatures
import genome
import mating
import metabolism
import museum
import nerves
import partmap
import settings
import terrain
import world
from creatures import Creature

MODULES = partmap, genome, body, metabolism, nerves, mating, creatures, museum, terrain, world, chronicle
ONLY_FOR_OLD_SAVES = {'OLD_SIZE'}
N = len(body.KINDS)
# Tables of numbers, each in the order of the Rust list that goes with it: (type, numbers, what they are).
TABLES = {
    partmap: {'REGIONS': (f'[[f64; 5]; {N}]', list(partmap.REGIONS.values()),
                          'The region of each of `REGION_ORDER`: its site across and up, its weight, and its middle across and up.')},
    genome: {'STRUCTURAL_RATES': ('[f64; 4]', list(genome.STRUCTURAL_RATES.values()),
                                  'Chance per offspring that a run of genes is duplicated, deleted or moved, or that a new gene is inserted.')},
    body: {
        'SIZES': (f'[[f64; 4]; {N}]', [body.SIZES[k] for k in body.KINDS], 'Least and most length, then width, of each of `KINDS`.'),
        'DENSITY': (f'[f64; {N}]', [body.DENSITY[k] for k in body.KINDS], 'How heavy each of `KINDS` is for its size.'),
        'UPKEEP': (f'[f64; {N}]', [body.UPKEEP[k] for k in body.KINDS], 'Energy each of `KINDS` uses per unit of mass, just to stay alive.'),
        'SIDES': (f'[Vec<(usize, f64)>; {len(body.SIDES)}]', [[[body.KINDS.index(k), share] for k, share in side.items()] for side in body.SIDES.values()],
                  'What parts do besides their main job: for each of `SIDES`, which of `KINDS`, and how well compared with the part made for it.'),
        'SECRETIONS': ('[f64; 6]', list(body.SECRETIONS.values()), 'What each of `SECRETIONS` costs, compared with poison.'),
        'MARKINGS': ('[f64; 6]', [limit for limit, _ in body.MARKINGS], 'A root trunk has the first of `MARKINGS` whose limit is above its value.'),
    },
    terrain: {
        'BLOOM_SIZES': ('[f64; 2]', terrain.BLOOM_SIZES, 'Least and most radius of a poison bloom.'),
        'POOL_SIZES': ('[f64; 2]', terrain.POOL_SIZES, 'Least and most radius of a poison pool.'),
        'BLOOM_LASTS': ('[f64; 2]', terrain.BLOOM_LASTS, 'Least and most ticks from when a bloom appears until it is gone.'),
    },
}

STARTERS = {
    'SOAKER': 'The simplest thing that can live, and the ancestor of everything: a speck with a filter, a gill and a flagellum.',
    'FIRST_CELLS': 'The same, with the mind of a simple animal, and a metabolism that is ordinary in every way, but free to change.',
    'GERM': 'The same speck with a leaf for its filter.', 'FIRST_LEAF': 'All it takes to turn one into the other.',
    'PLANT': 'A plain land plant.', 'WATER_PLANT': 'It needs no roots.', 'ANCESTOR': 'A plain grazer on legs.',
    'FISH': 'The same animal for water.', 'HUNTER': 'It has long legs, far-seeing eyes, narrow jaws and spikes.',
}


def numbers(module):
    """[(name, value, comment)] for every plain number that a module names, with what the source says about it."""
    source = Path(module.__file__).read_text(encoding='utf-8')
    comments = {t.start[0]: (t.start[1], t.string.lstrip('# ').rstrip()) for t in tokenize.generate_tokens(io.StringIO(source).readline)
                if t.type == tokenize.COMMENT}
    found, lines, used = [], source.splitlines(), set()
    for node in ast.parse(source).body:
        if not isinstance(node, ast.Assign):
            continue
        names = [n.id for target in node.targets for n in ast.walk(target) if isinstance(n, ast.Name)]
        if any(word in ast.unparse(node.value) for word in ('index(', 'len(')):
            continue        # it follows from a list, which Rust has too
        names = [n for n in names if not n.startswith('_') and n not in ONLY_FOR_OLD_SAVES and type(getattr(module, n)) in (int, float)]
        if not names:
            continue
        above, row = [], node.lineno - 1
        while row in comments and comments[row][0] == 0 and row not in used:
            above.insert(0, comments[row][1])
            row -= 1
        said = [comments[row][1] for row in range(node.lineno, node.end_lineno + 1) if row in comments]
        row = node.end_lineno + 1
        while said and row in comments and lines[row - 1].lstrip().startswith('#') and (comments[row][0] or comments[row][1][:1].islower()):
            said.append(comments[row][1])
            used.add(row)
            row += 1
        found += [(name, getattr(module, name), ' '.join(above + said)) for name in names]
    return found


def write_rules():
    values, code = {}, [
        '//! Every number in the rules. Written by `export.py` from the Python source, so change it there and not here.',
        'use serde::{Deserialize, Serialize};', '',
        '/// The rules. They can be changed for one world, so they are passed around instead of being built in.',
        '#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]', '#[serde(deny_unknown_fields)]', 'pub struct Rules {']
    code += [f'    pub {m.__name__}: {m.__name__.title()},' for m in MODULES] + ['    pub starters: Starters,', '    pub usual: crate::settings::Settings,',
             '    /// Worked out from `partmap`.', '    #[serde(skip)]', '    pub map: crate::partmap::Map,', '}']
    for m in MODULES:
        plain = numbers(m)
        tables = TABLES.get(m, {})
        values[m.__name__] = {name: value for name, value, _ in plain} | {name: value for name, (_, value, _) in tables.items()}
        code += ['', '#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]',
                 '#[serde(deny_unknown_fields, rename_all = "SCREAMING_SNAKE_CASE")]', f'pub struct {m.__name__.title()} {{']
        for name, kind, about in [*((n, 'f64', a) for n, _, a in plain), *((n, k, a) for n, (k, _, a) in tables.items())]:
            code += [f'    /// {about[:1].upper()}{about[1:]}'] if about else []
            code.append(f'    pub {name.lower()}: {kind},')
        code.append('}')
    values['starters'] = {name: world.ORIGINS[0][0] if name == 'FIRST_CELLS' else getattr(creatures, name) for name in STARTERS}
    values['usual'] = settings.Settings(seed=0).as_dict()
    code += ['', '/// DNA to begin a world with, as flat lists.', '#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]',
             '#[serde(deny_unknown_fields, rename_all = "SCREAMING_SNAKE_CASE")]', 'pub struct Starters {']
    code += [line for name, about in STARTERS.items() for line in (f'    /// {about}', f'    pub {name.lower()}: Vec<f64>,')] + ['}']
    (HERE / 'rules.json').write_text(json.dumps(values, indent=1) + '\n')
    (HERE / 'src/rules.rs').write_text('\n'.join(code) + '\n', encoding='utf-8')


class Tape(random.Random):
    """Dice that keep a list of every roll, for Rust to roll the same. Everything is worked out from `random`."""
    def __init__(self, seed):
        super().__init__(seed)
        self.rolls = []

    def random(self):
        self.rolls.append(super().random())
        return self.rolls[-1]

    def gauss(self, mu=0.0, sigma=1.0):
        return mu + sigma * (self.random() * 6 - 3)     # not a bell curve, but as wide as one

    def randrange(self, start, stop=None):
        return int(self.random() * start) if stop is None else start + int(self.random() * (stop - start))

    def randint(self, a, b):
        return self.randrange(a, b + 1)

    def uniform(self, a, b):
        return a + (b - a) * self.random()

    def choice(self, options):
        return options[self.randrange(len(options))]


def runs(row):
    """[[value, how many times in a row]]"""
    found = []
    for value in row:
        if found and found[-1][0] == value:
            found[-1][1] += 1
        else:
            found.append([value, 1])
    return found


BORN = ('spacing', 'seed_range', 'years', 'longevity', 'appetite', 'thirst', 'tiny', 'adult_cost', 'breed_at', 'can_act', 'simple',
        'camouflaged', 'dazzles', 'hue', 'color')
SIZED = 'scale', 'radius', 'build_cost', 'upkeep', 'leaf_upkeep', 'is_plant', 'grown'


def sized(dna, size):
    c = Creature(list(dna), size=size)
    return {'size': size, 'vitals': c.vitals, **{name: getattr(c, name) for name in SIZED},
            'layout': [v for lines in (c.mouths, c.stings, c.threads) for line in lines for v in line] + [c.span],
            'sight': c.sight and [runs(row) for row in c.sight]}


def creature(dna, rng):
    c = Creature(list(dna))
    n = c.nerves
    thoughts = []
    for _ in range(3):
        senses = [rng.uniform(-1, 1) for _ in nerves.SENSES]
        thoughts.append({'senses': senses, 'actions': [float(a) for a in n.think(senses)], 'state': n.state})
    return {
        'dna': dna,
        'parts': [[body.KINDS.index(p.kind), p.x, p.y, p.angle, p.length, p.width, p.hue, p.side, p.gene, p.marking] for p in c.parts],
        'plan': c.plan, 'born': {name: getattr(c, name) for name in BORN}, 'marking': c.marking,
        'sizes': [sized(dna, size) for size in (1.0, c.metabolism['birth_size'], rng.uniform(0.3, 1))],
        'mutability': genome.mutability(dna), 'name': museum.name(c), 'variety': museum.variety(c.hue)[0],
        'neurons': sorted([slot, bias, list(nerves.ACTIVATIONS).index(kind)] for slot, (bias, kind) in n.neurons.items()),
        'wires': n.wires, 'cost': n.cost, 'bites': n.bites, 'touches': n.touches, 'steers': n.steers, 'thoughts': thoughts}


def family(rng, start, number):
    """DNA of a line of descent, each the child of the last."""
    dna, line = list(start), []
    for _ in range(number):
        dna = nerves.inherit(dna, rng, 1.5, rng.random() < 0.2)
        line.append(dna)
    return line


def pool(rng, worlds):
    """Many sorts of DNA: made by hand, at random, by long descent and, if there are any saves to look in, by real evolution."""
    made = [creatures.ANCESTOR, creatures.FISH, creatures.HUNTER, creatures.PLANT, creatures.WATER_PLANT, creatures.GERM, creatures.SOAKER,
            creatures.SOAKER + metabolism.metabolism(), creatures.ANCESTOR + metabolism.metabolism(metabolic_pace=0.9, birth_size=0.1, dormancy=0.8)]
    found = [list(dna) for dna in made]
    big = {'attach': 0.1, 'length': 0.99, 'width': 0.99, 'repeat': 0.99}
    found += [creatures.SOAKER + genome.gene(part=part, **big) for part in ('eye', 'leaf')]       # names that few get by chance
    found += [genome.random_dna(rng, n) for n in (1, 2, 3, 5, 8, 13, 21, 40, 80) for _ in range(20)]
    for start in made:
        found += family(rng, start, 40)
    if worlds:
        import saves
        for path in map(Path, worlds):
            saves.FOLDER = path.resolve().parent
            alive = saves.load(path.name.removesuffix(saves.ENDING)).creatures
            found += [c.dna for c in rng.sample(alive, min(300, len(alive)))]
    return found


def rare(rng):
    """DNA for cases that hardly ever come up by chance."""
    start, wire = creatures.SOAKER, nerves.wire
    eye = genome.gene(part='eye', attach=0.1, position=0.5, angle=0.6)
    antenna = genome.gene(part='antenna', attach=0.1, position=0.5, angle=0.6)
    x, y = partmap.enter(partmap.middle('mouth'), partmap.middle('tentacle'))
    nearly_mouth = genome.gene(kind=x, across=y, attach=0.1, position=0.95)
    anything = [wire(rng.choice(nerves.SENSES), rng.choice(nerves.ACTIONS), rng.uniform(-4, 4)) for _ in range(80)]
    return [
        start + eye + wire('still side', 'turn', -2.0) + nearly_mouth,      # an eye that turns it away, and soon jaws
        start + antenna + wire('smell side', 'turn', 2.0),                  # one antenna, and a wire that needs two
        *(start + genome.join(anything[:n - 4]) for n in (77, 78, 79, 80)),     # hardly any room left
        genome.gene(kind=0.05, attach=0.9) + start[genome.GENE_SIZE:],     # a root that would be a nerve anywhere else
        *[genome.gene(part='limb', attach=0.99) * 3] * 8,       # copies of the root, which it may come to stand among
    ]


def births(rng, dnas):
    """Children, with the dice that made them. Half of the parents are kin, as most are in a world."""
    found = []
    odd = rare(rng) * 100
    for i in range(1500 + len(odd)):
        tape = Tape(i)
        mine = rng.choice(dnas) if i < 1500 else odd[i - 1500]
        theirs = mine if i >= 1500 else nerves.inherit(mine, rng, 2.0) if i % 2 else rng.choice(dnas)
        rate, stressed = rng.choice((0.3, 0.45, 1.0, 2.0)), rng.random() < 0.3
        mixed = mating.mix(mine, theirs, tape)
        child = nerves.inherit(mixed, tape, rate, stressed)
        wired = nerves.first_wires(child, tape, 3)
        found.append({'mine': mine, 'theirs': theirs, 'rate': rate, 'stressed': stressed, 'likeness': mating.likeness(mine, theirs),
                      'chance': mating.chance(mating.likeness(mine, theirs)), 'mixed': mixed, 'child': child, 'wired': wired, 'rolls': tape.rolls})
    return found


def naming(rng):
    """Families splitting into species: whose child each is, and what the museum calls it."""
    m, found, lines, dnas = museum.Museum(random.Random(1)), [], [], []
    # Two species with the same body, and then one that is just as like either.
    wires = [nerves.wire(sense, action, 1.0) for sense in nerves.SENSES[:10] for action in ('turn', 'go')]
    for mine in (wires[:10], wires[10:], wires[5:15]):
        dna = creatures.SOAKER + genome.join(mine)
        lines.append(museum.Line(0, None, 0, 'even'))
        lines[-1].species = m.classify(Creature(dna), 0)
        found.append({'dna': dna, 'parent': None, 'species': lines[-1].species.name})
        dnas.append(dna)
    for start in (creatures.SOAKER, creatures.PLANT, creatures.ANCESTOR):
        for i in range(250):
            near = [k for k in range(len(lines)) if lines[k].origin == str(start[:genome.GENE_SIZE])][-30:]
            parent = rng.choice(near) if near else None
            dna = nerves.inherit(dnas[parent], rng, 1.0) if near else list(start)
            c = Creature(dna)
            line = museum.Line(c.id, None if parent is None else lines[parent], i, str(start[:genome.GENE_SIZE]))
            line.species = m.classify(c, i, line.parent, None if parent is None else dnas[parent])
            c.line = line
            found.append({'dna': dna, 'parent': parent, 'species': line.species.name})
            lines.append(line)
            dnas.append(dna)
            if len(lines) % 100 == 0:       # most species die out, and are forgotten
                keep = rng.sample(range(len(lines)), 20)
                living = []
                for k in keep:
                    c = Creature(dnas[k])
                    c.line = lines[k]
                    living.append(c)
                m.forget(living)
                found[-1]['kept'] = sorted({lines[k].species.name for k in keep})
    return found


def write_examples(worlds):
    rng = random.Random(20)
    dnas = pool(rng, worlds)
    lists = {
        'fields': genome.FIELDS, 'kinds': body.KINDS, 'region_order': list(partmap.REGIONS), 'sides': list(body.SIDES), 'secretions': list(body.SECRETIONS),
        'markings': [marking for _, marking in body.MARKINGS], 'senses': nerves.SENSES, 'actions': nerves.ACTIONS,
        'activations': list(nerves.ACTIVATIONS), 'innate': nerves.INNATE, 'feels': {organ: list(f) for organ, f in nerves.FEELS.items()},
        'prefixes': [word for word, *_ in museum.PREFIXES], 'organs': {kind: stem for kind, (stem, _) in museum.ORGANS.items()},
        'varieties': museum.VARIETIES}
    examples = {'lists': lists, 'creatures': [creature(dna, rng) for dna in dnas], 'births': births(rng, dnas), 'naming': naming(rng)}
    path = HERE / 'tests/examples.json'
    path.write_text(json.dumps(examples))
    print(f"{len(dnas)} creatures, {len(examples['births'])} births and {len(examples['naming'])} names, {path.stat().st_size / 1e6:.0f} MB")


if __name__ == '__main__':
    write_rules()
    write_examples(sys.argv[1:])
