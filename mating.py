"""Two parents: how alike their DNA is, and how to mix it.

There are no sexes. Any two creatures can try, but the less their genes have in common the
less often anything comes of it, so kinds that have grown apart stop mixing by themselves.

The two sets of genes are laid side by side, matching what does the same job in both. The
child copies one parent's genes and now and then crosses over to the other's, only where they
match, so that a claw stays with its limb and a neuron with its wires.
"""
from genome import FIELDS, is_metabolism, is_nerve, join, split
from nerves import wiring_token
from body import kind_of

CROSS_RATE = 0.35       # chance of crossing over to the other parent at each gene they share
PICKY = 3               # how fast the chance of a child falls as DNA differs: likeness ** PICKY

_KIND = FIELDS.index('kind')


def _jobs(genes):
    """What each gene does, leaving out how well or how much."""
    return ['root' if not i else wiring_token(g) if is_nerve(g) else 'metabolism' if is_metabolism(g) else kind_of(g[_KIND])
            for i, g in enumerate(genes)]


def _match(a, b):
    """The longest run of jobs found in both lists in the same order, as pairs of places."""
    best = [[0] * (len(b) + 1) for _ in range(len(a) + 1)]
    for i in range(len(a) - 1, -1, -1):
        row, below = best[i], best[i + 1]
        for j in range(len(b) - 1, -1, -1):
            row[j] = below[j + 1] + 1 if a[i] == b[j] else max(below[j], row[j + 1])
    pairs, i, j = [], 0, 0
    while i < len(a) and j < len(b):
        if a[i] == b[j]:
            pairs.append((i, j))
            i, j = i + 1, j + 1
        elif best[i + 1][j] >= best[i][j + 1]:
            i += 1
        else:
            j += 1
    return pairs


def likeness(mine, theirs):
    """The share of two creatures' genes that match, 0 to 1."""
    a, b = _jobs(split(mine)), _jobs(split(theirs))
    return 2 * len(_match(a, b)) / (len(a) + len(b))


def chance(alike):
    """How likely two creatures this alike are to have a child when they try."""
    return alike ** PICKY


def mix(mine, theirs, rng):
    """DNA made from two parents', before any mutation."""
    parents = split(mine), split(theirs)
    pairs = _match(*map(_jobs, parents))
    side = rng.randrange(2)
    genes = []
    for here, after in zip(pairs, [*pairs[1:], tuple(map(len, parents))]):
        if rng.random() < CROSS_RATE:
            side = 1 - side
        # The matching gene, then whatever this parent has before the next match.
        genes += parents[side][here[side]:after[side]]
    return join(genes)
