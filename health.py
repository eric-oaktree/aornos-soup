"""How healthy a world is: whether animals and hunters last, nothing takes over, and new parts and senses find a use.

The world health page shows this for the running world. The same limits judge whole sets of worlds when the rules change.
"""
from collections import Counter

from creatures import WAYS
from nerves import SENSE_ORGANS

ANIMALS = 20            # grazers and fruit eaters, on average, that count as animals having taken hold
HUNTERS = 5             # hunters alive at once that count as a population
LASTING = 0.9           # share of the time that there have to be that many
CROWDED = 2 / 3         # share of all creatures at which one way of life has taken over
SPREAD = 0.5            # and one of the newest parts
FOOTHOLD = 5            # creatures that have to have a part for it to have found a use
SENSING = 0.1           # share of moving animals with mouths that has to have a sense
NEW_PARTS = ('tentacle', 'threads', 'fruit', 'holdfast')
SETTLED = 20000         # ticks before it is fair to judge a world


def bearers(world):
    """How many living creatures have each kind of part."""
    return Counter(kind for c in world.creatures for kind in {p.kind for p in c.parts})


def sensing(world):
    """(how many moving animals with mouths have a sense organ, how many there are)"""
    movers = [c for c in world.creatures if c.vitals['bite'] and (c.vitals['swim'] or c.vitals['speed'])]
    return sum(any(p.kind in SENSE_ORGANS for p in c.parts) for c in movers), len(movers)


def checkup(world):
    """What the health page shows: every check with whether it passes, and the populations behind them."""
    column = {way: i + 1 for i, way in enumerate(WAYS)}
    rows, total = world.history, len(world.creatures)
    animals = [row[column['grazer']] + row[column['fruiter']] for row in rows]
    hunters = [row[column['hunter']] for row in rows]
    average = sum(animals) / max(1, len(rows))
    lasting = sum(n >= HUNTERS for n in hunters) / max(1, len(rows))
    parts, counts = bearers(world), world.counts()
    way = max(counts, key=counts.get)
    part = max(NEW_PARTS, key=lambda kind: parts[kind])
    settled = [kind for kind in NEW_PARTS if parts[kind] >= FOOTHOLD]
    able, movers = sensing(world)

    def share(n):
        return n / total if total else 0.0

    checks = [
        {'name': 'Animals take hold', 'ok': average >= ANIMALS, 'value': f'{average:.0f}', 'unit': 'grazers and fruit eaters on average',
         'goal': f'{ANIMALS} or more', 'series': animals, 'line': ANIMALS},
        {'name': 'Hunters last', 'ok': bool(rows) and lasting >= LASTING, 'value': f'{100 * lasting:.0f}%', 'unit': f'of the time with {HUNTERS} or more hunters',
         'goal': f'{100 * LASTING:.0f}% or more', 'series': hunters, 'line': HUNTERS},
        {'name': 'Nothing takes over', 'ok': total > 0 and share(counts[way]) <= CROWDED and share(parts[part]) <= SPREAD,
         'value': f'{100 * share(counts[way]):.0f}%', 'unit': f'are {WAYS[way]}s, the most common way of life',
         'goal': f'at most {100 * CROWDED:.0f}%, and no new part on more than {100 * SPREAD:.0f}%',
         'bars': [[WAYS[w].capitalize() + 's', n, share(n)] for w, n in counts.items()]},
        {'name': 'New parts find a use', 'ok': len(settled) >= 2, 'value': f'{len(settled)} of {len(NEW_PARTS)}',
         'unit': f'new parts are on {FOOTHOLD} or more creatures', 'goal': '2 or more',
         'bars': [[kind.capitalize(), parts[kind], share(parts[kind])] for kind in NEW_PARTS]},
        {'name': 'Senses spread', 'ok': movers > 0 and able > movers * SENSING, 'value': f'{100 * able / movers:.0f}%' if movers else 'None',
         'unit': f'of {movers} moving animals with mouths have a sense' if movers else 'no moving animals with mouths yet',
         'goal': f'over {100 * SENSING:.0f}%',
         'bars': [[kind.capitalize() + 's', parts[kind], share(parts[kind])] for kind in SENSE_ORGANS]},
    ]
    return {'tick': world.tick, 'alive': total, 'settled': world.tick >= SETTLED, 'judged_from': SETTLED,
            'span': rows[-1][0] - rows[0][0] if rows else 0, 'checks': checks}
