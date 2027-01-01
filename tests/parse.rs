use rayon::prelude::*;
use std::fs;
use supernoteff::note::Note;

struct NoteFile {
    name: String,
    bytes: Vec<u8>,
}

fn test_file_contents() -> Vec<NoteFile> {
    fs::read_dir("./tests/notes")
        .unwrap()
        .filter_map(|entry| {
            let entry = entry.unwrap();
            if !entry.file_type().ok()?.is_file() || entry.path().extension()? != "note" {
                return None;
            }
            let name = entry.path().file_name()?.to_string_lossy().to_string();
            let bytes = fs::read(entry.path()).unwrap();
            Some(NoteFile { name, bytes })
        })
        .collect()
}

#[test]
fn test_parse() {
    test_file_contents()
        .into_par_iter()
        .for_each(|NoteFile { name, bytes }| {
            println!("Parsing '{name}'..");
            let note = Note::parse(&bytes).unwrap();
            eprintln!("Note: {:#?}", note);
        });
}
