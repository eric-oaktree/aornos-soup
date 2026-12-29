//! The pages, and what they ask for.
use crate::compare::compare;
use crate::museum::{self, Dig, Notes};
use crate::play::{Desk, Play, Stage};
use crate::report::whole;
use crate::saves::{self, Why};
use crate::zoo::{decode, encode};
use crate::{breeder, report, settings, view};
use engine::chance::Dice;
use engine::creature::Design;
use engine::genome::Dna;
use engine::names::name;
use engine::rules::Rules;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::Read;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};
use tiny_http::{Header, Method, Request, Response, Server};

const HTML: &str = "text/html; charset=utf-8";
/// (address, type, contents), all built in, so that the program is one file.
const FILES: [(&str, &str, &[u8]); 11] = [
    ("/", HTML, include_bytes!("../pages/world.html")),
    ("/world", HTML, include_bytes!("../pages/world.html")),
    ("/health", HTML, include_bytes!("../pages/health.html")),
    ("/museum", HTML, include_bytes!("../pages/museum.html")),
    ("/static/d3.min.js", "text/javascript; charset=utf-8", include_bytes!("../../d3.min.js")),
    ("/static/pages.css", "text/css; charset=utf-8", include_bytes!("../pages/pages.css")),
    ("/static/aornos.css", "text/css; charset=utf-8", include_bytes!("../../static/aornos.css")),
    ("/static/theme.js", "text/javascript; charset=utf-8", include_bytes!("../../static/theme.js")),
    ("/static/logo.svg", "image/svg+xml", include_bytes!("../../static/logo.svg")),
    ("/static/ibm-plex-sans.woff2", "font/woff2", include_bytes!("../../static/ibm-plex-sans.woff2")),
    ("/static/marcellus.woff2", "font/woff2", include_bytes!("../../static/marcellus.woff2")),
];

/// Most bytes that a form may send.
const MAX_FORM: u64 = 10_000;

type Query = HashMap<String, String>;

/// `%20` and `+` as what they stand for.
fn plain(text: &str) -> String {
    let (bytes, mut out, mut i) = (text.as_bytes(), vec![], 0);
    while i < bytes.len() {
        let code = bytes.get(i + 1..i + 3).filter(|_| bytes[i] == b'%').and_then(|hex| std::str::from_utf8(hex).ok());
        if let Some(byte) = code.and_then(|hex| u8::from_str_radix(hex, 16).ok()) {
            out.push(byte);
            i += 3;
        } else {
            out.push(if bytes[i] == b'+' { b' ' } else { bytes[i] });
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn parse(url: &str) -> (&str, Query) {
    let (path, query) = url.split_once('?').unwrap_or((url, ""));
    let pairs = query.split('&').filter_map(|pair| pair.split_once('='));
    (path, pairs.map(|(name, value)| (plain(name), plain(value))).collect())
}

/// A number from the address, if it is there. It has to make sense.
fn number<T: std::str::FromStr>(query: &Query, name: &str) -> Result<Option<T>, String> {
    let given = query.get(name).filter(|v| !v.is_empty());
    given.map(|v| v.parse().map_err(|_| format!("{name} can’t be “{v}”"))).transpose()
}

/// Look at the museum of a world: the one that is running if `run` is empty or its name, or else one that was saved. `look` is told which.
fn dig<T>(stage: &Stage, run: &str, look: impl FnOnce(&Dig, bool, &mut Notes) -> T) -> Result<T, String> {
    let current = {
        let play = stage.peek()?;
        (run.is_empty() || run == play.run).then(|| Dig::of(&play))
    };
    // The world goes on meanwhile.
    let mut desk = stage.desk.lock().map_err(|_| "the museum is closed, as something went wrong in it")?;
    let Desk { past, notes } = &mut *desk;
    if let Some(dig) = current {
        return Ok(look(&dig, true, notes));
    }
    if past.as_ref().is_none_or(|dig| dig.run != run) {
        let _ = stage.keeper.finish();
        let folder = &stage.keeper.folder;
        let saved = saves::read(folder, run, &saves::farthest(folder, run)?)?;
        *past = Some(Dig::new(&saved.run, &saved.world));
    }
    Ok(look(past.as_ref().expect("it was just opened"), false, notes))
}

/// A report to save as a file: its name and its text.
fn written(stage: &Stage, query: &Query) -> Result<(String, String), String> {
    let truth = !query.contains_key("fossils");
    dig(stage, query.get("run").map_or("", |v| v), |dig, _, notes| {
        let name = format!("seed-{}-tick-{}{}.md", dig.settings.seed, dig.tick, if truth { "" } else { "-fossils" });
        (name, report::report(dig, truth, notes))
    })
}

/// The DNA and species of a living creature, and where it is from.
fn living(stage: &Stage, query: &Query) -> Result<(Dna, String, String), String> {
    let (id, play) = (number::<u64>(query, "id")?.unwrap_or(0), stage.peek()?);
    let w = &play.world;
    let c = w.living.iter().map(|i| &w.bodies[*i]).find(|c| c.id == id).ok_or("that creature has died")?;
    let origin = format!("From the world with seed {} at tick {}, generation {}.", w.settings.seed, whole(w.tick), whole(c.generation));
    Ok((c.design.dna.clone(), c.species.to_string(), origin))
}

/// The same for a fossil.
fn fossil(stage: &Stage, query: &Query) -> Result<(Dna, String, String), String> {
    let id = number::<u64>(query, "id")?.unwrap_or(0);
    dig(stage, query.get("run").map_or("", |v| v), |dig, _, _| {
        let f = dig.fossils.iter().find(|f| f.id == id).ok_or("that fossil has worn away")?;
        let (born, died) = (whole(f.born), whole(f.died));
        let origin = format!("A fossil from the world with seed {}, where it lived from tick {born} to {died}.", dig.settings.seed);
        Ok((f.dna.clone(), f.species.to_string(), origin))
    })?
}

/// A page to show, or another to go to.
enum Page {
    Show(String),
    Go(String),
}

/// The breeder and the zoo, whose pages are made here.
fn pages(stage: &Stage, post: bool, path: &str, query: &Query) -> Result<Option<Page>, String> {
    let rules = Rules::usual();
    let (text, zoo) = (|name| query.get(name).map_or("", |v| v), &stage.zoo);
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |t| t.as_nanos() as u64);
    let mut rng = Dice::new(nanos, 0, 0, 0);
    let dna = || if text("dna").is_empty() { zoo.read("walker").map(|e| e.dna) } else { decode(text("dna")) };
    let release = |dna: &Dna, count: usize, varied: bool| -> Result<Page, String> {
        let apart = stage.enter()?.release(dna, count, varied)?;
        Ok(Page::Go(format!("/world?released={count}{}", if apart { "&apart=1" } else { "" })))
    };
    Ok(Some(match (post, path) {
        (false, "/breeder") => Page::Show(breeder::breed(dna()?, &rules, &mut rng)),
        (false, "/breeder/drift") => Page::Show(breeder::drift(dna()?, &rules, &mut rng)),
        (false, "/breeder/random") => Page::Go(format!("/breeder?dna={}", encode(&breeder::random(&mut rng)))),
        (false, "/world/breed") => Page::Go(format!("/breeder?dna={}", encode(&living(stage, query)?.0))),
        (false, "/museum/breed") => Page::Go(format!("/breeder?dna={}", encode(&fossil(stage, query)?.0))),
        (true, "/breeder/release") => release(&dna()?, breeder::RELEASED, false)?,
        (true, "/breeder/keep") => {
            let dna = dna()?;
            let species = name(&Design::new(dna.clone(), &rules));
            Page::Go(format!("/zoo?id={}", zoo.keep(&dna, &species, "From the breeder.".into())?))
        }
        (false, "/zoo") if text("id").is_empty() => Page::Show(breeder::zoo(zoo, &rules)),
        (false, "/zoo") => Page::Show(breeder::closely(&zoo.read(text("id"))?, &rules)),
        (true, "/zoo/release") => {
            let count = number(query, "count")?.unwrap_or(breeder::RELEASED);
            release(&zoo.read(text("id"))?.dna, count, text("id") == "first-cell")?
        }
        (true, "/zoo/rename") => {
            zoo.rename(text("id"), text("name"))?;
            Page::Go(format!("/zoo?id={}", text("id")))
        }
        (true, "/zoo/remove") => {
            zoo.remove(text("id"))?;
            Page::Go("/zoo".into())
        }
        _ => return Ok(None),
    }))
}

fn answer(stage: &Stage, post: bool, path: &str, query: &Query) -> Result<Option<Value>, String> {
    Ok(Some(match (post, path) {
        (false, "/world/playing") => view::playing(&*stage.enter()?),
        (false, "/world/state") => {
            let (since, seen) = (number(query, "since")?.unwrap_or(0), number(query, "seen")?.unwrap_or(i64::MAX));
            let text = |name| query.get(name).map_or("", |v| v);
            view::state(&mut *stage.enter()?, since, seen, text("epoch"), text("history") == "whole", text("plain") == "1")
        }
        (false, "/world/ground") => view::ground(&*stage.enter()?),
        (false, "/world/species") => view::species(&*stage.enter()?),
        (false, "/world/creature") => view::creature(&*stage.enter()?, number(query, "id")?.unwrap_or(0), &stage.zoo),
        (false, "/world/compare") => {
            json!({ "html": compare(&stage.peek()?.world, number(query, "id")?.unwrap_or(0), query.get("with").map_or("", |v| v)) })
        }
        (false, "/world/health") => view::health(&*stage.peek()?),
        (false, "/world/options") => {
            let play = stage.enter()?;
            settings::options(&play.world.settings, &play.world.rules.usual)
        }
        (true, "/world/play") => {
            let (speed, paused) = (number(query, "speed")?, number(query, "paused")?);
            let mut play = stage.enter()?;
            play.watch(speed, paused)?;
            view::playing(&play)
        }
        (true, "/world/skip") => {
            let (ticks, to) = (number::<i64>(query, "ticks")?, number::<i64>(query, "to")?);
            let mut play = stage.enter()?;
            let to = ticks.map(|ticks| play.world.tick.saturating_add(ticks)).or(to);
            play.skip(to)?;
            view::playing(&play)
        }
        (true, "/world/stop") => {
            let mut play = stage.enter()?;
            play.stop("stopped");
            view::playing(&play)
        }
        (true, "/world/reset") => {
            let usual = stage.enter()?.world.rules.usual.clone();
            // Made before the old one is let go, so that pages can go on looking at that.
            let new = Play::new(settings::make(query, &usual)?, stage.keeper.clone());
            view::playing(&*stage.replace(new)?)
        }
        (false, "/world/saves") => {
            // Also what this world would lose if the program stopped now, but not every time that the list is made again.
            if query.contains_key("keep") {
                stage.enter()?.keep();
            }
            let trouble = stage.keeper.finish().err();
            json!({"runs": saves::list(&stage.keeper.folder), "folder": stage.keeper.folder.display().to_string(), "trouble": trouble})
        }
        (false, "/museum/runs") => json!({"current": stage.peek()?.run, "runs": saves::list(&stage.keeper.folder)}),
        (false, "/museum/tree") => {
            let most = number(query, "most")?.unwrap_or(30).clamp(museum::FEWEST, museum::MOST);
            let text = |name| query.get(name).map_or("", |v| v);
            dig(stage, text("run"), |dig, now, notes| {
                let mut told = museum::museum(dig, text("view") == "species", text("from"), most, notes);
                told["now"] = json!(now);
                told
            })?
        }
        (true, "/world/keep") => {
            let (dna, species, origin) = living(stage, query)?;
            json!({ "key": stage.zoo.keep(&dna, &species, origin)? })
        }
        (true, "/museum/keep") => {
            let (dna, species, origin) = fossil(stage, query)?;
            json!({ "key": stage.zoo.keep(&dna, &species, origin)? })
        }
        (true, "/world/save") => {
            let tick = {
                let play = stage.enter()?;
                play.save(Why::ByHand);
                play.world.tick
            };
            stage.keeper.finish()?;
            json!({ "tick": tick })
        }
        (true, "/world/load") => {
            let text = |name| query.get(name).map_or("", |v| v);
            // What is about to be read may still have to be written.
            stage.enter()?.keep();
            let _ = stage.keeper.finish();
            let saved = saves::read(&stage.keeper.folder, text("run"), text("file"))?;
            view::playing(&*stage.replace(Play::go_on_with(saved, stage.keeper.clone()))?)
        }
        (true, "/world/forget") => {
            let run = query.get("run").map_or("", |v| v);
            if stage.enter()?.run == run {
                return Err("that is the world you are in".into());
            }
            saves::forget(&stage.keeper.folder, run)?;
            json!({})
        }
        (true, "/world/forget-save") => {
            let text = |name| query.get(name).map_or("", |v| v);
            let _ = stage.keeper.finish();
            saves::delete(&stage.keeper.folder, text("run"), text("file"))?;
            json!({})
        }
        (true, "/world/prune") => {
            let _ = stage.keeper.finish();
            json!({"gone": saves::prune(&stage.keeper.folder, query.get("run").map(|v| v.as_str()))?})
        }
        _ => return Ok(None),
    }))
}

fn header(name: &str, value: &str) -> Header {
    Header::from_bytes(name, value).expect("these are plain words")
}

/// Whether a request comes from one of our own pages. Other websites can make a browser send some here too, under a name of their own.
fn ours(request: &Request) -> bool {
    let field = |name: &'static str| request.headers().iter().find(|h| h.field.equiv(name)).map(|h| h.value.as_str());
    let host = field("Host").unwrap_or("");
    let name = host.rsplit_once(':').map_or(host, |(name, _)| name);
    let own = field("Origin").is_none_or(|origin| origin.strip_prefix("http://") == Some(host));
    ["127.0.0.1", "localhost"].contains(&name) && (own || *request.method() == Method::Get)
}

fn respond(stage: &Stage, mut request: Request) {
    let url = request.url().to_string();
    let (path, mut query) = parse(&url);
    let post = *request.method() == Method::Post;
    let (status, kind, body) = if !ours(&request) {
        (403, "text/plain", b"Forbidden".to_vec())
    } else if let Some((_, kind, file)) = FILES.iter().find(|(address, ..)| !post && *address == path) {
        (200, *kind, file.to_vec())
    } else if let Some(page) = {
        if post {
            // The fields of a form.
            let mut form = String::new();
            let _ = request.as_reader().take(MAX_FORM).read_to_string(&mut form);
            query.extend(parse(&format!("?{form}")).1);
        }
        pages(stage, post, path, &query).transpose()
    } {
        match page {
            Ok(Page::Show(page)) => (200, HTML, page.into_bytes()),
            Ok(Page::Go(to)) => {
                let _ = request.respond(Response::empty(303).with_header(header("Location", &to)));
                return;
            }
            Err(why) => (400, HTML, breeder::trouble(&why).into_bytes()),
        }
    } else if !post && path == "/museum/report" {
        match written(stage, &query) {
            Ok((name, text)) => {
                let response = Response::from_data(text).with_header(header("Content-Type", "text/markdown; charset=utf-8"));
                let file = header("Content-Disposition", &format!("attachment; filename=\"{name}\""));
                let _ = request.respond(response.with_header(file).with_header(header("Cache-Control", "no-store")));
                return;
            }
            Err(error) => (400, "text/plain; charset=utf-8", error.into_bytes()),
        }
    } else {
        match answer(stage, post, path, &query) {
            Ok(Some(value)) => (200, "application/json", value.to_string().into_bytes()),
            Ok(None) => (404, "application/json", json!({"error": "there is nothing here"}).to_string().into_bytes()),
            Err(error) => (400, "application/json", json!({ "error": error }).to_string().into_bytes()),
        }
    };
    let response = Response::from_data(body).with_status_code(status).with_header(header("Content-Type", kind));
    // It fails if the page was closed before the answer arrived.
    let _ = request.respond(response.with_header(header("Cache-Control", "no-store")));
}

/// Answer pages until the program ends.
pub fn serve(server: Server, stage: Arc<Stage>) {
    let server = Arc::new(server);
    let workers: Vec<_> = (0..4)
        .map(|_| {
            let (server, stage) = (server.clone(), stage.clone());
            std::thread::spawn(move || {
                while let Ok(request) = server.recv() {
                    respond(&stage, request);
                }
            })
        })
        .collect();
    for worker in workers {
        let _ = worker.join();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses_are_read() {
        let (path, query) = parse("/world/skip?ticks=500&name=a%20b+c&odd=%zz");
        assert_eq!((path, query["ticks"].as_str(), query["name"].as_str(), query["odd"].as_str()), ("/world/skip", "500", "a b c", "%zz"));
    }
}
