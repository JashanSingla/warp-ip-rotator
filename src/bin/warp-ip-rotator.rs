fn main() {
    if let Err(e) = warp_ip_rotator::cli::run() {
        eprintln!("warp-ip-rotator: {e}");
        std::process::exit(1);
    }
}
