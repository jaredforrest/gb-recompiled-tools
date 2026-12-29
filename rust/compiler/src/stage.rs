use std::{error::Error, fs, io::Write};
type Result<T> = std::result::Result<T, Box<dyn Error>>;
/// Assemble the isolated QEMU flash image. Reject overlap or growth past
/// the simulated device and refuse to replace an existing file.
pub fn image() -> Result<()> {
    let mut flash = vec![255u8; 4 << 20];
    for (offset, end, file) in [
        (0, 0x8000, "out/bootloader/bootloader.bin"),
        (0x8000, 0x10000, "out/partition_table/partition-table.bin"),
        (0x10000, flash.len(), "out/gbdmg.bin"),
    ] {
        let bytes = fs::read(file)?;
        if bytes.is_empty() || bytes.len() > end - offset {
            return Err(format!("invalid size for {file}").into());
        }
        flash[offset..offset + bytes.len()].copy_from_slice(&bytes);
    }
    fs::File::create_new("image.bin")?.write_all(&flash)?;
    Ok(())
}
