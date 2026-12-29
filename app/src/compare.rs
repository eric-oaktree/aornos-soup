//! How one creature differs from another: first what gave it another name, then all else.
use crate::drawing::{looks, svg};
use crate::panel::{measures, wire_name};
use engine::body::KINDS;
use engine::creature::Design;
use engine::genome::mutability;
use engine::living::Creature;
use engine::names::body_of;
use engine::rules::Rules;
use engine::world::World;

/// What every word in a name means.
const PREFIXES: [(&str, &str); 17] = [
    ("Amphi", "an animal at home both in water and on land"),
    ("Dendro", "over a quarter of its body is wood"),
    ("Toxo", "poisonous (poison over 1)"),
    ("Theco", "well armored (armor over 2)"),
    ("Lepido", "scales seal over a quarter of its skin"),
    ("Acantho", "long spikes (attack over 5)"),
    ("Onycho", "claws (grip over 0.3)"),
    ("Kerato", "has antennae to smell with"),
    ("Myria", "more than 7 limbs"),
    ("Poly", "4 to 7 limbs"),
    ("Mega", "sees far (over 130)"),
    ("Oxy", "small spikes (attack up to 5)"),
    ("Rhizo", "big roots (roots over 4)"),
    ("Macro", "gathers a lot of light (over 45)"),
    ("Titano", "a big body (mass over 20)"),
    ("Micro", "a tiny body (mass under 4)"),
    ("Proto", "nothing striking about its body"),
];
const SUFFIXES: [(&str, &str); 6] = [
    ("monas", "has leaves and a mouth"),
    ("phyton", "has leaves and roots, but no mouth"),
    ("phycus", "has leaves, but no roots or mouth"),
    ("ichthys", "an animal with a mouth and fins, but no limbs"),
    ("therium", "an animal with a mouth"),
    ("bacter", "has no leaves or mouth"),
];
const ORGANS: [(&str, &str); 22] = [
    ("flagell", "a flagellum"),
    ("pinn", "fins"),
    ("ped", "limbs"),
    ("ungul", "claws"),
    ("branchi", "gills"),
    ("stom", "a mouth"),
    ("ethm", "a filter"),
    ("spin", "spikes"),
    ("ocul", "eyes"),
    ("antenn", "antennae"),
    ("foli", "leaves"),
    ("radic", "roots"),
    ("lign", "wood"),
    ("squam", "scales"),
    ("glandul", "glands"),
    ("loric", "armor"),
    ("aur", "ears"),
    ("vibriss", "whiskers"),
    ("tentacul", "tentacles"),
    ("hyph", "threads"),
    ("carp", "fruit"),
    ("hapt", "a holdfast"),
];

/// What a name says of the body, the parts and the kind, each as the word and its meaning.
fn meanings(species: &str) -> [(String, String); 3] {
    let (genus, organs) = body_of(species).split_once(' ').unwrap_or((species, ""));
    let (suffix, kind) = SUFFIXES.iter().find(|(word, _)| genus.ends_with(word)).copied().unwrap_or(("", "not known"));
    let prefix = genus.strip_suffix(suffix).unwrap_or(genus);
    let body = PREFIXES.iter().find(|(word, _)| *word == prefix).map_or("not known", |(_, meaning)| meaning);
    // Some stems have an o in them, so they are looked for rather than split off.
    let (mut rest, mut parts) = (organs.strip_suffix("atus").unwrap_or(""), vec![]);
    while let Some((stem, part)) = ORGANS.iter().find(|(s, _)| rest.strip_prefix(s).is_some_and(|r| r.is_empty() || r.starts_with('o'))) {
        parts.push(*part);
        rest = rest[stem.len()..].strip_prefix('o').unwrap_or("");
    }
    let parts = if parts.is_empty() { "no other parts".into() } else { parts.join(", ") };
    [(prefix.into(), body.into()), (organs.into(), parts), (suffix.into(), kind.into())]
}

/// What a creature is born with, in numbers. Nothing here changes during its life.
fn makeup(d: &Design) -> Vec<(String, f64)> {
    let mut found: Vec<(String, f64)> = vec![
        ("Genes".into(), d.dna.len() as f64),
        ("Hue".into(), d.hue * 360.0),
        ("Mutation rate".into(), mutability(&d.dna)),
        ("Can live about".into(), d.longevity),
    ];
    found.extend(KINDS.iter().zip(d.plan).map(|(kind, n)| (format!("{}{} parts", kind[..1].to_uppercase(), &kind[1..]), n as f64)));
    found.extend(measures(&d.adult).map(|(name, value)| (name.to_string(), value)));
    if d.adult.light > 0.0 {
        found.extend([("Space its seeds need".into(), d.spacing), ("Seeds fly up to".into(), d.seed_range)]);
    }
    found.push(("Neurons".into(), d.nerves.neurons.len() as f64));
    for (from, to, weight) in &d.nerves.wires {
        let name = format!("Wire: {}", wire_name(*from, *to));
        match found.iter_mut().find(|(other, _)| *other == name) {
            Some((_, sum)) => *sum += weight,
            None => found.push((name, *weight)),
        }
    }
    found
}

/// The one closest to the middle of its kind in everything it can do.
fn typical<'a>(kind: &[&'a Creature]) -> Option<&'a Creature> {
    let all: Vec<Vec<f64>> = kind.iter().map(|c| measures(&c.design.adult).map(|(_, value)| value).collect()).collect();
    let middle: Vec<f64> = (0..all.first()?.len())
        .map(|i| {
            let mut values: Vec<f64> = all.iter().map(|own| own[i]).collect();
            values.sort_by(f64::total_cmp);
            (values[(values.len() - 1) / 2] + values[values.len() / 2]) / 2.0
        })
        .collect();
    let odd = |own: &[f64]| own.iter().zip(&middle).map(|(v, m)| (v - m).abs() / (m.abs() + 0.1)).sum::<f64>();
    (0..kind.len()).min_by(|a, b| odd(&all[*a]).total_cmp(&odd(&all[*b]))).map(|i| kind[i])
}

fn number(value: f64) -> String {
    let text = format!("{value:.2}");
    match text.trim_end_matches('0').trim_end_matches('.') {
        "0" | "-0" => "–".into(),
        text => text.replace('-', "−"),
    }
}

/// `old` and `new` each come with a name. `caption` says which one `old` is.
fn differences(old: (&Design, &str), new: (&Design, &str), story: &str, caption: &str, rules: &Rules) -> String {
    let ((old, old_name), (new, new_name)) = (old, new);
    let titles = ["Body", "Parts", "Kind"].into_iter().zip(meanings(old_name).into_iter().zip(meanings(new_name)));
    let mut named: String = titles
        .filter(|(_, (was, now))| was != now)
        .map(|(title, ((was, before), (now, after)))| {
            format!(
                r#"<li><b>{title}</b>: <i>{was}</i> → <i>{now}</i><div class="dim"><i>{was}</i>: {before}<br><i>{now}</i>: {after}</div></li>"#
            )
        })
        .collect();
    if named.is_empty() && old_name != new_name {
        named =
            "<li><b>Breeding</b>: they have the same parts, but have grown too different to have young together, or hardly ever do</li>"
                .into();
    }
    let (before, after) = (makeup(old), makeup(new));
    let value = |all: &[(String, f64)], name: &str| all.iter().find(|(other, _)| other == name).map_or(0.0, |(_, value)| *value);
    let mut names: Vec<&str> = before.iter().map(|(name, _)| name.as_str()).collect();
    names.extend(after.iter().map(|(name, _)| name.as_str()).filter(|name| !before.iter().any(|(other, _)| other == name)));
    let mut rows: Vec<(f64, &str, String, String)> = vec![];
    for name in &names {
        let (a, b) = (value(&before, name), value(&after, name));
        let gap = (b - a).abs();
        let change = if *name == "Hue" { gap.min(360.0 - gap) / 360.0 } else { gap / a.abs().max(b.abs()) };
        if number(a) != number(b) {
            rows.push((change, name, number(a), number(b)));
        }
    }
    rows.sort_by(|a, b| b.0.total_cmp(&a.0));
    let same = names.len() - rows.len();
    let table: String = rows.iter().map(|(_, name, a, b)| format!("<tr><td>{name}</td><td>{a}</td><td>{b}</td></tr>")).collect();

    let picture = |d: &Design, name: &str, what: &str| {
        format!("<figure>{}<figcaption><i>{name}</i><br>{what}</figcaption></figure>", svg(&d.parts, 0, rules))
    };
    let mut html =
        format!(r#"<p>{story}</p><div class="pair">{}{}</div>"#, picture(old, old_name, caption), picture(new, new_name, "this one"));
    html += &if named.is_empty() {
        "<p>They have the same name.</p>".into()
    } else {
        format!(r#"<h3>Why it has another name</h3><ul class="reasons">{named}</ul>"#)
    };
    let (was, now) = (looks(&old.parts, rules), looks(&new.parts, rules));
    if was != now {
        html += &format!(r#"<p>Looks: {was} → {now}. <span class="note">Looks vary within a species too.</span></p>"#);
    }
    html += &if rows.is_empty() {
        "<p>Nothing they were born with differs.</p>".into()
    } else {
        format!(
            r#"<h3>Everything that differs</h3><table class="diff"><tr><th>Biggest change first</th><th>Other</th><th>This one</th></tr>{table}</table>"#
        )
    };
    html + &format!(r#"<p class="note">{same} other traits are the same.</p>"#)
}

/// A living creature beside a typical one of another living species, or, with no species given, beside the last of its line before it was
/// its own species. As HTML.
pub fn compare(w: &World, id: u64, species: &str) -> String {
    let living = || w.living.iter().map(|i| &w.bodies[*i]);
    let Some(c) = living().find(|c| c.id == id) else {
        return "<p>That creature has died, so it can’t be compared.</p>".into();
    };
    let this = (&*c.design, &*c.species);
    if !species.is_empty() {
        let others: Vec<&Creature> = living().filter(|o| o.id != id && *o.species == *species).collect();
        return match typical(&others) {
            None => "<p>None of that species are alive now.</p>".into(),
            Some(other) => {
                let story = format!("Beside a typical living <i>{}</i>.", other.species);
                differences((&other.design, &other.species), this, &story, "typical", &w.rules)
            }
        };
    }
    let own = w.family.line(id).and_then(|at| w.family.split(w.family.lines[at].split)).map(|at| &w.family.splits[at]);
    let from = own.and_then(|own| w.family.split(own.parent)).map(|at| &w.family.splits[at].species);
    match (own, from) {
        (Some(own), Some(from)) => {
            let Some(before) = &own.before else {
                return format!(
                    "<p>It came from <i>{from}</i>, but what its last ancestor of that kind was like isn’t on record. Pick a living species above to compare it with.</p>"
                );
            };
            let since = c.generation - before.generation;
            let ago = match since {
                _ if own.id == id => "and is this very creature".into(),
                1 => "1 generation before this one".into(),
                _ => format!("{since} generations before this one"),
            };
            let born = crate::report::whole(own.born);
            let story = format!("It came from <i>{from}</i>. The first <i>{}</i> in its line was born at tick {born}, {ago}.", c.species);
            differences((&Design::new(before.dna.clone(), &w.rules), from), this, &story, "its last ancestor", &w.rules)
        }
        _ => "<p>This is one of the first kinds of life here, so it didn’t come from another species. Pick a living species above to compare it with.</p>".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use engine::names;
    use engine::settings::Settings;

    #[test]
    fn every_word_in_a_name_has_a_meaning() {
        assert!(names::PREFIXES.iter().zip(PREFIXES).all(|((word, _), (known, _))| *word == known));
        assert!(names::ORGANS.iter().zip(ORGANS).all(|((_, stem), (known, _))| *stem == known));
        let parts: Vec<&str> = ORGANS.iter().map(|o| o.0).collect();
        let [body, organs, kind] = meanings(&format!("Microichthys {}atus caeruleus", parts.join("o")));
        assert_eq!((&*body.1, &*kind.1), ("a tiny body (mass under 4)", "an animal with a mouth and fins, but no limbs"));
        assert_eq!(organs.1, ORGANS.map(|o| o.1).join(", "));
        assert_eq!(
            meanings("Protobacter simplex").map(|m| m.1),
            ["nothing striking about its body", "no other parts", "has no leaves or mouth"]
        );
    }

    #[test]
    fn creatures_are_compared_with_their_ancestors_and_the_living() {
        let mut w = World::new(Settings { seed: 1, ..Rules::usual().usual }, false, Rules::usual());
        while w.tick < 6000 {
            w.step_together();
        }
        let w = World::from_json(&w.to_json()).unwrap(); // as it has to survive a save
        let (mut changed, mut first) = (0, 0);
        for c in w.living.iter().map(|i| &w.bodies[*i]) {
            let html = compare(&w, c.id, "");
            assert!(!html.contains("NaN") && !html.contains("on record") && !html.contains("not known"), "{html}");
            if html.contains("first kinds of life") {
                first += 1;
            } else {
                changed += 1;
                assert!(html.contains("Why it has another name") && html.contains("its last ancestor"), "{html}");
            }
            let beside = compare(&w, c.id, &w.bodies[w.living[0]].species);
            assert!(beside.contains("typical") || beside.contains("None of that species"), "{beside}");
        }
        assert!(changed > 0 && first > 0, "{changed} {first}");
        assert!(compare(&w, 0, "").contains("has died"));
        assert!(compare(&w, w.bodies[w.living[0]].id, "no such").contains("None of that species"));
        let d = &w.bodies[w.living[0]].design;
        assert!(differences((d, "a b"), (d, "a b"), "", "", &w.rules).contains("Nothing they were born with differs"));
    }

    #[test]
    fn numbers_read_well() {
        assert_eq!([0.0, -0.001, 1.0, -2.5, 10.0, 0.126].map(number), ["–", "–", "1", "−2.5", "10", "0.13"]);
    }
}
