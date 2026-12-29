"""Sums up what `examples/compare.rs` wrote: `python3 compare.py worlds.jsonl...`

For each measure: the typical world of each sort, in how many of the pairs of worlds with the same seed it was higher when all act at once, and
the chance of so big a difference between the pairs if the two ticks were really alike. With this many measures, about one in twenty comes out
under 0.05 by luck alone.
"""
import json
import random
import statistics
import sys
from collections import defaultdict

HELD = 4        # lines in a row that something has to be there to have taken hold
ENOUGH = 10     # how many of it
KINDS = ('plant', 'eyes', 'grazer', 'hunter', 'scavenger', 'fruiter', 'tentacles', 'threads', 'thinkers')
LIVE = ('alive', 'plant', 'mixed', 'grazer', 'hunter', 'scavenger', 'soaker', 'fruiter', 'eyes', 'mouths', 'tentacles', 'threads',
        'thinkers', 'remains', 'genes', 'mass', 'energy', 'health')


def took_hold(world, kind):
    run = 0
    for line in world:
        run = run + 1 if line[kind] >= ENOUGH else 0
        if run == HELD:
            return line['tick']
    return None


def chance(gaps, rounds=20_000):
    """How often flipping the pairs at random gives as big a mean gap."""
    dice, real = random.Random(1), abs(sum(gaps)) - 1e-12
    return sum(abs(sum(g if dice.random() < 0.5 else -g for g in gaps)) >= real for _ in range(rounds)) / rounds


def main():
    worlds = defaultdict(list)
    for path in sys.argv[1:]:
        for line in open(path):
            line = json.loads(line)
            worlds[line['seed'], line['together']].append(line)
    end = max(line['tick'] for world in worlds.values() for line in world)
    whole = lambda world: world[-1]['tick'] == end or world[-1]['alive'] == 0
    seeds = sorted({s for s, _ in worlds if all((s, t) in worlds and whole(worlds[s, t]) for t in (False, True))})
    print(f'{len(seeds)} seeds, {end} ticks each')
    died = [sum(worlds[s, t][-1]['alive'] == 0 for s in seeds) for t in (False, True)]
    print(f'died out: {died[0]} in turns, {died[1]} together')

    row = '{:24}{:>10}{:>10}{:>10}{:>8}'
    print('\n' + row.format('took hold, at tick', 'in turns', 'together', 'sooner', 'chance'))
    for kind in KINDS:
        at = [[took_hold(worlds[s, t], kind) for s in seeds] for t in (False, True)]
        late = [[end * 1.25 if tick is None else tick for tick in ticks] for ticks in at]  # never counts as later than any
        gaps = [b - a for a, b in zip(*late)]
        typical = [f'{statistics.median(ticks):.0f}' if statistics.median(ticks) <= end else 'never' for ticks in late]
        print(row.format(kind, *typical, f'{sum(g < 0 for g in gaps)}/{sum(g != 0 for g in gaps)}', f'{chance(gaps):.3f}'),
              f'  in {sum(t is not None for t in at[0])} and {sum(t is not None for t in at[1])} worlds')

    half = end / 2
    print('\n' + row.format('mean of the last half', 'in turns', 'together', 'higher', 'chance'))
    for name in (*LIVE, 'births', 'seconds'):
        def of(world):
            if name in ('births', 'seconds'):
                return world[-1][name]
            return statistics.fmean([line[name] for line in world if line['tick'] > half] or [0])
        both = [[of(worlds[s, t]) for s in seeds] for t in (False, True)]
        gaps = [b - a for a, b in zip(*both)]
        means = [f'{statistics.fmean(v):.4g}' for v in both]
        print(row.format(name, *means, f'{sum(g > 0 for g in gaps)}/{sum(g != 0 for g in gaps)}', f'{chance(gaps):.3f}'))


if __name__ == '__main__':
    main()
