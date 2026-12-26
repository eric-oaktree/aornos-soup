"""Run with: python3 -m unittest"""
import random
import unittest

from body import MAX_PARTS, Part, body_plan, color_match, eye_reach, grow, sight_table, stats
from brain import SENSES, Brain, neuron, wire
from creatures import ANCESTOR, PLANT, Creature, with_instinct
from genome import FIELDS, GENE_SIZE, MAX_GENES, gene, mutate, random_dna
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

    def test_part_grows_on_every_copy_of_its_host(self):
        trunk = gene(repeat=0)
        legs = gene(kind=0.25, attach=0, angle=0.75, mirror=0.9, repeat=0.7)   # 3 pairs
        claws = gene(kind=0.4, attach=0, position=0.9, mirror=0, repeat=0)
        self.assertEqual(body_plan(grow(trunk + legs + claws)), (1, 6, 6, 0, 0, 0, 0, 0))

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
        return World(seed=1, plants=0, animals=0)

    def test_same_seed_gives_same_world(self):
        a, b = World(5), World(5)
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
        self.assertLess(plant.health, plant.vitals['health'])

    def test_plant_cannot_pass_as_family_by_color(self):
        disguised = list(PLANT)
        disguised[FIELDS.index('hue')] = ANCESTOR[FIELDS.index('hue')]
        self.assertFalse(Creature(ANCESTOR).looks_like(Creature(disguised)))
        self.assertTrue(Creature(ANCESTOR).looks_like(Creature(ANCESTOR)))

    def test_spikes_hurt_the_biter(self):
        spike = gene(kind=0.4, attach=0, length=0.9)
        animal = Creature(ANCESTOR)
        animal.bite(Creature(PLANT))
        self.assertEqual(animal.health, animal.vitals['health'])
        animal.bite(Creature(PLANT + spike))
        self.assertLess(animal.health, animal.vitals['health'])

    def test_plants_breed_and_their_dna_mutates(self):
        world = World(seed=2, plants=60, animals=0)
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
        self.assertEqual(Brain(dna).think(senses), (0, 0, False, False))
        senses[SENSES.index('touch')] = 1.0
        turn, go, bite, _ = Brain(dna).think(senses)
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
        world = World(seed=1, plants=0, animals=0)
        sniffer = world.add(gene(repeat=0) + gene(kind=0.8, attach=0, hue=0.3, mirror=0)
                            + gene(kind=0.25, attach=0) + wire('smell', 'go', 1))
        plant = world.add(PLANT)
        sniffer.x, sniffer.y, sniffer.facing = 300, 300, 0
        plant.x, plant.y = 260, 300
        world.step()
        self.assertGreater(sniffer.last_smell, 0)


if __name__ == '__main__':
    unittest.main()
