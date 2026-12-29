//! The museum: the family tree that the fossils of a world reveal, as its page draws it.
//!
//! The engine keeps the fossils. Here they are measured and drawn, tagged with what they were the first to show, and joined into species.
use crate::drawing::{close_up, SHADES};
use crate::play::Play;
use engine::body::{Kind, KINDS};
use engine::chronicle::{sample, Chronicle};
use engine::creature::Design;
use engine::genome::HUE;
use engine::museum::{Family, Fossil, MOST_FOSSILS};
use engine::names::{body_of, variety, ORGANS, PREFIXES, VARIETIES};
use engine::rules::Rules;
use engine::settings::Settings;
use engine::world::World;
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;

/// How many fossils or species a page can ask for.
pub const FEWEST: usize = 10;
pub const MOST: usize = 400;
/// Tags up to this one tell of a new way of life, on land or in water, and not just of a new part.
const TELLING: usize = 8;
/// An overview has some from each of this many stretches of time.
const STRETCHES: i64 = 8;
/// Most colors shown of a species.
const HUES: usize = 60;

/// What the start of a name means, in the order of `PREFIXES`.
const STRIKING: [&str; PREFIXES.len()] = [
    "an animal at home both in water and on land",
    "over a quarter of its body is wood",
    "poisonous (poison over 1)",
    "well armored (armor over 2)",
    "scales seal over a quarter of its skin",
    "long spikes (attack over 5)",
    "claws (grip over 0.3)",
    "has antennae to smell with",
    "more than 7 limbs",
    "4 to 7 limbs",
    "sees far (over 130)",
    "small spikes (attack up to 5)",
    "big roots (roots over 4)",
    "gathers a lot of light (over 45)",
    "a big body (mass over 20)",
    "a tiny body (mass under 4)",
];
/// What the end of its first word means.
const LIVINGS: [(&str, &str); 6] = [
    ("monas", "has leaves and a mouth"),
    ("phyton", "has leaves and roots, but no mouth"),
    ("phycus", "has leaves, but no roots or mouth"),
    ("ichthys", "an animal with a mouth and fins, but no limbs"),
    ("therium", "an animal with a mouth"),
    ("bacter", "has no leaves or mouth"),
];

/// A part in words, with an article if it needs one.
fn organ(kind: Kind) -> &'static str {
    use Kind::*;
    match kind {
        Flagellum => "a flagellum",
        Fin => "fins",
        Limb => "limbs",
        Claw => "claws",
        Gill => "gills",
        Mouth => "a mouth",
        Filter => "a filter",
        Spike => "spikes",
        Eye => "eyes",
        Antenna => "antennae",
        Leaf => "leaves",
        Root => "roots",
        Gland => "glands",
        Ear => "ears",
        Whisker => "whiskers",
        Tentacle => "tentacles",
        Holdfast => "a holdfast",
        other => KINDS[other as usize], // wood, scales, armor, threads and fruit
    }
}

/// What every word in a name means, for the page to explain.
fn words() -> Value {
    let mut prefix: Map<String, Value> = PREFIXES.iter().zip(STRIKING).map(|((word, _), what)| (word.to_string(), json!(what))).collect();
    prefix.insert("Proto".into(), json!("nothing striking about its body"));
    let suffix: Map<String, Value> = LIVINGS.iter().map(|(word, what)| (word.to_string(), json!(what))).collect();
    let organs: Map<String, Value> = ORGANS.iter().map(|(kind, stem)| (stem.to_string(), json!(organ(*kind)))).collect();
    json!({"prefix": prefix, "suffix": suffix, "organs": organs, "bare": ["simplex", "no other parts"]})
}

/// What a fossil was like, which follows from its DNA.
pub struct Facts {
    pub plan: [u8; KINDS.len()],
    /// In the order that they are shown.
    stats: Vec<(&'static str, f64)>,
    neurons: usize,
    /// Those that came from its genes, as (source, target, weight).
    pub wires: Vec<(usize, usize, f64)>,
}

impl Facts {
    pub fn new(f: &Fossil, rules: &Rules) -> Self {
        let d = Design::new(f.dna.clone(), rules);
        let (v, t) = (&d.adult, &d.adult.traits);
        let stats = vec![
            ("mass", v.mass),
            ("speed", v.speed),
            ("swim", v.swim),
            ("grip", v.grip),
            ("breathe_air", v.breathe_air),
            ("breathe_water", v.breathe_water),
            ("attack", v.attack),
            ("bite", v.bite),
            ("digest_leaf", v.digest_leaf),
            ("digest_flesh", v.digest_flesh),
            ("armor", v.armor),
            ("light", v.light),
            ("roots", v.roots),
            ("buried", v.buried),
            ("height", v.height),
            ("scales", v.scales),
            ("poison", v.poison),
            ("antidote", v.antidote),
            ("bitter", v.bitter),
            ("fussy", v.fussy),
            ("masked", v.masked),
            ("lure", v.lure),
            ("stink", v.stink),
            ("hearing", v.hearing),
            ("vision_range", v.vision_range),
            ("vision_angle", v.vision_angle),
            ("smell_range", v.smell_range),
            ("smell_sides", v.smell_sides),
            ("feels_current", v.feels_current),
            ("metabolic_pace", t.metabolic_pace),
            ("muscle_power", t.muscle_power),
            ("energy_store", t.energy_store),
            ("breeding_reserve", t.breeding_reserve),
            ("child_energy", t.child_energy),
            ("dormancy", t.dormancy),
            ("birth_size", t.birth_size),
        ];
        let stats = stats.into_iter().map(|(name, value)| (name, (value * 100.0).round() / 100.0)).collect();
        Facts {
            plan: d.plan,
            stats,
            neurons: d.nerves.neurons.len(),
            wires: d.nerves.wires[d.nerves.wires.len() - d.nerves.own..].to_vec(),
        }
    }

    pub fn stat(&self, name: &str) -> f64 {
        self.stats.iter().find(|(known, _)| *known == name).map_or(0.0, |(_, value)| *value)
    }

    fn has(&self, kind: Kind) -> bool {
        self.plan[kind as usize] > 0
    }
}

/// The facts on every fossil seen so far of one world, as measuring thousands takes a while.
#[derive(Default)]
pub struct Notes {
    run: String,
    facts: HashMap<(u64, i64), Arc<Facts>>,
}

impl Notes {
    pub fn measure(&mut self, dig: &Dig) -> Vec<Arc<Facts>> {
        if self.run != dig.run {
            *self = Notes { run: dig.run.clone(), facts: HashMap::new() };
        }
        // By when it died too: after going back, the same id can turn out to be another creature.
        let mut found = HashMap::with_capacity(dig.fossils.len());
        let all = dig.fossils.iter().map(|f| {
            let key = (f.id, f.died);
            let facts = self.facts.get(&key).cloned().unwrap_or_else(|| Arc::new(Facts::new(f, &dig.rules)));
            found.insert(key, facts.clone());
            facts
        });
        let all = all.collect();
        self.facts = found;
        all
    }
}

/// All that the museum needs to know of a world, to look at while that goes on.
#[derive(Clone)]
pub struct Dig {
    pub run: String,
    pub rules: Arc<Rules>,
    pub settings: Settings,
    pub tick: i64,
    pub fossils: Vec<Arc<Fossil>>,
    pub family: Family,
    /// What really happened, for reports, and what its samples tell of, in order.
    pub chronicle: Chronicle,
    pub columns: Vec<&'static str>,
    /// The id and species of everyone alive.
    pub living: Vec<(u64, Arc<str>)>,
}

impl Dig {
    pub fn new(run: &str, w: &World) -> Self {
        let mut fossils = w.fossils.clone();
        fossils.sort_by_key(|f| (f.born, f.id));
        let living = w.living.iter().map(|i| (w.bodies[*i].id, w.bodies[*i].species.clone())).collect();
        Dig {
            run: run.into(),
            rules: w.rules.clone(),
            settings: w.settings.clone(),
            tick: w.tick,
            fossils,
            family: w.family.clone(),
            chronicle: w.chronicle.up_to_now(w),
            columns: sample(w).into_iter().map(|(name, _)| name).collect(),
            living,
        }
    }

    pub fn of(p: &Play) -> Self {
        Dig::new(&p.run, &p.world)
    }
}

/// A place in the tree as it is drawn. Parents come before their children, except among species.
#[derive(Clone)]
pub struct Node {
    pub id: String,
    pub parent: Option<String>,
    pub kind: &'static str,
    pub label: String,
    pub born: i64,
    /// How many living descend from it, but from none above it in the tree. Not known for the kinds of life that the world began with.
    pub living: Option<usize>,
    /// Its place in `Dig::fossils`.
    pub fossil: Option<usize>,
    /// (importance, text), 0 being the most important.
    pub tags: Vec<(usize, String)>,
    /// What only some kinds have.
    pub more: Map<String, Value>,
}

impl Node {
    fn new(id: String, parent: Option<String>, kind: &'static str, label: String, born: i64) -> Self {
        Node { id, parent, kind, label, born, living: None, fossil: None, tags: vec![], more: Map::new() }
    }

    /// Note how many finds or species are below it, and how many of those are left out right here.
    fn count(&mut self, under: usize, folded: usize) {
        self.more.insert("under".into(), json!(under));
        self.more.insert("folded".into(), json!(folded));
    }
}

/// The tree that can be worked out from the fossils. Besides those it holds the common ancestors where found lines meet, which were never
/// dug up themselves, and the kinds of life that the world began with.
pub fn tree(dig: &Dig) -> Vec<Node> {
    let family = &dig.family;
    let up = family.parents();
    let mut fossil = vec![None; up.len()];
    for (i, f) in dig.fossils.iter().enumerate() {
        if let Some(at) = family.line(f.id) {
            fossil[at] = Some(i);
        }
    }
    // How many of its children have a fossil among them or below.
    let mut below = vec![0; up.len()];
    for i in (0..up.len()).rev() {
        if let Some(parent) = up[i].filter(|_| fossil[i].is_some() || below[i] > 0) {
            below[parent] += 1;
        }
    }
    let known = |i: usize| fossil[i].is_some() || below[i] > 1;
    // The nearest at or above each that is known of.
    let mut nearest: Vec<Option<usize>> = Vec::with_capacity(up.len());
    for (i, parent) in up.iter().enumerate() {
        nearest.push(if known(i) { Some(i) } else { parent.and_then(|parent| nearest[parent]) });
    }
    let mut living = vec![0; up.len()];
    for heir in dig.living.iter().filter_map(|(id, _)| family.line(*id).and_then(|at| nearest[at])) {
        living[heir] += 1;
    }
    let mut nodes = vec![Node::new("life".into(), None, "life", "Origin of life".into(), 0)];
    let origin = |i: usize| format!("First {}", family.origins[family.lines[i].origin]);
    let mut origins: Vec<String> = (0..up.len()).filter(|i| known(*i)).map(origin).collect();
    origins.sort();
    origins.dedup();
    nodes.extend(origins.into_iter().map(|label| Node::new(label.clone(), Some("life".into()), "origin", label, 0)));
    for i in (0..up.len()).filter(|i| known(*i)) {
        let parent = up[i].and_then(|parent| nearest[parent]).map_or_else(|| origin(i), |at| family.lines[at].id.to_string());
        let (kind, label) = match fossil[i] {
            Some(at) => ("fossil", dig.fossils[at].species.to_string()),
            None => ("inferred", "Common ancestor, never found".into()),
        };
        let line = &family.lines[i];
        let node = Node::new(line.id.to_string(), Some(parent), kind, label, line.born);
        nodes.push(Node { living: Some(living[i]), fossil: fossil[i], ..node });
    }
    nodes
}

/// Tag the notable fossils. What the oldest one already had is not news, so it is only tagged as the oldest.
pub fn add_tags(nodes: &mut [Node], dig: &Dig, facts: &[Arc<Facts>]) {
    type Shows<'a> = Box<dyn Fn(&Fossil, &Facts) -> bool + 'a>;
    // The most telling come first, since a crowded page can't show every tag.
    let mut news: Vec<(&str, Shows)> = vec![];
    for (what, role) in [
        ("plants", "plant"),
        ("grazers", "grazer"),
        ("hunters", "hunter"),
        ("scavengers", "scavenger"),
        ("fruit eaters", "fruiter"),
        ("mixed feeders", "mixed"),
    ] {
        news.push((what, Box::new(move |f, _| f.role.name() == role)));
    }
    news.push(("on land", Box::new(|f, _| !f.found.ends_with("water"))));
    news.push(("amphibians", Box::new(|f, _| f.species.starts_with("Amphi"))));
    for (kind, _) in ORGANS {
        news.push((organ(kind).trim_start_matches("a "), Box::new(move |_, facts| facts.has(kind))));
    }
    for (what, trait_) in
        [("poison", "poison"), ("antidote", "antidote"), ("scent mask", "masked"), ("scent lure", "lure"), ("stink", "stink")]
    {
        news.push((what, Box::new(move |_, facts| facts.stat(trait_) > 0.0)));
    }
    news.push(("bluffers", Box::new(|_, facts| facts.stat("bitter") > 0.0 && facts.stat("poison") == 0.0)));
    news.push(("evolved nerves", Box::new(|_, facts| !facts.wires.is_empty())));
    news.push(("extra neuron", Box::new(|_, facts| facts.neurons > 1)));
    type Measure = fn(&Fossil, &Facts) -> f64;
    let records: [(&str, Measure); 4] = [
        ("Biggest body", |_, facts| facts.stat("mass")),
        ("Longest life", |f, _| (f.died - f.born) as f64),
        ("Most children", |f, _| f.children as f64),
        ("Most neurons", |_, facts| if facts.neurons > 2 { facts.neurons as f64 } else { 0.0 }),
    ];

    if dig.fossils.is_empty() {
        return;
    }
    let mut tags: HashMap<usize, Vec<(usize, String)>> = HashMap::from([(0, vec![(0, "Oldest fossil".into())])]);
    let all = || dig.fossils.iter().zip(facts).enumerate();
    for (rank, (what, shows)) in news.iter().enumerate() {
        if let Some((i, _)) = all().find(|(_, (f, facts))| shows(f, facts)).filter(|(i, _)| *i > 0) {
            tags.entry(i).or_default().push((rank + 1, format!("First {what}")));
        }
    }
    for (rank, (what, measure)) in records.iter().enumerate() {
        // The first of equals.
        let best = all().rev().max_by(|(_, a), (_, b)| measure(a.0, a.1).total_cmp(&measure(b.0, b.1)));
        if let Some((i, _)) = best.filter(|(_, (f, facts))| measure(f, facts) > 0.0) {
            tags.entry(i).or_default().push((news.len() + rank + 1, what.to_string()));
        }
    }
    for node in nodes {
        node.tags = node.fossil.and_then(|i| tags.remove(&i)).unwrap_or_default();
    }
}

/// `count` of them, spread evenly.
fn spread<T: Copy>(some: &[T], count: usize) -> Vec<T> {
    let count = count.min(some.len());
    (0..count).map(|i| some[i * some.len() / count]).collect()
}

/// The part of the tree that is below one node, which then stands on its own.
fn branch(nodes: Vec<Node>, from: &str) -> Vec<Node> {
    if !nodes.iter().any(|n| n.id == from && n.living.is_some()) {
        return nodes;
    }
    let mut inside = HashSet::from([from.to_string()]);
    let mut left = vec![nodes[0].clone()];
    for mut n in nodes.into_iter().skip(1) {
        if n.id == from {
            n.parent = Some(left[0].id.clone());
        } else if !n.parent.as_ref().is_some_and(|p| inside.contains(p)) {
            continue;
        }
        inside.insert(n.id.clone());
        left.push(n);
    }
    left
}

/// A smaller tree when there are more fossils than `most`: those with tags, the first and last of as many species as fit, then others
/// spread evenly over time. Where lines meet is kept as well, so a few more can be left. What is left joins on to its nearest ancestor that
/// is, which also takes over the living descendants of any left out.
pub fn thin(nodes: Vec<Node>, most: usize) -> Vec<Node> {
    let place: HashMap<&str, usize> = nodes.iter().enumerate().map(|(i, n)| (n.id.as_str(), i)).collect();
    let up: Vec<Option<usize>> = nodes.iter().map(|n| n.parent.as_ref().map(|p| place[p.as_str()])).collect();
    let mut found: Vec<usize> = (0..nodes.len()).filter(|i| nodes[*i].fossil.is_some()).collect();
    found.sort_by_key(|i| nodes[*i].fossil);
    let (mut first, mut last) = (HashMap::new(), HashMap::new());
    for i in &found {
        first.entry(&nodes[*i].label).or_insert(*i);
        last.insert(&nodes[*i].label, *i);
    }
    let ends: HashSet<usize> = first.into_values().chain(last.into_values()).collect();
    let mut chosen: HashSet<usize> = HashSet::new();
    if found.len() <= most {
        chosen.extend(&found);
    } else {
        let mut tagged: Vec<usize> = found.iter().copied().filter(|i| !nodes[*i].tags.is_empty()).collect();
        tagged.sort_by_key(|i| nodes[*i].tags[0].0);
        chosen.extend(tagged.into_iter().take(most));
        for ends_only in [true, false] {
            let rest: Vec<usize> = found.iter().copied().filter(|i| !chosen.contains(i) && (!ends_only || ends.contains(i))).collect();
            chosen.extend(spread(&rest, most.saturating_sub(chosen.len())));
        }
    }
    let (mut below, mut under) = (vec![0; nodes.len()], vec![0; nodes.len()]);
    for i in (0..nodes.len()).rev() {
        if let Some(parent) = up[i] {
            under[parent] += under[i] + nodes[i].fossil.is_some() as usize;
            below[parent] += (chosen.contains(&i) || below[i] > 0) as usize;
        }
    }
    // The first below life itself is where a branch that was asked for begins.
    let stays = |i: usize| chosen.contains(&i) || below[i] > 1 || up[i].is_none_or(|p| up[p].is_none());
    let mut nearest: Vec<usize> = Vec::with_capacity(nodes.len());
    let mut living: Vec<Option<usize>> = nodes.iter().map(|n| n.living).collect();
    let mut folded = vec![0; nodes.len()];
    for i in 0..nodes.len() {
        nearest.push(if stays(i) { i } else { nearest[up[i].expect("life itself always stays")] });
        if !stays(i) {
            folded[nearest[i]] += nodes[i].fossil.is_some() as usize;
            if let (Some(more), Some(own)) = (nodes[i].living, living[nearest[i]].as_mut()) {
                *own += more;
            }
        }
    }
    let left = (0..nodes.len()).filter(|i| stays(*i)).map(|i| {
        let parent = up[i].map(|p| nodes[nearest[p]].id.clone());
        let mut n = Node { parent, living: living[i], ..nodes[i].clone() };
        n.count(under[i], folded[i]);
        n
    });
    left.collect()
}

struct Past<'a> {
    /// The nearest species above it that was found too.
    from: Option<&'a str>,
    /// When it split off.
    since: i64,
    /// How often it evolved from another body. Splitting off from others of its body counts as once, however many of the young were born
    /// across the line.
    times: usize,
}

/// Where each species found came from. This is the true history, which the fossils only hint at.
fn lineage(dig: &Dig) -> HashMap<&str, Past<'_>> {
    let splits = &dig.family.splits;
    let up: Vec<Option<usize>> = splits.iter().map(|s| dig.family.split(s.parent)).collect();
    let mut seen = vec![false; splits.len()];
    for f in &dig.fossils {
        let mut at = dig.family.line(f.id).and_then(|line| dig.family.split(dig.family.lines[line].split));
        while let Some(i) = at.filter(|i| !std::mem::replace(&mut seen[*i], true)) {
            at = up[i];
        }
    }
    let mut starts: HashMap<&str, Vec<usize>> = HashMap::new();
    for i in (0..splits.len()).filter(|i| seen[*i]) {
        starts.entry(&splits[i].species).or_default().push(i);
    }
    let found: HashSet<&str> = dig.fossils.iter().map(|f| &*f.species).collect();
    let past = |name: &str| {
        let own = starts.get(name)?;
        let first = *own.iter().min_by_key(|i| (splits[**i].born, up[**i].is_some()))?;
        let mut above = up[first];
        while let Some(i) = above.filter(|i| !found.contains(&*splits[*i].species)) {
            above = up[i];
        }
        let ways: HashSet<Option<usize>> = own
            .iter()
            .map(|i| match up[*i] {
                None => None,
                Some(p) if body_of(&splits[p].species) == body_of(name) => Some(usize::MAX),
                Some(_) => Some(*i),
            })
            .collect();
        Some(Past { from: above.map(|i| &*splits[i].species), since: splits[first].born, times: ways.len() })
    };
    found.iter().filter_map(|name| Some((*name, past(name)?))).collect()
}

/// How many there are of each, the most common first, and of those the one that came first.
fn counts<T: PartialEq>(all: impl Iterator<Item = T>) -> Vec<(T, usize)> {
    let mut found: Vec<(T, usize)> = vec![];
    for one in all {
        match found.iter_mut().find(|(known, _)| *known == one) {
            Some((_, count)) => *count += 1,
            None => found.push((one, 1)),
        }
    }
    found.sort_by_key(|(_, count)| std::cmp::Reverse(*count));
    found
}

/// Which species to show when there are too many: from each stretch of time in turn, the one that tells the most of those that arose then.
/// That is one with an important tag, or else the one found most often.
fn choose<'a>(species: &[(&'a str, i64, usize, usize, bool)], most: usize) -> HashSet<&'a str> {
    let (from, to) = (species.iter().map(|s| s.1).min().unwrap_or(0), species.iter().map(|s| s.1).max().unwrap_or(0));
    let mut stretches = vec![vec![]; STRETCHES as usize];
    for s in species {
        stretches[((s.1 - from) * STRETCHES / (to - from + 1)) as usize].push(s);
    }
    // The best last, to take them from there.
    stretches.iter_mut().for_each(|group| group.sort_by_key(|(name, _, finds, living, telling)| (*telling, *finds, *living, *name)));
    let mut chosen = HashSet::new();
    while chosen.len() < most.min(species.len()) {
        for group in &mut stretches {
            if let Some(best) = group.pop().filter(|_| chosen.len() < most) {
                chosen.insert(best.0);
            }
        }
    }
    chosen
}

/// The tree with all fossils of a name joined into one node, from the first of them to the last.
///
/// Its parent is the species it came from. That one arose earlier, so no two can each come from the other. If there are more than `most`,
/// the others are folded into the nearest one above them that is shown. With `from`, only that species and those below it are.
pub fn by_species(nodes: Vec<Node>, dig: &Dig, facts: &[Arc<Facts>], from: &str, most: usize) -> Vec<Node> {
    let mut groups: BTreeMap<&str, Vec<&Node>> = BTreeMap::new();
    for n in nodes.iter().filter(|n| n.fossil.is_some()) {
        groups.entry(&n.label).or_default().push(n);
    }
    let fossil = |n: &Node| &dig.fossils[n.fossil.expect("only fossils are in groups")];
    let mut living: HashMap<&str, usize> = HashMap::new();
    dig.living.iter().for_each(|(_, species)| *living.entry(species).or_default() += 1);
    let past = lineage(dig);
    let above = |name: &str| past.get(name).and_then(|p| p.from);
    let lines = |name: &str| std::iter::successors(above(name), |name| above(name)).collect::<Vec<_>>();
    let whole = !groups.contains_key(from);
    let inside: Vec<_> = groups
        .iter()
        .filter(|(name, _)| whole || **name == from || lines(name).contains(&from))
        .map(|(name, found)| {
            let telling = found.iter().any(|n| n.tags.iter().any(|(rank, _)| *rank <= TELLING));
            let born = found.iter().map(|n| n.born).min().unwrap_or(0);
            (*name, born, found.len(), living.get(name).copied().unwrap_or(0), telling || *name == from)
        })
        .collect();
    let mut shown = choose(&inside, most);
    shown.extend(inside.iter().map(|s| s.0).filter(|name| *name == from));
    let (mut under, mut folded): (HashMap<&str, usize>, HashMap<&str, usize>) = Default::default();
    for (name, ..) in &inside {
        let lines = lines(name);
        lines.iter().for_each(|above| *under.entry(above).or_default() += 1);
        if let Some(heir) = lines.iter().find(|above| shown.contains(*above)).filter(|_| !shown.contains(name)) {
            *folded.entry(heir).or_default() += 1;
        }
    }
    let mut joined: Vec<Node> = nodes.iter().filter(|n| matches!(n.kind, "life" | "origin")).cloned().collect();
    for (label, group) in groups.iter().filter(|(label, _)| shown.contains(*label)) {
        let Some(past) = past.get(label) else { continue };
        let heir = lines(label).into_iter().find(|above| shown.contains(above)).filter(|_| *label != from);
        let mut found = group.clone();
        found.sort_by_key(|n| n.fossil);
        let first = found[0];
        let last = *found.iter().rev().max_by_key(|n| fossil(n).died).expect("no group is empty");
        let line = dig.family.line(fossil(first).id).expect("every fossil is in the family tree");
        let origin = format!("First {}", dig.family.origins[dig.family.lines[line].origin]);
        let hues: Vec<f64> = spread(&found, HUES).iter().map(|n| fossil(n).dna[0][HUE]).collect();
        let varieties = counts(hues.iter().map(|hue| variety(*hue)));
        let shade = |name: &str| SHADES[VARIETIES.iter().position(|v| *v == name).unwrap_or(0)];
        let mut node = Node::new(label.to_string(), Some(heir.map_or(origin, str::to_string)), "species", label.to_string(), first.born);
        (node.living, node.fossil) = (Some(living.get(label).copied().unwrap_or(0)), first.fossil);
        node.tags = found.iter().flat_map(|n| n.tags.clone()).collect();
        node.tags.sort();
        node.count(under.get(label).copied().unwrap_or(0), folded.get(label).copied().unwrap_or(0));
        let mut tell = |name: &str, value: Value| _ = node.more.insert(name.into(), value);
        tell("last", json!(fossil(last).died));
        tell("finds", json!(found.len()));
        tell("first", json!(first.id));
        tell("latest", show(dig, facts, last.fossil));
        tell("hues", json!(hues.iter().map(|hue| (hue * 360.0).round()).collect::<Vec<_>>()));
        tell("varieties", json!(varieties.iter().map(|(name, _)| [*name, shade(name)]).collect::<Vec<_>>()));
        tell("roles", json!(counts(found.iter().map(|n| fossil(n).role.name())))); // what they lived on, which varies
        tell("arose", json!(past.times));
        if let Some(heir) = heir {
            // Of the species that it is shown to come from, the find closest in time to the split.
            let above = groups[heir].iter().min_by_key(|n| (n.born - past.since).abs()).expect("no group is empty");
            tell("branch", json!(past.since));
            tell("before", show(dig, facts, above.fossil));
        }
        joined.push(node);
    }
    let used: HashSet<String> = joined.iter().filter_map(|n| n.parent.clone()).collect();
    joined.retain(|n| n.kind != "origin" || used.contains(&n.id));
    joined
}

/// A fossil as the page shows it.
fn show(dig: &Dig, facts: &[Arc<Facts>], at: Option<usize>) -> Value {
    let Some(at) = at else { return Value::Null };
    let (f, known) = (&dig.fossils[at], &facts[at]);
    let parts: Map<String, Value> =
        KINDS.iter().zip(known.plan).filter(|(_, n)| *n > 0).map(|(kind, n)| (kind.to_string(), json!(n))).collect();
    let stats: Map<String, Value> = known.stats.iter().map(|(name, value)| (name.to_string(), json!(value))).collect();
    json!({"id": f.id, "role": f.role.name(), "found": f.found, "born": f.born, "died": f.died, "cause": f.cause, "generation": f.generation,
        "children": f.children, "parts": parts, "stats": stats, "neurons": known.neurons, "genes": f.dna.len(),
        "svg": close_up(&Design::new(f.dna.clone(), &dig.rules).parts, &dig.rules)})
}

/// The museum of a world, as fossils or as species: about `most` of them, of the whole tree or only of the branch below `from`.
pub fn museum(dig: &Dig, species: bool, from: &str, most: usize, notes: &mut Notes) -> Value {
    let facts = notes.measure(dig);
    let kinds = dig.fossils.iter().map(|f| &f.species).collect::<HashSet<_>>().len();
    let mut nodes = tree(dig);
    add_tags(&mut nodes, dig, &facts);
    let nodes = if species { by_species(nodes, dig, &facts, from, most) } else { thin(branch(nodes, from), most) };
    let told = nodes.into_iter().map(|n| {
        let mut told = n.more;
        let mut tell = |name: &str, value: Value| _ = told.insert(name.into(), value);
        tell("id", json!(n.id));
        tell("parent", json!(n.parent));
        tell("kind", json!(n.kind));
        tell("label", json!(n.label));
        tell("born", json!(n.born));
        if let Some(living) = n.living {
            tell("living", json!(living));
        }
        if n.fossil.is_some() {
            tell("fossil", show(dig, &facts, n.fossil));
        }
        if !n.tags.is_empty() || n.kind == "species" {
            tell("tags", json!(n.tags));
        }
        Value::Object(told)
    });
    json!({"run": dig.run, "tick": dig.tick, "fossils": dig.fossils.len(), "species": kinds, "most": MOST_FOSSILS, "nodes": told.collect::<Vec<_>>(), "words": words()})
}

#[cfg(test)]
pub mod tests {
    use super::*;

    pub fn dig(ticks: usize) -> Dig {
        let mut rules = Rules::usual();
        // Enough fossils without a long run.
        (rules.museum.dry_chance, rules.museum.wet_chance) = (0.04, 0.16);
        let mut w = World::new(Settings { seed: 1, ..Rules::usual().usual }, false, rules);
        w.use_threads(4);
        (0..ticks).for_each(|_| w.step_together());
        Dig::new("test", &w)
    }

    /// Every node hangs on another, without loops.
    fn hangs_together(told: &Value) {
        let nodes = told["nodes"].as_array().unwrap();
        let parents: HashMap<&str, Option<&str>> = nodes.iter().map(|n| (n["id"].as_str().unwrap(), n["parent"].as_str())).collect();
        assert_eq!(parents.len(), nodes.len(), "no id is there twice");
        assert_eq!(parents.values().filter(|p| p.is_none()).count(), 1);
        for id in parents.keys() {
            let (mut at, mut steps) = (*id, 0);
            while let Some(parent) = parents[at] {
                (at, steps) = (parent, steps + 1);
                assert!(steps <= nodes.len(), "{id} is its own ancestor");
            }
        }
    }

    #[test]
    fn the_tree_hangs_together_in_every_view() {
        let dig = dig(9000);
        assert!(dig.fossils.len() > MOST * 2, "only {} fossils", dig.fossils.len());
        let mut notes = Notes::default();
        let shown = museum(&dig, false, "", MOST, &mut notes);
        hangs_together(&shown);
        let drawn = shown["nodes"].as_array().unwrap().iter().filter(|n| n["kind"] == "fossil").count();
        assert!((MOST..MOST * 5 / 4).contains(&drawn), "{drawn} shown");
        let whole = tree(&dig);
        assert_eq!(whole.iter().filter(|n| n.kind == "fossil").count(), dig.fossils.len());
        let alive = |nodes: &[Node]| nodes.iter().filter_map(|n| n.living).sum::<usize>();
        let thinned = thin(whole.clone(), 50);
        assert!(thinned.len() < whole.len() && alive(&whole) > 0);
        assert!(alive(&thinned) <= alive(&whole));

        let species = museum(&dig, true, "", 30, &mut notes);
        hangs_together(&species);
        let bars: Vec<_> = species["nodes"].as_array().unwrap().iter().filter(|n| n["kind"] == "species").collect();
        assert_eq!(bars.len(), 30);
        assert!(species["species"].as_u64().unwrap() as usize > 30);
        let facts = notes.measure(&dig);
        let every = by_species(whole.clone(), &dig, &facts, "", usize::MAX);
        let finds = |n: &Node| n.more.get("finds").and_then(Value::as_u64).unwrap_or(0);
        assert_eq!(every.iter().map(finds).sum::<u64>() as usize, dig.fossils.len());
        hangs_together(&json!({"nodes": every.iter().map(|n| json!({"id": n.id, "parent": n.parent})).collect::<Vec<_>>()}));
        let number = |n: &Value, name: &str| n[name].as_u64().unwrap() as usize;
        assert!(bars.iter().map(|n| number(n, "folded")).sum::<usize>() > 0);
        // Opening a branch shows all of it if it fits, and nothing else.
        let count = |told: &Value, kind: &str| told["nodes"].as_array().unwrap().iter().filter(|n| n["kind"] == kind).count();
        for species in [true, false] {
            let all = museum(&dig, species, "", 100, &mut notes);
            let kind = if species { "species" } else { "fossil" };
            let some = all["nodes"].as_array().unwrap().iter().filter(|n| n["kind"] == kind && (2..90).contains(&number(n, "under")));
            for n in some.take(5) {
                let part = museum(&dig, species, n["id"].as_str().unwrap(), 100, &mut notes);
                hangs_together(&part);
                assert_eq!(count(&part, kind), number(n, "under") + 1, "{}", n["id"]);
                assert!(part["nodes"].as_array().unwrap().iter().filter(|n| n["kind"] == kind).all(|n| number(n, "folded") == 0));
            }
        }
        for n in &bars {
            assert!(n["born"].as_i64() < n["last"].as_i64() && n["branch"].as_i64().unwrap_or(0) <= n["born"].as_i64().unwrap());
            assert!(n["fossil"]["svg"].as_str().unwrap().starts_with("<svg"));
        }
        assert!(bars.iter().any(|n| n["branch"].is_i64()), "no species came from another");
    }

    #[test]
    fn a_world_without_fossils_has_an_empty_museum() {
        let told = museum(&dig(1), false, "", 30, &mut Notes::default());
        assert_eq!((told["fossils"].as_u64(), told["nodes"].as_array().unwrap().len()), (Some(0), 1));
        hangs_together(&told);
    }

    #[test]
    fn every_word_in_a_name_is_explained() {
        let (dig, words) = (dig(3000), words());
        for f in &dig.fossils {
            let first = f.species.split(' ').next().unwrap();
            let (end, _) = LIVINGS.iter().find(|(end, _)| first.ends_with(end)).unwrap_or_else(|| panic!("{first}"));
            assert!(words["prefix"][first.trim_end_matches(end)].is_string(), "{first}");
        }
        assert!(ORGANS.iter().all(|(_, stem)| words["organs"][stem].is_string()));
    }
}
