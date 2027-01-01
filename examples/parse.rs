use std::fs;
use std::path::PathBuf;
use supernoteff::note::Note;

const USAGE: &str = "Usage: cargo run --example parse -- path/to/supernote.note";

fn main() {
    let file = PathBuf::from(std::env::args().nth(1).expect(USAGE));
    let bytes = fs::read(file).unwrap();
    let note = Note::parse(&bytes).unwrap();
    println!("Note: {:#?}", note);
}
