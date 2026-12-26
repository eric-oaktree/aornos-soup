"""DNA: a flat, variable-length list of floats in [0, 1).

It is read GENE_SIZE values at a time. Each gene adds one kind of body part (see
body.py for what the values mean). Every possible list is a valid creature, so
mutation never has to check its work.
"""
import random

# The meaning of each slot in a gene.
FIELDS = ('kind', 'attach', 'position', 'angle', 'length', 'width', 'mirror', 'repeat', 'hue')
GENE_SIZE = len(FIELDS)
MAX_GENES = 80

# These are circular, so 0.99 and 0.01 are neighbours.
WRAPPING = {FIELDS.index('angle'), FIELDS.index('hue')}

POINT_RATE = 0.10       # chance for each value to be nudged
POINT_SIZE = 0.08       # standard deviation of a nudge
RESET_RATE = 0.005      # chance for each value to be replaced outright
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
METABOLISM_BELOW = 0.1
# In a nerve gene these values say what is plugged into what. Any nudge there replugs a
# wire at random instead of adjusting it, so they change less often than the rest, as do
# whole nerve genes. Without this almost half of all children are born with a miswired
# brain, and wiring decays faster than selection can repair them.
WIRING = {FIELDS.index('kind'), FIELDS.index('attach'), FIELDS.index('position')}
WIRING_KIND = {FIELDS.index('kind')}
WIRING_RATE = 0.1
NERVE_RUN_RATE = 0.3

_BELOW_ONE = 1 - 1e-9


def gene(**values):
    """Build one gene by field name; anything left out is 0.5."""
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


def mutate(dna, rng=random, rate=1.0):
    """Return a mutated copy; `rate` scales every chance. The parent's DNA is not changed."""
    genes = split(dna)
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
    if rng.random() < STRUCTURAL_RATES['insert'] * rate:
        genes.insert(rng.randrange(len(genes) + 1), random_dna(rng, 1))
    del genes[MAX_GENES:]

    for i, g in enumerate(genes):
        # A metabolism gene has only its kind protected, or it would soon turn into something else.
        steady = () if not i else WIRING if is_nerve(g) else WIRING_KIND if is_metabolism(g) else ()
        for slot in range(GENE_SIZE):
            roll = rng.random() / (rate * WIRING_RATE if slot in steady else rate)
            if roll < RESET_RATE:
                g[slot] = rng.random()
            elif roll < RESET_RATE + POINT_RATE:
                g[slot] = _nudge(g[slot], slot, rng)
    return join(genes)
