mod cli;
mod core;
#[cfg(feature = "gui")]
mod gui;
mod tui;

fn main() {
    if let Err(e) = cli::run() {
        eprintln!("warp-ip-rotator: {e}");
        std::process::exit(1);
    }
}
