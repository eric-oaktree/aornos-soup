"""Metabolism: how a body runs, as opposed to what it is made of.

One gene sets all of it. A body without one, or with every value at 0.5, is ordinary in
every way. If there are several the first counts, and the rest are spares that a deletion
can bring into use. Each trait gains something and costs something:

    metabolic pace      Faster feeds, moves, heals and grows more quickly, but burns energy
                        faster still, needs more air and water, and ages sooner.
    muscle power        Stronger is faster and fights harder, but pays more for every step.
    energy store        A bigger one outlasts lean times, but costs upkeep even when empty. What
                        is held beyond an ordinary store is fat: heavy, slow, and a rich meal.
    breeding reserve    Waiting for more energy before breeding is safer, but slower.
    child energy        Well-fed newborns survive more often, but fewer can be afforded.
    birth size          Big newborns are safer and grow up sooner, but fewer can be afforded.
    dormancy            In hard times it can shut down and wait, burning and aging little. But it
                        can't feed much, flee or breed meanwhile, and staying ready costs upkeep.
"""
import math

from genome import FIELDS, gene, is_metabolism, split

PACE_REACH = 2.0        # the fastest metabolism runs this many times faster than usual, and the slowest slower
PACE_FEEDS = 0.75       # how steeply feeding rises with pace. Upkeep rises in step with it, so
                        # running fast only pays where food is plentiful
PACE_MOVES = 0.5        # and how steeply speed does,
PACE_THIRST = 0.5       # and water lost,
PACE_AGES = 0.5         # and aging
POWER_REACH = 2.5       # how many times more the strongest muscles spend per step
POWER_MOVES = 0.35      # how steeply speed rises with that
STORE = 4.0             # most energy an ordinary creature can hold, in multiples of its build cost
STORE_REACH = 2.0
STORE_UPKEEP = 0.08     # what a store twice as big adds to upkeep
BREED_AT = 1.8          # energy needed to try breeding, in multiples of build cost
BREED_REACH = 1.5
CHILD_ENERGY = 0.6      # what a newborn starts with, in multiples of its build cost
CHILD_REACH = 2.0
BIRTH_SIZE = 0.5        # what a newborn weighs, as a share of its full weight
BIRTH_REACH = 1.6
DORMANT_UPKEEP = 0.1    # what being fully able to go dormant adds to upkeep
DEEPEST = 0.85          # share of all activity that the deepest dormancy stops

TRAITS = ('metabolic_pace', 'muscle_power', 'energy_store', 'breeding_reserve', 'child_energy', 'dormancy', 'birth_size')
# Which value of the gene sets each. The other means nothing.
SLOTS = dict(zip(TRAITS, ('attach', 'position', 'length', 'width', 'mirror', 'repeat', 'angle')))
_KIND = 0.092


def metabolism(**values):
    """Build a metabolism gene from trait names, each 0 to 1; anything left out is ordinary."""
    unknown = set(values) - set(TRAITS)
    if unknown:
        raise ValueError(f'unknown metabolic traits: {sorted(unknown)}')
    return gene(kind=_KIND, **{SLOTS[trait]: value for trait, value in values.items()})


def metabolic_traits(dna):
    """{trait: size}, as multiples of the usual for pace and power, and of the build cost for energy."""
    genes = split(dna)[1:]      # the first gene is always the root trunk
    found = next((g for g in genes if is_metabolism(g)), [0.5] * len(FIELDS))
    raw = {trait: found[FIELDS.index(slot)] * 2 - 1 for trait, slot in SLOTS.items()}   # -1 to 1
    # Angles go round in a circle, so this one rises and falls instead of jumping from one end to the other.
    raw['birth_size'] = math.sin(math.pi * raw['birth_size'])
    store = STORE * STORE_REACH ** raw['energy_store']
    return {
        'metabolic_pace': PACE_REACH ** raw['metabolic_pace'],
        'muscle_power': POWER_REACH ** raw['muscle_power'],
        'energy_store': store,
        # Neither can ask for more than the body can hold.
        'breeding_reserve': min(BREED_AT * BREED_REACH ** raw['breeding_reserve'], 0.9 * store),
        'child_energy': min(CHILD_ENERGY * CHILD_REACH ** raw['child_energy'], store - 1.2),
        'dormancy': max(0.0, raw['dormancy']),      # half of all values give none
        'birth_size': BIRTH_SIZE * BIRTH_REACH ** raw['birth_size'],
    }
