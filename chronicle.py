"""What really happened in a run, and a report on it that a person or an LLM can read.

The museum holds what could be dug up. The chronicle keeps the truth beside it: numbers
over time, when each new ability first appeared, and the record holders, most of which
never became fossils.

    uv run chronicle.py                   report on the latest saved run
    uv run chronicle.py RUN --fossils     another run, with only what the fossils show
"""
import argparse
from collections import defaultdict

from body import KINDS, body_plan
from nerves import SOURCES, TARGETS
from creatures import MIXED, ROLES, WAYS
from drawing import encode
from genome import split
from metabolism import TRAITS as METABOLIC

EVERY = 100             # ticks between looks at the world
MAX_SAMPLES = 160       # when there are more, every other one is dropped
CHAMPIONS = 5           # record holders kept for each feat
SHOWN = 400             # most fossils drawn on a page or listed in a report
GROUP = 10              # how many make a population rather than a few oddities

ABILITIES = {
    'a mouth': lambda c: c.vitals['bite'] > 0,
    'a meal of living plants': lambda c: c.eaten['plants'] > 0,
    'a meal of living animals': lambda c: c.eaten['animals'] > 0,
    'a meal of remains': lambda c: c.eaten['remains'] > 0,
    'leaves': lambda c: c.vitals['light'] > 0,
    'a mouth, in a line that never had leaves': lambda c: not c.leafy_line and c.vitals['bite'] > 0,
    'an eater with no leaves': lambda c: c.vitals['bite'] > 0 and not c.vitals['light'],
    'roots': lambda c: c.vitals['roots'] > 0,
    'a body that can swim': lambda c: c.vitals['swim'] > 0.3,
    'a body that can walk': lambda c: c.vitals['speed'] > 0.3,
    'eyes': lambda c: c.vitals['vision_range'] > 0,
    'a sense of smell': lambda c: c.vitals['smell_range'] > 0,
    'spikes': lambda c: c.vitals['attack'] > 0,
    'armor': lambda c: c.vitals['armor'] > 0,
    'wood': lambda c: c.vitals['woody'] > 0,
    'scales': lambda c: c.vitals['scales'] > 0,
    'poison': lambda c: c.vitals['poison'] > 0,
    'an antidote': lambda c: c.vitals['antidote'] > 0,
    'a bitter bluff': lambda c: c.vitals['bitter'] > 0 and not c.vitals['poison'],
    'a scent mask': lambda c: c.vitals['masked'] > 0,
    'a scent lure': lambda c: c.vitals['lure'] > 0,
    'a stink': lambda c: c.vitals['stink'] > 0,
    'ears': lambda c: c.vitals['hearing'] > 0,
    'whiskers': lambda c: any(p.kind == 'whisker' for p in c.parts),
    'tentacles': lambda c: c.vitals['sting'] > 0,
    'threads that live on the dead': lambda c: c.vitals['threads'] > 0,
    'a holdfast': lambda c: body_plan(c.parts)[KINDS.index('holdfast')] > 0,
    'fruit': lambda c: c.vitals['fruit'] > 0,
    'seeds carried by an animal': lambda c: c.carrier is not None,
    'a nose for direction': lambda c: c.vitals['smell_sides'] > 0,
    'an alarm call': lambda c: c.calling,
    'echolocation': lambda c: c.clicking and c.vitals['hearing'] > 0,
    'a fast metabolism': lambda c: c.vitals['metabolic_pace'] >= 1.4,
    'a slow metabolism': lambda c: c.vitals['metabolic_pace'] <= 0.7,
    'a big store of energy': lambda c: c.vitals['energy_store'] >= 6,
    'a child of two parents': lambda c: len(c.parentage) > 1,
    'dormancy': lambda c: c.dormant,
    'a kind that lives 5,000 ticks': lambda c: c.longevity >= 5000,
    'nerves of its own that move the body': lambda c: c.can_act and c.nerves.steers,
    'nerves of its own that work the mouth': lambda c: c.nerves.bites and c.vitals['bite'] > 0,
    **{f'a {title}': lambda c, role=role: c.role == role for role, title in WAYS.items() if role != 'plant'},
}
FEATS = {
    'most children': lambda c: c.children,
    'longest life': lambda c: c.age,
    'largest body': lambda c: round(c.vitals['mass'], 1),
    'most energy from living plants': lambda c: round(c.eaten['plants']),
    'most energy from living animals': lambda c: round(c.eaten['animals']),
    'most energy from remains': lambda c: round(c.eaten['remains']),
    'most energy from fruit': lambda c: round(c.eaten['fruit']),
    'most energy from broth': lambda c: round(c.eaten['broth']),
}


def parts_of(creature):
    return {kind: n for kind, n in zip(KINDS, body_plan(creature.parts)) if n}


def wiring(nerves):
    """What its genes added. Everything also has the innate wiring in nerves.py."""
    return [f'{SOURCES[s]} -> {TARGETS[t]} {w:+.1f}' for s, t, w in nerves.grown]


def diet(creature):
    """Share of its lifetime energy from each source."""
    total = sum(creature.eaten.values())
    return {source: round(v / total, 2) for source, v in creature.eaten.items() if v} if total else {}


class Chronicle:
    def __init__(self):
        self.samples = []
        self.gap = EVERY        # ticks between the samples kept
        self.firsts = {}        # ability -> [tick first seen, tick first seen in a group]
        self.champions = {feat: [] for feat in FEATS}

    def look(self, world):
        """Note the state of the world. Called every EVERY ticks."""
        living = world.creatures
        for ability, has in ABILITIES.items():
            seen = self.firsts.get(ability)
            if seen and seen[1] is not None:
                continue
            count = sum(map(has, living))
            if count and not seen:
                seen = self.firsts[ability] = [world.tick, None]
            if count >= GROUP:
                seen[1] = world.tick
        if world.tick % self.gap == 0:
            self.samples.append(self._sample(world))
            if len(self.samples) > MAX_SAMPLES:
                self.gap *= 2
                self.samples = [s for s in self.samples if s['tick'] % self.gap == 0]

    @staticmethod
    def _sample(world):
        living = world.creatures
        def mean(values):
            values = list(values)
            return round(sum(values) / len(values), 2) if values else 0
        earned = {source: sum(c.eaten[source] for c in living) for source in ROLES}
        total = sum(earned.values()) or 1
        plants = [c for c in living if c.lives_on_light]
        depth, tile = world.terrain.depth, world.terrain.tile
        return {
            'tick': world.tick, **world.counts(),
            'in water': sum(depth[tile(c.x, c.y)] > 0 for c in living),
            'never leafy': sum(not c.leafy_line for c in living),
            'leafy mouths': sum(c.vitals['bite'] > 0 and c.vitals['light'] > 0 for c in living),
            'rooted mouths': sum(c.vitals['bite'] > 0 and c.vitals['light'] > 0 and c.vitals['roots'] > 0 for c in living),
            'mouths': sum(c.vitals['bite'] > 0 for c in living),
            'leafless': sum(c.vitals['bite'] > 0 and not c.vitals['light'] for c in living),
            'swimmers': sum(c.vitals['swim'] > 0.3 for c in living),
            'rooted': sum(c.vitals['roots'] > 0 for c in living),
            'steering': sum(c.can_act and c.nerves.steers for c in living),
            'mean mass': mean(c.vitals['mass'] for c in living),
            'mean genes': mean(len(split(c.dna)) for c in living),
            **{f'% from {source}': round(100 * v / total, 1) for source, v in earned.items()},
            'dead wood': round(sum(r.vitals['mass'] * r.left * r.vitals['woody'] for r in world.remains)),
            'dead mass': round(sum(r.vitals['mass'] * r.left for r in world.remains)),
            'fertility': mean(world.terrain.fertility),
            'broth': round(sum(world.terrain.broth)),
            'plant spacing': mean(c.spacing for c in plants),
            'seed range': mean(c.seed_range for c in plants),
            'rooted lifespan': round(mean(c.longevity for c in plants if c.vitals['roots'])),
            'other lifespan': round(mean(c.longevity for c in living if not c.vitals['roots'])),
            'woody': sum(c.vitals['woody'] > 0 for c in living),
            'scaly': sum(c.vitals['scales'] > 0 for c in living),
            'poisonous': sum(c.vitals['poison'] > 0 for c in living),
            'bluffing': sum(c.vitals['bitter'] > 0 and not c.vitals['poison'] for c in living),
            'eared': sum(c.vitals['hearing'] > 0 for c in living),
            'spotted': sum(c.camouflaged for c in living),
            'striped': sum(c.dazzles for c in living),
            'young': sum(not c.grown for c in living),
            '% births with two parents': round(100 * world.paired / (world.births or 1), 1),
            'daylight': round(world.daylight, 2),
            'dormant': sum(c.dormant for c in living),
            **{trait.replace('_', ' '): mean(c.vitals[trait] for c in living) for trait in METABOLIC},
        }

    def consider(self, creature, tick, name):
        """See whether a creature that just died, or is still alive at the end, holds a record."""
        for feat, measure in FEATS.items():
            holders, score = self.champions[feat], measure(creature)
            if score <= 0 or (len(holders) == CHAMPIONS and score <= holders[-1]['score']):
                continue
            holders.append({
                'score': score, 'id': creature.id, 'name': name(creature), 'role': creature.role,
                'born': creature.line.born, 'last seen': tick, 'generation': creature.generation,
                'children': creature.children, 'mass': round(creature.vitals['mass'], 1),
                'parts': parts_of(creature), 'diet': diet(creature), 'wiring': wiring(creature.nerves),
                'dna': encode(creature.dna)})
            holders.sort(key=lambda h: -h['score'])
            del holders[CHAMPIONS:]

    def truth(self, world, name):
        """Everything known, ready to save. Creatures still alive can hold records too."""
        final = Chronicle()
        final.champions = {feat: list(holders) for feat, holders in self.champions.items()}
        for c in world.creatures:
            final.consider(c, world.tick, name)
        return {'mode': 'origins' if world.origins else 'classic', 'samples': [*(s for s in self.samples if s['tick'] < world.tick), self._sample(world)],
                'firsts': self.firsts, 'champions': final.champions, 'arrivals': world.arrivals[-50:],
                'ancestry': ancestry(world.creatures)}


def ancestry(living):
    """How many of the creatures alive at past moments still have descendants, and the last shared ancestor."""
    below = defaultdict(int)
    for c in living:
        line = c.line
        while line:
            below[line] += 1
            line = line.parent
    shared = [line for line, n in below.items() if n == len(living)]
    last = max(shared, key=lambda line: line.born, default=None)
    founders = sum(line.parent is None for line in below)
    return {'living': len(living), 'founders with living descendants': founders,
            'last shared ancestor born': last.born if last else None}


def thin(nodes, most=SHOWN):
    """A smaller tree when there are more fossils than `most`: the first and last of every
    species and any with tags, then others spread evenly over time. Where lines meet is kept as well, so a few
    more can be left. What is left joins on to its nearest ancestor that is, which also takes
    over the living descendants of any left out.
    """
    fossils = sorted((n for n in nodes if n['kind'] == 'fossil'), key=lambda n: (n['born'], n['id']))
    if len(fossils) <= most:
        return nodes
    first, last = {}, {}
    for n in fossils:
        first.setdefault(n['label'], n['id'])
        last[n['label']] = n['id']
    ends = {*first.values(), *last.values()}
    tagged = {n['id'] for n in fossils if n.get('tags')}
    def spread(some, count):
        return [some[i * len(some) // count] for i in range(min(count, len(some)))]
    chosen = set(spread([n['id'] for n in fossils if n['id'] in ends - tagged], most - len(tagged))) | tagged
    chosen.update(spread([n['id'] for n in fossils if n['id'] not in chosen], most - len(chosen)))

    parent = {n['id']: n['parent'] for n in nodes}
    branches, seen = defaultdict(int), set()
    for node in chosen:
        while node not in seen and parent[node] is not None:
            seen.add(node)
            node = parent[node]
            branches[node] += 1
    kept = {n['id']: dict(n) for n in nodes
            if n['id'] in chosen or n['kind'] in ('life', 'origin') or branches[n['id']] > 1}
    def above(node):
        while node is not None and node not in kept:
            node = parent[node]
        return node
    for n in nodes:
        if n['id'] in kept:
            kept[n['id']]['parent'] = above(n['parent'])
        elif n.get('living'):
            heir = kept[above(n['parent'])]
            if 'living' in heir:
                heir['living'] += n['living']
    return list(kept.values())


# --- the report ---

def _table(rows, columns):
    lines = ['| ' + ' | '.join(columns) + ' |', '|' + '---|' * len(columns)]
    lines += ['| ' + ' | '.join(str(row.get(c, '')) for c in columns) + ' |' for row in rows]
    return '\n'.join(lines)


def _list(counts):
    return ', '.join(f'{n} {kind}' for kind, n in counts.items())


def _jaw(stats):
    if not stats['bite']:
        return 'none'
    lean = stats['digest_flesh'] - stats['digest_leaf']
    return 'long and narrow' if lean > 0.3 else 'short and broad' if lean < -0.3 else 'in between'


def _descendants(nodes):
    """Living descendants of every node, counting those below it in the tree too."""
    total = {n['id']: n.get('living', 0) for n in nodes}
    for n in sorted(nodes[1:], key=lambda n: (n['kind'] != 'origin', n['born'], str(n['id'])), reverse=True):
        if n['parent'] in total:
            total[n['parent']] += total[n['id']]
    return total


def report(run, record, truth=True):
    """The run as Markdown. Without `truth` it holds only what could be learned by digging."""
    nodes, known = record['nodes'], record.get('truth')
    dug = sum(n['kind'] == 'fossil' for n in nodes)
    nodes = thin(nodes)
    fossils = [n for n in nodes if n['kind'] == 'fossil']
    listed = f'{dug:,} fossils' + (f', of which {len(fossils)} are listed: the first and last of each species, and others '
                                   'spread over time' if len(fossils) < dug else '')
    out = [f'# Evolution run {run}', f"""
This is a record of simulated life after {record['tick']:,} ticks. Nothing here was designed or scored:
creatures grow from DNA, and spread only by gathering enough energy to breed. Lifespan evolves; the first creatures lived about 1,500 ticks.

**If you are asked to summarize it:** pick out the most interesting and most successful creatures, tell the story
of how they came about, and cite ids and ticks. {'Compare what the fossils suggest with what really happened. ' if truth else ''}
Say when something is a guess. Names are invented. The second word lists the parts, as in flagellobranchiatus (a flagellum and gills),
or is simplex when there are none beyond what the first word tells. The first word ends with what the body could live by: -phycus leaves but no roots,
-phyton leaves and roots, -monas leaves and a mouth, -ichthys a mouth and fins but no limbs, -therium any other animal with a mouth, -bacter no leaves
or mouth (most live on food dissolved in the water, caught with a filter. Jaws leave no room for one). Names don't tell what a creature really ate;
its way of life does. A mixed feeder lives mainly on light, but gets over {100 * MIXED:.0f}% of its energy by eating. In a world that
begins from specks, all life descends from cells that lived on broth, until one of them grew the first leaf.""",
           '\n# Part 1: the fossil record', f"""
What a paleontologist could know. Only a small share of the dead fossilize: wet ground keeps more, animals are
favored, and the newborn never do. At most {record.get('most', 400):,} are kept, so in a long run many old ones have worn away. {listed}.
"Ancestor" is the nearest ancestor known; "inferred" ones are where lines meet but were never found.
""", _table([{
               'id': n['id'], 'name': n['label'], 'ancestor': n['parent'], 'lived': f"{n['born']}-{n['fossil']['died']}",
               'found in': n['fossil']['found'], 'mass': n['fossil']['stats']['mass'],
               'jaw': _jaw(n['fossil']['stats']), 'parts': _list(n['fossil']['parts'])} for n in fossils],
               ('id', 'name', 'ancestor', 'lived', 'found in', 'mass', 'jaw', 'parts'))]
    inferred = [f"{n['id']} (born {n['born']}, from {n['parent']})" for n in nodes if n['kind'] == 'inferred']
    if inferred:
        out.append('\n**Inferred ancestors:** ' + '; '.join(inferred))
    if not truth:
        return '\n'.join(out) + '\n'

    out.append("\n# Part 2: what really happened\n\nThe simulation's own records, which no fossil hunter would have.")
    total = _descendants(nodes)
    out += ['\n## The truth about each fossil\n', _table([{
        'id': n['id'], 'way of life': n['fossil']['role'], 'generation': n['fossil']['generation'],
        'children': n['fossil']['children'], 'living descendants': total[n['id']], 'died': n['fossil']['cause'],
        'energy from': ', '.join(f'{100 * v:.0f}% {k}' for k, v in n['fossil'].get('diet', {}).items()),
        'own nerve wiring': '; '.join(n['fossil'].get('wiring', []))} for n in fossils],
        ('id', 'way of life', 'generation', 'children', 'living descendants', 'died', 'energy from', 'own nerve wiring'))]
    if not known:
        out.append('\nThis run was saved before the chronicle existed, so there is no history or list of record holders.')
        return '\n'.join(out) + '\n'

    a = known['ancestry']
    born = a['last shared ancestor born']
    out.append(f"\n## Ancestry\n\n{a['living']} creatures are alive, descended from {a['founders with living descendants']} "
               f"of the first arrivals. " + (f'All of them share an ancestor born at tick {born:,}.' if born is not None
                                             else 'They do not all share one ancestor.'))
    out += ['\n## Firsts\n', f'When each thing was first seen, and first seen in {GROUP} or more at once '
            f'(checked every {EVERY} ticks).\n', _table([
                {'first': k, 'one': one, f'{GROUP} or more': many if many is not None else 'never'}
                for k, (one, many) in sorted(known['firsts'].items(), key=lambda item: item[1][0])],
                ('first', 'one', f'{GROUP} or more'))]
    missing = [ability for ability in ABILITIES if ability not in known['firsts']]
    if missing:
        out.append(f"\nNever seen: {', '.join(missing)}.")
    out.append('\n## Record holders\n\nOut of every creature that lived past its first moments, fossil or not.')
    found = {n['id'] for n in fossils}
    for feat, holders in known['champions'].items():
        out.append(f'\n### {feat.capitalize()}\n')
        out += [f"- **{h['score']}**: {h['name']} (id {h['id']}, {h['role']}, generation {h['generation']}, "
                f"lived {h['born']}-{h['last seen']}, {h['children']} children, mass {h['mass']}). "
                f"Parts: {_list(h['parts'])}. Energy: {', '.join(f'{100 * v:.0f}% {k}' for k, v in h['diet'].items())}. "
                f"Own nerve wiring: {'; '.join(h['wiring']) or 'none'}. {'Fossilized.' if h['id'] in found else 'Left no fossil.'} "
                f"DNA: `{h['dna']}`" for h in holders] or ['- Nobody.']
    if known['arrivals']:
        out.append('\n## Rescues\n\nWhen a way of life died out, a few wanderers were added: ' + ', '.join(
            f"{'water' if water else 'land'} {role}s at {tick}" for tick, role, water in known['arrivals']) + '.')
    rows = known['samples'][::max(1, len(known['samples']) // 60)]
    if rows[-1] is not known['samples'][-1]:
        rows.append(known['samples'][-1])
    out += ['\n## History\n', 'Counts of living creatures, and the share of the energy they earned in their lives from each '
            'source. "leafless" means eaters with no leaves; "dead mass" is uneaten remains.\n', _table(rows, tuple(rows[0]))]
    return '\n'.join(out) + '\n'


def main():
    import museum
    parser = argparse.ArgumentParser(description='Print a report on a saved run, for a person or an LLM to read.')
    parser.add_argument('run', nargs='?', help='a name from the museum folder; the latest if left out')
    parser.add_argument('--fossils', action='store_true', help='only what the fossils show, without the truth')
    args = parser.parse_args()
    runs = museum.saved_runs()
    if not args.run and not runs:
        parser.exit(1, 'No runs have been saved yet.\n')
    run = args.run or runs[0]
    try:
        print(report(run, museum.load(run), not args.fossils), end='')
    except ValueError as error:
        parser.exit(1, f'{error}\n')


if __name__ == '__main__':
    main()
