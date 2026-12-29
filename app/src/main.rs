//! Watch a world evolve in the browser.
mod breeder;
mod command;
mod compare;
mod drawing;
mod museum;
mod panel;
mod play;
mod report;
mod saves;
mod server;
mod settings;
mod view;
mod zoo;

use engine::rules::Rules;
use engine::settings::Settings;
use museum::{Dig, Notes};
use play::{Play, Stage};
use saves::{Keeper, Saved};
use std::collections::HashMap;
use std::io::Write;
use std::path::Path;
use std::process::{exit, Command};
use tiny_http::Server;
use zoo::Zoo;

const HELP: &str = "Watch creatures evolve.

    aornos-soup                 open a new world in the browser
    aornos-soup --seed N        start the same world every time
    aornos-soup --load latest   go on with the last world
    aornos-soup --worlds DIR    keep worlds in this folder
    aornos-soup --zoo DIR       keep the creatures of your zoo in this one
    aornos-soup report          describe the last world in words, for a person or an LLM to read
    aornos-soup report RUN      describe another one
    aornos-soup report --fossils   with only what its fossils show
    aornos-soup --port N        use another port than 8017
    aornos-soup --no-open       don't open a browser";
/// Open the save of a world that got farthest: the one with this name, or the last one used for `latest`.
fn load(folder: &Path, name: &str) -> Saved {
    let runs = saves::list(folder);
    let found = runs.iter().find(|r| name == "latest" || r["run"] == name).and_then(|r| r["run"].as_str());
    let run = found.unwrap_or_else(|| fail(&format!("There is no such world in {}.", folder.display())));
    saves::farthest(folder, run).and_then(|file| saves::read(folder, run, &file)).unwrap_or_else(|why| fail(&why))
}

/// Print a report.
fn describe(mut args: impl Iterator<Item = String>) {
    let (mut run, mut truth, mut folder) = ("latest".to_string(), true, saves::usual_folder("worlds"));
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--fossils" => truth = false,
            "--worlds" => folder = Some(args.next().unwrap_or_else(|| fail("--worlds needs a value")).into()),
            _ if arg.starts_with('-') => fail(&format!("I don't know {arg}. See --help.")),
            _ => run = arg,
        }
    }
    let saved = load(&folder.unwrap_or_else(|| fail(NOWHERE)), &run);
    let text = report::report(&Dig::new(&saved.run, &saved.world), truth, &mut Notes::default());
    // It fails if whatever reads it has had enough, as `head` does.
    let _ = std::io::stdout().write_all(text.as_bytes());
}

const NOWHERE: &str = "I can't tell where to keep worlds. Name a folder with --worlds.";
/// How many ports to try before giving up.
const PORTS: u16 = 20;

fn fail(why: &str) -> ! {
    eprintln!("{why}");
    exit(2)
}

fn new_settings(chosen: &HashMap<String, String>) -> Settings {
    settings::make(chosen, &Rules::usual().usual).unwrap_or_else(|why| fail(&why))
}

fn main() {
    let rest = std::env::args().skip(2);
    if std::env::args().any(|arg| arg == "--help" || arg == "-h") {
        return println!("{HELP}\n\n{}", command::HELP);
    }
    match std::env::args().nth(1).as_deref() {
        Some("report") => return describe(rest),
        Some("run") => return command::run(rest),
        Some("batch") => return command::batch(rest),
        Some("rules") => return command::rules(rest),
        _ => {}
    }
    let (mut port, mut open, mut chosen, mut loaded) = (8017u16, true, HashMap::new(), None);
    let (mut folder, mut zoo) = (saves::usual_folder("worlds"), saves::usual_folder("zoo"));
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        let mut value = || args.next().unwrap_or_else(|| fail(&format!("{arg} needs a value")));
        match arg.as_str() {
            "--port" => port = value().parse().unwrap_or_else(|_| fail("a port is a number from 0 to 65535")),
            "--seed" => drop(chosen.insert("seed".to_string(), value())),
            "--load" => loaded = Some(value()),
            "--worlds" => folder = Some(value().into()),
            "--zoo" => zoo = Some(value().into()),
            "--no-open" => open = false,
            _ => fail(&format!("I don't know {arg}. See --help.")),
        }
    }
    let keeper = Keeper::new(folder.unwrap_or_else(|| fail(NOWHERE)));
    let play = match loaded {
        Some(_) if !chosen.is_empty() => fail("a loaded world keeps its own seed"),
        Some(name) => Play::go_on_with(load(&keeper.folder, &name), keeper.clone()),
        None => Play::new(new_settings(&chosen), keeper.clone()),
    };
    let found = (port..=port.saturating_add(PORTS - 1)).find_map(|p| Server::http(("127.0.0.1", p)).ok());
    let server = found.unwrap_or_else(|| fail(&format!("Port {port} and those after it are in use. Pick another with --port.")));
    let address = format!("http://{}/world", server.server_addr());
    println!("Running at {address} with seed {} (Ctrl+C to stop)", play.world.settings.seed);
    println!("Worlds are kept in {}", keeper.folder.display());
    let stage =
        Stage::open(play, keeper, Zoo::new(zoo.unwrap_or_else(|| fail("I can't tell where to keep your zoo. Name a folder with --zoo."))));
    let own = stage.clone();
    let stopped = ctrlc::set_handler(move || {
        if let Ok(mut play) = own.enter() {
            play.keep();
        }
        match own.keeper.finish() {
            Ok(()) => println!("\nGo on with this world by adding --load latest"),
            Err(why) => eprintln!("\n{why}"),
        }
        exit(0)
    });
    if let Err(why) = stopped {
        eprintln!("Stopping won't save the world: {why}");
    }
    if open {
        let opener = if cfg!(target_os = "macos") { "open" } else { "xdg-open" };
        let _ = if cfg!(windows) {
            Command::new("cmd").args(["/C", "start", &address]).spawn()
        } else {
            Command::new(opener).arg(&address).spawn()
        };
    }
    server::serve(server, stage);
}
