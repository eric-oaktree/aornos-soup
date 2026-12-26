"""Brains: a small neural network grown from the same DNA as the body.

Two kinds of nerve gene build it. A neuron gene adds one hidden neuron, with its own
bias and activation. A wire gene connects a sense or neuron to a neuron or action,
with a weight. So DNA sets every number in the network and its shape too.

Neurons sit in numbered slots and fire in order. A wire to a later slot acts at once,
which is how layers form; a wire to the same or an earlier slot arrives on the next
tick, which is how memory forms. A creature with no wires does nothing at all.
"""
import math

from body import is_nerve
from genome import FIELDS, split

# Related senses sit side by side, because small mutations move to a neighbour.
SENSES = (
    'always',           # constantly 1, so a wire from it gives an action a bias
    'noise',            # random, different every tick
    'hunger',           # 0 full to 1 starving
    'pain',             # health lost recently
    'touch',            # 1 when touching a creature that isn't family
    'taste',            # how well I could digest what I'm touching, 0 to 1
    'still near',       # nearest stranger that hasn't moved lately: closeness, 0 to 1
    'still side',       # and its direction: negative left, positive right, 0 ahead
    'moving near',      # nearest moving stranger
    'moving side',
    'moving size',      # -1 much smaller than me, 1 much bigger
    'family near',      # nearest creature of my own color
    'family side',
    'young near',       # my nearest young child: closeness, 0 to 1
    'young side',
    'young hungry',     # how hungry it is, 0 to 1
    'young hurt',       # 1 if any of my young was just bitten
    'attacker side',    # direction of whatever last bit me or my young
    'parent near',      # my parent, while I am young
    'parent side',
    'smell',            # strength of scent, 0 to 1
    'smell change',     # whether it is getting stronger or weaker
    'choking',          # 0 breathing well to 1 not at all
    'in water',         # depth here, 0 to 1
    'deeper ahead',     # how much deeper the water is in front
    'shallower ahead',  # how much shallower
    'rock ahead',       # 1 if the ground in front is rock
)
ACTIONS = ('turn', 'go', 'bite', 'bite family', 'feed young', 'defend')
SLOTS = 6               # most hidden neurons a brain can have
NEURONS = tuple(f'neuron {i + 1}' for i in range(SLOTS))
SOURCES = SENSES + NEURONS
TARGETS = ACTIONS + NEURONS
_GO = ACTIONS.index('go')
_BITES = (ACTIONS.index('bite'), ACTIONS.index('bite family'))

ACTIVATIONS = {
    'smooth': math.tanh,
    'ramp': lambda v: min(max(v, 0.0), 3.0),
    'switch': lambda v: 1.0 if v > 0 else 0.0,
}
MAX_WEIGHT = 4.0
MAX_BIAS = 2.0
NEURON_BELOW = 1 / 36   # the bottom third of the nerve range makes neurons, the rest wires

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


class Brain:
    def __init__(self, dna):
        genes = nerve_genes(dna)
        self.cost = len(genes)
        self.neurons = {}   # slot -> (bias, activation name); a later gene replaces an earlier one
        for g in genes:
            if g[_KIND] < NEURON_BELOW:
                self.neurons[_choose(g[_POSITION], NEURONS)] = (
                    (g[_LENGTH] - 0.5) * 2 * MAX_BIAS, list(ACTIVATIONS)[_choose(g[_WIDTH], ACTIVATIONS)])

        self.wires = []     # (source, target, weight), only those whose ends exist
        for g in genes:
            if g[_KIND] >= NEURON_BELOW:
                source, target = _choose(g[_ATTACH], SOURCES), _choose(g[_POSITION], TARGETS)
                if self._exists(source - len(SENSES)) and self._exists(target - len(ACTIONS)):
                    self.wires.append((source, target, (g[_LENGTH] - 0.5) * 2 * MAX_WEIGHT))

        # Everything needed to fire, in firing order: neurons by slot.
        self._plan = [(slot, bias, ACTIVATIONS[name],
                       [(s, w) for s, t, w in self.wires if t == slot + len(ACTIONS)])
                      for slot, (bias, name) in sorted(self.neurons.items())]
        self._outputs = [(s, t, w) for s, t, w in self.wires if t < len(ACTIONS)]
        self.bites = any(t in _BITES for _, t, _ in self.wires)     # whether it controls the mouth
        self.goes = any(t == _GO for _, t, _ in self.wires)         # and whether it controls the limbs
        self.state = [0.0] * SLOTS

    def _exists(self, slot):
        return slot < 0 or slot in self.neurons

    def think(self, senses):
        """Turn senses (in SENSES order) into actions (in ACTIONS order).

        Turn is -1 to 1 and go is 0 to 1. The rest are yes or no, and no without a wire.
        """
        values = senses + self.state
        for slot, bias, activation, inputs in self._plan:
            values[len(SENSES) + slot] = activation(bias + sum(values[s] * w for s, w in inputs))
        self.state = values[len(SENSES):]
        totals = [0.0] * len(ACTIONS)
        for source, target, weight in self._outputs:
            totals[target] += values[source] * weight
        turn, go, *choices = totals
        return (math.tanh(turn), min(max(go, 0.0), 1.0), *(choice > 0 for choice in choices))
