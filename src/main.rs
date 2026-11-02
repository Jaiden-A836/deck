fn main() {
    if let Err(error) = deck::cli::run() {
        eprintln!("deck: {error}");
        std::process::exit(1);
    }
}
