//! The pages, and what they ask for.
use crate::museum::{self, Dig, Notes};
use crate::play::{Desk, Play, Stage};
use crate::saves::{self, Why};
use crate::{report, settings, view};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::Arc;
use tiny_http::{Header, Method, Request, Response, Server};

const HTML: &str = "text/html; charset=utf-8";
/// (address, type, contents), all built in, so that the program is one file.
const FILES: [(&str, &str, &[u8]); 9] = [
    ("/", HTML, include_bytes!("../pages/world.html")),
    ("/world", HTML, include_bytes!("../pages/world.html")),
    ("/museum", HTML, include_bytes!("../pages/museum.html")),
    ("/static/d3.min.js", "text/javascript; charset=utf-8", include_bytes!("../../d3.min.js")),
    ("/static/aornos.css", "text/css; charset=utf-8", include_bytes!("../../static/aornos.css")),
    ("/static/theme.js", "text/javascript; charset=utf-8", include_bytes!("../../static/theme.js")),
    ("/static/logo.svg", "image/svg+xml", include_bytes!("../../static/logo.svg")),
    ("/static/ibm-plex-sans.woff2", "font/woff2", include_bytes!("../../static/ibm-plex-sans.woff2")),
    ("/static/marcellus.woff2", "font/woff2", include_bytes!("../../static/marcellus.woff2")),
];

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
        (false, "/world/creature") => view::creature(&*stage.enter()?, number(query, "id")?.unwrap_or(0)),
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

fn respond(stage: &Stage, request: Request) {
    let url = request.url().to_string();
    let (path, query) = parse(&url);
    let post = *request.method() == Method::Post;
    let (status, kind, body) = if !ours(&request) {
        (403, "text/plain", b"Forbidden".to_vec())
    } else if let Some((_, kind, file)) = FILES.iter().find(|(address, ..)| !post && *address == path) {
        (200, *kind, file.to_vec())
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
