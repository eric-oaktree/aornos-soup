"""The world: light falls, plants grow, animals eat, everything breeds and dies.

Life starts as leafy specks in the water. There is no fitness score. A creature's DNA spreads only if it gathers enough
energy to copy itself before it starves, is eaten, or grows old.

    uv run world.py --ticks 5000 --seed 1     run without a display and print counts
    uv run world.py --ticks 50000 --save      keep the world, and its run in the museum
    uv run world.py --classic                 start with ready-made plants, animals and hunters instead
"""
import argparse
import math
import random
import signal
from dataclasses import replace
from collections import defaultdict

import museum
from body import body_plan
from chronicle import EVERY
from creatures import (ABSORB, ALL_SPEED, ANCESTOR, FIRST_BRAIN, FIRST_LEAF, FISH, HUNTER, LEAFY_GUT, LOUDEST, LUNGE, MOVE_COST, PLANT, FRUIT_HOLDS, SCATTER, SOAKER, STUNG_KEPT, THREADS_KEEP,
                       TOLERANT_GUT, VOICE_COST,
                       WATER_PLANT, WAYS, Creature, Remains)
from genome import FIELDS, GENE_SIZE
from mating import chance, likeness, mix
from metabolism import metabolism
from museum import Line, Museum
from nerves import first_wires, inherit
from settings import LENGTHS, RANGES, SIZES, Settings
from terrain import CURRENT, WEATHER_EVERY, Terrain

CELL = 50               # size of a grid square; also the patch plants compete for light in
LIGHT = 1.40            # energy reaching each grid square per tick
SEEDLING = 0.15         # how well a newborn's leaves compete for light with those already there
OVERTOPS = 0.7          # how much more light each leaf gets on a plant with more of them, which spread over those of its smaller neighbors
ESTABLISHED = 300       # age at which they compete as equals
LEAF_HALF = 8.0         # leaf area that catches half the light in a square
DEEP_SHADE = 0.6        # share of light lost at full depth
THIRST = 0.004          # water lost per tick per unit of leaf area
DRINK = 0.15            # water gained per tick per unit of root area in wet soil
CHOKE = 0.03            # share of full health lost per tick with no breath at all
YOUNG_UNTIL = 400       # age when parent and child stop recognizing each other
CARE_RANGE = 150        # how far apart they can sense each other
LOOK_AHEAD = 30         # how far in front the ground is felt out
STRESS_MUTATES = 3.0    # how many times as much the children of the most hard-pressed parents mutate. Some bacteria do this
                        # when starving: copying with care pays when life is good, and trying something new when it isn't
STRESSED = 0.1          # how hard a parent's life has to have been since its last child, for its young to be sure of some change to their nerves
FIRST_WIRES = 3         # weak wires that each of the first cells has, all different
STRAIN_EVERY = 10       # ticks between checks on how life is going
STRAIN_TAKES, STRAIN_LASTS = 40, 400     # ticks for a hard time to mostly tell, and to mostly get over one. It has to last,
                        # as nothing breeds until it has the energy, and by then the worst is over
# Where one kind of creature stays, what ails it builds up in the ground and the water, as pests do under a tree of their own kind. Nothing else
# minds, so others can move in, and it gets away by moving on, thinning out or turning into something else. A kind is the first word of a name:
# there are hundreds of species at a time, and with a new one for every small mutation none would be around for long enough.
WEAR_EVERY = 50         # ticks between checks on who has been where
WEAR_PATCH = 70         # how wide each patch of ground is that is counted by itself
WEAR_TAKES = 6000       # ticks in which each creature on a patch adds 1 to the wear for its kind
WEAR_LASTS = 30000      # ticks that it takes to fade to about a third
WEAR_FREE = 3.0         # wear that does no harm
WEARS = 0.03            # how much more it takes to stay alive, per unit of wear beyond that
MUTATION_RATE = 0.3     # compared with the breeder; too high and good DNA decays faster than it spreads
MATURE = 0.04           # share of its natural lifespan before a creature can breed
TALL = 3.0              # how many times more light the tallest plants can claim, on top of their own share
SKIN_THIRST = 0.026     # water an animal loses per tick on land per unit of skin, less on damp ground
DAMP_SAVES = 0.7        # share of that saved on the wettest ground
FOOD_WATER = 0.5        # water in food, per unit of energy
PARCH = 0.02            # share of full health lost per tick with no water left
MAX_POPULATION = 3500   # in a medium world. Keeps the simulation responsive
FILLED = 0.85           # share of that which plants and broth feeders can fill. There are so many that they would leave no room for animals to breed
HEAL_RATE = 0.01        # share of full health regained per tick
HEAL_RESERVE = 0.1      # no healing with less energy than this multiple of the build cost
DORMANT_AT = 0.4        # with less energy than this multiple of its build cost, and falling, it goes dormant if it can,
PARCHED = 0.25          # or with less than this share of its water,
STIFLED = 0.5           # or when it is this far from breathing at all
WAKE_AT = 0.8           # and this much energy wakes it early
SPELL = 120             # ticks it stays dormant before looking about again
WATCH = 40              # ticks it looks about for
BREED_WAIT = 25         # ticks between attempts
MATE_RANGE = 60         # how near two creatures have to be to breed together
MATE_RESERVE = 0.6      # energy each must have left afterwards, in multiples of its build cost
SUITORS = 5             # most of those near enough that one looks into
LONE_COST = 1.25        # what a child costs a parent on its own, compared with what two would split
SEED_COST = 0.1         # extra energy to throw seeds the typical distance, as a share of the child's price
TUMBLE = 60             # degrees a full tumble turns, on average, per tick
TWITCH_EVERY = 4        # ticks between decisions of a creature with only innate nerves. The rest think every tick, but how life is
                        # going, and where a tumble leaves them, change at this pace for all, and all move every tick. Any
                        # difference here makes a first wire a handicap, however useful, and then nothing evolves nerves
ACHE = 0.4              # share of its pain that lasts from one such time to the next
RECENT, USUAL = 0.1, 0.02   # how quickly a creature's sense of its income, now and lately, is updated
SIP_EVERY = 4           # ticks between feeds for a mouth with no nerves to work it
ROOTED_EVERY = 4        # ticks between turns of anything rooted in the ground, which live through them all at once.
                        # It goes nowhere, so it has little to miss, and it saves a lot of work. The two above have
                        # to be multiples of this
ROOT_REACH = 0.5        # depth at which roots can no longer touch the bottom
ROOT_HALF = 1.0         # root area that gets half of what the silt there offers
FEEDS_SOIL = 0.01       # fertility a tile gains per unit of energy that rots there
USES_SOIL = 0.003       # fertility a tile loses per unit of energy grown there. Less than comes back,
                        # since most of what a plant catches is burned to stay alive
TRAP_ENERGY = 0.2       # share of the usual energy that a rooted plant gets from its meals. Like a sundew,
TRAP_WASTE = 0.3        # and leaves with a mouth among them waste this much of the light that it costs them, even alone
TRAP_FEEDS = 0.5        # it eats mostly for what its soil lacks: this share of a meal is fertilizer to it
FED_USED = 0.6          # fertilizer that it takes to grow one unit of energy
FED_HALF = 0.05         # how much of it, in multiples of its full build cost, makes up for half of what the soil lacks
# A filter catches what the water brings through it, so it goes by how fast water passes: by swimming, or by holding fast in a current.
STILL = 0.5             # what one that just hangs there gets, compared with a first cell going at its ease
FLOW = 2.5              # how much more it could get if water shot through it
FLOW_HALF = 0.3         # water going past, in units per tick, that brings half of that
RIPENS = 0.015          # energy per tick that each unit of fruit takes up until it is ripe
PICKS = 0.5             # energy that each unit of mouth picks per tick
SEED_TRIES = 3          # places around the carrier that a seed may land in, before it falls by its parent like any other
CARRIED_FOR = 300       # ticks that seeds stay with whatever ate the fruit
DECAY = 0.05            # energy that each unit of threads takes from the dead per tick. Rotting is slow: jaws strip a body long before threads do,
                        # but not of its wood
SIDEWAYS = 0.3          # how fast something shifts sideways or back onto its food, compared with straight ahead
SOAK = 0.2              # share of the broth around it a creature soaks up per tick, for a body of mass 1
SOAK_KEPT = 0.85        # share of that which feeds it. It is thin fare, so there is something to gain by finding another way to live
LEAK = 0.05             # share of what plants grow in water that leaks out as broth
CRUMBS = 0.4            # share of what rots or is wasted in water that turns to broth
ROT = 1 / 3000          # share of a dead body that rots away per tick with nothing to eat it. Flesh lasts 3,000 ticks, about two
                        # lifetimes, so a fresh kill is a feast but old ones don't lie about for long
WOOD_LINGERS = 0.8      # how much slower dead wood rots than the rest. Only threads can live on it
HEAP_EVERY = 10         # ticks between piling up remains that lie on the same tile
SMOTHER = 0.3           # light that remains block, as leaf area per unit of mass
STUMP = 0.1             # with less than this share of it left above ground, a plant is too low to see. Otherwise the nearest one
                        # keeps drawing the eye of whatever just ate it
REACH = 0.5             # creatures this close count as touching
DAZZLE_RANGE = 50       # how close striped creatures must be to each other to confuse whoever is watching
DAZZLE_CROWD = 3        # how many others it takes for the full effect
DAZZLE_ERROR = 70       # degrees they are misjudged by then, typically
MAX_TURN = 60           # degrees that nerves can ask to turn by
NIMBLE, TURN_MASS = 40, 8   # degrees that the smallest body can turn per tick, and the mass that turns half as fast
ATTENTION = 10          # ticks that an animal goes on after something it has lost sight of, as while it swings round past a gap between its eyes
BORED, USELESS = 200, 0.05     # ticks that it takes no notice of something still that it touched and found no use as food, and the least use
DISTRACTS = 0.5         # how near something else has to be, compared with that, to draw it away
SMELL_HALF = 60.0       # amount of scent that smells half as strong as possible
BROTH_SMELLS = 8.0      # how strongly each unit of energy dissolved in the water smells, to what lives on it
BLOOM_HARM = 0.02      # share of full health an animal loses per tick in the thick of a poison bloom. Healing takes half of that back
                        # near the edge. Plants don't mind it
SICKEN_EVERY = 4        # ticks between checks for whether one has. It has to be a multiple of ROOTED_EVERY
POOL_HARM = 0.04        # and in the middle of a poison pool, which kills in about 35 ticks
BLOOM_STINKS = 80.0     # how foul one smells from up close, as an amount of scent
SAMPLE_EVERY = 20       # ticks between population samples
MAX_SAMPLES = 300
WANDER_EVERY = 400      # ticks between checks for a way of life that has died out
WANDERERS = 6           # how many arrive to restart it

# (DNA, how many, whether each gets its own color)
FOUNDERS = (
    (PLANT, 260, False),
    (WATER_PLANT, 120, False),
    (ANCESTOR, 100, True),
    (FISH, 50, True),
    (HUNTER, 8, False),
)
ORIGINS = ((SOAKER + FIRST_BRAIN + metabolism(), 150, False),)     # ordinary in every way, but free to change
FIND_LIGHT = 1 / 1600   # chance per birth of the first leaf, while nothing in an origins world lives on light. That is
                        # in a medium world: small ones have fewer births, so each has a better chance.
                        # Plain mutation gets there too, but can take 40,000 ticks. Once the light is
                        # taken there are no more such gifts, so eaters are left to be eaters
NIGHT_SIGHT = 0.35      # how far eyes see at midnight, compared with noon
LAND_LIGHT = 1.5        # how much brighter origins land is than its water, which dims light even near
                        # the top. Plants there still have to find water
ORIGINS_LIGHT = 0.4     # its light, compared with LIGHT. Specks need so little that in full light
                        # they fill the world, crowding costs nothing and eating gains nothing


def _bounce(at, length):
    """A place along a line with a wall at each end, for something that went to `at`."""
    if at < 0:
        at = -at
    elif at >= length:
        at = 2 * length - at
    return min(max(at, 0.0), length - 1e-6)


class World:
    def __init__(self, seed=None, founders=None, plain=False, origins=True, settings=None):
        """`origins` starts from SOAKER alone, which lives on food dissolved in the water, until
        one of its descendants finds how to live on light. It has what the first steps toward
        animals need: water moves things about, tides bare the shore, land is bright, and
        mouths feed without nerves to work them.
        Without it a world starts with ready-made plants and animals, which is handy for tests.
        `settings` says all this and more, and replaces `seed` and `origins`. Only origins worlds have seasons and nights.
        A `blank` one is an origins world that nothing lives in until something is released into it.
        """
        if settings is None:
            settings = Settings.make({'seed': seed, 'start': 'origins' if origins else 'classic'})
        seed, origins = settings.seed, settings.start != 'classic'
        if plain or not origins:
            settings = replace(settings, seasons=0.0, nights=0.0)
        self.settings = settings
        self.prepare()
        first = founders is None and origins
        if founders is None and settings.start == 'blank':
            founders = ()
        if founders is None:
            area = settings.width * settings.height / (SIZES['medium'][0] * SIZES['medium'][1])
            founders = [(dna, max(1, round(count * area)), varied) for dna, count, varied in (ORIGINS if origins else FOUNDERS)]
        self.rng = random.Random(seed)
        land = (settings.water, settings.tide, settings.vents, settings.blooms) if origins else ()
        self.terrain = Terrain(self.rng, plain, *land, width=settings.width, height=settings.height, wraps=settings.wrap)
        self.tick = 0
        self.births = self.paired = 0   # how many there have been, and how many of them had two parents
        self.turn()
        self.creatures = []
        self.remains = []
        self.museum = Museum(random.Random(seed))   # its own dice, so fossils don't change history
        self.niches = {}    # (role, lives in water) -> (DNA, line) of the latest to raise two children
        self.lit = False    # whether anything alive has leaves
        self.light_found = None     # the tick when something first did, if nothing did at the start
        self.arrivals = []  # [tick, role, lives in water] for each group of wanderers
        self.history = []   # [tick, how many live each of WAYS, all in water]
        for dna, count, varied in founders:
            for _ in range(count):
                dna = list(dna)
                if varied:  # so there are several families from the start
                    dna[FIELDS.index('hue')] = self.rng.random()
                founder = self.add(first_wires(dna, self.rng, FIRST_WIRES) if first else dna)
                role, water = niche = self._niche(founder)
                # Broth feeders breathe anywhere, but are only ever at home in water.
                founder.line.origin = 'broth feeders' if role == 'soaker' else f'{"water" if water else "land"} {role}s'
                self.niches[niche] = dna, founder.line
        self.wear = self.fresh_ground()
        self._sample()

    def add(self, dna, parent_line=None):
        """Place a new creature somewhere random that suits it, if there is anywhere."""
        rng = self.rng
        creature = Creature(list(dna), facing=rng.uniform(0, 360))
        for _ in range(60):
            creature.x, creature.y = rng.uniform(0, self.width), rng.uniform(0, self.height)
            if self._suits(creature):
                break
        creature.line = Line(creature.id, parent_line, self.tick, 'arrivals from the breeder')
        creature.line.species = self.museum.classify(creature, self.tick, parent_line, creature.dna)
        if parent_line is None and creature.vitals['light']:
            self.lit = True     # it was put here, so nothing alive found out how to live on light
        self._welcome(creature)
        return creature

    @staticmethod
    def _niche(c):
        """Its way of life: role, and whether it is built for water."""
        if c.lives_on_light:
            return 'plant', not c.vitals['roots']
        return c.role, c.vitals['breathe_water'] > c.vitals['breathe_air']

    def _wander_in(self):
        """If a way of life has died out, a few of its last successful kind arrive.

        The world is small enough for bad luck to end a whole group, as on an island.
        """
        alive = {self._niche(c) for c in self.creatures}
        for niche, (dna, line) in self.niches.items():
            if niche not in alive:
                for _ in range(WANDERERS):
                    self.add(dna, line)
                self.arrivals.append([self.tick, *niche])

    def _suits(self, c):
        tile = self.terrain.tile(c.x, c.y)
        depth, rock = self.terrain.depth[tile], self.terrain.rock[tile]
        if c.is_plant:
            return bool(depth) != bool(c.vitals['roots']) and not rock
        if c.role == 'soaker' and self.origins and self.terrain.broth[tile] < 1:
            return False
        return c.breath(depth) > 0.95 and c.top_speed(depth, rock) > 0.6 * ALL_SPEED * max(c.vitals['speed'], c.vitals['swim'])

    def _welcome(self, creature):
        creature.leafy_line |= creature.vitals['light'] > 0
        if creature.leafy_line and not self.lit:
            self.lit = True
            if self.tick and self.light_found is None:
                self.light_found = self.tick
        creature.lifespan = creature.longevity * self.rng.uniform(0.6, 1.4)
        creature.next_breeding = self.rng.randint(1, BREED_WAIT) + int(creature.longevity * MATURE)
        self.creatures.append(creature)

    def counts(self):
        tally = dict.fromkeys(WAYS, 0)
        for c in self.creatures:
            tally[c.role] += 1
        return tally

    def _sample(self):
        depth, tile = self.terrain.depth, self.terrain.tile
        in_water = sum(depth[tile(c.x, c.y)] > 0.3 for c in self.creatures)
        self.history.append([self.tick, *self.counts().values(), in_water])
        del self.history[:-MAX_SAMPLES]

    def prepare(self):
        """Set what follows from the settings alone, for a new world or a loaded one."""
        self.origins = self.settings.start != 'classic'
        self.width, self.height, self.wraps = self.settings.width, self.settings.height, self.settings.wrap
        self.most = round(MAX_POPULATION * self.width * self.height / (SIZES['medium'][0] * SIZES['medium'][1]))
        # Distances and grid squares are worked out the short way round. With walls, they are worked out
        # as if the world were part of one so big that the other way is never the short one.
        room = 1 if self.wraps else 4
        self.columns, self.rows = self.width * room // CELL, self.height * room // CELL
        self.spans = self.width * room, self.height * room, self.width * room / 2, self.height * room / 2
        self.usual_light = LIGHT * self.settings.light * (ORIGINS_LIGHT if self.origins else 1)

    def turn(self):
        """Set the light for the time of day and year. It averages out to the usual."""
        nights = self.settings.nights
        self.daylight = self.terrain.daylight(self.tick, nights)
        self.sight = 1 - (1 - NIGHT_SIGHT) * (1 - self.daylight)
        self.light = (self.usual_light * self.daylight / (1 - nights / 2)
                      * self.terrain.season(self.tick, self.settings.seasons))

    # --- one tick ---

    def step(self):
        self.tick += 1
        self.turn()
        grid = defaultdict(list)
        for c in self.creatures:
            grid[int(c.x // CELL), int(c.y // CELL)].append(c)
        for r in self.remains:
            self._waste(r, r.rot(ROT * (1 - WOOD_LINGERS * r.vitals['woody'])))
            if self.origins:
                self._float(r)
            grid[int(r.x // CELL), int(r.y // CELL)].append(r)
        if self.origins and self.tick % WEAR_EVERY == 0:
            self._wear_out()
        if self.tick % HEAP_EVERY == 0:
            self._pile_up()

        if self.tick % WEATHER_EVERY == 0:
            self.terrain.weather()
        self._shine(grid)
        newborns = []
        for c in list(self.creatures):
            if not c.alive:
                continue  # eaten earlier this tick
            c.age += 1
            if not c.held or c.age % ROOTED_EVERY == 0:
                self._live(c, grid, ROOTED_EVERY if c.held else 1)
            room = len(self.creatures) + len(newborns) < self.most * (FILLED if c.vitals['light'] or c.role == 'soaker' else 1)
            if room and self._fertile(c) and c.energy > c.build_cost * c.breed_at:
                child = self._breed(c, grid)
                if child:
                    newborns.append(child)
                    self.births += 1
                    self.paired += len(child.parentage) > 1

        self.remains = [r for r in self.remains if r.alive]
        survivors = []
        for c in self.creatures:
            if c.alive and c.age < c.lifespan:
                survivors.append(c)
            else:
                self.remains.append(Remains(c))
                tile = self.terrain.tile(c.x, c.y)
                self.museum.consider(c, self.tick, self.terrain.depth[tile], self.terrain.rock[tile],
                                     self.terrain.moisture[tile])
                c.die()
        self.creatures = survivors
        for child in newborns:
            self._welcome(child)
        if self.tick % WANDER_EVERY == 0 and not self.origins:
            self._wander_in()
        if self.tick % SAMPLE_EVERY == 0:
            self._sample()
        if self.tick % EVERY == 0:
            self.museum.chronicle.look(self)
            self.museum.forget(self.creatures)

    def fresh_ground(self):
        """Ground that nothing has worn out: for each patch, how much it is worn for each kind."""
        return [{} for _ in range(math.ceil(self.width / WEAR_PATCH) * math.ceil(self.height / WEAR_PATCH))]

    def _wear_out(self):
        """Wear out the ground for the kinds that are on it, and let each creature feel how worn its place is."""
        columns, rows, lasts = math.ceil(self.width / WEAR_PATCH), math.ceil(self.height / WEAR_PATCH), 1 - WEAR_EVERY / WEAR_LASTS
        for i, patch in enumerate(self.wear):
            if patch:
                self.wear[i] = {kind: left for kind, worn in patch.items() if (left := worn * lasts) > 0.05}
        for c in self.creatures:
            column, row = min(columns - 1, int(c.x // WEAR_PATCH)), min(rows - 1, int(c.y // WEAR_PATCH))
            patch, kind = self.wear[row * columns + column], c.line.species.name.split()[0]
            patch[kind] = worn = patch.get(kind, 0.0) + WEAR_EVERY / WEAR_TAKES
            c.worn = WEARS * max(0.0, worn - WEAR_FREE)

    def _live(self, c, grid, ticks):
        """Everything a creature does in a tick but breed, or in several `ticks` at once if it is rooted."""
        if c.age % ROOTED_EVERY == 0:       # only then, so that no tick is lived twice or left out
            c.held = self._anchored(c)
        if c.vitals['dormancy']:
            self._rest(c, ticks)
        # A stump has less to keep alive than a whole plant, and lost leaves need no upkeep.
        need = c.health / c.vitals['health'] if c.held else 1.0
        if c.lost and c.vitals['light']:
            leaves = c.leaf_upkeep
            need = need * (1 - leaves) + c.foliage * leaves
        c.energy -= c.upkeep * c.activity * need * ticks * (1 + c.worn)
        self._breathe(c, ticks)
        if self.origins and not c.is_plant:
            self._dry(c, ticks)
        if (self.terrain.blooms or self.terrain.pools) and c.age % SICKEN_EVERY < ticks and not c.is_plant:
            self._sicken(c)
        if c.bleeding or c.venom:
            c.suffer(ticks)
        else:
            self._heal(c, ticks)
        if not c.dormant:
            c.grow_up()
        if c.age % STRAIN_EVERY < ticks:
            worse = c.hardship - c.strain
            c.strain += worse * STRAIN_EVERY / (STRAIN_TAKES if worse > 0 else STRAIN_LASTS)
            c.ordeal = max(c.ordeal, c.strain)
        if c.parents and c.age >= YOUNG_UNTIL:
            c.leave_home()
        if self.origins:
            self._drift(c)
            self._soak(c, ticks)
        if c.can_act and not c.dormant:
            if not c.simple:
                self._act(c, grid, ticks)
            elif c.age % TWITCH_EVERY == 0:
                self._twitch(c)
            elif c.pace and not c.clinging:
                self._swim(c, c.facing, c.pace, self.terrain.depth[self.terrain.tile(c.x, c.y)])
        if self.origins and c.vitals['bite'] and not c.dormant and not c.nerves.bites and c.age % SIP_EVERY == 0:
            self._sip(c, grid)
        if c.vitals['fruit'] and c.grown:
            self._ripen(c, ticks)
        if c.vitals['threads'] and c.age % SIP_EVERY < ticks and not c.dormant:
            self._decompose(c, grid)
        if c.vitals['sting'] and c.age % SIP_EVERY < ticks and not c.dormant and not c.sated and self.terrain.depth[self.terrain.tile(c.x, c.y)]:
            self._snare(c, grid)

    @staticmethod
    def _ripen(c, ticks):
        """Put some of its energy into fruit, if it has more than its body cost."""
        fruit = c.vitals['fruit']
        amount = min(fruit * RIPENS * ticks, fruit * FRUIT_HOLDS - c.ripe, c.energy - c.build_cost)
        if amount > 0:
            c.energy -= amount
            c.ripe += amount

    def _decompose(self, c, grid):
        """Take up whatever dead matter its threads touch, wood included. It takes no mouth."""
        reach = c.radius + 15
        columns, rows = self.columns, self.rows
        wants = most = c.vitals['threads'] * DECAY * SIP_EVERY
        for gx in range(int((c.x - reach) // CELL), int((c.x + reach) // CELL) + 1):
            for gy in range(int((c.y - reach) // CELL), int((c.y + reach) // CELL) + 1):
                for other in grid.get((gx % columns, gy % rows), ()):
                    if wants > 0 and other.role == 'remains' and other.alive:
                        distance, direction = self._offset(c, other)
                        if distance > c.span + other.radius + REACH:
                            continue
                        can = min(wants, most * c.entangles(c.threads, distance, direction, other.radius))
                        if not can:
                            continue
                        worth = other.build_cost * other.left + other.energy
                        taken = other.rot(other.left * can / worth if worth > can else 1.0)
                        wants -= taken
                        c.gain(taken * THREADS_KEEP, 'remains')
                        c.water = min(c.vitals['tank'], c.water + taken * FOOD_WATER)
                        self._waste(c, taken * (1 - THREADS_KEEP))

    def _snare(self, c, grid):
        """Let its tentacles sting the best prey that is touching them. The only family it spares are its parents, young, brothers and sisters."""
        reach = c.span + 15
        columns, rows = self.columns, self.rows
        best, richest, hold = None, 0.0, 0.0
        for gx in range(int((c.x - reach) // CELL), int((c.x + reach) // CELL) + 1):
            for gy in range(int((c.y - reach) // CELL), int((c.y + reach) // CELL) + 1):
                for other in grid.get((gx % columns, gy % rows), ()):
                    if other is not c and other.alive and (other.role == 'remains' or not c.close_kin(other)):
                        distance, direction = self._offset(c, other)
                        if distance > c.span + other.radius + REACH:
                            continue
                        caught = c.entangles(c.stings, distance, direction, other.radius)
                        worth = caught * c.snares(other) * c.willing(other)
                        if worth > richest:
                            best, richest, hold = other, worth, caught
        if best:
            taken = c.sting(best, SIP_EVERY * hold * c.willing(best))
            kept = STUNG_KEPT * (1 - LEAFY_GUT * c.vitals['leafiness']) * (1 - TOLERANT_GUT * c.vitals['tolerant_gut'])
            c.gain(taken * kept, 'remains' if best.role == 'remains' and not best.hunted_by(c) else 'animals')
            self._waste(c, taken * (1 - kept))

    def _shine(self, grid):
        """Share each square's light by leaf area, so crowding means less for everyone.

        How much of its share a plant can use depends on the soil and its water.
        """
        ground = self.terrain
        self.lit = False
        for residents in grid.values():
            leafy = [c for c in residents if c.vitals['light']]
            working = [c.vitals['light'] * c.appetite * c.activity for c in leafy]
            area = sum(working)
            self.lit = self.lit or bool(leafy)
            # Whoever is there first gets the best light, so seeds that sprout in a crowd struggle,
            # and so does whoever stands under a tree.
            # Mouths cost their owners some of their share, which goes to their neighbors, so there is no more light in all.
            claims = [leaves ** (1 + OVERTOPS) * c.vitals['leaf_focus'] * min(1.0, SEEDLING + (1 - SEEDLING) * c.age / ESTABLISHED)
                      * (1 + TALL * c.vitals['height'] if c.vitals['height'] and self._anchored(c) else 1) for c, leaves in zip(leafy, working)]
            litter = sum(r.vitals['mass'] * r.left for r in residents if isinstance(r, Remains))
            caught = self.light * area / (area + LEAF_HALF + litter * SMOTHER) / (sum(claims) or 1)
            for c, claim in zip(leafy, claims):
                ticks = 1
                if c.held:
                    if (c.age + 1) % ROOTED_EVERY:
                        continue        # it gets all its light on its turn, which is later this tick
                    ticks = ROOTED_EVERY
                tile = ground.tile(c.x, c.y)
                depth = ground.depth[tile]
                share = caught * claim * ticks
                drunk = self._drink(c, depth, ground.moisture[tile], ticks)
                if not c.water and not c.vitals['roots']:
                    # Nothing holds it up or feeds it water here. With roots it would only stop growing until the rain.
                    c.health -= PARCH * c.vitals['health'] * c.activity
                growth = drunk * (0.3 + 1.1 * self._richness(c, tile, depth))
                if c.lost:
                    share *= c.foliage
                bright = 1 - DEEP_SHADE * depth if depth or not self.origins else LAND_LIGHT
                grown = share * growth * bright * (1 - TRAP_WASTE * (1 - c.vitals['leaf_focus']))
                leaked = grown * LEAK if depth and self.origins else 0.0
                ground.stir(tile, leaked)
                c.gain(grown - leaked, 'light')
                ground.enrich(tile, -grown * USES_SOIL)
                c.fed = max(0.0, c.fed - grown * FED_USED)

    def _richness(self, c, tile, depth):
        """The fertility a plant can get at. In the shallows, roots also reach the silt below, and prey makes up for poor soil."""
        fertility = self.terrain.fertility[tile]
        if c.fed:
            fertility += (1 - fertility) * c.fed / (c.fed + FED_HALF * c.adult_cost)
        if not depth or not (roots := c.vitals['feeds']) or depth >= ROOT_REACH:
            return fertility
        return fertility + (1 - fertility) * roots / (roots + ROOT_HALF) * (1 - depth / ROOT_REACH)

    @staticmethod
    def _drink(c, depth, moisture, ticks=1):
        """Update a plant's water and return how well it can grow, 0 parched to 1.

        Leaves lose water, roots take it from damp soil, and the stem stores it for
        dry spells. Under water there is always plenty, with or without roots.
        """
        tank = c.vitals['tank']
        if depth:
            c.water = tank
            return 1.0
        change = c.vitals['drinks'] * DRINK * moisture - c.vitals['light'] * THIRST * c.thirst * c.activity
        c.water = min(max(c.water + change * ticks, 0.0), tank)
        return min(1.0, c.water / tank * 3)

    def _breathe(self, c, ticks=1):
        breath = c.breath(self.terrain.depth[self.terrain.tile(c.x, c.y)])
        c.choking = 1 - breath
        if breath < 1:
            c.health -= c.choking * CHOKE * c.vitals['health'] * c.vitals['metabolic_pace'] * c.activity * ticks

    def _dry(self, c, ticks=1):
        """Animals lose water through their skin on land. Scales hold it in, and food has some."""
        tile = self.terrain.tile(c.x, c.y)
        if self.terrain.depth[tile]:
            c.water = c.vitals['tank']
            return
        skin = c.vitals['mass'] ** (2 / 3) * (1 - c.vitals['sealed']) * c.thirst * c.activity
        c.water = max(0.0, c.water - SKIN_THIRST * skin * (1 - DAMP_SAVES * self.terrain.moisture[tile]) * ticks)
        if c.vitals['drinks']:
            c.water = min(c.vitals['tank'], c.water + c.vitals['drinks'] * DRINK * self.terrain.moisture[tile] * ticks)
        if not c.water:
            c.health -= PARCH * c.vitals['health'] * c.activity * ticks

    def _sicken(self, c):
        """Poison blooms hurt animals, worst in the middle. An antidote saves them, wholly if it is strong. Called every SICKEN_EVERY."""
        span_x, span_y, half_x, half_y = self.spans
        worst = 0.0
        for bloom, harm in (*((b, BLOOM_HARM) for b in self.terrain.blooms), *((p, POOL_HARM) for p in self.terrain.pools)):
            dx, dy = (bloom[0] - c.x + half_x) % span_x - half_x, (bloom[1] - c.y + half_y) % span_y - half_y
            deep = 1 - (dx * dx + dy * dy) / (bloom[2] * bloom[2])
            if deep > 0:
                worst = max(worst, deep * self.terrain.bloom_strength(bloom) * harm)
        if worst:
            c.health -= worst * (1 - c.vitals['tolerant_gut']) * c.vitals['health'] * c.activity * SICKEN_EVERY

    @staticmethod
    def _rest(c, ticks=1):
        """Go dormant when things are going badly, and wake now and then to see whether they still are.

        A bite always wakes it. Time spent dormant hardly ages it.
        """
        bitten = c.bitten_by and c.age - c.bitten_at <= ticks
        stressed = c.choking > STIFLED or c.water < c.vitals['tank'] * PARCHED
        if c.dormant:
            c.lifespan += (1 - c.activity) * ticks
            if bitten or c.energy > c.build_cost * WAKE_AT and not stressed:
                c.wake(WATCH)
            elif c.age >= c.rest_until:
                if stressed:
                    c.sleep(SPELL)
                else:
                    c.wake(WATCH)
        elif bitten:
            pass
        elif stressed:
            c.sleep(SPELL)
        elif c.age >= c.rest_until:
            if c.energy < c.build_cost * DORMANT_AT and c.energy < c.energy_then:
                c.sleep(SPELL)
            else:
                c.wake(WATCH)

    def _heal(self, c, ticks=1):
        full = c.vitals['health']
        if c.health < full and c.energy > c.build_cost * HEAL_RESERVE:
            healed = min(full * HEAL_RATE * (1.0 if c.is_plant else c.vigor) * c.vitals['metabolic_pace'] * c.activity * ticks, full - c.health)
            c.health += healed
            c.lost = max(0.0, c.lost - healed / full)
            c.energy -= healed / full * c.build_cost

    def _act(self, c, grid, ticks=1):
        """Sense, think, then do what its nerves say. Whatever is rooted thinks once in several `ticks`, but does as much."""
        ground = self.terrain
        tile = ground.tile(c.x, c.y)
        depth = ground.depth[tile]
        senses, touching, family = self._sense(c, grid, depth, ticks)
        attacker = self._attacker(c)
        turn, go, wants_bite, wants_family, wants_feed, wants_defend, c.calling, c.clicking, tumble = c.nerves.think(senses)
        c.energy -= (c.calling + c.clicking) * VOICE_COST * c.upkeep * ticks
        if self._anchored(c):
            turn = go = tumble = c.reeling = 0.0        # roots hold it fast, and facing one way
        elif c.clinging:
            # It stays at a meal unless its own wiring drives it off.
            go = max(0.0, go - c.nerves.innate_go(c.nerves.state[0]))
        distance = go * c.top_speed(depth, ground.rock[tile])
        if tumble and c.age % TWITCH_EVERY < ticks:
            c.reeling += self.rng.gauss(0, TUMBLE * tumble) * math.sqrt(TWITCH_EVERY)
        wanted, most = turn * MAX_TURN + c.reeling, self._agility(c) * ticks
        turned = max(-most, min(most, wanted))
        c.reeling *= 1 - turned / wanted if wanted else 0.0     # the rest of a tumble comes later
        self._swim(c, c.facing + turned, distance, depth)

        target = touching if wants_bite and touching else family if wants_family else None
        if target and c.vitals['bite'] and not c.spares(target):
            self._close_in(c, target, ticks)
            self._eat(c, target, ticks * self._mouthing(c, target))

        if wants_defend and attacker and self._touching(c, attacker):
            c.fight(attacker, ticks)
        if wants_feed:
            near = [child for child in c.young if self._touching(c, child)]
            if near:
                c.feed(min(near, key=lambda child: child.energy / child.build_cost), ticks)

    def _pile_up(self):
        """Merge remains lying on the same tile, the smaller onto the larger."""
        heaps = {}
        for r in sorted(self.remains, key=lambda r: -r.health):
            if r.alive:
                heap = heaps.setdefault(self.terrain.tile(r.x, r.y), r)
                if heap is not r:
                    heap.add(r)
                    r.health = 0
        self.remains = list(heaps.values())

    def _anchored(self, c):
        """Whether it has roots in the ground, which hold it fast. They can't reach the bottom of deep water."""
        return c.vitals['roots'] > 0 and self.terrain.depth[self.terrain.tile(c.x, c.y)] < ROOT_REACH

    def _eat(self, c, target, strength=1.0):
        """Bite, keep what it can digest, and leave the rest as droppings."""
        if not strength:
            return      # no mouth of its is on it
        kept = c.digestion(target)
        if target.fruiting:
            # It picks the fruit and leaves the plant alone, and carries the seeds away.
            taken = min(target.ripe, c.vitals['bite'] * PICKS * strength)
            target.ripe -= taken
            target.carrier, target.carried_at = c, target.age
            c.gain(taken * kept, 'fruit')
            c.water = min(c.vitals['tank'], c.water + taken * FOOD_WATER)
            self._waste(c, taken * (1 - kept))
            return
        if target.role == 'remains' and kept:
            kept /= 1 - target.vitals['woody']      # it picks out the flesh, so there is no wood in what it swallows
        if self._waits(c):
            strength *= c.grip_on(target)
        source = 'plants' if target.lives_on_light else 'remains' if target.role == 'remains' and not target.hunted_by(c) else 'animals'
        taken = c.bite(target, strength * c.willing(target))     # bitter food is let go sooner
        if c.vitals['light'] and self._anchored(c):
            kept *= TRAP_ENERGY
            c.fed = min(c.adult_cost, c.fed + taken * TRAP_FEEDS)
            self._waste(c, taken * (1 - kept - TRAP_FEEDS))
        else:
            self._waste(c, taken * (1 - kept))
        c.gain(taken * kept, source)
        c.water = min(c.vitals['tank'], c.water + taken * FOOD_WATER)

    def _mouthing(self, c, other):
        """The share of its jaws that are on something."""
        return c.mouthing(*self._offset(c, other), other.radius)

    def _close_in(self, c, food, ticks=1):
        """Get its mouth to food that touches it elsewhere. Even with no nerves, whatever can move does this.

        It turns that way, and shifts over its food. That goes much faster straight ahead than sideways, so a mouth out in front is
        soon there, and one on the side or under the body takes longer.
        """
        if self._anchored(c) or not (c.vitals['swim'] or c.vitals['speed']) or not c.vitals['bite'] or c.spares(food) or self._mouthing(c, food):
            return
        tile = self.terrain.tile
        most = min(MAX_TURN, self._agility(c) * ticks)
        c.facing = (c.facing + max(-most, min(most, c.turn_to(self._offset(c, food)[1])))) % 360
        gap, way = c.short_of(*self._offset(c, food), food.radius)
        here = tile(c.x, c.y)
        ahead = SIDEWAYS + (1 - SIDEWAYS) * max(0.0, math.cos(math.radians(way - c.facing)))
        lunge = 1.0 if food.is_plant or food.role == 'remains' else 1 + LUNGE * c.vitals['flesh_jaws']
        step = min(gap, ticks * ahead * lunge * c.top_speed(self.terrain.depth[here], self.terrain.rock[here]) * c.freedom * c.vigor * (1 - c.vitals['hold']))
        x, y = self._place(c.x + math.cos(math.radians(way)) * step, c.y + math.sin(math.radians(way)) * step)
        if step and (c.vitals['speed'] or self.terrain.depth[tile(x, y)]):      # fins can't push it onto dry land
            facing = c.facing
            c.move(way, step)       # which has its cost, like any other
            c.x, c.y, c.facing = x, y, facing

    def _waits(self, c):
        """Whether it lives by waiting for prey to touch it, instead of chasing any."""
        return bool(c.vitals['light']) or self._anchored(c)

    def _waste(self, c, energy):
        """Let food that nothing kept feed the ground, and the broth if this is water."""
        tile = self.terrain.tile(c.x, c.y)
        self.terrain.enrich(tile, energy * FEEDS_SOIL)
        if self.origins:
            self.terrain.stir(tile, energy * CRUMBS)

    def _soak(self, c, ticks=1):
        """Take in broth through the skin."""
        broth, tile = self.terrain.broth, self.terrain.tile(c.x, c.y)
        if broth[tile] and self.terrain.depth[tile]:
            share = SOAK * c.vitals['soak'] * c.activity
            past = c.pace
            if c.vitals['hold']:
                past += c.vitals['hold'] * math.hypot(*self.terrain.current(c.x, c.y))
            share *= STILL + FLOW * past / (past + FLOW_HALF)
            share = min(0.5, share)
            taken = broth[tile] * (share if ticks == 1 else 1 - (1 - share) ** ticks)
            broth[tile] -= taken
            c.gain(taken * SOAK_KEPT, 'broth')
            self._waste(c, taken * (1 - SOAK_KEPT))

    def _drift(self, c):
        """Let the current carry it. Roots in the bottom stop it, and so does holding on to food, for what can move by itself.

        Everything goes along at the same pace, so what only drifts stays among the same neighbors, and has to swim to meet
        others. Something that can move faces its own way meanwhile; anything else turns with the water.
        """
        depth = self.terrain.depth
        here = depth[self.terrain.tile(c.x, c.y)]
        if not here or c.clinging or self._anchored(c):
            return
        across, down = self._carry(c, 1 - c.vitals['hold'])
        if not c.can_act and (across or down):
            c.facing = math.degrees(math.atan2(down, across)) % 360

    def _float(self, remains):
        if self.terrain.depth[self.terrain.tile(remains.x, remains.y)]:
            self._carry(remains)

    def _place(self, x, y):
        """Where something ends up that went to (x, y): across the edge, or bounced off the wall."""
        if self.wraps:
            return x % self.width, y % self.height
        return _bounce(x, self.width), _bounce(y, self.height)

    def _carry(self, c, share=1.0):
        """Move something along with this share of the current, and return which way it went."""
        across, down = (flow * share for flow in self.terrain.current(c.x, c.y))
        x, y = self._place(c.x + across, c.y + down)
        if not (across or down) or not self.terrain.depth[self.terrain.tile(x, y)]:
            return 0.0, 0.0
        c.x, c.y = x, y
        return across, down

    @staticmethod
    def _pain(c, ticks):
        """How much it hurts, 0 to 1: by the health it just lost, and fading after. Called every `ticks`."""
        hurt = min(1.0, max(0.0, c.last_health - c.health) / c.vitals['health'] * 10)
        if c.age % TWITCH_EVERY < ticks:    # until then it adds up, or slow harm such as drying out would hardly be felt
            c.last_health = c.health
            c.ache *= ACHE
        c.ache = max(hurt, c.ache)
        return c.ache

    @staticmethod
    def _gaining(c, ticks):
        """Whether it is earning more or less than it lately has, from -1 to 1. Called every `ticks`."""
        if c.age % TWITCH_EVERY < ticks:
            earned = sum(c.eaten.values())
            gained, c.earned = earned - c.earned, earned
            c.income += (gained / TWITCH_EVERY - c.income) * RECENT * TWITCH_EVERY
            c.usual_income += (gained / TWITCH_EVERY - c.usual_income) * USUAL * TWITCH_EVERY
        both = c.income + c.usual_income
        return (c.income - c.usual_income) / both if both > 1e-9 else 0.0

    def _sip(self, c, grid):
        """Feed on whatever is touching a mouth that no nerves control. The only family it spares are its parents, young, brothers and sisters."""
        reach = c.radius + 15
        columns, rows = self.columns, self.rows
        best, richest, waits = None, 0.0, self._waits(c)
        for gx in range(int((c.x - reach) // CELL), int((c.x + reach) // CELL) + 1):
            for gy in range(int((c.y - reach) // CELL), int((c.y + reach) // CELL) + 1):
                for other in grid.get((gx % columns, gy % rows), ()):
                    if other is not c and other.alive and self._touching(c, other) and not c.close_kin(other) and not c.spares(other):
                        worth = c.digestion(other) * c.hold(other) * c.cuts(other) * c.willing(other) * c.relish(other)
                        if waits:
                            worth *= c.grip_on(other)
                        if not self._mouthing(c, other):
                            worth /= 2      # it would have to turn first
                        if worth > richest:
                            best, richest = other, worth
        # It nibbles at a stripped plant in passing, but doesn't stay for it.
        c.clinging = best is not None and not best.stripped and bool(c.vitals['swim'] or c.vitals['speed'])
        if best:
            self._close_in(c, best, SIP_EVERY)
            self._eat(c, best, ABSORB * SIP_EVERY * self._mouthing(c, best))

    def _offset(self, c, other):
        """(distance, direction in degrees) from one creature to another, or to a bloom, the short way round."""
        span_x, span_y, half_x, half_y = self.spans
        x, y = other[:2] if isinstance(other, list) else (other.x, other.y)
        dx = (x - c.x + half_x) % span_x - half_x
        dy = (y - c.y + half_y) % span_y - half_y
        return math.hypot(dx, dy), math.degrees(math.atan2(dy, dx))

    def _touching(self, c, other):
        return self._offset(c, other)[0] <= c.radius + other.radius + REACH

    @staticmethod
    def _attacker(c):
        """Whatever recently bit it, or failing that, one of its young."""
        return c.attacker or next((child.attacker for child in c.young if child.attacker), None)

    def _sense_kin(self, c):
        """The young, attacker and parent senses, in SENSES order."""
        if c.young:
            c.young = [child for child in c.young if child.alive]   # some may have been eaten this tick
        def near_and_side(other):
            distance, direction = self._offset(c, other)
            reach = CARE_RANGE * (1 - other.vitals['masked'])       # family go by scent, so a mask hides it from them too
            if distance >= reach:
                return 0.0, 0.0
            return 1 - distance / reach, ((direction - c.facing + 180) % 360 - 180) / 180

        values = [0.0] * 7
        if c.young:
            child = min(c.young, key=lambda other: self._offset(c, other)[0])
            values[0], values[1] = near_and_side(child)
            values[2] = min(max(1 - child.energy / child.build_cost, 0.0), 1.0)
            values[3] = 1.0 if any(other.attacker for other in c.young) else 0.0
        attacker = self._attacker(c)
        if attacker:
            values[4] = near_and_side(attacker)[1]
        if c.parents:
            values[5], values[6] = max(map(near_and_side, c.parents))
        return values

    def _twitch(self, c):
        """What `_act` comes to for a creature with only innate nerves and no nose. It goes on that way for several ticks.

        Most of an origins world is like this, so it is worth a short cut.
        """
        pain = self._pain(c, TWITCH_EVERY)
        gaining = self._gaining(c, TWITCH_EVERY)
        c.pace = 0.0
        if c.clinging or self._anchored(c):
            return
        ground = self.terrain
        tile = ground.tile(c.x, c.y)
        go, tumble = c.nerves.reflex(gaining, pain, c.choking)
        turn = self.rng.gauss(0, TUMBLE * tumble) * math.sqrt(TWITCH_EVERY) if tumble else 0.0
        self._swim(c, c.facing + turn, go * c.top_speed(ground.depth[tile], ground.rock[tile]), ground.depth[tile])

    @staticmethod
    def _agility(c):
        """How many degrees it can turn in a tick. A big body takes longer to come about."""
        return NIMBLE / (1 + c.vitals['mass'] / TURN_MASS)

    def _attend(self, c, slot, nearest):
        """What it minds of what it sees, as (squared distance, direction, creature): what it already was after, or else the nearest.

        It keeps to that for as long as it sees it and a little longer, unless something else is much nearer. Without this it would turn to
        one thing, lose it in the gap between its eyes, turn back to another, and so on for good.
        """
        minded, seen = c.minding[slot]
        if minded is not None and minded is not nearest[2]:
            far, direction = self._offset(c, minded)
            if (minded.alive and not any(minded is thing for thing, _ in c.bored) and not minded.stripped and minded.above >= STUMP and minded.moving == (slot == 1) and far <= c.vitals['vision_range']
                    and nearest[0] > (DISTRACTS * far) ** 2):
                if c.can_see(minded.color, direction, far / (minded.visible * self.sight)):
                    seen = c.age
                if c.age - seen <= ATTENTION:
                    c.minding[slot] = minded, seen
                    return far * far, direction, minded
        c.minding[slot] = nearest[2], c.age
        return nearest

    def _swim(self, c, heading, distance, depth):
        """Move it under its own power, for a tick."""
        distance *= c.freedom * c.vigor * (1 - c.vitals['hold'])
        if depth and distance and not c.vitals['speed']:
            # It feels as far ahead as it would get in TWITCH_EVERY ticks. Any closer, and the tide leaves it on the beach.
            ahead, stride = math.radians(heading), distance * TWITCH_EVERY
            if not self.terrain.depth[self.terrain.tile(c.x + math.cos(ahead) * stride,
                                                        c.y + math.sin(ahead) * stride)]:
                heading, distance = heading + 180, 0.0      # fins can't push it onto dry land
        c.move(heading, distance)
        c.pace = distance
        if distance > 0.05:
            c.last_moved = c.age
        x, y = self._place(c.x, c.y)
        if not self.wraps and (x != c.x or y != c.y):      # it turns away from the wall
            ahead = math.radians(c.facing)
            across, along = math.cos(ahead), math.sin(ahead)
            c.facing = math.degrees(math.atan2(along if y == c.y else -along, across if x == c.x else -across)) % 360
        c.x, c.y = x, y

    def _sense(self, c, grid, depth, ticks=1):
        """Return (senses for its nerves, tastiest touched stranger or None, touched family or None)."""
        vitals = c.vitals
        smell_range = vitals['smell_range']
        hearing = vitals['hearing']
        widest = max(vitals['vision_range'], smell_range, c.radius * 2, hearing * LOUDEST)
        # Nearest of each sort, as squared distance (cheap to compare), direction, creature.
        still = moving = family = (math.inf, 0.0, None)
        touched = touched_family = None
        touched_family_gap = math.inf
        taste = bitter = 0.0
        scent = 0.0
        across = along = 0.0            # where the scent comes from
        sound = echo = (0.0, 0.0)       # closeness and direction
        alarm = 0.0
        sided = vitals['smell_sides']
        if c.bored:
            c.bored = [(thing, until) for thing, until in c.bored if until > c.age and thing.alive]
        dull = [thing for thing, _ in c.bored]

        # The margin covers neighbours with big bodies, or that moved since the grid was made.
        reach = widest + 15
        span_x, span_y, half_x, half_y = self.spans
        columns, rows = self.columns, self.rows
        if not (c.nerves.touches or c.sight or smell_range or hearing):
            grid = {}       # it would notice nobody, and most of the first cells are like that
        for gx in range(int((c.x - reach) // CELL), int((c.x + reach) // CELL) + 1):
            for gy in range(int((c.y - reach) // CELL), int((c.y + reach) // CELL) + 1):
                for other in grid.get((gx % columns, gy % rows), ()):
                    # This loop is most of the simulation's work, so cheap tests come first.
                    dx = (other.x - c.x + half_x) % span_x - half_x
                    dy = (other.y - c.y + half_y) % span_y - half_y
                    gap = dx * dx + dy * dy
                    contact = c.radius + other.radius + REACH
                    if (gap > widest * widest and gap > contact * contact) or other is c or not other.alive:
                        continue
                    kin = c.looks_like(other)
                    if gap <= contact * contact:
                        if kin:
                            if gap < touched_family_gap:
                                touched_family, touched_family_gap = other, gap
                        else:
                            worth = c.digestion(other) * c.hold(other) * c.cuts(other) * c.willing(other) * c.relish(other)
                            if worth < USELESS and c.sight is not None and not other.moving and other not in dull:
                                c.bored.append((other, c.age + BORED))
                                dull.append(other)
                            if worth and c.mouths and not self._mouthing(c, other):
                                worth /= 2      # it would have to turn first
                            if worth > taste:
                                touched, taste, bitter = other, worth, other.vitals['bitter']
                    if gap < smell_range * smell_range:
                        leafy, fleshy = other.scent(1 - math.sqrt(gap) / smell_range)
                        reeks = vitals['smell_leaf'] * leafy + vitals['smell_flesh'] * fleshy
                        scent += reeks
                        if gap and sided:
                            far = math.sqrt(gap)
                            across += reeks * dx / far
                            along += reeks * dy / far
                    if hearing:     # ears work all round, and in the dark
                        distance = math.sqrt(gap)
                        carries = hearing * other.loudness
                        if distance < carries:
                            close = 1 - distance / carries
                            if kin:
                                alarm = max(alarm, close if other.calling else 0.0)
                            elif close > sound[0]:
                                sound = close, math.degrees(math.atan2(dy, dx))
                        # Leaves are too soft to send back an echo.
                        if c.clicking and not kin and not other.is_plant and 1 - distance / hearing > echo[0]:
                            echo = 1 - distance / hearing, math.degrees(math.atan2(dy, dx))
                    if c.sight is None:
                        continue
                    nearest = family if kin else moving if other.moving else still
                    if gap >= nearest[0] or other.above < STUMP or other.stripped or nearest is still and other in dull:
                        continue
                    direction = math.degrees(math.atan2(dy, dx))
                    if not c.can_see(other.color, direction, math.sqrt(gap) / (other.visible * self.sight)):
                        continue
                    found = gap, direction, other
                    if kin:
                        family = found
                    elif other.moving:
                        moving = found
                    else:
                        still = found

        if c.sight is not None:
            still, moving = self._attend(c, 0, still), self._attend(c, 1, moving)

        danger = 0.0, 0.0
        if (self.terrain.blooms or self.terrain.pools) and (c.sight or smell_range):
            danger, foul = self._sense_blooms(c)
            scent -= foul
        if smell_range and vitals['filter']:
            broth, to_x, to_y = self._smell_broth(c)
            scent, across, along = scent + broth, across + to_x, along + to_y
        smell_side = (math.degrees(math.atan2(along, across)) - c.facing + 180) % 360 - 180 if sided and (across or along) else 0.0

        def near_and_side(found):
            gap, direction, other = found
            if other is None:
                return 0.0, 0.0
            if other.dazzles and other is moving[2]:
                direction += self._dazzle(c, other, grid)
            side = (direction - c.facing + 180) % 360 - 180
            return max(0.0, 1 - math.sqrt(gap) / vitals['vision_range']), side / 180

        def side(heard):
            return heard[0], ((heard[1] - c.facing + 180) % 360 - 180) / 180 if heard[0] else 0.0

        smell = scent / (abs(scent) + SMELL_HALF)
        # Compared with a few ticks ago, for by the tick it is mostly others milling about.
        smell_change = max(-1.0, min(1.0, (smell - c.last_smell) * 20))
        if c.age % TWITCH_EVERY < ticks:
            c.last_smell = smell
        heading = math.radians(c.facing)
        ahead = self.terrain.tile(c.x + math.cos(heading) * LOOK_AHEAD, c.y + math.sin(heading) * LOOK_AHEAD)
        depth_ahead, rock_ahead = self.terrain.depth[ahead], self.terrain.rock[ahead]
        size = 0.0
        if moving[2]:
            theirs = moving[2].vitals['mass']
            size = (theirs - vitals['mass']) / (theirs + vitals['mass'])
        senses = [1.0, self.rng.gauss(0, 1), max(0.0, 1 - c.energy / (c.build_cost * c.breed_at)),
                  self._pain(c, ticks), 1.0 if touched else 0.0, taste, bitter,
                  *near_and_side(still), *near_and_side(moving), size, *near_and_side(family),
                  *danger, *self._sense_kin(c), smell, smell_change, smell_side / 180, *side(sound), alarm, *side(echo),
                  self.daylight, c.choking, depth, max(0.0, depth_ahead - depth), max(0.0, depth - depth_ahead),
                  *self._feel_current(c), rock_ahead, self._gaining(c, ticks)]
        return senses, touched, touched_family

    def _feel_current(self, c):
        """(how fast the water flows, where it comes from), as whiskers feel it."""
        if not c.vitals['feels_current']:
            return 0.0, 0.0
        across, down = self.terrain.current(c.x, c.y)
        if not (across or down):
            return 0.0, 0.0
        side = (math.degrees(math.atan2(-down, -across)) - c.facing + 180) % 360 - 180
        return min(1.0, math.hypot(across, down) / CURRENT) * c.vitals['feels_current'], side / 180

    def _smell_broth(self, c):
        """How strongly what lives on broth smells it around, and where from, as (strength, across, down)."""
        ground, reach = self.terrain, c.vitals['smell_range'] / 2
        keen = (c.vitals['smell_leaf'] + c.vitals['smell_flesh']) * BROTH_SMELLS / 4
        east, west, south, north = (keen * ground.broth[ground.tile(c.x + dx, c.y + dy)]
                                    for dx, dy in ((reach, 0), (-reach, 0), (0, reach), (0, -reach)))
        return east + west + south + north, east - west, south - north

    def _sense_blooms(self, c):
        """((closeness, direction) of the nearest poison bloom it can see, and how foul they smell to it)."""
        near, side, foul = 0.0, 0.0, 0.0
        far, smells = c.vitals['vision_range'] * self.sight, c.vitals['smell_range']
        for bloom in (*self.terrain.blooms, *self.terrain.pools):
            distance, direction = self._offset(c, bloom)
            edge, strength = max(0.0, distance - bloom[2]), self.terrain.bloom_strength(bloom)
            side_on = (direction - c.facing + 180) % 360 - 180
            # So big a thing is seen whatever its color, by any eye that is turned its way.
            if edge < far and 1 - edge / far > near and (edge == 0 or any(row[int(side_on) % 360] for row in c.sight)):
                near, side = 1 - edge / far, side_on / 180
            if edge < smells:
                # It goes on getting worse toward the middle, so that a nose can tell the way out.
                foul += BLOOM_STINKS * strength * (1 - edge / smells) * (1 + max(0.0, 1 - distance / bloom[2])) / 2
        return (near, side), foul

    def _dazzle(self, c, target, grid):
        """How far `c` misjudges the direction of a striped creature on the move, in degrees.

        Stripes only confuse when there are others beside them, moving too.
        """
        crowd = 0
        columns, rows = self.columns, self.rows
        for gx in range(int((target.x - DAZZLE_RANGE) // CELL), int((target.x + DAZZLE_RANGE) // CELL) + 1):
            for gy in range(int((target.y - DAZZLE_RANGE) // CELL), int((target.y + DAZZLE_RANGE) // CELL) + 1):
                crowd += sum(other.dazzles and other.moving and other is not target and other is not c
                             and self._offset(target, other)[0] < DAZZLE_RANGE
                             for other in grid.get((gx % columns, gy % rows), ()))
        return self.rng.gauss(0, DAZZLE_ERROR * min(1, crowd / DAZZLE_CROWD)) if crowd else 0.0

    def _crowded(self, x, y, gap, grid):
        """Whether anything living on light is within `gap` of here."""
        span_x, span_y, half_x, half_y = self.spans
        columns, rows = self.columns, self.rows
        for gx in range(int((x - gap) // CELL), int((x + gap) // CELL) + 1):
            for gy in range(int((y - gap) // CELL), int((y + gap) // CELL) + 1):
                for other in grid.get((gx % columns, gy % rows), ()):
                    if other.alive and other.lives_on_light:
                        dx = (other.x - x + half_x) % span_x - half_x
                        dy = (other.y - y + half_y) % span_y - half_y
                        if dx * dx + dy * dy < gap * gap:
                            return True
        return False

    @staticmethod
    def _fertile(c):
        return c.alive and c.grown and not c.dormant and c.age >= c.next_breeding

    def _find_mate(self, c, grid):
        """The one nearby whose body is most like its own, out of those that could afford half a child, or None."""
        price = c.metabolism['birth_size'] * (1 + c.metabolism['child_energy']) / 2     # near enough, before it is conceived
        columns, rows = self.columns, self.rows
        near = []
        for gx in range(int((c.x - MATE_RANGE) // CELL), int((c.x + MATE_RANGE) // CELL) + 1):
            for gy in range(int((c.y - MATE_RANGE) // CELL), int((c.y + MATE_RANGE) // CELL) + 1):
                for other in grid.get((gx % columns, gy % rows), ()):
                    if (other is not c and other.role != 'remains' and self._fertile(other)
                            and other.energy > other.build_cost * (MATE_RESERVE + price)):
                        distance = self._offset(c, other)[0]
                        if distance <= MATE_RANGE:
                            near.append((distance, other.id, other))
        near.sort()
        def unlike(found):
            plan = found[2].plan
            return sum(abs(a - b) for a, b in zip(c.plan, plan)) / (sum(c.plan) + sum(plan)), found[:2]
        return min(near[:SUITORS], key=unlike)[2] if near else None

    def _breed(self, parent, grid):
        """Have a child, with a mate if one is near enough and like enough, or else alone."""
        parent.next_breeding = parent.age + BREED_WAIT
        rng = self.rng
        rooted = parent.lives_on_light
        throw = parent.seed_range if rooted else SCATTER
        angle, distance = rng.uniform(0, math.tau), rng.uniform(parent.radius, throw)
        if not parent.vitals['light']:
            # Only leaves make seeds, and only threads make spores. Anything else has its young at its side, and they have to move by themselves.
            distance = parent.radius + max(0.0, distance - parent.radius) * parent.vitals['spores']
        x, y = self._place(parent.x + math.cos(angle) * distance, parent.y + math.sin(angle) * distance)
        carrier = parent.carrier
        if carrier and (not carrier.alive or parent.age - parent.carried_at > CARRIED_FOR):
            carrier = parent.carrier = None
        if rooted and carrier:
            # Seeds that were eaten with the fruit come up wherever their carrier has got to, at no cost for throwing them.
            for turn in range(SEED_TRIES):
                way = angle + turn * math.tau / SEED_TRIES
                spot = self._place(carrier.x + math.cos(way) * (carrier.radius + turn * parent.spacing), carrier.y + math.sin(way) * (carrier.radius + turn * parent.spacing))
                if not self._crowded(*spot, parent.spacing, grid) and self.terrain.seed_can_reach(self.terrain.tile(parent.x, parent.y), self.terrain.tile(*spot)):
                    (x, y), throw = spot, 0.0
                    break
        if rooted and (self._crowded(x, y, parent.spacing, grid)
                       or not self.terrain.seed_can_reach(self.terrain.tile(parent.x, parent.y), self.terrain.tile(x, y))):
            return None
        mate = self._find_mate(parent, grid)
        if mate and rng.random() < chance(likeness(parent.dna, mate.dna)):
            child = self._conceive(parent, mate, x, y, throw)
            if child:
                return child
        return self._conceive(parent, None, x, y, throw)

    def _conceive(self, parent, mate, x, y, throw):
        """The child of one parent or two, if they can afford it."""
        rng = self.rng
        dna = mix(parent.dna, mate.dna, rng) if mate else parent.dna
        strain = (parent.strain + mate.strain) / 2 if mate else parent.strain
        dna = inherit(dna, rng, MUTATION_RATE * self.settings.mutation * (1 + (STRESS_MUTATES - 1) * strain),
                      max(p.ordeal for p in ((parent, mate) if mate else (parent,))) > STRESSED)
        # A leafy child costs more than a bare parent usually has, so the lucky one saves up for it.
        parent.first_leaf = self.origins and not self.lit and (parent.first_leaf or rng.random() < FIND_LIGHT / self.terrain.area)
        if parent.first_leaf:
            dna = dna[:GENE_SIZE] + FIRST_LEAF + dna[GENE_SIZE:]
        parents = (parent, mate) if mate else (parent,)
        child = Creature(dna, x, y, rng.uniform(0, 360), generation=max(p.generation for p in parents) + 1, newborn=True)
        child.energy = child.build_cost * parent.vitals['child_energy']
        price = child.build_cost + child.energy
        if child.vitals['light'] and not self.terrain.depth[self.terrain.tile(x, y)]:
            # A seed on dry land has only the water its parent could give it, so a line without roots soon dries out.
            child.water *= parent.water / parent.vitals['tank']
        if parent.lives_on_light:
            price *= 1 + SEED_COST * throw / SCATTER
        else:
            price *= 1 + SEED_COST * parent.vitals['spores']
        # A speck simply divides, which takes no more than two parents would.
        share = price / 2 if mate else price * (1 + (LONE_COST - 1) * (1 - parent.tiny))
        if any(p.energy <= share + (p.build_cost * MATE_RESERVE if mate else 0) for p in parents):
            return None  # too big for them to afford
        for p in parents:
            p.energy -= share
            p.children += 1
            p.ordeal = p.strain
            p.next_breeding = p.age + BREED_WAIT
            if p.children == 2 and p.role != 'scavenger':
                self.niches[self._niche(p)] = p.dna, p.line
        parent.first_leaf = False
        # The family tree follows one parent: whichever is of the child's kind, or else the one that bore it.
        child.leafy_line = any(p.leafy_line for p in parents)
        for kin in (*parents, parent):
            child.habit = kin.role
            if museum.name(child) == museum.body_of(kin.line.species.name):
                break
        child.line = Line(child.id, kin.line, self.tick, None)
        child.line.species = self.museum.classify(child, self.tick, kin.line, kin.dna)
        child.parentage = [p.id for p in parents]
        for p in parents:
            if child.can_act and p.can_act:
                child.parents.append(p)
                p.young.append(child)
        return child


def main():
    import saves
    parser = argparse.ArgumentParser(description='Run the world without a display.')
    parser.add_argument('--ticks', type=int, default=5000, help='how many more ticks to run')
    parser.add_argument('--seed', type=int, help='the same seed and settings always give the same world')
    parser.add_argument('--classic', action='store_true', help='start with ready-made plants and animals')
    parser.add_argument('--load', metavar='WORLD', help="go on with a saved world: a name from the worlds folder, or 'latest'")
    parser.add_argument('--save', action='store_true', help='keep the world, and its run in the museum, when it ends or you press Ctrl+C')
    for name, (least, most, _, _, about) in RANGES.items():
        parser.add_argument(f'--{name}', type=float, metavar='N', help=f'{about} From {least} to {most}'.replace('%', '%%'))
    parser.add_argument('--size', metavar='SIZE', help=f"{', '.join(SIZES)}, or a width and height such as 1200x800, "
                        f'each from {LENGTHS[0]} to {LENGTHS[1]} in steps of {LENGTHS[2]}')
    parser.add_argument('--no-wrap', action='store_true', help='put walls at the edges, instead of joining them up')
    args = parser.parse_args()
    chosen = {name: getattr(args, name) for name in RANGES if getattr(args, name) is not None}
    if args.size:
        chosen['width'], chosen['height'] = SIZES.get(args.size) or (*args.size.lower().split('x'), '', '')[:2]
        if '' in (chosen['width'], chosen['height']):
            parser.error(f"--size has to be {', '.join(SIZES)}, or a width and height such as 1200x800")
    if args.no_wrap:
        chosen['wrap'] = False
    try:
        if args.load:
            if chosen or args.classic or args.seed is not None:
                parser.error('a loaded world keeps its own seed and settings')
            name = (saves.saved() or [''])[0] if args.load == 'latest' else args.load
            world = saves.load(name)
            run = saves.run_of(name)
        else:
            run = saves.new_run()
            world = World(settings=Settings.make({'seed': args.seed, 'start': 'classic' if args.classic else 'origins', **chosen}))
    except ValueError as error:
        parser.error(str(error))
    print(f'Seed {world.settings.seed}')
    print(f'{"tick":>7} {"plants":>7} {"mixed":>6} {"grazers":>8} {"hunters":>8} {"scavengers":>11} {"soakers":>8} {"fruit":>6} '
          f'{"in water":>9} {"body plans":>11} {"max gen":>8}')
    every = max(1, args.ticks // 20)
    going = True
    def stop(*_):
        nonlocal going
        going = False       # finish the tick first, so that what is saved is whole
    signal.signal(signal.SIGINT, stop)
    for _ in range(args.ticks):
        if not going:
            print(f'Stopped at tick {world.tick}.')
            break
        world.step()
        if world.tick % every == 0:
            n = world.counts()
            plans = len({body_plan(c.parts) for c in world.creatures})
            oldest = max((c.generation for c in world.creatures), default=0)
            print(f'{world.tick:7} {n["plant"]:7} {n["mixed"]:6} {n["grazer"]:8} {n["hunter"]:8} {n["scavenger"]:11} {n["soaker"]:8} {n["fruiter"]:6} '
                  f'{world.history[-1][-1]:9} {plans:11} {oldest:8}', flush=True)
    if args.save:
        museum.save(run, museum.record(world))
        saves.save(run, world)
        print(f'Saved. Read it with: uv run chronicle.py {run}\nGo on with: uv run world.py --load {run} --save')


if __name__ == '__main__':
    main()
