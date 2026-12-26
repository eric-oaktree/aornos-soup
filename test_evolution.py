"""Run with: python3 -m unittest"""
import random
import unittest

from body import MAX_PARTS, body_plan, grow, stats
from creatures import ANCESTOR, PLANT, Creature
from genome import GENE_SIZE, MAX_GENES, gene, mutate, random_dna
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
        self.assertEqual(body_plan(grow(trunk + legs + claws)), (1, 6, 6, 0, 0, 0, 0))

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


if __name__ == '__main__':
    unittest.main()
