//! Stage the runtime sources beside each generated cartridge.
use std::{fs, path::Path};

pub fn copy_guest(src: &Path, dest: &Path) -> std::io::Result<()> {
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let path = entry.path();
        let target = dest.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            fs::create_dir_all(&target)?;
            copy_guest(&path, &target)?;
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            fs::copy(path, target)?;
        }
    }
    Ok(())
}
