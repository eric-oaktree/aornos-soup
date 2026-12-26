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
from genome import mutate

WIDTH, HEIGHT = 1000, 700
CELL = 50               # size of a grid square; also the patch plants compete for light in
LIGHT = 0.70            # energy reaching each grid square per tick
LEAF_HALF = 8.0         # leaf area that catches half the light in a square
DIGESTION = 0.4         # share of eaten energy that is kept
LIFESPAN = 1500         # average, in ticks
MAX_POPULATION = 1500   # keeps the simulation responsive
HEAL_RATE = 0.01        # share of full health regained per tick
BREED_AT = 1.8          # energy needed to try breeding, in multiples of build cost
CHILD_ENERGY = 0.6      # what a newborn starts with, in multiples of its build cost
BREED_WAIT = 25         # ticks between attempts
SCATTER = 70            # how far from its parent a newborn can land
REACH = 0.5             # a mouth can bite across a gap this small
SAMPLE_EVERY = 20       # ticks between population samples
MAX_SAMPLES = 300
ROLES = ('plant', 'grazer', 'hunter')


class World:
    def __init__(self, seed=None, plants=150, animals=30):
        self.rng = random.Random(seed)
        self.tick = 0
        self.creatures = []
        self.history = []   # [tick, plants, grazers, hunters]
        for _ in range(plants):
            self.add(PLANT, role='plant')
        for _ in range(animals):
            self.add(ANCESTOR, role='grazer')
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
            if c.vitals['speed'] or c.vitals['bite']:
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
        """Instinct, the same for every creature: flee, else eat, else chase, else wander."""
        threat, prey = self._look(c, grid)
        if threat:
            c.move(threat[1] + 180, c.vitals['speed'])
        elif prey:
            distance, direction, target = prey
            gap = distance - c.radius - target.radius
            if gap > REACH:
                c.move(direction, gap)
            else:
                source = 'animals' if target.role in ('grazer', 'hunter') else 'plants'
                c.facing = direction % 360
                c.gain(c.bite(target) * DIGESTION, source)
        else:
            c.move(c.facing + self.rng.gauss(0, 12), c.vitals['speed'] * 0.6)
        c.x %= WIDTH    # the edges wrap around
        c.y %= HEIGHT

    def _look(self, c, grid):
        """The nearest threat and the nearest worthwhile prey, as (distance, direction, creature)."""
        threat = prey = None
        threat_gap = prey_gap = math.inf    # squared distances, which are cheaper to compare
        sight = c.vitals['vision_range']
        reach = int(max(sight, CELL) // CELL) + 1
        columns, rows = WIDTH // CELL, HEIGHT // CELL
        cx, cy = int(c.x // CELL), int(c.y // CELL)
        for gx in range(cx - reach, cx + reach + 1):
            for gy in range(cy - reach, cy + reach + 1):
                for other in grid.get((gx % columns, gy % rows), ()):
                    # This loop is most of the simulation's work, so cheap tests come first.
                    dx = (other.x - c.x + WIDTH / 2) % WIDTH - WIDTH / 2
                    dy = (other.y - c.y + HEIGHT / 2) % HEIGHT - HEIGHT / 2
                    gap = dx * dx + dy * dy
                    if gap >= prey_gap and (gap >= threat_gap or not other.vitals['bite']):
                        continue    # something nearer is already known; no mouth means no threat
                    if gap > max(sight, c.radius + other.radius) ** 2:
                        continue
                    if other is c or not other.alive or c.looks_like(other):
                        continue
                    distance = math.sqrt(gap)
                    direction = math.degrees(math.atan2(dy, dx))
                    touching = distance <= c.radius + other.radius
                    if not touching and not c.can_see(direction, distance):
                        continue
                    mine = c.bite_damage(other) / other.health
                    theirs = other.bite_damage(c) / c.health
                    if theirs > mine:
                        if gap < threat_gap:
                            threat, threat_gap = (distance, direction, other), gap
                    elif mine and gap < prey_gap:
                        prey, prey_gap = (distance, direction, other), gap
        return threat, prey

    def _breed(self, parent):
        parent.next_breeding = parent.age + BREED_WAIT
        rng = self.rng
        angle, distance = rng.uniform(0, math.tau), rng.uniform(parent.radius, SCATTER)
        child = Creature(mutate(parent.dna, rng),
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
