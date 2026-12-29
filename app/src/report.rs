//! A world in words and tables, for a person or an LLM to read.
use crate::museum::{add_tags, by_species, thin, tree, Dig, Facts, Node, Notes};
use crate::panel::way;
use engine::body::KINDS;
use engine::chronicle::{ABILITIES, FEATS};
use engine::living::Role;
use engine::museum::{Fossil, MOST_FOSSILS};
use engine::nerves::{ACTIONS, SENSES};
use std::collections::{HashMap, HashSet};
use std::fmt::Write;

/// Most fossils and species listed.
const FOSSILS: usize = 150;
const SPECIES: usize = 40;
/// Most wires listed of each fossil.
const WIRES: usize = 4;
/// Rows in the table of history.
const ROWS: usize = 40;
const FOODS: [&str; 6] = ["light", "plants", "fruit", "animals", "remains", "broth"];

/// A whole number with commas.
pub fn whole(n: i64) -> String {
    let digits = n.abs().to_string();
    let groups: Vec<&str> = digits.as_bytes().rchunks(3).rev().map(|g| std::str::from_utf8(g).expect("digits")).collect();
    format!("{}{}", if n < 0 { "-" } else { "" }, groups.join(","))
}

fn table(heads: &[&str], rows: impl Iterator<Item = Vec<String>>) -> String {
    let mut out = format!("| {} |\n|{}\n", heads.join(" | "), "---|".repeat(heads.len()));
    rows.for_each(|row| _ = writeln!(out, "| {} |", row.join(" | ")));
    out
}

fn parts(facts: &Facts) -> String {
    let some = facts.plan.iter().zip(KINDS).filter(|(n, _)| **n > 0);
    some.map(|(n, kind)| format!("{n} {kind}")).collect::<Vec<_>>().join(", ")
}

/// Its share of energy from each source, over its life.
fn diet(f: &Fossil) -> String {
    let total: f64 = f.eaten.iter().sum();
    let mut some: Vec<_> = f.eaten.iter().zip(FOODS).filter(|(much, _)| **much / total >= 0.005).collect();
    some.sort_by(|a, b| b.0.total_cmp(a.0));
    some.iter().map(|(much, food)| format!("{:.0}% {food}", 100.0 * *much / total)).collect::<Vec<_>>().join(", ")
}

/// What its genes added to the wiring that everything has, the strongest first, and how many more there are if that is over `most`.
fn wiring(facts: &Facts, most: usize) -> String {
    let neuron = |slot: usize| if slot == 0 { "mood".to_string() } else { format!("neuron {slot}") };
    let named = |names: &[&str], i: usize| names.get(i).map_or_else(|| neuron(i - names.len()), |name| name.to_string());
    let mut own = facts.wires.clone();
    own.sort_by(|a, b| b.2.abs().total_cmp(&a.2.abs()));
    let more = own.len().saturating_sub(most);
    let wires =
        own.iter().take(most).map(|(from, to, weight)| format!("{} → {} {weight:+.1}", named(&SENSES, *from), named(&ACTIONS, *to)));
    let more = (more > 0).then(|| format!("{more} more"));
    wires.chain(more).collect::<Vec<_>>().join("; ")
}

fn jaw(facts: &Facts) -> &'static str {
    match facts.stat("digest_flesh") - facts.stat("digest_leaf") {
        _ if facts.stat("bite") == 0.0 => "none",
        lean if lean > 0.3 => "long and narrow",
        lean if lean < -0.3 => "short and broad",
        _ => "in between",
    }
}

/// How many living descend from each, counting through those below it in the tree.
fn descendants(nodes: &[Node]) -> HashMap<&str, usize> {
    let mut total: HashMap<&str, usize> = nodes.iter().map(|n| (n.id.as_str(), n.living.unwrap_or(0))).collect();
    for n in nodes.iter().rev() {
        let own = total[n.id.as_str()];
        if let Some(above) = n.parent.as_deref().and_then(|parent| total.get_mut(parent)) {
            *above += own;
        }
    }
    total
}

/// How many are alive, how many of the first ones they come from, and when the last ancestor that all share was born.
fn ancestry(dig: &Dig) -> (usize, usize, Option<i64>) {
    let family = &dig.family;
    let up = family.parents();
    let mut below = vec![0; up.len()];
    dig.living.iter().filter_map(|(id, _)| family.line(*id)).for_each(|at| below[at] += 1);
    for i in (0..up.len()).rev() {
        if let Some(parent) = up[i] {
            below[parent] += below[i];
        }
    }
    let founders = (0..up.len()).filter(|i| up[*i].is_none() && below[*i] > 0).count();
    let shared = (0..up.len()).filter(|i| below[*i] == dig.living.len()).map(|i| family.lines[i].born).max();
    (dig.living.len(), founders, shared.filter(|_| !dig.living.is_empty()))
}

/// The world as Markdown. Without `truth` it holds only what could be learned by digging.
pub fn report(dig: &Dig, truth: bool, notes: &mut Notes) -> String {
    let facts = notes.measure(dig);
    let (s, r) = (&dig.settings, &dig.rules);
    let mut nodes = tree(dig);
    add_tags(&mut nodes, dig, &facts);
    let species = by_species(nodes.clone(), dig, &facts, "", SPECIES);
    let nodes = thin(nodes, FOSSILS);
    let mut dug: Vec<(&Node, &Fossil, &Facts)> =
        nodes.iter().filter_map(|n| n.fossil.map(|at| (n, &*dig.fossils[at], &*facts[at]))).collect();
    dug.sort_by_key(|(_, f, _)| (f.born, f.id));
    let kinds = dig.fossils.iter().map(|f| &f.species).collect::<HashSet<_>>().len();
    let listed = if dug.len() < dig.fossils.len() {
        format!(", of which {} are listed: the notable ones, then the first and last of as many species as fit", dug.len())
    } else {
        String::new()
    };

    let mut out = format!(
        "# Evolution of a world with seed {}

This is a record of simulated life after {} ticks, in a world of {} by {}{}. Nothing here was designed or scored: creatures grow from
DNA, and spread only by gathering enough energy to breed. How long they can live evolves too; the first ones lived about 1,500 ticks.

**If you are asked to summarize it:** pick out the most interesting and most successful creatures, tell the story of how they came about,
and cite ids and ticks. {}Say when something is a guess. Names are invented, and tell of the body. The second word lists the parts, as in
flagellobranchiatus (a flagellum and gills), or is simplex when there are none beyond what the first word tells. The first word ends with
what the body could live by: -phycus leaves but no roots, -phyton leaves and roots, -monas leaves and a mouth, -ichthys a mouth and fins but
no limbs, -therium any other animal with a mouth, -bacter no leaves or mouth. A color as a third word tells species apart that have the same
parts but can hardly breed with each other. Names don't tell what a creature really ate; its way of life does. A mixed feeder lives mainly
on light, but gets over {:.0}% of its energy by eating. Broth is food dissolved in the water. In a world that begins from specks, all life
descends from cells that lived on broth, until one of them grew the first leaf.

# Part 1: the fossil record

What a paleontologist could know. Only a small share of the dead fossilize: wet ground keeps more, animals are favored, and the newborn
never do. At most {} are kept, spread over all of history. {} fossils of {} species have been found{listed}.
",
        s.seed,
        whole(dig.tick),
        s.width,
        s.height,
        if s.wrap { ", whose edges join" } else { " with walls" },
        if truth { "Compare what the fossils suggest with what really happened. " } else { "" },
        100.0 * r.creatures.mixed,
        whole(MOST_FOSSILS as i64),
        whole(dig.fossils.len() as i64),
        whole(kinds as i64),
    );

    let number = |n: &Node, name: &str| n.more.get(name).and_then(|v| v.as_i64()).unwrap_or(0);
    let mut bars: Vec<&Node> = species.iter().filter(|n| n.kind == "species").collect();
    bars.sort_by_key(|n| (n.born, &n.id));
    let bars = bars.into_iter().map(|n| {
        let roles = n.more["roles"].as_array().into_iter().flatten();
        let ways = roles.map(|pair| format!("{} {}", pair[1], pair[0].as_str().and_then(Role::named).map_or("", way).to_lowercase()));
        let mut row = vec![
            n.label.clone(),
            n.parent.clone().unwrap_or_default(),
            format!("{}-{}", n.born, number(n, "last")),
            number(n, "finds").to_string(),
            number(n, "under").to_string(),
        ];
        if truth {
            row.push(ways.collect::<Vec<_>>().join(", "));
            row.push(number(n, "arose").to_string());
            row.push(n.living.unwrap_or(0).to_string());
        }
        row
    });
    let mut heads = vec!["species", "came from", "found from-to", "fossils", "species below it"];
    if truth {
        heads.extend(["ways of life", "times evolved", "alive now"]);
    }
    let _ = write!(
        out,
        "\n## Main branches\n\nThe main species from every stretch of time. \"Came from\" is the nearest one above it that is listed.\n\n{}",
        table(&heads, bars)
    );

    let rows = dug.iter().map(|(n, f, facts)| {
        vec![
            n.id.clone(),
            n.label.clone(),
            n.parent.clone().unwrap_or_default(),
            format!("{}-{}", f.born, f.died),
            f.found.clone(),
            facts.stat("mass").to_string(),
            jaw(facts).into(),
            parts(facts),
            n.tags.iter().map(|(_, tag)| tag.as_str()).collect::<Vec<_>>().join(", "),
        ]
    });
    let heads = ["id", "name", "ancestor", "lived", "found in", "mass", "jaw", "parts", "notable"];
    let _ = write!(
        out,
        "\n## Fossils\n\n\"Ancestor\" is the nearest one known. \"Inferred\" ones are where lines meet, but were never found.\n\n{}",
        table(&heads, rows)
    );
    let inferred: Vec<String> = (nodes.iter().filter(|n| n.kind == "inferred"))
        .map(|n| format!("{} (born {}, from {})", n.id, n.born, n.parent.as_deref().unwrap_or("")))
        .collect();
    if !inferred.is_empty() {
        let _ = writeln!(out, "\n**Inferred ancestors:** {}", inferred.join("; "));
    }
    if truth {
        out += &history(dig, &nodes, &dug);
    }
    out
}

/// The second part: the simulation's own records.
fn history(dig: &Dig, nodes: &[Node], dug: &[(&Node, &Fossil, &Facts)]) -> String {
    let (known, r) = (&dig.chronicle, &dig.rules.chronicle);
    let total = descendants(nodes);
    let rows = dug.iter().map(|(n, f, facts)| {
        vec![
            n.id.clone(),
            way(f.role).to_lowercase(),
            f.generation.to_string(),
            f.children.to_string(),
            total[n.id.as_str()].to_string(),
            f.cause.clone(),
            diet(f),
            wiring(facts, WIRES),
        ]
    });
    let heads =
        ["id", "way of life", "generation", "children", "living descendants", "died", "energy from", "strongest nerve wiring of its own"];
    let mut out = format!(
        "\n# Part 2: what really happened\n\nThe simulation's own records, which no fossil hunter would have.\n\n## The truth about each fossil\n\n{}",
        table(&heads, rows)
    );

    let (living, founders, shared) = ancestry(dig);
    let shared = match shared {
        Some(born) => format!("All of them share an ancestor born at tick {}.", whole(born)),
        None => "They do not all share one ancestor.".into(),
    };
    let (living, founders) = (whole(living as i64), whole(founders as i64));
    let _ = writeln!(out, "\n## Ancestry\n\n{living} creatures are alive, descended from {founders} of the first arrivals. {shared}");
    if let Some(since) = known.since.filter(|since| *since > r.every as i64) {
        let _ = writeln!(
            out,
            "\n**This world was saved before its history was recorded.** What follows only covers tick {} and later, so a \"first\" may have happened \
             long before.",
            whole(since)
        );
    }

    let group = format!("{} or more", r.group);
    let mut firsts: Vec<_> = known.firsts.iter().collect();
    firsts.sort_by_key(|(what, seen)| (seen.0, *what));
    let rows = firsts
        .iter()
        .map(|(what, (one, many))| vec![what.to_string(), one.to_string(), many.map_or("never".into(), |many| many.to_string())]);
    let _ = write!(
        out,
        "\n## Firsts\n\nWhen each thing was first seen, and first seen in {group} at once (checked every {} ticks).\n\n{}",
        r.every,
        table(&["first", "one", &group], rows)
    );
    let missing: Vec<&str> = ABILITIES.iter().map(|(what, _)| *what).filter(|what| !known.firsts.contains_key(*what)).collect();
    if !missing.is_empty() {
        let _ = writeln!(out, "\nNever seen: {}.", missing.join("; "));
    }

    out += "\n## Record holders\n\nOut of every creature that lived past its first moments, fossil or not.\n";
    let found: HashSet<u64> = dig.fossils.iter().map(|f| f.id).collect();
    for (feat, _) in FEATS {
        let _ = writeln!(out, "\n### {}{}\n", feat[..1].to_uppercase(), &feat[1..]);
        let best = known.champions.get(feat).map_or(&[][..], |best| best);
        for (score, f) in best {
            let facts = Facts::new(f, &dig.rules);
            let own = Some(wiring(&facts, usize::MAX)).filter(|own| !own.is_empty()).unwrap_or("none".into());
            let _ = writeln!(
                out,
                "- **{}**: {} (id {}, {}, generation {}, lived {}-{}, {} children, mass {} when grown). Parts: {}. Energy: {}. Own nerve wiring: {own}. {}",
                (score * 10.0).round() / 10.0,
                f.species,
                f.id,
                way(f.role).to_lowercase(),
                f.generation,
                f.born,
                f.died,
                f.children,
                facts.stat("mass"),
                parts(&facts),
                diet(f),
                if found.contains(&f.id) { "Fossilized." } else { "Left no fossil." },
            );
        }
        if best.is_empty() {
            out += "- Nobody.\n";
        }
    }
    if !known.arrivals.is_empty() {
        let last = known.arrivals.iter().rev().take(50).rev();
        let some: Vec<String> =
            last.map(|(tick, role, water)| format!("{} {}s at {tick}", if *water { "water" } else { "land" }, role.name())).collect();
        let _ = writeln!(out, "\n## Rescues\n\nWhen a way of life died out, a few wanderers were added, lately: {}.", some.join(", "));
    }

    let mut rows: Vec<&(i64, _)> = known.samples.iter().step_by(known.samples.len().div_ceil(ROWS).max(1)).collect();
    if rows.last().map(|row| row.0) != known.samples.last().map(|row| row.0) {
        rows.extend(known.samples.last());
    }
    let heads: Vec<&str> = dig.columns.clone();
    let rows = rows.iter().map(|(_, sample): &&(i64, std::collections::BTreeMap<String, f64>)| {
        heads.iter().map(|name| sample.get(*name).map_or(String::new(), f64::to_string)).collect()
    });
    let _ = write!(
        out,
        "\n## History\n\nCounts of living creatures, and the share of the energy they earned in their lives from each source. \"Dead mass\" is uneaten remains.\n\n{}",
        table(&heads, rows)
    );
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::museum::tests::dig;

    #[test]
    fn reports_are_whole_and_keep_the_truth_apart() {
        let dig = dig(9000);
        let mut notes = Notes::default();
        let (all, digging) = (report(&dig, true, &mut notes), report(&dig, false, &mut notes));
        assert!(digging.contains("## Main branches") && !digging.contains("Part 2") && !digging.contains("alive now"));
        for part in ["## The truth about each fossil", "## Ancestry", "## Firsts", "## Record holders", "### Most children", "## History"] {
            assert!(all.contains(part), "{part}");
        }
        assert!(!all.contains("NaN") && !all.contains("inf%") && !all.contains("before its history"));
        // Every table has as many cells in each row as in its head.
        let mut width = None;
        for line in all.lines() {
            if !line.starts_with('|') {
                width = None;
                continue;
            }
            let cells = line.matches('|').count();
            assert_eq!(*width.get_or_insert(cells), cells, "{line}");
        }
        let (living, founders, shared) = ancestry(&dig);
        assert!(living == dig.living.len() && founders >= 1 && (founders == 1 || shared.is_none()));
    }

    #[test]
    fn a_world_that_has_hardly_begun_has_a_report() {
        let told = report(&dig(1), true, &mut Notes::default());
        assert!(told.contains("0 fossils of 0 species") && told.contains("- Nobody.") && !told.contains("NaN"));
    }

    #[test]
    fn numbers_have_commas() {
        assert_eq!([0, 999, 1000, 1234567, -1000].map(whole), ["0", "999", "1,000", "1,234,567", "-1,000"]);
    }
}
