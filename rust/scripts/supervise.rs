//! End the simulator once a cartridge completes, fails or reaches the configured deadline.
use std::{
    env, fs,
    io::{self, BufRead, BufReader},
    path::Path,
    process::{Child, Command},
    thread,
    time::{Duration, Instant},
};

fn checkpoint(line: &str) -> io::Result<bool> {
    if ["abort(", "panic'ed", "assert failed"]
        .iter()
        .any(|s| line.contains(s))
    {
        return Err(io::Error::other("simulator reported a failure"));
    }
    Ok(line.starts_with("COMPLETE"))
}

fn monitor(child: &mut Child, file: fs::File, timeout: Duration) -> io::Result<()> {
    let start = Instant::now();
    let mut reader = BufReader::new(file);
    let mut line = String::new();
    loop {
        let status = child.try_wait()?;
        while reader.read_line(&mut line)? != 0 {
            if checkpoint(&line)? {
                return Ok(());
            }
            if line.ends_with('\n') {
                line.clear();
            }
        }
        if status.is_some() {
            return Err(io::Error::other("QEMU exited before completion"));
        }
        if start.elapsed() > timeout {
            return Err(io::Error::new(io::ErrorKind::TimedOut, "QEMU timed out"));
        }
        thread::sleep(Duration::from_secs(1));
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args = env::args_os().skip(1).collect::<Vec<_>>();
    let [qemu, directory] = args.as_slice() else {
        return Err("expected QEMU and build directory".into());
    };
    let timeout = env::var("SIM_TIMEOUT")
        .unwrap_or_else(|_| "1800".into())
        .parse()?;
    let path = Path::new(directory).join("run.log");
    let file = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create_new(true)
        .open(path)?;
    let mut child = Command::new(qemu)
        .current_dir(directory)
        .args([
            "-M",
            "esp32s3",
            "-display",
            "none",
            "-serial",
            "file:run.log",
            "-monitor",
            "none",
        ])
        .args(["-drive", "file=image.bin,if=mtd,format=raw", "-snapshot"])
        .args(["-icount", "shift=2,align=off,sleep=off", "-no-reboot"])
        .spawn()?;
    let result = monitor(&mut child, file, Duration::from_secs(timeout));
    let _ = child.kill();
    child.wait()?;
    Ok(result?)
}

#[test]
fn serial_status() {
    assert_eq!(checkpoint("COMPLETE\r\n").ok(), Some(true));
    assert_eq!(checkpoint("not COMPLETE").ok(), Some(false));
    for fatal in ["fatal abort()", "panic'ed", "assert failed"] {
        assert!(checkpoint(fatal).is_err());
    }
}
