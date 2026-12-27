"""The ground: lakes, rocks, soil and weather, on a grid of small tiles.

Height, rock and rainfall are fixed when the world is made. Moisture and fertility change,
and where there are tides, so does depth: the shore is covered and laid bare by turns.
Storms wet the ground, more often where rainfall is high, and it dries out in between.
Plants use fertility up and the rotting dead give it back, on land and in water; water
also spreads it around. Left alone, each place slowly returns to its natural level.
Poison blooms drift over land and water alike, each for a while.
Water can also hold broth: food dissolved in it, which wells up from vents on the deep floor.
Everything wraps around at the edges, like the world itself, unless the world is made with walls.
"""
import math

WIDTH, HEIGHT = 1400, 1000      # of a medium world
TILE = 25

WATER_SHARE = 0.28      # share of the world under water
ROCK_SHARE = 0.16       # share of the land that is rocky
WEATHER_EVERY = 10      # ticks between weather updates
DRYING = 0.97           # share of soil moisture kept per update
STORM_CHANCE = 0.35     # chance of a new storm per update, in a medium world
RENEWAL = 0.01          # share of the way back to its natural fertility a place goes per update
MIXING = 0.2            # share of its fertility a water tile trades with its neighbors per update
STORM_WETS = 0.12       # moisture a storm adds per update
VENT_REACH = 70         # how far around a vent the broth wells up
VENT_YIELD = 0.25       # energy it adds to each tile there per update
MOST_BROTH = 3.0        # the most energy a tile can hold as broth
BROTH_LASTS = 0.995      # share of it kept per update
SHORE = 0.02            # how far above and below the usual waterline counts as shore, where the tides don't reach further
BLOOM_SIZES = 50, 110   # least and most radius of a poison bloom
BLOOM_SPEED = 0.12      # how far one drifts per tick, at most. Slow enough to leave behind, if you know which way to go
BLOOM_LASTS = 800, 2400 # least and most ticks from when it appears until it is gone
BLOOM_FADES = 200       # ticks it takes to come up, and to fade
TIDE_EVERY = 500        # ticks from one high tide to the next, about three in a lifetime


DAY_EVERY = 200         # ticks from one midnight to the next
YEAR_EVERY = 3000       # ticks from one spring to the next, about two lifetimes of the first creatures


def _ranked(values):
    """Replace values by their rank, 0 to 1, so shares of the map come out exact."""
    order = sorted(range(len(values)), key=values.__getitem__)
    ranks = [0.0] * len(values)
    for rank, index in enumerate(order):
        ranks[index] = rank / (len(values) - 1)
    return ranks


def _smooth_field(rng, waves, finest, columns, rows):
    """A random rolling landscape: whole waves only, so the edges join up. Bigger maps get more hills, not bigger ones."""
    parts = []
    wide, high = columns * TILE / WIDTH, rows * TILE / HEIGHT
    most_x, most_y = max(1, round(finest * wide)), max(1, round(finest * high))
    for _ in range(waves):
        kx, ky = 0, 0
        while not (kx or ky):
            kx, ky = rng.randint(-most_x, most_x), rng.randint(-most_y, most_y)
        parts.append((kx, ky, rng.uniform(0, math.tau), 1 / math.hypot(kx / wide, ky / high)))
    return _ranked([
        sum(size * math.cos(math.tau * (kx * column / columns + ky * row / rows) + phase)
            for kx, ky, phase, size in parts)
        for row in range(rows) for column in range(columns)])


class Terrain:
    def __init__(self, rng, plain=False, water=WATER_SHARE, tide=0.0, vents=0, blooms=0,
                 width=WIDTH, height=HEIGHT, wraps=True):
        """`water` is the share under water, and `tide` how much more or less at high and low tide.
        `vents` is how many places broth wells up in a medium world, and `blooms` how many poison blooms there usually are.
        Bigger ones have more.

        `plain` makes flat, damp, fertile land, for tests.
        """
        self.rng = rng
        self.lay_out(width, height, wraps)
        self.water, self.tide = water, 0.0 if plain else tide
        self.updates = 0
        self.sea = water    # height the water comes up to now
        self.plain = plain
        self.storms = []    # [x, y, radius, updates left]
        self.most_blooms = 0 if plain else round(blooms * self.area)
        self.blooms = []    # [x, y, radius, drift across, drift along, age, ticks it lasts]
        columns, rows = self.columns, self.rows
        tiles = columns * rows
        self.broth, self.wells = [0.0] * tiles, []
        if plain:
            self.depth, self.rock = [0.0] * tiles, [0.0] * tiles
            self.fertility, self.rainfall = [1.0] * tiles, [0.5] * tiles
            self.natural, self.waters = [1.0] * tiles, []
            self.moisture = self.seep = [1.0] * tiles
            return
        self.height = height = _smooth_field(rng, 12, 4, columns, rows)
        self._flood()
        rough = _smooth_field(rng, 14, 5, columns, rows)
        self.rock = [1.0 if r > 1 - ROCK_SHARE and h >= water + tide else 0.0 for r, h in zip(rough, height)]
        soil = _smooth_field(rng, 8, 2, columns, rows)
        self.fertility = [f * 0.15 if r else f for f, r in zip(soil, self.rock)]
        self.natural = list(self.fertility)     # what each place returns to if left alone
        self.rainfall = _smooth_field(rng, 6, 2, columns, rows)
        # Each water tile with the water tiles beside it.
        self.waters = [(i, near) for i, d in enumerate(self.depth) if d and (near := [
            n for n in self._beside(i) if self.depth[n]])]
        # Ground just above a lake stays damp without rain.
        self.seep = [1.0 if d else max(0.0, 0.6 - (h - water) * 6) for d, h in zip(self.depth, height)]
        self.moisture = [max(s, r * 0.7) for s, r in zip(self.seep, self.rainfall)]

        deep = [i for i, d in enumerate(self.depth) if d > 0.7]
        for index in rng.sample(deep, min(max(1, round(vents * self.area)) if vents else 0, len(deep))):
            row, column = divmod(index, columns)
            self.wells += [i for i in self._tiles_near((column + 0.5) * TILE, (row + 0.5) * TILE, VENT_REACH) if self.depth[i]]
        for index in self.wells:
            self.broth[index] = MOST_BROTH      # it has been welling up since long before there was life

    def lay_out(self, width, height, wraps):
        self.wide, self.high, self.wraps = width, height, wraps
        self.columns, self.rows = width // TILE, height // TILE
        self.area = width * height / (WIDTH * HEIGHT)       # compared with a medium world

    def tile(self, x, y):
        """The tile at a place. Beyond a wall, that is the nearest one inside it."""
        row, column = int(y // TILE), int(x // TILE)
        if self.wraps:
            return row % self.rows * self.columns + column % self.columns
        return min(max(row, 0), self.rows - 1) * self.columns + min(max(column, 0), self.columns - 1)

    def seed_can_reach(self, start, end):
        """Whether a seed can get from one tile to another and sprout: over land or over water, but not from one to the
        other, except on the shore, which belongs to both."""
        if self.plain or bool(self.depth[start]) == bool(self.depth[end]):
            return True
        return abs(self.height[end] - self.water) <= max(self.tide, SHORE)

    def _beside(self, index):
        row, column = divmod(index, self.columns)
        return [near % self.rows * self.columns + across % self.columns
                for near, across in ((row, column + 1), (row, column - 1), (row + 1, column), (row - 1, column))
                if self.wraps or 0 <= near < self.rows and 0 <= across < self.columns]

    @staticmethod
    def daylight(tick, nights=1.0):
        """How light it is, 0 to 1. Days start at noon, and are as long as nights. `nights` is how dark they get."""
        return 1 - nights * (1 - math.cos(math.tau * tick / DAY_EVERY)) / 2

    @staticmethod
    def season(tick, strength):
        """How much light there is through the year, compared with its average. It starts in spring."""
        return 1 + strength * math.sin(math.tau * tick / YEAR_EVERY)

    def _flood(self):
        """Work out how deep the water is. Shores are shallow: it deepens gradually from the edge."""
        self.depth = [min(1.0, 1.6 * (self.sea - h) / self.water) if h < self.sea else 0.0 for h in self.height]

    def enrich(self, tile, amount):
        """Add fertility to a tile, or take it away."""
        self.fertility[tile] = min(1.0, max(0.0, self.fertility[tile] + amount))

    def stir(self, tile, energy):
        """Dissolve some food in the water, if there is water here."""
        if self.depth[tile]:
            self.broth[tile] = min(MOST_BROTH, self.broth[tile] + energy)

    def _simmer(self):
        """Well up, spread and go stale."""
        old = self.broth
        new = [b * BROTH_LASTS for b in old]
        for tile, near in self.waters:
            new[tile] += MIXING / 4 * sum(old[n] - old[tile] for n in near)
        for tile in self.wells:
            new[tile] += VENT_YIELD
        self.broth = [min(MOST_BROTH, max(0.0, b)) for b in new]

    def _renew(self):
        old = self.fertility
        new = [f + (natural - f) * RENEWAL for f, natural in zip(old, self.natural)]
        for tile, near in self.waters:
            # Trading a quarter share across each edge keeps the total the same.
            new[tile] += MIXING / 4 * sum(old[n] - old[tile] for n in near)
        self.fertility = new

    def weather(self):
        """Move storms along, wet the ground under them, dry it elsewhere, and renew fertility."""
        if self.plain:
            return
        self._renew()
        if self.wells:
            self._simmer()
        self._bloom()
        self.updates += 1
        if self.tide:
            self.sea = self.water + self.tide * math.sin(math.tau * self.updates * WEATHER_EVERY / TIDE_EVERY)
            self._flood()
        rng = self.rng
        # Ground the tide has left starts out soaked.
        self.moisture = [1.0 if deep else max(seep, wet * (DRYING - 0.05 if rock else DRYING))
                         for deep, seep, wet, rock in zip(self.depth, self.seep, self.moisture, self.rock)]
        chance = STORM_CHANCE * self.area
        while chance > 0:
            if rng.random() < chance:
                x, y = rng.uniform(0, self.wide), rng.uniform(0, self.high)
                if rng.random() < self.rainfall[self.tile(x, y)]:
                    self.storms.append([x, y, rng.uniform(70, 170), rng.randint(6, 14)])
            chance -= 1
        for storm in self.storms:
            x, y, radius, _ = storm
            for index in self._tiles_near(x, y, radius):
                self.moisture[index] = min(1.0, self.moisture[index] + STORM_WETS)
            storm[0] = (x + 6) % self.wide if self.wraps else x + 6
            storm[3] -= 1
        self.storms = [s for s in self.storms if s[3] > 0]

    def _bloom(self):
        """Move the poison blooms along, and start new ones as the old ones fade."""
        rng = self.rng
        for bloom in self.blooms:
            x, y = bloom[0] + bloom[3] * WEATHER_EVERY, bloom[1] + bloom[4] * WEATHER_EVERY
            bloom[0], bloom[1] = (x % self.wide, y % self.high) if self.wraps else (x, y)
            bloom[5] += WEATHER_EVERY
        self.blooms = [b for b in self.blooms if b[5] < b[6]]
        # One at a time, so that they come and go by turns.
        if len(self.blooms) < self.most_blooms and rng.random() < 0.1:
            way, speed = rng.uniform(0, math.tau), rng.uniform(0, BLOOM_SPEED)
            self.blooms.append([rng.uniform(0, self.wide), rng.uniform(0, self.high), rng.uniform(*BLOOM_SIZES),
                                math.cos(way) * speed, math.sin(way) * speed, 0, rng.uniform(*BLOOM_LASTS)])

    @staticmethod
    def bloom_strength(bloom):
        """How poisonous a bloom is by now, 0 to 1."""
        return min(1.0, bloom[5] / BLOOM_FADES, (bloom[6] - bloom[5]) / BLOOM_FADES)

    def _tiles_near(self, x, y, radius):
        reach = int(radius // TILE) + 1
        for row in range(-reach, reach + 1):
            for column in range(-reach, reach + 1):
                if math.hypot(row, column) * TILE <= radius:
                    at_x, at_y = x + column * TILE, y + row * TILE
                    if self.wraps or 0 <= at_x < self.wide and 0 <= at_y < self.high:
                        yield self.tile(at_x, at_y)
