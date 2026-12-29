//! Watch a world evolve in the browser.
mod drawing;
mod panel;
mod play;
mod server;
mod settings;
mod view;

use std::collections::HashMap;
use std::process::{exit, Command};
use tiny_http::Server;

const HELP: &str = "Watch creatures evolve.

    aornos-soup                 open a new world in the browser
    aornos-soup --seed N        start the same world every time
    aornos-soup --port N        use another port than 8017
    aornos-soup --no-open       don't open a browser";
/// How many ports to try before giving up.
const PORTS: u16 = 20;

fn fail(why: &str) -> ! {
    eprintln!("{why}");
    exit(2)
}

fn main() {
    let (mut port, mut open, mut chosen) = (8017u16, true, HashMap::new());
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        let mut value = || args.next().unwrap_or_else(|| fail(&format!("{arg} needs a value")));
        match arg.as_str() {
            "--port" => port = value().parse().unwrap_or_else(|_| fail("a port is a number from 0 to 65535")),
            "--seed" => drop(chosen.insert("seed".to_string(), value())),
            "--no-open" => open = false,
            "--help" | "-h" => return println!("{HELP}"),
            _ => fail(&format!("I don't know {arg}.\n\n{HELP}")),
        }
    }
    let settings = settings::make(&chosen, &engine::rules::Rules::usual().usual).unwrap_or_else(|why| fail(&why));
    let found = (port..=port.saturating_add(PORTS - 1)).find_map(|p| Server::http(("127.0.0.1", p)).ok());
    let server = found.unwrap_or_else(|| fail(&format!("Port {port} and those after it are in use. Pick another with --port.")));
    let address = format!("http://{}/world", server.server_addr());
    println!("Running at {address} with seed {} (Ctrl+C to stop)", settings.seed);
    let stage = play::Stage::open(settings);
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
