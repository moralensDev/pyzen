//! Binary entry point for the `pyzen` compiler CLI.

#![forbid(unsafe_code)]

use std::process::ExitCode;

fn main() -> ExitCode {
    pyzen_cli::main_entry()
}
