//! Watch a world evolve in the browser.
mod drawing;
mod museum;
mod panel;
mod play;
mod saves;
mod server;
mod settings;
mod view;

use engine::rules::Rules;
use engine::settings::Settings;
use play::{Play, Stage};
use saves::Keeper;
use std::collections::HashMap;
use std::process::{exit, Command};
use tiny_http::Server;

const HELP: &str = "Watch creatures evolve.

    aornos-soup                 open a new world in the browser
    aornos-soup --seed N        start the same world every time
    aornos-soup --load latest   go on with the last world
    aornos-soup --worlds DIR    keep worlds in this folder
    aornos-soup --port N        use another port than 8017
    aornos-soup --no-open       don't open a browser";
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
    let (mut port, mut open, mut chosen, mut load) = (8017u16, true, HashMap::new(), None);
    let mut folder = saves::usual_folder();
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        let mut value = || args.next().unwrap_or_else(|| fail(&format!("{arg} needs a value")));
        match arg.as_str() {
            "--port" => port = value().parse().unwrap_or_else(|_| fail("a port is a number from 0 to 65535")),
            "--seed" => drop(chosen.insert("seed".to_string(), value())),
            "--load" => load = Some(value()),
            "--worlds" => folder = Some(value().into()),
            "--no-open" => open = false,
            "--help" | "-h" => return println!("{HELP}"),
            _ => fail(&format!("I don't know {arg}.\n\n{HELP}")),
        }
    }
    let keeper = Keeper::new(folder.unwrap_or_else(|| fail("I can't tell where to keep worlds. Name a folder with --worlds.")));
    let play = match load {
        Some(_) if !chosen.is_empty() => fail("a loaded world keeps its own seed"),
        Some(name) => {
            let runs = saves::list(&keeper.folder);
            let found = runs.iter().find(|r| name == "latest" || r["run"] == name.as_str());
            let found = found.unwrap_or_else(|| fail(&format!("There is no such world in {}.", keeper.folder.display())));
            let file = found["saves"].as_array().and_then(|s| s.last()).map_or("", |s| s["file"].as_str().unwrap_or(""));
            let saved = saves::read(&keeper.folder, found["run"].as_str().unwrap_or(""), file).unwrap_or_else(|why| fail(&why));
            Play::go_on_with(saved, keeper.clone())
        }
        None => Play::new(new_settings(&chosen), keeper.clone()),
    };
    let found = (port..=port.saturating_add(PORTS - 1)).find_map(|p| Server::http(("127.0.0.1", p)).ok());
    let server = found.unwrap_or_else(|| fail(&format!("Port {port} and those after it are in use. Pick another with --port.")));
    let address = format!("http://{}/world", server.server_addr());
    println!("Running at {address} with seed {} (Ctrl+C to stop)", play.world.settings.seed);
    println!("Worlds are kept in {}", keeper.folder.display());
    let stage = Stage::open(play, keeper);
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
