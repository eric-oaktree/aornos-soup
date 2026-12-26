"""Development: grow a body from DNA, then work out what that body can do.

Genes are read in order. The first is always the root trunk, which points along
+x (forward). Each later gene attaches to a trunk or limb made by an earlier gene,
and grows on *every* copy of it: a claw gene on a mirrored, repeated limb gives
every limb a claw.
"""
import math
from collections import Counter
from dataclasses import dataclass

from genome import FIELDS, split

KINDS = ('trunk', 'limb', 'spike', 'mouth', 'eye', 'armor', 'leaf')
STRUCTURAL = ('trunk', 'limb')  # the kinds other parts can grow from
MAX_PARTS = 120
LEAF_FROM = 11 / 12  # leaves take the top half of armor's share of the 'kind' value
MAX_REPEAT = 5
MAX_STEPS_BACK = 4

# (min length, max length, min width, max width)
SIZES = {
    'trunk': (12, 45, 8, 30),
    'limb': (10, 45, 2, 9),
    'spike': (6, 26, 2, 7),
    'mouth': (4, 14, 4, 14),
    'eye': (3, 9, 3, 9),
    'armor': (8, 24, 3, 9),
    'leaf': (10, 32, 6, 18),
}
DENSITY = {'trunk': 1.0, 'limb': 1.0, 'spike': 1.2, 'mouth': 1.0, 'eye': 1.0, 'armor': 2.5,
           'leaf': 0.2}
# Energy used per unit of mass, just to stay alive.
UPKEEP = {'trunk': 1.0, 'limb': 1.5, 'spike': 0.8, 'mouth': 1.5, 'eye': 6.0, 'armor': 0.4,
          'leaf': 1.0}


@dataclass
class Part:
    kind: str
    x: float        # where it joins its parent
    y: float
    angle: float    # radians, 0 is forward
    length: float
    width: float
    hue: float
    side: int       # 1 or -1; -1 is a mirror image, so its children bend the other way
    gene: int       # index of the gene that made it

    def along(self, t):
        return (self.x + math.cos(self.angle) * self.length * t,
                self.y + math.sin(self.angle) * self.length * t)

    @property
    def tip(self):
        return self.along(1)

    @property
    def mass(self):
        return self.length * self.width * DENSITY[self.kind] / 100


def _scale(value, low, high):
    return low + value * (high - low)


def _kind(value):
    if value >= LEAF_FROM:
        return 'leaf'
    return KINDS[int(value * 6)]


def _repeats(value):
    # Squared so that single parts are common and long rows are rare.
    return 1 + int(value * value * MAX_REPEAT)


def _chain(kind, x, y, angle, length, width, hue, side, index, count):
    """Repeated trunks run end to end, making a segmented body."""
    parts = []
    for _ in range(count):
        part = Part(kind, x, y, angle, length, width, hue, side, index)
        parts.append(part)
        x, y = part.along(0.85)
    return parts


def grow(dna):
    """Turn DNA into a list of Parts. Empty DNA gives an empty body."""
    parts = []
    hosts = []  # one entry per structural gene: the parts it made

    for index, values in enumerate(split(dna)):
        g = dict(zip(FIELDS, values))
        kind = _kind(g['kind']) if hosts else 'trunk'
        min_len, max_len, min_wid, max_wid = SIZES[kind]
        length = _scale(g['length'], min_len, max_len)
        width = _scale(g['width'], min_wid, max_wid)
        count = _repeats(g['repeat'])

        if not hosts:
            made = _chain(kind, 0.0, 0.0, 0.0, length, width, g['hue'], 1, index, count)
        else:
            # Counting back from here, rather than from the front, keeps a copied
            # or moved run of genes attached together.
            steps = int(g['attach'] * MAX_STEPS_BACK) + 1
            made = []
            for host in hosts[max(0, len(hosts) - steps)]:
                for flip in ((1, -1) if g['mirror'] >= 0.5 else (1,)):
                    side = host.side * flip
                    angle = host.angle + side * (g['angle'] - 0.5) * math.tau
                    rows = 1 if kind == 'trunk' else count
                    for row in range(rows):
                        t = g['position'] + (1 - g['position']) * row / rows
                        x, y = host.along(t)
                        # Start near the host's surface so small parts aren't buried.
                        x += math.cos(angle) * host.width * 0.4
                        y += math.sin(angle) * host.width * 0.4
                        made += _chain(kind, x, y, angle, length, width, g['hue'], side,
                                       index, count if kind == 'trunk' else 1)

        # Drop the whole gene if it won't fit; cutting it short would break symmetry.
        if len(parts) + len(made) > MAX_PARTS:
            continue
        parts += made
        if kind in STRUCTURAL:
            hosts.append(made)
    return parts


def body_plan(parts):
    """How many of each kind of part, as a tuple in KINDS order."""
    counts = Counter(part.kind for part in parts)
    return tuple(counts[kind] for kind in KINDS)


def field_of_view(parts):
    """The set of whole degrees, relative to forward, that any eye can see."""
    seen = set()
    for eye in (p for p in parts if p.kind == 'eye'):
        facing = round(math.degrees(eye.angle))
        half = round(20 + eye.width * 5)
        seen.update((facing + offset) % 360 for offset in range(-half, half))
    return seen


def stats(parts):
    """What this body can do. Nothing here is stored in the DNA directly."""
    by_kind = {kind: [p for p in parts if p.kind == kind] for kind in KINDS}
    mass = sum(p.mass for p in parts)

    # Limbs push. Uneven left and right limbs waste effort on turning.
    left = sum(p.length for p in by_kind['limb'] if math.sin(p.angle) > 0.01)
    right = sum(p.length for p in by_kind['limb'] if math.sin(p.angle) < -0.01)
    push = sum(p.length for p in by_kind['limb'])
    balance = 1 - abs(left - right) / push if push else 1

    eyes = by_kind['eye']
    return {
        'mass': mass,
        'health': sum(p.mass for p in by_kind['trunk']),
        'speed': push * balance / (10 + 2 * mass),
        'attack': sum(p.length for p in by_kind['spike']) / 10,
        'bite': sum(p.length * p.width for p in by_kind['mouth']) / 50,
        'armor': sum(p.length * p.width for p in by_kind['armor']) / 50,
        'light': sum(p.length * p.width for p in by_kind['leaf']) / 50,
        'vision_range': max((e.width * 12 for e in eyes), default=0),
        'vision_angle': len(field_of_view(eyes)),
        'upkeep': sum(p.mass * UPKEEP[p.kind] for p in parts) / 10,
    }
