//! Strict comparison of cartridge signatures and hardware probes.
mod cases;
mod summaries;
use std::{
    env, fs,
    io::{self, Write},
    path::{Path, PathBuf},
    process::{Command, ExitCode},
};
const ENGINES: [&str; 2] = ["rust", "sameboy"];
const TIMING: &str = "oam_bug/rom_singles/7-timing_effect.gb";

#[derive(Default)]
struct Verdict {
    failed: bool,
    errors: bool,
}
impl Verdict {
    fn record(&mut self, status: &str) {
        self.failed |= status != "PASS";
        self.errors |= matches!(status, "ERROR" | "HOST_TIMEOUT");
    }
    fn code(&self) -> u8 {
        if self.errors {
            2
        } else {
            u8::from(self.failed)
        }
    }
}
fn quoted(value: &str) -> String {
    let mut out = String::from("\"");
    for c in value.chars() {
        match c {
            '"' => out += "\\\"",
            '\\' => out += "\\\\",
            '\n' => out += "\\n",
            '\r' => out += "\\r",
            '\t' => out += "\\t",
            c if c.is_control() => out += &format!("\\u{:04x}", c as u32),
            _ => out.push(c),
        }
    }
    out.push('"');
    out
}
struct Reading {
    status: &'static str,
    code: Option<u32>,
    detail: String,
}
impl Reading {
    fn json(&self) -> String {
        let mut text = format!("{{\"status\": \"{}\"", self.status);
        if let Some(code) = self.code {
            text += &format!(", \"code\": {code}");
        }
        if self.status != "HOST_TIMEOUT" {
            text += &format!(", \"detail\": {}", quoted(&self.detail));
        }
        text + "}"
    }
}
fn read(cmd: &mut Command) -> io::Result<Reading> {
    let out = cmd.output()?;
    let mut result = Reading {
        status: "NO_RESULT",
        code: None,
        detail: cases::tail(&out.stdout, 256),
    };
    if cases::timed_out(out.status.code()) {
        result.status = "HOST_TIMEOUT";
    } else if !out.status.success() {
        result.status = "ERROR";
        result.detail = cases::tail(&out.stderr, 512);
    } else if let Some(ram) = String::from_utf8_lossy(&out.stdout)
        .lines()
        .find_map(|line| line.strip_prefix("RAM "))
    {
        let (code, detail) = ram.split_once(' ').ok_or(io::ErrorKind::InvalidData)?;
        result.code = Some(code.parse().map_err(|_| io::ErrorKind::InvalidData)?);
        result.detail = detail.into();
        result.status = if code == "0" { "PASS" } else { "FAIL" };
    }
    Ok(result)
}
fn compare(build: &Path, path: &Path) -> io::Result<[Reading; 2]> {
    Ok([
        read(
            cases::command(&build.join("runner"), 90)
                .arg(path)
                .arg("--ram"),
        )?,
        read(
            cases::command(&build.join("hardware"), 90)
                .arg("rom")
                .arg(path),
        )?,
    ])
}

// Keep the original test failure. Limit text output only in a diagnostic copy.
fn bounded(build: &Path, roms: &Path, verdict: &mut Verdict) -> io::Result<()> {
    let mut data = fs::read(roms.join(TIMING))?;
    let writer = [
        0xe5, 0xf5, 0xfa, 0x83, 0xd8, 0x6f, 0xfa, 0x84, 0xd8, 0x67, 0x23, 0x36, 0x00, 0x7d, 0xea,
        0x83, 0xd8, 0x7c, 0xea, 0x84, 0xd8, 0x2b, 0xf1, 0x77, 0xe1, 0xc9,
    ];
    let mut hits = data
        .windows(writer.len())
        .enumerate()
        .filter(|(_, bytes)| *bytes == writer);
    let (Some((pos, _)), None) = (hits.next(), hits.next()) else {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "unrecognized cartridge output routine",
        ));
    };
    data[pos + 14] = 0xfa;
    let diagnostic = build.join("bounded-output.gb");
    fs::write(&diagnostic, data)?;
    for (name, reading) in ENGINES.into_iter().zip(compare(build, &diagnostic)?) {
        println!("{name} bounded-output diagnostic {}", reading.status);
        verdict.record(reading.status);
    }
    Ok(())
}
fn check(build: &Path, roms: &Path) -> io::Result<u8> {
    let cases = cases::collect(roms, &["dmg_sound", "mem_timing-2", "oam_bug"], 26)?;
    let out = build.parent().ok_or(io::ErrorKind::InvalidInput)?;
    let mut log = fs::File::create(out.join("roms.jsonl"))?;
    let mut verdict = Verdict::default();
    let mut diagnostics = false;
    let mut counts = std::collections::BTreeMap::new();
    cases::run(
        &cases,
        |p| compare(build, p),
        |path, result| {
            let pair = result?;
            let name = path.strip_prefix(roms).unwrap().to_string_lossy();
            writeln!(
                log,
                "{{\"test\": {}, \"rust\": {}, \"sameboy\": {}}}",
                quoted(&name),
                pair[0].json(),
                pair[1].json()
            )?;
            diagnostics |= name == TIMING && pair.iter().all(|r| r.status == "NO_RESULT");
            let group = name.split('/').next().unwrap().to_owned();
            for (engine, reading) in ENGINES.into_iter().zip(pair) {
                verdict.record(reading.status);
                if reading.status != "PASS" {
                    println!("{engine} {} {name}", reading.status);
                }
                let table = counts
                    .entry((group.clone(), engine))
                    .or_insert_with(Vec::<(&str, u32)>::new);
                if let Some((_, n)) = table
                    .iter_mut()
                    .find(|(status, _)| *status == reading.status)
                {
                    *n += 1;
                } else {
                    table.push((reading.status, 1));
                }
            }
            Ok(())
        },
    )?;
    if diagnostics {
        bounded(build, roms, &mut verdict)?;
    }
    for ((group, engine), table) in counts {
        let fields = table
            .iter()
            .map(|(status, count)| format!("'{status}': {count}"))
            .collect::<Vec<_>>()
            .join(", ");
        println!("{group} {engine} {{{fields}}}");
    }
    summaries::check(build, out, &mut verdict)?;
    Ok(verdict.code())
}
fn main() -> ExitCode {
    let args: Vec<_> = env::args_os().skip(1).map(PathBuf::from).collect();
    let [build, roms] = args.as_slice() else {
        panic!("usage: device_suite BUILD ROMS")
    };
    match check(build, roms) {
        Ok(code) => code.into(),
        Err(e) => {
            eprintln!("{e}");
            2.into()
        }
    }
}
