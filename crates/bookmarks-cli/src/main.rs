//! `bookmarks`: save, search, list and export your Bookmarks from a
//! terminal or an agent. See README.md and `bookmarks --help`.

fn main() -> std::process::ExitCode {
    std::process::ExitCode::from(bookmarks_cli::main_entry())
}
