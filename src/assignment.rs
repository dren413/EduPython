//! Only explicitly selected Python files. Do not sweep up hidden files,
//! pupil settings or neighboring work from a home folder.
use crate::print::PrintFile;
use std::io::{Cursor, Write};
use zip::{ZipWriter, write::SimpleFileOptions};

pub fn archive(files: &[PrintFile]) -> Result<Vec<u8>, String> {
    let mut names = std::collections::HashSet::new();
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    for f in files {
        let name = f.path.file_name().and_then(|n| n.to_str()).ok_or(crate::lang::t("Invalid file name"))?;
        if name.contains(['/', '\\', ':']) || !name.to_lowercase().ends_with(".py") || !names.insert(name.to_lowercase()) {
            return Err(crate::lang::tr!("Select Python files with unique names. Check {name}.", "Chaque fichier Python doit avoir un nom distinct. Vérifie {name}.", "Wähle Python-Dateien mit unterschiedlichen Namen. Prüfe {name}."));
        }
        zip.start_file(name, SimpleFileOptions::default())
            .map_err(|e| e.to_string())?;
        zip.write_all(f.text.as_bytes()).map_err(|e| e.to_string())?;
    }
    zip.finish().map(|c| c.into_inner()).map_err(|e| e.to_string())
}

#[test]
fn only_basenames_and_no_duplicate_entries() {
    let file = || PrintFile {
        path: "private/pupil42/work.py".into(),
        text: "print('é')".into(),
    };
    assert!(archive(&[file(), file()]).is_err());
    let mut zip = zip::ZipArchive::new(Cursor::new(archive(&[file()]).unwrap())).unwrap();
    assert_eq!(zip.len(), 1);
    assert_eq!(zip.by_index(0).unwrap().name().unwrap(), "work.py");
}
