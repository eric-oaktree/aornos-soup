"""A living creature: a body grown from DNA, plus position, energy and health.

Plants and animals are the same class. A plant is just a creature that grew leaves
and no limbs. (The original 2022 version is in old/creatures_2022.py.)
"""
import itertools
import math

from body import CAMOUFLAGE, DAZZLE, HUE_BINS, UPKEEP, body_plan, grow, marking_of, scaled, sight_table, stats
from nerves import BITE_HABIT, INNATE_GO, REST, NervousSystem, nerve_genes, neuron, wire
from genome import FIELDS, GENE_SIZE, gene
from metabolism import (DEEPEST, DORMANT_UPKEEP, PACE_AGES, PACE_FEEDS, PACE_MOVES, PACE_THIRST, POWER_MOVES, STORE,
                        STORE_UPKEEP, metabolic_traits)

SCALE = 0.25            # world units per body unit
BUILD_COST = 4.0        # energy to grow one unit of mass
FAT_WEIGHT = 0.1        # how much heavier each multiple of its build cost makes it, held beyond an ordinary store
BASE_UPKEEP = 0.06      # energy per tick just for existing, for the largest bodies
BASE_MASS = 4.0         # mass at which it is half that. A flat price would starve every small eater
UPKEEP_RATE = 0.045
NERVE_UPKEEP = 0.0005   # per nerve gene, so useless wiring has a small price. A speck pays about 0.02 in all
ALL_SPEED = 0.5         # how fast everything moves by itself, compared with what its body allows. An experiment: 1 is the usual
MOVE_COST = 0.004       # energy per unit of mass per unit moved, with ordinary muscles
KIN_DIET = 0.08          # and whose ability to digest flesh is this close. Any looser, and the first of a line to turn to flesh take the
                        # grazers around them for family, and starve among them
BITE_STRENGTH = 0.08
SPIKE_STRENGTH = 0.15   # extra damage per unit of spike when attacking with a mouth
BIG_GUARD = 2.0         # how fast a bite weakens on bigger flesh: twice the size, 1 / 2 ** BIG_GUARD the damage
BLUNT = 0.2             # how well the broadest jaws bite live flesh, compared with the narrowest. Otherwise a crowd of grazers eats
                        # any cousin whose jaws have changed enough for it to look like a stranger, and nothing gets to be a hunter
KEEN = 2.0              # and how well the narrowest do, compared with a bite of leaves
SEIZE = 0.85            # share of its speed that prey loses while the narrowest jaws have hold of it. Bigger prey loses less
SEIZED_FOR = 8          # ticks that a bite holds it for. The least it can be is the ticks between bites
BLEEDS = 3.0            # what a wound from the narrowest jaws goes on to bleed, compared with the bite that made it. Nothing heals meanwhile
LUNGE = 1.5             # how much faster than it swims an animal with the narrowest jaws shifts to get them onto live prey that touches it
FINISHES = 2.5          # how much more its own kill is worth to it than other dead meat, or it would leave most of it for the next live prey
CLOTS = 0.03            # share of its bleeding that stops per tick
VENOM = 1.0             # harm per tick from each unit of poison that the narrowest jaws leave in a bite, in a body of mass 1
VENOM_FADES = 0.015     # share of it that wears off per tick
WOUND_CLOSED = 0.0005   # share of its health lost per tick below which a wound has closed
CREDIT = 300            # ticks after its last bite that an animal dying of its wounds still counts as hunted down
PRIME = 0.6             # share of its life after which an animal starts to slow down
FRAIL = 0.5             # share of its speed and healing that is gone by the end
SATED = 0.9             # how full of energy an animal has to be, as a share of its store, to let live prey be
SPIKE_REACH = 0.5       # each unit of spike lets a hunter tackle flesh this much bigger, in multiples of itself
RAM_STRENGTH = 0.01     # damage per unit of mass when defending
FIGHT_COST = 0.02       # energy per unit of mass per tick of defending, with ordinary muscles: like moving 5 units
GROWTH_STEPS = 4        # sizes a body passes through, the last one full-grown
GROW_RESERVE = 0.5      # energy it keeps when it grows, in multiples of what its bigger body cost
# The simplest life is everyone's food, and lasts by breeding faster than it is eaten. These are for the tiniest bodies,
# and fade out around this mass when full-grown. Breeding is held back by energy, not time, so mostly they save energy.
SPECK = 2.5
SPECK_SAVES = 0.25      # share of the usual cost of growing a body that they are spared
SPECK_HASTE = 0.7       # and of the time it takes to grow up
CHILDHOOD = 0.06        # share of its natural lifespan that growing up takes at the least, from the smallest size
ATTACK_MEMORY = 30      # ticks an attacker is remembered
BARE_WOOD = 0.95        # share of wood above which the dead have nothing left worth picking out
MAX_HEAP = 12           # radius of the largest pile of remains
FEED_RATE = 0.05        # share of a parent's energy it can pass on per tick
FEED_RESERVE = 0.5      # a parent stops feeding below this multiple of its build cost
FEED_KEPT = 0.9         # share of fed energy that reaches the child
FULL_CHILD = 1.5        # a child is full at this multiple of its build cost
MOTION_MEMORY = 40      # ticks a creature still counts as moving after it stops
STING_STRENGTH = 0.12   # damage per tick from each unit of tentacle, to soft flesh that touches it in the water
TOUCH = 0.5             # how close to a part something has to be to count as touching it
STUN = 0.8              # share of its speed that prey no bigger than its captor loses in tentacles
SCRAPS = 0.3            # how well tentacles work on the dead, which don't set them off
STUNG_KEPT = 0.5        # share of its catch that a body can keep with no jaws, only what tentacles pass to the skin
THREADS_KEEP = 0.7       # share of what threads take up that feeds their owner
FRUIT_HOLDS = 3.0       # energy in each unit of ripe fruit
FRUITING = 0.2          # how ripe the fruit has to be, as a share of that, for anything to pick it
FRUIT_KEPT = 0.8        # share of a fruit that any mouth gets the good of. It is made to be eaten
FRUIT_SCENT = 0.5       # how strongly each unit of energy in it smells, compared with a unit of mass
ABSORB = 1.0            # how fast a mouth feeds with no nerves to work it, compared with biting
BUDS = 0.2              # share of its leaves that no grazer can get at. Without any, a stripped plant could never earn enough to grow back
BARE = 0.1              # share of its leaves below which a plant counts as stripped
STEM_FOOD = 0.3         # how well stems and roots feed a grazer, compared with leaves. A speck is so soft that it is all food
LEAFY_GUT = 0.8         # share of digestion an all-leaf body loses. Otherwise a leaf with a mouth
                        # gets the best of both lives and nothing ever gives up its leaves
MOUTHFUL = 0.5          # the biggest live animal a mouth can hold without a chase, compared with its owner
SLIPS = 3               # how fast its grip fails on anything bigger: twice that size, 1 / 2 ** SLIPS
PROVEN = 0.5            # energy it must earn, in multiples of its build cost, before its own diet
                        # says what it is; until then it counts as whatever its parent was
SPROUT_GAP = 30         # typical space a seed needs from the nearest plant
SCATTER = 70            # typical distance a newborn can land from its parent
HUNGRY = 0.4            # energy, in multiples of what its body cost, below which it is short of it
LIFESPAN = 1500         # typical, in ticks
LIFE_REACH = 10         # the longest-lived kinds live this many times longer, and the shortest shorter
REPAIR = 0.4            # how steeply upkeep rises with lifespan: 10 times the life costs 10 ** REPAIR times
WOOD_LASTS = 0.6        # how much of that rise a body all of wood is spared
ROOTS_LAST = 0.6        # and how much one that is all underground is
ANTIDOTE = 2.0          # how much poison each unit of antidote deals with
TOLERANT_GUT = 0.35     # share of all digestion that the most tolerant gut gives up
SCENT_LURE = 1.0        # how much stronger a full lure makes a smell
SCENT_STINK = 2.0       # and a full stink
SCENT_BLOOD = 3.0       # and being mostly eaten
FOUL = 2.5              # how fast a stink turns from a find to a warning as the nose gets near
NOISY_PACE = 1.5        # speed that is one ordinary noise, for a body of NOISY_MASS
NOISY_MASS = 4.0
CALL_NOISE, CLICK_NOISE = 1.5, 1.0      # what calling and clicking add
LOUDEST = 2.5
VOICE_COST = 0.25       # what each of them costs, as a share of upkeep
POISON_STRENGTH = 0.1   # damage per unit of poison to whatever bites
SCALE_ARMOR = 0.3       # protection from scales, compared with armor
SEED_REACH = 7          # the best seed throwers reach this many times further than typical
PIGMENT = 0.04          # share that markings add to upkeep
BLEND = 0.55            # how far off camouflage is noticed, compared with a plain body, while it keeps still
BLEND_MOVING = 0.85     # and while it moves, which gives it away
GLARE = 1.25            # and how far off stripes are, moving or not
KIN_HUE = 0.08          # creatures whose trunks are this close in color look like family

# Starting minds have one hidden neuron, which steers toward whatever they eat. They
# wander, turn back from ground they can't breathe on, and stop to eat what tastes good.
# None can smell, runs away, or cares for its young; the rest is left to evolution.
def _instinct(prey, avoid, pace=0.9, wobble=0.4, appetite='always'):
    return (
        neuron('neuron 1')
        + wire(prey, 'neuron 1', 3.0)
        + wire('neuron 1', 'turn', 1.2)
        + wire('noise', 'turn', wobble)
        + wire(avoid, 'turn', 3.5)
        + wire('always', 'go', pace - INNATE_GO)
        + wire('mood', 'go', REST)         # they know where to go, so mood neither slows them
        + wire('always', 'tumble', -1.5)   # nor makes them tumble
        + wire('taste', 'go', -2.5)
        + wire(appetite, 'bite', 1.0)
        + wire('taste', 'bite', -BITE_HABIT)   # they bite when hungry, not whenever something tastes good
        + wire('always', 'bite family', -1.0)
    )


INSTINCT = _instinct('still side', 'deeper ahead')

# What the first filter feeder is born with, on top of the innate habits: the mind of a simple animal. It is all in genes, and each costs upkeep,
# so a line that has no use for it, like a plant's, can lose it wire by wire. It searches when hungry and rests when full, bolts from
# whatever hurts it, and turns to food and from poison as soon as it has anything to see or smell them with.
FIRST_BRAIN = (
    wire('always', 'go', -0.1)
    + wire('hunger', 'go', 1.0)
    + wire('hunger', 'tumble', -0.3)        # straight on, while it searches
    + wire('pain', 'go', 2.0)
    + wire('attacker side', 'turn', -2.0)
    + wire('still side', 'turn', 1.0)
    + wire('smell side', 'turn', 1.0)
    + wire('danger side', 'turn', -1.5)
)

# A plain starting animal: trunk, a pair of legs, a pair of eyes and a broad mouth.
ANCESTOR = (
    gene(length=0.6, width=0.45, repeat=0.1, hue=0.45)
    + gene(part='limb', attach=0.1, position=0.4, angle=0.75, length=0.4, mirror=0.8, repeat=0.2, hue=0.5)
    + gene(part='eye', attach=0.4, position=0.85, angle=0.62, length=0.4, width=0.4, mirror=0.8, repeat=0.2, hue=0.35)
    + gene(part='mouth', attach=0.4, position=0.95, angle=0.5, length=0.25, width=0.75, mirror=0.2, repeat=0.2, hue=0.0)
    + INSTINCT
)
# The same animal for water: fins for legs, and gills.
FISH = (
    gene(length=0.6, width=0.35, repeat=0.1, hue=0.6)
    + gene(part='fin', attach=0.1, position=0.4, angle=0.7, length=0.5, width=0.5, mirror=0.8, repeat=0.2, hue=0.65)
    + gene(part='gill', attach=0.4, position=0.6, angle=0.7, length=0.4, width=0.5, mirror=0.8, repeat=0.5, hue=0.0)
    + gene(part='eye', attach=0.4, position=0.85, angle=0.62, length=0.4, width=0.4, mirror=0.8, repeat=0.2, hue=0.35)
    + gene(part='mouth', attach=0.4, position=0.95, angle=0.5, length=0.25, width=0.75, mirror=0.2, repeat=0.2, hue=0.0)
    + _instinct('still side', 'shallower ahead')
)
# A hunter: three pairs of long legs, far-seeing eyes, narrow jaws and a pair of spikes.
HUNTER = (
    gene(length=0.6, width=0.2, repeat=0.1, hue=0.95)
    + gene(part='limb', attach=0.1, position=0.3, angle=0.75, length=0.7, width=0.1, mirror=0.8, repeat=0.65, hue=0.98)
    + gene(part='eye', attach=0.4, position=0.85, angle=0.58, length=0.9, width=0.7, mirror=0.8, repeat=0.2, hue=0.5)
    + gene(part='mouth', attach=0.4, position=0.95, angle=0.5, length=0.9, width=0.15, mirror=0.2, repeat=0.2, hue=0.0)
    + gene(part='spike', attach=0.4, position=0.95, angle=0.55, length=0.5, mirror=0.8, repeat=0.2, hue=0.1)
    # Hunt only when hungry: hunters that kill all they can soon starve together.
    # Prowl slowly and sprint at prey, since running all the time costs more than hunting
    # earns. Roam in long lines, or it searches the same empty patch until it starves.
    + _instinct('moving side', 'deeper ahead', pace=0.45, wobble=0.08, appetite='hunger')
    + wire('moving near', 'go', 3.0)
)
# A plain land plant: a small stem, two pairs of leaves and a pair of roots.
PLANT = (
    gene(length=0.3, width=0.05, repeat=0.1, hue=0.27)
    + gene(part='leaf', attach=0.1, position=0.2, angle=0.7, length=0.5, width=0.5, mirror=0.8, repeat=0.7, hue=0.3)
    + gene(part='root', attach=0.1, position=0.1, angle=0.93, length=0.5, width=0.5, mirror=0.8, repeat=0.2, hue=0.1)
)
# A water plant needs no roots.
WATER_PLANT = (
    gene(length=0.3, width=0.05, repeat=0.1, hue=0.4)
    + gene(part='leaf', attach=0.1, position=0.2, angle=0.6, length=0.7, width=0.3, mirror=0.8, repeat=0.7, hue=0.42)
)

# A speck in the water that lives on light, with two small leaves, a gill so that its children
# can give up the leaves without drowning, and a flagellum that barely moves it.
GERM = (
    gene(length=0.1, width=0.05, repeat=0.1, hue=0.4)
    + gene(part='leaf', attach=0.1, position=0.2, length=0.3, width=0.3, repeat=0.1, hue=0.42)
    + gene(part='gill', attach=0.4, position=0.6, length=0.2, width=0.2, mirror=0.2, repeat=0.1, hue=0.5)
    + gene(part='flagellum', attach=0.1, position=0, angle=0, length=0.3, width=0.3, mirror=0, repeat=0.1, hue=0.4)
)

# The simplest thing that can live, and the ancestor of everything: the same speck with no
# leaves. It has no jaws or limbs either, and only the nerves that everything is born with.
# It lives on broth, the food dissolved in the water, which it catches with a small filter.
FILTER = gene(part='filter', attach=0.1, position=0.95, angle=0.5, length=0.2, width=0.2, mirror=0.2, repeat=0.1, hue=0.1)
SOAKER = GERM[:GENE_SIZE] + FILTER + GERM[2 * GENE_SIZE:]
FIRST_LEAF = GERM[GENE_SIZE:2 * GENE_SIZE]     # all it takes to turn one into the other

ROLES = {'light': 'plant', 'plants': 'grazer', 'fruit': 'fruiter', 'animals': 'hunter', 'remains': 'scavenger', 'broth': 'soaker'}   # by main food
WAYS = {'plant': 'plant', 'mixed': 'mixed feeder', 'grazer': 'grazer', 'hunter': 'hunter', 'scavenger': 'scavenger',
        'soaker': 'broth feeder', 'fruiter': 'fruit eater'}
MIXED = 0.1             # share of its energy a creature living on light gets by eating before it is no mere plant

_KIND, _POSITION, _MIRROR = (FIELDS.index(name) for name in ('kind', 'position', 'mirror'))
_ids = itertools.count(1)


def bounds(parts):
    """(left, top, right, bottom) of a body, in body units."""
    xs = [v for p in parts for v in (p.x, p.tip[0])] or [0]
    ys = [v for p in parts for v in (p.y, p.tip[1])] or [0]
    return min(xs), min(ys), max(xs), max(ys)


def reserve_ids(top):
    """Make sure that no new creature gets an id up to `top`, as those in a loaded world have them."""
    global _ids
    _ids = itertools.count(max(next(_ids), top + 1))


def with_instinct(dna):
    """Give DNA from before nerves existed the starting instinct, so it can act."""
    return list(dna) if nerve_genes(dna) else list(dna) + INSTINCT


class Creature:
    def __init__(self, dna, x=0.0, y=0.0, facing=0.0, energy=None, generation=0, newborn=False, size=1.0):
        """A `newborn` starts at its birth size and has to grow. Otherwise it has `size`, a share of its full weight."""
        self.id = next(_ids)
        self.dna = dna
        self.x = x
        self.y = y
        self.facing = facing    # degrees
        self.generation = generation
        self.age = 0
        self.children = 0
        self.dead = False       # gone from the world, whatever it died of
        self.eaten = dict.fromkeys(ROLES, 0.0)
        self.lost = 0.0         # share of its body that has been eaten and not healed
        self.leafy_line = False     # whether it or any ancestor had leaves
        self.first_leaf = False     # whether its next child gets the first leaf, once it can afford one
        self.held = False       # rooted in the ground, so part of it is out of reach
        self.clinging = False   # feeding by reflex, so not drifting
        self.habit = None       # its parent's role
        # Some values that mean nothing for a root trunk set how a plant spreads: the space
        # its seeds need, and how far they fly.
        self.spacing = 2 * SPROUT_GAP * dna[_POSITION] if dna else SPROUT_GAP
        self.seed_range = SCATTER * SEED_REACH ** (2 * dna[_MIRROR] - 1) if dna else SCATTER
        # A third sets how long it can live. A longer life needs constant repair.
        years = LIFE_REACH ** (2 * dna[_KIND] - 1) if dna else 1.0
        self.years = years

        self.parts = grow(dna)      # always at full size; `size` says how much of it there is yet
        self.metabolism = metabolic_traits(dna)
        pace = self.metabolism['metabolic_pace']
        self.longevity = LIFESPAN * years / pace ** PACE_AGES
        self.appetite = pace ** PACE_FEEDS      # how fast it takes in food of any kind, light included
        self.thirst = pace ** PACE_THIRST
        self.nerves = NervousSystem(dna)
        self.marking = marking_of(self.parts[0].marking)
        self.adult = self._abilities(self.parts)    # what it can do full-grown, which is also what it is named for
        self.tiny = 1 / (1 + (self.adult['mass'] / SPECK) ** 4)     # near 1 for a speck, 0 for most animals, whatever its age
        self.adult_cost = self.adult['mass'] * BUILD_COST * (1 - SPECK_SAVES * self.tiny)
        # It must at least afford the child.
        self.breed_at = max(self.metabolism['breeding_reserve'], 1 + self.metabolism['child_energy'])
        self._embody(self.metabolism['birth_size'] if newborn else size)
        self.grows_at = self._next_growth() if newborn else 0   # the age at which it may next grow
        self.plan = body_plan(self.parts)
        self.dormant = False
        self.activity = 1.0     # share of its usual pace it is living at, less when dormant
        self.rest_until = 0     # its age when it next decides whether to go dormant or wake
        self.energy_then = 0.0  # what it had when it last did
        self.camouflaged, self.dazzles = self.marking in CAMOUFLAGE, self.marking in DAZZLE
        self.can_act = bool(self.vitals['speed'] or self.vitals['swim'] or self.nerves.grown and self.vitals['bite'])
        # With only innate nerves and no nose, all it can feel is how it is doing.
        self.simple = not self.nerves.grown and not self.vitals['smell_range']
        self.earned = 0.0       # all it had ever eaten by the last tick
        self.income = self.usual_income = 0.0   # what it earns per tick, over a few ticks and over many
        self.last_moved = -MOTION_MEMORY    # its age when it last moved
        self.water = self.vitals['tank']
        self.last_smell = 0.0
        self.worn = 0.0         # how much more it takes to live here, where its own kind has been for too long
        self.strain = 0.0       # how hard its life has lately been, 0 to 1
        self.ordeal = 0.0       # the hardest it has been since its last child
        self.fed = 0.0          # what a rooted plant has left of its prey to use as fertilizer, in energy
        self.ripe = 0.0         # the energy in its fruit
        self.reeling = 0.0      # degrees that it still has to turn to finish a tumble
        self.minding = [(None, 0), (None, 0)]   # the still and the moving thing that it is after, each with its age when it last saw it
        self.bored = []         # still things that it found to be no use as food, each with its age when it forgets that
        self.carrier = None     # what last ate some, and carries the seeds
        self.carried_at = 0     # its age when that was
        self.pace = 0.0         # how fast it is moving under its own power, which others can hear
        self.calling = self.clicking = False    # an alarm to its family, and a click to listen for echoes of
        self.choking = 0.0
        self.ache = 0.0         # pain it still feels, 0 to 1
        self.parentage = []     # the ids of its parents: none for the first of a kind, one if cloned, or two
        self.parents = []       # one or two, only kept while young
        self.young = []         # children still young enough to care for
        self.bitten_by = None
        self.bitten_at = 0      # its age when last bitten
        self.lifespan = self.longevity      # the world gives each its own
        self.bleeding = 0.0     # health it loses per tick to wounds
        self.venom = 0.0        # and to venom
        self.wounded_by = []    # the ids of what bit it last, and of the parents of that
        self.seized = 0.0       # share of its speed that whatever bit it is holding back
        self.hue = self.parts[0].hue
        self.color = int(self.hue * HUE_BINS)
        self.health = self.last_health = self.vitals['health']
        self.energy = self.build_cost if energy is None else energy

    def _abilities(self, parts):
        """What a body of these parts can do, with its metabolism."""
        v = stats(parts) | self.metabolism
        v['bite'] *= self.appetite
        v['soak'] *= self.appetite
        v['sting'] *= self.appetite
        v['threads'] *= self.appetite
        quick = v['metabolic_pace'] ** PACE_MOVES * v['muscle_power'] ** POWER_MOVES
        v['speed'] *= quick
        v['swim'] *= quick
        return v

    def _embody(self, size):
        """Take on a body of this share of its full weight. Every part is there from the start, but small."""
        self.size = size
        self.scale = math.sqrt(size)    # bodies are flat, so weight goes with the square of length
        parts = self.parts if size == 1 else scaled(self.parts, self.scale)
        v = self.vitals = self.adult if size == 1 else self._abilities(parts)
        self.sight = sight_table(parts)
        left, top, right, bottom = bounds(parts)
        self._lay_out(parts, (left + right) / 2, (top + bottom) / 2)
        self.radius = max(3.0, max(right - left, bottom - top) / 2 * SCALE * 0.8)
        mass = v['mass']
        self.build_cost = mass * BUILD_COST * (1 - SPECK_SAVES * self.tiny)
        self.upkeep = (BASE_UPKEEP * mass / (mass + BASE_MASS) + v['upkeep'] * UPKEEP_RATE
                       + self.nerves.cost * NERVE_UPKEEP)
        # The share of that which goes to its leaves, and so is saved while they are gone.
        self.leaf_upkeep = v['leafage'] * mass * UPKEEP['leaf'] / 10 * UPKEEP_RATE / self.upkeep
        if self.marking:
            self.upkeep *= 1 + PIGMENT
        spared = min(1, WOOD_LASTS * v['woody'] + ROOTS_LAST * v['buried']) if self.years > 1 else 0
        self.upkeep *= self.years ** (REPAIR * (1 - spared))
        self.upkeep *= (v['metabolic_pace'] * (1 + STORE_UPKEEP * (v['energy_store'] / STORE - 1))
                        * (1 + DORMANT_UPKEEP * v['dormancy']))

    def _lay_out(self, parts, x, y):
        """Note where the parts that feed it are, in world units from its middle, as if it faced along x."""
        def at(spot):
            return (spot[0] - x) * SCALE, (spot[1] - y) * SCALE
        mouths = [p for p in parts if p.kind == 'mouth']
        gape = sum(p.length * p.width for p in mouths) or 1
        # (x, y, half its width, its share of all its jaws, the way it points in degrees)
        self.mouths = [(*at(p.tip), p.width * SCALE / 2, p.length * p.width / gape, math.degrees(p.angle)) for p in mouths]
        self.stings, self.threads = ([(*at((p.x, p.y)), *at(p.tip)) for p in parts if p.kind == kind] for kind in ('tentacle', 'threads'))
        self.span = max((math.hypot(line[2], line[3]) for line in self.stings + self.threads), default=0.0)

    def _seen_from(self, distance, direction):
        """Where something is from its middle, as if it faced along x."""
        turned = math.radians(direction - self.facing)
        return math.cos(turned) * distance, math.sin(turned) * distance

    def mouthing(self, distance, direction, radius):
        """The share of its jaws that touch something of this radius, this far off in this direction."""
        x, y = self._seen_from(distance, direction)
        return min(1.0, sum(share for tip_x, tip_y, gape, share, _ in self.mouths if math.hypot(x - tip_x, y - tip_y) <= radius + gape + TOUCH))

    def short_of(self, distance, direction, radius):
        """How far its nearest mouth is from something, as (gap, direction in degrees). The gap is 0 if a mouth is on it."""
        x, y = self._seen_from(distance, direction)
        gaps = [(max(0.0, math.hypot(x - tip_x, y - tip_y) - radius - gape - TOUCH), math.degrees(math.atan2(y - tip_y, x - tip_x)) + self.facing)
                for tip_x, tip_y, gape, *_ in self.mouths]
        return min(gaps, default=(0.0, direction))

    def turn_to(self, direction):
        """How far to turn, in degrees, to point the handiest mouth in this direction."""
        turns = [(direction - self.facing - points + 180) % 360 - 180 for *_, points in self.mouths]
        return min(turns, key=abs, default=0.0)

    def entangles(self, lines, distance, direction, radius):
        """The share of these parts, each a line from base to tip, that touch something."""
        x, y = self._seen_from(distance, direction)
        touching = 0
        for from_x, from_y, to_x, to_y in lines:
            across, up = to_x - from_x, to_y - from_y
            along = min(1.0, max(0.0, ((x - from_x) * across + (y - from_y) * up) / (across * across + up * up or 1)))
            touching += math.hypot(x - from_x - across * along, y - from_y - up * along) <= radius + TOUCH
        return touching / len(lines) if lines else 0.0

    @property
    def grown(self):
        return self.size == 1

    def _next_growth(self):
        return self.age + max(1, int(self.longevity * CHILDHOOD / GROWTH_STEPS * (1 - SPECK_HASTE * self.tiny)))

    def grow_up(self):
        """Grow a step, if it is time and there is energy for it. Wounds and thirst grow in proportion."""
        if self.grown or self.age < self.grows_at:
            return
        step = (1 - self.metabolism['birth_size']) / (GROWTH_STEPS - 1)
        size = self.size + step
        if size > 1 - step / 2:
            size = 1.0      # adding up steps leaves it a hair off
        cost = self.adult_cost * size
        price = cost - self.build_cost
        if self.energy < price + cost * GROW_RESERVE:
            return
        fit, wet = self.health / self.vitals['health'], self.water / self.vitals['tank']
        self._embody(size)
        self.energy -= price
        self.health = self.last_health = fit * self.vitals['health']
        self.water = wet * self.vitals['tank']
        self.grows_at = self._next_growth()

    def die(self):
        """Leave the world, letting go of everyone. Without this each creature would keep all its forebears in memory."""
        self.dead = True
        self.leave_home()
        for child in self.young:
            child.parents = [p for p in child.parents if p is not self]
        self.young = []
        self.bitten_by = self.carrier = None

    def leave_home(self):
        for parent in self.parents:
            parent.young = [child for child in parent.young if child is not self]
        self.parents = []

    @property
    def role(self):
        """How it makes its living, one of WAYS. A 'mixed' feeder lives mainly on light but eats too.

        This is what it has actually lived on. Until it has earned enough to tell, it is
        what its parent was, and with no parent, what it is built for.
        """
        earned = sum(self.eaten.values())
        if earned >= self.adult_cost * PROVEN:
            main = ROLES[max(self.eaten, key=self.eaten.get)]
            return 'mixed' if main == 'plant' and self.eaten['light'] < earned * (1 - MIXED) else main
        if self.habit:
            return self.habit
        if self.is_plant:
            return 'plant'
        if not self.vitals['bite']:
            if self.vitals['filter']:
                return 'soaker'
            return 'hunter' if self.vitals['sting'] else 'scavenger' if self.vitals['threads'] else 'soaker'
        return 'hunter' if self.vitals['digest_flesh'] > self.vitals['digest_leaf'] else 'grazer'

    @property
    def lives_on_light(self):
        """Mainly, at least. Such creatures need room to grow and spread by seed."""
        return self.role in ('plant', 'mixed')

    @property
    def above(self):
        """The share of what grows above ground that is still there. Roots regrow the rest."""
        safe = self.vitals['buried'] if self.held else 0.0
        return max(0.0, self.health / self.vitals['health'] - safe) / (1 - safe)

    @property
    def foliage(self):
        """The share of its leaves that is left, buds included. They are what gets eaten first, and what grows back last."""
        return BUDS + (1 - BUDS) * self.edible_leaves if self.vitals['leafage'] else 0.0

    @property
    def edible_leaves(self):
        """The share of the leaves in reach of grazers that is left."""
        leafage = self.vitals['leafage']
        return max(0.0, 1 - self.lost / leafage) if leafage else 0.0

    @property
    def stripped(self):
        """Whether it is a plant that has too few leaves left to be worth staying at. Specks are eaten whole."""
        return self.is_plant and self.tiny < 0.5 and self.edible_leaves < BARE

    @property
    def fruiting(self):
        """Whether it has fruit worth picking."""
        return self.ripe > FRUITING * FRUIT_HOLDS * self.vitals['fruit']

    @property
    def moving(self):
        return self.age - self.last_moved < MOTION_MEMORY

    @property
    def loudness(self):
        """How far off it can be heard, compared with an ordinary noise. Creeping is quiet."""
        steps = self.pace / NOISY_PACE * (self.vitals['mass'] / NOISY_MASS) ** (1 / 3)
        return min(LOUDEST, steps + CALL_NOISE * self.calling + CLICK_NOISE * self.clicking)

    def scent(self, near):
        """(leafy scent, flesh scent) that reaches a nose, for `near` from 0 at its limit to 1 up close.

        A foul smell counts against the rest. It carries far, but only drives off noses that are close.
        A plant smells of the leaves it has left, or noses would lead grazers back to those already stripped.
        """
        v = self.vitals
        strength = v['mass'] * near * (1 - v['masked']) * (1 + SCENT_LURE * v['lure'] + SCENT_STINK * v['stink'])
        strength *= 1 - FOUL * v['stink'] * near
        if self.is_plant:
            return strength * (self.foliage if self.lost and v['leafage'] else 1.0) + FRUIT_SCENT * self.ripe * near, 0.0
        strength *= 1 + SCENT_BLOOD * min(1.0, self.lost)
        return strength * v['lure'], strength * (1 - v['lure'])

    def close_kin(self, other):
        """Whether they are parent and child, or share a parent."""
        mine, theirs = self.parentage, other.parentage
        return bool(theirs) and self.id in theirs or bool(mine) and (other.id in mine or any(p in theirs for p in mine))

    def willing(self, other):
        """How readily it bites something that may taste bitter, 0 to 1. It can't tell poison from bluff."""
        return 1 - self.vitals['fussy'] * other.vitals['bitter']

    @property
    def visible(self):
        """How far off it can be seen, compared with a plain body. Eyes still have their own limits."""
        if self.camouflaged:
            return BLEND_MOVING if self.moving else BLEND
        return GLARE if self.dazzles else 1.0

    @property
    def is_plant(self):
        """Whether its body is plant matter: mostly leaf, or at least with leaves and no mouth."""
        return self.vitals['green'] > 0.75 or bool(self.vitals['light']) and not self.vitals['bite']

    @property
    def alive(self):
        return self.energy > 0 and self.health > 0 and not self.dead

    def gain(self, amount, source):
        self.eaten[source] += amount
        self.energy = min(self.energy + amount, self.build_cost * self.vitals['energy_store'])

    @property
    def load(self):
        """How heavy it is with fat, compared with its bare weight."""
        return 1 + FAT_WEIGHT * max(0.0, self.energy / self.build_cost - STORE)

    def sleep(self, spell):
        """Go dormant, or stay so, for this many ticks at most."""
        self.dormant = True
        self.activity = 1 - DEEPEST * self.vitals['dormancy']
        self.rest_until = self.age + spell
        self.pace = 0.0
        self.calling = self.clicking = self.clinging = False

    def wake(self, watch):
        """Live as usual, for this many ticks at least unless something is badly wrong."""
        self.dormant = False
        self.activity = 1.0
        self.rest_until = self.age + watch
        self.energy_then = self.energy
        self.last_health = self.health      # so old wounds don't hurt afresh

    def top_speed(self, depth, rock):
        """Fastest it can go here: legs on land, fins in water, a mix in the shallows."""
        v = self.vitals
        land = v['speed'] * (0.2 + 0.8 * v['grip'] if rock else 1.0)
        wet = min(1.0, depth * 2)
        return ALL_SPEED * (land * (1 - wet) + v['swim'] * wet) / self.load

    def breath(self, depth):
        """How well it breathes here, 0 to 1. In the shallows it can still reach the air."""
        v = self.vitals
        wet = min(1.0, depth * 2)
        return v['breathe_air'] * (1 - wet) + v['breathe_water'] * wet

    @property
    def hardship(self):
        """How badly off it is right now, 0 to 1: starving, parched, stifled or wounded, whichever is worst."""
        return min(1.0, max(0.0, 1 - self.energy / (self.build_cost * HUNGRY), 1 - 2 * self.water / self.vitals['tank'],
                            self.choking, 1 - self.health / self.vitals['health']))

    def move(self, direction, distance):
        """Turn to face `direction` (degrees) and go forward."""
        self.facing = direction % 360
        self.x += math.cos(math.radians(direction)) * distance
        self.y += math.sin(math.radians(direction)) * distance
        self.energy -= distance * self.vitals['mass'] * self.load * self.vitals['muscle_power'] * MOVE_COST

    def looks_like(self, other):
        """Family is a similar color, build and diet.

        Color alone is too easy to fake. Plants, then grazers, evolved to match the color
        of whatever ate them, became inedible, and starved every animal above them.
        Matching jaws too means a grazer can only pass as a hunter by eating like one.
        """
        if self.is_plant != other.is_plant:
            return False
        if abs(self.vitals['digest_flesh'] - other.vitals['digest_flesh']) > KIN_DIET:
            return False
        gap = abs(self.hue - other.hue)
        return min(gap, 1 - gap) < KIN_HUE

    def can_see(self, color, direction, distance):
        """Can it see something of this color, this far away, in this direction?"""
        return (self.sight is not None
                and distance <= self.sight[color][int(direction - self.facing) % 360])

    def hold(self, other):
        """How much of its bite tells on `other`, 0 to 1. Big animals are hard for small ones to hurt.

        Plants can be nibbled at any size, and the dead don't resist. Spikes help with big prey.
        """
        if other.is_plant or isinstance(other, Remains):
            return 1.0
        size = other.vitals['mass'] / (self.vitals['mass'] * (1 + SPIKE_REACH * self.vitals['attack']))
        if size <= 1:
            return 1.0
        leafy = other.vitals['green']
        return leafy + (1 - leafy) * size ** -BIG_GUARD

    def cuts(self, other):
        """How well its jaws bite into `other`, compared with leaves. Broad ones hardly hurt live flesh, spikes or no, unless it is a soft speck."""
        if other.is_plant or isinstance(other, Remains):
            return 1.0
        sharp = BLUNT + (KEEN - BLUNT) * self.vitals['flesh_jaws']
        return max(sharp, sharp + (1 - sharp) * max(other.tiny, other.vitals['green']))

    @property
    def sated(self):
        """Whether it is so full that it would waste most of a kill."""
        return self.energy >= self.build_cost * self.vitals['energy_store'] * SATED

    def spares(self, other):
        """Whether it leaves live prey alone for now, being full. It may still graze, or pick at the dead."""
        return self.sated and not other.is_plant and not isinstance(other, Remains)

    @property
    def vigor(self):
        """The share of its speed and healing that age has left it."""
        return 1 - FRAIL * min(1.0, max(0.0, self.age / self.lifespan - PRIME) / (1 - PRIME))

    @property
    def freedom(self):
        """The share of its speed that it has left, when something may have it in its jaws."""
        return 1 - self.seized if self.seized and self.age - self.bitten_at <= SEIZED_FOR else 1.0

    def grip_on(self, other):
        """How much of a bite tells, 0 to 1, for a mouth that waits for its prey to touch it.

        Small prey can't get away, but bigger prey tears loose, and so does whatever is grazing on it.
        Plants and the dead don't struggle. Spikes help to hold on.
        """
        if other.is_plant or isinstance(other, Remains):
            return 1.0
        size = other.vitals['mass'] / (self.vitals['mass'] * (1 + SPIKE_REACH * self.vitals['attack']) * MOUTHFUL)
        return 1.0 if size <= 1 else size ** -SLIPS

    def bite_damage(self, other):
        """Damage per tick to `other`. Spikes help, but it takes a mouth to eat."""
        if not self.vitals['bite']:
            return 0.0
        strength = self.vitals['bite'] * BITE_STRENGTH + (self.vitals['attack'] + self.vitals['scratches']) * SPIKE_STRENGTH
        return strength / (1 + other.protection) * self.hold(other) * self.cuts(other)

    def snares(self, other):
        """How much of a sting tells on `other`, 0 to 1. Tentacles go off at whatever swims into them, but only small prey stays caught."""
        if isinstance(other, Remains):
            return SCRAPS * (1 - other.vitals['woody'])
        return 0.0 if other.is_plant else self.grip_on(other) / (1 + other.protection)

    def sting(self, other, strength=1.0):
        """Sting and hold live prey, and take in what comes off it. Returns the energy that was in that."""
        if isinstance(other, Remains):
            return other.rot(other.pick(self.vitals['sting'] * STING_STRENGTH * strength * SCRAPS) / other.vitals['health'])
        share = min(self.vitals['sting'] * STING_STRENGTH * strength * self.snares(other), max(0.0, other.health)) / other.vitals['health']
        part = other.stored_in(share)
        other.health -= share * other.vitals['health']
        other.lost += share
        other.bitten_by, other.bitten_at = self, other.age
        other.wounded_by = [self.id, *self.parentage]
        other.seized = STUN * min(1.0, self.vitals['mass'] / other.vitals['mass'])
        stored = other.energy * part
        other.energy -= stored
        proof = self.vitals['poison'] + ANTIDOTE * self.vitals['antidote']
        self.health -= strength * max(0.0, other.vitals['poison'] - proof) * POISON_STRENGTH
        return other.build_cost * share + stored

    @property
    def protection(self):
        return self.vitals['armor'] + self.vitals['scales'] * SCALE_ARMOR + self.vitals['guards']

    def digestion(self, other):
        """The share of `other`'s energy it could keep."""
        if other.fruiting:
            return FRUIT_KEPT * (1 - LEAFY_GUT * self.vitals['leafiness']) * (1 - TOLERANT_GUT * self.vitals['tolerant_gut'])
        if other.above < 0.01:
            return 0.0      # eaten to the ground
        # A plant's stem and roots are plant food too, not flesh.
        leafy = 1.0 if other.is_plant else other.vitals['green']
        gut = 1 - LEAFY_GUT * self.vitals['leafiness']
        if not other.is_plant or isinstance(other, Remains):
            gut *= 1 - other.vitals['woody']        # nothing with a mouth digests wood
            if other.vitals['woody'] > BARE_WOOD:
                return 0.0
        elif not other.edible_leaves:         # the leaves went first, and have no wood in them
            gut *= (STEM_FOOD + (1 - STEM_FOOD) * other.tiny) * max(0.0, 1 - other.vitals['woody'] / (1 - other.vitals['leafage']))
        gut *= 1 - TOLERANT_GUT * self.vitals['tolerant_gut']
        return gut * (self.vitals['digest_leaf'] * leafy + self.vitals['digest_flesh'] * (1 - leafy))

    def stored_in(self, share):
        """The part of its energy that goes with this share of its whole body, when some of that may be gone already."""
        return min(1.0, share / max(share, 1 - self.lost)) if share > 0 else 0.0

    def relish(self, other):
        """How much more it wants this than its use as food says. A hunter stays to finish what it killed."""
        return 1 + (FINISHES - 1) * self.vitals['flesh_jaws'] if isinstance(other, Remains) and other.hunted_by(self) else 1.0

    def bite(self, other, strength=1.0):
        """Take a bite. The share of health removed is the share of energy gained."""
        # What a rooted plant has underground is out of reach.
        safe = other.vitals['buried'] * other.vitals['health'] if other.held else 0.0
        damage = min(self.bite_damage(other) * strength, max(0.0, other.health - safe))
        if isinstance(other, Remains):
            damage = other.pick(damage)
        share = damage / other.vitals['health']
        part = other.stored_in(share)
        other.health -= damage
        other.lost += share
        other.bitten_by, other.bitten_at = self, other.age
        if not isinstance(other, Remains):
            # What waits for its prey has a grip of its own.
            if not other.is_plant:
                other.wound(self, damage, strength)
                other.wounded_by = [self.id, *self.parentage]
            other.seized = 0.0 if self.vitals['light'] else SEIZE * self.vitals['flesh_jaws'] * min(1.0, self.vitals['mass'] / other.vitals['mass'])
        stored = other.energy * part
        other.energy -= stored
        # Being spiky hurts whoever is biting, and so does poison, unless the biter has as much itself or an antidote.
        self.health -= strength * (other.vitals['attack'] + other.vitals['pricks']) * BITE_STRENGTH / (1 + self.protection)
        proof = self.vitals['poison'] + ANTIDOTE * self.vitals['antidote']
        self.health -= strength * max(0.0, other.vitals['poison'] - proof) * POISON_STRENGTH
        return other.build_cost * share + stored

    def wound(self, biter, damage, strength):
        """Leave a bite that goes on doing harm, so that a hunter can let go and follow. It takes narrow jaws."""
        sharp = biter.vitals['flesh_jaws']
        self.bleeding += damage * sharp * BLEEDS * CLOTS
        proof = self.vitals['poison'] + ANTIDOTE * self.vitals['antidote']
        self.venom += max(0.0, biter.vitals['poison'] - proof) * sharp * strength * VENOM * VENOM_FADES / self.vitals['mass']

    def suffer(self, ticks=1):
        """Lose health to old wounds and venom, as both wear off."""
        self.health -= (self.bleeding + self.venom) * ticks
        self.bleeding *= (1 - CLOTS) ** ticks
        self.venom *= (1 - VENOM_FADES) ** ticks
        if self.bleeding + self.venom < self.vitals['health'] * WOUND_CLOSED:
            self.bleeding = self.venom = 0.0

    @property
    def attacker(self):
        """Whatever bit it recently, if that is still alive."""
        if self.bitten_by and (not self.bitten_by.alive or self.age - self.bitten_at > ATTACK_MEMORY):
            self.bitten_by = None
        return self.bitten_by

    def fight(self, other, ticks=1):
        """Hurt an attacker without eating it. Works without a mouth, but spikes help a lot."""
        strength = (self.vitals['bite'] * BITE_STRENGTH + (self.vitals['attack'] + self.vitals['scratches']) * SPIKE_STRENGTH
                    + self.vitals['mass'] * self.vitals['muscle_power'] * RAM_STRENGTH)
        other.health -= strength / (1 + other.protection) * ticks
        self.energy -= self.vitals['mass'] * self.vitals['muscle_power'] * FIGHT_COST * ticks

    def feed(self, child, ticks=1):
        """Pass some energy to a child, keeping enough to live on. Some is lost on the way."""
        room = child.build_cost * FULL_CHILD - child.energy
        amount = min(self.energy * FEED_RATE * ticks, self.energy - self.build_cost * FEED_RESERVE, room)
        if amount > 0:
            self.energy -= amount
            child.energy += amount * FEED_KEPT


class Remains:
    """What is left of the dead: food that lies still, or drifts, until it is eaten or rots.

    It has just enough of a creature's attributes to be seen, smelled and bitten like one.
    """
    role = 'remains'
    lives_on_light = held = fruiting = False
    protection = 0.0
    above = 1.0
    stripped = False
    visible = 1.0
    dazzles = False
    loudness = 0.0
    calling = False
    moving = can_act = False
    age = 0
    id, parentage = 0, ()

    def __init__(self, creature):
        v = creature.vitals
        self.x, self.y, self.facing = creature.x, creature.y, creature.facing
        self.radius, self.color, self.hue = creature.radius, creature.color, creature.hue
        self.is_plant = creature.is_plant
        self.build_cost = creature.build_cost
        self.energy = max(0.0, creature.energy)
        self.health = v['health'] * max(0.0, 1 - creature.lost)
        # Poison breaks down but wood stays wood. Nothing takes remains for family: no
        # living thing digests flesh this well.
        self.vitals = {'health': v['health'], 'mass': v['mass'], 'leafiness': v['leafiness'], 'green': v['green'],
                       'woody': v['woody'], 'poison': 0.0, 'bitter': 0.0, 'light': 0.0, 'armor': 0.0, 'attack': 0.0, 'pricks': 0.0, 'guards': 0.0, 'digest_flesh': 9.0}
        self.lost = creature.lost
        self.bitten_by, self.bitten_at = None, 0
        # Whatever killed it, for it is no scavenger that eats what it hunted down, nor is its family.
        hunted = creature.health <= 0 and creature.age - creature.bitten_at <= CREDIT and not creature.is_plant
        self.hunters = creature.wounded_by if hunted else []

    def hunted_by(self, eater):
        """Whether it is the kill of this eater, or of its parent, child, brother or sister."""
        return bool(self.hunters) and (eater.id in self.hunters or any(p in self.hunters for p in eater.parentage))

    def scent(self, near):
        strength = self.vitals['mass'] * near
        return (strength, 0.0) if self.is_plant else (0.0, strength)

    @property
    def alive(self):
        """Whether there is anything left to eat."""
        return self.health > 0

    def add(self, other):
        """Pile another body onto this one."""
        mine, both = self.vitals, self.health + other.health
        leafy = [1.0 if r.is_plant else r.vitals['green'] for r in (self, other)]
        weights = [r.vitals['mass'] * r.left for r in (self, other)]
        mine['woody'] = sum(r.vitals['woody'] * w for r, w in zip((self, other), weights)) / (sum(weights) or 1)
        # What has already gone from either is left out, so the pile starts whole.
        self.build_cost = sum(r.build_cost * r.left for r in (self, other))
        mine['mass'] = sum(r.vitals['mass'] * r.left for r in (self, other))
        mine['leafiness'] = (leafy[0] * self.health + leafy[1] * other.health) / both
        mine['green'] = mine['leafiness']
        self.is_plant = self.is_plant and other.is_plant
        self.radius = min(MAX_HEAP, math.hypot(self.radius, other.radius))
        self.energy += other.energy
        self.health = mine['health'] = both

    @property
    def left(self):
        return max(0.0, self.health / self.vitals['health'])

    def stored_in(self, share):
        """The part of its energy that goes with this share of the whole body, when some of that is gone already."""
        return min(1.0, share / self.left) if self.left else 1.0

    def pick(self, damage):
        """Take the flesh out of a bite this big and leave the wood, which makes up more of what is left. Returns how much came off."""
        woody = self.vitals['woody']
        picked = damage * (1 - woody)
        if woody and self.health > picked:
            self.vitals['woody'] = min(1.0, woody * self.health / (self.health - picked))
        return picked

    def rot(self, share):
        """Lose a share of the whole body, and return the energy that was in it."""
        share = min(share, self.health / self.vitals['health'])
        part = self.stored_in(share)
        rotted = self.build_cost * share + self.energy * part
        # A rounding error left over from the last of it would be a body with next to nothing in it that never quite goes away.
        self.health = max(0.0, self.health - self.vitals['health'] * share) if part < 1 else 0.0
        self.energy *= 1 - part
        return rotted
