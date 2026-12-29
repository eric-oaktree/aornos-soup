//! A world that is saved and loaded goes on exactly as if it had never stopped.
use engine::look::look;
use engine::rules::Rules;
use engine::settings::{Settings, Start};
use engine::world::World;

fn check(settings: Settings, rules: Rules, before: usize, after: usize) {
    let mut w = World::new(settings, false, rules);
    w.use_exactly(4);
    for _ in 0..before {
        w.step_together();
    }
    assert!(!w.free.is_empty() && !w.living.is_empty(), "too young to test anything");
    let saved = w.to_json();
    let mut again = World::from_json(&saved).unwrap();
    assert_eq!(look(&w), look(&again));
    assert!(again.to_json() == saved, "saving it again gives another save");
    for tick in 0..after {
        w.step_together();
        again.step_together();
        assert!(tick % 100 != 0 || look(&w) == look(&again), "different {tick} ticks later");
    }
    // Everything, down to who remembers whom.
    assert!(w.to_json() == again.to_json(), "different in the end");
}

fn usual(seed: u64) -> Settings {
    Settings { seed, ..Rules::usual().usual }
}

#[test]
fn a_young_world_goes_on() {
    check(usual(1), Rules::usual(), 700, 700);
}

#[test]
fn a_world_with_hunters_goes_on() {
    check(Settings { start: Start::Classic, ..usual(2) }, Rules::usual(), 400, 400);
}

#[test]
fn an_older_world_with_walls_goes_on() {
    check(Settings { width: 1000.0, height: 700.0, wrap: false, ..usual(3) }, Rules::usual(), 9000, 1200);
}

#[test]
fn a_save_remembers_its_rules() {
    let mut rules = Rules::usual();
    rules.world.rot *= 2.0;
    rules.world.light *= 1.1;
    check(usual(4), rules, 500, 500);
}

#[test]
fn a_damaged_save_is_an_error() {
    let mut w = World::new(usual(1), false, Rules::usual());
    w.step_together();
    let saved = String::from_utf8(w.to_json()).unwrap();
    for (from, to) in [
        ("\"tick\":1,", ""),
        ("\"slot\":1,", "\"slot\":0,"),
        ("\"slot\":1,", "\"slot\":99999,"),
        ("\"wear\":[{}", "\"wear\":["),
        ("\"lines\":[[1,", "\"lines\":[[0,"),
    ] {
        assert!(saved.contains(from), "{from}");
        assert!(World::from_json(saved.replacen(from, to, 1).as_bytes()).is_err(), "{from} -> {to}");
    }
    assert!(World::from_json(&saved.as_bytes()[..saved.len() / 2]).is_err());
}

#[test]
fn a_save_without_a_chronicle_starts_one() {
    let mut w = World::new(usual(1), false, Rules::usual());
    (0..500).for_each(|_| w.step_together());
    let mut saved: serde_json::Value = serde_json::from_slice(&w.to_json()).unwrap();
    assert!(saved.as_object_mut().unwrap().remove("chronicle").is_some());
    let mut again = World::from_json(&serde_json::to_vec(&saved).unwrap()).unwrap();
    (0..150).for_each(|_| again.step_together());
    assert_eq!((w.chronicle.since, again.chronicle.since), (Some(100), Some(600)));
    assert!(!w.chronicle.champions.is_empty() && w.chronicle.firsts.contains_key("a broth feeder"));
}
