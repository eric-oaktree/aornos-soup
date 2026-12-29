//! The pages of the breeder and the zoo. In the breeder you do the choosing: the DNA is in the address, so the back button undoes a
//! generation and a bookmark saves a creature.
use crate::drawing::{close_up, extent, framed};
use crate::panel::{abilities, describe, wiring};
use crate::play::MOST_RELEASED;
use crate::zoo::{encode, Exhibit, Zoo, LONGEST, STARTERS};
use engine::chance::Chance;
use engine::creature::Design;
use engine::genome::{random_gene, Dna};
use engine::nerves::inherit;
use engine::rules::Rules;

const LITTER: usize = 15;
const DRIFT: usize = 24;
/// Genes of a random creature.
const RANDOM: usize = 6;
/// Copies released, unless another number is asked for.
pub const RELEASED: usize = 12;

const LINKS: [(&str, &str); 5] =
    [("World", "/world"), ("Breeder", "/breeder"), ("Zoo", "/zoo"), ("Museum", "/museum"), ("World health", "/health")];

fn escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// A whole page. `heading` is plain text, and so are the names of the links.
fn page(heading: &str, links: &[(&str, String)], content: &str) -> String {
    let own = links.iter().map(|(name, to)| (*name, to.as_str()));
    let links: Vec<String> = own.chain(LINKS).map(|(name, to)| format!(r#"<a href="{to}">{name}</a>"#)).collect();
    let (heading, links) = (escape(heading), links.join(" "));
    format!(
        r#"<!DOCTYPE html>
<html lang="en">
<meta charset="utf-8">
<meta name="viewport" content="width=device-width">
<title>{heading} · Aornos Soup</title>
<link rel="icon" href="/static/logo.svg" type="image/svg+xml">
<script src="/static/theme.js"></script>
<link rel="stylesheet" href="/static/aornos.css">
<link rel="stylesheet" href="/static/pages.css">
<header>
  <div class="brand"><img src="/static/logo.svg" alt=""><h1><span>Aornos Soup</span>{heading}</h1></div>
  {links}
  <label class="theme">Theme <select id="theme"><option value="system">System</option><option value="light">Light</option><option value="dark">Dark</option></select></label>
</header>
{content}
</html>"#
    )
}

pub fn trouble(why: &str) -> String {
    page("That didn’t work", &[], &format!("<p>{}.</p>", escape(why)))
}

/// Creatures side by side, all to the same scale. Each says whether its body plan is that of the one it is compared with.
fn cards(all: &[(String, Design, bool)], rules: &Rules) -> String {
    let side = all.iter().map(|(_, d, _)| extent(&d.parts)).fold(0.0, f64::max);
    let cards = all.iter().map(|(title, d, same)| {
        let change = if *same { "same body plan" } else { r#"<span class="new">new body plan</span>"# };
        let (code, picture) = (encode(&d.dna), framed(&d.parts, side, rules));
        format!(
            r#"<a class="card" href="/breeder?dna={code}">{picture}<div>{title}{change}</div><div class="note">{}</div></a>"#,
            describe(d)
        )
    });
    format!(r#"<div class="grid">{}</div>"#, cards.collect::<String>())
}

fn table(d: &Design) -> String {
    let rows = abilities(&d.adult).map(|(name, value)| format!("<tr><td>{name}</td><td>{value:.1}</td></tr>"));
    format!("<table>{}</table>", rows.collect::<String>())
}

pub fn breed(dna: Dna, rules: &Rules, rng: &mut impl Chance) -> String {
    let code = encode(&dna);
    let parent = Design::new(dna, rules);
    let litter: Vec<_> = (0..LITTER)
        .map(|_| {
            let child = Design::new(inherit(&parent.dna, 1.0, false, rules, rng), rules);
            let same = child.plan == parent.plan;
            (String::new(), child, same)
        })
        .collect();
    let links = [
        ("New litter", format!("/breeder?dna={code}")),
        ("Drift from here", format!("/breeder/drift?dna={code}")),
        ("Random creature", "/breeder/random".into()),
    ];
    let content = format!(
        r#"<main><div class="card">{}<strong>Parent</strong><div class="note">{} genes: {}</div>
<div class="row"><form method="post" action="/breeder/release?dna={code}"><button>Release {RELEASED} into the world</button></form>
<form method="post" action="/breeder/keep?dna={code}"><button>Add to zoo</button></form></div>{}{}</div>
<div>{}</div></main>"#,
        close_up(&parent.parts, rules),
        parent.dna.len(),
        describe(&parent),
        table(&parent),
        wiring(&parent, false, rules),
        cards(&litter, rules)
    );
    page("Pick the next parent", &links, &content)
}

/// One random child per generation, with nothing choosing between them.
pub fn drift(dna: Dna, rules: &Rules, rng: &mut impl Chance) -> String {
    let code = encode(&dna);
    let mut line = vec![("Gen 0: ".to_string(), Design::new(dna, rules), true)];
    for step in 1..DRIFT {
        let last = &line[step - 1].1;
        let next = Design::new(inherit(&last.dna, 1.0, false, rules, rng), rules);
        let same = next.plan == last.plan;
        line.push((format!("Gen {step}: "), next, same));
    }
    let links = [("Drift again", format!("/breeder/drift?dna={code}")), ("Back to breeding", format!("/breeder?dna={code}"))];
    page(&format!("{} generations of random drift", DRIFT - 1), &links, &cards(&line, rules))
}

pub fn random(rng: &mut impl Chance) -> Dna {
    (0..RANDOM).map(|_| random_gene(rng)).collect()
}

fn exhibit(e: &Exhibit, rules: &Rules) -> String {
    let d = Design::new(e.dna.clone(), rules);
    let species = if e.name != e.species { format!("<i>{}</i>", escape(&e.species)) } else { String::new() };
    let note = if e.kept.is_some() { describe(&d) } else { escape(&e.origin) };
    format!(
        r#"<a class="card" href="/zoo?id={}">{}<strong>{}</strong><div class="note">{species}</div><div class="note">{note}</div></a>"#,
        e.key,
        close_up(&d.parts, rules),
        escape(&e.name)
    )
}

/// Every creature that was kept, then those that are always there.
pub fn zoo(zoo: &Zoo, rules: &Rules) -> String {
    let kept: String = zoo.kept().iter().map(|e| exhibit(e, rules)).collect();
    let kept = if kept.is_empty() {
        r#"<p>Nothing yet. Pick a creature in the <a href="/world">world</a> or a fossil in the <a href="/museum">museum</a> and choose <b>Add to zoo</b>, or breed one in the <a href="/breeder">breeder</a>.</p>"#.into()
    } else {
        format!(r#"<div class="grid">{kept}</div>"#)
    };
    let starters: String = STARTERS.iter().filter_map(|(key, ..)| zoo.read(key).ok()).map(|e| exhibit(&e, rules)).collect();
    page("Zoo", &[], &format!(r#"<h2>Kept by you</h2>{kept}<h2>Always here</h2><div class="grid">{starters}</div>"#))
}

/// One creature of the zoo, and what can be done with it.
pub fn closely(e: &Exhibit, rules: &Rules) -> String {
    let (d, key) = (Design::new(e.dna.clone(), rules), &e.key);
    let own = match e.kept {
        None => String::new(),
        Some(_) => format!(
            r#"<form method="post" action="/zoo/rename?id={key}"><div class="fields"><label class="note">Name<input name="name" maxlength="{LONGEST}" value="{}"></label><button>Rename</button></div></form>
<details><summary>Remove from zoo</summary><form method="post" action="/zoo/remove?id={key}"><div class="note">This can’t be undone. Those already released stay in their world.</div><button>Remove it</button></form></details>"#,
            escape(&e.name)
        ),
    };
    let species =
        if e.species.is_empty() || e.species == e.name { String::new() } else { format!("<div><i>{}</i></div>", escape(&e.species)) };
    let content = format!(
        r#"<main><div class="card">{}{species}<div class="note">{}</div><div class="note">{} genes: {}</div>
<form method="post" action="/zoo/release?id={key}"><div class="fields"><label class="note">How many<input type="number" name="count" min="1" max="{MOST_RELEASED}" value="{RELEASED}" required></label><button>Release into the world</button></div></form>
<p><a href="/breeder?dna={}">Open in breeder</a></p>{own}</div>
<div class="card wide">{}<h3>Abilities</h3>{}</div></main>"#,
        close_up(&d.parts, rules),
        escape(&e.origin),
        d.dna.len(),
        describe(&d),
        encode(&e.dna),
        wiring(&d, false, rules),
        table(&d)
    );
    page(&e.name, &[], &content)
}
