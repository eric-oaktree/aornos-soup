"""Run with: uv run python -m unittest"""
import gc
import itertools
import json
import math
import random
import re
import tempfile
import threading
import unittest
import weakref
from collections import Counter
from http.server import ThreadingHTTPServer
from pathlib import Path
from unittest import mock
from urllib.error import HTTPError
from urllib.request import Request, urlopen

from body import KINDS, MAX_PARTS, SECRETIONS, Part, body_plan, color_match, eye_reach, grow, kind_of, marking_of, sight_table, stats
from nerves import ACTIONS, FEELS, FIRST_HEARING, INNATE, NEURONS, SENSES, SOURCES, TARGETS, NervousSystem, inherit, neuron, wire
from creatures import ANCESTOR, BITE_STRENGTH, FILTER, FIRST_LEAF, FISH, GERM, HUNTER, PLANT, SOAKER, WATER_PLANT, Creature, Remains, with_instinct
import chronicle
import creatures as creatures_module
import mating
import museum
import nerves
import saves
import viewer
import world as world_module
import zoo
from drawing import DRAW_ORDER, looks, svg
from genome import FIELDS, GENE_SIZE, MAX_GENES, gene, mutability, mutate, random_dna, split
from metabolism import TRAITS, metabolic_traits, metabolism
from settings import RANGES, SIZES, Settings, form
from terrain import BROTH_LASTS, CURRENT, DAY_EVERY, TILE, YEAR_EVERY, Terrain
from viewer import Handler, Simulation, breed_page, decode, encode
from world import World


class EvolutionTest(unittest.TestCase):
    def test_any_dna_grows_within_limits(self):
        rng = random.Random(1)
        for n in range(300):
            dna = [rng.random() for _ in range(rng.randrange(MAX_GENES * GENE_SIZE))]
            parts = grow(dna)
            self.assertLessEqual(len(parts), MAX_PARTS)
            stats(parts)
        self.assertEqual(grow([]), [])

    def test_mutation_stays_valid_and_leaves_parent_alone(self):
        rng = random.Random(2)
        dna = list(ANCESTOR)
        for _ in range(3000):
            before = list(dna)
            child = inherit(dna, rng)
            self.assertEqual(dna, before)
            self.assertTrue(all(0 <= v < 1 for v in child))
            self.assertEqual(len(child) % GENE_SIZE, 0)
            self.assertTrue(GENE_SIZE <= len(child) <= MAX_GENES * GENE_SIZE)
            dna = child

    def test_lineages_have_their_own_mutation_rate(self):
        def changes(attach):
            rng, dna = random.Random(6), gene(attach=attach) + PLANT
            return sum(mutate(dna, rng, 0.3) != dna for _ in range(400))
        self.assertGreater(changes(0.99), changes(0.5))
        self.assertGreater(changes(0.5), changes(0.0))
        self.assertEqual(mutability(gene()), 1)

    def test_most_children_keep_their_parents_wiring_but_weights_still_vary(self):
        rng = random.Random(4)
        def wiring(nerves):
            return sorted((source, target) for source, target, _ in nerves.grown)
        parent = NervousSystem(ANCESTOR)
        children = [NervousSystem(inherit(ANCESTOR, rng, 0.3)) for _ in range(600)]
        broken = sum(bool(Counter(wiring(parent)) - Counter(wiring(c))) for c in children)      # lost a wire
        rewired = sum(wiring(c) != wiring(parent) for c in children)
        tuned = sum(wiring(c) == wiring(parent) and c.grown != parent.grown for c in children)
        self.assertLess(broken, 132)
        self.assertGreater(rewired, 10)     # new wiring must still turn up
        self.assertGreater(tuned, 90)

    EYE = gene(kind=0.7, attach=0.1, length=0.5, width=0.5, mirror=0, repeat=0.1)

    def test_every_sense_always_has_a_weak_wire_to_how_its_owner_moves(self):
        nose = dict(kind=0.79, attach=0.1, position=0.9, repeat=0.1)
        for organ, uses in ((self.EYE, nerves.FIRST_STEERING), (SensesWarTest.EAR, FIRST_HEARING),
                            (gene(kind=0.29, attach=0.1, mirror=0, repeat=0.1), nerves.FIRST_FEELING),
                            (gene(**nose, angle=0.5, mirror=0), nerves.FIRST_SNIFFING),
                            (gene(**nose, angle=0.6, mirror=0.9), nerves.FIRST_SCENTING)):
            has, ways = SOAKER + organ, set()
            faint = has + wire(*uses[0], 0.05)
            with mock.patch('nerves.mutate', lambda dna, rng, rate: dna):
                for parent in (has, faint):     # neither is new, so what was lost comes back
                    for seed in range(150):
                        source, target, weight = next(w for w in NervousSystem(inherit(parent, random.Random(seed), 0)).grown
                                                      if abs(w[2]) > 0.1)
                        self.assertTrue(nerves.FAINT - 1e-9 <= abs(weight) <= 1)
                        ways.add((SOURCES[source], TARGETS[target], weight > 0))
                for wired in (has + wire(*uses[0], -2), has + neuron('neuron 4') + wire(uses[0][0], 'neuron 4', 1) + wire('neuron 4', 'go', 1)):
                    self.assertEqual(inherit(wired, random.Random(1), 0), wired)       # only if it needs one
            self.assertEqual(ways, {(*ends, way) for ends in uses for way in (True, False)})

    def test_one_antenna_is_not_wired_by_a_sense_that_takes_two(self):
        lone = SOAKER + gene(kind=0.79, attach=0.1, position=0.9, angle=0.5, mirror=0, repeat=0.1) + wire('smell side', 'turn', 2)
        with mock.patch('nerves.mutate', lambda dna, rng, rate: dna):
            self.assertEqual(len(NervousSystem(inherit(lone, random.Random(1), 0)).grown), 2)

    def test_losing_nerves_never_leaves_a_sense_without_a_wire(self):
        dna, rng = SOAKER + self.EYE, random.Random(2)
        with mock.patch('nerves.mutate', lambda dna, rng, rate: dna), mock.patch('nerves.WITHER_RATE', 0.5):
            for _ in range(200):
                dna = inherit(dna, rng, 1, True)
                self.assertTrue(nerves._heeds(split(dna), 'eye'))

    def test_a_first_ear_is_wired_to_sounds_either_way(self):
        eared, ways = SOAKER + SensesWarTest.EAR, set()
        with mock.patch('nerves.mutate', lambda dna, rng, rate: eared):
            for seed in range(200):
                (source, target, weight), = NervousSystem(inherit(SOAKER, random.Random(seed), 0)).grown
                ways.add((SOURCES[source], TARGETS[target], weight > 0))
        self.assertEqual(ways, {(*ends, way) for ends in FIRST_HEARING for way in (True, False)})

    def test_most_new_wires_join_things_the_body_has(self):
        def useful(source, target):
            before = GERM
            child = GERM + wire(source, target, 1)
            hits = 0
            with mock.patch('nerves.mutate', lambda dna, rng, rate: child):
                for seed in range(300):
                    grown = NervousSystem(inherit(before, random.Random(seed), 0)).grown
                    hits += any(SOURCES[s] not in FEELS['eye'] + FEELS['mouth'] for s, _, _ in grown)
            return hits / 300
        for source, target in (('still near', 'turn'), ('hunger', 'neuron 9'), ('neuron 4', 'go')):
            self.assertAlmostEqual(useful(source, target), 0.75, delta=0.1)
        self.assertEqual(useful('hunger', 'turn'), 1)
        old = GERM + wire('still near', 'turn', 1)      # inherited wires are left alone
        with mock.patch('nerves.mutate', lambda dna, rng, rate: dna):
            self.assertEqual(inherit(old, random.Random(1), 0), old)

    def test_the_young_of_the_stressed_always_have_other_nerves(self):
        wired = SOAKER + wire('hunger', 'go', 1) + wire('noise', 'turn', 1)
        with mock.patch('nerves.mutate', lambda dna, rng, rate: dna), mock.patch('nerves.SPROUT_RATE', 0), \
                mock.patch('nerves.SPLIT_RATE', 0), mock.patch('nerves.WITHER_RATE', 0):
            for dna in (SOAKER, wired):
                for seed in range(200):
                    self.assertEqual(inherit(dna, random.Random(seed), 1, False), dna)
                    self.assertNotEqual(NervousSystem(inherit(dna, random.Random(seed), 1, True)).grown, NervousSystem(dna).grown)
            self.assertEqual(inherit(PLANT, random.Random(1), 1, True), PLANT)      # nerves are no use to it

    def test_an_ordeal_is_remembered_until_the_next_child(self):
        world, told = World(seed=3, founders=()), []
        parent = world.add(SOAKER)
        parent.ordeal, parent.strain = 0.9, 0.0
        with mock.patch.object(world_module, 'inherit', lambda dna, rng, rate, stressed: told.append(stressed) or list(dna)):
            for _ in range(2):
                parent.energy = 1000
                world._conceive(parent, None, parent.x, parent.y, 0)
        self.assertEqual(told, [True, False])

    def test_the_wiring_picture_fades_what_it_lacks_the_parts_for(self):
        whisker = gene(kind=0.29, attach=0.1, mirror=0, repeat=0.1)
        def faded(dna):
            return set(re.findall(r'opacity=".4">([^<]+)<', viewer.wiring(dna)))
        self.assertEqual(faded(SOAKER + wire('current', 'go', 1)), {'current', 'smell change', 'bite', 'bite family'})
        self.assertEqual(faded(SOAKER + whisker + wire('current', 'go', 1)), {'smell change', 'bite', 'bite family'})

    def test_the_panel_says_when_a_filter_is_idle(self):
        simulation = viewer.Simulation()
        jaws = gene(kind=0.56, attach=0.1, mirror=0, repeat=0.1)
        for dna, idle in ((SOAKER, False), (SOAKER + jaws, True)):
            c = simulation.world.add(dna)
            self.assertEqual(not c.vitals['soak'], idle)
            self.assertEqual('Its filter' in simulation.inspect(c.id)['html'], idle)

    def test_the_wiring_says_when_a_mouth_works_by_itself(self):
        jaws, note = SOAKER + gene(kind=0.56, attach=0.1, mirror=0, repeat=0.1), 'No wire works its mouth'
        self.assertIn(note, viewer.wiring(jaws, True))
        self.assertNotIn(note, viewer.wiring(jaws))
        self.assertNotIn(note, viewer.wiring(SOAKER, True))
        self.assertNotIn(note, viewer.wiring(jaws + wire('hunger', 'bite', 1), True))

    def test_the_first_cells_all_behave_differently(self):
        world = World(seed=3)
        self.assertTrue(all(len(c.nerves.grown) == world_module.FIRST_WIRES for c in world.creatures))
        self.assertGreater(len({tuple(c.nerves.grown) for c in world.creatures}), 0.95 * len(world.creatures))

    def test_first_jaws_beside_an_eye_often_steer_toward_food(self):
        eye, jaws = gene(kind=0.73, attach=0.1, mirror=0, repeat=0.1), gene(kind=0.56, attach=0.1, mirror=0, repeat=0.1)
        seen = SOAKER + eye + wire('danger side', 'turn', -1)
        def steers(child, parent):
            with mock.patch('nerves.mutate', lambda dna, rng, rate: child):
                return sum(any(SENSES[s] in ('still side', 'moving side') and ACTIONS[t] == 'turn' and w >= 1
                               for s, t, w in NervousSystem(inherit(parent, random.Random(seed), 0)).grown
                               if s < len(SENSES) and t < len(ACTIONS)) for seed in range(300)) / 300
        self.assertAlmostEqual(steers(seen + jaws, seen), nerves.JAWS_STEER, delta=0.1)
        self.assertEqual(steers(seen + jaws, seen + jaws), 0)      # only the first time
        shy = seen + wire('still side', 'turn', -1.5)
        self.assertAlmostEqual(steers(shy + jaws, shy), nerves.JAWS_STEER, delta=0.1)     # what turned it away now turns it toward food
        self.assertEqual(steers(shy + jaws, shy + jaws), 0)

    def test_what_can_move_sometimes_sprouts_a_weak_wire_it_can_use(self):
        ways = set()
        with mock.patch('nerves.mutate', lambda dna, rng, rate: dna), mock.patch('nerves.SPROUT_RATE', 1), \
                mock.patch('nerves.SPLIT_RATE', 0):
            for seed in range(200):
                (source, target, weight), = NervousSystem(inherit(SOAKER, random.Random(seed))).grown
                self.assertNotIn(SOURCES[source], [sense for senses in FEELS.values() for sense in senses])
                self.assertIn(TARGETS[target], ('turn', 'go', 'tumble', 'feed young', 'defend', 'mood'))
                self.assertLessEqual(abs(weight), 1)
                ways.add((source, target))
            self.assertGreater(len(ways), 10)
            self.assertEqual(inherit(PLANT, random.Random(1)), PLANT)     # it can't move

    def test_a_neuron_grown_inside_a_wire_hardly_changes_anything(self):
        dna = GERM + wire('hunger', 'turn', 2) + neuron('neuron 5') + wire('pain', 'neuron 5', 1) + wire('neuron 5', 'go', 1)
        with mock.patch('nerves.mutate', lambda dna, rng, rate: dna), mock.patch('nerves.SPLIT_RATE', 1000), \
                mock.patch('nerves.WITHER_RATE', 0), mock.patch('nerves.SPROUT_RATE', 0):
            for seed in range(40):
                child = inherit(dna, random.Random(seed))
                before, after = NervousSystem(dna), NervousSystem(child)
                self.assertEqual(len(after.neurons), len(before.neurons) + 1)
                self.assertEqual(len(after.grown), len(before.grown) + 1)
                senses = [0.0] * len(SENSES)
                senses[SENSES.index('hunger')], senses[SENSES.index('pain')] = 0.3, 0.3
                for old, new in zip(before.think(senses), after.think(senses)):
                    self.assertAlmostEqual(old, new, delta=0.05)
            for seed in range(60):
                dna = inherit(dna, random.Random(seed))
            self.assertEqual(len(NervousSystem(dna).neurons), len(NEURONS))
            self.assertLessEqual(len(dna), MAX_GENES * GENE_SIZE)

    def test_dna_does_not_bloat_with_nothing_selecting(self):
        lengths = []
        for seed in range(12):
            rng, dna = random.Random(seed), GERM
            for _ in range(500):
                dna = inherit(dna, rng, 0.3)
            lengths.append(len(dna) / GENE_SIZE)
        self.assertLess(sum(lengths) / len(lengths), 22)

    def test_part_grows_on_every_copy_of_its_host(self):
        trunk = gene(repeat=0)
        legs = gene(kind=0.25, attach=0, angle=0.75, mirror=0.9, repeat=0.7)   # 3 pairs
        spikes = gene(kind=0.4, attach=0, position=0.9, mirror=0, repeat=0)
        plan = body_plan(grow(trunk + legs + spikes))
        self.assertEqual((plan[:3], sum(plan)), ((1, 6, 6), 13))

    def test_mirrored_body_is_symmetric(self):
        trunk = gene(repeat=0)
        legs = gene(kind=0.25, attach=0, angle=0.7, mirror=0.9)
        feet = gene(kind=0.25, attach=0, angle=0.6, mirror=0)
        ends = [p.tip for p in grow(trunk + legs + feet) if p.kind == 'limb']
        points = {(round(x, 6), round(y, 6)) for x, y in ends}
        self.assertEqual(points, {(x, -y) for x, y in points})

    def test_lopsided_limbs_are_slower(self):
        def speed(mirror, repeat):
            return stats(grow(gene(repeat=0) + gene(kind=0.25, angle=0.75, mirror=mirror, repeat=repeat)))['speed']
        self.assertGreater(speed(0.9, 0), speed(0, 0.5))  # one pair against two on one side

    def test_address_round_trip(self):
        code = encode(random_dna(random.Random(3)))
        self.assertEqual(encode(decode(code)), code)
        for bad in ('', '12', 'x' * 3 * GENE_SIZE, '0' * 3 * GENE_SIZE * (MAX_GENES + 1)):
            with self.assertRaises(ValueError):
                decode(bad)

    def test_page_renders(self):
        self.assertIn('<svg', breed_page(ANCESTOR, random.Random(4)))


class WorldTest(unittest.TestCase):
    def empty_world(self):
        return World(seed=1, founders=(), plain=True, origins=False)

    def test_same_seed_gives_same_world(self):
        a, b = World(5, origins=False), World(5, origins=False)
        for _ in range(60):
            a.step()
            b.step()
        self.assertEqual([(c.x, c.y, c.energy) for c in a.creatures], [(c.x, c.y, c.energy) for c in b.creatures])

    def test_animal_walks_to_a_plant_and_eats_it(self):
        world = self.empty_world()
        animal, plant = world.add(ANCESTOR), world.add(PLANT)
        animal.x, animal.y, animal.facing = 100.3, 100.7, 0
        plant.x, plant.y = 141.1, 103.9
        for _ in range(60):
            world.step()
        self.assertGreater(animal.eaten['plants'], 0)
        self.assertGreater(animal.x, 110)

    def test_plant_cannot_pass_as_family_by_color(self):
        disguised = list(PLANT)
        disguised[FIELDS.index('hue')] = ANCESTOR[FIELDS.index('hue')]
        self.assertFalse(Creature(ANCESTOR).looks_like(Creature(disguised)))
        self.assertTrue(Creature(ANCESTOR).looks_like(Creature(ANCESTOR)))

    def test_grazer_cannot_pass_as_a_hunters_family_by_color(self):
        disguised = list(ANCESTOR)
        disguised[FIELDS.index('hue')] = HUNTER[FIELDS.index('hue')]
        self.assertFalse(Creature(HUNTER).looks_like(Creature(disguised)))

    def test_spikes_hurt_the_biter(self):
        spike = gene(kind=0.4, attach=0, length=0.9)
        animal = Creature(ANCESTOR)
        animal.bite(Creature(PLANT))
        self.assertEqual(animal.health, animal.vitals['health'])
        animal.bite(Creature(PLANT + spike))
        self.assertLess(animal.health, animal.vitals['health'])

    def test_plants_breed_and_their_dna_mutates(self):
        world = World(seed=2, founders=[(PLANT, 60, False)], plain=True, origins=False)
        for _ in range(400):
            world.step()
        children = [c for c in world.creatures if c.generation]
        self.assertTrue(children)
        self.assertTrue(any(c.dna != PLANT for c in children))

    def test_animal_without_food_starves(self):
        world = self.empty_world()
        world.add(ANCESTOR)
        for _ in range(1000):
            world.step()
        self.assertEqual(world.creatures, [])

    def test_page_gets_each_body_once(self):
        simulation = Simulation()
        first = simulation.step(0, 0)
        self.assertEqual(len(first['bodies']), len(first['creatures']))
        self.assertEqual(simulation.step(0, first['newest'])['bodies'], [])

    def test_grazed_plants_are_drawn_bitten_and_sent_again(self):
        simulation = Simulation()
        plant = simulation.world.add(PLANT)
        first = simulation.step(0, 0)
        def sent(seen):
            return {b['id']: b['svg'] for b in simulation.step(0, first['newest'], seen=seen)['bodies']}
        looks, leafage = [next(b['svg'] for b in first['bodies'] if b['id'] == plant.id)], plant.vitals['leafage']
        for stage, lost in ((1, leafage * 0.2), (3, leafage), (4, leafage + 0.1), (6, 1)):
            simulation.world.tick += 1
            plant.lost = lost
            self.assertEqual(viewer.grazed(plant), stage)
            looks.append(sent(simulation.world.tick - 1)[plant.id])
            self.assertEqual(sent(simulation.world.tick), {})       # once is enough for each page
            self.assertEqual(set(sent(simulation.world.tick - 1)), {plant.id})      # but another may not have it yet
        self.assertEqual(len(set(looks)), 5)
        simulation.world.tick += 1
        plant.lost = 0
        self.assertEqual(sent(simulation.world.tick - 1)[plant.id], looks[0])       # grown back

    def test_a_request_stops_when_its_time_is_up(self):
        simulation = Simulation()
        self.assertEqual(simulation.step(100, 0, patience=0)['tick'], 1)       # never none, or a slow world would stand still
        self.assertEqual(simulation.step(5, 0, patience=60)['tick'], 6)

    def test_every_living_creature_is_listed_under_its_way_of_life_and_species(self):
        simulation = Simulation()
        simulation.step(100, 0)
        *ways, in_water = simulation.species()
        counts = simulation.world.counts()
        self.assertEqual([sum(len(ids) for _, ids in way) for way in ways], list(counts.values()))
        listed = {i: name for way in ways for name, ids in way for i in ids}
        self.assertEqual(set(listed), {c.id for c in simulation.world.creatures})
        self.assertTrue(all(listed[i] == name for name, ids in in_water for i in ids))
        shown = simulation.inspect(next(iter(listed)))
        self.assertTrue(shown['alive'])
        self.assertEqual(shown['name'], listed[next(iter(listed))])
        self.assertFalse(simulation.inspect(0)['alive'])

    def test_comparing_explains_a_lost_organ_and_new_looks(self):
        simulation = Simulation()
        world = simulation.world
        world.creatures.clear()
        parent = world.add(list(SOAKER))
        dna = list(parent.dna)
        dna[FIELDS.index('hue')] = (dna[FIELDS.index('hue')] + 0.3) % 1
        child = world.add(dna[:-GENE_SIZE], parent.line)
        child.line.species.before = parent.dna
        old, new = museum.name(parent), museum.name(child)
        for other in ('', old):
            html = simulation.compare(child.id, other)['html']
            self.assertIn(old, html)
            self.assertIn(new, html)
            self.assertIn('flagellobranchioethmatus</i> → <i>branchioethmatus', html)
            self.assertIn('Looks: blue-green → ', html)
            self.assertIn('<td>Hue</td>', html)
            self.assertIn('<td>Swim</td>', html)
            self.assertNotIn('<td>Vision range</td>', html)
        self.assertIn('first kinds', simulation.compare(parent.id)['html'])
        self.assertIn('has died', simulation.compare(0)['html'])
        self.assertIn('None of that species', simulation.compare(child.id, 'no such')['html'])


class MindTest(unittest.TestCase):
    def eye(self, length, width, hue=0.3):
        return Part('eye', 0, 0, 0, length, width, hue, 1, 0)

    def test_eye_shape_trades_range_for_view(self):
        far, far_view = eye_reach(self.eye(9, 3))
        wide, wide_view = eye_reach(self.eye(3, 9))
        self.assertGreater(far, wide)
        self.assertGreater(wide_view, far_view)

    def test_eye_sees_its_own_color_furthest(self):
        table = sight_table([self.eye(6, 6, hue=0.3)])
        ahead = [row[0] for row in table]
        self.assertEqual(ahead.index(max(ahead)), 3)
        self.assertEqual(table[3][180], 0)
        self.assertAlmostEqual(color_match(0.98, 0.02), color_match(0.0, 0.04))

    SPOTS, STRIPES, PLAIN = 0.1, 0.67, 0.5

    def watch(self, marking, distance, moving, others=0):
        """The senses of a watcher with a stranger straight ahead, over many looks."""
        world = World(seed=1, founders=(), plain=True, origins=False)
        watcher = world.add(gene(repeat=0, hue=0.8) + gene(kind=0.7, attach=0, angle=0.5, length=0.9, width=0.3, mirror=0, hue=0.2))
        crowd = [world.add(gene(repeat=0, hue=0.2, angle=marking)) for _ in range(1 + others)]
        watcher.x, watcher.y, watcher.facing = 300, 300, 0
        for i, c in enumerate(crowd):
            c.x, c.y = 300 + distance + 5 * i, 300
            c.last_moved = c.age if moving else -1000
        grid = {}
        for c in world.creatures:
            grid.setdefault((int(c.x // world_module.CELL), int(c.y // world_module.CELL)), []).append(c)
        kind = 'moving' if moving else 'still'
        looks = [world._sense(watcher, grid, 0)[0] for _ in range(60)]
        return [(s[SENSES.index(f'{kind} near')], s[SENSES.index(f'{kind} side')]) for s in looks]

    def test_camouflage_hides_best_when_still_and_stripes_stand_out(self):
        def reach(marking, moving):
            return max(d for d in range(20, 400, 3) if self.watch(marking, d, moving)[0][0] > 0)
        plain = reach(self.PLAIN, False)
        self.assertAlmostEqual(reach(self.SPOTS, False) / plain, 0.55, delta=0.05)
        self.assertAlmostEqual(reach(self.SPOTS, True) / plain, 0.85, delta=0.05)
        self.assertGreaterEqual(reach(self.STRIPES, False), plain)

    def test_stripes_only_confuse_in_a_moving_crowd(self):
        def error(*args):
            return max(abs(side) for _, side in self.watch(*args))
        self.assertGreater(error(self.STRIPES, 60, True, 3), 0.3)
        self.assertGreater(error(self.STRIPES, 60, True, 3), error(self.STRIPES, 60, True, 1))
        for calm in ((self.STRIPES, 60, True, 0), (self.STRIPES, 60, False, 3), (self.PLAIN, 60, True, 3)):
            self.assertAlmostEqual(error(*calm), 0)

    def test_nerves_drive_actions_and_are_not_body_parts(self):
        dna = gene(repeat=0) + wire('touch', 'go', 1.0) + wire('touch', 'bite', -1.0)
        self.assertEqual(sum(body_plan(grow(dna))), 1)
        senses = [0.0] * len(SENSES)
        self.assertEqual(NervousSystem(dna, innate=False).think(senses), (0, 0, *[False] * 6, 0))
        senses[SENSES.index('touch')] = 1.0
        turn, go, bite, *_ = NervousSystem(dna, innate=False).think(senses)
        self.assertAlmostEqual(go, 1.0)
        self.assertFalse(bite)

    def run_on_touch(self, dna, touches):
        """How hard the nerves say 'go' on each tick, given touch on each tick."""
        nerves, speeds = NervousSystem(gene() + dna, innate=False), []
        for touch in touches:
            senses = [0.0] * len(SENSES)
            senses[SENSES.index('touch')] = float(touch)
            speeds.append(round(nerves.think(senses)[1], 1))
        return speeds

    def test_layers_act_at_once_and_backward_wires_wait_a_tick(self):
        nodes = neuron('neuron 1', activation='switch') + neuron('neuron 2', activation='switch')
        forward = wire('touch', 'neuron 1', 1) + wire('neuron 1', 'neuron 2', 1) + wire('neuron 2', 'go', 1)
        self.assertEqual(self.run_on_touch(nodes + forward, [1, 0, 0]), [1, 0, 0])
        backward = wire('touch', 'neuron 2', 1) + wire('neuron 2', 'neuron 1', 1) + wire('neuron 1', 'go', 1)
        self.assertEqual(self.run_on_touch(nodes + backward, [1, 0, 0]), [0, 1, 0])

    def test_neuron_wired_to_itself_remembers(self):
        latch = (neuron('neuron 1', activation='switch') + wire('touch', 'neuron 1', 1)
                 + wire('neuron 1', 'neuron 1', 1) + wire('neuron 1', 'go', 1))
        self.assertEqual(self.run_on_touch(latch, [0, 1, 0, 0]), [0, 1, 1, 1])

    def test_bias_and_missing_neurons(self):
        self.assertEqual(self.run_on_touch(
            neuron('neuron 1', bias=1, activation='ramp') + wire('neuron 1', 'go', 1), [0]), [1])
        self.assertEqual(NervousSystem(gene() + wire('touch', 'neuron 3', 1), innate=False).wires, [])

    def test_old_dna_gets_an_instinct_only_if_it_has_none(self):
        self.assertTrue(NervousSystem(with_instinct(gene())).grown)
        self.assertEqual(with_instinct(ANCESTOR), ANCESTOR)

    def test_antenna_smells_plants_behind_it(self):
        world = World(seed=1, founders=(), plain=True, origins=False)
        sniffer = world.add(gene(repeat=0) + gene(kind=0.8, attach=0, hue=0.3, mirror=0)
                            + gene(kind=0.25, attach=0) + wire('smell', 'go', 1))
        plant = world.add(PLANT)
        sniffer.x, sniffer.y, sniffer.facing = 300, 300, 0
        plant.x, plant.y = 260, 300
        for _ in range(world_module.TWITCH_EVERY):      # it only notes what it smells this often
            world.step()
        self.assertGreater(sniffer.last_smell, 0)


class FairNervesTest(unittest.TestCase):
    """A first wire must be no handicap in itself, or nothing evolves nerves whatever they are worth."""
    def test_a_wire_that_does_nothing_changes_nothing(self):
        moved = []
        for extra in ([], wire('hunger', 'go', 0)):
            total = 0
            for seed in range(6):
                world = World(seed=seed, founders=[(SOAKER + extra, 40, False)])
                world._breed = lambda *_: None
                for _ in range(100):
                    world.step()
                    total += sum(c.pace for c in world.creatures)
            moved.append(total)
        self.assertAlmostEqual(moved[1] / moved[0], 1, delta=0.08)

    def test_creatures_without_wires_move_every_tick(self):
        world = World(seed=1, founders=[(SOAKER, 100, False)])
        world.terrain.stir = lambda *_: None
        world.terrain.wells, world.terrain.broth = [], [0.0] * len(world.terrain.broth)      # the well-fed stay where they are
        moved = Counter()
        for _ in range(40):
            before = {c: (c.x, c.y) for c in world.creatures}
            with mock.patch.object(World, '_drift'):
                world.step()
            moved.update(c.age % world_module.TWITCH_EVERY for c in world.creatures if c in before and before[c] != (c.x, c.y))
        self.assertGreater(min(moved[turn] for turn in range(world_module.TWITCH_EVERY)), max(moved.values()) / 2)

    def test_pain_adds_up_and_then_fades(self):
        c = Creature(list(SOAKER))
        c.health -= c.vitals['health'] * 0.02
        c.age = 1
        self.assertAlmostEqual(World._pain(c, 1), 0.2)
        c.health -= c.vitals['health'] * 0.02
        c.age = 2
        self.assertAlmostEqual(World._pain(c, 1), 0.4)
        c.age = 4
        World._pain(c, 1)
        c.age = 8
        self.assertLess(World._pain(c, 1), 0.2)


class BloomTest(unittest.TestCase):
    EYE = gene(kind=0.7, attach=0, angle=0.5, length=0.5, width=0.5, mirror=0, repeat=0)
    NOSE = gene(kind=0.8, attach=0, mirror=0, length=0.9)

    def world(self, *parts, x=300):
        world = World(seed=1, founders=(), plain=True, origins=False)
        c = world.add(gene(repeat=0) + [v for part in parts for v in part])
        c.x, c.y, c.facing = x, 300, 0
        world.terrain.blooms = [[300, 300, 80, 0, 0, 500, 1000]]
        return world, c

    def feel(self, world, c):
        senses = world._sense(c, {}, 0)[0]
        return [senses[SENSES.index(name)] for name in ('danger near', 'danger side', 'smell')]

    def test_they_hurt_animals_but_not_plants_or_those_with_an_antidote(self):
        def harm(*parts, x=300):
            world, c = self.world(*parts, x=x)
            world._sicken(c)
            return 1 - c.health / c.vitals['health']
        self.assertAlmostEqual(harm(), world_module.BLOOM_HARM * world_module.SICKEN_EVERY)
        self.assertLess(harm(x=360), harm())
        self.assertEqual(harm(x=400), 0)
        self.assertLess(harm(SensesWarTest.gland('antidote')), harm() / 2)

    def test_eyes_see_them_and_noses_find_them_foul(self):
        near, side, smell = self.feel(*self.world(self.EYE, x=200))
        self.assertGreater(near, 0)
        self.assertEqual((side, smell), (0, 0))
        world, c = self.world(self.EYE, x=200)
        c.facing = 180
        self.assertEqual(self.feel(world, c)[0], 0)     # behind it
        near, _, outside = self.feel(*self.world(self.NOSE, x=200))
        self.assertEqual(near, 0)
        self.assertLess(outside, 0)
        self.assertLess(self.feel(*self.world(self.NOSE))[2], outside)     # worse in the middle
        self.assertEqual(self.feel(*self.world()), [0, 0, 0])

    def test_they_come_and_go_and_can_be_left_out(self):
        for number in (6, 0):
            world = World(settings=Settings(seed=1, blooms=number))
            most = 0
            for _ in range(600):
                world.terrain.weather()
                most = max(most, len(world.terrain.blooms))
            self.assertEqual(most, number)

    def test_a_stump_is_not_worth_looking_at(self):
        world, c = self.world(self.EYE)
        plant = world.add(PLANT)
        plant.x, plant.y, plant.held = 330, 300, True
        near = lambda: world._sense(c, {(int(plant.x // world_module.CELL), int(plant.y // world_module.CELL)): [plant]}, 0)[0][SENSES.index('still near')]
        plant.last_moved = -1000
        self.assertGreater(near(), 0)
        plant.health = plant.vitals['health'] * plant.vitals['buried']
        self.assertEqual(near(), 0)


class SensesWarTest(unittest.TestCase):
    """Smell, taste and hearing: what each adaptation gains, and what it costs."""
    MOUTH = gene(kind=0.56, attach=0, mirror=0, hue=0.0)
    FUSSY = gene(kind=0.56, attach=0, mirror=0, hue=0.5)
    LEAF_NOSE, FLESH_NOSE = (gene(kind=0.8, attach=0, hue=hue, mirror=0, length=0.9) for hue in (0.3, 0.8))
    EAR = gene(kind=0.765, attach=0, mirror=0, length=0.9)

    @staticmethod
    def gland(what):
        hue = list(SECRETIONS).index(what) / len(SECRETIONS)
        return gene(kind=0.99, attach=0, mirror=0, repeat=0, hue=hue)

    @staticmethod
    def body(*extra, hue=0.1):
        return gene(repeat=0, hue=hue) + [v for part in extra for v in part]

    def sense(self, c, others, *names):
        """What `c`, at (300, 300) and facing right, senses of [(creature, x, y)]."""
        world = World(seed=1, founders=(), plain=True, origins=False)
        c.x, c.y, c.facing = 300, 300, 0
        grid = {}
        for other, x, y in others:
            other.x, other.y = x, y
            grid.setdefault((int(x // world_module.CELL), int(y // world_module.CELL)), []).append(other)
        senses = world._sense(c, grid, 0)[0]
        self.assertEqual(len(senses), len(SENSES))
        return [senses[SENSES.index(name)] for name in names]

    def smell(self, nose, other, distance):
        return self.sense(Creature(self.body(nose, hue=0.6)), [(other, 300 + distance, 300)], 'smell')[0]

    def test_every_gland_costs_upkeep_and_poison_costs_most(self):
        plain = Creature(self.body()).vitals['upkeep']
        costs = {what: Creature(self.body(self.gland(what))).vitals['upkeep'] for what in SECRETIONS}
        self.assertGreater(min(costs.values()), plain)
        self.assertEqual(max(costs, key=costs.get), 'poison')
        self.assertEqual(min(costs, key=costs.get), 'bitters')

    def test_a_mask_hides_scent_but_from_family_too(self):
        plain, masked = Creature(self.body()), Creature(self.body(self.gland('mask')))
        self.assertLess(self.smell(self.FLESH_NOSE, masked, 60), self.smell(self.FLESH_NOSE, plain, 60) / 2)
        near = []
        for young in (plain, masked):
            parent = Creature(self.body())
            parent.young = [young]
            near += self.sense(parent, [(young, 330, 300)], 'young near')
        self.assertGreater(near[0], near[1])

    def test_a_lure_smells_of_leaves_and_louder(self):
        plain, lure = Creature(self.body()), Creature(self.body(self.gland('lure')))
        self.assertGreater(self.smell(self.LEAF_NOSE, lure, 60), self.smell(self.LEAF_NOSE, plain, 60) * 1.5)
        self.assertGreater(sum(lure.scent(0.5)), sum(plain.scent(0.5)))

    def test_a_stink_repels_up_close_but_carries_far(self):
        plain, stinker = Creature(self.body()), Creature(self.body(self.gland('stink')))
        self.assertLess(self.smell(self.FLESH_NOSE, stinker, 5), 0)
        far = 140
        self.assertGreater(self.smell(self.FLESH_NOSE, stinker, far), self.smell(self.FLESH_NOSE, plain, far))

    def test_a_grazed_plant_smells_of_the_leaves_it_has_left(self):
        plant = Creature(PLANT)
        whole = plant.scent(0.5)[0]
        plant.lost = plant.vitals['leafage'] / 2
        half = plant.scent(0.5)[0]
        plant.lost = plant.vitals['leafage']
        bare = plant.scent(0.5)[0]
        self.assertTrue(whole > half > bare > 0)
        self.assertLess(bare, whole / 3)

    def test_the_wounded_smell_stronger(self):
        prey = Creature(self.body())
        whole = self.smell(self.FLESH_NOSE, prey, 60)
        prey.lost = 0.5
        self.assertGreater(self.smell(self.FLESH_NOSE, prey, 60), whole * 1.3)

    def test_bitterness_only_puts_off_the_fussy_and_a_bluff_works_as_well(self):
        bold, fussy = Creature(self.body(self.MOUTH)), Creature(self.body(self.FUSSY))
        plain, toxic, bluff = (Creature(self.body(*g)) for g in ((), (self.gland('poison'),), (self.gland('bitters'),)))
        self.assertEqual([bold.willing(x) for x in (plain, toxic, bluff)], [1, 1, 1])
        self.assertEqual(fussy.willing(plain), 1)
        self.assertLess(fussy.willing(toxic), 0.5)
        self.assertLess(fussy.willing(bluff), 0.5)
        self.assertEqual((bluff.vitals['poison'], bluff.vitals['bitter'] > 0), (0, True))
        world, taken = World(seed=1, founders=(), plain=True, origins=False), []
        for eater in (bold, fussy):
            meal = Creature(self.body(self.gland('bitters')))
            world._eat(eater, meal)
            taken.append(meal.lost)
        self.assertGreater(taken[0], taken[1] * 2)
        taste, bitter = self.sense(Creature(self.body(self.MOUTH, hue=0.6) + wire('taste', 'go', 1)), [(toxic, 301, 300)], 'taste', 'bitter')
        self.assertGreater(min(taste, bitter), 0)

    def test_only_what_heeds_touch_or_taste_looks_for_what_it_touches(self):
        def touches(*wires):
            return NervousSystem(self.body(self.MOUTH) + sum(wires, [])).touches
        self.assertFalse(touches(wire('hunger', 'go', 1)))
        for sense in ('touch', 'taste', 'bitter'):
            self.assertTrue(touches(wire(sense, 'go', 1)))
        for bite in ('bite', 'bite family'):
            self.assertTrue(touches(wire('hunger', bite, 1)))

    def test_an_antidote_stops_poison_and_spoils_digestion(self):
        toxic, plain = Creature(self.body(self.gland('poison'))), Creature(self.body())
        eater, proof = Creature(self.body(self.MOUTH)), Creature(self.body(self.MOUTH, self.gland('antidote')))
        self.assertLess(proof.digestion(plain), eater.digestion(plain))
        for c in (eater, proof):
            c.bite(toxic)
        self.assertLess(eater.health, eater.vitals['health'])
        self.assertEqual(proof.health, proof.vitals['health'])

    def hear(self, other, x, *names, clicking=False):
        listener = Creature(self.body(self.EAR, hue=0.6))
        listener.clicking = clicking
        return self.sense(listener, [(other, x, 300)], *names)

    def test_ears_hear_movement_even_behind_but_not_stillness_or_stalking(self):
        prey = Creature(self.body())
        self.assertEqual(self.hear(prey, 250, 'sound near'), [0])
        prey.pace = 2.0
        near, side = self.hear(prey, 250, 'sound near', 'sound side')
        self.assertGreater(near, 0)
        self.assertAlmostEqual(abs(side), 1)
        prey.pace = 0.4     # stalking
        self.assertEqual(self.hear(prey, 250, 'sound near'), [0])

    def test_an_alarm_reaches_the_family_and_gives_the_caller_away(self):
        for hue, heard in ((0.6, 'alarm'), (0.1, 'sound near')):
            caller = Creature(self.body(self.EAR, hue=hue))
            self.assertEqual(self.hear(caller, 340, heard), [0])
            caller.calling = True
            self.assertGreater(self.hear(caller, 340, heard)[0], 0)

    def test_echoes_find_what_hides_but_clicking_is_heard(self):
        hidden = Creature(self.body())
        hidden.camouflaged = True
        self.assertEqual(self.hear(hidden, 340, 'echo near', 'sound near'), [0, 0])
        self.assertGreater(self.hear(hidden, 340, 'echo near', clicking=True)[0], 0)
        self.assertEqual(self.hear(Creature(PLANT), 340, 'echo near', clicking=True), [0])
        hidden.clicking = True
        self.assertGreater(self.hear(hidden, 340, 'sound near')[0], 0)

    def test_calling_and_clicking_take_a_wire_and_energy(self):
        left = []
        for wires in ([], wire('always', 'call', 1) + wire('always', 'click', 1)):
            world = World(seed=1, founders=(), plain=True, origins=False)
            c = world.add(self.body(self.EAR, self.MOUTH) + wire('always', 'bite', -1) + wires)
            c.vitals['speed'] = 0
            before = c.energy
            world._act(c, {})
            left.append(before - c.energy)
            self.assertEqual((c.calling, c.clicking), (bool(wires),) * 2)
        self.assertAlmostEqual(left[1] - left[0], 2 * 0.25 * c.upkeep)


class CareTest(unittest.TestCase):
    def family(self, extra):
        """A parent touching its hungry child, on plain ground, holding still."""
        world = World(seed=1, founders=(), plain=True, origins=False)
        body = gene(repeat=0) + gene(kind=0.25, attach=0, mirror=0.9) + gene(kind=0.56, attach=0)
        parent, child = world.add(body + wire('always', 'bite', -1) + extra), world.add(body + wire('always', 'bite', -1))
        for c in (parent, child):
            c.x, c.y = 300, 300
        child.parents, parent.young = [parent], [child]
        parent.energy, child.energy = parent.build_cost * 2, child.build_cost * 0.3
        return world, parent, child

    def test_feeding_needs_wiring_and_costs_the_parent(self):
        for extra, fed in ((wire('young hungry', 'feed young', 1), True), ([], False)):
            world, parent, child = self.family(extra)
            before = parent.energy, child.energy
            world.step()
            self.assertEqual(child.energy > before[1], fed)
            self.assertLess(parent.energy + child.energy, sum(before))

    def test_defending_costs_energy_and_more_for_strong_muscles(self):
        spent = []
        for power in (0.1, 0.9):
            c = Creature(ANCESTOR + metabolism(muscle_power=power))
            before = c.energy
            c.fight(Creature(HUNTER))
            spent.append(before - c.energy)
        self.assertGreater(spent[0], 0)
        self.assertGreater(spent[1], 3 * spent[0])

    def test_the_dead_are_no_longer_family(self):
        world, parent, child = self.family([])
        near = SENSES.index('parent near') - SENSES.index('young near')
        self.assertGreater(world._sense_kin(child)[near], 0)
        parent.age = int(parent.lifespan) + 1       # old age, with energy and health to spare
        world.step()
        self.assertFalse(parent.alive)
        self.assertEqual((child.parents, parent.young), ([], []))
        self.assertEqual(world._sense_kin(child)[near], 0)

    def test_families_part_when_the_young_grow_up(self):
        world, parent, child = self.family([])
        child.age = world_module.YOUNG_UNTIL
        world.step()
        self.assertEqual((child.parents, parent.young), ([], []))

    def test_a_long_run_forgets_its_dead(self):
        world = World(seed=1)
        dead = []
        for _ in range(3000):
            before = {c.id: c for c in world.creatures}
            world.step()
            for i in before.keys() - {c.id for c in world.creatures}:
                dead.append(weakref.ref(before[i]))
        before = None
        gc.collect()
        gc.collect()
        self.assertGreater(len(dead), 200)
        self.assertLess(sum(ref() is not None for ref in dead), 40)

    def test_parent_defends_its_young(self):
        for extra, defends in ((wire('young hurt', 'defend', 1), True), ([], False)):
            world, parent, child = self.family(extra)
            hunter = world.add(gene(hue=0.95) + gene(kind=0.56, attach=0))
            hunter.x, hunter.y = 300, 300
            hunter.bite(child)
            world.step()
            self.assertEqual(hunter.health < hunter.vitals['health'], defends)

    def test_founders_do_not_care_for_young(self):
        for dna in (ANCESTOR, FISH, HUNTER):
            targets = {TARGETS[t] for _, t, _ in NervousSystem(dna).grown}
            self.assertFalse(targets & {'feed young', 'defend'})


class GrowthTest(unittest.TestCase):
    def test_the_young_are_small_weak_and_cheap_versions_of_the_same_body(self):
        young, adult = Creature(ANCESTOR, newborn=True), Creature(ANCESTOR)
        self.assertAlmostEqual(young.vitals['mass'], adult.vitals['mass'] / 2)
        for what in ('health', 'bite', 'vision_range', 'tank'):
            self.assertLess(young.vitals[what], adult.vitals[what])
        self.assertLess(young.upkeep, adult.upkeep)
        self.assertLess(young.build_cost, adult.build_cost)
        self.assertLess(young.hold(adult), adult.hold(young))
        self.assertEqual((young.adult, young.parts), (adult.vitals, adult.parts))
        self.assertEqual(museum.name(young), museum.name(adult))

    def test_growing_takes_time_and_energy_and_ends_at_full_size(self):
        c, adult = Creature(ANCESTOR, newborn=True), Creature(ANCESTOR)
        c.energy = 1000
        c.grow_up()
        self.assertEqual(c.size, 0.5)       # too soon
        c.energy, c.age = 0.1, 1000
        c.grow_up()
        self.assertEqual(c.size, 0.5)       # too hungry
        c.energy, c.health = 1000, c.health / 2
        for _ in range(10):
            c.age += 1000
            c.grow_up()
        self.assertTrue(c.grown)
        self.assertAlmostEqual(1000 - c.energy, adult.build_cost / 2)
        self.assertEqual((c.vitals, c.upkeep, c.radius), (adult.vitals, adult.upkeep, adult.radius))
        self.assertAlmostEqual(c.health, adult.health / 2)      # wounds aren't cured by growing

    def test_only_the_grown_breed(self):
        c = Creature(ANCESTOR, newborn=True)
        c.age = c.next_breeding = 1000
        self.assertFalse(World._fertile(c))
        c._embody(1.0)
        self.assertTrue(World._fertile(c))

    def test_birth_size_is_inherited_and_big_babies_cost_more(self):
        paid = []
        for value in (0.25, 0.75):
            world = World(seed=1, founders=(), plain=True)
            parent = world.add(ANCESTOR + metabolism(birth_size=value))
            parent.energy = 1000
            with mock.patch.object(world_module, 'inherit', lambda dna, *_: list(dna)):
                child = world._breed(parent, {})
            paid.append((child.size, 1000 - parent.energy))
        self.assertLess(paid[0][0], 0.4)
        self.assertGreater(paid[1][0], 0.7)
        self.assertLess(paid[0][1], paid[1][1])
        # The value goes round in a circle, so there is no jump where it wraps.
        self.assertAlmostEqual(metabolic_traits(SOAKER + metabolism(birth_size=0.999))['birth_size'],
                               metabolic_traits(SOAKER + metabolism(birth_size=0.0))['birth_size'], delta=0.01)


class PairingTest(unittest.TestCase):
    def couple(self, first, second, gap=10):
        world = World(seed=1, founders=(), plain=True)
        both = [world.add(first), world.add(second)]
        for i, c in enumerate(both):
            c.x, c.y, c.age, c.next_breeding, c.energy = 300 + gap * i, 300, 1000, 0, c.build_cost * 3
        return world, *both, {(6, 6): both[:1], (int(both[1].x // 50), 6): both[1:]} if gap >= 50 else {(6, 6): both}

    def test_two_split_the_cost_and_pay_less_than_one_alone(self):
        dna = ANCESTOR + metabolism()
        with mock.patch.object(world_module, 'inherit', lambda dna, *_: list(dna)):
            world, a, b, grid = self.couple(dna, dna)
            before = a.energy, b.energy
            child = world._breed(a, grid)
            each = [was - c.energy for was, c in zip(before, (a, b))]
            self.assertEqual(sorted(child.parentage), sorted([a.id, b.id]))
            self.assertAlmostEqual(each[0], each[1])
            self.assertEqual((a.children, b.children), (1, 1))
            self.assertEqual(child.parents, [a, b])     # and both can care for it
            before = a.energy
            alone = world._breed(a, {})
        self.assertEqual(alone.parentage, [a.id])
        self.assertAlmostEqual(before - a.energy, (1.25 - 0.25 * a.tiny) * sum(each))

    def test_the_hungry_far_young_and_dormant_make_no_mates(self):
        dna = ANCESTOR + metabolism()
        world, a, b, grid = self.couple(dna, dna)
        self.assertIs(world._find_mate(a, grid), b)
        b.dormant = True
        self.assertIsNone(world._find_mate(a, grid))
        b.dormant, b.energy = False, b.build_cost * 0.7
        self.assertIsNone(world._find_mate(a, grid))
        b.energy = b.build_cost * 3
        b._embody(0.5)
        self.assertIsNone(world._find_mate(a, grid))
        world, a, _, grid = self.couple(dna, dna, gap=80)
        self.assertIsNone(world._find_mate(a, grid))

    def test_any_two_can_breed_but_the_unlike_seldom_do(self):
        self.assertEqual(mating.likeness(ANCESTOR, ANCESTOR), 1)
        self.assertGreater(mating.chance(mating.likeness(GERM, SOAKER)), 0.4)
        far = mating.chance(mating.likeness(PLANT, HUNTER))
        self.assertGreater(far, 0)
        self.assertLess(far, 0.05)
        world, plant, hunter, grid = self.couple(PLANT, HUNTER)
        with mock.patch.object(world_module, 'chance', lambda alike: 1):
            self.assertEqual(len(world._breed(hunter, grid).parentage), 2)
        with mock.patch.object(world_module, 'chance', lambda alike: 0):
            self.assertEqual(world._breed(hunter, grid).parentage, [hunter.id])     # the backup

    def test_a_child_mixes_both_parents_genes_in_order(self):
        rng = random.Random(2)
        mine, theirs = list(HUNTER), [min(v + 0.001, 0.999) for v in HUNTER]
        sources = set()
        for _ in range(50):
            child = mating.mix(mine, theirs, rng)
            self.assertEqual(len(child), len(mine))
            genes = [child[i:i + GENE_SIZE] for i in range(0, len(child), GENE_SIZE)]
            origin = ''.join('m' if g == mine[i * GENE_SIZE:][:GENE_SIZE] else 't' for i, g in enumerate(genes))
            for i, g in enumerate(genes):
                self.assertIn(g, (mine[i * GENE_SIZE:][:GENE_SIZE], theirs[i * GENE_SIZE:][:GENE_SIZE]))
            sources.add(origin)
        self.assertGreater(len(sources), 20)
        for _ in range(100):    # any two sets of genes make something that grows
            grow(mating.mix(random_dna(rng, 9), random_dna(rng, 5), rng))

    def test_new_parts_from_two_lines_can_come_together(self):
        rng, eye, fin = random.Random(1), ANCESTOR[18:27], FISH[9:18]
        found = [{p.kind for p in grow(mating.mix(SOAKER + eye, SOAKER[:9] + fin + SOAKER[9:], rng))} for _ in range(100)]
        self.assertTrue(any({'eye', 'fin'} <= kinds for kinds in found))
        self.assertTrue(any(not {'eye', 'fin'} & kinds for kinds in found))

    def test_most_first_cells_have_two_parents_and_some_have_one(self):
        worlds = [World(seed=seed) for seed in (1, 2, 3)]       # one alone can be well above or below the usual 0.39
        for world in worlds:
            for _ in range(2500):
                world.step()
        paired, births = sum(w.paired for w in worlds), sum(w.births for w in worlds)
        self.assertGreater(paired, births * 0.35)
        self.assertLess(paired, births)


class SeasonTest(unittest.TestCase):
    def test_days_and_seasons_change_the_light_but_not_its_average(self):
        world = World(settings=Settings(seed=1, seasons=0.5, nights=1.0), founders=())
        light = []
        for world.tick in range(math.lcm(DAY_EVERY, YEAR_EVERY)):
            world.turn()
            light.append(world.light)
        self.assertAlmostEqual(sum(light) / len(light), world.usual_light, places=6)
        self.assertLess(min(light), 0.001)
        summer, winter = (sum(light[at:at + DAY_EVERY]) for at in (YEAR_EVERY // 4 - 100, YEAR_EVERY * 3 // 4 - 100))
        self.assertGreater(summer, 2.5 * winter)

    def test_eyes_see_less_far_at_night_and_nerves_can_feel_it(self):
        world = World(seed=1, founders=(), plain=True, origins=False)
        watcher, plant = world.add(ANCESTOR), world.add(PLANT)
        watcher.x, watcher.y, watcher.facing, plant.x, plant.y = 300, 300, 0, 300, 300
        far = next(d for d in range(200, 0, -1) if watcher.can_see(plant.color, 0, d))
        plant.x += far - 5
        near, light = SENSES.index('still near'), SENSES.index('daylight')
        for daylight, sight, seen in ((1.0, 1.0, True), (0.0, world_module.NIGHT_SIGHT, False)):
            world.daylight, world.sight = daylight, sight
            grid = {(int(plant.x // 50), 6): [plant]}
            senses = world._sense(watcher, grid, 0)[0]
            self.assertEqual((senses[near] > 0, senses[light]), (seen, daylight))

    def test_test_worlds_have_neither(self):
        for world in (World(seed=1, origins=False), World(seed=1, plain=True)):
            self.assertEqual((world.settings.seasons, world.settings.nights, world.light), (0, 0, world.usual_light))


class GutTest(unittest.TestCase):
    @staticmethod
    def eater(length, width):
        return Creature(SOAKER + gene(kind=0.56, attach=0.1, mirror=0.2, repeat=0.1, length=length, width=width)).vitals

    def test_a_gut_for_everything_is_middling_at_both(self):
        grazer, hunter, both = self.eater(0.1, 0.9), self.eater(0.9, 0.1), self.eater(0.5, 0.5)
        for v in (grazer, hunter, both):
            self.assertTrue(0.1 <= v['digest_leaf'] <= 0.7 and 0.1 <= v['digest_flesh'] <= 0.9)
        self.assertGreater(grazer['digest_leaf'], 1.5 * both['digest_leaf'])
        self.assertGreater(hunter['digest_flesh'], 1.5 * both['digest_flesh'])

    def test_broth_takes_a_filter_and_no_jaws(self):
        def soak(*genes):
            return Creature(SOAKER[:GENE_SIZE] + [v for g in genes for v in g]).vitals['soak']
        jaws = gene(kind=0.56, attach=0.1, mirror=0.2, repeat=0.1, length=0.2, width=0.2)
        larger = gene(kind=0.515, attach=0.1, mirror=0.2, repeat=0.1, length=0.6, width=0.6)
        self.assertEqual(soak(), 0)
        self.assertGreater(soak(FILTER), 0.9)
        self.assertGreater(soak(larger), soak(FILTER))
        self.assertEqual(soak(jaws), 0)
        self.assertEqual(soak(FILTER, jaws), 0)
        # A small mutation is all it takes to turn one into the other.
        self.assertEqual([kind_of(k) for k in (0.515, 0.54)], ['filter', 'mouth'])

    def test_only_small_bodies_can_live_on_broth(self):
        def soak(size):
            # with a filter to match its size
            return Creature(gene(length=size, width=size, repeat=0.1) + gene(
                kind=0.515, attach=0.1, mirror=0.2, repeat=0.1, length=size, width=size)).vitals
        speck, middling, big = soak(0.1), soak(0.3), soak(0.7)
        self.assertLess(speck['mass'], 2)
        self.assertGreater(middling['soak'], 0.7 * speck['soak'])               # a slope, not a wall, for the first steps up
        self.assertLess(big['soak'], 0.15 * speck['soak'])


class FirstEyeTest(unittest.TestCase):
    EYE = gene(kind=0.73, attach=0.4, position=0.85, angle=0.5, length=0.5, width=0.5, mirror=0.2, repeat=0.1)

    def first_wires(self, dna):
        """What the first eye of 2,000 children is wired to, for a parent of this DNA that has none."""
        rng, found = random.Random(3), []
        with mock.patch.object(nerves, 'mutate', lambda dna, *_: list(dna) + self.EYE):
            for _ in range(2000):
                grown = NervousSystem(nerves.inherit(dna, rng, 1)).grown
                found.append([(SENSES[s], TARGETS[t], w) for s, t, w in grown if s < len(SENSES) and SENSES[s] in nerves.FEELS['eye']])
        return found

    def test_first_eyes_steer_toward_or_away(self):
        steer = [w for wires in self.first_wires(SOAKER) for _, target, w in wires[:1] if target == 'turn']
        self.assertGreater(len(steer), 0.95 * 2000)     # now and then a wire that sprouted by chance got there first
        self.assertAlmostEqual(sum(w > 0 for w in steer) / len(steer), 0.5, delta=0.06)     # which way is left to chance

    def test_what_cannot_move_gets_no_steering(self):
        self.assertFalse([w for wires in self.first_wires(gene(repeat=0.1)) for w in wires if w[1] == 'turn'])


class LeafFocusTest(unittest.TestCase):
    """Plants without mouths win light from those with, but there is no more of it in all."""
    MOUTH = gene(kind=0.56, attach=0.1, mirror=0.2, repeat=0.1)

    def earned(self, *plants):
        world = World(seed=1, founders=(), plain=True)
        grown = [Creature(dna) for dna in plants]
        for c in grown:
            c.age = 1000
        world._shine({(0, 0): grown})
        return [c.eaten['light'] for c in grown]

    def test_a_mouth_costs_a_plant_light_that_its_neighbor_gets(self):
        plain, fair = self.earned(WATER_PLANT, WATER_PLANT)
        with_mouth, beside_it = self.earned(WATER_PLANT + self.MOUTH, WATER_PLANT)
        self.assertAlmostEqual(plain, fair, delta=0.01 * plain)     # the first uses up a little soil
        self.assertLess(with_mouth, 0.85 * plain)
        self.assertGreater(beside_it, 1.05 * plain)
        self.assertLessEqual(with_mouth + beside_it, plain + fair)

    def test_alone_it_loses_little(self):
        (alone,), (bare,) = self.earned(WATER_PLANT + self.MOUTH), self.earned(WATER_PLANT)
        self.assertTrue(0.75 * bare < alone < 0.98 * bare)      # not the third or more that it loses in company

    def test_bigger_mouths_cost_more_and_none_cost_nothing(self):
        big = gene(kind=0.56, attach=0.1, mirror=0.2, repeat=0.1, length=0.9, width=0.9)
        none, small, large = (Creature(WATER_PLANT + extra).vitals['leaf_focus'] for extra in ([], self.MOUTH, big))
        self.assertEqual((none, Creature(HUNTER).vitals['leaf_focus']), (1, 1))
        self.assertGreater(none, small)
        self.assertGreater(small, large)


class ShoreTest(unittest.TestCase):
    """Plants have to take the land by way of the shore, and need roots to stay."""

    def test_seeds_only_cross_at_the_shore(self):
        for tide in (0.04, 0.0):
            ground = World(settings=Settings(seed=4, tide=tide)).terrain
            sea = next(i for i, d in enumerate(ground.depth) if d > 0.7)
            reach = max(tide, 0.02)
            for tile, height in enumerate(ground.height):
                wet, near = bool(ground.depth[tile]), abs(height - ground.water) <= reach
                self.assertEqual(ground.seed_can_reach(sea, tile), wet or near)
                if not wet:
                    self.assertTrue(ground.seed_can_reach(next(i for i, d in enumerate(ground.depth) if not d), tile))

    def test_seeds_on_land_are_only_as_wet_as_their_parent(self):
        world = World(seed=1, founders=(), plain=True)
        parent = world.add(PLANT)
        def wetness():
            parent.energy, parent.water = parent.build_cost * 20, parent.vitals['tank'] / 4
            with mock.patch.object(world_module, 'inherit', lambda dna, *_: list(dna)):
                child = world._conceive(parent, None, 300, 300, 20)
            return child.water / child.vitals['tank']
        self.assertAlmostEqual(wetness(), 0.25)
        world.terrain.depth = [1.0] * len(world.terrain.depth)
        self.assertAlmostEqual(wetness(), 1)

    def test_without_roots_a_plant_withers_on_dry_land_but_not_in_water(self):
        world = World(seed=1, founders=(), plain=True)
        world.terrain.moisture = [0.0] * len(world.terrain.moisture)
        floater, rooted = Creature(WATER_PLANT), Creature(PLANT)
        for c in (floater, rooted):
            c.water = 0.0
            world._shine({(0, 0): [c]})
        self.assertLess(floater.health, floater.vitals['health'])
        self.assertEqual(rooted.health, rooted.vitals['health'])        # it waits for rain
        floater.health = floater.vitals['health']
        world.terrain.depth = [1.0] * len(world.terrain.depth)
        world._shine({(0, 0): [floater]})
        self.assertEqual(floater.health, floater.vitals['health'])


class StressTest(unittest.TestCase):
    """Parents that have had a hard time have children that mutate more."""

    def test_hardship_is_whatever_is_worst(self):
        c = Creature(ANCESTOR)
        self.assertEqual(c.hardship, 0)
        for name, bad in (('energy', 0.0), ('water', 0.0), ('choking', 1.0), ('health', 0.0)):
            c = Creature(ANCESTOR)
            setattr(c, name, bad)
            self.assertEqual(c.hardship, 1, name)

    def test_a_hard_time_tells_soon_and_fades_slowly(self):
        world = World(seed=1, founders=(), plain=True)
        world.usual_light = 0       # so that it only has the energy it is given
        c = world.add(PLANT)
        def live(ticks, energy):
            for _ in range(ticks):
                c.energy, c.next_breeding = energy, 10**6
                world.step()
            return c.strain
        starved = live(60, c.build_cost * 0.05)
        self.assertGreater(starved, 0.6)
        after = live(100, c.build_cost)
        self.assertTrue(0.6 * starved < after < starved)
        self.assertLess(live(1500, c.build_cost), 0.1)

    def test_strain_raises_the_rate_and_two_parents_share_it(self):
        rates = []
        def note(dna, rng, rate, stressed):
            rates.append(rate / world_module.MUTATION_RATE / world.settings.mutation)
            return list(dna)
        world = World(seed=1, founders=(), plain=True)
        a, b = world.add(ANCESTOR), world.add(ANCESTOR)
        with mock.patch.object(world_module, 'inherit', note):
            for strain, mate in ((0, None), (1, None), (1, b)):
                a.strain, a.energy, b.energy = strain, a.build_cost * 9, b.build_cost * 9
                world._conceive(a, mate, 300, 300, 20)
        self.assertEqual([round(r, 6) for r in rates], [1, 3, 2])


class SpeckTest(unittest.TestCase):
    """The simplest life is food for the rest, and lasts by breeding fast."""
    @staticmethod
    def body(size, **more):
        return Creature(gene(length=size, width=size, repeat=0.1) + metabolism(), **more)

    def test_specks_are_cheap_and_quick_to_raise(self):
        speck, big = self.body(0.1), self.body(0.9)
        self.assertGreater(speck.tiny, 0.8)
        self.assertLess(big.tiny, 0.01)
        self.assertLess(speck.adult_cost / speck.vitals['mass'], 0.85 * big.adult_cost / big.vitals['mass'])
        self.assertLess(self.body(0.1, newborn=True).grows_at, 0.5 * self.body(0.9, newborn=True).grows_at)

    def test_the_young_of_something_big_are_not_specks(self):
        young, old = self.body(0.6, newborn=True), self.body(0.6)
        self.assertEqual(young.tiny, old.tiny)
        self.assertAlmostEqual(young.build_cost / young.size, old.build_cost)

    def test_a_speck_divides_for_no_more_than_two_parents_would_pay(self):
        def markup(size):
            world = World(seed=1, founders=(), plain=True)
            parent = world.add(self.body(size).dna)
            parent.energy = before = parent.build_cost * 4
            child = world._conceive(parent, None, parent.x, parent.y, 20)
            return (before - parent.energy) / (child.build_cost + child.energy)
        self.assertLess(markup(0.05), 1.05)
        self.assertGreater(markup(0.9), 1.2)


class WaitingMouthTest(unittest.TestCase):
    """What lives by waiting for food to touch it can hold only small prey, and a rooted plant eats for fertilizer."""
    MOUTH = gene(kind=0.56, attach=0.1, mirror=0.2, repeat=0.1)
    ROOT = gene(kind=0.9, attach=0.1, mirror=0, repeat=0.1)

    def test_a_waiting_mouth_holds_small_prey_but_not_its_equals(self):
        eater, equal = Creature(SOAKER + self.MOUTH), Creature(SOAKER + self.MOUTH)
        small = Creature(SOAKER + self.MOUTH, size=0.5)
        self.assertAlmostEqual(eater.grip_on(small), 1)
        self.assertAlmostEqual(eater.grip_on(equal), 1 / 8)
        self.assertLess(eater.grip_on(Creature(HUNTER)), 0.01)
        self.assertEqual((eater.grip_on(Creature(PLANT)), eater.grip_on(Remains(Creature(HUNTER)))), (1, 1))

    def test_a_plant_barely_hurts_the_grazer_that_eats_it_even_with_nerves(self):
        def harm(extra):
            world = World(seed=1, founders=(), plain=True)
            plant, grazer = world.add(PLANT + self.MOUTH + extra), Creature(FISH)
            before = grazer.health
            world._eat(plant, grazer)
            return before - grazer.health, plant.bite_damage(grazer)
        for extra in ([], wire('always', 'bite', 2)):
            done, could = harm(extra)
            self.assertGreater(done, 0)
            self.assertLess(done, could / 4)

    def test_prey_feeds_a_rooted_plant_like_fertilizer(self):
        world = World(seed=1, founders=(), plain=True)
        plant, floater = world.add(PLANT + self.MOUTH), Creature(WATER_PLANT + self.MOUTH)
        meal = Remains(Creature(HUNTER))
        world._eat(plant, meal)
        world._eat(floater, meal)
        self.assertGreater(plant.fed, 0)
        self.assertEqual(floater.fed, 0)
        self.assertLess(plant.eaten['remains'], floater.eaten['remains'])
        gained = []
        for soil in (0.1, 0.9):
            world.terrain.fertility[0] = soil
            fed = world._richness(plant, 0, 0)
            plant.fed, was = 0.0, plant.fed
            gained.append(fed - world._richness(plant, 0, 0))
            plant.fed = was
        self.assertGreater(gained[0], 5 * gained[1])        # so it only pays on poor soil
        plant.fed = before = 0.5
        world._shine({(0, 0): [plant]})
        self.assertLess(plant.fed, before)      # and is used up by growing

    def test_a_meal_is_split_without_making_energy(self):
        world = World(seed=1, founders=(), plain=True)
        world.terrain.fertility = [0.0] * len(world.terrain.fertility)
        plant, meal = world.add(PLANT + self.MOUTH), Remains(Creature(HUNTER))
        energy = lambda: meal.build_cost * meal.left + meal.energy
        before = energy()
        world._eat(plant, meal)
        wasted = max(world.terrain.fertility) / world_module.FEEDS_SOIL
        self.assertAlmostEqual(before - energy(), plant.eaten['remains'] + plant.fed + wasted)

    def test_the_first_nerve_to_a_mouth_adjusts_its_habit(self):
        def bites(weight, taste):
            senses = [0.0] * len(SENSES)
            senses[SENSES.index('taste')], senses[SENSES.index('always')] = taste, 1.0
            return NervousSystem(SOAKER + self.MOUTH + wire('always', 'bite', weight)).think(senses)[2]
        self.assertTrue(bites(-0.1, 0.6))       # a weak one leaves it able to eat
        self.assertFalse(bites(-0.1, 0.1))      # but choosier
        self.assertFalse(bites(-1, 0.6))        # and a strong one can keep it shut

    def test_new_wires_reach_the_mouth_of_what_can_move(self):
        rng, bite = random.Random(1), TARGETS.index('bite')
        def reached(dna):
            return sum(any(t == bite for _, t, _ in NervousSystem(inherit(dna, rng, 1)).grown) for _ in range(3000))
        self.assertGreater(reached(SOAKER + self.MOUTH), 15)
        self.assertLess(reached(SOAKER[:9] + self.MOUTH), 15)


class SizeTest(unittest.TestCase):
    """Worlds come in sizes, and with edges that join up or walls."""

    def test_small_is_half_of_medium_and_large_is_twice(self):
        small, medium, large = (w * h for w, h in SIZES.values())
        self.assertEqual((small * 2, large), (medium, medium * 2))
        self.assertEqual((Settings(seed=1).width, Settings(seed=1).height), SIZES['medium'])

    def test_life_and_land_fill_a_world_of_any_size(self):
        for (width, height), wrap in itertools.product([*SIZES.values(), (600, 1500)], (True, False)):
            world = World(settings=Settings(seed=3, width=width, height=height, wrap=wrap))
            tiles = width // 25 * (height // 25)
            self.assertEqual({len(world.terrain.depth), len(world.terrain.broth), len(world.terrain.moisture)}, {tiles})
            self.assertAlmostEqual(len(world.creatures) / (150 * width * height / 1.4e6), 1, delta=0.02)
            for _ in range(120):
                world.step()
            self.assertTrue(world.creatures)
            for thing in world.creatures + world.remains:
                self.assertTrue(0 <= thing.x < width and 0 <= thing.y < height)

    def test_walls_part_what_a_wrapped_world_joins(self):
        for wrap in (True, False):
            world = World(settings=Settings(seed=1, wrap=wrap), founders=(), plain=True)
            left, right = Creature(HUNTER, 5, 500), Creature(FISH, 1395, 500)
            self.assertAlmostEqual(world._offset(left, right)[0], 10 if wrap else 1390)
            self.assertEqual(len(world.terrain._beside(0)), 4 if wrap else 2)
            world.creatures = [left, right]
            grid = {(int(c.x // 50), int(c.y // 50)): [c] for c in world.creatures}
            self.assertEqual(world._crowded(5, 500, 50, {(27, 10): [Creature(PLANT, 1395, 500)]}), wrap)
            seen = world._sense(right, grid, 0)[0]
            self.assertEqual(len(seen), len(SENSES))

    def test_a_swimmer_turns_away_from_a_wall(self):
        world = World(settings=Settings(seed=1, wrap=False), founders=(), plain=True)
        c = Creature(ANCESTOR, 1398, 500)
        world._swim(c, 30, 10, 0)
        self.assertTrue(1380 < c.x < 1400)
        self.assertAlmostEqual(c.facing, 150)
        world = World(seed=1, founders=(), plain=True)
        c = Creature(ANCESTOR, 1398, 500)
        world._swim(c, 0, 10, 0)
        self.assertAlmostEqual(c.x, 8)

    def test_size_and_walls_are_checked_and_saved(self):
        chosen = Settings.make({'seed': '4', 'width': '600', 'height': '800', 'wrap': 'false'})
        self.assertEqual((chosen.width, chosen.height, chosen.wrap), (600, 800, False))
        for wrong in ({'width': '610'}, {'width': '100'}, {'height': '9000'}, {'height': 'nan'}, {'wrap': 'maybe'}):
            with self.assertRaises(ValueError):
                Settings.make(wrong)
        world = World(settings=chosen)
        for _ in range(60):
            world.step()
        again = saves.thaw(json.loads(json.dumps(saves.freeze(world))))
        for _ in range(60):
            world.step(), again.step()
        self.assertEqual([(c.x, c.y, c.energy) for c in world.creatures], [(c.x, c.y, c.energy) for c in again.creatures])

    def test_worlds_saved_before_there_were_sizes_still_load(self):
        data = json.loads(json.dumps(saves.freeze(World(seed=1))))
        for name in ('width', 'height', 'wrap'):
            del data['settings'][name]
        for name in ('wide', 'high', 'wraps', 'columns', 'rows', 'area'):
            del data['terrain'][name]
        world = saves.thaw(data)
        world.step()
        self.assertEqual((world.width, world.terrain.columns, world.wraps), (1400, 56, True))


class SaveTest(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        for module in (saves, museum):
            patch = mock.patch.object(module, 'FOLDER', Path(folder.name) / module.__name__)
            patch.start()
            self.addCleanup(patch.stop)

    @staticmethod
    def state(world):
        return ([(c.id, c.x, c.y, c.energy, c.health, c.dna, c.size, c.role, c.nerves.state) for c in world.creatures],
                [(r.x, r.y, r.energy) for r in world.remains], world.history, world.terrain.broth, list(world.museum.fossils.values()))

    def test_a_loaded_world_goes_on_just_as_it_would_have(self):
        for start, ticks in (('origins', 1500), ('classic', 150)):
            world = World(settings=Settings(seed=2, start=start))
            for _ in range(ticks):
                world.step()
            saves.save('2026-01-01-000000', world)
            again = saves.load('2026-01-01-000000')
            self.assertEqual(vars(world).keys(), vars(again).keys())
            for a, b in zip(world.creatures, again.creatures):
                self.assertEqual(vars(a).keys(), vars(b).keys())
                for name in vars(a).keys() - {'nerves', 'line', 'parents', 'young', 'bitten_by'}:   # those hold other objects
                    self.assertEqual(getattr(a, name), getattr(b, name), name)
                self.assertEqual([p.id for p in a.parents], [p.id for p in b.parents])
            for w in (world, again):
                for _ in range(150):
                    w.step()
            def nameless(state):    # ids are handed out across all worlds, so newborns differ in that alone
                return [c[1:] for c in state[0]], *state[1:]
            self.assertEqual(nameless(self.state(world)), nameless(self.state(again)))
            self.assertEqual(world.museum.tree([], 0)['species'], again.museum.tree([], 0)['species'])

    def test_the_same_seed_and_settings_give_the_same_world(self):
        chosen = Settings(seed=9, water=0.6, vents=12, seasons=0.8, mutation=2.0)
        worlds = World(settings=chosen), World(settings=chosen), World(seed=9)
        for world in worlds:
            for _ in range(600):
                world.step()
        a, b, c = ([(c.x, c.y, c.energy, c.dna) for c in w.creatures] for w in worlds)
        self.assertEqual(a, b)
        self.assertNotEqual(a, c)
        self.assertEqual(museum.record(worlds[0])['settings'], chosen.as_dict())

    def test_settings_are_checked(self):
        self.assertEqual(Settings.make({'seed': '7', 'water': '0.5'}), Settings(seed=7, water=0.5))
        self.assertNotEqual(Settings.make().seed, Settings.make().seed)
        self.assertEqual({s['name'] for s in form()}, set(RANGES))
        for wrong in ({'seed': 'x'}, {'seed': -1}, {'seed': 2 ** 60}, {'water': 2}, {'light': 'nan'}, {'vents': 'inf'}, {'start': 'x'}, {'gods': 1}):
            with self.assertRaises(ValueError, msg=wrong):
                Settings.make(wrong)

    def test_leaving_a_world_keeps_it_and_a_save_by_hand_is_never_overwritten(self):
        simulation = Simulation(Settings(seed=1))
        first = simulation.run
        simulation.step(100, 0)
        by_hand = simulation.save()['name']
        for _ in range(2):
            simulation.step(100, 0)
        simulation.reset(Settings(seed=2))
        self.assertNotIn(simulation.run, (first, by_hand))
        self.assertEqual({s['name']: (s['tick'], s['settings']['seed']) for s in simulation.options()['saved']},
                         {first: (300, 1), by_hand: (100, 1)})
        simulation.load(by_hand)
        self.assertEqual((simulation.world.tick, simulation.world.settings.seed), (100, 1))
        self.assertNotIn(simulation.run, (first, by_hand))      # it branches off
        simulation.load(first)
        self.assertEqual((simulation.world.tick, simulation.run), (300, first))     # and this goes on
        with self.assertRaises(ValueError):
            simulation.load(first)

    def test_pages_get_every_body_again_in_another_world(self):
        simulation = Simulation(Settings(seed=1))
        seen = simulation.step(0, 0)
        simulation.reset(Settings(seed=2))
        now = simulation.step(5, seen['newest'] + 10 ** 6, seen['epoch'])
        self.assertEqual((now['tick'], len(now['bodies'])), (0, len(now['creatures'])))
        self.assertEqual(simulation.step(5, now['newest'], now['epoch'])['tick'], 5)

    def test_bad_saves_are_turned_away(self):
        saves.FOLDER.mkdir()
        (saves.FOLDER / '2026-01-01-000000.json.gz').write_bytes(b'not a save')
        self.assertEqual(saves.summaries(), [])
        for name in ('2026-01-01-000000', '2026-01-01-000001', '../../etc/passwd', ''):
            with self.assertRaises(ValueError):
                saves.load(name)
        for data in ([], {}, {'format': saves.FORMAT + 1}, {'format': saves.FORMAT}):
            with self.assertRaises(ValueError):
                saves.thaw(data)


class OriginsTest(unittest.TestCase):
    MOUTH = gene(kind=0.56, attach=0.1, mirror=0.2, repeat=0.1)

    def touching(self, dna, origins=True):
        """A creature touching a speck on dry ground, in a world of just the two."""
        world = World(seed=1, founders=(), plain=True, origins=origins)
        eater, food = world.add(dna), world.add(GERM)
        for c in (eater, food):
            c.x, c.y, c.next_breeding = 300, 300, 10**6
        for _ in range(12):
            world.step()
        return eater, food

    def test_the_first_cells_live_on_broth_alone(self):
        cell = Creature(SOAKER)
        self.assertFalse(cell.vitals['light'] or cell.vitals['bite'] or cell.is_plant)
        self.assertEqual(cell.role, 'soaker')
        with mock.patch('world.FIND_LIGHT', 0):
            world = World(seed=3)
            self.assertGreater(sum(world.terrain.broth[world.terrain.tile(c.x, c.y)] >= 1
                                   for c in world.creatures), 140)     # by the vents
            for _ in range(3000):
                world.step()
        self.assertGreater(len(world.creatures), 40)
        self.assertGreater(world.counts()['soaker'], len(world.creatures) / 2)

    def test_light_is_found_once_and_then_left_to_mutation(self):
        world = World(seed=3, founders=[(SOAKER + metabolism(), 1, False)])
        self.assertFalse(world.lit)
        parent = world.creatures[0]
        parent.energy = 1000
        with mock.patch('world.FIND_LIGHT', 1), mock.patch('world.MUTATION_RATE', 1e-9):
            child = world._breed(parent, {})
            self.assertEqual(child.dna, SOAKER[:GENE_SIZE] + FIRST_LEAF + SOAKER[GENE_SIZE:] + metabolism())
            world.tick = 7
            world._welcome(child)
            self.assertTrue(child.leafy_line and not parent.leafy_line)
            self.assertEqual((world.lit, world.light_found), (True, 7))
            self.assertEqual(world._breed(parent, {}).dna, SOAKER + metabolism())
            child.energy, child.age = 1000, 1000
            self.assertTrue(world._breed(child, {}).leafy_line)
        world.creatures.remove(child)
        world.step()
        self.assertFalse(world.lit)     # so it can be found again

    def test_a_parent_saves_up_for_the_first_leaf(self):
        world = World(seed=3, founders=[(SOAKER + metabolism(), 1, False)])
        parent = world.creatures[0]
        parent.energy = parent.build_cost * 1.2      # enough for a bare child but not a leafy one
        with mock.patch('world.FIND_LIGHT', 1):
            self.assertIsNone(world._breed(parent, {}))
        with mock.patch('world.FIND_LIGHT', 0), mock.patch('world.MUTATION_RATE', 1e-9):
            self.assertIsNone(world._breed(parent, {}))
            parent.energy = parent.build_cost * 2.5
            before = parent.energy
            child = world._breed(parent, {})
            self.assertEqual(child.dna, SOAKER[:GENE_SIZE] + FIRST_LEAF + SOAKER[GENE_SIZE:] + metabolism())
            self.assertAlmostEqual(before - parent.energy, (child.build_cost + child.energy)
                                   * (1 + (world_module.LONE_COST - 1) * (1 - parent.tiny)))
            parent.energy = before
            self.assertEqual(world._breed(parent, {}).dna, SOAKER + metabolism())

    def test_leaves_and_a_filter_share_a_body_but_neither_does_its_best(self):
        def soak(leaf):
            return Creature(SOAKER + leaf).vitals['soak']
        small = gene(kind=0.94, attach=0.1, length=0.05, width=0.05, repeat=0.1)
        self.assertTrue(0.25 < soak(small) / soak([]) < 0.6)
        self.assertTrue(0.15 < soak(FIRST_LEAF) / soak([]) < 0.4)
        self.assertEqual(Creature(GERM).vitals['soak'], 0)       # it still takes a filter

    def test_broth_feeds_small_bare_bodies_best(self):
        def worth(dna):
            c = Creature(dna)
            return c.vitals['soak'] / c.upkeep
        big = gene(length=0.9, width=0.9, repeat=0.1) + SOAKER[GENE_SIZE:]
        self.assertGreater(worth(SOAKER), 1.5 * worth(big))
        self.assertGreater(worth(SOAKER), 5 * worth(GERM))

    def test_broth_is_used_up_and_comes_from_plants_and_waste(self):
        world = World(seed=3, founders=())
        ground = world.terrain
        tile = max(range(len(ground.broth)), key=lambda i: ground.depth[i] - ground.broth[i])
        ground.broth[tile] = 0.0
        plant = world.add(GERM)
        plant.x, plant.y = (tile % 56 + 0.5) * 25, (tile // 56 + 0.5) * 25
        world._shine({0: [plant]})
        self.assertGreater(ground.broth[tile], 0)
        cell = world.add(SOAKER)
        cell.x, cell.y = plant.x, plant.y
        before = ground.broth[tile]
        world._soak(cell)
        self.assertAlmostEqual(before - ground.broth[tile], cell.eaten['broth'])
        self.assertGreater(cell.eaten['broth'], 0)
        world._waste(cell, 0.1)
        self.assertGreater(ground.broth[tile], before)
        self.assertEqual(sum(World(seed=3, origins=False).terrain.broth), 0)

    def test_a_mouth_feeds_by_reflex_but_only_in_origins(self):
        eater, food = self.touching(GERM + self.MOUTH)
        self.assertGreater(eater.eaten['plants'], 0)
        self.assertLess(food.health, food.vitals['health'])
        self.assertEqual(self.touching(GERM + self.MOUTH, origins=False)[0].eaten['plants'], 0)
        self.assertEqual(self.touching(GERM)[0].eaten['plants'], 0)

    def test_nerves_that_control_the_mouth_can_keep_it_shut(self):
        eater, _ = self.touching(GERM + self.MOUTH + wire('always', 'bite', -1))
        self.assertEqual(eater.eaten['plants'], 0)

    FINS = gene(kind=0.31, attach=0.1, position=0.4, angle=0.7, length=0.1, width=0.3, mirror=0.8, repeat=0.1)

    def test_everything_is_born_with_the_mood_habit(self):
        nerves = NervousSystem(GERM)
        self.assertEqual((nerves.wires, nerves.grown, nerves.cost), (list(INNATE), [], 0))
        def tumble(**felt):
            senses = [0.0] * len(SENSES)
            for sense, value in {'always': 1.0, **felt}.items():
                senses[SENSES.index(sense)] = value
            return NervousSystem(GERM).think(senses)[-1]
        self.assertEqual(tumble(gaining=0.5), 0)
        self.assertGreater(tumble(gaining=-0.5), 0.8)
        self.assertGreater(tumble(choking=1), 0.8)
        self.assertLess(tumble(), 0.2)

    def test_genes_build_on_mood(self):
        senses = [0.0] * len(SENSES)
        senses[SENSES.index('gaining')] = 1.0
        calm = NervousSystem(GERM).think(senses)
        moved = NervousSystem(GERM + wire('mood', 'go', 2) + wire('hunger', 'mood', 1)).think(senses)
        self.assertEqual(calm[1], 0)     # 'always' is off in this test
        self.assertGreater(moved[1], 0.9)
        self.assertFalse(NervousSystem(GERM + wire('gaining', 'mood', -4)).think(senses)[-1] == calm[-1])

    def test_only_what_can_move_is_moved_by_mood(self):
        tailless = GERM[:-GENE_SIZE]
        self.assertFalse(Creature(tailless).can_act)
        self.assertFalse(Creature(tailless + self.MOUTH).can_act)
        self.assertTrue(Creature(GERM).can_act)

    def test_a_flagellum_suits_specks_in_water_and_fins_suit_big_bodies(self):
        tail = GERM[-GENE_SIZE:]
        self.assertGreater(Creature(GERM).top_speed(1, 0), 0)
        self.assertEqual(Creature(GERM).top_speed(0, 0), 0)
        def push(body, extra):
            return Creature(body + extra).vitals['swim'] - Creature(body).vitals['swim']
        speck, big = GERM[:-GENE_SIZE], gene(length=0.9, width=0.9, repeat=0.1)
        self.assertLess(push(big, tail), push(big, self.FINS) / 5)
        # It takes a speck a little faster than the water, and no bunch of them makes it a match for a fish.
        self.assertGreater(Creature(SOAKER).vitals['swim'], CURRENT)
        self.assertLess(Creature(SOAKER + 5 * tail).vitals['swim'], Creature(FISH).vitals['swim'] / 3)

    def test_the_short_cut_for_simple_nerves_agrees_with_the_full_network(self):
        self.assertTrue(Creature(GERM).simple)
        self.assertFalse(Creature(GERM + wire('mood', 'go', 1)).simple)
        for gaining, pain, choking in ((0, 0, 0), (0.02, 0, 0), (-0.1, 0, 0.1), (0.4, 0.2, 0), (-1, 1, 1)):
            senses = [0.0] * len(SENSES)
            for sense, value in (('always', 1), ('gaining', gaining), ('pain', pain), ('choking', choking)):
                senses[SENSES.index(sense)] = value
            _, go, *_, tumble = NervousSystem(GERM).think(senses)
            short = NervousSystem(GERM).reflex(gaining, pain, choking)
            self.assertAlmostEqual(go, short[0])
            self.assertAlmostEqual(tumble, short[1])

    def test_fins_and_mood_find_the_good_water(self):
        """Swimmers that feel their income should gather where it is best; a deaf mood should not."""
        def closeness(dna, seed):
            world = World(seed=seed, founders=())
            world.terrain.depth = [1.0] * len(world.terrain.depth)
            swimmers = [world.add(dna) for _ in range(40)]
            for c in swimmers:
                c.x, c.y = world.rng.uniform(400, 1000), world.rng.uniform(200, 800)
            total = 0.0
            for tick in range(1500):
                for c in swimmers:
                    # Food falls thickest at the middle.
                    c.eaten['light'] += math.exp(-math.hypot(c.x - 700, c.y - 500) / 100)
                    world._act(c, {})
                    if tick >= 1000:
                        total += math.hypot(c.x - 700, c.y - 500)
            return total / 40 / 500
        fast = GERM + self.FINS * 3
        deaf = fast + wire('gaining', 'mood', -3)
        self.assertLess(closeness(fast, 1), closeness(deaf, 1) * 0.75)

    def test_specks_drift_but_stay_in_the_water(self):
        world = World(seed=3)
        speck, ground = world.creatures[0], world.terrain
        fastest = max((i for i, flows in enumerate(ground.currents) if flows), key=lambda i: sum(map(abs, ground.currents[i])))
        speck.x, speck.y = (fastest % ground.columns + 0.5) * TILE, (fastest // ground.columns + 0.5) * TILE
        travelled = 0.0
        for _ in range(300):
            x, y = speck.x, speck.y
            world._drift(speck)
            travelled += abs(speck.x - x) % 1300 + abs(speck.y - y) % 900
            self.assertTrue(world.terrain.depth[world.terrain.tile(speck.x, speck.y)])
        self.assertGreater(travelled, 50)

    def test_what_only_drifts_stays_among_its_neighbors(self):
        world = World(seed=3, founders=())
        ground = world.terrain
        x, y = next(((i % ground.columns + 0.5) * TILE, (i // ground.columns + 0.5) * TILE)
                    for i, depth in enumerate(ground.depth) if depth > 0.8)
        cell, hunter = GERM[:GENE_SIZE], GERM[:GENE_SIZE] + self.MOUTH
        # Whatever they weigh, and however long it takes.
        some = [world.add(dna) for dna in (cell, hunter, gene(length=0.6, width=0.6, repeat=0.1))]
        for c in some:
            c.x, c.y = x, y
        for _ in range(500):
            for c in some:
                world._drift(c)
        self.assertEqual(len({(c.x, c.y) for c in some}), 1)
        self.assertNotEqual((some[0].x, some[0].y), (x, y))

    def test_a_main_current_goes_round_the_world(self):
        for seed, wraps in ((3, True), (3, False)):
            ground = Terrain(random.Random(seed), water=0.8, tide=0.03, wraps=wraps)
            for i, flows in enumerate(ground.currents):
                if flows:
                    left, right, top, bottom = flows
                    self.assertAlmostEqual(right - left + bottom - top, 0, delta=0.001)     # nothing piles up
                    self.assertLessEqual(math.hypot(left + right, top + bottom) / 2, CURRENT + 0.001)
                    self.assertTrue(ground.depth[i])
            edge = ground.currents[ground.columns - 1::ground.columns]
            across = sum(flows[1] for flows in edge if flows)
            self.assertEqual(across > 1, wraps)         # walls stop it, so there it goes round inside them
            open_sea = [math.hypot(*ground.current((i % ground.columns + 0.5) * TILE, (i // ground.columns + 0.5) * TILE))
                        for i, height in enumerate(ground.height) if height < 0.77]
            self.assertGreater(sum(v > 0.9 * CURRENT for v in open_sea) / len(open_sea), 0.1)
            self.assertGreater(sum(v < 0.4 * CURRENT for v in open_sea) / len(open_sea), 0.1)     # still water

    def test_broth_goes_with_the_current(self):
        ground = Terrain(random.Random(3), water=0.8)
        start, to, share = max(ground.streams, key=lambda stream: stream[2])
        ground.broth = [0.0] * len(ground.broth)
        ground.broth[start] = 1.0
        ground.waters, ground.wells = [], []
        ground._simmer()
        self.assertAlmostEqual(ground.broth[to], share)
        self.assertAlmostEqual(sum(ground.broth), BROTH_LASTS)

    def test_whatever_holds_its_place_in_a_current_is_brought_food(self):
        world = World(seed=3, founders=())
        ground = world.terrain
        start, to, _ = max(ground.streams, key=lambda stream: stream[2])
        def caught(streams):
            ground.streams, ground.wells = streams, []
            ground.broth = [1.0 if d else 0.0 for d in ground.depth]
            parked = Creature(SOAKER)
            parked.x, parked.y = (to % ground.columns + 0.5) * TILE, (to // ground.columns + 0.5) * TILE
            for tick in range(400):
                world._soak(parked)
                if tick % 10 == 0:
                    ground._simmer()
            return parked.eaten['broth']
        self.assertGreater(caught(ground.streams), 1.05 * caught([]))

    def test_only_leaves_send_their_young_far(self):
        for dna, near in ((SOAKER, True), (GERM, False)):
            world = World(seed=3, founders=())
            gaps = []
            with mock.patch('world.MUTATION_RATE', 1e-9), mock.patch('world.FIND_LIGHT', 0):
                for _ in range(20):
                    parent = world.add(list(dna))
                    parent.energy = 1000
                    child = world._breed(parent, {})
                    if child:
                        gaps.append(world._offset(parent, child)[0])
            self.assertEqual(max(gaps) <= parent.radius + 0.001, near)

    def test_a_simple_mouth_spares_its_close_family(self):
        world = World(seed=3, founders=())
        eater, other = world.add(GERM[:GENE_SIZE] + self.MOUTH), world.add(GERM[:GENE_SIZE])
        eater.x, eater.y = other.x, other.y = 500, 500
        grid = {(gx, gy): [other] for gx in range(world.columns) for gy in range(world.rows)}
        for mine, theirs, spared in (([], [eater.id], True), ([other.id], [], True), ([7], [7], True), ([7], [8], False), ([], [], False)):
            eater.parentage, other.parentage, before = mine, theirs, other.health
            world._sip(eater, grid)
            self.assertEqual(other.health == before, spared)

    def test_whiskers_feel_which_way_the_water_comes(self):
        whisker = gene(kind=0.29, attach=0.1, mirror=0, length=0.5, repeat=0.1)
        world = World(seed=3, founders=())
        ground = world.terrain
        i = max((i for i, flows in enumerate(ground.currents) if flows),
                key=lambda i: math.hypot(*ground.current((i % ground.columns + 0.5) * TILE, (i // ground.columns + 0.5) * TILE)))
        for extra, feels in ((whisker, True), ([], False)):
            c = world.add(SOAKER + extra)
            c.x, c.y = (i % ground.columns + 0.5) * TILE, (i // ground.columns + 0.5) * TILE
            across, down = ground.current(c.x, c.y)
            upstream = math.degrees(math.atan2(-down, -across))
            for turn, side in ((0, 0), (-90, 0.5), (90, -0.5)):
                c.facing = (upstream + turn) % 360
                strength, where = world._feel_current(c)
                self.assertEqual(strength > 0.3, feels)
                self.assertAlmostEqual(where, side if feels else 0)

    def test_two_antennae_tell_where_broth_is(self):
        world = World(seed=3, founders=())
        ground = world.terrain
        i = next(i for i, depth in enumerate(ground.depth) if depth > 0.9)
        for mirror, tells in ((0.8, True), (0.2, False)):
            nose = gene(kind=0.79, attach=0.1, angle=0.6 if tells else 0.5, mirror=mirror, length=0.4, repeat=0.1)
            c = world.add(SOAKER + nose)
            c.x, c.y, c.facing = (i % ground.columns + 0.5) * TILE, (i // ground.columns + 0.5) * TILE, 0.0
            reach = c.vitals['smell_range'] / 2
            ground.broth = [0.0] * len(ground.broth)
            ground.broth[ground.tile(c.x, c.y + reach)] = 2.0
            senses = dict(zip(SENSES, world._sense(c, {}, 1.0)[0]))
            self.assertGreater(senses['smell'], 0)
            self.assertAlmostEqual(senses['smell side'], 0.5 if tells else 0)

    def test_only_what_can_move_holds_on_to_its_food(self):
        for tail, holds in ((GERM[-GENE_SIZE:], True), ([], False)):
            world = World(seed=3, founders=())
            eater, food = world.add(GERM[:GENE_SIZE] + self.MOUTH + tail), world.add(GERM[:GENE_SIZE])
            eater.x, eater.y = food.x, food.y = 500, 500
            world._sip(eater, {(gx, gy): [food] for gx in range(world.columns) for gy in range(world.rows)})
            self.assertEqual(eater.clinging, holds)

    def test_even_a_small_root_anchors_in_the_shallows_but_not_in_deep_water(self):
        world = World(seed=3, founders=())
        rooted = world.add(GERM + gene(kind=0.9, attach=0.1, length=0, width=0, mirror=0))
        for depth, held in ((0.3, True), (0.8, False)):
            world.terrain.depth = [depth] * len(world.terrain.depth)
            rooted.x, rooted.y = 500, 500
            for _ in range(20):
                world._drift(rooted)
            self.assertEqual((rooted.x, rooted.y) == (500, 500), held)

    def test_role_follows_diet_and_is_inherited_until_proven(self):
        c = Creature(GERM + self.MOUTH)
        self.assertEqual(c.role, 'plant')
        c.habit = 'hunter'
        self.assertEqual(c.role, 'hunter')
        c.gain(c.build_cost, 'plants')
        self.assertEqual(c.role, 'grazer')
        c.gain(c.build_cost * 2, 'light')
        self.assertEqual(c.role, 'mixed')
        self.assertTrue(c.lives_on_light)
        c.gain(c.build_cost * 20, 'light')
        self.assertEqual(c.role, 'plant')

    def test_origins_starts_from_specks_alone_and_nobody_wanders_in(self):
        world = World(seed=5)
        self.assertEqual({tuple(c.dna[:-world_module.FIRST_WIRES * GENE_SIZE]) for c in world.creatures}, {tuple(SOAKER + metabolism())})
        self.assertEqual(world.counts()['soaker'], 150)
        world.creatures.clear()
        for _ in range(401):
            world.step()
        self.assertEqual(world.creatures, [])

    def test_seed_spacing_and_distance_are_inherited_traits(self):
        self.assertEqual((Creature(PLANT).spacing, Creature(PLANT).seed_range), (30, 70))
        tight, wide = list(PLANT), list(PLANT)
        tight[FIELDS.index('position')], wide[FIELDS.index('position')] = 0.1, 0.9
        tight[FIELDS.index('mirror')], wide[FIELDS.index('mirror')] = 0.1, 0.9
        landed, paid = {}, {}
        for label, dna in (('tight', tight), ('wide', wide)):
            world = World(seed=1, founders=(), plain=True, origins=False)
            parent, gaps = world.add(dna), []
            grid = {(int(parent.x // 50), int(parent.y // 50)): [parent]}
            for _ in range(200):
                parent.energy = 1000
                child = world._breed(parent, grid)
                if child:
                    gaps.append(world._offset(parent, child)[0])
                    paid.setdefault(label, []).append((1000 - parent.energy) / child.build_cost)
            landed[label] = gaps
        self.assertLess(min(landed['tight']), 15)
        self.assertGreaterEqual(min(landed['wide']), 54)
        self.assertGreater(max(landed['wide']), 200)
        self.assertGreater(min(paid['wide']), max(paid['tight']))

    def test_a_useless_mouth_does_not_escape_the_spacing_rule(self):
        world = World(seed=1, founders=(), plain=True, origins=False)
        plant = world.add(GERM + self.MOUTH)
        grid = {(int(plant.x // 50), int(plant.y // 50)): [plant]}
        self.assertTrue(world._crowded(plant.x + 20, plant.y, 30, grid))
        self.assertFalse(world._crowded(plant.x + 20, plant.y, 10, grid))


class RemainsTest(unittest.TestCase):
    def dead(self, world, dna=GERM, lost=0.0):
        body = world.add(dna)
        body.x, body.y, body.lost, body.health = 300, 300, lost, 0
        return body

    def test_the_dead_leave_whatever_was_not_eaten(self):
        world = World(seed=1, founders=(), plain=True, origins=False)
        whole, picked = self.dead(world), self.dead(world, lost=0.75)
        world.step()
        left = [r.health / r.vitals['health'] for r in world.remains]
        self.assertEqual(world.creatures, [])
        self.assertAlmostEqual(left[0], 1)
        self.assertAlmostEqual(left[1], 0.25)
        self.assertAlmostEqual(world.remains[0].energy, whole.energy, delta=0.2)

    def test_remains_last_for_lifetimes_but_not_forever(self):
        world = World(seed=1, founders=(), plain=True)
        self.dead(world)
        for _ in range(1500):
            world.step()
        self.assertGreater(world.remains[0].left, 0.8)
        for _ in range(9000):
            world.step()
        self.assertEqual(world.remains, [])

    def test_piling_up_loses_nothing(self):
        world = World(seed=1, founders=(), plain=True)
        for lost in (0, 0.5, 0.25):
            self.dead(world, lost=lost)
        world.step()
        def total():
            return (sum(r.build_cost * r.left + r.energy for r in world.remains),
                    sum(r.vitals['mass'] * r.left for r in world.remains))
        before = total()
        world._pile_up()
        self.assertEqual(len(world.remains), 1)
        for was, now in zip(before, total()):
            self.assertAlmostEqual(was, now)

    def test_remains_smother_plants_until_eaten(self):
        world = World(seed=1, founders=(), plain=True)
        plant, heap = world.add(GERM), Remains(Creature(HUNTER))
        world._shine({(0, 0): [plant]})
        clear = plant.eaten['light']
        world._shine({(0, 0): [plant, heap]})
        self.assertLess(plant.eaten['light'] - clear, clear)

    def test_what_an_eater_cannot_digest_feeds_the_ground(self):
        world = World(seed=1, founders=(), plain=True)
        eater, heap = world.add(ANCESTOR), Remains(Creature(PLANT))
        world.terrain.fertility = [0.5] * len(world.terrain.fertility)
        world._eat(eater, heap)
        self.assertGreater(max(world.terrain.fertility), 0.5)

    def test_living_on_remains_makes_a_scavenger(self):
        world = World(seed=1, founders=(), plain=True)
        self.dead(world, ANCESTOR)
        world.step()
        eater = world.add(GERM[:9] + gene(kind=0.56, attach=0.1, mirror=0.2, repeat=0.1))
        eater.x, eater.y, eater.next_breeding = 300, 300, 10**6
        for _ in range(150):
            world.step()
        self.assertGreater(eater.eaten['remains'], 0)
        self.assertEqual(eater.role, 'scavenger')

    def test_animals_notice_remains_as_food_not_family(self):
        world = World(seed=1, founders=(), plain=True, origins=False)
        corpse = Remains(Creature(ANCESTOR))
        animal = Creature(ANCESTOR, 300, 300)
        corpse.x, corpse.y = 320, 300
        self.assertFalse(animal.looks_like(corpse))
        senses, *_ = world._sense(animal, {(6, 6): [corpse]}, 0)
        self.assertGreater(senses[SENSES.index('still near')], 0)


class HuntTest(unittest.TestCase):
    """What gets a line from grazing to hunting, and lets one kill feed a hunter for a while."""
    SPIKE = gene(kind=0.45, attach=0.1, length=0.5, repeat=0.1)

    @staticmethod
    def eater(length, width, *extras):
        """A swimmer of an ordinary size, with jaws of this shape."""
        return Creature(FISH[:4 * GENE_SIZE] + gene(kind=0.56, attach=0.4, position=0.95, length=length, width=width, mirror=0.2, repeat=0.2)
                        + [v for e in extras for v in e])

    def setUp(self):
        self.grazer, self.between, self.hunter = self.eater(0, 0.7), self.eater(0.4, 0.4), self.eater(0.7, 0)
        self.world = World(seed=1, founders=(), plain=True)

    def test_broad_jaws_hardly_hurt_live_flesh_even_with_spikes(self):
        prey = self.eater(0.4, 0.4)
        self.assertLess(self.grazer.cuts(prey), self.between.cuts(prey))
        self.assertLess(self.between.cuts(prey), self.hunter.cuts(prey))
        spiky = [self.eater(*jaws, self.SPIKE) for jaws in ((0, 0.7), (0.7, 0))]
        self.assertLess(spiky[0].bite_damage(prey) * 5, spiky[1].bite_damage(prey))
        for soft in (Creature(PLANT), Remains(prey)):
            self.assertEqual(self.grazer.cuts(soft), 1)
        self.assertGreater(self.grazer.cuts(Creature(SOAKER)), 0.8)     # anything can eat a speck

    def test_a_line_turning_to_flesh_soon_stops_taking_grazers_for_family(self):
        turning = self.eater(0.2, 0.45)
        self.assertLess(turning.vitals['flesh_jaws'] - self.grazer.vitals['flesh_jaws'], 0.35)
        self.assertFalse(turning.looks_like(self.grazer))
        self.assertTrue(self.grazer.looks_like(self.eater(0, 0.68)))

    def test_narrow_jaws_hold_prey_back_for_a_moment(self):
        for biter, least, most in ((self.hunter, 0.2, 0.5), (self.grazer, 0.95, 1)):
            prey = self.eater(0, 0.7)
            self.assertEqual(prey.freedom, 1)
            biter.bite(prey)
            self.assertTrue(least <= prey.freedom <= most, prey.freedom)
            prey.age += creatures_module.SEIZED_FOR + 1
            self.assertEqual(prey.freedom, 1)

    def test_a_seized_animal_swims_slower(self):
        free, caught = self.eater(0, 0.7), self.eater(0, 0.7)
        self.hunter.bite(caught)
        for c in (free, caught):
            c.x = c.y = 500
            self.world._swim(c, 0, 5, 0)
        self.assertLess(caught.x, free.x)

    def test_wounds_go_on_bleeding_until_they_clot(self):
        prey = self.eater(0, 0.7)
        self.hunter.bite(prey, 2)
        after = prey.health
        self.assertGreater(prey.bleeding, 0)
        for _ in range(2000):
            prey.suffer()
        self.assertEqual(prey.bleeding, 0)
        self.assertLess(prey.health, after)
        plant = Creature(PLANT)
        self.hunter.bite(plant)
        self.assertEqual(plant.bleeding, 0)

    def test_a_poison_gland_behind_narrow_jaws_is_venom(self):
        poison = gene(kind=0.98, attach=0.1, hue=0.5)
        prey, immune = self.eater(0, 0.7), self.eater(0, 0.7, poison)
        venomous = self.eater(0.7, 0, poison)
        self.assertGreater(venomous.vitals['poison'], 0)
        venomous.bite(prey)
        venomous.bite(immune)
        self.assertGreater(prey.venom, 0)
        self.assertEqual(immune.venom, 0)
        harmless = self.eater(0, 0.7)
        self.hunter.bite(harmless)
        self.assertEqual(harmless.venom, 0)

    def test_a_full_hunter_lets_live_prey_be_but_not_the_dead(self):
        prey, dead, plant = self.eater(0, 0.7), Remains(self.eater(0, 0.7)), Creature(PLANT)
        self.assertFalse(self.hunter.spares(prey))
        self.hunter.energy = self.hunter.build_cost * self.hunter.vitals['energy_store']
        self.assertEqual([self.hunter.spares(o) for o in (prey, dead, plant)], [True, False, False])

    def test_what_bleeds_to_death_counts_as_hunted_by_its_killer_and_its_family(self):
        prey, child, stranger = self.eater(0, 0.7), self.eater(0.7, 0), self.eater(0.7, 0)
        child.parentage = [self.hunter.id]
        self.hunter.bite(prey)
        prey.age += 100         # long after it has forgotten who bit it
        self.assertIsNone(prey.attacker)
        prey.health = -0.01
        carcass = Remains(prey)
        for eater, source in ((self.hunter, 'animals'), (child, 'animals'), (stranger, 'remains')):
            self.world._eat(eater, carcass)
            self.assertGreater(eater.eaten[source], 0)
        starved = self.eater(0, 0.7)
        self.hunter.bite(starved)
        starved.energy = 0
        self.assertFalse(Remains(starved).hunted_by(self.hunter))

    def test_animals_slow_down_with_age(self):
        c = self.grazer
        c.age = c.lifespan * 0.5
        self.assertEqual(c.vigor, 1)
        c.age = c.lifespan * 0.8
        middle = c.vigor
        c.age = c.lifespan
        self.assertTrue(c.vigor < middle < 1)
        self.assertAlmostEqual(c.vigor, 1 - creatures_module.FRAIL)

    def test_wounds_and_kills_are_saved(self):
        w = self.world
        prey, killed = w.add(FISH), w.add(FISH)
        for c in (prey, killed):
            self.hunter.bite(c)
        killed.health = -0.01
        w.remains.append(Remains(killed))
        w.creatures.remove(killed)
        data = json.loads(json.dumps(saves.freeze(w)))
        again = saves.thaw(data)
        for name in ('bleeding', 'venom', 'seized', 'wounded_by'):
            self.assertEqual(getattr(again.creatures[0], name), getattr(prey, name))
        self.assertTrue(again.remains[0].hunted_by(self.hunter))
        for body in data['creatures']:      # saves from before there were wounds
            for name in ('bleeding', 'venom', 'seized', 'wounded_by'):
                del body[name]
        del data['remains'][0]['hunters']
        older = saves.thaw(data)
        self.assertEqual(older.creatures[0].bleeding, 0)
        self.assertFalse(older.remains[0].hunted_by(self.hunter))
        older.step()


class TradeOffTest(unittest.TestCase):
    MOUTH = gene(kind=0.56, attach=0.1, mirror=0.2, repeat=0.1)
    LEAF = gene(kind=0.96, attach=0, mirror=0.9, repeat=0.7)

    def test_leaves_slow_a_body_and_spoil_its_digestion(self):
        bare, leafy = Creature(FISH), Creature(FISH + self.LEAF)
        self.assertLess(leafy.vitals['swim'], bare.vitals['swim'] * 0.7)
        self.assertLess(leafy.digestion(Creature(PLANT)), bare.digestion(Creature(PLANT)) * 0.7)

    def test_an_idle_mouth_and_a_bigger_body_cost_more_to_run(self):
        plain, mouthed = Creature(GERM), Creature(GERM + self.MOUTH)
        self.assertGreater(mouthed.upkeep, plain.upkeep * 1.15)
        self.assertGreater(Creature(gene(length=0.9, width=0.9)).upkeep, Creature(gene(length=0.1, width=0.1)).upkeep)

    def test_only_specks_breathe_through_their_skin(self):
        speck, big = Creature(gene(length=0, width=0, repeat=0)), Creature(gene(length=0.9, width=0.9))
        self.assertEqual(speck.breath(1), 1)
        self.assertLess(big.breath(1), 0.1)

    def test_established_plants_shade_seedlings(self):
        world = World(seed=1, founders=(), plain=True, origins=False)
        old, young = world.add(PLANT), world.add(PLANT)
        old.age = 1000
        world._shine({(0, 0): [old, young]})
        self.assertGreater(old.eaten['light'], young.eaten['light'] * 3)
        young.age = 1000
        before = old.eaten['light'], young.eaten['light']
        world._shine({(0, 0): [old, young]})
        self.assertAlmostEqual(old.eaten['light'] - before[0], young.eaten['light'] - before[1], delta=0.1)


class TissueTest(unittest.TestCase):
    WOOD, SCALES, GLAND, ROOT = (gene(kind=kind, attach=0.1, repeat=0.1, mirror=mirror) for kind, mirror in
                                 ((0.875, 0), (0.83, 0.8), (0.99, 0), (0.9, 0)))

    @staticmethod
    def lived(dna, kind):
        return Creature([kind] + dna[1:])

    def test_a_longer_life_costs_more_and_starts_later(self):
        short, usual, long = (self.lived(GERM, kind) for kind in (0.1, 0.5, 0.9))
        self.assertEqual(round(usual.longevity), 1500)
        self.assertGreater(long.longevity, 5 * usual.longevity)
        self.assertLess(short.longevity, usual.longevity / 5)
        self.assertGreater(long.upkeep, usual.upkeep * 1.8)
        self.assertLess(short.upkeep, usual.upkeep * 0.6)
        world = World(seed=1, founders=(), plain=True)
        for c in (usual, long):
            world._welcome(c)
        self.assertGreater(long.next_breeding, usual.next_breeding)

    def test_big_animals_are_hard_for_small_ones_to_bite(self):
        def animal(size, *extras):
            """A leafless trunk with a mouth."""
            return Creature(gene(length=size, width=size, repeat=0.1)
                            + gene(kind=0.56, attach=0.1, repeat=0.1) + [v for e in extras for v in e])
        small, big = animal(0.05), animal(0.9)
        self.assertGreater(big.vitals['mass'], 4 * small.vitals['mass'])
        self.assertEqual(big.hold(small), 1)
        self.assertEqual(small.hold(animal(0.05)), 1)
        self.assertLess(small.hold(big), 0.1)
        self.assertAlmostEqual(small.bite_damage(big), small.vitals['bite'] * BITE_STRENGTH * small.hold(big) * small.cuts(big))
        spike = gene(kind=0.45, attach=0.1, length=0.9, repeat=0.1)
        self.assertGreater(animal(0.05, spike).hold(big), 2 * small.hold(big))
        # Size is no help to plants, or to the dead, and only some to a leafy animal.
        self.assertEqual(small.hold(Creature(gene(length=0.9, width=0.9) + PLANT[GENE_SIZE:])), 1)
        self.assertEqual(small.hold(Remains(big)), 1)
        leafy = animal(0.9, gene(kind=0.94, attach=0.1, length=0.3, width=0.3, repeat=0.1))
        self.assertGreater(leafy.vitals['leafiness'], 0)
        self.assertGreaterEqual(small.hold(leafy), leafy.vitals['leafiness'])

    def test_a_rooted_plant_eaten_to_the_ground_grows_back(self):
        def graze(held):
            plant, eater = Creature(PLANT), Creature(ANCESTOR)
            plant.held = held
            for _ in range(500):
                eater.bite(plant)
            return plant, eater
        plant, eater = graze(True)
        self.assertTrue(plant.alive)
        self.assertAlmostEqual(plant.above, 0)
        self.assertEqual(eater.digestion(plant), 0)     # nothing left worth staying for
        self.assertFalse(graze(False)[0].alive)         # adrift, its roots are eaten too
        world = World(seed=1, founders=(), plain=True)
        stump = world.add(PLANT)
        stump.age, stump.lifespan, stump.next_breeding = 1000, 10**6, 10**6
        stump.held, stump.health = True, plant.health
        stump.energy = stump.build_cost * 0.5
        for _ in range(600):
            world.step()
        self.assertTrue(stump.alive)
        self.assertGreater(stump.above, 0.9)

    def test_grazers_take_the_leaves_first_and_leave_the_stem(self):
        plant, eater = Creature(PLANT), Creature(ANCESTOR)
        plant.held = True
        full = eater.digestion(plant)
        self.assertEqual((plant.foliage, plant.stripped), (1, False))
        plant.lost = plant.vitals['leafage'] / 2
        self.assertAlmostEqual(plant.edible_leaves, 0.5)
        self.assertEqual(eater.digestion(plant), full)      # what is left of them is as good
        plant.lost = plant.vitals['leafage']
        self.assertEqual((plant.edible_leaves, plant.stripped), (0, True))
        self.assertLess(eater.digestion(plant), full * 0.4)
        # Wood takes nothing from the leaves, but makes the stem worse still.
        tree = Creature(PLANT + gene(kind=0.875, attach=0.1, length=0.6, width=0.6, mirror=0, repeat=0.1))
        self.assertGreater(tree.vitals['woody'], 0.1)
        self.assertAlmostEqual(eater.digestion(tree), full)
        bare = eater.digestion(plant)
        tree.lost = tree.vitals['leafage']
        self.assertLess(eater.digestion(tree), bare)
        speck = Creature(gene(length=0.05, width=0.05, repeat=0.1) + gene(kind=0.94, attach=0.1, length=0.05, width=0.05, repeat=0.1))
        whole = eater.digestion(speck)
        speck.lost = speck.vitals['leafage']
        self.assertFalse(speck.stripped)
        self.assertGreater(eater.digestion(speck), 0.7 * whole)

    def test_a_stripped_plant_earns_little_but_needs_less(self):
        def day(lost):
            world = World(seed=1, founders=(), plain=True)
            plant = world.add(PLANT)
            plant.age, plant.next_breeding, plant.lifespan = 1000, 10**6, 10**6
            plant.lost = lost * plant.vitals['leafage']
            with mock.patch.object(world_module, 'HEAL_RATE', 0):
                before = plant.energy = plant.build_cost * 2
                for _ in range(4):
                    world.step()
            return plant.eaten['light'], before + plant.eaten['light'] - plant.energy
        (earned, spent), (none, less) = day(0), day(1)
        self.assertGreater(earned, 0)
        self.assertAlmostEqual(none, earned * creatures_module.BUDS, delta=0.01 * earned)
        self.assertLess(less, 0.7 * spent)

    def test_living_several_ticks_at_once_comes_to_the_same_for_the_rooted(self):
        def life(every, wounded, wet):
            with mock.patch.object(world_module, 'ROOTED_EVERY', every):
                world = World(seed=1, founders=(), plain=True)
                world.terrain.moisture = [wet] * len(world.terrain.moisture)
                plant = world.add(PLANT)
                plant.lifespan = plant.next_breeding = 10**6
                plant.energy = plant.build_cost * 0.5
                if wounded:
                    plant.health /= 2
                for _ in range(200):
                    world.step()
                self.assertTrue(plant.held)
                self.assertEqual(plant.age, 200)
                return plant.energy, plant.health, plant.water, plant.eaten['light']
        for wounded, wet in ((False, 0.8), (True, 0.8), (False, 0.02)):
            for lumps, single in zip(life(4, wounded, wet), life(1, wounded, wet)):
                self.assertAlmostEqual(lumps, single, delta=0.03 * single)

    def test_bigger_roots_keep_more_safe_and_make_long_life_cheaper(self):
        small, big = GERM + self.ROOT, GERM + self.ROOT * 3
        self.assertGreater(Creature(big).vitals['buried'], Creature(small).vitals['buried'])
        def rise(dna):
            return self.lived(dna, 0.9).upkeep / Creature(dna).upkeep
        self.assertLess(rise(big), rise(small))
        self.assertLess(rise(small), rise(GERM))

    def test_wood_makes_a_long_life_cheaper(self):
        def rise(dna):
            return self.lived(dna, 0.9).upkeep / Creature(dna).upkeep
        self.assertLess(rise(GERM + self.WOOD), rise(GERM))

    def test_trees_shade_their_neighbors_but_only_when_rooted(self):
        world = World(seed=3, founders=())
        world.terrain.depth = [0.0] * len(world.terrain.depth)
        def lead(extra):
            tree, herb = Creature(GERM + self.WOOD + extra), Creature(GERM + self.ROOT)
            tree.age = herb.age = 1000
            world._shine({(0, 0): [tree, herb]})
            return tree.eaten['light'] / herb.eaten['light']
        self.assertGreater(lead(self.ROOT), 1.5)
        self.assertAlmostEqual(lead([]), 1, delta=0.05)
        self.assertGreater(Creature(GERM + self.WOOD).build_cost, Creature(GERM).build_cost * 1.5)

    def test_wood_is_hard_to_digest_even_when_dead(self):
        eater, soft, tree = Creature(ANCESTOR), Creature(PLANT), Creature(PLANT + self.WOOD)
        heap = Remains(tree)
        dead = eater.digestion(heap)
        self.assertLess(dead, eater.digestion(soft) * 0.8)
        self.assertAlmostEqual(dead, eater.digestion(soft) * (1 - tree.vitals['woody']))
        heap.add(Remains(soft))
        self.assertGreater(eater.digestion(heap), dead)
        self.assertLess(eater.digestion(heap), eater.digestion(soft))

    def test_scales_hold_water_in_and_oxygen_out(self):
        world = World(seed=3, founders=())
        world.terrain.depth = [0.0] * len(world.terrain.depth)
        world.terrain.moisture = [0.0] * len(world.terrain.depth)
        bare, scaly = Creature(ANCESTOR), Creature(ANCESTOR + self.SCALES)
        for _ in range(100):
            world._dry(bare)
            world._dry(scaly)
        self.assertLess(bare.water, scaly.water)
        self.assertGreater(scaly.protection, bare.protection)
        self.assertLess(Creature(GERM + self.SCALES * 3).breath(0.1), 1)
        for _ in range(1000):
            world._dry(bare)
        self.assertLess(bare.health, bare.vitals['health'])
        world.terrain.depth = [1.0] * len(world.terrain.depth)
        world._dry(bare)
        self.assertEqual(bare.water, bare.vitals['tank'])

    def test_poison_hurts_whoever_bites_unless_they_have_it_too(self):
        def harm(eater, meal):
            before = eater.health
            eater.bite(meal)
            return before - eater.health
        toxic = PLANT + self.GLAND
        self.assertEqual(harm(Creature(ANCESTOR), Creature(PLANT)), 0)
        self.assertGreater(harm(Creature(ANCESTOR), Creature(toxic)), 0)
        self.assertEqual(harm(Creature(ANCESTOR + self.GLAND), Creature(toxic)), 0)
        self.assertGreater(Creature(toxic).upkeep, Creature(PLANT).upkeep)
        self.assertEqual(harm(Creature(ANCESTOR), Remains(Creature(toxic))), 0)


class FertilityTest(unittest.TestCase):
    def test_rotting_feeds_the_ground_and_growing_uses_it(self):
        world = World(seed=4, founders=((GERM, 150, False),))
        place = next(c for c in world.creatures if world.terrain.depth[world.terrain.tile(c.x, c.y)])
        tile = world.terrain.tile(place.x, place.y)
        world.terrain.fertility[tile] = 0.5
        world._shine({(0, 0): [place]})
        used = world.terrain.fertility[tile]
        self.assertLess(used, 0.5)
        body = Remains(place)
        world.terrain.enrich(tile, body.rot(1))
        self.assertGreater(world.terrain.fertility[tile], used)
        self.assertEqual(body.rot(1), 0)    # nothing left to give

    def test_water_spreads_fertility_and_land_keeps_it(self):
        terrain = World(seed=4, founders=()).terrain
        lake = next(i for i, near in terrain.waters if len(near) == 4)
        land = next(i for i, d in enumerate(terrain.depth) if not d)
        terrain.natural = [0.0] * len(terrain.depth)
        terrain.fertility = [0.0] * len(terrain.depth)
        terrain.fertility[lake] = terrain.fertility[land] = 1.0
        terrain._renew()
        beside = dict(terrain.waters)[lake]
        self.assertTrue(all(terrain.fertility[n] > 0 for n in beside))
        self.assertAlmostEqual(sum(terrain.fertility[n] for n in beside) + terrain.fertility[lake], 0.99)
        self.assertAlmostEqual(terrain.fertility[land], 0.99)

    def test_roots_reach_the_silt_in_shallow_water_only(self):
        world = World(seed=4, founders=())
        world.terrain.fertility[0] = 0.2
        floating, rooted = Creature(GERM), Creature(GERM + gene(kind=0.9, attach=0.1))
        rich = [world._richness(rooted, 0, depth) for depth in (0.1, 0.4, 0.8)]
        self.assertGreater(rich[0], rich[1])
        self.assertGreater(rich[1], 0.2)
        self.assertEqual(rich[2], 0.2)
        self.assertEqual(world._richness(floating, 0, 0.1), 0.2)
        self.assertEqual(world._richness(rooted, 0, 0), 0.2)    # on land the soil is all there is

    def test_new_worlds_start_from_origins(self):
        self.assertTrue(World(seed=1).origins)
        self.assertTrue(Simulation().world.origins)


class MuseumTest(unittest.TestCase):
    def dig(self, world, creature):
        creature.age = 500
        with mock.patch.object(museum, 'DRY_CHANCE', 1), mock.patch.object(museum, 'WET_CHANCE', 1):
            world.museum.consider(creature, 900, 0, 0, 0)

    def child(self, world, parent, born):
        c = Creature(list(parent.dna))
        c.line = museum.Line(c.id, parent.line, born, None)
        return c

    def test_tree_joins_fossils_at_an_unfound_common_ancestor(self):
        world = World(seed=1, founders=((ANCESTOR, 1, False),), plain=True, origins=False)
        founder = world.creatures[0]
        middle = self.child(world, founder, 100)
        left, right = self.child(world, middle, 200), self.child(world, middle, 300)
        grandchild = self.child(world, left, 400)
        self.dig(world, left)
        self.dig(world, right)
        nodes = {n['id']: n for n in world.museum.tree([grandchild], 900)['nodes']}
        self.assertEqual(nodes[left.id]['parent'], middle.id)
        self.assertEqual(nodes[right.id]['parent'], middle.id)
        self.assertEqual(nodes[middle.id]['kind'], 'inferred')
        self.assertEqual(nodes[middle.id]['parent'], 'land grazers')    # the founder itself wasn't found
        self.assertEqual((nodes[left.id]['living'], nodes[right.id]['living']), (1, 0))

    def test_a_run_leaves_a_consistent_tree_that_survives_saving(self):
        world = World(seed=2, origins=False)
        with mock.patch.object(museum, 'DRY_CHANCE', 0.2), mock.patch.object(museum, 'WET_CHANCE', 0.2):
            for _ in range(250):
                world.step()
        tree = world.museum.tree(world.creatures, world.tick)
        nodes = {n['id']: n for n in tree['nodes']}
        self.assertGreater(tree['fossils'], 3)
        for node in tree['nodes'][1:]:
            self.assertLessEqual(nodes[node['parent']]['born'], node['born'])
        with tempfile.TemporaryDirectory() as folder, mock.patch.object(museum, 'FOLDER', Path(folder)):
            museum.save('2026-01-02-030405', tree)
            self.assertEqual(museum.load('2026-01-02-030405'), json.loads(json.dumps(tree)))
            self.assertEqual(museum.saved_runs(), ['2026-01-02-030405'])
            for bad in ('../viewer', '2026-01-02-030406', ''):
                with self.assertRaises(ValueError):
                    museum.load(bad)

    def test_every_name_can_be_explained(self):
        words = museum.WORDS
        for prefix in words['prefix']:
            for suffix in words['suffix']:
                said = museum.meanings(f'{prefix}{suffix} simplex')
                self.assertEqual((said['prefix'][0], said['suffix'][0]), (prefix, suffix))
        rng, kinds = random.Random(2), list(museum.ORGANS)
        for _ in range(500):
            some = set(rng.sample(kinds, rng.randint(0, len(kinds))))
            word = museum.compose('Micro', some)
            suffix = museum.meanings(word)['suffix'][0]
            told = ', '.join(meaning for kind, (_, meaning) in museum.ORGANS.items()
                             if kind in some and kind not in museum.IMPLIED.get(suffix, ()))
            self.assertEqual(museum.meanings(word)['organs'], (word.split()[1], told or 'no other parts'))

    def test_losing_an_organ_makes_another_species(self):
        whole = Creature(list(SOAKER))
        painted = Creature([0.9 if i in (FIELDS.index('hue'), FIELDS.index('angle')) else v for i, v in enumerate(SOAKER)])
        self.assertEqual(museum.name(painted), museum.name(whole))      # but looks don't
        self.assertEqual((looks(whole.parts), looks(painted.parts)), ('blue-green', 'pink, with a dark tail end'))
        self.assertEqual(painted.vitals, whole.vitals)
        self.assertAlmostEqual(painted.upkeep / whole.upkeep, 1.04)     # but markings aren't free
        self.assertEqual(museum.name(whole).split()[1], 'flagellobranchioethmatus')
        self.assertEqual(museum.name(Creature(SOAKER[:GENE_SIZE])).split()[1], 'simplex')
        self.assertEqual(museum.compose('Proto', {'trunk', 'leaf', 'root'}), 'Protophyton simplex')     # the ending says so

    def test_old_museums_get_full_names(self):
        for name in ('Microbacter flavus', 'Microbacter branchiatus flavus', 'Microbacter branchiatus'):
            fossil = {'name': name, 'parts': {'trunk': 1, 'gill': 1}}
            tree = {'nodes': [{'kind': 'life'}, {'kind': 'fossil', 'label': name, 'fossil': fossil}], 'species': {}}
            with tempfile.TemporaryDirectory() as folder, mock.patch.object(museum, 'FOLDER', Path(folder)):
                museum.save('2026-01-02-030405', tree)
                node = museum.load('2026-01-02-030405')['nodes'][1]
            self.assertEqual((node['label'], node['fossil']['name']), ('Microbacter branchiatus',) * 2)

    def test_every_kind_of_part_is_drawn_and_has_a_word(self):
        self.assertEqual(sorted(DRAW_ORDER), sorted(KINDS))
        self.assertEqual({'trunk', *museum.ORGANS}, set(KINDS))

    def test_every_marking_can_be_drawn_and_drifts_from_plain(self):
        seen = set()
        for i in range(50):
            parts = grow(gene(angle=i / 50, length=0.2, width=0.2, repeat=0))
            seen.add(marking_of(parts[0].marking))
            self.assertEqual(svg(parts).count('<line') + svg(parts).count('<circle') > 2, marking_of(i / 50) is not None)
        self.assertEqual(seen, {None, 'spots', 'speckles', 'a stripe', 'bands', 'a dark tail end'})
        rng, marked = random.Random(3), 0
        for _ in range(40):
            dna = SOAKER
            for _ in range(150):
                dna = inherit(dna, rng, 0.3)
            marked += marking_of(grow(dna)[0].marking) is not None
        self.assertGreater(marked, 8)

    def test_a_species_begins_with_the_child_whose_name_changed(self):
        world = World(seed=3)
        for _ in range(1200):
            world.step()
        seen = 0
        for c in world.creatures:
            kind = c.line.species
            if not kind.parent:
                continue
            seen += 1
            self.assertNotEqual(kind.name, kind.parent.name)
            line = c.line
            while line.parent and line.parent.species is kind:
                line = line.parent
            self.assertEqual(line.born, kind.born)
            self.assertIs(line.parent.species, kind.parent)
        self.assertGreater(seen, 0)

    def forest(self):
        """A tree of fossils: A begets A, then B, then A again, with an unfound ancestor on the way."""
        def fossil(i, parent, label, born):
            return {'id': i, 'parent': parent, 'born': born, 'living': 1, 'kind': 'fossil', 'label': label,
                    'fossil': {'died': born + 50, 'role': 'grazer' if i % 2 else 'hunter', 'parts': {'mouth': 1}, 'stats': {}, 'neurons': 1, 'genes': i, 'dna': encode(gene(hue=i / 10))}}
        return {'tick': 900, 'species': {'Oxysaprus stomospinatus': 7}, 'nodes': [
            {'id': 'life', 'parent': None, 'kind': 'life', 'label': '', 'born': 0},
            {'id': 'cells', 'parent': 'life', 'kind': 'origin', 'label': '', 'born': 0},
            fossil(1, 'cells', 'Microbacter ethmatus', 10), fossil(2, 1, 'Microbacter ethmatus', 100),
            {'id': 3, 'parent': 2, 'born': 150, 'living': 2, 'kind': 'inferred', 'label': ''},
            fossil(4, 3, 'Oxysaprus stomospinatus', 200), fossil(5, 3, 'Oxysaprus stomospinatus', 300), fossil(6, 5, 'Microbacter ethmatus', 400)]}

    def test_fossils_of_a_species_join_into_one_bar(self):
        a, b = (n for n in museum.by_species(self.forest())['nodes'] if n['kind'] == 'species')
        self.assertEqual((a['parent'], a['born'], a['last'], a['finds'], a['arose'], a['living']), ('cells', 10, 450, 3, 2, 0))
        self.assertEqual((b['parent'], b['born'], b['last'], b['finds'], b['arose'], b['living']), ('Microbacter ethmatus', 200, 350, 2, 1, 7))
        self.assertEqual((b['branch'], b['before']['genes']), (100, 2))
        self.assertEqual(a['hues'], [36, 72, 216])
        self.assertEqual(a['varieties'], [('ruber', 'red to orange'), ('flavus', 'yellow'), ('caeruleus', 'blue')])
        self.assertEqual(a['roles'], [('hunter', 2), ('grazer', 1)])

    def test_unfound_ancestors_still_join_species(self):
        def node(i, parent, label, born):
            return {**self.forest()['nodes'][2], 'id': i, 'parent': parent, 'label': label, 'born': born}
        def unfound(i, parent, born):
            return {'id': i, 'parent': parent, 'born': born, 'living': 0, 'kind': 'inferred', 'label': ''}
        # Every A but one is found late, on side branches, and no fossil is above another.
        tree = {'tick': 900, 'nodes': [*self.forest()['nodes'][:2], node(1, 'cells', 'Microbacter ethmatus', 5), node(2, 'cells', 'Microbacter ethmatus', 8), unfound(3, 'cells', 20),
                                       node(4, 3, 'Microbacter ethmatus', 300), unfound(5, 3, 100), node(6, 5, 'Oxysaprus stomospinatus', 150), node(7, 5, 'Oxysaprus stomospinatus', 160)]}
        found = {n['id']: n for n in museum.by_species(tree)['nodes']}
        self.assertEqual((found['Microbacter ethmatus']['parent'], found['Oxysaprus stomospinatus']['parent'], found['Oxysaprus stomospinatus']['branch']), ('cells', 'Microbacter ethmatus', 20))

    def test_the_true_lineage_is_kept_and_skips_species_never_found(self):
        def line(species, born):
            made = museum.Line(born, None, born, 'cells')
            made.species = species
            return made
        a = museum.Species('Microbacter ethmatus', 0, 0, None, None)
        b = museum.Species('Oxysaprus stomospinatus', 50, 1, a, None)
        c = museum.Species('Myriaraptor pedostomatus', 90, 2, b, None)
        again = museum.Species('Microbacter ethmatus', 120, 3, c, None)
        fossils = {line(c, 95): {'name': 'Myriaraptor pedostomatus'}, line(again, 130): {'name': 'Microbacter ethmatus'}}
        self.assertEqual(museum.lineage(fossils), {
            'Microbacter ethmatus': {'from': None, 'since': 0, 'times': 2}, 'Myriaraptor pedostomatus': {'from': 'Microbacter ethmatus', 'since': 90, 'times': 1}})

    def test_names_go_by_the_body_and_not_by_what_it_eats(self):
        jaws = gene(kind=0.56, attach=0.1, mirror=0, repeat=0.1)
        c = Creature(SOAKER + jaws)
        names = set()
        for food in ('plants', 'animals', 'remains'):
            c.eaten = {**dict.fromkeys(c.eaten, 0.0), food: 1000.0}
            names.add((museum.name(c), c.role))
        self.assertEqual((len(names), len({name for name, _ in names})), (3, 1))

    def test_names_that_told_of_diet_are_brought_up_to_date(self):
        for old, new in (('Microsaprus stomatus', 'Microtherium stomatus'), ('Microraptor pinnostomatus', 'Microichthys pinnostomatus'),
                         ('Amphisaprus pinnopedostomatus', 'Amphitherium pinnopedostomatus'), ('Protomonas radicatus', 'Protophyton simplex'),
                         ('Protomonas stomatus', 'Protomonas stomatus'), ('Protophycus aphyllatus', 'Protobacter simplex'), ('Protophyton ethmoaphyllatus', 'Protobacter ethmoradicatus'),
                         ('Protobacter ethmofoliatus', 'Protophycus ethmatus')):
            self.assertEqual((museum.modern(old), museum.modern(new)), (new, new))
        rng = random.Random(4)
        for _ in range(300):
            c = Creature(random_dna(rng, 9))
            self.assertEqual(museum.modern(museum.name(c)), museum.name(c))

    def test_old_museums_join_what_differed_only_in_diet(self):
        tree = json.loads(json.dumps(self.forest()).replace('Microbacter ethmatus', 'Microsaprus stomatus').replace('Oxysaprus stomospinatus', 'Microraptor stomatus'))
        kinds = [n for n in museum.by_species(museum._rename({**tree, 'lineage': {}}))['nodes'] if n['kind'] == 'species']
        self.assertEqual([(n['label'], n['finds'], n['arose'], n['living']) for n in kinds], [('Microtherium stomatus', 5, 1, 7)])

    def test_a_species_splits_when_some_can_no_longer_breed_with_its_first(self):
        world = World(seed=3, founders=())
        def wired(*ends, hue=0.3):
            return Creature(gene(repeat=0.1, hue=hue) + SOAKER[GENE_SIZE:] + [v for end in ends for v in wire(*end, 1)])
        first = world.add(wired().dna)
        body = museum.name(first)
        def birth(child, parent):
            child.line = museum.Line(child.id, parent.line, 9, None)
            child.line.species = world.museum.classify(child, 9, parent.line, parent.dna)
            return child
        def mates(a, b):
            return mating.chance(mating.likeness(a.dna, b.dna)) >= museum.APART
        many = [('hunger', 'go'), ('pain', 'go'), ('noise', 'turn'), ('daylight', 'go'), ('choking', 'turn'), ('in water', 'go'),
                ('taste', 'turn'), ('bitter', 'turn'), ('hunger', 'tumble'), ('noise', 'go'), ('pain', 'turn'), ('daylight', 'turn')]
        near, far, other = wired(many[0], hue=0.9), wired(*many, hue=0.55), wired(*((s, 'mood') for s, _ in many), *many[:1], hue=0.55)
        self.assertEqual((mates(first, near), mates(first, far), mates(first, other), mates(far, other)), (True, False, False, False))
        self.assertIs(birth(near, first).line.species, first.line.species)      # color alone makes no species
        self.assertEqual(museum.called(birth(far, first)), body + ' caeruleus')
        self.assertEqual(museum.called(birth(other, first)), body + ' caeruleus-2')
        again = birth(wired(*many[1:]), first)
        self.assertEqual(museum.called(again), body + ' caeruleus')     # it could breed with those, so it is one
        self.assertIs(birth(wired(*many), far).line.species, far.line.species)
        self.assertEqual(museum.meanings(museum.called(far)), museum.meanings(body))
        self.assertEqual(museum.lineage({c.line: {'name': museum.called(c)} for c in (first, far, again)})[body + ' caeruleus'],
                         {'from': body, 'since': 9, 'times': 1})     # born twice across the line, but split off once
        self.assertIn('too different', viewer.comparison(first, far, body, museum.called(far), '', ''))
        # Opened again it knows the same species, and what is gone and left no trace is forgotten.
        world._welcome(far)
        opened = saves.thaw(json.loads(json.dumps(saves.freeze(world))))
        self.assertEqual([museum.called(c) for c in opened.creatures], [body, body + ' caeruleus'])
        self.assertEqual(opened.museum.types, world.museum.types)
        opened.museum.forget(opened.creatures)
        self.assertEqual(list(opened.museum.types[body]), [body, body + ' caeruleus'])

    def test_new_museums_keep_names_that_end_in_a_color(self):
        tree = {'names': museum.NAMES, 'nodes': [{'kind': 'fossil', 'label': 'Microbacter ethmatus viridis', 'fossil': {}}]}
        self.assertEqual(museum._rename(json.loads(json.dumps(tree))), tree)

    def test_opening_a_save_joins_species_that_differed_only_in_diet(self):
        world = World(seed=3, founders=())
        a = world.add(SOAKER + gene(kind=0.56, attach=0.1, mirror=0, repeat=0.1))
        old = a.line.species
        old.name = old.name.replace('therium', 'saprus')
        a.line.species = museum.Species(old.name.replace('saprus', 'raptor'), 5, 1, old, a.dna)
        kind = saves.thaw({k: v for k, v in json.loads(json.dumps(saves.freeze(world))).items() if k not in ('names', 'types')}).creatures[0].line.species
        self.assertEqual((kind.name, kind.born, kind.parent), (museum.name(a), old.born, None))

    def test_tags_mark_the_first_of_each_new_thing(self):
        tree = self.forest()
        for i, node in enumerate(n for n in tree['nodes'] if n['kind'] == 'fossil'):
            node['fossil'].update(name='', role='soaker' if i < 2 else 'hunter', found='rock' if i > 3 else 'deep water',
                                  born=node['born'], children=i, parts={'gill': 1, **({'eye': 1} if i > 1 else {})},
                                  stats={'mass': 9 - i})
        tagged = museum.add_tags(tree)
        tags = {n['id']: [text for _, text in n['tags']] for n in tagged['nodes'] if 'tags' in n}
        self.assertEqual(tags, {1: ['Oldest fossil', 'Biggest body', 'Longest life'], 4: ['First hunters', 'First eyes'],
                                6: ['First on land', 'Most children']})     # gills were there from the start
        self.assertNotIn('tags', tree['nodes'][2])
        self.assertLessEqual({1, 4, 6}, {n['id'] for n in chronicle.thin(tagged['nodes'], 3)})
        a, b = (n for n in museum.by_species(tagged)['nodes'] if n['kind'] == 'species')
        self.assertEqual(([t[1] for t in b['tags']], len(a['tags'])), (['First hunters', 'First eyes'], 5))

    def test_a_thinned_tree_keeps_the_ends_of_species_and_counts_every_descendant(self):
        nodes = self.forest()['nodes']
        self.assertIs(chronicle.thin(nodes, 5), nodes)
        few = {n['id']: n for n in chronicle.thin(nodes, 4)}
        self.assertEqual(set(few), {'life', 'cells', 1, 3, 4, 5, 6})
        self.assertEqual((few[3]['parent'], few[1]['living']), (1, 2))      # 1 takes over from 2
        self.assertEqual(nodes[2]['living'], 1)     # and the full tree is untouched
        self.assertEqual(sum(n.get('living', 0) for n in few.values()), 7)

    def test_dead_ends_are_forgotten(self):
        world = World(seed=1, founders=((ANCESTOR, 1, False),), plain=True, origins=False)
        line = weakref.ref(self.child(world, world.creatures[0], 5).line)
        gc.collect()        # PyPy doesn't free things at once
        self.assertIsNone(line())


class ReportTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        world = World(seed=2, origins=False)
        with mock.patch.object(museum, 'DRY_CHANCE', 0.2), mock.patch.object(museum, 'WET_CHANCE', 0.2):
            for _ in range(250):
                world.step()
        cls.world, cls.record = world, json.loads(json.dumps(museum.record(world)))

    def test_report_tells_the_fossils_and_the_truth_apart(self):
        full, dug = chronicle.report('x', self.record), chronicle.report('x', self.record, truth=False)
        fossil = next(n for n in self.record['nodes'] if n['kind'] == 'fossil')
        for text in (full, dug):
            self.assertIn(f"| {fossil['id']} | {fossil['label']} |", text)
        for secret in ('Record holders', 'children', 'what really happened', 'generation'):
            self.assertIn(secret, full)
            self.assertNotIn(secret, dug)
        self.assertNotIn('<svg', full)

    def test_records_include_the_living_and_are_in_order(self):
        holders = self.record['truth']['champions']['longest life']
        scores = [h['score'] for h in holders]
        self.assertEqual(scores, sorted(scores, reverse=True))
        self.assertEqual(scores[0], 250)
        self.assertEqual(self.record['truth']['ancestry']['living'], len(self.world.creatures))

    def test_history_is_thinned_but_spans_the_run(self):
        kept, world = chronicle.Chronicle(), World(seed=1, founders=())
        for tick in range(chronicle.EVERY, 50001, chronicle.EVERY):
            world.tick = tick
            kept.look(world)
        self.assertLessEqual(len(kept.samples), chronicle.MAX_SAMPLES)
        self.assertLess(kept.samples[0]['tick'], 1000)
        self.assertGreater(kept.samples[-1]['tick'], 49000)

    def test_runs_saved_before_the_chronicle_still_have_a_report(self):
        old = {k: v for k, v in self.record.items() if k != 'truth'}
        self.assertIn('before the chronicle existed', chronicle.report('x', old))


class HabitatTest(unittest.TestCase):
    def test_land_animals_drown_and_fish_suffocate(self):
        land, fish = Creature(ANCESTOR), Creature(FISH)
        self.assertEqual((land.breath(0), fish.breath(1)), (1, 1))
        self.assertLess(land.breath(1), 0.1)
        self.assertLess(fish.breath(0), 0.6)
        self.assertGreater(land.breath(0.1), land.breath(0.4))   # shallows are survivable

    def test_a_few_gills_make_an_amphibian_and_many_a_fish(self):
        def with_gills(size, repeat):
            return Creature(ANCESTOR + gene(kind=0.64, attach=0.1, position=0.5, length=size, width=size,
                                            mirror=0.8, repeat=repeat))
        both, fish = with_gills(0, 0.3), with_gills(0.6, 0.6)
        self.assertGreater(min(both.breath(0), both.breath(1)), 0.8)
        self.assertLess(both.breath(0) * both.breath(1), 1)     # never perfect in both
        self.assertTrue(museum.is_amphibian(both))
        self.assertTrue(museum.name(both).startswith('Amphi'))
        self.assertLess(fish.breath(0), 0.6)
        for other in (fish, Creature(ANCESTOR), Creature(FISH), Creature(GERM)):
            self.assertFalse(museum.is_amphibian(other))

    def test_tides_bare_and_cover_the_shore(self):
        terrain = World(seed=3, founders=()).terrain
        wet = []
        for _ in range(50):
            terrain.weather()
            wet.append(sum(d > 0 for d in terrain.depth) / len(terrain.depth))
        self.assertAlmostEqual(max(wet), 0.84, places=2)
        self.assertAlmostEqual(min(wet), 0.76, places=2)
        self.assertAlmostEqual(wet[-1], 0.8, places=2)
        self.assertFalse(any(r and d for r, d in zip(terrain.rock, terrain.depth)))
        still = World(seed=3, founders=(), origins=False).terrain
        before = list(still.depth)
        still.weather()
        self.assertEqual(before, still.depth)

    def test_land_is_brighter_but_only_with_water(self):
        world = World(seed=3, founders=())
        grown = []
        for depth in (0.0, 0.01):
            world.terrain.depth = [depth] * len(world.terrain.depth)
            plant = Creature(GERM)
            world._shine({(0, 0): [plant]})
            grown.append(plant.eaten['light'])
        # Water plants also leak a little of what they grow.
        self.assertAlmostEqual(grown[0] / grown[1], 1.5 / 0.95, delta=0.05)
        world.terrain.depth = [0.0] * len(world.terrain.depth)
        world.terrain.moisture = [0.0] * len(world.terrain.depth)
        plant.water, before = 0.0, plant.eaten['light']
        world._shine({(0, 0): [plant]})
        self.assertEqual(plant.eaten['light'], before)

    def test_plants_breathe_anywhere_but_one_leaf_is_not_enough(self):
        self.assertEqual((Creature(PLANT).breath(0), Creature(PLANT).breath(1)), (1, 1))
        leafy_animal = Creature(ANCESTOR + gene(kind=0.96, attach=0, mirror=0, repeat=0))
        self.assertLess(leafy_animal.breath(1), 0.4)

    def test_fins_swim_legs_walk_and_claws_climb(self):
        land, fish = Creature(ANCESTOR), Creature(FISH)
        self.assertGreater(land.top_speed(0, 0), fish.top_speed(0, 0))
        self.assertGreater(fish.top_speed(1, 0), land.top_speed(1, 0))
        climber = Creature(ANCESTOR + gene(kind=0.35, attach=0, repeat=0.9))
        self.assertGreater(climber.top_speed(0, 1), land.top_speed(0, 1))

    def test_jaw_shape_sets_diet(self):
        grazer, hunter, plant = Creature(ANCESTOR), Creature(HUNTER), Creature(PLANT)
        self.assertGreater(grazer.digestion(plant), hunter.digestion(plant))
        self.assertGreater(hunter.digestion(grazer), grazer.digestion(hunter))

    def test_land_plants_need_roots_and_rain(self):
        def growth(dna, depth, moisture, ticks=300):
            c = Creature(dna)
            for _ in range(ticks):
                result = World._drink(c, depth, moisture)
            return result
        self.assertEqual(growth(PLANT, 0, 0.8), 1)
        self.assertEqual(growth(PLANT, 0, 0), 0)
        self.assertEqual(growth(WATER_PLANT, 0, 0.8), 0)
        self.assertEqual(growth(WATER_PLANT, 1, 1), 1)
        self.assertGreater(growth(PLANT, 0, 0, ticks=20), 0)    # stored water bridges a short drought

    def test_wanderers_restart_a_lost_way_of_life(self):
        world = World(seed=5, origins=False)
        world.creatures = [c for c in world.creatures if c.role != 'hunter']
        world._wander_in()
        self.assertGreater(world.counts()['hunter'], 0)
        self.assertEqual(world.arrivals, [[0, 'hunter', False]])

    def test_founders_start_where_they_can_live(self):
        world = World(seed=3, origins=False)
        for c in world.creatures:
            depth = world.terrain.depth[world.terrain.tile(c.x, c.y)]
            self.assertGreater(c.breath(depth), 0.95)

    def test_rain_wets_and_drought_dries(self):
        terrain = World(seed=4, founders=(), origins=False).terrain
        dry = terrain.seep.index(0.0)
        terrain.moisture[dry], terrain.storms, terrain.rainfall = 0.5, [], [0.0] * len(terrain.rainfall)
        terrain.weather()
        self.assertLess(terrain.moisture[dry], 0.5)
        terrain.storms = [[(dry % 56) * 25 + 5, (dry // 56) * 25 + 5, 80, 5]]
        before = terrain.moisture[dry]
        terrain.weather()
        self.assertGreater(terrain.moisture[dry], before)


class MetabolismTest(unittest.TestCase):
    """Each trait gains something and costs something, and an ordinary gene changes nothing."""

    @staticmethod
    def made(dna=ANCESTOR, **traits):
        return Creature(list(dna) + metabolism(**traits))

    def test_an_ordinary_gene_is_the_same_as_none(self):
        for dna in (SOAKER, GERM, PLANT, ANCESTOR, HUNTER):
            bare, ordinary = Creature(dna), self.made(dna)
            self.assertEqual(bare.vitals, ordinary.vitals)
            self.assertEqual((bare.upkeep, bare.longevity, len(bare.parts)), (ordinary.upkeep, ordinary.longevity, len(ordinary.parts)))

    def test_the_first_gene_counts_and_the_rest_are_spares(self):
        both = SOAKER + metabolism(metabolic_pace=0.9) + metabolism(metabolic_pace=0.1)
        self.assertGreater(metabolic_traits(both)['metabolic_pace'], 1.5)
        self.assertLess(metabolic_traits(SOAKER + both[-GENE_SIZE:])['metabolic_pace'], 0.7)
        self.assertEqual(metabolic_traits([]), metabolic_traits(SOAKER))

    def test_the_gene_lasts_while_its_values_vary(self):
        rng, dna = random.Random(3), SOAKER + metabolism()
        children = [mutate(dna, rng, 0.3) for _ in range(2000)]
        kept = [metabolic_traits(c) for c in children if any(1 / 12 <= v < 0.1 for v in c[GENE_SIZE::GENE_SIZE])]
        self.assertGreater(len(kept), 1900)
        for trait in TRAITS:
            self.assertGreater(len({t[trait] for t in kept}), 20)

    def test_a_fast_metabolism_does_everything_sooner_at_a_price(self):
        slow, fast = self.made(metabolic_pace=0.1), self.made(metabolic_pace=0.9)
        for what in ('speed', 'bite'):
            self.assertGreater(fast.vitals[what], slow.vitals[what])
        self.assertGreater(self.made(SOAKER, metabolic_pace=0.9).vitals['soak'], self.made(SOAKER, metabolic_pace=0.1).vitals['soak'])
        self.assertLess(fast.longevity, slow.longevity)
        # Feeding doesn't keep up with upkeep, so it takes plenty to pay for.
        self.assertGreater(fast.upkeep / slow.upkeep, fast.vitals['bite'] / slow.vitals['bite'])

    def test_a_fast_metabolism_heals_faster_and_chokes_and_dries_sooner(self):
        def after(pace, what, prepare):
            world = World(seed=1, founders=(), plain=True)
            c = world.add(ANCESTOR + metabolism(metabolic_pace=pace))
            prepare(world, c)
            getattr(world, what)(c)
            return c
        def hurt(world, c): c.health /= 2
        def drown(world, c): world.terrain.depth = [1.0] * len(world.terrain.depth)
        healed = [after(pace, '_heal', hurt).health for pace in (0.1, 0.9)]
        choked = [after(pace, '_breathe', drown).health for pace in (0.1, 0.9)]
        dried = [after(pace, '_dry', lambda world, c: None).water for pace in (0.1, 0.9)]
        self.assertLess(healed[0], healed[1])
        self.assertGreater(choked[0], choked[1])
        self.assertGreater(dried[0], dried[1])

    def test_fast_leaves_claim_more_of_the_same_light(self):
        world = World(seed=1, founders=(), plain=True)
        slow, fast = (world.add(PLANT + metabolism(metabolic_pace=pace)) for pace in (0.1, 0.9))
        world._shine({(0, 0): [slow, fast]})
        self.assertGreater(fast.eaten['light'], slow.eaten['light'] * 1.5)

    def test_strong_muscles_are_fast_and_dear(self):
        weak, strong = self.made(muscle_power=0.1), self.made(muscle_power=0.9)
        self.assertGreater(strong.vitals['speed'], weak.vitals['speed'])
        for c in (weak, strong):
            c.spent = c.energy
            c.move(0, 10)
            c.spent -= c.energy
        self.assertGreater(strong.spent, weak.spent * 3)
        left = []
        for c in (weak, strong):
            enemy = Creature(ANCESTOR)
            c.fight(enemy)
            left.append(enemy.health)
        self.assertGreater(left[0], left[1])

    def test_a_big_store_holds_more_but_fat_slows_it(self):
        small, big = self.made(energy_store=0.1), self.made(energy_store=0.95)
        self.assertGreater(big.upkeep, small.upkeep)
        speed = big.top_speed(0, 0)
        for c in (small, big):
            c.gain(10**6, 'plants')
        self.assertGreater(big.energy, 3 * small.energy)
        self.assertLess(big.top_speed(0, 0), speed)
        self.assertEqual(small.load, 1)

    def test_every_metabolism_can_hold_enough_to_breed(self):
        rng = random.Random(4)
        for _ in range(500):
            c = self.made(SOAKER, **{trait: rng.random() for trait in TRAITS})
            self.assertLess(c.breed_at, c.vitals['energy_store'])
            self.assertGreaterEqual(c.breed_at, 1 + c.vitals['child_energy'])

    def test_a_parent_decides_what_its_child_starts_with(self):
        given = []
        for value in (0.1, 0.9):
            world = World(seed=1, founders=(), plain=True)
            parent = world.add(ANCESTOR + metabolism(child_energy=value))
            parent.energy = parent.build_cost * 4
            with mock.patch.object(world_module, 'inherit', lambda dna, *_: list(dna)):
                child = world._breed(parent, {})
            given.append((child.energy, parent.energy))
        self.assertLess(given[0][0], given[1][0])
        self.assertGreater(given[0][1], given[1][1])

    def starving(self, dormancy):
        world = World(seed=1, founders=(), plain=True)
        c = world.add(PLANT[:GENE_SIZE] + metabolism(dormancy=dormancy))
        c.energy, c.energy_then, c.lifespan = c.build_cost * 0.3, c.build_cost, 10**6
        return world, c

    def test_dormancy_outlasts_hunger(self):
        lasted = []
        for dormancy in (0.2, 0.95):
            world, c = self.starving(dormancy)
            while c.alive and world.tick < 5000:
                world.step()
            lasted.append(world.tick)
        self.assertGreater(lasted[1], 1.5 * lasted[0])

    def test_dormancy_ends_with_a_bite_or_better_times_and_slows_aging(self):
        world, c = self.starving(0.95)
        world.step()
        self.assertTrue(c.dormant)
        world.step()
        self.assertGreater(c.lifespan, 10**6)
        c.bitten_by, c.bitten_at = c, c.age
        world._rest(c)
        self.assertFalse(c.dormant)
        c.bitten_by = None
        c.sleep(100)
        c.energy = c.build_cost
        world._rest(c)
        self.assertFalse(c.dormant)
        self.assertEqual(c.activity, 1)

    def test_staying_ready_for_dormancy_costs_upkeep_and_half_of_values_give_none(self):
        self.assertGreater(self.made(dormancy=0.95).upkeep, self.made().upkeep)
        self.assertEqual(self.made(dormancy=0.2).upkeep, self.made().upkeep)
        self.assertEqual(self.made(dormancy=0.2).vitals['dormancy'], 0)


class ZooTest(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        for module in (saves, museum, zoo):
            patch = mock.patch.object(module, 'FOLDER', Path(folder.name) / module.__name__)
            patch.start()
            self.addCleanup(patch.stop)

    def test_a_creature_is_kept_exactly_and_only_once(self):
        simulation = Simulation(Settings(seed=1))
        c = simulation.world.creatures[0]
        self.assertFalse(simulation.inspect(c.id)['kept'])
        key = simulation.keep(c.id)
        self.assertTrue(simulation.inspect(c.id)['kept'])
        self.assertEqual(simulation.keep(c.id), key)
        found, = zoo.kept()
        self.assertEqual((found['key'], found['dna'], found['species']), (key, c.dna, museum.called(c)))
        self.assertIn('seed 1 at tick 0', found['origin'])
        with self.assertRaises(ValueError):
            simulation.keep(-1)
        simulation.reset(Settings(seed=2, start='blank'))       # and it goes into another world
        simulation.release(found['dna'], 5)
        self.assertEqual([c.dna for c in simulation.world.creatures], [found['dna']] * 5)

    def test_creatures_can_be_renamed_and_removed_but_starters_stay(self):
        key = zoo.keep(FISH, 'Some species', 'Here.')
        zoo.rename(key, '  Bub  bles ')
        zoo.keep(FISH, 'Some species', 'There.')        # which doesn't undo that
        self.assertEqual((zoo.read(key)['name'], zoo.read(key)['origin']), ('Bub bles', 'Here.'))
        zoo.rename(key, '')
        self.assertEqual(zoo.read(key)['name'], 'Some species')
        with self.assertRaises(ValueError):
            zoo.rename(key, 'x' * (zoo.LONGEST + 1))
        for starter in zoo.STARTERS:
            for change in (zoo.remove, lambda key: zoo.rename(key, 'Mine')):
                with self.assertRaises(ValueError):
                    change(starter)
        zoo.remove(key)
        self.assertEqual(zoo.kept(), [])

    def test_bad_files_and_keys_are_turned_away(self):
        good = zoo.keep(FISH, 'Fine', 'Here.')
        record = json.loads((zoo.FOLDER / f'{good}.json').read_text())
        for n, bad in enumerate(('', '[]', '{}', *(json.dumps({**record, 'dna': dna}) for dna in ([], [0.5], [2] * GENE_SIZE, ['x'] * GENE_SIZE, None)))):
            (zoo.FOLDER / f'{n:012x}.json').write_text(bad)
            with self.assertRaises(ValueError, msg=bad):
                zoo.read(f'{n:012x}')
        self.assertEqual([found['key'] for found in zoo.kept()], [good])
        for key in ('', '../../x', 'f' * 12, good + '\n'):
            with self.assertRaises(ValueError):
                zoo.read(key)

    def test_the_pages_keep_show_and_release_creatures(self):
        server = ThreadingHTTPServer(('127.0.0.1', 0), Handler)
        threading.Thread(target=server.serve_forever, daemon=True).start()
        self.addCleanup(server.server_close)
        self.addCleanup(server.shutdown)
        def ask(path, form=None, **headers):
            with urlopen(Request(f'http://127.0.0.1:{server.server_port}{path}', form, headers), timeout=10) as reply:
                return reply.url, reply.read().decode()
        with mock.patch.object(Handler, 'simulation', Simulation(Settings(seed=1, start='blank'))):
            world = Handler.simulation.world
            self.assertIn('Nothing yet', ask('/zoo')[1])
            url, html = ask(f'/zoo/keep?dna={encode(FISH)}', b'')
            key = url.partition('?id=')[2]
            self.assertIn(f'/?dna={encode(FISH)}', html)        # the way to the breeder
            ask(f'/zoo/rename?id={key}', b'name=%3Cb%3EBob')
            self.assertIn('&lt;b&gt;Bob', ask('/zoo')[1])
            self.assertNotIn('<b>Bob', ask('/zoo')[1] + ask(f'/zoo?id={key}')[1])
            self.assertTrue(ask(f'/zoo/release?id={key}', b'count=3')[0].endswith('/world'))
            self.assertEqual(len(world.creatures), 3)
            ask('/zoo/release?id=first-cell', b'count=4')
            self.assertEqual(len({tuple(c.dna) for c in world.creatures[3:]}), 4)       # each with wires of its own
            for form in (b'count=0', b'count=9999', b'count=x'):
                with self.assertRaises(HTTPError) as refused:
                    ask(f'/zoo/release?id={key}', form)
                self.assertEqual(refused.exception.code, 400)
                refused.exception.close()
            with self.assertRaises(HTTPError) as refused:
                ask(f'/zoo/remove?id={key}', b'', Origin='http://elsewhere.example')
            self.assertEqual(refused.exception.code, 403)
            refused.exception.close()
            self.assertEqual(len(world.creatures), 7)
            ask(f'/zoo/remove?id={key}', b'')
            self.assertEqual(zoo.kept(), [])


class BlankWorldTest(unittest.TestCase):
    def test_nothing_lives_there_until_it_is_released(self):
        simulation = Simulation(Settings.make({'seed': 3, 'start': 'blank'}))
        world = simulation.world
        self.assertEqual(simulation.step(50, 0)['creatures'], [])
        self.assertTrue(world.origins)
        simulation.release(WATER_PLANT, 20)
        for _ in range(300):
            world.step()
        self.assertGreater(len(world.creatures), 0)
        self.assertIsNone(world.light_found)        # it was given leaves, and didn't find them

    def test_it_can_be_saved_and_loaded(self):
        again = saves.thaw(json.loads(json.dumps(saves.freeze(World(settings=Settings(seed=3, start='blank'))))))
        again.step()
        self.assertEqual((again.creatures, again.settings.start), ([], 'blank'))


class PageTest(unittest.TestCase):
    def test_the_next_free_port_is_used(self):
        first = viewer.listen(0)
        self.addCleanup(first.server_close)
        second = viewer.listen(first.server_port)
        self.addCleanup(second.server_close)
        self.assertGreater(second.server_port, first.server_port)
        with mock.patch.object(viewer, 'PORTS', 1), self.assertRaises(SystemExit):
            viewer.listen(first.server_port)

    def test_worlds_can_be_set_up_from_the_page(self):
        server = ThreadingHTTPServer(('127.0.0.1', 0), Handler)
        threading.Thread(target=server.serve_forever, daemon=True).start()
        self.addCleanup(server.server_close)
        self.addCleanup(server.shutdown)
        def ask(path, method):
            with urlopen(Request(f'http://127.0.0.1:{server.server_port}{path}', method=method), timeout=10) as reply:
                return json.loads(reply.read())
        with mock.patch.object(Handler, 'simulation', Simulation(Settings(seed=1))):
            ask('/world/reset?seed=77&start=origins&water=0.5&nights=0', 'POST')
            now = ask('/world/options', 'GET')['now']
            self.assertEqual((now['seed'], now['water'], now['nights']), (77, 0.5, 0))
            with self.assertRaises(HTTPError) as refused:
                ask('/world/reset?water=7', 'POST')
            self.assertEqual(refused.exception.code, 400)
            self.assertIn('Water has to be from 0.3 to 0.95', refused.exception.read().decode())
            refused.exception.close()
            self.assertEqual(Handler.simulation.world.settings.seed, 77)

    def test_pages_share_a_style_and_a_theme_choice(self):
        server = ThreadingHTTPServer(('127.0.0.1', 0), Handler)
        threading.Thread(target=server.serve_forever, daemon=True).start()
        self.addCleanup(server.server_close)
        self.addCleanup(server.shutdown)

        def get(path):
            with urlopen(f'http://127.0.0.1:{server.server_port}{path}', timeout=10) as reply:
                return reply.headers['Content-Type'], reply.read()

        for path in ('/', '/drift', '/world', '/museum', '/zoo', '/zoo?id=first-cell'):
            html = get(path)[1].decode()
            self.assertIn('<select id="theme"><option value="system">', html)
            used = set(re.findall(r'(?:src|href)="(/static/[^"]+)"', html))
            self.assertEqual(used, {'/static/logo.svg', '/static/theme.js', '/static/aornos.css'})
        style = get('/static/aornos.css')[1].decode()
        for name in ['logo.svg', 'theme.js', *re.findall(r'url\(([^)]+)\)', style)]:
            kind, data = get(f'/static/{name}')
            self.assertNotIn('text/html', kind)
            self.assertTrue(data)
        with self.assertRaises(HTTPError) as missing:
            get('/static/../viewer.py')
        self.assertEqual(missing.exception.code, 404)
        missing.exception.close()


if __name__ == '__main__':
    unittest.main()
