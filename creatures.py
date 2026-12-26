"""A living creature: a body grown from DNA, plus position, energy and health.

Plants and animals are the same class. A plant is just a creature that grew leaves
and no limbs. (The original 2022 version is in old/creatures_2022.py.)
"""
import itertools
import math

from body import HUE_BINS, grow, sight_table, stats
from brain import Brain, nerve_genes, neuron, wire
from genome import FIELDS, gene

SCALE = 0.25            # world units per body unit
BUILD_COST = 4.0        # energy to grow one unit of mass
MAX_STORE = 4           # most energy a creature can hold, in multiples of its build cost
BASE_UPKEEP = 0.06      # energy per tick just for existing, for the largest bodies
BASE_MASS = 4.0         # mass at which it is half that. A flat price would starve every small eater
UPKEEP_RATE = 0.045
NERVE_UPKEEP = 0.002    # per nerve gene, so useless wiring has a small price
MOVE_COST = 0.004       # energy per unit of mass per unit moved
KIN_DIET = 0.25         # and whose ability to digest flesh is this close
BITE_STRENGTH = 0.05
SPIKE_STRENGTH = 0.15   # extra damage per unit of spike when attacking with a mouth
RAM_STRENGTH = 0.01     # damage per unit of mass when defending
ATTACK_MEMORY = 30      # ticks an attacker is remembered
MAX_HEAP = 12           # radius of the largest pile of remains
FEED_RATE = 0.05        # share of a parent's energy it can pass on per tick
FEED_RESERVE = 0.5      # a parent stops feeding below this multiple of its build cost
FEED_KEPT = 0.9         # share of fed energy that reaches the child
FULL_CHILD = 1.5        # a child is full at this multiple of its build cost
MOTION_MEMORY = 40      # ticks a creature still counts as moving after it stops
ABSORB = 1.0            # how fast a mouth feeds with no brain to work it, compared with biting
LEAFY_GUT = 0.5         # share of digestion an all-leaf body loses. Otherwise a leaf with a mouth
                        # gets the best of both lives and nothing ever gives up its leaves
PROVEN = 0.5            # energy it must earn, in multiples of its build cost, before its own diet
                        # says what it is; until then it counts as whatever its parent was
SPROUT_GAP = 30         # typical space a seed needs from the nearest plant
SCATTER = 70            # typical distance a newborn can land from its parent
SEED_REACH = 7          # the best seed throwers reach this many times further than typical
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
        + wire('always', 'go', pace)
        + wire('taste', 'go', -2.5)
        + wire(appetite, 'bite', 1.0)
        + wire('always', 'bite family', -1.0)
    )


INSTINCT = _instinct('still side', 'deeper ahead')

# A plain starting animal: trunk, a pair of legs, a pair of eyes and a broad mouth.
ANCESTOR = (
    gene(length=0.6, width=0.45, repeat=0.1, hue=0.45)
    + gene(kind=0.25, attach=0.1, position=0.4, angle=0.75, length=0.4, mirror=0.8, repeat=0.2, hue=0.5)
    + gene(kind=0.73, attach=0.4, position=0.85, angle=0.62, length=0.4, width=0.4, mirror=0.8, repeat=0.2, hue=0.35)
    + gene(kind=0.56, attach=0.4, position=0.95, angle=0.5, length=0.25, width=0.75, mirror=0.2, repeat=0.2, hue=0.0)
    + INSTINCT
)
# The same animal for water: fins for legs, and gills.
FISH = (
    gene(length=0.6, width=0.35, repeat=0.1, hue=0.6)
    + gene(kind=0.31, attach=0.1, position=0.4, angle=0.7, length=0.5, width=0.5, mirror=0.8, repeat=0.2, hue=0.65)
    + gene(kind=0.64, attach=0.4, position=0.6, angle=0.7, length=0.4, width=0.5, mirror=0.8, repeat=0.5, hue=0.0)
    + gene(kind=0.73, attach=0.4, position=0.85, angle=0.62, length=0.4, width=0.4, mirror=0.8, repeat=0.2, hue=0.35)
    + gene(kind=0.56, attach=0.4, position=0.95, angle=0.5, length=0.25, width=0.75, mirror=0.2, repeat=0.2, hue=0.0)
    + _instinct('still side', 'shallower ahead')
)
# A hunter: three pairs of long legs, far-seeing eyes, narrow jaws and a pair of spikes.
HUNTER = (
    gene(length=0.6, width=0.2, repeat=0.1, hue=0.95)
    + gene(kind=0.25, attach=0.1, position=0.3, angle=0.75, length=0.7, width=0.1, mirror=0.8, repeat=0.65, hue=0.98)
    + gene(kind=0.73, attach=0.4, position=0.85, angle=0.58, length=0.9, width=0.7, mirror=0.8, repeat=0.2, hue=0.5)
    + gene(kind=0.56, attach=0.4, position=0.95, angle=0.5, length=0.9, width=0.15, mirror=0.2, repeat=0.2, hue=0.0)
    + gene(kind=0.44, attach=0.4, position=0.95, angle=0.55, length=0.5, mirror=0.8, repeat=0.2, hue=0.1)
    # Hunt only when hungry: hunters that kill all they can soon starve together.
    # Prowl slowly and sprint at prey, since running all the time costs more than hunting
    # earns. Roam in long lines, or it searches the same empty patch until it starves.
    + _instinct('moving side', 'deeper ahead', pace=0.45, wobble=0.08, appetite='hunger')
    + wire('moving near', 'go', 3.0)
)
# A plain land plant: a small stem, two pairs of leaves and a pair of roots.
PLANT = (
    gene(length=0.3, width=0.05, repeat=0.1, hue=0.27)
    + gene(kind=0.96, attach=0.1, position=0.2, angle=0.7, length=0.5, width=0.5, mirror=0.8, repeat=0.7, hue=0.3)
    + gene(kind=0.9, attach=0.1, position=0.1, angle=0.93, length=0.5, width=0.5, mirror=0.8, repeat=0.2, hue=0.1)
)
# A water plant needs no roots.
WATER_PLANT = (
    gene(length=0.3, width=0.05, repeat=0.1, hue=0.4)
    + gene(kind=0.96, attach=0.1, position=0.2, angle=0.6, length=0.7, width=0.3, mirror=0.8, repeat=0.7, hue=0.42)
)

# The simplest thing that can live: a speck in the water with two small leaves, and a gill so
# that its children can give up the leaves without drowning. No mouth, limbs or brain.
GERM = (
    gene(length=0.1, width=0.05, repeat=0.1, hue=0.4)
    + gene(kind=0.96, attach=0.1, position=0.2, length=0.3, width=0.3, repeat=0.1, hue=0.42)
    + gene(kind=0.64, attach=0.4, position=0.6, length=0.2, width=0.2, mirror=0.2, repeat=0.1, hue=0.5)
)

ROLES = {'light': 'plant', 'plants': 'grazer', 'animals': 'hunter', 'remains': 'scavenger'}     # by main source of energy
WAYS = {'plant': 'plant', 'mixed': 'mixed feeder', 'grazer': 'grazer', 'hunter': 'hunter', 'scavenger': 'scavenger'}
MIXED = 0.1             # share of its energy a creature living on light gets by eating before it is no mere plant

_POSITION, _MIRROR = FIELDS.index('position'), FIELDS.index('mirror')
_ids = itertools.count(1)


def bounds(parts):
    """(left, top, right, bottom) of a body, in body units."""
    xs = [v for p in parts for v in (p.x, p.tip[0])] or [0]
    ys = [v for p in parts for v in (p.y, p.tip[1])] or [0]
    return min(xs), min(ys), max(xs), max(ys)


def with_instinct(dna):
    """Give DNA from before brains existed the starting instinct, so it can act."""
    return list(dna) if nerve_genes(dna) else list(dna) + INSTINCT


class Creature:
    def __init__(self, dna, x=0.0, y=0.0, facing=0.0, energy=None, generation=0):
        self.id = next(_ids)
        self.dna = dna
        self.x = x
        self.y = y
        self.facing = facing    # degrees
        self.generation = generation
        self.age = 0
        self.children = 0
        self.eaten = dict.fromkeys(ROLES, 0.0)
        self.lost = 0.0         # share of its body that has been eaten and not healed
        self.clinging = False   # feeding with no brain, so not drifting
        self.habit = None       # its parent's role
        # Two values that mean nothing for a root trunk set how a plant spreads: the space
        # its seeds need, and how far they fly.
        self.spacing = 2 * SPROUT_GAP * dna[_POSITION] if dna else SPROUT_GAP
        self.seed_range = SCATTER * SEED_REACH ** (2 * dna[_MIRROR] - 1) if dna else SCATTER

        self.parts = grow(dna)
        self.vitals = stats(self.parts)
        self.sight = sight_table(self.parts)
        self.brain = Brain(dna)
        self.can_act = bool(self.brain.wires) and any(self.vitals[k] for k in ('speed', 'swim', 'bite'))
        self.last_moved = -MOTION_MEMORY    # its age when it last moved
        self.water = self.vitals['tank']
        self.last_smell = 0.0
        self.choking = 0.0
        self.parent = None      # only kept while young
        self.young = []         # children still young enough to care for
        self.bitten_by = None
        self.bitten_at = 0      # its age when last bitten
        self.hue = self.parts[0].hue
        self.color = int(self.hue * HUE_BINS)
        left, top, right, bottom = bounds(self.parts)
        self.radius = max(3.0, max(right - left, bottom - top) / 2 * SCALE * 0.8)

        self.build_cost = self.vitals['mass'] * BUILD_COST
        mass = self.vitals['mass']
        self.upkeep = (BASE_UPKEEP * mass / (mass + BASE_MASS) + self.vitals['upkeep'] * UPKEEP_RATE
                       + self.brain.cost * NERVE_UPKEEP)
        self.health = self.last_health = self.vitals['health']
        self.energy = self.build_cost if energy is None else energy

    @property
    def role(self):
        """How it makes its living, one of WAYS. A 'mixed' feeder lives mainly on light but eats too.

        This is what it has actually lived on. Until it has earned enough to tell, it is
        what its parent was, and with no parent, what it is built for.
        """
        earned = sum(self.eaten.values())
        if earned >= self.build_cost * PROVEN:
            main = ROLES[max(self.eaten, key=self.eaten.get)]
            return 'mixed' if main == 'plant' and self.eaten['light'] < earned * (1 - MIXED) else main
        if self.habit:
            return self.habit
        if self.is_plant:
            return 'plant'
        return 'hunter' if self.vitals['digest_flesh'] > self.vitals['digest_leaf'] else 'grazer'

    @property
    def lives_on_light(self):
        """Mainly, at least. Such creatures need room to grow and spread by seed."""
        return self.role in ('plant', 'mixed')

    @property
    def moving(self):
        return self.age - self.last_moved < MOTION_MEMORY

    @property
    def is_plant(self):
        """Whether its body is plant matter: mostly leaf, or at least unable to eat anything."""
        return self.vitals['leafiness'] > 0.5 or not self.vitals['bite']

    @property
    def alive(self):
        return self.energy > 0 and self.health > 0

    def gain(self, amount, source):
        self.eaten[source] += amount
        self.energy = min(self.energy + amount, self.build_cost * MAX_STORE)

    def top_speed(self, depth, rock):
        """Fastest it can go here: legs on land, fins in water, a mix in the shallows."""
        v = self.vitals
        land = v['speed'] * (0.2 + 0.8 * v['grip'] if rock else 1.0)
        wet = min(1.0, depth * 2)
        return land * (1 - wet) + v['swim'] * wet

    def breath(self, depth):
        """How well it breathes here, 0 to 1. In the shallows it can still reach the air."""
        v = self.vitals
        wet = min(1.0, depth * 2)
        return v['breathe_air'] * (1 - wet) + v['breathe_water'] * wet

    def move(self, direction, distance):
        """Turn to face `direction` (degrees) and go forward."""
        self.facing = direction % 360
        self.x += math.cos(math.radians(direction)) * distance
        self.y += math.sin(math.radians(direction)) * distance
        self.energy -= distance * self.vitals['mass'] * MOVE_COST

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

    def bite_damage(self, other):
        """Damage per tick to `other`. Spikes help, but it takes a mouth to eat."""
        if not self.vitals['bite']:
            return 0.0
        strength = self.vitals['bite'] * BITE_STRENGTH + self.vitals['attack'] * SPIKE_STRENGTH
        return strength / (1 + other.vitals['armor'])

    def digestion(self, other):
        """The share of `other`'s energy it could keep."""
        # A plant's stem and roots are plant food too, not flesh.
        leafy = 1.0 if other.is_plant else other.vitals['leafiness']
        gut = 1 - LEAFY_GUT * self.vitals['leafiness']
        return gut * (self.vitals['digest_leaf'] * leafy + self.vitals['digest_flesh'] * (1 - leafy))

    def bite(self, other, strength=1.0):
        """Take a bite. The share of health removed is the share of energy gained."""
        damage = min(self.bite_damage(other) * strength, other.health)
        share = damage / other.vitals['health']
        other.health -= damage
        other.lost += share
        other.bitten_by, other.bitten_at = self, other.age
        stored = other.energy * share
        other.energy -= stored
        # Being spiky hurts whoever is biting.
        self.health -= strength * other.vitals['attack'] * BITE_STRENGTH / (1 + self.vitals['armor'])
        return other.build_cost * share + stored

    @property
    def attacker(self):
        """Whatever bit it recently, if that is still alive."""
        if self.bitten_by and (not self.bitten_by.alive or self.age - self.bitten_at > ATTACK_MEMORY):
            self.bitten_by = None
        return self.bitten_by

    def fight(self, other):
        """Hurt an attacker without eating it. Works without a mouth, but spikes help a lot."""
        strength = (self.vitals['bite'] * BITE_STRENGTH + self.vitals['attack'] * SPIKE_STRENGTH
                    + self.vitals['mass'] * RAM_STRENGTH)
        other.health -= strength / (1 + other.vitals['armor'])

    def feed(self, child):
        """Pass some energy to a child, keeping enough to live on. Some is lost on the way."""
        room = child.build_cost * FULL_CHILD - child.energy
        amount = min(self.energy * FEED_RATE, self.energy - self.build_cost * FEED_RESERVE, room)
        if amount > 0:
            self.energy -= amount
            child.energy += amount * FEED_KEPT


class Remains:
    """What is left of the dead: food that lies still, or drifts, until it is eaten or rots.

    It has just enough of a creature's attributes to be seen, smelled and bitten like one.
    """
    role = 'remains'
    lives_on_light = False
    moving = can_act = False
    age = 0

    def __init__(self, creature):
        v = creature.vitals
        self.x, self.y, self.facing = creature.x, creature.y, creature.facing
        self.radius, self.color, self.hue = creature.radius, creature.color, creature.hue
        self.is_plant = creature.is_plant
        self.build_cost = creature.build_cost
        self.energy = max(0.0, creature.energy)
        self.health = v['health'] * max(0.0, 1 - creature.lost)
        # Nothing takes remains for family: no living thing digests flesh this well.
        self.vitals = {'health': v['health'], 'mass': v['mass'], 'leafiness': v['leafiness'],
                       'light': 0.0, 'armor': 0.0, 'attack': 0.0, 'digest_flesh': 9.0}
        self.lost = creature.lost
        self.bitten_by, self.bitten_at = None, 0

    @property
    def alive(self):
        """Whether there is anything left to eat."""
        return self.health > 0

    def add(self, other):
        """Pile another body onto this one."""
        mine, both = self.vitals, self.health + other.health
        leafy = [1.0 if r.is_plant else r.vitals['leafiness'] for r in (self, other)]
        # What has already gone from either is left out, so the pile starts whole.
        self.build_cost = sum(r.build_cost * r.left for r in (self, other))
        mine['mass'] = sum(r.vitals['mass'] * r.left for r in (self, other))
        mine['leafiness'] = (leafy[0] * self.health + leafy[1] * other.health) / both
        self.is_plant = self.is_plant and other.is_plant
        self.radius = min(MAX_HEAP, math.hypot(self.radius, other.radius))
        self.energy += other.energy
        self.health = mine['health'] = both

    @property
    def left(self):
        return max(0.0, self.health / self.vitals['health'])

    def rot(self, share):
        """Lose a share of the whole body, and return the energy that was in it."""
        share = min(share, self.health / self.vitals['health'])
        rotted = self.build_cost * share + self.energy * share
        self.health -= self.vitals['health'] * share
        self.energy *= 1 - share
        return rotted
