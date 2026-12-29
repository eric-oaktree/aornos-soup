//! Nervous systems: a small neural network, part of it innate and the rest grown from DNA.
//!
//! Everything is born with one neuron, "mood", which says whether things are getting better or worse, and one habit: carry on gently while
//! they get better, and hurry and tumble about when they don't. That is how bacteria find food, and needs no idea of where the food is.
//!
//! Two kinds of nerve gene build on that. A neuron gene adds a hidden neuron, with its own bias and activation, or retunes mood. A wire gene
//! connects a sense or neuron to a neuron or action, with a weight, and adds to whatever is wired there already.
//!
//! Neurons sit in numbered slots and fire in order. A wire to a later slot acts at once, and one to the same or an earlier slot
//! arrives on the next tick, which is how memory forms. `inherit` makes a child's DNA, and keeps its nerves in step with its body.
use crate::body::{grow, kind_of, on_both_sides, Kind, Kinds};
use crate::chance::Chance;
use crate::genome::{is_nerve, mutability, mutate, Dna, Gene, ATTACH, FIELDS, KIND, LENGTH, POSITION, WIDTH};
use crate::maths::tanh;
use crate::place;
use crate::rules::Rules;

/// Related senses sit side by side, because small mutations move to a neighbor.
#[rustfmt::skip]
pub const SENSES: [&str; 40] = [
    "always",           // constantly 1, so a wire from it gives an action a bias
    "noise",            // random, different every tick
    "hunger",           // 0 full to 1 starving
    "pain",             // health lost recently
    "touch",            // 1 when touching a creature that isn't family
    "taste",            // how well I could eat what I'm touching, 0 to 1
    "bitter",           // how bitter it is, 0 to 1. Poison is, but so are bluffs
    "still near",       // nearest stranger that hasn't moved lately: closeness, 0 to 1
    "still side",       // and its direction: negative left, positive right, 0 ahead
    "moving near",      // nearest moving stranger
    "moving side",
    "moving size",      // -1 much smaller than me, 1 much bigger
    "family near",      // nearest creature of my own color
    "family side",
    "danger near",      // nearest poison bloom: closeness of its edge, 0 to 1, and 1 inside
    "danger side",      // and the direction of its middle
    "young near",       // my nearest young child: closeness, 0 to 1
    "young side",
    "young hungry",     // how hungry it is, 0 to 1
    "young hurt",       // 1 if any of my young was just bitten
    "attacker side",    // direction of whatever last bit me or my young
    "parent near",      // my parent, while I am young
    "parent side",
    "smell",            // strength of scent, 0 to 1, or below 0 if it is foul
    "smell change",     // whether it is getting stronger or weaker
    "smell side",       // where most of it comes from, for antennae on both sides
    "sound near",       // loudest stranger I can hear, moving or making a noise: closeness, 0 to 1
    "sound side",
    "alarm",            // how loudly my family is calling, 0 to 1
    "echo near",        // nearest animal, alive or dead, if I clicked last tick. Hiding and stillness don't help it
    "echo side",
    "daylight",         // 0 at midnight to 1 at noon
    "choking",          // 0 breathing well to 1 not at all
    "in water",         // depth here, 0 to 1
    "deeper ahead",     // how much deeper the water is in front
    "shallower ahead",  // how much shallower
    "current",          // how fast the water flows here, 0 to 1
    "upstream side",    // and the direction it comes from
    "rock ahead",       // 1 if the ground in front is rock
    "gaining",          // whether food or light is coming in faster than it was, -1 to 1
];
/// A call warns the family, and tells everyone else where its owner is. A click listens for echoes, which everyone hears too.
pub const ACTIONS: [&str; 9] = ["turn", "go", "bite", "bite family", "feed young", "defend", "call", "click", "tumble"];
/// Neurons there can be. The first is mood, which everything is born with.
pub const SLOTS: usize = 21;
pub const SOURCES: usize = SENSES.len() + SLOTS;
pub const TARGETS: usize = ACTIONS.len() + SLOTS;

const fn sense(name: &str) -> usize {
    place(&SENSES, name)
}
const fn action(name: &str) -> usize {
    place(&ACTIONS, name)
}
const MOOD: usize = 0;
const TURN: usize = action("turn");
const GO: usize = action("go");
const TUMBLE: usize = action("tumble");
const BITE: usize = action("bite");
const TO_MOOD: usize = ACTIONS.len() + MOOD;
const MOVES: [usize; 3] = [TURN, GO, TUMBLE];
const VOICE: [usize; 2] = [action("call"), action("click")];
const CARES: [usize; 2] = [action("feed young"), action("defend")];
const BITES: [usize; 2] = [BITE, action("bite family")];
const TOUCHES: [usize; 3] = [sense("touch"), sense("taste"), sense("bitter")];
const MOVERS: Kinds = Kinds::of(&[Kind::Limb, Kind::Fin, Kind::Flagellum]);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Activation {
    Smooth,
    Ramp,
    Switch,
}
pub const ACTIVATIONS: [Activation; 3] = [Activation::Smooth, Activation::Ramp, Activation::Switch];

impl Activation {
    fn fire(self, v: f64) -> f64 {
        match self {
            Activation::Smooth => tanh(v),
            Activation::Ramp => v.clamp(0.0, 3.0),
            Activation::Switch => (v > 0.0) as u8 as f64,
        }
    }
}

/// What each sense organ feels. The other senses need no organ.
pub const FEELS: [(Kind, &[usize]); 5] = [
    (
        Kind::Eye,
        &[
            sense("still near"),
            sense("still side"),
            sense("moving near"),
            sense("moving side"),
            sense("moving size"),
            sense("family near"),
            sense("family side"),
            sense("danger near"),
            sense("danger side"),
        ],
    ),
    (Kind::Antenna, &[sense("smell"), sense("smell change"), sense("smell side")]),
    (Kind::Whisker, &[sense("current"), sense("upstream side")]),
    (Kind::Ear, &[sense("sound near"), sense("sound side"), sense("alarm"), sense("echo near"), sense("echo side")]),
    (Kind::Mouth, &TOUCHES),
];
/// These are always plugged in. A mouth has its own reflex.
const SENSE_ORGANS: [Kind; 4] = [Kind::Eye, Kind::Antenna, Kind::Ear, Kind::Whisker];

type Ends = (usize, usize);

/// An eye's first wire turns its owner toward what it sees or away, as the first light-sensing cells steered simple swimmers.
const FIRST_STEERING: [Ends; 3] = [(sense("still side"), TURN), (sense("moving side"), TURN), (sense("danger side"), TURN)];
/// Most of what an ear feels is silent until something calls or clicks.
const FIRST_HEARING: [Ends; 4] =
    [(sense("sound side"), TURN), (sense("sound near"), GO), (sense("sound near"), TUMBLE), (sense("sound near"), TO_MOOD)];
/// Up or down the current, or pushing harder or less where that is strong.
const FIRST_FEELING: [Ends; 2] = [(sense("upstream side"), TURN), (sense("current"), GO)];
/// A nose on both sides turns its owner toward a smell or away.
const FIRST_SCENTING: [Ends; 1] = [(sense("smell side"), TURN)];
/// One antenna can't tell where a smell is, but can have its owner turn about, circle or slow down.
const FIRST_SNIFFING: [Ends; 3] = [(sense("smell change"), TUMBLE), (sense("smell"), TURN), (sense("smell"), GO)];

/// The wires that a sense organ may start with.
fn first_uses(organ: Kind, two_sided_nose: bool) -> &'static [Ends] {
    match organ {
        Kind::Eye => &FIRST_STEERING,
        Kind::Ear => &FIRST_HEARING,
        Kind::Whisker => &FIRST_FEELING,
        Kind::Antenna if two_sided_nose => &FIRST_SCENTING,
        Kind::Antenna => &FIRST_SNIFFING,
        _ => unreachable!("not a sense organ"),
    }
}

/// What everything is born with: carry on gently while things get better, and hurry and tumble about when they don't.
fn innate(rules: &Rules) -> [(usize, usize, f64); 8] {
    let r = &rules.nerves;
    [
        (sense("gaining"), TO_MOOD, r.from_gain),
        (sense("smell change"), TO_MOOD, r.from_smell),
        (sense("pain"), TO_MOOD, -r.from_harm),
        (sense("choking"), TO_MOOD, -r.from_harm),
        (sense("always"), GO, r.innate_go),
        (SENSES.len() + MOOD, GO, -r.rest),
        (sense("always"), TUMBLE, r.restless),
        (SENSES.len() + MOOD, TUMBLE, -1.0),
    ]
}

fn pick(value: f64, options: usize) -> usize {
    (value * options as f64) as usize
}

fn aim(index: usize, options: usize) -> f64 {
    (index as f64 + 0.5) / options as f64
}

const ORDINARY: Gene = [0.5; FIELDS.len()];

/// A gene for a neuron with no bias.
fn neuron(slot: usize) -> Gene {
    let mut g = ORDINARY;
    g[KIND] = 0.014;
    g[POSITION] = aim(slot, SLOTS);
    g[WIDTH] = aim(0, ACTIVATIONS.len());
    g
}

fn wire((source, target): Ends, weight: f64, rules: &Rules) -> Gene {
    let mut g = ORDINARY;
    g[KIND] = 0.055;
    g[ATTACH] = aim(source, SOURCES);
    g[POSITION] = aim(target, TARGETS);
    g[LENGTH] = weight / rules.nerves.max_weight / 2.0 + 0.5;
    g
}

fn ends(g: &Gene) -> Ends {
    (pick(g[ATTACH], SOURCES), pick(g[POSITION], TARGETS))
}

fn is_wire(g: &Gene, rules: &Rules) -> bool {
    is_nerve(g, rules) && g[KIND] >= rules.nerves.neuron_below
}

fn weight(g: &Gene, rules: &Rules) -> f64 {
    (g[LENGTH] - 0.5) * 2.0 * rules.nerves.max_weight
}

/// What a nerve gene does, for matching it with another: which neuron it is, or what it joins to what.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Token {
    Neuron(usize),
    Wire(usize, usize),
}

pub fn token(g: &Gene, rules: &Rules) -> Token {
    if g[KIND] < rules.nerves.neuron_below {
        Token::Neuron(pick(g[POSITION], SLOTS))
    } else {
        Token::Wire(ends(g).0, ends(g).1)
    }
}

/// The neurons there are, mood included, as a set of bits.
fn slots(genes: &[Gene], rules: &Rules) -> u32 {
    genes.iter().skip(1).filter(|g| g[KIND] < rules.nerves.neuron_below).fold(1, |set, g| set | 1 << pick(g[POSITION], SLOTS))
}

fn organs(genes: &[Gene], rules: &Rules) -> Kinds {
    Kinds(genes.iter().skip(1).filter_map(|g| kind_of(g, rules)).fold(0, |set, kind| set | 1 << kind as u32))
}

/// Where the first gene is that makes this organ.
fn first_of(organ: Kind, genes: &[Gene], rules: &Rules) -> usize {
    let found = genes.iter().skip(1).position(|g| kind_of(g, rules) == Some(organ));
    1 + found.expect("the body has this organ")
}

/// (sources, targets) for a wire that could do something in this body.
fn usable(genes: &[Gene], rules: &Rules) -> (Vec<usize>, Vec<usize>) {
    let (organs, neurons) = (organs(genes, rules), slots(genes, rules));
    let neurons = || (0..SLOTS).filter(move |n| neurons & 1 << n != 0);
    let useless = |s: &usize| FEELS.iter().any(|(organ, senses)| !organs.has(*organ) && senses.contains(s));
    let sources = (0..SENSES.len()).filter(|s| !useless(s)).chain(neurons().map(|n| SENSES.len() + n)).collect();
    let (moves, mut targets) = (organs.any(MOVERS), vec![]);
    if moves && organs.has(Kind::Mouth) {
        targets.extend(BITES);
    }
    if moves {
        targets.extend(MOVES);
        targets.extend(CARES);
    }
    if organs.has(Kind::Ear) {
        targets.extend(VOICE);
    }
    targets.extend(neurons().map(|n| ACTIONS.len() + n));
    (sources, targets)
}

/// DNA for a child: mutated, with its nerves kept in step with its body. If its parents are `stressed`, at least one thing about its
/// nerves is sure to be different.
pub fn inherit(dna: &[Gene], rate: f64, stressed: bool, rules: &Rules, rng: &mut impl Chance) -> Dna {
    let r = &rules.nerves;
    let mut genes = mutate(dna, rate, rules, rng);
    make_sense(dna, &mut genes, rules, rng);
    let rate = rate * mutability(dna);
    let mut root = true;
    genes.retain(|g| std::mem::take(&mut root) || !is_nerve(g, rules) || rng.unit() >= r.wither_rate * rate);
    if rng.unit() < r.sprout_rate * rate {
        sprout(&mut genes, rules, rng);
    }
    if rng.unit() < r.split_rate * rate {
        split_wire(&mut genes, rules, rng);
    }
    if stressed {
        rewire(&mut genes, rules, rng);
    }
    plug_in(dna, &mut genes, rules, rng); // last, so that nothing above can leave a sense without a wire
    genes
}

/// The same DNA with a few weak wires of its own, so that no two of the first creatures behave alike.
pub fn first_wires(dna: &[Gene], count: usize, rules: &Rules, rng: &mut impl Chance) -> Dna {
    let mut genes = dna.to_vec();
    (0..count).for_each(|_| sprout(&mut genes, rules, rng));
    genes
}

fn full(genes: &[Gene], rules: &Rules) -> bool {
    genes.len() >= rules.genome.max_genes as usize
}

/// Change one thing about its nerves: a new wire, or an old one that is lost, replugged, or given another weight.
fn rewire(genes: &mut Dna, rules: &Rules, rng: &mut impl Chance) {
    if !organs(genes, rules).any(MOVERS) {
        return; // nerves are no use to it
    }
    let wires: Vec<usize> = (1..genes.len()).filter(|i| is_wire(&genes[*i], rules)).collect();
    if wires.is_empty() || !full(genes, rules) && rng.unit() < 0.5 {
        sprout(genes, rules, rng);
        return;
    }
    let at = rng.choose(&wires);
    let (source, target) = ends(&genes[at]);
    let (mut sources, mut targets) = usable(genes, rules);
    match rng.below(4) {
        0 => {
            genes.remove(at);
        }
        1 => {
            sources.retain(|s| *s != source);
            genes[at][ATTACH] = aim(rng.choose(&sources), SOURCES);
        }
        2 => {
            targets.retain(|t| *t != target);
            genes[at][POSITION] = aim(rng.choose(&targets), TARGETS);
        }
        _ => genes[at][LENGTH] = rng.unit(),
    }
}

/// See that every eye, antenna, ear and whisker of what can move has some say in how it moves, for better or worse.
///
/// An organ with no such wire gets a weak one. Which way it pulls is left to chance, so nothing is born knowing whether to go toward
/// what it feels or away.
fn plug_in(before: &[Gene], genes: &mut Dna, rules: &Rules, rng: &mut impl Chance) {
    let r = &rules.nerves;
    let (had, has) = (organs(before, rules), organs(genes, rules));
    let moves = has.any(MOVERS);
    let hunts = |set: Kinds| set.has(Kind::Eye) && set.has(Kind::Mouth);
    if hunts(has) && !hunts(had) && moves && !full(genes, rules) && rng.unit() < r.jaws_steer {
        let toward = [sense("still side"), sense("moving side")];
        let mut steers = false;
        for g in genes.iter_mut().skip(1).filter(|g| is_wire(g, rules) && ends(g).1 == TURN && toward.contains(&ends(g).0)) {
            g[LENGTH] = g[LENGTH].max(1.0 - g[LENGTH]); // what turned it away from food now turns it toward some
            steers = true;
        }
        if !steers {
            let at = first_of(Kind::Eye, genes, rules);
            let source = rng.choose(&toward);
            genes.insert(at + 1, wire((source, TURN), rng.between(r.first_weight, 2.0 * r.first_weight), rules));
        }
    }
    for organ in SENSE_ORGANS {
        if !has.has(organ) || full(genes, rules) {
            continue;
        }
        let feels = FEELS.iter().find(|(kind, _)| *kind == organ).expect("every sense organ feels something").1;
        let joins = if moves {
            let two_sided = organ == Kind::Antenna && on_both_sides(grow(genes, rules).iter().filter(|p| p.kind == organ));
            if heeds(genes, organ, feels, two_sided, rules) {
                continue;
            }
            rng.choose(first_uses(organ, two_sided))
        } else if had.has(organ) || genes.iter().skip(1).any(|g| is_wire(g, rules) && feels.contains(&ends(g).0)) {
            continue;
        } else if organ == Kind::Ear {
            (sense("sound near"), TO_MOOD) // it can't act on what it feels, but its young might
        } else {
            (rng.choose(feels), TO_MOOD)
        };
        let way = rng.choose(&[-1.0, 1.0]);
        let new = wire(joins, way * rng.between(r.faint, r.first_weight), rules);
        let at = first_of(organ, genes, rules);
        genes.insert(at + 1, new); // next to the organ, so the two tend to be copied together
    }
}

/// Whether wires from its genes lead from what the organ feels to how it moves, be it by way of neurons. Wires too faint to matter
/// don't count, nor does the innate one from smell to mood, which other wires often drown out.
fn heeds(genes: &[Gene], organ: Kind, feels: &[usize], two_sided_nose: bool, rules: &Rules) -> bool {
    let mut reached = feels.iter().fold(0u64, |set, s| set | 1 << s);
    if organ == Kind::Antenna && !two_sided_nose {
        reached &= !(1 << sense("smell side")); // one antenna never feels this
    }
    let neurons = slots(genes, rules);
    let strong = |g: &&Gene| is_wire(g, rules) && weight(g, rules).abs() >= rules.nerves.faint * 0.999;
    let wires: Vec<Ends> = genes.iter().skip(1).filter(strong).map(ends).collect();
    loop {
        let mut onward = reached;
        for (_, target) in wires.iter().filter(|(source, _)| reached & 1 << source != 0) {
            if MOVES.contains(target) || *target == TO_MOOD {
                return true; // mood moves it too
            }
            if *target >= ACTIONS.len() && neurons & 1 << (target - ACTIONS.len()) != 0 {
                onward |= 1 << (SENSES.len() + target - ACTIONS.len());
            }
        }
        if onward == reached {
            return false;
        }
        reached = onward;
    }
}

/// Join two things by a wire too weak to do much harm. This is how simple nerves get their first wires.
fn sprout(genes: &mut Dna, rules: &Rules, rng: &mut impl Chance) {
    if full(genes, rules) || !organs(genes, rules).any(MOVERS) {
        return; // nothing that can't move has any use for it
    }
    let (sources, targets) = usable(genes, rules);
    let joins = (rng.choose(&sources), rng.choose(&targets));
    let most = rules.nerves.first_weight;
    genes.push(wire(joins, rng.between(-most, most), rules));
}

/// Replug most new wires that would join up with nothing in this body.
fn make_sense(before: &[Gene], genes: &mut Dna, rules: &Rules, rng: &mut impl Chance) {
    let old: Vec<Ends> = before.iter().skip(1).filter(|g| is_wire(g, rules)).map(ends).collect();
    let fresh: Vec<usize> = (1..genes.len()).filter(|i| is_wire(&genes[*i], rules) && !old.contains(&ends(&genes[*i]))).collect();
    if fresh.is_empty() {
        return;
    }
    let organs = organs(genes, rules);
    let (sources, targets) = usable(genes, rules);
    let dead = |target: usize| {
        target >= ACTIONS.len() && !targets.contains(&target)
            || !organs.any(MOVERS) && MOVES.contains(&target)
            || !organs.has(Kind::Mouth) && BITES.contains(&target)
    };
    for i in fresh {
        let (source, target) = ends(&genes[i]);
        let unfelt = !sources.contains(&source);
        if (unfelt || dead(target)) && rng.unit() < rules.nerves.sensible {
            if unfelt {
                genes[i][ATTACH] = aim(rng.choose(&sources), SOURCES);
            }
            if dead(target) {
                genes[i][POSITION] = aim(rng.choose(&targets), TARGETS);
            }
        }
    }
}

/// Put a new neuron in the middle of a wire. It passes on nearly what the wire did, so little changes at first.
fn split_wire(genes: &mut Dna, rules: &Rules, rng: &mut impl Chance) {
    let neurons = slots(genes, rules);
    let exists = |end: usize, others: usize| end < others || neurons & 1 << (end - others) != 0;
    let joined = |g: &Gene| exists(ends(g).0, SENSES.len()) && exists(ends(g).1, ACTIONS.len());
    let free: Vec<usize> = (0..SLOTS).filter(|slot| neurons & 1 << slot == 0).collect();
    let wires: Vec<usize> = (1..genes.len()).filter(|i| is_wire(&genes[*i], rules) && joined(&genes[*i])).collect();
    if free.is_empty() || wires.is_empty() || genes.len() + 2 > rules.genome.max_genes as usize {
        return;
    }
    let at = rng.choose(&wires);
    let (source, target) = ends(&genes[at]);
    // Between the two in firing order if there's room, so that the signal isn't held up.
    let after = |slot: usize| source < SENSES.len() || slot > source - SENSES.len();
    let before = |slot: usize| target < ACTIONS.len() || slot < target - ACTIONS.len();
    let prompt: Vec<usize> = free.iter().copied().filter(|slot| after(*slot) && before(*slot)).collect();
    let slot = rng.choose(if prompt.is_empty() { &free } else { &prompt });
    let mut onward = genes[at];
    onward[ATTACH] = aim(SENSES.len() + slot, SOURCES);
    genes.splice(at..=at, [neuron(slot), wire((source, ACTIONS.len() + slot), 1.0, rules), onward]);
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Neuron {
    pub slot: usize,
    pub bias: f64,
    pub activation: Activation,
    /// Where its inputs end in `Nerves::inputs`. They begin where those of the one before end.
    inputs_to: usize,
}

/// What a brain decides. Turn is -1 to 1, and go and tumble are 0 to 1.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Decision {
    pub turn: f64,
    pub go: f64,
    pub bite: bool,
    pub bite_family: bool,
    pub feed_young: bool,
    pub defend: bool,
    pub call: bool,
    pub click: bool,
    pub tumble: f64,
}

/// The neurons' output on the last tick. This is all that a brain remembers.
pub type Memory = [f64; SLOTS];

/// A nervous system. What it remembers is kept apart, as this never changes.
#[derive(Clone, Debug, PartialEq)]
pub struct Nerves {
    /// How many genes it takes.
    pub cost: usize,
    /// By slot, which is also the order they fire in.
    pub neurons: Vec<Neuron>,
    /// (source, target, weight): innate ones, then those from genes whose ends exist.
    pub wires: Vec<(usize, usize, f64)>,
    /// Whether any wires came from genes, and how many, which are the last ones.
    pub grown: bool,
    pub own: usize,
    /// Whether those control the mouth, heed what it touches, and move it.
    pub bites: bool,
    pub touches: bool,
    pub steers: bool,
    /// The source and weight of each wire to a neuron, in the order they are needed.
    inputs: Vec<(usize, f64)>,
    outputs: Vec<(usize, usize, f64)>,
}

impl Nerves {
    pub fn new(dna: &[Gene], rules: &Rules) -> Self {
        let genes = || dna.iter().skip(1).filter(|g| is_nerve(g, rules));
        let mut found = [None; SLOTS];
        found[MOOD] = Some((0.0, Activation::Smooth));
        for g in genes().filter(|g| !is_wire(g, rules)) {
            let bias = (g[LENGTH] - 0.5) * 2.0 * rules.nerves.max_bias;
            found[pick(g[POSITION], SLOTS)] = Some((bias, ACTIVATIONS[pick(g[WIDTH], ACTIVATIONS.len())]));
        }
        let exists = |end: usize, others: usize| end < others || found[end - others].is_some();
        let grown: Vec<_> = genes()
            .filter(|g| is_wire(g, rules) && exists(ends(g).0, SENSES.len()) && exists(ends(g).1, ACTIONS.len()))
            .map(|g| (ends(g).0, ends(g).1, weight(g, rules)))
            .collect();

        let bites = grown.iter().any(|w| BITES.contains(&w.1));
        let mut wires = innate(rules).to_vec();
        if bites && rules.nerves.bite_habit != 0.0 {
            // A mouth bites whatever tastes good. Genes that reach it adjust this habit instead of replacing it.
            wires.push((sense("taste"), BITE, rules.nerves.bite_habit));
        }
        wires.extend(&grown);

        let (mut neurons, mut inputs) = (vec![], vec![]);
        for (slot, (bias, activation)) in found.iter().enumerate().filter_map(|(slot, n)| n.map(|n| (slot, n))) {
            inputs.extend(wires.iter().filter(|w| w.1 == slot + ACTIONS.len()).map(|w| (w.0, w.2)));
            neurons.push(Neuron { slot, bias, activation, inputs_to: inputs.len() });
        }
        Nerves {
            cost: genes().count(),
            neurons,
            outputs: wires.iter().copied().filter(|w| w.1 < ACTIONS.len()).collect(),
            grown: !grown.is_empty(),
            own: grown.len(),
            bites,
            touches: bites || grown.iter().any(|w| TOUCHES.contains(&w.0)),
            steers: grown.iter().any(|w| MOVES.contains(&w.1)),
            wires,
            inputs,
        }
    }

    /// Turn senses, in `SENSES` order, into a decision.
    pub fn think(&self, senses: &[f64; SENSES.len()], memory: &mut Memory) -> Decision {
        let mut values = [0.0; SOURCES];
        values[..SENSES.len()].copy_from_slice(senses);
        values[SENSES.len()..].copy_from_slice(memory);
        let mut from = 0;
        for n in &self.neurons {
            let total: f64 = self.inputs[from..n.inputs_to].iter().map(|(source, weight)| values[*source] * weight).sum();
            values[SENSES.len() + n.slot] = n.activation.fire(n.bias + total);
            from = n.inputs_to;
        }
        memory.copy_from_slice(&values[SENSES.len()..]);
        let mut totals = [0.0; ACTIONS.len()];
        self.outputs.iter().for_each(|(source, target, weight)| totals[*target] += values[*source] * weight);
        let [turn, go, bite, bite_family, feed_young, defend, call, click, tumble] = totals;
        Decision {
            turn: tanh(turn),
            go: go.clamp(0.0, 1.0),
            bite: bite > 0.0,
            bite_family: bite_family > 0.0,
            feed_young: feed_young > 0.0,
            defend: defend > 0.0,
            call: call > 0.0,
            click: click > 0.0,
            tumble: tumble.clamp(0.0, 1.0),
        }
    }
}

/// How hard limbs work with only the innate wiring, in this mood.
pub fn innate_go(mood: f64, rules: &Rules) -> f64 {
    (rules.nerves.innate_go - rules.nerves.rest * mood).clamp(0.0, 1.0)
}

/// (go, tumble) as `think` would have them with only the innate wiring, and nothing smelled.
pub fn reflex(gaining: f64, pain: f64, choking: f64, rules: &Rules) -> (f64, f64) {
    let r = &rules.nerves;
    let mood = tanh(r.from_gain * gaining - r.from_harm * (pain + choking));
    (innate_go(mood, rules), (r.restless - mood).clamp(0.0, 1.0))
}
