//! What the pages are told, as JSON.
use crate::drawing::{frame, svg};
use crate::panel::{about, WAYS};
use crate::play::{Play, Sample};
use crate::zoo::Zoo;
use engine::living::{Creature, Thing};
use engine::maths::hypot;
use serde_json::{json, Value};
use std::collections::BTreeMap;

fn round(v: f64, digits: i32) -> f64 {
    let by = [1.0, 10.0, 100.0, 1000.0][digits as usize];
    (v * by).round() / by
}

/// One digit per tile, to keep a message sent many times a second small.
fn digits(values: impl Iterator<Item = f64>) -> String {
    values.map(|v| char::from(b'0' + (v * 10.0).clamp(0.0, 9.0) as u8)).collect()
}

fn alive(p: &Play) -> impl Iterator<Item = &Creature> {
    p.world.living.iter().map(|i| &p.world.bodies[*i])
}

/// How the world is being played.
pub fn playing(p: &Play) -> Value {
    let skip = p.skip.map(|s| json!({"from": s.from, "to": s.to, "seconds": round(s.began.elapsed().as_secs_f64(), 1)}));
    let skipped = p.skipped.map(|s| json!({"number": s.number, "from": s.from, "to": s.to, "seconds": round(s.seconds, 1), "why": s.why}));
    json!({"epoch": p.epoch, "tick": p.world.tick, "alive": p.world.living.len(), "speed": p.speed, "paused": p.paused, "pace": p.pace.round(),
        "skip": skip, "skipped": skipped, "run": p.run, "trouble": p.trouble()})
}

fn samples(p: &Play, whole: bool) -> Vec<Sample> {
    let mut found = if whole { p.whole.clone() } else { p.recent.clone() };
    if let Some(last) = p.recent.last().filter(|last| whole && found.last() != Some(last)) {
        found.push(*last);
    }
    found
}

/// All that moves. Bodies are only sent for creatures with an id above `since`, or that were grazed or grew back after `seen`, the tick that
/// the page last saw. With `plain`, none are: the page makes do with dots.
pub fn state(p: &mut Play, since: u64, seen: i64, epoch: &str, whole: bool, plain: bool) -> Value {
    let since = if epoch == p.epoch { since } else { 0 };
    p.notice();
    let (w, t, rules) = (&p.world, &p.world.terrain, &p.world.rules);
    let year = rules.terrain.year_every;
    let bodies: Vec<Value> = alive(p)
        .filter(|c| !plain && (c.id > since || p.shown[&c.id].1 > seen))
        .map(|c| {
            let parts = &c.design.parts;
            json!({"id": c.id, "svg": svg(parts, p.shown[&c.id].0, rules), "side": round(frame(parts).2 * rules.creatures.scale, 1)})
        })
        .collect();
    let place = |x: f64, y: f64, radius: f64| [x.round(), y.round(), radius.round()];
    json!({
        "play": playing(p),
        "tick": w.tick,
        "epoch": p.epoch,
        "seed": w.settings.seed,
        "seasons": w.settings.seasons,
        "year": w.tick as f64 % year / year,
        "daylight": round(w.daylight(), 2),
        "newest": alive(p).map(|c| c.id).filter(|_| !plain).max().unwrap_or(0).max(since),
        "creatures": alive(p).map(|c| json!([c.id, round(c.x, 1), round(c.y, 1), c.facing.round(), round(c.form.scale, 2), (c.design.hue * 360.0).round(), round(c.form.radius, 1)])).collect::<Vec<_>>(),
        "bodies": bodies,
        "remains": w.remains.iter().filter(|r| r.alive()).map(|r| {
            [r.x.round(), r.y.round(), round(r.radius * r.health / r.full_health, 1), round(r.woody, 1)]
        }).collect::<Vec<_>>(),
        "history": samples(p, whole),
        "moisture": digits(t.moisture.iter().copied()),
        "fertility": digits(t.fertility.iter().copied()),
        "broth": digits(t.broth.iter().map(|b| b / rules.terrain.most_broth)),
        "ways": WAYS.iter().map(|(_, title)| format!("{title}s")).collect::<Vec<_>>(),
        "storms": t.storms.iter().map(|s| place(s.x, s.y, s.radius)).collect::<Vec<_>>(),
        "blooms": t.blooms.iter().map(|b| {
            let [x, y, radius] = place(b.x, b.y, b.radius);
            [x, y, radius, round(b.strength(rules), 2)]
        }).collect::<Vec<_>>(),
        "pools": t.pools.iter().map(|b| place(b.x, b.y, b.radius)).collect::<Vec<_>>(),
        "origins": p.origins(),
        "start": w.settings.start,
        "light_found": w.light_found,
        "sea": round(t.sea, 3),
    })
}

/// What stays as it is.
pub fn ground(p: &Play) -> Value {
    let (t, rules) = (&p.world.terrain, &p.world.rules);
    let (tile, slow) = (rules.terrain.tile, rules.terrain.current / 10.0);
    let middle = |i: usize| (((i % t.columns) as f64 + 0.5) * tile, ((i / t.columns) as f64 + 0.5) * tile);
    let flows: Vec<_> = (0..t.columns * t.rows).map(middle).map(|(x, y)| (x, y, t.current(x, y, rules))).collect();
    let streaks =
        flows.iter().enumerate().filter(|(i, (_, _, flow))| (i % t.columns + i / t.columns) % 2 == 0 && hypot(flow.0, flow.1) > slow);
    json!({
        "ground": p.epoch, "water": t.water, "width": t.width, "height": t.height, "columns": t.columns, "rows": t.rows, "wraps": t.wraps,
        "heights": t.ground.iter().map(|v| round(*v, 3)).collect::<Vec<_>>(),
        "rock": t.rock,
        // How fast the water goes in each tile, and streaks to show it: where one is, and which way that goes.
        "paces": flows.iter().map(|(_, _, flow)| round(hypot(flow.0, flow.1), 3)).collect::<Vec<_>>(),
        "currents": streaks.map(|(_, (x, y, flow))| [x.round(), y.round(), round(flow.0, 2), round(flow.1, 2)]).collect::<Vec<_>>(),
        "rainfall": t.rainfall.iter().map(|v| round(*v, 2)).collect::<Vec<_>>(),
    })
}

/// The living species of each of `WAYS`, then of everything in water, as [name, ids], most common first.
pub fn species(p: &Play) -> Value {
    let (t, rules) = (&p.world.terrain, &p.world.rules);
    let mut groups: Vec<BTreeMap<&str, Vec<u64>>> = vec![BTreeMap::new(); WAYS.len() + 1];
    for c in alive(p) {
        let role = c.role(rules);
        let way = WAYS.iter().position(|(way, _)| *way == role).expect("every role is a way of life");
        groups[way].entry(&c.species).or_default().push(c.id);
        if t.depth[t.tile(c.x, c.y, rules)] > 0.3 {
            groups[WAYS.len()].entry(&c.species).or_default().push(c.id);
        }
    }
    let sorted = groups.into_iter().map(|group| {
        let mut found: Vec<_> = group.into_iter().collect();
        found.sort_by_key(|(_, ids)| std::cmp::Reverse(ids.len()));
        found
    });
    json!(sorted.collect::<Vec<_>>())
}

pub fn creature(p: &Play, id: u64, zoo: &Zoo) -> Value {
    match alive(p).find(|c| c.id == id) {
        None => json!({"alive": false, "html": ""}),
        Some(c) => {
            json!({"alive": true, "kept": zoo.has(&c.design.dna), "name": *c.species, "html": about(c, p.origins(), &p.world.rules)})
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::saves::{tests::Folder, Keeper};
    use engine::rules::Rules;
    use std::path::PathBuf;

    #[test]
    fn bodies_are_sent_once_and_never_during_a_skip() {
        let folder = Folder::new("bodies");
        let mut p = Play::new(engine::settings::Settings { seed: 1, ..Rules::usual().usual }, Keeper::new(folder.0.clone()));
        let count = |v: &Value| v["bodies"].as_array().unwrap().len();
        let (everyone, epoch) = (p.world.living.len(), p.epoch.clone());
        let plain = state(&mut p, 0, 0, &epoch, false, true);
        assert_eq!((count(&plain), plain["newest"].as_u64()), (0, Some(0)));
        let first = state(&mut p, 0, 0, &epoch, false, false);
        assert_eq!(count(&first), everyone);
        let newest = first["newest"].as_u64().unwrap();
        assert_eq!(count(&state(&mut p, newest, 0, &epoch, false, false)), 0);
        assert_eq!(count(&state(&mut p, newest, 0, "another", false, false)), everyone, "a page that saw another world");
        for _ in 0..600 {
            p.world.step_together();
        }
        let now = state(&mut p, newest, 0, &epoch, false, false);
        let newborn = p.world.living.iter().filter(|i| p.world.bodies[**i].id > newest).count();
        assert!(newborn > 0 && count(&now) >= newborn);
    }

    #[test]
    fn everyone_can_be_told_about() {
        let folder = Folder::new("told");
        let mut p = Play::new(engine::settings::Settings { seed: 1, ..Rules::usual().usual }, Keeper::new(folder.0.clone()));
        for _ in 0..2500 {
            p.world.step_together();
        }
        let zoo = Zoo::new(PathBuf::from("none"));
        for i in p.world.living.clone() {
            let id = p.world.bodies[i].id;
            let told = creature(&p, id, &zoo)["html"].as_str().unwrap().to_string();
            assert!(told.contains("Nervous system") && !told.contains("NaN") && !told.contains("inf"), "{told}");
        }
        assert_eq!(species(&p).as_array().unwrap().len(), WAYS.len() + 1);
    }
}
