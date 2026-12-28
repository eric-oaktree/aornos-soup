"""The map of body parts: what kind of part a gene makes, and how far it is developed.

Each gene has a place on a square, which is divided into a region for every kind of part. A part is full size around the
middle of its region and next to nothing at the border, so to become something else it first dwindles, and then starts again as
the least of its new kind. The trunk is in the middle, with ways out on every side, and the most derived kinds are farthest from it.
But it is a patchwork, so odd changes happen too: a fin to a whisker, or a leaf to a gland. The square has no edges: whatever
goes off one side comes back on the other. Genes that aren't body parts have a `kind` below LEFT, and are not on it.

A place belongs to the region whose site is nearest, by squared distance less the region's weight. The weights were fitted so that
each kind has about the share of the map that it had of the line that came before it, apart from spikes and limbs, which gave up some
of theirs to the newest kinds.
"""
import math
from functools import lru_cache

LEFT = 0.1
WIDE, HIGH = 1 - LEFT, 1.0
FULL_FROM = 0.5         # how far in from the border, compared with the middle, a part is full size
RUDIMENT = 0.15         # the length and width of a part at the very border, compared with full size
EDGE = 0.002            # how far inside the border a new kind of part starts, which outlasts rounding in an address

# kind: (site x, site y, weight, middle x, middle y)
REGIONS = {
    'trunk': (0.6100, 0.5120, 0.00894, 0.5953, 0.4960),   # 6.8%, beside filter, flagellum, gill, holdfast, leaf, tentacle, threads
    'holdfast': (0.4585, 0.6139, -0.00094, 0.4380, 0.6047),   # 3.0%, beside filter, fin, gill, limb, trunk
    'tentacle': (0.4719, 0.3358, -0.00213, 0.4710, 0.3309),   # 4.0%, beside filter, flagellum, mouth, spike, trunk
    'filter': (0.3413, 0.4826, -0.00398, 0.3494, 0.4730),   # 3.1%, beside holdfast, limb, spike, tentacle, trunk
    'flagellum': (0.6492, 0.2915, -0.01243, 0.6482, 0.2856),   # 2.0%, beside claw, leaf, mouth, scales, tentacle, trunk
    'leaf': (0.7856, 0.4667, 0.00378, 0.7917, 0.4460),   # 4.9%, beside ear, flagellum, fruit, gland, scales, threads, trunk
    'gill': (0.5968, 0.7587, 0.00241, 0.5938, 0.7634),   # 4.7%, beside fin, holdfast, root, threads, trunk, whisker
    'fin': (0.3892, 0.7619, 0.00078, 0.4030, 0.7674),   # 3.7%, beside antenna, gill, holdfast, limb, whisker
    'threads': (0.7654, 0.7560, -0.00346, 0.7712, 0.7758),   # 3.5%, beside ear, gill, leaf, root, trunk, wood
    'spike': (0.2461, 0.2642, 0.00945, 0.2464, 0.2720),   # 8.0%, beside armor, eye, filter, fruit, gland, limb, mouth, tentacle
    'scales': (0.8025, 0.2084, -0.00488, 0.7664, 0.2404),   # 2.5%, beside armor, claw, flagellum, gland, leaf
    'limb': (0.1750, 0.6225, 0.01341, 0.1864, 0.6310),   # 8.5%, beside antenna, ear, filter, fin, fruit, holdfast, spike
    'whisker': (0.4732, 0.8906, -0.01049, 0.4851, 0.8891),   # 1.2%, beside antenna, fin, gill, mouth, root
    'fruit': (0.9515, 0.4885, 0.00135, 0.9514, 0.4675),   # 3.5%, beside ear, gland, leaf, limb, spike
    'gland': (0.9076, 0.3140, -0.00008, 0.9115, 0.3091),   # 3.6%, beside armor, fruit, leaf, scales, spike
    'mouth': (0.4612, 0.0880, 0.01149, 0.4653, 0.0857),   # 9.2%, beside antenna, claw, eye, flagellum, root, spike, tentacle, whisker
    'ear': (0.9040, 0.7393, -0.00513, 0.9158, 0.7779),   # 3.1%, beside eye, fruit, leaf, limb, threads, wood
    'claw': (0.7179, 0.0929, -0.00061, 0.7052, 0.0954),   # 4.8%, beside armor, eye, flagellum, mouth, root, scales, wood
    'root': (0.6480, 0.9369, -0.00379, 0.6432, 0.9387),   # 3.2%, beside claw, gill, mouth, threads, whisker, wood
    'antenna': (0.2672, 0.8508, -0.00005, 0.2537, 0.8310),   # 3.6%, beside eye, fin, limb, mouth, whisker
    'wood': (0.8347, 0.9078, -0.00957, 0.8234, 0.9150),   # 2.2%, beside claw, ear, eye, root, threads
    'armor': (0.9569, 0.1575, -0.00458, 0.9422, 0.1597),   # 2.4%, beside claw, eye, gland, scales, spike
    'eye': (0.1325, 0.9853, 0.01051, 0.1125, 0.9785),   # 8.5%, beside antenna, armor, claw, ear, mouth, spike, wood
}


def wrap(x, y):
    """The place on the map that this comes to, once whatever is over an edge has come back on the other side."""
    x, y = LEFT + (x - LEFT) % WIDE, y % HIGH
    return (x if x < 1 else LEFT), (y if y < 1 else 0.0)        # rounding can leave either right at the edge


def way(start, end):
    """(across, up) from one place to another, the short way round."""
    across, up = end[0] - start[0], end[1] - start[1]
    return across - WIDE * round(across / WIDE), up - HIGH * round(up / HIGH)


def _borders(kind):
    """The lines round a region, as (normal x, normal y, distance) from its site: inside, a step times the normal is less."""
    site, weight, lines = REGIONS[kind][:2], REGIONS[kind][2], []
    for other, (x, y, its, *_) in REGIONS.items():
        across, up = way(site, (x, y))
        for over in (-WIDE, 0, WIDE):
            for along in (-HIGH, 0, HIGH):
                apart = math.hypot(across + over, up + along)
                if apart > 1e-9:
                    lines.append(((across + over) / apart, (up + along) / apart, (apart * apart - its + weight) / 2 / apart))
    return lines


BORDERS = {kind: _borders(kind) for kind in REGIONS}


def middle(kind):
    return REGIONS[kind][3:]


def _depth(kind, x, y):
    """How far a place in this region is from the nearest border."""
    x, y = way(REGIONS[kind], (x, y))
    return min(far - x * across - y * up for across, up, far in BORDERS[kind])


DEEPEST = {kind: _depth(kind, *middle(kind)) for kind in REGIONS}


@lru_cache(maxsize=100_000)
def part_at(x, y):
    """The kind of part that a gene at this place makes, or None for one that isn't on the map."""
    if x < LEFT:
        return None
    best, least = None, math.inf
    for kind, (to_x, to_y, weight, *_) in REGIONS.items():
        across, up = abs(x - to_x), abs(y - to_y)
        across, up = min(across, WIDE - across), min(up, HIGH - up)
        gap = across * across + up * up - weight
        if gap < least:
            best, least = kind, gap
    return best


@lru_cache(maxsize=100_000)
def development(x, y):
    """The length and width of a part from this place, as a share of full size."""
    kind = part_at(x, y)
    depth = max(0.0, _depth(kind, x, y)) / DEEPEST[kind]
    return RUDIMENT + (1 - RUDIMENT) * min(1.0, depth / FULL_FROM)


def _inside(kind, x, y):
    """A place at the border of a region, moved just inside."""
    across, up = way((x, y), middle(kind))
    least, most = 0.0, 1.0      # share of the way to the middle
    for _ in range(20):
        half = (least + most) / 2
        if _depth(kind, x + across * half, y + up * half) < EDGE:
            least = half
        else:
            most = half
    return wrap(x + across * most, y + up * most)


def enter(old, new):
    """Where a gene that moved from `old` to another region at `new` stops: at the border it came in by."""
    kind, (across, up), out, into = part_at(*new), way(old, new), 0.0, 1.0
    for _ in range(30):
        half = (out + into) / 2
        if part_at.__wrapped__(*wrap(old[0] + across * half, old[1] + up * half)) == kind:
            into = half
        else:
            out = half
    return _inside(kind, old[0] + across * into, old[1] + up * into)


def outermost(x, y):
    """The place at the nearest border of the region that this place is in, where a part starts that never was."""
    kind = part_at(x, y)
    from_x, from_y = way(REGIONS[kind], (x, y))
    across, up, far = min(BORDERS[kind], key=lambda line: line[2] - from_x * line[0] - from_y * line[1])
    depth = far - from_x * across - from_y * up
    return _inside(kind, x + across * depth, y + up * depth)
