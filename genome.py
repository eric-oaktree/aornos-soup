"""DNA: a flat, variable-length list of floats in [0, 1).

It is read GENE_SIZE values at a time. Each gene adds one kind of body part (see
body.py for what the values mean). Every possible list is a valid creature, so
mutation never has to check its work.
"""
import math
import random

from partmap import LEFT, enter, middle, outermost, part_at, wrap

# The meaning of each slot in a gene. A body part's place on the map of parts goes by its kind and across (see partmap.py).
FIELDS = ('kind', 'attach', 'position', 'angle', 'length', 'width', 'mirror', 'repeat', 'hue', 'across')
GENE_SIZE = len(FIELDS)
MAX_GENES = 80

# These are circular, so 0.99 and 0.01 are neighbours.
WRAPPING = {FIELDS.index('angle'), FIELDS.index('hue')}

POINT_RATE = 0.10       # chance for each value to be nudged
POINT_SIZE = 0.08       # standard deviation of a nudge
RESET_RATE = 0.005      # chance for each value to be replaced outright
DRIFT_RATE, DRIFT_SIZE = 0.4, 0.05       # the same for each step on the map of parts, where nothing is ever moved outright
# Chance per offspring. Duplicate and delete both act on runs of 1-3 genes, and the
# rates are set so gains and losses roughly cancel; otherwise DNA bloats to the
# maximum length even when longer DNA is no use.
STRUCTURAL_RATES = {
    'duplicate': 0.12,
    'delete': 0.145,
    'move': 0.05,
    'insert': 0.05,
}

# Genes whose 'kind' is below this build the nervous system instead of the body.
NERVE_BELOW = 1 / 12
# And those from there to here set how the body runs instead of adding to it (see metabolism.py).
METABOLISM_BELOW = LEFT
# In a nerve gene these values say what is plugged into what. Any nudge there replugs a
# wire at random instead of adjusting it, so they change less often than the rest, as do
# whole nerve genes. Without this almost half of all children are born with a miswired
# brain, and wiring decays faster than selection can repair them.
WIRING = {FIELDS.index('kind'), FIELDS.index('attach'), FIELDS.index('position')}
WIRING_KIND = {FIELDS.index('kind')}
_PLACE = FIELDS.index('kind'), FIELDS.index('across')
WIRING_RATE = 0.1
NERVE_RUN_RATE = 0.3

_BELOW_ONE = 1 - 1e-9


def gene(part=None, **values):
    """Build one gene by field name; anything left out is 0.5. A named part is of full size."""
    if part:
        values.update(zip(('kind', 'across'), middle(part)))
    unknown = set(values) - set(FIELDS)
    if unknown:
        raise ValueError(f'unknown gene fields: {sorted(unknown)}')
    return [values.get(field, 0.5) for field in FIELDS]


def split(dna):
    """Cut DNA into genes. A leftover partial gene at the end is ignored."""
    usable = len(dna) - len(dna) % GENE_SIZE
    return [list(dna[i:i + GENE_SIZE]) for i in range(0, usable, GENE_SIZE)]


def join(genes):
    return [value for g in genes for value in g]


def random_dna(rng=random, genes=6):
    return [rng.random() for _ in range(genes * GENE_SIZE)]


def mutability(dna):
    """How fast this lineage mutates, from 1/4 to 4 times normal.

    Read from the root gene's 'attach' value, which means nothing for a root. It is
    inherited and mutates like everything else, so mutation rates evolve too.
    """
    return 4 ** (2 * dna[FIELDS.index('attach')] - 1) if len(dna) >= GENE_SIZE else 1.0


def is_nerve(gene_values):
    return gene_values[0] < NERVE_BELOW


def is_metabolism(gene_values):
    return NERVE_BELOW <= gene_values[0] < METABOLISM_BELOW


def is_part(gene_values):
    """Whether a gene makes a body part. The first in DNA is the root trunk, whatever its values."""
    return gene_values[0] >= METABOLISM_BELOW


def _sort(gene_values):
    return is_nerve(gene_values), is_metabolism(gene_values)


def place(gene_values):
    """Where a gene is on the map of parts."""
    return tuple(gene_values[slot] for slot in _PLACE)


def _put(gene_values, spot):
    for slot, value in zip(_PLACE, spot):
        gene_values[slot] = value


def _nudge(value, slot, rng):
    value += rng.gauss(0, POINT_SIZE)
    if slot in WRAPPING:
        value %= 1
    elif value < 0:
        value = -value
    elif value >= 1:
        value = 2 - value
    return min(max(value, 0.0), _BELOW_ONE)


def _pick_run(genes, rng):
    """A run of 1-3 neighbouring genes, so a limb can be copied with its claw."""
    size = min(rng.randint(1, 3), len(genes))
    start = rng.randrange(len(genes) - size + 1)
    return start, start + size


def _spared(genes, start, end, rng):
    """Whether a run is left alone for holding nerve or metabolism genes. The first gene is never either."""
    return any(g[0] < METABOLISM_BELOW for g in genes[max(start, 1):end]) and rng.random() >= NERVE_RUN_RATE


def _new_gene(rng):
    g = random_dna(rng, 1)
    if is_part(g):
        _put(g, outermost(*place(g)))
    return g


FRONT = 0.75            # how often a new mouth starts out at the front, where most animals have theirs. Mutation can still move it


def _face_forward(g, rng):
    """Put a new mouth at the front end of what it grows on, pointing ahead."""
    if part_at(*place(g)) == 'mouth' and rng.random() < FRONT:
        g[FIELDS.index('position')] = rng.uniform(0.85, 1.0)
        g[FIELDS.index('angle')] = rng.uniform(0.45, 0.55)


def mutate(dna, rng=random, rate=1.0):
    """Return a mutated copy; `rate` scales every chance. The parent's DNA is not changed."""
    genes = split(dna)
    root = genes[:1]
    rate *= mutability(dna)

    if genes and rng.random() < STRUCTURAL_RATES['duplicate'] * rate:
        start, end = _pick_run(genes, rng)
        if not _spared(genes, start, end, rng):
            genes[end:end] = [list(g) for g in genes[start:end]]
    if len(genes) > 1 and rng.random() < STRUCTURAL_RATES['delete'] * rate:
        start, end = _pick_run(genes, rng)
        if not _spared(genes, start, end, rng):
            del genes[start:end]
        genes = genes or split(dna)[:1]  # never delete everything
    if len(genes) > 1 and rng.random() < STRUCTURAL_RATES['move'] * rate:
        moved = genes.pop(rng.randrange(len(genes)))
        genes.insert(rng.randrange(len(genes) + 1), moved)
    fresh = []      # parts that start at a border, and stay there for now
    if rng.random() < STRUCTURAL_RATES['insert'] * rate:
        fresh.append(_new_gene(rng))
        genes.insert(rng.randrange(len(genes) + 1), fresh[0])
    del genes[MAX_GENES:]
    for g in genes[1:]:
        if [g] == root and is_part(g):      # its place meant something else until now
            _put(g, outermost(*place(g)))
            fresh.append(g)

    for i, g in enumerate(genes):
        part, old, sort = i and is_part(g), place(g), _sort(g)
        # A metabolism gene has only its kind protected, as every other value of it is a trait.
        steady = () if not i else WIRING if is_nerve(g) else WIRING_KIND if is_metabolism(g) else ()
        for slot in range(GENE_SIZE):
            roll = rng.random() / (rate * WIRING_RATE if slot in steady else rate)
            if part and slot in _PLACE:
                if roll < DRIFT_RATE and not any(g is one for one in fresh):
                    g[slot] += rng.gauss(0, DRIFT_SIZE)     # the map has no edges, so this can go over one
            elif roll < RESET_RATE:
                g[slot] = rng.random()
            elif roll < RESET_RATE + POINT_RATE:
                g[slot] = _nudge(g[slot], slot, rng)
        if part:
            _put(g, wrap(*place(g)))
        elif i and _sort(g) != sort:
            g[_PLACE[0]] = old[0]       # nerves, metabolism and body parts never turn into one another
        if part and part_at(*place(g)) != part_at(*old):
            _put(g, enter(old, place(g)))       # a new kind of part starts from next to nothing
            _face_forward(g, rng)
        elif part and any(g is one for one in fresh):
            _face_forward(g, rng)
    return join(genes)


# DNA from before there was a map had 9 values to a gene, and its body parts in a line by kind: each up to the limit here.
OLD_SIZE = 9
OLD_LINE = (
    (1 / 6, 'trunk'), (0.265, 'limb'), (0.285, 'flagellum'), (0.297, 'whisker'), (1 / 3, 'fin'), (0.38, 'claw'), (0.5, 'spike'),
    (0.53, 'filter'), (0.62, 'mouth'), (2 / 3, 'gill'), (0.75, 'eye'), (0.78, 'ear'), (0.815, 'antenna'), (0.84, 'scales'),
    (0.863, 'armor'), (0.885, 'wood'), (11 / 12, 'root'), (0.965, 'leaf'), (math.inf, 'gland'))


def modern(dna):
    """DNA from before there was a map of parts, as it is written now. It grows the same body."""
    genes = [[*dna[i:i + OLD_SIZE], 0.5] for i in range(0, len(dna) - len(dna) % OLD_SIZE, OLD_SIZE)]
    for g in genes[1:]:
        if is_part(g):
            _put(g, middle(next(kind for limit, kind in OLD_LINE if g[0] < limit)))
    return join(genes)
