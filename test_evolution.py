"""Run with: python3 -m unittest"""
import json
import random
import tempfile
import unittest
import weakref
from pathlib import Path
from unittest import mock

from body import MAX_PARTS, Part, body_plan, color_match, eye_reach, grow, sight_table, stats
from brain import SENSES, TARGETS, Brain, neuron, wire
from creatures import ANCESTOR, FISH, GERM, HUNTER, PLANT, WATER_PLANT, Creature, Remains, with_instinct
import chronicle
import museum
from genome import FIELDS, GENE_SIZE, MAX_GENES, gene, mutability, mutate, random_dna
from viewer import Simulation, breed_page, decode, encode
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
            child = mutate(dna, rng)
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
        def wiring(brain):
            return sorted((source, target) for source, target, _ in brain.wires)
        parent = Brain(ANCESTOR)
        children = [Brain(mutate(ANCESTOR, rng, 0.3)) for _ in range(600)]
        rewired = sum(wiring(c) != wiring(parent) for c in children)
        tuned = sum(wiring(c) == wiring(parent) and c.wires != parent.wires for c in children)
        self.assertLess(rewired, 90)
        self.assertGreater(rewired, 10)     # new wiring must still turn up
        self.assertGreater(tuned, 90)

    def test_part_grows_on_every_copy_of_its_host(self):
        trunk = gene(repeat=0)
        legs = gene(kind=0.25, attach=0, angle=0.75, mirror=0.9, repeat=0.7)   # 3 pairs
        spikes = gene(kind=0.4, attach=0, position=0.9, mirror=0, repeat=0)
        self.assertEqual(body_plan(grow(trunk + legs + spikes)), (1, 6, 6, 0, 0, 0, 0, 0, 0, 0, 0, 0))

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

    def test_nerves_drive_actions_and_are_not_body_parts(self):
        dna = gene(repeat=0) + wire('touch', 'go', 1.0) + wire('touch', 'bite', -1.0)
        self.assertEqual(sum(body_plan(grow(dna))), 1)
        senses = [0.0] * len(SENSES)
        self.assertEqual(Brain(dna).think(senses), (0, 0, False, False, False, False))
        senses[SENSES.index('touch')] = 1.0
        turn, go, bite, *_ = Brain(dna).think(senses)
        self.assertAlmostEqual(go, 1.0)
        self.assertFalse(bite)

    def run_on_touch(self, dna, touches):
        """How hard the brain says 'go' on each tick, given touch on each tick."""
        brain, speeds = Brain(gene() + dna), []
        for touch in touches:
            senses = [0.0] * len(SENSES)
            senses[SENSES.index('touch')] = float(touch)
            speeds.append(round(brain.think(senses)[1], 1))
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
        self.assertEqual(Brain(gene() + wire('touch', 'neuron 3', 1)).wires, [])

    def test_old_dna_gets_an_instinct_only_if_it_has_none(self):
        self.assertTrue(Brain(with_instinct(gene())).wires)
        self.assertEqual(with_instinct(ANCESTOR), ANCESTOR)

    def test_antenna_smells_plants_behind_it(self):
        world = World(seed=1, founders=(), plain=True, origins=False)
        sniffer = world.add(gene(repeat=0) + gene(kind=0.8, attach=0, hue=0.3, mirror=0)
                            + gene(kind=0.25, attach=0) + wire('smell', 'go', 1))
        plant = world.add(PLANT)
        sniffer.x, sniffer.y, sniffer.facing = 300, 300, 0
        plant.x, plant.y = 260, 300
        world.step()
        self.assertGreater(sniffer.last_smell, 0)


class CareTest(unittest.TestCase):
    def family(self, extra):
        """A parent touching its hungry child, on plain ground, holding still."""
        world = World(seed=1, founders=(), plain=True, origins=False)
        body = gene(repeat=0) + gene(kind=0.25, attach=0, mirror=0.9) + gene(kind=0.56, attach=0)
        parent, child = world.add(body + wire('always', 'bite', -1) + extra), world.add(body + wire('always', 'bite', -1))
        for c in (parent, child):
            c.x, c.y = 300, 300
        child.parent, parent.young = parent, [child]
        parent.energy, child.energy = parent.build_cost * 2, child.build_cost * 0.3
        return world, parent, child

    def test_feeding_needs_wiring_and_costs_the_parent(self):
        for extra, fed in ((wire('young hungry', 'feed young', 1), True), ([], False)):
            world, parent, child = self.family(extra)
            before = parent.energy, child.energy
            world.step()
            self.assertEqual(child.energy > before[1], fed)
            self.assertLess(parent.energy + child.energy, sum(before))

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
            targets = {TARGETS[t] for _, t, _ in Brain(dna).wires}
            self.assertFalse(targets & {'feed young', 'defend'})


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

    def test_a_mouth_feeds_without_a_brain_but_only_in_origins(self):
        eater, food = self.touching(GERM + self.MOUTH)
        self.assertGreater(eater.eaten['plants'], 0)
        self.assertLess(food.health, food.vitals['health'])
        self.assertEqual(self.touching(GERM + self.MOUTH, origins=False)[0].eaten['plants'], 0)
        self.assertEqual(self.touching(GERM)[0].eaten['plants'], 0)

    def test_a_brain_that_controls_the_mouth_can_keep_it_shut(self):
        eater, _ = self.touching(GERM + self.MOUTH + wire('always', 'bite', -1))
        self.assertEqual(eater.eaten['plants'], 0)

    def test_specks_drift_but_stay_in_the_water(self):
        world = World(seed=3)
        speck = next(c for c in world.creatures if world.terrain.depth[world.terrain.tile(c.x, c.y)])
        travelled = 0.0
        for _ in range(300):
            x, y = speck.x, speck.y
            world._drift(speck)
            travelled += abs(speck.x - x) % 1300 + abs(speck.y - y) % 900
            self.assertTrue(world.terrain.depth[world.terrain.tile(speck.x, speck.y)])
        self.assertGreater(travelled, 50)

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
        self.assertEqual({tuple(c.dna) for c in world.creatures}, {tuple(GERM)})
        self.assertEqual(world.counts()['plant'], 150)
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


class FertilityTest(unittest.TestCase):
    def test_rotting_feeds_the_ground_and_growing_uses_it(self):
        world = World(seed=4)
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

    def test_dead_ends_are_forgotten(self):
        world = World(seed=1, founders=((ANCESTOR, 1, False),), plain=True, origins=False)
        line = weakref.ref(self.child(world, world.creatures[0], 5).line)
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


if __name__ == '__main__':
    unittest.main()
