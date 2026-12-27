"""Nervous systems: a small neural network, part of it innate and the rest grown from DNA.

Everything is born with one neuron, 'mood', which says whether things are getting better
or worse, and one habit: carry on gently while they get better, and hurry and tumble about
when they don't. That is how bacteria find food, and needs no idea of where the food is.
It is no use to a creature that can't move.

Two kinds of nerve gene build on that. A neuron gene adds a hidden neuron, with its own
bias and activation, or retunes mood. A wire gene connects a sense or neuron to a neuron
or action, with a weight, and adds to whatever is wired there already. So evolution can
feed mood new senses, use it for new ends, or drown it out.

Neurons sit in numbered slots and fire in order. A wire to a later slot acts at once,
which is how layers form; a wire to the same or an earlier slot arrives on the next
tick, which is how memory forms.

`inherit` makes a child's DNA. On top of the usual mutations it sees that every sense organ
has some say in how its owner moves, keeps most new wires to things the body has, sprouts a weak wire now and then, and
grows neurons inside wires.
"""
import math
import random

from body import grow, is_nerve, kind_of, on_both_sides
from genome import FIELDS, MAX_GENES, join, mutability, mutate, split

# Related senses sit side by side, because small mutations move to a neighbour.
SENSES = (
    'always',           # constantly 1, so a wire from it gives an action a bias
    'noise',            # random, different every tick
    'hunger',           # 0 full to 1 starving
    'pain',             # health lost recently
    'touch',            # 1 when touching a creature that isn't family
    'taste',            # how well I could eat what I'm touching, 0 to 1
    'bitter',           # how bitter it is, 0 to 1. Poison is, but so are bluffs
    'still near',       # nearest stranger that hasn't moved lately: closeness, 0 to 1
    'still side',       # and its direction: negative left, positive right, 0 ahead
    'moving near',      # nearest moving stranger
    'moving side',
    'moving size',      # -1 much smaller than me, 1 much bigger
    'family near',      # nearest creature of my own color
    'family side',
    'danger near',      # nearest poison bloom: closeness of its edge, 0 to 1, and 1 inside
    'danger side',      # and the direction of its middle
    'young near',       # my nearest young child: closeness, 0 to 1
    'young side',
    'young hungry',     # how hungry it is, 0 to 1
    'young hurt',       # 1 if any of my young was just bitten
    'attacker side',    # direction of whatever last bit me or my young
    'parent near',      # my parent, while I am young
    'parent side',
    'smell',            # strength of scent, 0 to 1, or below 0 if it is foul
    'smell change',     # whether it is getting stronger or weaker
    'smell side',       # where most of it comes from, for antennae on both sides
    'sound near',       # loudest stranger I can hear, moving or making a noise: closeness, 0 to 1
    'sound side',
    'alarm',            # how loudly my family is calling, 0 to 1
    'echo near',        # nearest animal, alive or dead, if I clicked last tick. Hiding and stillness don't help it
    'echo side',
    'daylight',         # 0 at midnight to 1 at noon
    'choking',          # 0 breathing well to 1 not at all
    'in water',         # depth here, 0 to 1
    'deeper ahead',     # how much deeper the water is in front
    'shallower ahead',  # how much shallower
    'current',          # how fast the water flows here, 0 to 1
    'upstream side',    # and the direction it comes from
    'rock ahead',       # 1 if the ground in front is rock
    'gaining',          # whether food or light is coming in faster than it was, -1 to 1
)
ACTIONS = ('turn', 'go', 'bite', 'bite family', 'feed young', 'defend',
           'call',      # warn the family, and tell everyone else where I am
           'click',     # listen for echoes, which everyone hears too
           'tumble')
NEURONS = ('mood', *(f'neuron {i + 1}' for i in range(20)))
SLOTS = len(NEURONS)
SOURCES = SENSES + NEURONS
TARGETS = ACTIONS + NEURONS
_MOVES = tuple(ACTIONS.index(action) for action in ('turn', 'go', 'tumble'))
_VOICE = tuple(ACTIONS.index(action) for action in ('call', 'click'))
_TOUCHES = tuple(SENSES.index(sense) for sense in ('touch', 'taste', 'bitter'))
_CARES = tuple(ACTIONS.index(action) for action in ('feed young', 'defend'))
_BITES = (ACTIONS.index('bite'), ACTIONS.index('bite family'))

ACTIVATIONS = {
    'smooth': math.tanh,
    'ramp': lambda v: min(max(v, 0.0), 3.0),
    'switch': lambda v: 1.0 if v > 0 else 0.0,
}
MAX_WEIGHT = 4.0
MAX_BIAS = 2.0
# What each sense organ feels. The other senses need no organ.
FEELS = {
    'eye': ('still near', 'still side', 'moving near', 'moving side', 'moving size', 'family near', 'family side',
            'danger near', 'danger side'),
    'antenna': ('smell', 'smell change', 'smell side'),
    'whisker': ('current', 'upstream side'),
    'ear': ('sound near', 'sound side', 'alarm', 'echo near', 'echo side'),
    'mouth': ('touch', 'taste', 'bitter'),
}
SENSE_ORGANS = ('eye', 'antenna', 'ear', 'whisker')       # these are always plugged in; a mouth has its own reflex
MOVERS = {'limb', 'fin', 'flagellum'}
# An ear's first wire is one of these, as most of what it feels is silent until something calls or clicks.
FIRST_HEARING = (('sound side', 'turn'), ('sound near', 'go'), ('sound near', 'tumble'), ('sound near', 'mood'))
# A whisker's first wire turns its owner up or down the current, or has it push harder or less where that is strong.
FIRST_FEELING = (('upstream side', 'turn'), ('current', 'go'))
# A nose on both sides turns its owner toward a smell or away. One antenna can't tell where a smell is, but it can have its owner
# turn about when a smell fades or grows, circle where it is strong, or slow down there.
FIRST_SCENTING = (('smell side', 'turn'),)
FIRST_SNIFFING = (('smell change', 'tumble'), ('smell', 'turn'), ('smell', 'go'))
# An eye turns its owner toward what it sees or away, as the first light-sensing cells steered simple swimmers.
FIRST_STEERING = (('still side', 'turn'), ('moving side', 'turn'), ('danger side', 'turn'))
FAINT = 0.25            # the weakest that wire can be. Anything weaker counts as no wire
FIRST_WEIGHT = 1.0      # the strongest that first wire can be, either way
SENSIBLE = 0.75         # share of useless new wires that are plugged into something the body has instead
# How often a creature that has both an eye and jaws for the first time is wired to turn toward what it sees.
# Jaws strip a place bare and then have to find another, and hardly any lasted long enough to work that out by chance.
JAWS_STEER = 0.75
SPROUT_RATE = 0.15      # chance per offspring of a weak new wire between things the body has
SPLIT_RATE = 0.06      # chance per offspring of a neuron growing in the middle of a wire
# Chance per offspring of losing each nerve gene. It keeps nervous systems from growing
# just because they can: with nothing selecting, DNA stays about as long as without splits and sprouts.
WITHER_RATE = 0.02

NEURON_BELOW = 1 / 36   # the bottom third of the nerve range makes neurons, the rest wires

INNATE_GO = 0.2         # how hard limbs work with nothing else wired to them, in a neutral mood
REST = 0.6              # how much a good mood slows it down, and a bad one speeds it up
FROM_GAIN, FROM_HARM = 3.0, 2.0     # how much doing better lifts mood, and pain lowers it
FROM_SMELL = 3.0        # and how much a smell getting stronger lifts it
RESTLESS = 0.1          # tumbling when mood is neither good nor bad
INNATE = tuple((SOURCES.index(source), TARGETS.index(target), weight) for source, target, weight in (
    ('gaining', 'mood', FROM_GAIN),
    ('smell change', 'mood', FROM_SMELL),
    ('pain', 'mood', -FROM_HARM),
    ('choking', 'mood', -FROM_HARM),
    ('always', 'go', INNATE_GO),
    ('mood', 'go', -REST),
    ('always', 'tumble', RESTLESS),
    ('mood', 'tumble', -1.0),
))

# A mouth bites whatever tastes good. Genes that reach the mouth adjust this habit instead of replacing it,
# so a first weak wire there leaves a creature able to eat. (Without any, the world works the mouth itself.)
BITE_HABIT = 0.5

_KIND, _ATTACH, _POSITION, _LENGTH, _WIDTH = (
    FIELDS.index(f) for f in ('kind', 'attach', 'position', 'length', 'width'))


def _choose(value, options):
    return int(value * len(options))


def _aim(index, options):
    return (index + 0.5) / len(options)


def neuron(name, bias=0.0, activation='smooth'):
    """Build a neuron gene."""
    values = [0.5] * len(FIELDS)
    values[_KIND] = 0.014
    values[_POSITION] = _aim(NEURONS.index(name), NEURONS)
    values[_LENGTH] = bias / MAX_BIAS / 2 + 0.5
    values[_WIDTH] = _aim(list(ACTIVATIONS).index(activation), ACTIVATIONS)
    return values


def wire(source, target, weight):
    """Build a wire gene."""
    values = [0.5] * len(FIELDS)
    values[_KIND] = 0.055
    values[_ATTACH] = _aim(SOURCES.index(source), SOURCES)
    values[_POSITION] = _aim(TARGETS.index(target), TARGETS)
    values[_LENGTH] = weight / MAX_WEIGHT / 2 + 0.5
    return values


def nerve_genes(dna):
    """The first gene is always the root trunk, so it is never a nerve."""
    return [g for g in split(dna)[1:] if is_nerve(g)]


def _ends(g):
    """(source, target) of a wire gene."""
    return _choose(g[_ATTACH], SOURCES), _choose(g[_POSITION], TARGETS)


def wiring_token(g):
    """What a nerve gene does, for matching it with another: which neuron it is, or what it joins to what."""
    return _ends(g) if g[_KIND] >= NEURON_BELOW else _choose(g[_POSITION], NEURONS)


def _is_wire(g):
    return is_nerve(g) and g[_KIND] >= NEURON_BELOW


def _slots(genes):
    """The neurons there are, mood included."""
    return {0} | {_choose(g[_POSITION], NEURONS) for g in genes[1:] if g[_KIND] < NEURON_BELOW}


def _organs(genes):
    return {kind_of(g[_KIND]) for g in genes[1:] if not is_nerve(g)}


def inherit(dna, rng=random, rate=1.0, stressed=False):
    """DNA for a child: mutated, with its nerves kept in step with its body.

    If its parents are `stressed`, at least one thing about its nerves is sure to be different.
    """
    before, genes = split(dna), split(mutate(dna, rng, rate))
    _make_sense(before, genes, rng)
    rate *= mutability(dna)
    genes = [g for i, g in enumerate(genes) if not i or not is_nerve(g) or rng.random() >= WITHER_RATE * rate]
    if rng.random() < SPROUT_RATE * rate:
        _sprout(genes, rng)
    if rng.random() < SPLIT_RATE * rate:
        _split_wire(genes, rng)
    if stressed:
        _rewire(genes, rng)
    _plug_in(before, genes, rng)     # last, so that nothing above can leave a sense without a wire
    return join(genes)


def first_wires(dna, rng, count):
    """The same DNA with a few weak wires of its own, so that no two of the first creatures behave alike."""
    genes = split(dna)
    for _ in range(count):
        _sprout(genes, rng)
    return join(genes)


def _rewire(genes, rng):
    """Change one thing about its nerves: a new wire, or an old one that is lost, replugged, or given another weight."""
    if not _organs(genes) & MOVERS:
        return      # nerves are no use to it
    wires = [i for i, g in enumerate(genes) if i and _is_wire(g)]
    if not wires or len(genes) < MAX_GENES and rng.random() < 0.5:
        _sprout(genes, rng)
        return
    at = rng.choice(wires)
    changed = genes[at] = list(genes[at])
    sources, targets = _usable(genes)
    what = rng.randrange(4)
    if what == 0:
        del genes[at]
    elif what == 1:
        changed[_ATTACH] = _aim(rng.choice([s for s in sources if s != _ends(changed)[0]]), SOURCES)
    elif what == 2:
        changed[_POSITION] = _aim(rng.choice([t for t in targets if t != _ends(changed)[1]]), TARGETS)
    else:
        changed[_LENGTH] = rng.random()


def _plug_in(before, genes, rng):
    """See that every eye, antenna, ear and whisker of what can move has some say in how it moves, for better or worse.

    An organ with no such wire gets a weak one, whether it is new or its last wire was lost. Which way it
    pulls is left to chance, so nothing is born knowing whether to go toward what it feels or away. The
    mouth is left out, as it has a reflex to go by.
    """
    had, has = _organs(before), _organs(genes)
    if {'eye', 'mouth'} <= has and not {'eye', 'mouth'} <= had and has & MOVERS and len(genes) < MAX_GENES and rng.random() < JAWS_STEER:
        toward = [(SOURCES.index(sense), TARGETS.index('turn')) for sense in ('still side', 'moving side')]
        steering = [i for i, g in enumerate(genes) if i and _is_wire(g) and _ends(g) in toward]
        if steering:
            for i in steering:      # what turned it away from food now turns it toward some
                genes[i] = list(genes[i])
                genes[i][_LENGTH] = max(genes[i][_LENGTH], 1 - genes[i][_LENGTH])
        else:
            at = next(i for i, g in enumerate(genes) if i and not is_nerve(g) and kind_of(g[_KIND]) == 'eye')
            genes.insert(at + 1, wire(SOURCES[rng.choice(toward)[0]], 'turn', rng.uniform(FIRST_WEIGHT, 2 * FIRST_WEIGHT)))
    for organ in SENSE_ORGANS:
        if organ not in has or len(genes) >= MAX_GENES:
            continue
        if has & MOVERS:
            if _heeds(genes, organ):
                continue
            ends = rng.choice(_first_uses(genes, organ))
        elif organ in had or any(_is_wire(g) and SOURCES[_ends(g)[0]] in FEELS[organ] for g in genes[1:]):
            continue
        else:       # it can't act on what it feels, but its young might
            ends = FIRST_HEARING[-1] if organ == 'ear' else (rng.choice(FEELS[organ]), 'mood')
        new = wire(*ends, rng.choice((-1, 1)) * rng.uniform(FAINT, FIRST_WEIGHT))
        at = next(i for i, g in enumerate(genes) if i and not is_nerve(g) and kind_of(g[_KIND]) == organ)
        genes.insert(at + 1, new)       # next to the organ, so the two tend to be copied together


def _has_two_sided_nose(genes):
    return on_both_sides([p for p in grow(join(genes)) if p.kind == 'antenna'])


def _first_uses(genes, organ):
    """The wires that a sense organ may start with, as (sense, target)."""
    if organ == 'antenna':
        return FIRST_SCENTING if _has_two_sided_nose(genes) else FIRST_SNIFFING
    return {'eye': FIRST_STEERING, 'ear': FIRST_HEARING, 'whisker': FIRST_FEELING}[organ]


def _heeds(genes, organ):
    """Whether wires from its genes lead from what the organ feels to how it moves, be it by way of neurons.

    Wires too faint to matter don't count, nor does the innate one from smell to mood, which other wires often drown out.
    """
    reached = {SOURCES.index(sense) for sense in FEELS[organ]}
    if organ == 'antenna' and not _has_two_sided_nose(genes):
        reached.discard(SOURCES.index('smell side'))        # one antenna never feels this
    slots = _slots(genes)
    wires = [_ends(g) for g in genes[1:] if _is_wire(g) and abs(g[_LENGTH] - 0.5) * 2 * MAX_WEIGHT >= FAINT * 0.999]
    onward = True
    while onward:
        ends = {target for source, target in wires if source in reached}
        if ends & {*_MOVES, len(ACTIONS)}:      # mood moves it too
            return True
        onward = {len(SENSES) + t - len(ACTIONS) for t in ends if t - len(ACTIONS) in slots} - reached
        reached |= onward
    return False


def _usable(genes):
    """(sources, targets) for a wire that could do something in this body, as indexes."""
    organs, neurons = _organs(genes), sorted(_slots(genes))
    useless = {sense for organ, senses in FEELS.items() if organ not in organs for sense in senses}
    sources = [i for i, name in enumerate(SENSES) if name not in useless] + [len(SENSES) + n for n in neurons]
    return sources, [*(_BITES if 'mouth' in organs and organs & MOVERS else ()), *((*_MOVES, *_CARES) if organs & MOVERS else ()), *(_VOICE if 'ear' in organs else ()),
                     *(len(ACTIONS) + n for n in neurons)]


def _sprout(genes, rng):
    """Join two things by a wire too weak to do much harm. This is how simple nerves get their first wires."""
    if len(genes) >= MAX_GENES or not _organs(genes) & MOVERS:
        return      # nothing that can't move has any use for it
    sources, targets = _usable(genes)
    genes.append(wire(SOURCES[rng.choice(sources)], TARGETS[rng.choice(targets)], rng.uniform(-FIRST_WEIGHT, FIRST_WEIGHT)))


def _make_sense(before, genes, rng):
    """Replug most new wires that would join up with nothing in this body."""
    old = {_ends(g) for g in before[1:] if _is_wire(g)}
    fresh = [g for g in genes[1:] if _is_wire(g) and _ends(g) not in old]
    if not fresh:
        return
    organs = _organs(genes)
    sources, targets = _usable(genes)
    dead = set(range(len(ACTIONS), len(TARGETS))) - set(targets)
    if not organs & MOVERS:
        dead |= set(_MOVES)
    if 'mouth' not in organs:
        dead |= set(_BITES)
    for g in fresh:
        source, target = _ends(g)
        if (source not in sources or target in dead) and rng.random() < SENSIBLE:
            if source not in sources:
                g[_ATTACH] = _aim(rng.choice(sources), SOURCES)
            if target in dead:
                g[_POSITION] = _aim(rng.choice(targets), TARGETS)


def _split_wire(genes, rng):
    """Put a new neuron in the middle of a wire. It passes on nearly what the wire did, so little changes at first."""
    neurons = _slots(genes)
    free = [slot for slot in range(SLOTS) if slot not in neurons]
    wires = [i for i, g in enumerate(genes) if i and _is_wire(g)
             and all(end < 0 or end in neurons
                     for end in (_ends(g)[0] - len(SENSES), _ends(g)[1] - len(ACTIONS)))]
    if not free or not wires or len(genes) + 2 > MAX_GENES:
        return
    at = rng.choice(wires)
    source, target = _ends(genes[at])
    first, last = source - len(SENSES), target - len(ACTIONS)
    # Between the two in firing order if there's room, so that the signal isn't held up.
    prompt = [slot for slot in free if slot > first and (last < 0 or slot < last)]
    name = NEURONS[rng.choice(prompt or free)]
    onward = list(genes[at])
    onward[_ATTACH] = _aim(SOURCES.index(name), SOURCES)
    genes[at:at + 1] = [neuron(name), wire(SOURCES[source], name, 1.0), onward]


class NervousSystem:
    def __init__(self, dna, innate=True):
        """Leave out the innate part to test what the genes do alone."""
        genes = nerve_genes(dna)
        self.cost = len(genes)
        self.neurons = {0: (0.0, 'smooth')} if innate else {}   # slot -> (bias, activation name); a later gene replaces an earlier one
        for g in genes:
            if g[_KIND] < NEURON_BELOW:
                self.neurons[_choose(g[_POSITION], NEURONS)] = (
                    (g[_LENGTH] - 0.5) * 2 * MAX_BIAS, list(ACTIVATIONS)[_choose(g[_WIDTH], ACTIVATIONS)])

        self.grown = []     # (source, target, weight) from genes, only those whose ends exist
        for g in genes:
            if g[_KIND] >= NEURON_BELOW:
                source, target = _choose(g[_ATTACH], SOURCES), _choose(g[_POSITION], TARGETS)
                if self._exists(source - len(SENSES)) and self._exists(target - len(ACTIONS)):
                    self.grown.append((source, target, (g[_LENGTH] - 0.5) * 2 * MAX_WEIGHT))

        self.bites = any(t in _BITES for _, t, _ in self.grown)     # whether genes control the mouth
        habit = [(SENSES.index('taste'), _BITES[0], BITE_HABIT)] if innate and self.bites and BITE_HABIT else []
        self.touches = self.bites or any(s in _TOUCHES for s, _, _ in self.grown)      # and whether it heeds what it touches
        self.wires = [*(INNATE if innate else ()), *habit, *self.grown]

        # Everything needed to fire, in firing order: neurons by slot.
        self._plan = [(slot, bias, ACTIVATIONS[name],
                       [(s, w) for s, t, w in self.wires if t == slot + len(ACTIONS)])
                      for slot, (bias, name) in sorted(self.neurons.items())]
        self._outputs = [(s, t, w) for s, t, w in self.wires if t < len(ACTIONS)]
        self.steers = any(t in _MOVES for _, t, _ in self.grown)    # and whether they move it
        self.state = [0.0] * SLOTS

    def _exists(self, slot):
        return slot < 0 or slot in self.neurons

    @staticmethod
    def reflex(gaining, pain, choking):
        """(go, tumble) as `think` would have them with only the innate wiring, and nothing smelled."""
        mood = math.tanh(FROM_GAIN * gaining - FROM_HARM * (pain + choking))
        return NervousSystem.innate_go(mood), min(max(RESTLESS - mood, 0.0), 1.0)

    @staticmethod
    def innate_go(mood):
        return min(max(INNATE_GO - REST * mood, 0.0), 1.0)

    def think(self, senses):
        """Turn senses (in SENSES order) into actions (in ACTIONS order).

        Turn is -1 to 1, and go and tumble are 0 to 1. The rest are yes or no, and no without a wire.
        """
        values = senses + self.state
        for slot, bias, activation, inputs in self._plan:
            values[len(SENSES) + slot] = activation(bias + sum(values[s] * w for s, w in inputs))
        self.state = values[len(SENSES):]
        totals = [0.0] * len(ACTIONS)
        for source, target, weight in self._outputs:
            totals[target] += values[source] * weight
        turn, go, *choices, tumble = totals
        return (math.tanh(turn), min(max(go, 0.0), 1.0), *(choice > 0 for choice in choices),
                min(max(tumble, 0.0), 1.0))
