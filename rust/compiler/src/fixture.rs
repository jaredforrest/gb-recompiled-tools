//! Stage the runtime sources beside each generated cartridge.
use std::{fs, path::Path};

pub fn copy_guest(src: &Path, dest: &Path) {
    for entry in fs::read_dir(src).unwrap() {
        let entry = entry.unwrap();
        let path = entry.path();
        let target = dest.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            fs::create_dir_all(&target).unwrap();
            copy_guest(&path, &target);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            fs::copy(path, target).unwrap();
        }
    }
}
