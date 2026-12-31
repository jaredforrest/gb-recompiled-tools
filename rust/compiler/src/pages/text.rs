//! In-memory output for generated Rust and map files.
//! Format into the existing buffer so large cartridges need no per-line allocation.
use std::fmt::{Arguments, Write};

pub(super) trait SourceText {
    fn emit(&mut self, args: Arguments<'_>);
    fn emit_line(&mut self, args: Arguments<'_>);
}

impl SourceText for String {
    fn emit(&mut self, args: Arguments<'_>) {
        // INVARIANT: String writes are infallible and our formatters use only strings, integers and chars.
        self.write_fmt(args).expect("formatting compiler output");
    }

    fn emit_line(&mut self, args: Arguments<'_>) {
        self.emit(args);
        self.push('\n');
    }
}
