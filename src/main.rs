fn main() {
    // Resolve the palette to what this terminal can show (256 or 16 colors, or none).
    forge_ui::theme::init_default();
    if let Err(error) = deck::cli::run() {
        eprintln!("deck: {error}");
        std::process::exit(1);
    }
}
