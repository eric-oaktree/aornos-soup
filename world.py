"""The world: light falls, plants grow, animals eat, everything breeds and dies.

There is no fitness score. A creature's DNA spreads only if it gathers enough
energy to copy itself before it starves, is eaten, or grows old.

    python3 world.py --ticks 5000 --seed 1     run without a display and print counts
"""
import argparse
import math
import random
from collections import defaultdict

from body import body_plan
from creatures import ANCESTOR, PLANT, Creature
from genome import FIELDS, mutate

WIDTH, HEIGHT = 1000, 700
CELL = 50               # size of a grid square; also the patch plants compete for light in
LIGHT = 0.60            # energy reaching each grid square per tick
LEAF_HALF = 8.0         # leaf area that catches half the light in a square
DIGESTION = 0.6         # share of eaten energy that is kept
MUTATION_RATE = 0.3     # compared with the breeder; too high and good DNA decays faster than it spreads
LIFESPAN = 1500         # average, in ticks
MAX_POPULATION = 2000   # keeps the simulation responsive
HEAL_RATE = 0.01        # share of full health regained per tick
BREED_AT = 1.8          # energy needed to try breeding, in multiples of build cost
CHILD_ENERGY = 0.6      # what a newborn starts with, in multiples of its build cost
BREED_WAIT = 25         # ticks between attempts
SCATTER = 70            # how far from its parent a newborn can land
REACH = 0.5             # creatures this close count as touching
MAX_TURN = 60           # degrees per tick
SMELL_HALF = 60.0       # amount of scent that smells half as strong as possible
SAMPLE_EVERY = 20       # ticks between population samples
MAX_SAMPLES = 300
ROLES = ('plant', 'grazer', 'hunter')


class World:
    def __init__(self, seed=None, plants=150, animals=40):
        self.rng = random.Random(seed)
        self.tick = 0
        self.creatures = []
        self.history = []   # [tick, plants, grazers, hunters]
        for _ in range(plants):
            self.add(PLANT, role='plant')
        for _ in range(animals):
            # Varied colors, so there are several families from the start.
            dna = list(ANCESTOR)
            dna[FIELDS.index('hue')] = self.rng.random()
            self.add(dna, role='grazer')
        self._sample()

    def add(self, dna, role='new'):
        """Place a new creature somewhere random."""
        rng = self.rng
        creature = Creature(list(dna), rng.uniform(0, WIDTH), rng.uniform(0, HEIGHT), rng.uniform(0, 360), role=role)
        self._welcome(creature)
        return creature

    def _welcome(self, creature):
        creature.lifespan = LIFESPAN * self.rng.uniform(0.6, 1.4)
        creature.next_breeding = self.rng.randint(1, BREED_WAIT)
        self.creatures.append(creature)

    def counts(self):
        tally = dict.fromkeys(ROLES, 0)
        for c in self.creatures:
            if c.role in tally:
                tally[c.role] += 1
        return tally

    def _sample(self):
        self.history.append([self.tick, *self.counts().values()])
        del self.history[:-MAX_SAMPLES]

    # --- one tick ---

    def step(self):
        self.tick += 1
        grid = defaultdict(list)
        for c in self.creatures:
            grid[int(c.x // CELL), int(c.y // CELL)].append(c)

        self._shine(grid)
        newborns = []
        for c in list(self.creatures):
            if not c.alive:
                continue  # eaten earlier this tick
            c.age += 1
            c.energy -= c.upkeep
            self._heal(c)
            if c.can_act:
                self._act(c, grid)
            room = len(self.creatures) + len(newborns) < MAX_POPULATION
            if room and c.alive and c.age >= c.next_breeding and c.energy > c.build_cost * BREED_AT:
                child = self._breed(c)
                if child:
                    newborns.append(child)

        self.creatures = [c for c in self.creatures if c.alive and c.age < c.lifespan]
        for child in newborns:
            self._welcome(child)
        if self.tick % SAMPLE_EVERY == 0:
            self._sample()

    def _shine(self, grid):
        """Share each square's light by leaf area. Crowding means less for everyone."""
        for residents in grid.values():
            leafy = [c for c in residents if c.vitals['light']]
            area = sum(c.vitals['light'] for c in leafy)
            for c in leafy:
                c.gain(LIGHT * c.vitals['light'] / (area + LEAF_HALF), 'light')

    def _heal(self, c):
        full = c.vitals['health']
        if c.health < full:
            healed = min(full * HEAL_RATE, full - c.health)
            c.health += healed
            c.energy -= healed / full * c.build_cost

    def _act(self, c, grid):
        """Sense, think, then do what the brain says."""
        senses, touching, family = self._sense(c, grid)
        turn, go, wants_bite, wants_family = c.brain.think(senses)
        c.move(c.facing + turn * MAX_TURN, go * c.vitals['speed'])
        c.moving = go * c.vitals['speed'] > 0.05
        c.x %= WIDTH    # the edges wrap around
        c.y %= HEIGHT

        target = touching if wants_bite and touching else family if wants_family else None
        if target and c.vitals['bite']:
            source = 'animals' if target.role in ('grazer', 'hunter') else 'plants'
            c.gain(c.bite(target) * DIGESTION, source)

    def _sense(self, c, grid):
        """Return (senses for the brain, touched stranger or None, touched family or None)."""
        vitals = c.vitals
        smell_range = vitals['smell_range']
        widest = max(vitals['vision_range'], smell_range, c.radius * 2)
        # Nearest of each sort, as squared distance (cheap to compare), direction, creature.
        still = moving = family = (math.inf, 0.0, None)
        touched = touched_family = None
        touched_gap = touched_family_gap = math.inf
        scent = 0.0

        reach = int(max(widest, CELL) // CELL) + 1
        columns, rows = WIDTH // CELL, HEIGHT // CELL
        cx, cy = int(c.x // CELL), int(c.y // CELL)
        for gx in range(cx - reach, cx + reach + 1):
            for gy in range(cy - reach, cy + reach + 1):
                for other in grid.get((gx % columns, gy % rows), ()):
                    # This loop is most of the simulation's work, so cheap tests come first.
                    dx = (other.x - c.x + WIDTH / 2) % WIDTH - WIDTH / 2
                    dy = (other.y - c.y + HEIGHT / 2) % HEIGHT - HEIGHT / 2
                    gap = dx * dx + dy * dy
                    contact = c.radius + other.radius + REACH
                    if (gap > widest * widest and gap > contact * contact) or other is c or not other.alive:
                        continue
                    kin = c.looks_like(other)
                    if gap <= contact * contact:
                        if kin:
                            if gap < touched_family_gap:
                                touched_family, touched_family_gap = other, gap
                        elif gap < touched_gap:
                            touched, touched_gap = other, gap
                    if gap < smell_range * smell_range:
                        kind = 'smell_leaf' if other.vitals['light'] else 'smell_flesh'
                        scent += vitals[kind] * other.vitals['mass'] * (1 - math.sqrt(gap) / smell_range)
                    if c.sight is None:
                        continue
                    nearest = family if kin else moving if other.moving else still
                    if gap >= nearest[0]:
                        continue
                    direction = math.degrees(math.atan2(dy, dx))
                    if not c.can_see(other.color, direction, math.sqrt(gap)):
                        continue
                    found = gap, direction, other
                    if kin:
                        family = found
                    elif other.moving:
                        moving = found
                    else:
                        still = found

        def near_and_side(found):
            gap, direction, other = found
            if other is None:
                return 0.0, 0.0
            side = (direction - c.facing + 180) % 360 - 180
            return max(0.0, 1 - math.sqrt(gap) / vitals['vision_range']), side / 180

        smell = scent / (scent + SMELL_HALF)
        smell_change = max(-1.0, min(1.0, (smell - c.last_smell) * 20))
        c.last_smell = smell
        pain = max(0.0, c.last_health - c.health) / vitals['health']
        c.last_health = c.health
        size = 0.0
        if moving[2]:
            theirs = moving[2].vitals['mass']
            size = (theirs - vitals['mass']) / (theirs + vitals['mass'])
        senses = [1.0, self.rng.gauss(0, 1), max(0.0, 1 - c.energy / (c.build_cost * BREED_AT)),
                  min(1.0, pain * 10), 1.0 if touched else 0.0,
                  *near_and_side(still), *near_and_side(moving), size, *near_and_side(family),
                  smell, smell_change]
        return senses, touched, touched_family

    def _breed(self, parent):
        parent.next_breeding = parent.age + BREED_WAIT
        rng = self.rng
        angle, distance = rng.uniform(0, math.tau), rng.uniform(parent.radius, SCATTER)
        child = Creature(mutate(parent.dna, rng, MUTATION_RATE),
                         (parent.x + math.cos(angle) * distance) % WIDTH,
                         (parent.y + math.sin(angle) * distance) % HEIGHT,
                         rng.uniform(0, 360), generation=parent.generation + 1, role=parent.role)
        child.energy = child.build_cost * CHILD_ENERGY
        price = child.build_cost + child.energy
        if price >= parent.energy:
            return None  # too big for this parent to afford
        parent.energy -= price
        parent.children += 1
        return child


def main():
    parser = argparse.ArgumentParser(description='Run the world without a display.')
    parser.add_argument('--ticks', type=int, default=5000)
    parser.add_argument('--seed', type=int)
    args = parser.parse_args()
    world = World(args.seed)
    print(f'{"tick":>7} {"plants":>7} {"grazers":>8} {"hunters":>8} {"body plans":>11} {"max gen":>8}')
    every = max(1, args.ticks // 20)
    for _ in range(args.ticks):
        world.step()
        if world.tick % every == 0:
            n = world.counts()
            plans = len({body_plan(c.parts) for c in world.creatures})
            oldest = max((c.generation for c in world.creatures), default=0)
            print(f'{world.tick:7} {n["plant"]:7} {n["grazer"]:8} {n["hunter"]:8} {plans:11} {oldest:8}')


if __name__ == '__main__':
    main()
