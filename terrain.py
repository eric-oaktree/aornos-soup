"""The ground: lakes, rocks, soil and weather, on a grid of small tiles.

Height, rock and rainfall are fixed when the world is made. Moisture and fertility change,
and where there are tides, so does depth: the shore is covered and laid bare by turns.
Storms wet the ground, more often where rainfall is high, and it dries out in between.
Plants use fertility up and the rotting dead give it back, on land and in water; water
also spreads it around, and currents carry it off. Left alone, each place slowly returns to its natural level.
Poison blooms drift over land and water alike, each for a while.
A steady main current winds right round the world between its shores, with eddies beside it and still water elsewhere.
Water can also hold broth: food dissolved in it, which wells up from vents on the deep floor and goes with the current.
Everything wraps around at the edges, like the world itself, unless the world is made with walls.
"""
import math
import random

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
VENT_SPEED = 0.04       # how far a vent creeps per tick. In the life of a speck that is about as far as it reaches
VENTS_WAIT = 5000       # ticks before they set off. The first cells can hardly swim, and would be left behind
VENT_TURNS = 0.1        # how far it turns per update, in radians
VENT_YIELD = 0.5        # energy it adds to each tile there per update
MOST_BROTH = 3.0        # the most energy a tile can hold as broth
BROTH_LASTS = 0.995      # share of it kept per update
SHORE = 0.02            # how far above and below the usual waterline counts as shore, where the tides don't reach further
BLOOM_SIZES = 50, 110   # least and most radius of a poison bloom
BLOOM_SPEED = 0.12      # how far one drifts per tick, at most. Slow enough to leave behind, if you know which way to go
BLOOM_LASTS = 800, 2400 # least and most ticks from when it appears until it is gone
BLOOM_FADES = 200       # ticks it takes to come up, and to fade
POOLS = 16              # poison pools in a medium world, which stay where they are
POOL_SIZES = 35, 65     # least and most radius of one
POOLS_CLEAR = 30        # how far they keep from where broth wells up, or they would kill the first life
THICKET = 0.4           # share of the world where the ground is as good as it can be, in patches
BARE = 0.12             # and how good the rest is, compared with that
SWARMS = 14             # swarms of krill in a medium world, which is what broth away from the vents gathers into
SWARM_GATHERS = 0.12    # share of the broth elsewhere that joins them per update
SWARM_SPEED = 0.35      # how far one swims per tick, a little faster than the current
SWARM_REACH = 38        # its radius
SWARM_TURNS = 0.35      # how far it turns per update, in radians
CURRENT = 0.25          # how far the main current carries things per tick. A speck can swim a little faster
CHANNEL = 5.0           # how strongly it keeps to one bed. At 0 it would fill the sea
STREAM = 0.25           # share of the open sea where it runs at full strength
SETTLING = 2000         # most rounds of working it out
CALM = 0.3              # share of the main current's pace below which water is calm enough for a vent
EDDIES = 0.2            # share of the open sea that eddies reach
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


def _speed(flow):
    """How fast water goes through a tile, by the flow over its left, right, top and bottom sides."""
    left, right, top, bottom = flow
    return math.hypot(left + right, top + bottom) / 2


class Terrain:
    pools, swarms, vents = (), (), ()      # which older saves lack. Their vents stay where they are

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
        self.pools = []     # the same, for those that never move nor fade
        self.swarms = []    # [x, y, the way it swims]
        self.vents = []     # [x, y, the way it creeps]
        columns, rows = self.columns, self.rows
        tiles = columns * rows
        self.broth, self.wells = [0.0] * tiles, []
        self.currents, self.streams = [None] * tiles, []
        if plain:
            self.depth, self.rock = [0.0] * tiles, [0.0] * tiles
            self.fertility, self.rainfall = [1.0] * tiles, [0.5] * tiles
            self.natural, self.waters = [1.0] * tiles, []
            self.moisture = self.seep = [1.0] * tiles
            return
        self.height = height = _smooth_field(rng, 12, 4, columns, rows)
        self._flood()
        self._set_currents()
        rough = _smooth_field(rng, 14, 5, columns, rows)
        self.rock = [1.0 if r > 1 - ROCK_SHARE and h >= water + tide else 0.0 for r, h in zip(rough, height)]
        soil = _smooth_field(rng, 8, 2, columns, rows)
        self.fertility = [f * 0.15 if r else f for f, r in zip(soil, self.rock)]
        dice = random.Random(repr(height[:9]))      # its own, so that the land is laid out as it would be without what follows
        self.fertility = self._thickets(self.fertility, dice)
        self.natural = list(self.fertility)     # what each place returns to if left alone
        self.rainfall = _smooth_field(rng, 6, 2, columns, rows)
        # Each water tile with the water tiles beside it.
        self.waters = [(i, near) for i, d in enumerate(self.depth) if d and (near := [
            n for n in self._beside(i) if self.depth[n]])]
        # Ground just above a lake stays damp without rain.
        self.seep = [1.0 if d else max(0.0, 0.6 - (h - water) * 6) for d, h in zip(self.depth, height)]
        self.moisture = [max(s, r * 0.7) for s, r in zip(self.seep, self.rainfall)]

        # Vents are in calm water, or the current would sweep the first cells off before they could learn to swim.
        deep = [i for i, d in enumerate(self.depth) if d > 0.7]
        pace = {i: _speed(self.currents[i]) if self.currents[i] else 0.0 for i in deep}
        deep = [i for i in deep if pace[i] < CALM * CURRENT] or deep
        for index in rng.sample(deep, min(max(1, round(vents * self.area)) if vents else 0, len(deep))):
            row, column = divmod(index, columns)
            self.vents.append([(column + 0.5) * TILE, (row + 0.5) * TILE, 0.0])
        self._well_up()
        for index in self.wells:
            self.broth[index] = MOST_BROTH      # it has been welling up since long before there was life
        if blooms:
            self._set_pools(dice)
        sea = [i for i, d in enumerate(self.depth) if d > 0.3]
        for index in dice.sample(sea, min(len(sea), round(SWARMS * self.area)) if vents else 0):
            row, column = divmod(index, columns)
            self.swarms.append([(column + 0.5) * TILE, (row + 0.5) * TILE, dice.uniform(0, math.tau)])
        for vent in self.vents:
            vent[2] = dice.uniform(0, math.tau)

    def _thickets(self, fertility, dice):
        """The same goodness in all, but most of it in patches with poor ground between."""
        rough = _smooth_field(dice, 16, 6, self.columns, self.rows)
        patchy, total = [f * (1.0 if r > 1 - THICKET else BARE) for f, r in zip(fertility, rough)], sum(fertility)
        for _ in range(20):     # as no place can be better than 1, what is over goes to the others
            more = total / (sum(patchy) or 1)
            patchy = [min(1.0, f * more) for f in patchy]
        return patchy

    def _well_up(self):
        """Work out which tiles broth wells up in, from where the vents are."""
        self.wells = [i for x, y, _ in self.vents for i in self._tiles_near(x, y, VENT_REACH) if self.depth[i]]

    def _creep(self):
        """Move the vents along, slowly enough for what lives on them to follow in a few generations, but not for anything to stay put."""
        step = VENT_SPEED * WEATHER_EVERY
        for vent in self.vents:
            vent[2] += self.rng.gauss(0, VENT_TURNS)
            x, y = vent[0] + math.cos(vent[2]) * step, vent[1] + math.sin(vent[2]) * step
            if self.wraps:
                x, y = x % self.wide, y % self.high
            inside = self.wraps or 0 <= x < self.wide and 0 <= y < self.high
            if inside and self.depth[self.tile(x, y)] > 0.3 and not self._by_pool(vent, x, y):
                vent[0], vent[1] = x, y
            else:
                vent[2] += math.pi * self.rng.uniform(0.6, 1.4)
        self._well_up()

    def _by_pool(self, vent, x, y):
        """Whether going to (x, y) would bring a vent closer to a poison pool that it is already next to."""
        def apart(pool, x, y):
            across, down = abs(pool[0] - x), abs(pool[1] - y)
            return math.hypot(min(across, self.wide - across), min(down, self.high - down)) if self.wraps else math.hypot(across, down)
        return any((far := apart(pool, x, y)) < pool[2] + POOLS_CLEAR and far < apart(pool, vent[0], vent[1]) for pool in self.pools)

    def _set_pools(self, dice):
        wells = set(self.wells)
        for _ in range(round(POOLS * self.area)):
            for _ in range(60):
                x, y, radius = dice.uniform(0, self.wide), dice.uniform(0, self.high), dice.uniform(*POOL_SIZES)
                if not any(tile in wells for tile in self._tiles_near(x, y, radius + POOLS_CLEAR)):
                    self.pools.append([x, y, radius, 0.0, 0.0, BLOOM_FADES, 1e12])
                    break

    def _set_currents(self):
        """Work out how fast water flows across each side of each tile, for good.

        What flows into a tile flows out of it again, so nothing that drifts piles up. No current reaches where the tide
        lays the ground bare.
        """
        columns, rows = self.columns, self.rows
        open_sea = [h < self.water - self.tide for h in self.height]
        main = self._main_current(open_sea) if self.wraps else None
        whirl = _smooth_field(self.rng, 10, 4, columns, rows)
        def corner(column, row):
            """The height of an unseen hill at the top left corner of a tile. Water circles such hills."""
            if not self.wraps and (column in (0, columns) or row in (0, rows)):
                return 0.0
            around = [(row - down) % rows * columns + (column - across) % columns for down in (0, 1) for across in (0, 1)]
            if not all(open_sea[i] for i in around):
                return 0.0
            hill = sum(max(0.0, whirl[i] - 1 + EDDIES) / EDDIES for i in around) / 4
            if not main:        # with walls, or land in the way, the main current goes round the edge of the sea instead
                hill += sum(min(1.0, 4 * (1 - self.height[i] / self.water)) for i in around) / 4
            return hill

        flows = []
        for row in range(rows):
            for column in range(columns):
                a, b, c, d = (corner(column + across, row + down) for down in (0, 1) for across in (0, 1))
                flows.append([c - a, d - b, a - b, c - d])
        if main:
            # Eddies are to be about as fast as the main current.
            fastest = max(map(_speed, flows)) or 1.0
            flows = [[m + e / fastest for m, e in zip(ours, eddy)] for ours, eddy in zip(main, flows)]
        speeds = sorted(_speed(f) for f, wet in zip(flows, open_sea) if wet)
        full = speeds[int(len(speeds) * (1 - STREAM))] if speeds else 0.0
        self.currents = []
        for flow in flows:
            # Where it would go faster than that, it goes the same way at that pace.
            pace = CURRENT / max(full, _speed(flow)) if full else 0.0
            self.currents.append([round(side * pace, 4) for side in flow] if pace and any(flow) else None)
        self._set_streams()

    def _set_streams(self):
        """What share of what is dissolved in each tile goes to the ones beside it per update, as [from, to, share]."""
        self.streams = []
        for i, flow in enumerate(self.currents):
            if flow:
                left, right, top, bottom = flow
                row, column = divmod(i, self.columns)
                for out, across, down in ((right, 1, 0), (-left, -1, 0), (bottom, 0, 1), (-top, 0, -1)):
                    to = (row + down) % self.rows * self.columns + (column + across) % self.columns
                    if out > 0 and self.currents[to]:
                        self.streams.append([i, to, out * WEATHER_EVERY / TILE])

    def _main_current(self, open_sea):
        """The flow over each side of each tile of a current right round the world, or None if land is in the way.

        It is worked out as for water that seeps through a bed, easily here and hardly there, to somewhere always lower.
        """
        columns, rows = self.columns, self.rows
        bed = [math.exp(CHANNEL * v) if wet else 0.0
               for v, wet in zip(_smooth_field(self.rng, 8, 3, columns, rows), open_sea)]
        # Each side between two tiles of open sea: how easily water crosses it, and how much lower it is beyond the map's edge.
        fall_x, fall_y = 1.0, self.rng.uniform(-0.5, 0.5)
        sides = []
        for i in range(columns * rows):
            row, column = divmod(i, columns)
            mine = []
            for across, down in ((-1, 0), (1, 0), (0, -1), (0, 1)):
                to_row, to_column = row + down, column + across
                other = to_row % rows * columns + to_column % columns
                ease = 2 * bed[i] * bed[other] / (bed[i] + bed[other]) if bed[i] and bed[other] else 0.0
                fall = fall_x * (to_column // columns) + fall_y * (to_row // rows)
                mine.append((other, ease, fall))
            sides.append((mine, sum(ease for _, ease, _ in mine)))
        level = [0.0] * (columns * rows)
        order = [i for i, (_, ease) in enumerate(sides) if ease]
        for _ in range(SETTLING):
            most = 0.0
            for i in order:
                mine, total = sides[i]
                (a, ea, fa), (b, eb, fb), (c, ec, fc), (d, ed, fd) = mine
                change = (ea * (level[a] - fa) + eb * (level[b] - fb) + ec * (level[c] - fc) + ed * (level[d] - fd)) / total - level[i]
                level[i] += 1.9 * change
                most = max(most, abs(change))
            if most < 1e-7:
                break
        flows = []
        for i, (mine, _) in enumerate(sides):
            left, right, top, bottom = (ease * (level[i] - level[other] + fall) for other, ease, fall in mine)
            flows.append([-left, right, -top, bottom])
        fastest = max(map(_speed, flows))
        return [[side / fastest for side in flow] for flow in flows] if fastest > 1e-3 else None

    def current(self, x, y):
        """How far the water at a place moves things per tick, across and down."""
        flows = self.currents[self.tile(x, y)]
        if not flows:
            return 0.0, 0.0
        left, right, top, bottom = flows
        return left + (right - left) * (x % TILE) / TILE, top + (bottom - top) * (y % TILE) / TILE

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
        """Well up, spread, go with the current and go stale."""
        old = self.broth
        new = [b * BROTH_LASTS for b in old]
        for tile, near in self.waters:
            new[tile] += MIXING / 4 * sum(old[n] - old[tile] for n in near)
        self._flow(old, new)
        for tile in self.wells:
            new[tile] += VENT_YIELD
        self.broth = [min(MOST_BROTH, max(0.0, b)) for b in new]
        if self.swarms:
            self._swarm()

    def _swarm(self):
        """Move the swarms along, and gather what drifts elsewhere into them. There is no more broth for it, only in fewer places."""
        rng, homes = self.rng, {}
        for swarm in self.swarms:
            swarm[2] += rng.gauss(0, SWARM_TURNS)
            x, y = swarm[0] + math.cos(swarm[2]) * SWARM_SPEED * WEATHER_EVERY, swarm[1] + math.sin(swarm[2]) * SWARM_SPEED * WEATHER_EVERY
            if self.wraps:
                x, y = x % self.wide, y % self.high
            if (self.wraps or 0 <= x < self.wide and 0 <= y < self.high) and self.depth[self.tile(x, y)] > 0.15:
                swarm[0], swarm[1] = x, y
            else:
                swarm[2] += math.pi * rng.uniform(0.6, 1.4)      # back from the shore
            homes.update((tile, MOST_BROTH - self.broth[tile]) for tile in self._tiles_near(swarm[0], swarm[1], SWARM_REACH) if self.depth[tile])
        room, wells = sum(homes.values()), self._wells
        loose = [i for i, _ in self.waters if i not in wells and i not in homes]
        gathered = min(room, SWARM_GATHERS * sum(self.broth[i] for i in loose))
        if gathered <= 0:
            return
        kept = 1 - gathered / sum(self.broth[i] for i in loose)
        for i in loose:
            self.broth[i] *= kept
        for i, space in homes.items():
            self.broth[i] += gathered * space / room

    @property
    def _wells(self):
        return set(self.wells)

    def _flow(self, old, new):
        """Send what is dissolved in the water along with the current, from `old` into `new`."""
        for tile, to, share in self.streams:
            gone = old[tile] * share
            new[tile] -= gone
            new[to] += gone

    def _renew(self):
        old = self.fertility
        new = [f + (natural - f) * RENEWAL for f, natural in zip(old, self.natural)]
        for tile, near in self.waters:
            # Trading a quarter share across each edge keeps the total the same.
            new[tile] += MIXING / 4 * sum(old[n] - old[tile] for n in near)
        self._flow(old, new)
        self.fertility = [min(1.0, max(0.0, f)) for f in new]

    def weather(self):
        """Move storms along, wet the ground under them, dry it elsewhere, and renew fertility."""
        if self.plain:
            return
        self._renew()
        if self.vents and VENT_SPEED and self.updates * WEATHER_EVERY >= VENTS_WAIT:
            self._creep()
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
