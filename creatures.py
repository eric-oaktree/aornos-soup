"""A living creature: a body grown from DNA, plus position, energy and health.

Plants and animals are the same class. A plant is just a creature that grew leaves
and no limbs. (The original 2022 version is in old/creatures_2022.py.)
"""
import itertools
import math

from body import field_of_view, grow, stats
from genome import gene

SCALE = 0.25            # world units per body unit
BUILD_COST = 4.0        # energy to grow one unit of mass
MAX_STORE = 4           # most energy a creature can hold, in multiples of its build cost
BASE_UPKEEP = 0.05      # energy per tick just for existing, whatever the size
UPKEEP_RATE = 0.06
MOVE_COST = 0.008       # energy per unit of mass per unit moved
BITE_STRENGTH = 0.05
KIN_HUE = 0.08          # creatures whose trunks are this close in color look like family

# A plain starting animal: trunk, a pair of legs, a pair of eyes and a mouth.
ANCESTOR = (
    gene(length=0.6, width=0.45, repeat=0.1, hue=0.45)
    + gene(kind=0.25, attach=0.1, position=0.4, angle=0.75, length=0.4, mirror=0.8, repeat=0.2, hue=0.5)
    + gene(kind=0.75, attach=0.4, position=0.85, angle=0.62, length=0.4, width=0.4, mirror=0.8, repeat=0.2, hue=0.6)
    + gene(kind=0.58, attach=0.4, position=0.95, angle=0.5, mirror=0.2, repeat=0.2, hue=0.0)
)
# A plain starting plant: a small stem with two pairs of leaves.
PLANT = (
    gene(length=0.3, width=0.05, repeat=0.1, hue=0.27)
    + gene(kind=0.96, attach=0.1, position=0.2, angle=0.7, length=0.5, width=0.5, mirror=0.8, repeat=0.7, hue=0.3)
)

_ids = itertools.count(1)


def bounds(parts):
    """(left, top, right, bottom) of a body, in body units."""
    xs = [v for p in parts for v in (p.x, p.tip[0])] or [0]
    ys = [v for p in parts for v in (p.y, p.tip[1])] or [0]
    return min(xs), min(ys), max(xs), max(ys)


class Creature:
    def __init__(self, dna, x=0.0, y=0.0, facing=0.0, energy=None, generation=0, role='new'):
        self.id = next(_ids)
        self.dna = dna
        self.x = x
        self.y = y
        self.facing = facing    # degrees
        self.generation = generation
        self.age = 0
        self.children = 0
        self.eaten = {'light': 0.0, 'plants': 0.0, 'animals': 0.0}
        self.inherited_role = role

        self.parts = grow(dna)
        self.vitals = stats(self.parts)
        self.view = field_of_view(self.parts)
        self.hue = self.parts[0].hue
        left, top, right, bottom = bounds(self.parts)
        self.radius = max(3.0, max(right - left, bottom - top) / 2 * SCALE * 0.8)

        self.build_cost = self.vitals['mass'] * BUILD_COST
        self.upkeep = BASE_UPKEEP + self.vitals['upkeep'] * UPKEEP_RATE
        self.health = self.vitals['health']
        self.energy = self.build_cost if energy is None else energy

    @property
    def role(self):
        """How it makes its living, judged by what it has actually eaten."""
        if not any(self.eaten.values()):
            return self.inherited_role
        best = max(self.eaten, key=self.eaten.get)
        return {'light': 'plant', 'plants': 'grazer', 'animals': 'hunter'}[best]

    @property
    def alive(self):
        return self.energy > 0 and self.health > 0

    def gain(self, amount, source):
        self.eaten[source] += amount
        self.energy = min(self.energy + amount, self.build_cost * MAX_STORE)

    def move(self, direction, distance):
        """Turn to face `direction` (degrees) and go forward, no faster than top speed."""
        distance = min(distance, self.vitals['speed'])
        self.facing = direction % 360
        self.x += math.cos(math.radians(direction)) * distance
        self.y += math.sin(math.radians(direction)) * distance
        self.energy -= distance * self.vitals['mass'] * MOVE_COST

    def looks_like(self, other):
        gap = abs(self.hue - other.hue)
        return min(gap, 1 - gap) < KIN_HUE

    def can_see(self, direction, distance):
        """Can it see something this far away, in this world direction?"""
        return (distance <= self.vitals['vision_range']
                and int(direction - self.facing) % 360 in self.view)

    def bite_damage(self, other):
        """Damage per tick to `other`. Spikes help, but it takes a mouth to eat."""
        if not self.vitals['bite']:
            return 0.0
        return (self.vitals['bite'] + self.vitals['attack']) * BITE_STRENGTH / (1 + other.vitals['armor'])

    def bite(self, other):
        """Take a bite. The share of health removed is the share of energy gained."""
        damage = min(self.bite_damage(other), other.health)
        share = damage / other.vitals['health']
        other.health -= damage
        stored = other.energy * share
        other.energy -= stored
        # Being spiky hurts whoever is biting.
        self.health -= other.vitals['attack'] * BITE_STRENGTH / (1 + self.vitals['armor'])
        return other.build_cost * share + stored
