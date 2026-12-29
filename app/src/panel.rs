//! What the page says about the creature you picked, as HTML.
use crate::drawing::{grazed, looks, svg};
use engine::body::{Kind, Kinds, Vitals, KINDS};
use engine::creature::{kinds, Design};
use engine::genome::mutability;
use engine::living::{Creature, Role};
use engine::maths::hypot;
use engine::names::variety;
use engine::nerves::{ACTIONS, FEELS, SENSES};
use engine::rules::Rules;

/// The ways of life, in the order that the page shows them.
pub const WAYS: [(Role, &str); 7] = [
    (Role::Plant, "Plant"),
    (Role::Mixed, "Mixed feeder"),
    (Role::Grazer, "Grazer"),
    (Role::Hunter, "Hunter"),
    (Role::Scavenger, "Scavenger"),
    (Role::Soaker, "Broth feeder"),
    (Role::Fruiter, "Fruit eater"),
];
const FOODS: [&str; 6] = ["light", "plants", "fruit", "animals", "remains", "broth"];
const FEELS_CURRENTS: usize = 8;

pub fn way(role: Role) -> &'static str {
    WAYS.iter().find(|(way, _)| *way == role).map_or("", |(_, title)| title)
}

fn neuron(slot: usize) -> String {
    if slot == 0 {
        "mood".into()
    } else {
        format!("neuron {slot}")
    }
}

/// Where a wire comes from and where it goes.
pub fn wire_name(from: usize, to: usize) -> String {
    let named = |names: &[&str], i: usize| names.get(i).map_or_else(|| neuron(i - names.len()), |name| name.to_string());
    format!("{} → {}", named(&SENSES, from), named(&ACTIONS, to))
}

/// Which senses and actions a body lacks the parts for. Wires to them do nothing.
fn idle(has: Kinds, rules: &Rules) -> (Vec<usize>, Vec<usize>) {
    let mut lacking: Vec<usize> =
        FEELS.iter().filter(|(organ, _)| !has.has(*organ)).flat_map(|(_, senses)| senses.iter().copied()).collect();
    if rules.body.sides[FEELS_CURRENTS].iter().any(|(kind, _)| has.0 & 1 << kind != 0) {
        lacking.retain(|s| !["current", "upstream side"].contains(&SENSES[*s]));
        // which a few other parts feel faintly
    }
    let mut unable: Vec<&str> = vec![];
    if !has.any(Kinds::of(&[Kind::Limb, Kind::Fin, Kind::Flagellum])) {
        unable.extend(["turn", "go", "tumble"]);
    }
    if !has.has(Kind::Mouth) {
        unable.extend(["bite", "bite family"]);
    }
    (lacking, (0..ACTIONS.len()).filter(|a| unable.contains(&ACTIONS[*a])).collect())
}

/// Draw the nervous system: senses in use on the left, neurons in the middle, actions on the right. What it lacks the parts for is faded.
fn network(d: &Design, rules: &Rules) -> String {
    let nerves = &d.nerves;
    let (numb, unable) = idle(kinds(&d.plan), rules);
    let mut used: Vec<usize> = nerves.wires.iter().map(|w| w.0).filter(|s| *s < SENSES.len()).collect();
    used.sort();
    used.dedup();
    let slots: Vec<usize> = nerves.neurons.iter().map(|n| n.slot).collect();
    let height = (used.len().max(ACTIONS.len()).max(slots.len()) * 18 + 8) as f64;
    let column = |count: usize, row: usize| height * (row as f64 + 0.5) / count as f64;
    // Later neurons sit further right, so forward wires read left to right.
    let spot = |slot: usize| {
        let i = slots.iter().position(|s| *s == slot).expect("wires only join neurons that are there");
        (115.0 + 75.0 * (i as f64 + 0.5) / slots.len() as f64, column(slots.len(), i))
    };
    let start = |s: usize| match used.iter().position(|u| *u == s) {
        Some(i) => (84.0, column(used.len(), i)),
        None => spot(s - SENSES.len()),
    };
    let end = |t: usize| if t < ACTIONS.len() { (222.0, column(ACTIONS.len(), t)) } else { spot(t - ACTIONS.len()) };
    let mut shapes = String::new();
    for &(s, t, w) in &nerves.wires {
        let ((x1, y1), (x2, y2)) = (start(s), end(t));
        let faded = if numb.contains(&s) || unable.contains(&t) { r#" opacity=".2""# } else { "" };
        let look = format!(r#"class="{}"{faded} stroke-width="{:.1}""#, if w > 0.0 { "plus" } else { "minus" }, 0.5 + w.abs() * 0.6);
        if s >= SENSES.len() && t >= ACTIONS.len() && s - SENSES.len() == t - ACTIONS.len() {
            shapes += &format!(r#"<circle cx="{x1:.0}" cy="{:.0}" r="6" fill="none" {look}/>"#, y1 - 8.0);
            continue;
        }
        // Bend it past any neuron in its way, or it would seem to end there.
        let (mut bend, length) = (0.0, hypot(x2 - x1, y2 - y1));
        for (x, y) in slots.iter().map(|slot| spot(*slot)) {
            let along = ((x - x1) * (x2 - x1) + (y - y1) * (y2 - y1)) / (length * length);
            let off = ((x2 - x1) * (y - y1) - (y2 - y1) * (x - x1)) / length;
            if (x, y) != (x1, y1) && (x, y) != (x2, y2) && 0.0 < along && along < 1.0 && off.abs() < 10.0 {
                bend = -((12.0 - off.abs()) / (2.0 * along * (1.0 - along))).copysign(off);
                bend = bend.clamp(-40.0, 40.0);
            }
        }
        let (cx, cy) = ((x1 + x2) / 2.0 - (y2 - y1) / length * bend, (y1 + y2) / 2.0 + (x2 - x1) / length * bend);
        shapes += &format!(r#"<path d="M{x1:.0} {y1:.0}Q{cx:.0} {cy:.0} {x2:.0} {y2:.0}" fill="none" {look}/>"#);
    }
    let faint = |is: bool| if is { r#" opacity=".4""# } else { "" };
    for s in &used {
        let (y, faint) = (start(*s).1 + 3.0, faint(numb.contains(s)));
        shapes += &format!(r#"<text x="80" y="{y:.0}" text-anchor="end"{faint}>{}</text>"#, SENSES[*s]);
    }
    for (t, name) in ACTIONS.iter().enumerate() {
        shapes += &format!(r#"<text x="226" y="{:.0}"{}>{name}</text>"#, end(t).1 + 3.0, faint(unable.contains(&t)));
    }
    for n in &nerves.neurons {
        let (x, y) = spot(n.slot);
        let about = format!("{}: {}, bias {:+.1}", neuron(n.slot), format!("{:?}", n.activation).to_lowercase(), n.bias);
        shapes += &format!(r#"<circle cx="{x:.0}" cy="{y:.0}" r="5" class="neuron"><title>{about}</title></circle>"#);
    }
    format!(r#"<svg class="brain" viewBox="0 0 285 {height}" role="img" aria-label="Nerve wiring, listed in full below">{shapes}</svg>"#)
}

/// The nervous system as a picture, with every number in a list folded away underneath. `reflex` is whether mouths feed by themselves in
/// its world, unless a wire works them.
pub fn wiring(d: &Design, reflex: bool, rules: &Rules) -> String {
    let nerves = &d.nerves;
    let mut lines: Vec<String> = nerves
        .neurons
        .iter()
        .map(|n| format!("{}: {}, bias {:+.1}", neuron(n.slot), format!("{:?}", n.activation).to_lowercase(), n.bias))
        .collect();
    let mut wires = nerves.wires.clone();
    wires.sort_by(|a, b| b.2.abs().total_cmp(&a.2.abs()));
    lines.extend(wires.iter().map(|(s, t, w)| format!("{} {w:+.1}", wire_name(*s, *t))));
    let count = nerves.neurons.len();
    let sips = if reflex && !nerves.bites && d.plan[Kind::Mouth as usize] > 0 {
        " No wire works its mouth, so it bites whatever food it touches."
    } else {
        ""
    };
    format!(
        r#"<h3>Nervous system: {count} neuron{}, {} wires</h3>{}<div class="note"><span class="key plus"></span> encourages <span class="key minus"></span> discourages. Faded: it lacks the part for it.{sips}</div><details><summary>Every number</summary><div class="note">{}</div></details>"#,
        if count == 1 { "" } else { "s" },
        nerves.wires.len(),
        network(d, rules),
        lines.join("<br>")
    )
}

/// What a body can do, leaving out what it can't.
pub fn abilities(v: &Vitals) -> impl Iterator<Item = (&'static str, f64)> {
    measures(v).filter(|(_, value)| *value != 0.0)
}

/// Everything that tells what a body can do.
pub fn measures(v: &Vitals) -> impl Iterator<Item = (&'static str, f64)> {
    let t = &v.traits;
    let all = [
        ("Mass", v.mass),
        ("Speed", v.speed),
        ("Swim", v.swim),
        ("Grip", v.grip),
        ("Breathe air", v.breathe_air),
        ("Breathe water", v.breathe_water),
        ("Attack", v.attack),
        ("Bite", v.bite),
        ("Digest leaf", v.digest_leaf),
        ("Digest flesh", v.digest_flesh),
        ("Armor", v.armor),
        ("Light", v.light),
        ("Roots", v.roots),
        ("Buried", v.buried),
        ("Height", v.height),
        ("Scales", v.scales),
        ("Poison", v.poison),
        ("Antidote", v.antidote),
        ("Bitter", v.bitter),
        ("Fussy", v.fussy),
        ("Masked", v.masked),
        ("Lure", v.lure),
        ("Stink", v.stink),
        ("Hearing", v.hearing),
        ("Vision range", v.vision_range),
        ("Vision angle", v.vision_angle),
        ("Smell range", v.smell_range),
        ("Smell sides", v.smell_sides),
        ("Feels current", v.feels_current),
        ("Metabolic pace", t.metabolic_pace),
        ("Muscle power", t.muscle_power),
        ("Energy store", t.energy_store),
        ("Breeding reserve", t.breeding_reserve),
        ("Child energy", t.child_energy),
        ("Dormancy", t.dormancy),
        ("Birth size", t.birth_size),
    ];
    all.into_iter()
}

/// The parts that a body has, counted.
pub fn describe(d: &Design) -> String {
    let plan = d.plan.iter().zip(KINDS).filter(|(n, _)| **n > 0);
    plan.map(|(n, kind)| format!("{n} {kind}")).collect::<Vec<_>>().join(", ")
}

/// All there is to tell about a living creature.
pub fn about(c: &Creature, origins: bool, rules: &Rules) -> String {
    let (d, v) = (&c.design, c.vitals());
    let percent = |share: f64| format!("{:.0}%", 100.0 * share);
    let yes = |is: bool, one: &str, other: &str| if is { one.to_string() } else { other.to_string() };
    let mut facts: Vec<(&str, String)> = vec![("Variety", format!("<i>{}</i>", variety(d.hue))), ("Looks", looks(&d.parts, rules))];
    let mut tell = |name, value: String| facts.push((name, value));
    if let Some(m) = d.marking {
        tell("Its marking", yes(m.camouflages(), "hides it, best when still", "confuses hunters in a crowd, stands out alone"));
    }
    tell("Generation", c.generation.to_string());
    tell("Age", format!("{} (can live about {:.0})", c.age, d.longevity));
    tell("Children", c.children.to_string());
    tell("Energy", format!("{:.0} (cost {:.0} to grow)", c.energy, c.form.build_cost));
    tell("Health", percent(c.health / v.health));
    tell("Mutation rate", format!("{:.2}×", mutability(&d.dna)));
    let has = kinds(&d.plan);
    if has.has(Kind::Filter) && has.has(Kind::Mouth) {
        tell("Its filter", "crowded by its jaws, so it catches less broth".into());
    }
    if v.leafage > 0.0 && c.lost > 0.0 {
        tell("Leaves left", format!("{}, after grazing", percent(c.foliage(rules))));
    }
    if !c.grown() {
        tell("Growing", format!("{} of its full weight", percent(c.form.size)));
    }
    if !c.parentage.is_empty() {
        tell("Parents", yes(c.parentage.len() > 1, "two", "one, which it copies"));
    }
    if c.dormant {
        tell("Dormant", "waiting for better times".into());
    }
    if origins {
        tell("Ancestors with leaves", yes(c.leafy_line, "yes", "never"));
    }
    let earned: f64 = c.eaten.iter().sum();
    if earned > 0.0 {
        let eaten = FOODS.iter().zip(c.eaten).filter(|(_, much)| *much > 0.0);
        tell("Lives on", eaten.map(|(food, much)| format!("{} {food}", percent(much / earned))).collect::<Vec<_>>().join(", "));
    }
    if c.worn > 0.0 {
        tell("Ground worn out by its kind", format!("{} more upkeep", percent(c.worn)));
    }
    if c.fed > 0.01 {
        tell("Fertilizer from prey", format!("{:.1}", c.fed));
    }
    let role = c.role(rules);
    if role.lives_on_light() {
        tell("Water", percent(c.water / v.tank));
        tell("Space its seeds need", format!("{:.0}", d.spacing));
        tell("Seeds fly up to", format!("{:.0}", d.seed_range));
    } else {
        tell("Young to care for", c.young.len().to_string());
    }
    for (name, value) in abilities(v) {
        tell(name, format!("{value:.1}"));
    }
    let rows: String = facts.iter().map(|(name, value)| format!("<tr><td>{name}</td><td>{value}</td></tr>")).collect();
    format!(
        r#"{}<h2>{}</h2><div class="dim">{} genes: {}</div><table>{rows}</table>{}"#,
        svg(&d.parts, grazed(c), rules),
        way(role),
        d.dna.len(),
        describe(d),
        wiring(d, origins, rules)
    )
}
