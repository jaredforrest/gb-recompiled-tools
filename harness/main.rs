//! Host-only instruction and fusion oracle against the generated cartridge ABI.
use std::process::ExitCode;
#[allow(
    dead_code,
    non_camel_case_types,
    non_upper_case_globals,
    non_snake_case
)]
mod ffi {
    include!(env!("GBTOOLS_BINDINGS"));
}
#[cfg(not(fusion))]
mod arms;
#[cfg(fusion)]
mod fusion;
mod machine;

pub type Result<T> = std::result::Result<T, String>;

struct Random(u32);
impl Random {
    fn sample(&mut self) -> u16 {
        self.0 = self.0.wrapping_mul(1664525).wrapping_add(1013904223);
        (self.0 >> 16) as u16
    }
}
fn main() -> ExitCode {
    #[cfg(fusion)]
    let outcome = fusion::run();
    #[cfg(not(fusion))]
    let outcome = arms::run();
    match outcome {
        Ok(()) => ExitCode::SUCCESS,
        Err((code, error)) => {
            eprintln!("{error}");
            ExitCode::from(code)
        }
    }
}
