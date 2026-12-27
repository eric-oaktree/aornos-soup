"""Development: grow a body from DNA, then work out what that body can do.

Genes are read in order. The first is always the root trunk, which points along
+x (forward). Each later gene attaches to a trunk or limb made by an earlier gene,
and grows on *every* copy of it: a claw gene on a mirrored, repeated limb gives
every limb a claw.
"""

import math
from collections import Counter
from dataclasses import dataclass

from genome import FIELDS, NERVE_BELOW, is_metabolism, is_nerve, split

KINDS = (
    "trunk",
    "limb",
    "spike",
    "mouth",
    "eye",
    "armor",
    "leaf",
    "antenna",
    "fin",
    "claw",
    "gill",
    "root",
    "wood",
    "scales",
    "gland",
    "flagellum",
    "ear",
    "filter",
    "whisker",
)
STRUCTURAL = ("trunk", "limb")  # the kinds other parts can grow from
MAX_PARTS = 200
# Which part a gene's 'kind' value makes: the first whose limit is above the value.
# Neighbours turn into each other by small mutations, so tails can become fins or whiskers, roots
# wood or leaves, leaves glands, eyes ears, and filters mouths.
KIND_LIMITS = (
    (1 / 6, "trunk"),
    (0.265, "limb"),
    (0.285, "flagellum"),
    (0.297, "whisker"),
    (1 / 3, "fin"),
    (0.38, "claw"),
    (0.5, "spike"),
    (0.53, "filter"),
    (0.62, "mouth"),
    (2 / 3, "gill"),
    (0.75, "eye"),
    (0.78, "ear"),
    (0.815, "antenna"),
    (0.84, "scales"),
    (0.863, "armor"),
    (0.885, "wood"),
    (11 / 12, "root"),
    (0.965, "leaf"),
    (1.0, "gland"),
)
MAX_REPEAT = 5
HUE_BINS = 12
LEAF_SCENT = 0.3
HEARS = 10  # how far off an ear hears an ordinary noise, per unit of its length
EYE_POWER = 150  # scales how far every eye sees
BREATH = (
    1.9  # above 1, so a body can breathe fully with only part of its lungs or gills
)
WHISKER_HALF = 5.0  # length of whisker that feels a current half as well as any could
GILL_HALF = 0.15  # gill area, per unit of mass, that leaves half the room for lungs
SKIN = (
    3.0  # how well a body of mass 1 breathes through its skin; falls with mass squared
)
LEAF_DRAG = 1.0  # how much a unit of leaf area slows a body, where a unit of mass is 2
WATER_STORE = 6.0  # water held per unit of trunk mass
MAX_STEPS_BACK = 4
WOOD_HALF = 4.0  # wood that takes a plant half as high as any can grow
LASH = 0.5              # thrust of a flagellum per unit of length, on a weightless body. A speck can only just beat the current with it
LASH_MASS = 3.0  # mass at which that has halved. Bigger bodies need fins
TANGLE = 40  # length of flagella, all told, that gives half the thrust any number could. They get in each other's way,
# and without that a speck with a bunch of them outswims every fish, and finds food by sheer speed
PADDLE = 0.28  # thrust of a fin per unit of its length and width
BURIED_HALF = (
    0.3  # weight of roots, per unit of mass, that keeps half a plant safe underground
)
SCALE_HALF = 1.0  # scales, per unit of mass, that halve what passes through the skin

# Markings on the root trunk, by the range of values that gives each. All the first creatures are plain, at 0.5.
# Plain has a camouflage on one side and a dazzle on the other, so chance favors neither.
MARKINGS = (
    (0.26, "spots"),
    (0.4, "speckles"),
    (0.6, None),
    (0.74, "a stripe"),
    (0.87, "bands"),
    (1.0, "a dark tail end"),
)
CAMOUFLAGE = {"spots", "speckles", "a dark tail end"}  # these break up its outline
DAZZLE = {
    "a stripe",
    "bands",
}  # and these make it hard to tell where it's going, in a crowd of them

# (min length, max length, min width, max width)
SIZES = {
    "trunk": (12, 45, 8, 30),
    "limb": (10, 45, 2, 9),
    "spike": (6, 26, 2, 7),
    "mouth": (4, 14, 4, 14),
    "filter": (2, 14, 2, 14),
    "eye": (
        1.5,
        9,
        1.5,
        9,
    ),  # the smallest is a mere eyespot, which costs next to nothing and sees about 25 units
    "armor": (8, 24, 3, 9),
    "leaf": (10, 32, 6, 18),
    "antenna": (5, 30, 1, 4),
    "fin": (8, 30, 4, 14),
    "claw": (4, 14, 2, 5),
    "gill": (6, 20, 3, 10),
    "root": (8, 40, 1, 4),
    "wood": (10, 40, 4, 16),
    "scales": (8, 30, 4, 14),
    "gland": (4, 14, 4, 12),
    "flagellum": (10, 40, 1, 2),
    "ear": (4, 14, 4, 10),
    "whisker": (3, 16, 0.5, 1.5),
}
DENSITY = {
    "trunk": 1.0,
    "limb": 1.0,
    "spike": 1.2,
    "mouth": 1.0,
    "eye": 1.0,
    "armor": 2.5,
    "leaf": 0.2,
    "antenna": 0.4,
    "fin": 0.5,
    "claw": 1.2,
    "gill": 0.4,
    "root": 0.8,
    "wood": 1.2,
    "scales": 0.6,
    "gland": 0.8,
    "flagellum": 0.2,
    "ear": 0.6,
    "filter": 0.5,
    "whisker": 0.5,
}
# Energy used per unit of mass, just to stay alive.
UPKEEP = {
    "trunk": 1.0,
    "limb": 1.5,
    "spike": 0.8,
    "mouth": 5.0,
    "eye": 4.0,
    "armor": 0.4,
    "leaf": 3.0,
    "antenna": 3.0,
    "fin": 1.5,
    "claw": 0.8,
    "gill": 3.0,
    "root": 1.0,
    "wood": 0.1,
    "scales": 0.4,
    "gland": 6.0,
    "flagellum": 4.0,
    "ear": 3.0,
    "filter": 3.0,
    "whisker": 4.0,
}
# What a gland makes goes by its color, in equal shares around the circle starting from red:
# a lure smells of leaves, a mask hides scent, an antidote is proof against poison, bitters
# only taste of poison, and stink drives noses off. With what each costs, compared with poison.
SECRETIONS = {
    "lure": 0.5,
    "mask": 0.5,
    "antidote": 0.7,
    "poison": 1.0,
    "bitters": 0.3,
    "stink": 0.5,
}
SECRETED = (
    0.1  # gland area, per unit of mass, that gives half the effect of most of them
)


@dataclass
class Part:
    kind: str
    x: float  # where it joins its parent
    y: float
    angle: float  # radians, 0 is forward
    length: float
    width: float
    hue: float
    side: int  # 1 or -1; -1 is a mirror image, so its children bend the other way
    gene: int  # index of the gene that made it
    marking: float = 0.5  # 0 to 1, which of MARKINGS a root trunk has

    def along(self, t):
        return (
            self.x + math.cos(self.angle) * self.length * t,
            self.y + math.sin(self.angle) * self.length * t,
        )

    @property
    def tip(self):
        return self.along(1)

    @property
    def mass(self):
        return self.length * self.width * DENSITY[self.kind] / 100


def _scale(value, low, high):
    return low + value * (high - low)


def kind_of(value):
    return next(kind for limit, kind in KIND_LIMITS if value < limit)


def marking_of(value):
    return next(marking for limit, marking in MARKINGS if value < limit)


def secretion(hue):
    return list(SECRETIONS)[int(hue * len(SECRETIONS) + 0.5) % len(SECRETIONS)]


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
        if hosts and (is_nerve(values) or is_metabolism(values)):
            continue
        g = dict(zip(FIELDS, values))
        kind = kind_of(g["kind"]) if hosts else "trunk"
        min_len, max_len, min_wid, max_wid = SIZES[kind]
        length = _scale(g["length"], min_len, max_len)
        width = _scale(g["width"], min_wid, max_wid)
        count = _repeats(g["repeat"])

        if not hosts:
            made = _chain(kind, 0.0, 0.0, 0.0, length, width, g["hue"], 1, index, count)
            for (
                part
            ) in (
                made
            ):  # a root points forward whatever its angle, which is free for this
                part.marking = g["angle"]
        else:
            # Counting back from here, rather than from the front, keeps a copied
            # or moved run of genes attached together.
            steps = int(g["attach"] * MAX_STEPS_BACK) + 1
            made = []
            for host in hosts[max(0, len(hosts) - steps)]:
                for flip in ((1, -1) if g["mirror"] >= 0.5 else (1,)):
                    side = host.side * flip
                    angle = host.angle + side * (g["angle"] - 0.5) * math.tau
                    rows = 1 if kind == "trunk" else count
                    for row in range(rows):
                        t = g["position"] + (1 - g["position"]) * row / rows
                        x, y = host.along(t)
                        # Start near the host's surface so small parts aren't buried.
                        x += math.cos(angle) * host.width * 0.4
                        y += math.sin(angle) * host.width * 0.4
                        made += _chain(
                            kind,
                            x,
                            y,
                            angle,
                            length,
                            width,
                            g["hue"],
                            side,
                            index,
                            count if kind == "trunk" else 1,
                        )

        # Drop the whole gene if it won't fit; cutting it short would break symmetry.
        if len(parts) + len(made) > MAX_PARTS:
            continue
        parts += made
        if kind in STRUCTURAL:
            hosts.append(made)
    return parts


def scaled(parts, by):
    """The same body with every length `by` times as long."""
    return [
        Part(
            p.kind,
            p.x * by,
            p.y * by,
            p.angle,
            p.length * by,
            p.width * by,
            p.hue,
            p.side,
            p.gene,
            p.marking,
        )
        for p in parts
    ]


def body_plan(parts):
    """How many of each kind of part, as a tuple in KINDS order."""
    counts = Counter(part.kind for part in parts)
    return tuple(counts[kind] for kind in KINDS)


def eye_reach(eye):
    """(range, half-width of view in degrees), both set by the eye's shape and size.

    A long narrow eye sees far in a thin cone and a short wide one sees nearby all
    around. The same light is spread over the view, so only a bigger eye gets both.
    """
    half = 15 + 270 * max(0.0, eye.width / (eye.width + eye.length) - 0.25)
    return EYE_POWER * math.sqrt(eye.width * eye.length / half), half


def color_match(a, b):
    """1 for the same hue, falling to 0 for the opposite one."""
    return (1 + math.cos((a - b) * math.tau)) / 2


def sight_table(parts):
    """How far each color can be seen in each direction.

    table[color][degree] with HUE_BINS colors and degrees relative to forward. Each
    eye sees best at its own hue. None if there are no eyes.
    """
    eyes = [p for p in parts if p.kind == "eye"]
    if not eyes:
        return None
    table = [[0.0] * 360 for _ in range(HUE_BINS)]
    for eye in eyes:
        reach, half = eye_reach(eye)
        facing = round(math.degrees(eye.angle))
        degrees = [
            (facing + offset) % 360 for offset in range(-round(half), round(half))
        ]
        for color, row in enumerate(table):
            seen = reach * (0.3 + 0.7 * color_match(eye.hue, (color + 0.5) / HUE_BINS))
            for d in degrees:
                if seen > row[d]:
                    row[d] = seen
    return table


def field_of_view(parts):
    """The set of whole degrees, relative to forward, that any eye can see."""
    seen = set()
    for eye in (p for p in parts if p.kind == "eye"):
        facing = round(math.degrees(eye.angle))
        half = round(eye_reach(eye)[1])
        seen.update((facing + offset) % 360 for offset in range(-half, half))
    return seen


def _push(pushers):
    """Total thrust. Uneven left and right sides waste effort on turning."""
    total = sum(force for _, force in pushers)
    left = sum(force for p, force in pushers if math.sin(p.angle) > 0.01)
    right = sum(force for p, force in pushers if math.sin(p.angle) < -0.01)
    return total - abs(left - right)


# Broth takes a filter to feed on, and jaws leave no room for one: whatever turns its filter into a mouth has to live by biting.
# This is the filter, compared with the body's mass, that gets half as much as any could, and how much the largest gets.
FILTER_HALF, FILTERED = 0.2, 2.0
# What a filter catches can't soak far into a body. Specks live on it, but past this mass it soon runs out: at twice it, about 1/17 is left.
# That keeps a place for the simplest life, which everything else feeds on in the end.
SOAK_DEPTH, SOAK_CLIFF = 4.0, 4
# Leaves that share a body with a mouth do worse at being leaves, as a flytrap's do. This is the most of its share of
# the light that a mouth can cost, and the mouth, compared with the leaves, that costs half as much.
TRAP_SHADE, TRAP_HALF = 0.7, 0.02
# How much better jaws in between do than the average of the two extremes, which 1 would give them. It lets a grazer get by while its line
# turns to flesh. Much more, and a gut for everything would be good at both.
GUT_BEND = 1.3


def on_both_sides(parts):
    """Whether some of these parts point left and some right."""
    sides = [math.sin(p.angle) for p in parts]
    return max(sides, default=0) > 0.01 and min(sides, default=0) < -0.01


def stats(parts):
    """What this body can do. Nothing here is stored in the DNA directly."""
    by_kind = {kind: [p for p in parts if p.kind == kind] for kind in KINDS}
    mass = sum(p.mass for p in parts) or 1e-9  # an empty body still has to divide

    def area(kind):
        return sum(p.length * p.width for p in by_kind[kind]) / 50

    limbs = _push([(p, p.length) for p in by_kind["limb"]])
    paddles = _push(
        [(p, p.length * p.width * PADDLE) for p in by_kind["fin"]]
        + [(p, p.length * 0.3) for p in by_kind["limb"]]
    )
    # One is enough to push straight ahead, wherever it grows, but it does nothing on land.
    lashes = sum(p.length for p in by_kind["flagellum"])
    paddles += LASH / (1 + (mass / LASH_MASS) ** 2) * lashes / (1 + lashes / TANGLE)
    claws = sum(p.length for p in by_kind["claw"])
    leaves, gills = area("leaf"), area("gill")
    drag = 10 + 2 * mass + LEAF_DRAG * leaves

    # Gills take the place of lungs: the more a body has, the less air it can breathe. An
    # amphibian has a few and gets by in both, but never quite perfectly. Leaves make their own oxygen, but only a real plant has enough.
    gilled = gills / (gills + GILL_HALF * mass)
    leaf_air = 0.2 * leaves / mass
    # Specks need neither lungs nor gills: enough oxygen soaks in through the skin.
    # Scales seal the skin, which keeps water in and oxygen out.
    scales, wood = area("scales"), area("wood")
    sealed = scales / (scales + SCALE_HALF * mass)
    skin = SKIN / max(mass, 1.0) ** 2 * (1 - sealed)

    # Long narrow jaws suit flesh and short broad ones suit leaves. Those in between are middling at both. Making them
    # worse than that was tried, to force eaters to choose, but then hardly anything took up eating at all.
    mouths = by_kind["mouth"]
    jaw = (
        (sum(m.length for m in mouths) / sum(m.length + m.width for m in mouths))
        if mouths
        else 0.5
    )
    flesh_eater = min(max((jaw - 0.3) / 0.4, 0.0), 1.0)

    glands = dict.fromkeys(SECRETIONS, 0.0)
    for p in by_kind["gland"]:
        glands[secretion(p.hue)] += p.length * p.width / 50

    def effect(*made):
        amount = sum(glands[what] for what in made)
        return amount / (amount + SECRETED * mass)

    eyes = by_kind["eye"]
    return {
        "mass": mass,
        "health": sum(p.mass for p in by_kind["trunk"]),
        "speed": limbs / drag,
        "swim": paddles / drag,
        "grip": claws / (claws + 15),
        "breathe_air": min(1.0, BREATH * (1 - gilled) + leaf_air + skin),
        "breathe_water": min(1.0, BREATH * gilled + leaf_air + skin),
        "attack": sum(p.length for p in by_kind["spike"]) / 10,
        "bite": area("mouth"),
        "flesh_jaws": flesh_eater,
        "digest_leaf": 0.1 + 0.6 * (1 - flesh_eater ** GUT_BEND),
        "digest_flesh": 0.1 + 0.8 * flesh_eater ** (1 / GUT_BEND),
        "armor": area("armor"),
        "light": leaves,
        "leafage": sum(p.mass for p in by_kind["leaf"]) / mass,     # the share of the body that is leaf
        # What a body can take in from broth, if it has a filter and no jaws. Food only seeps toward it so fast, which goes by its
        # width and not its bulk, and it only reaches so deep, so this suits the small. Leaves take up the
        # surface it would come in by, so a body can live on both light and broth, but on neither as well as one that sticks to it.
        "soak": mass ** (1 / 3)
        / (1 + (mass / SOAK_DEPTH) ** SOAK_CLIFF)
        * (1 - sealed)
        * (mass / (leaves + mass))
        * (0 if mouths else FILTERED * area("filter") / (area("filter") + FILTER_HALF * mass)),
        # How well its leaves compete for light with those of plants that have no mouth.
        "leaf_focus": (
            1 - TRAP_SHADE * area("mouth") / (area("mouth") + TRAP_HALF * leaves)
            if leaves
            else 1.0
        ),
        "leafiness": leaves / (leaves + mass),  # near 1 for plants, 0 for most animals
        "roots": area("root"),
        "buried": (below := sum(p.mass for p in by_kind["root"]))
        / (below + BURIED_HALF * mass),
        "height": wood / (wood + WOOD_HALF),
        "woody": sum(p.mass for p in by_kind["wood"]) / mass,
        "scales": scales,
        "sealed": sealed,
        "poison": glands["poison"],
        "antidote": glands["antidote"],
        # These all run from 0 to 1. Poison can't help tasting bitter.
        "tolerant_gut": effect("antidote"),
        "bitter": effect("poison", "bitters"),
        "masked": effect("mask"),
        "lure": effect("lure"),
        "stink": effect("stink"),
        # How much bitterness puts it off goes by the color of its mouth: not at all for red.
        "fussy": (
            (
                sum(m.length * m.width * (1 - color_match(m.hue, 0)) for m in mouths)
                / sum(m.length * m.width for m in mouths)
            )
            if mouths
            else 0.0
        ),
        "hearing": max((e.length * HEARS for e in by_kind["ear"]), default=0),
        "tank": sum(p.mass for p in by_kind["trunk"]) * WATER_STORE,
        "vision_range": max((eye_reach(e)[0] for e in eyes), default=0),
        "vision_angle": len(field_of_view(eyes)),
        # An antenna's length sets how far it smells and its width how strongly. Its
        # color sets what it smells: green for leaves, purple for flesh.
        "smell_range": max((a.length * 6 for a in by_kind["antenna"]), default=0),
        # Only antennae on both sides can tell where a smell comes from.
        "smell_sides": float(on_both_sides(by_kind["antenna"])),
        "feels_current": (
            longest := max((w.length for w in by_kind["whisker"]), default=0)
        )
        / (longest + WHISKER_HALF),
        "smell_leaf": sum(
            a.width * color_match(a.hue, LEAF_SCENT) for a in by_kind["antenna"]
        ),
        "smell_flesh": sum(
            a.width * (1 - color_match(a.hue, LEAF_SCENT)) for a in by_kind["antenna"]
        ),
        "upkeep": sum(
            p.mass
            * UPKEEP[p.kind]
            * (SECRETIONS[secretion(p.hue)] if p.kind == "gland" else 1)
            for p in parts
        )
        / 10,
    }
