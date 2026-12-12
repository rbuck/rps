use clap::{
    Command,
    builder::styling::{Style, Styles},
};
use std::process::ExitCode;

mod command;

const STYLES: Styles = Styles::styled()
    .header(Style::new().bold().underline())
    .usage(Style::new().bold().underline())
    .literal(Style::new().bold());

fn main() -> ExitCode {
    let matches = command::configure(
        Command::new("rps")
            .version(env!("CARGO_PKG_VERSION"))
            .about("Calculator package manager")
            .styles(STYLES)
            .subcommand_required(true)
            .arg_required_else_help(true),
    )
    .get_matches();
    match command::handle(&matches) {
        Ok(code) => ExitCode::from(code),
        Err(err) => {
            let operation = matches.subcommand_name().unwrap_or("command");
            eprintln!("rps: {operation}: {err}");
            let mut source = err.source();
            while let Some(cause) = source {
                eprintln!("  Caused by: {cause}");
                source = cause.source();
            }
            ExitCode::FAILURE
        }
    }
}
