//! Shared host test discovery, time limits and stable output ordering.
use std::{
    fs, io,
    path::{Path, PathBuf},
    process::Command,
    thread,
};
pub fn collect(root: &Path, groups: &[&str], expected: usize) -> io::Result<Vec<PathBuf>> {
    fn visit(dir: &Path, paths: &mut Vec<PathBuf>) -> io::Result<()> {
        for entry in fs::read_dir(dir)? {
            let entry = entry?;
            let path = entry.path();
            if entry.file_type()?.is_dir() {
                visit(&path, paths)?;
            } else if path.extension().is_some_and(|ext| ext == "gb") {
                paths.push(path);
            }
        }
        Ok(())
    }
    let mut paths = vec![];
    for group in groups {
        visit(&root.join(group), &mut paths)?;
    }
    if paths.len() != expected {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!(
                "expected {expected} cartridges for {groups:?}, got {}",
                paths.len()
            ),
        ));
    }
    paths.sort();
    Ok(paths)
}

pub fn run<T: Send>(
    paths: &[PathBuf],
    job: impl Fn(&Path) -> T + Sync,
    mut report: impl FnMut(&Path, T) -> io::Result<()>,
) -> io::Result<()> {
    for batch in paths.chunks(3) {
        thread::scope(|scope| {
            let tasks: Vec<_> = batch.iter().map(|p| scope.spawn(|| job(p))).collect();
            for (path, task) in batch.iter().zip(tasks) {
                report(path, task.join().expect("test worker panicked"))?;
            }
            Ok::<(), io::Error>(())
        })?;
    }
    Ok(())
}
pub fn command(program: &Path, seconds: u32) -> Command {
    let mut cmd = Command::new("timeout");
    cmd.arg("--signal=KILL")
        .arg(seconds.to_string())
        .arg(program);
    cmd
}
pub fn timed_out(code: Option<i32>) -> bool {
    // GNU timeout gets SIGKILL itself when killing its process group.
    matches!(code, None | Some(124 | 137))
}
pub fn tail(data: &[u8], limit: usize) -> String {
    String::from_utf8_lossy(&data[data.len().saturating_sub(limit)..]).into_owned()
}
