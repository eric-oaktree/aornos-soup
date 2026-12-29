//! Growing a body from DNA, and working out what it can do.
//!
//! The first gene is always the root trunk, which points forward along x. Each later one attaches to a trunk or limb made by
//! an earlier gene, and grows on every copy of it.
use crate::genome::{is_metabolism, is_nerve, place, Gene, ANGLE, ATTACH, HUE, LENGTH, MIRROR, POSITION, REPEAT, WIDTH};
use crate::maths::{cos, degrees, pow, sin, TAU};
use crate::metabolism::Traits;
use crate::partmap::{development, part_at};
use crate::rules::Rules;
use serde::Serialize;
use std::ops::Range;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u8)]
#[rustfmt::skip]
pub enum Kind {
    Trunk, Limb, Spike, Mouth, Eye, Armor, Leaf, Antenna, Fin, Claw, Gill, Root, Wood, Scales, Gland, Flagellum, Ear, Filter, Whisker,
    Tentacle, Threads, Fruit, Holdfast,
}
use Kind::*;

#[rustfmt::skip]
pub const KINDS: [&str; 23] = [
    "trunk", "limb", "spike", "mouth", "eye", "armor", "leaf", "antenna", "fin", "claw", "gill", "root", "wood", "scales", "gland",
    "flagellum", "ear", "filter", "whisker", "tentacle", "threads", "fruit", "holdfast",
];
/// What parts do besides their main job, much worse than the part that is made for it: water from damp soil or dew, goodness from the silt,
/// broth, armor, spikes when biting and when bitten, scales, water kept, and currents felt.
pub const SIDES: [&str; 9] = ["drinks", "feeds", "strains", "guards", "scratches", "pricks", "seals", "stores", "feels"];
const DRINKS: usize = 0;
const FEEDS: usize = 1;
const STRAINS: usize = 2;
const GUARDS: usize = 3;
const SCRATCHES: usize = 4;
const PRICKS: usize = 5;
const SEALS: usize = 6;
const STORES: usize = 7;
const FEELS: usize = 8;
#[rustfmt::skip]
const ALL: [Kind; KINDS.len()] = [
    Trunk, Limb, Spike, Mouth, Eye, Armor, Leaf, Antenna, Fin, Claw, Gill, Root, Wood, Scales, Gland, Flagellum, Ear, Filter, Whisker,
    Tentacle, Threads, Fruit, Holdfast,
];
/// What a gland makes goes by its color.
pub const SECRETIONS: [&str; 6] = ["lure", "mask", "antidote", "poison", "bitters", "stink"];
const LURE: usize = 0;
const MASK: usize = 1;
const ANTIDOTE: usize = 2;
const POISON: usize = 3;
const BITTERS: usize = 4;
const STINK: usize = 5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Marking {
    Spots,
    Speckles,
    Stripe,
    Bands,
    DarkTail,
}
pub const MARKINGS: [Option<Marking>; 6] =
    [Some(Marking::Spots), Some(Marking::Speckles), None, Some(Marking::Stripe), Some(Marking::Bands), Some(Marking::DarkTail)];

impl Marking {
    pub fn name(self) -> &'static str {
        ["spots", "speckles", "a stripe", "bands", "a dark tail end"][self as usize]
    }
    /// Whether it breaks up an outline. The others make it hard to tell where a creature is going.
    pub fn camouflages(self) -> bool {
        matches!(self, Marking::Spots | Marking::Speckles | Marking::DarkTail)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Part {
    pub kind: Kind,
    /// Where it joins its parent.
    pub x: f64,
    pub y: f64,
    /// In radians. 0 is forward.
    pub angle: f64,
    pub length: f64,
    pub width: f64,
    pub hue: f64,
    /// 1, or -1 for a mirror image, whose children bend the other way.
    pub side: i8,
    pub gene: u8,
    /// Only means something for a root trunk.
    pub marking: f64,
}

impl Part {
    pub fn along(&self, t: f64) -> (f64, f64) {
        (self.x + cos(self.angle) * self.length * t, self.y + sin(self.angle) * self.length * t)
    }
    pub fn mass(&self, rules: &Rules) -> f64 {
        self.length * self.width * rules.body.density[self.kind as usize] / 100.0
    }
    pub fn scaled(&self, by: f64) -> Part {
        Part { x: self.x * by, y: self.y * by, length: self.length * by, width: self.width * by, ..*self }
    }
}

/// The kind of part a gene makes, if it makes one. The first in DNA is a trunk whatever this says.
pub fn kind_of(g: &Gene, rules: &Rules) -> Option<Kind> {
    part_at(place(g), rules)
}

pub fn marking_of(value: f64, rules: &Rules) -> Option<Marking> {
    MARKINGS[rules.body.markings.iter().position(|limit| value < *limit).expect("values are below 1")]
}

/// Which of `SECRETIONS` a gland of this color makes.
fn secretion(hue: f64) -> usize {
    (hue * SECRETIONS.len() as f64 + 0.5) as usize % SECRETIONS.len()
}

/// Copies of a part. Trunks run end to end, making a segmented body.
fn chain(first: Part, count: usize, made: &mut Vec<Part>) {
    let mut part = first;
    for _ in 0..count {
        made.push(part);
        (part.x, part.y) = part.along(0.85);
    }
}

pub fn grow(dna: &[Gene], rules: &Rules) -> Vec<Part> {
    let r = &rules.body;
    let mut parts: Vec<Part> = vec![];
    let mut hosts: Vec<Range<usize>> = vec![]; // the parts that each gene for a trunk or limb made
    let mut made = vec![];
    for (index, g) in dna.iter().enumerate() {
        let root = index == 0;
        if !root && (is_nerve(g, rules) || is_metabolism(g, rules)) {
            continue;
        }
        let (kind, developed) =
            if root { (Trunk, 1.0) } else { (kind_of(g, rules).expect("it is on the map"), development(place(g), rules)) };
        let [min_length, max_length, min_width, max_width] = r.sizes[kind as usize];
        let length = (min_length + g[LENGTH] * (max_length - min_length)) * developed;
        let width = (min_width + g[WIDTH] * (max_width - min_width)) * developed;
        // Squared so that single parts are common and long rows are rare.
        let count = 1 + (g[REPEAT] * g[REPEAT] * r.max_repeat) as usize;
        let part = Part { kind, x: 0.0, y: 0.0, angle: 0.0, length, width, hue: g[HUE], side: 1, gene: index as u8, marking: 0.5 };

        made.clear();
        if root {
            // A root points forward whatever its angle, which is free for this.
            chain(Part { marking: g[ANGLE], ..part }, count, &mut made);
        } else {
            // Counting back from here, rather than from the front, keeps a copied or moved run of genes attached together.
            let steps = (g[ATTACH] * r.max_steps_back) as usize + 1;
            let (rows, segments) = if kind == Trunk { (1, count) } else { (count, 1) };
            for host in &parts[hosts[hosts.len().saturating_sub(steps)].clone()] {
                for flip in if g[MIRROR] >= 0.5 { &[1, -1][..] } else { &[1] } {
                    let side = host.side * flip;
                    let angle = host.angle + side as f64 * (g[ANGLE] - 0.5) * TAU;
                    for row in 0..rows {
                        let (x, y) = host.along(g[POSITION] + (1.0 - g[POSITION]) * row as f64 / rows as f64);
                        // Start near the host's surface so small parts aren't buried.
                        let (x, y) = (x + cos(angle) * host.width * 0.4, y + sin(angle) * host.width * 0.4);
                        chain(Part { x, y, angle, side, ..part }, segments, &mut made);
                    }
                }
            }
        }
        // Drop the whole gene if it won't fit. Cutting it short would break symmetry.
        if parts.len() + made.len() > r.max_parts as usize {
            continue;
        }
        if matches!(kind, Trunk | Limb) {
            hosts.push(parts.len()..parts.len() + made.len());
        }
        parts.append(&mut made);
    }
    parts
}

/// How many there are of each of `KINDS`.
pub fn plan(parts: &[Part]) -> [u8; KINDS.len()] {
    let mut counts = [0; KINDS.len()];
    parts.iter().for_each(|p| counts[p.kind as usize] += 1);
    counts
}

/// (left, top, right, bottom)
pub fn bounds(parts: &[Part]) -> [f64; 4] {
    let mut found: Option<[f64; 4]> = None;
    for (x, y) in parts.iter().flat_map(|p| [(p.x, p.y), p.along(1.0)]) {
        let [left, top, right, bottom] = found.unwrap_or([x, y, x, y]);
        found = Some([left.min(x), top.min(y), right.max(x), bottom.max(y)]);
    }
    found.unwrap_or_default()
}

/// 1 for the same hue, falling to 0 for the opposite one.
pub fn color_match(a: f64, b: f64) -> f64 {
    (1.0 + cos((a - b) * TAU)) / 2.0
}

pub const COLORS: usize = 12;

/// What one eye sees.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Eye {
    /// The first degree it sees, counted from straight ahead, and how many.
    from: i32,
    wide: i32,
    /// How far it sees each color. It sees its own best.
    reach: [f64; COLORS],
}

impl Eye {
    /// (range, half the width of its view in degrees). A long narrow eye sees far in a thin cone, and a short wide one sees nearby
    /// all around. The same light is spread over the view, so only a bigger eye gets both.
    fn shape(p: &Part, rules: &Rules) -> (f64, f64) {
        let half = 15.0 + 270.0 * (p.width / (p.width + p.length) - 0.25).max(0.0);
        (rules.body.eye_power * (p.width * p.length / half).sqrt(), half)
    }
    fn new(p: &Part, rules: &Rules) -> Self {
        let (range, half) = Eye::shape(p, rules);
        let (facing, half) = (degrees(p.angle).round_ties_even() as i32, half.round_ties_even() as i32);
        let reach = std::array::from_fn(|color| range * (0.3 + 0.7 * color_match(p.hue, (color as f64 + 0.5) / COLORS as f64)));
        Eye { from: (facing - half).rem_euclid(360), wide: 2 * half, reach }
    }
    fn sees(&self, degree: i32) -> bool {
        (degree - self.from).rem_euclid(360) < self.wide
    }
}

/// All that a body sees.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sight {
    eyes: Vec<Eye>,
    /// How far it sees each color in its best direction. Checking this first saves working out most directions.
    pub farthest: [f64; COLORS],
}

impl Sight {
    pub fn new(parts: &[Part], rules: &Rules) -> Self {
        let mut sight = Sight::default();
        for eye in parts.iter().filter(|p| p.kind == Kind::Eye).map(|p| Eye::new(p, rules)) {
            if !sight.eyes.contains(&eye) {
                sight.farthest.iter_mut().zip(eye.reach).for_each(|(far, reach)| *far = far.max(reach));
                sight.eyes.push(eye);
            }
        }
        sight
    }
    pub fn is_blind(&self) -> bool {
        self.eyes.is_empty()
    }
    /// How far it sees this color, this many whole degrees from straight ahead.
    pub fn reach(&self, color: usize, degree: i32) -> f64 {
        self.eyes.iter().filter(|e| e.sees(degree)).fold(0.0, |far, e| far.max(e.reach[color]))
    }
    /// Whether any eye is turned this way.
    pub fn sees(&self, degree: i32) -> bool {
        self.eyes.iter().any(|e| e.sees(degree))
    }
    /// How many degrees any eye sees.
    fn angle(&self) -> usize {
        (0..360).filter(|d| self.sees(*d)).count()
    }
}

/// What a body can do. None of it is in the DNA directly.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub struct Vitals {
    pub mass: f64,
    pub health: f64,
    pub speed: f64,
    pub swim: f64,
    /// The share of its tissue that is stem and not flesh.
    pub green: f64,
    pub grip: f64,
    pub breathe_air: f64,
    pub breathe_water: f64,
    pub attack: f64,
    pub bite: f64,
    pub sting: f64,
    /// What takes up the dead, wood and all.
    pub threads: f64,
    /// How far its spores go, compared with as far as any could, 0 to 1.
    pub spores: f64,
    /// The share of any movement that it keeps from happening, by holding fast.
    pub hold: f64,
    pub fruit: f64,
    pub flesh_jaws: f64,
    pub digest_leaf: f64,
    pub digest_flesh: f64,
    pub armor: f64,
    pub light: f64,
    /// The share of the body that is leaf.
    pub leafage: f64,
    /// What it can take in from broth.
    pub soak: f64,
    pub filter: f64,
    // What parts do besides their main job, with those made for it included in the first two.
    pub drinks: f64,
    pub feeds: f64,
    pub guards: f64,
    pub scratches: f64,
    pub pricks: f64,
    /// How well its leaves compete for light with those of plants that have no mouth and no threads.
    pub leaf_focus: f64,
    /// Near 1 for plants, 0 for most animals.
    pub leafiness: f64,
    pub roots: f64,
    pub buried: f64,
    pub height: f64,
    pub woody: f64,
    pub scales: f64,
    pub sealed: f64,
    pub poison: f64,
    pub antidote: f64,
    // From 0 to 1.
    pub tolerant_gut: f64,
    pub bitter: f64,
    pub masked: f64,
    pub lure: f64,
    pub stink: f64,
    /// How much bitterness puts it off, which goes by the color of its mouth: not at all for red.
    pub fussy: f64,
    pub hearing: f64,
    pub tank: f64,
    pub vision_range: f64,
    pub vision_angle: f64,
    pub smell_range: f64,
    /// 1 if it can tell where a smell comes from.
    pub smell_sides: f64,
    pub feels_current: f64,
    pub smell_leaf: f64,
    pub smell_flesh: f64,
    pub upkeep: f64,
    #[serde(flatten)]
    pub traits: Traits,
}

/// Total thrust of (angle, force). Uneven left and right sides waste effort on turning.
fn push(pushers: impl Iterator<Item = (f64, f64)>) -> f64 {
    let (mut total, mut left, mut right) = (0.0, 0.0, 0.0);
    for (angle, force) in pushers {
        total += force;
        let side = sin(angle);
        if side > 0.01 {
            left += force;
        } else if side < -0.01 {
            right += force;
        }
    }
    total - (left - right).abs()
}

/// Whether some of these parts point left and some right.
pub fn on_both_sides<'a>(parts: impl Iterator<Item = &'a Part>) -> bool {
    let (mut left, mut right) = (false, false);
    for side in parts.map(|p| sin(p.angle)) {
        left |= side > 0.01;
        right |= side < -0.01;
    }
    left && right
}

impl Vitals {
    /// Of a body alone, leaving out what its metabolism does.
    fn of_body(parts: &[Part], sight: &Sight, rules: &Rules) -> Self {
        let r = &rules.body;
        let of = |kind: Kind| parts.iter().filter(move |p| p.kind == kind);
        let sum = |kind: Kind, what: fn(&Part) -> f64| of(kind).map(what).sum::<f64>().max(0.0); // an empty sum is -0
        let area = |kind: Kind| sum(kind, |p| p.length * p.width) / 50.0;
        let weight = |kind: Kind| of(kind).map(|p| p.mass(rules)).sum::<f64>().max(0.0);
        let side = |what: usize, measure: &dyn Fn(Kind) -> f64| {
            let total: f64 = r.sides[what].iter().map(|(kind, share)| share * measure(ALL[*kind])).sum();
            r.side_uses * total
        };
        let longest = |kind: Kind| of(kind).fold(0.0, |most: f64, p| most.max(p.length));

        let mut mass: f64 = parts.iter().map(|p| p.mass(rules)).sum();
        if mass <= 0.0 {
            mass = 1e-9; // an empty body still has to divide
        }
        let limbs = push(of(Limb).map(|p| (p.angle, p.length)));
        let mut paddles =
            push(of(Fin).map(|p| (p.angle, p.length * p.width * r.paddle)).chain(of(Limb).map(|p| (p.angle, p.length * 0.3))));
        // One is enough to push straight ahead, wherever it grows, but it does nothing on land.
        let lashes = sum(Flagellum, |p| p.length);
        paddles += r.lash / (1.0 + pow(mass / r.lash_mass, 2.0)) * lashes / (1.0 + lashes / r.tangle);
        // A leafy body is made of stem and not flesh: cheap to run and poor food, but too stiff to move well.
        let leafiness = area(Leaf) / (area(Leaf) + mass);
        let green = pow(leafiness, 2.0) / (pow(leafiness, 2.0) + pow(r.green_at, 2.0));
        let claws = sum(Claw, |p| p.length);
        let (leaves, gills) = (area(Leaf), area(Gill));
        let stings = area(Tentacle);
        let drag = 10.0 + 2.0 * mass + r.leaf_drag * leaves + r.tentacle_drag * stings;

        // Gills take the place of lungs. Leaves make their own oxygen, but only a real plant has enough. Specks need neither:
        // enough soaks in through the skin, unless scales seal it.
        let gilled = gills / (gills + r.gill_half * mass);
        let leaf_air = 0.2 * leaves / mass;
        let (scales, wood) = (area(Scales), area(Wood));
        let sealing = scales + side(SEALS, &area);
        let sealed = sealing / (sealing + r.scale_half * mass);
        let skin = r.skin / pow(mass.max(1.0), 2.0) * (1.0 - sealed);

        // Long narrow jaws suit flesh and short broad ones suit leaves.
        let has_mouth = of(Mouth).next().is_some();
        let jaw = if has_mouth { sum(Mouth, |m| m.length) / sum(Mouth, |m| m.length + m.width) } else { 0.5 };
        let flesh_eater = ((jaw - 0.3) / 0.4).clamp(0.0, 1.0);
        let jaws = area(Mouth);
        let threads = area(Threads);
        let holds = area(Holdfast) + threads;

        let mut glands = [0.0; SECRETIONS.len()];
        of(Gland).for_each(|p| glands[secretion(p.hue)] += p.length * p.width / 50.0);
        let effect = |amount: f64| amount / (amount + r.secreted * mass);

        let (filter, roots) = (area(Filter), weight(Root));
        // Whatever gets in the way of a filter counts as so much more of it to fill.
        let crowded = r.jaws_crowd * jaws * (1.0 + r.jaws_shut * jaws / r.gape) * (1.0 + (r.cutters_crowd - 1.0) * pow(flesh_eater, 2.0));
        let filtered =
            r.filtered * filter / (filter + r.stings_crowd * stings + r.threads_crowd * threads + crowded + r.filter_half * mass);
        // Never more than its share, however large.
        let strained = |kind: Kind| area(kind) / (area(kind) + mass) * if kind == Mouth { 1.0 - flesh_eater } else { 1.0 };
        let whisker = r.sides[FEELS]
            .iter()
            .map(|(kind, share)| (ALL[*kind], share * r.side_uses))
            .fold(longest(Whisker), |most, (kind, share)| most.max(of(kind).fold(0.0, |most: f64, p| most.max(p.length * share))));
        let scented = |p: &Part| color_match(p.hue, r.leaf_scent);
        Vitals {
            mass,
            health: weight(Trunk),
            speed: limbs / drag * (1.0 - r.stiff * green),
            swim: paddles / drag * (1.0 - r.stiff * green),
            green,
            grip: claws / (claws + 15.0),
            breathe_air: (r.breath * (1.0 - gilled) + leaf_air + skin).min(1.0),
            breathe_water: (r.breath * gilled + leaf_air + skin).min(1.0),
            attack: sum(Spike, |p| p.length) / 10.0,
            bite: r.gape * pow(jaws / r.gape, r.small_bites),
            sting: stings,
            threads,
            spores: threads / (threads + r.spore_half * mass),
            hold: holds / (holds + r.hold_half * mass),
            fruit: if leaves > 0.0 { area(Fruit) } else { 0.0 },
            flesh_jaws: flesh_eater,
            // Every gut is the same. What a mouth can eat goes by how well its jaws prepare it: leaves have to be ground, and are poor food
            // even then, while flesh is rich and needs little more than cutting up.
            digest_leaf: r.leaf_food * (1.0 - pow(flesh_eater, r.gut_bend)) / (1.0 + pow(flesh_eater / r.cutters, r.cutters_cliff)),
            digest_flesh: r.torn + (r.flesh_food - r.torn) * pow(flesh_eater, 1.0 / r.gut_bend),
            armor: area(Armor),
            light: leaves,
            leafage: weight(Leaf) / mass,
            // Food only seeps toward it so fast, which goes by its width and not its bulk, and it only reaches so deep, so this suits
            // the small. Leaves take up the surface it would come in by.
            soak: pow(mass, 1.0 / 3.0) / (1.0 + pow(mass / r.soak_depth, r.soak_cliff))
                * (1.0 - sealed)
                * (mass / (leaves + mass))
                * (filtered + r.filtered * side(STRAINS, &strained)),
            filter,
            drinks: area(Root) + side(DRINKS, &area),
            feeds: area(Root) + side(FEEDS, &area),
            guards: side(GUARDS, &area),
            scratches: side(SCRATCHES, &|kind| sum(kind, |p| p.length) / 10.0),
            pricks: side(PRICKS, &area),
            leaf_focus: if leaves > 0.0 {
                let moldy = r.moldy * pow(threads, 2.0) / (pow(threads, 2.0) + pow(r.moldy_half * leaves, 2.0));
                (1.0 - r.trap_shade * jaws / (jaws + r.trap_half * leaves)) * (1.0 - moldy)
            } else {
                1.0
            },
            leafiness,
            roots: area(Root),
            buried: roots / (roots + r.buried_half * mass),
            height: wood / (wood + r.wood_half),
            woody: weight(Wood) / mass,
            scales,
            sealed,
            poison: glands[POISON],
            antidote: glands[ANTIDOTE],
            tolerant_gut: effect(glands[ANTIDOTE]),
            bitter: effect(glands[POISON] + glands[BITTERS]), // poison can't help tasting bitter
            masked: effect(glands[MASK]),
            lure: effect(glands[LURE]),
            stink: effect(glands[STINK]),
            fussy: if has_mouth {
                of(Mouth).map(|m| m.length * m.width * (1.0 - color_match(m.hue, 0.0))).sum::<f64>() / sum(Mouth, |m| m.length * m.width)
            } else {
                0.0
            },
            hearing: longest(Ear) * r.hears,
            tank: (weight(Trunk) + side(STORES, &weight)) * r.water_store,
            vision_range: of(Kind::Eye).fold(0.0, |far: f64, p| far.max(Eye::shape(p, rules).0)),
            vision_angle: sight.angle() as f64,
            // An antenna's length sets how far it smells, its width how strongly, and its color what: green for leaves, purple for flesh.
            smell_range: longest(Antenna) * 6.0,
            smell_sides: on_both_sides(of(Antenna)) as u8 as f64,
            feels_current: whisker / (whisker + r.whisker_half),
            smell_leaf: of(Antenna).map(|a| a.width * scented(a)).sum::<f64>().max(0.0),
            smell_flesh: of(Antenna).map(|a| a.width * (1.0 - scented(a))).sum::<f64>().max(0.0),
            upkeep: parts
                .iter()
                .map(|p| {
                    let made = match p.kind {
                        Gland => r.secretions[secretion(p.hue)],
                        Trunk | Limb => 1.0 - r.stem_saves * green,
                        _ => 1.0,
                    };
                    p.mass(rules) * r.upkeep[p.kind as usize] * made
                })
                .sum::<f64>()
                / 10.0,
            traits: Traits::default(),
        }
    }

    pub fn new(parts: &[Part], sight: &Sight, traits: &Traits, rules: &Rules) -> Self {
        let mut v = Vitals { traits: *traits, ..Vitals::of_body(parts, sight, rules) };
        let r = &rules.metabolism;
        let appetite = pow(traits.metabolic_pace, r.pace_feeds);
        v.bite *= appetite;
        v.soak *= appetite;
        v.sting *= appetite;
        v.threads *= appetite;
        let quick = pow(traits.metabolic_pace, r.pace_moves) * pow(traits.muscle_power, r.power_moves);
        v.speed *= quick;
        v.swim *= quick;
        v
    }

    /// Whether it is plant matter: mostly leaf, or at least with leaves and no mouth.
    pub fn is_plant(&self) -> bool {
        self.green > 0.75 || self.light > 0.0 && self.bite == 0.0
    }
}

/// A set of `KINDS`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Kinds(pub u32);

impl Kinds {
    pub const fn of(kinds: &[Kind]) -> Self {
        let (mut set, mut i) = (0, 0);
        while i < kinds.len() {
            set |= 1 << kinds[i] as u32;
            i += 1;
        }
        Kinds(set)
    }
    pub fn has(self, kind: Kind) -> bool {
        self.0 & 1 << kind as u32 != 0
    }
    pub fn any(self, of: Kinds) -> bool {
        self.0 & of.0 != 0
    }
}
