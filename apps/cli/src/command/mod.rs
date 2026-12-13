use clap::{Arg, ArgMatches, Command, value_parser};
use std::{error::Error, path::PathBuf};

mod archive_inventory;
mod consumer_command;
mod consumer_state;
mod inspect_command;
mod pack_command;
mod publish_command;
mod publisher_config;
mod repository_command;
mod validate_command;

pub fn configure(command: Command) -> Command {
    consumer_command::configure(command)
        .subcommand(validate_command::command())
        .subcommand(pack_command::command())
        .subcommand(inspect_command::command())
        .subcommand(publish_command::command())
        .subcommand(repository_command::command())
}

pub fn handle(matches: &ArgMatches) -> Result<u8, Box<dyn Error>> {
    match matches.subcommand() {
        Some(("validate", args)) => validate_command::run(args),
        Some(("pack", args)) => pack_command::run(args),
        Some(("inspect", args)) => inspect_command::run(args),
        Some(("publish", args)) => publish_command::run(args),
        Some(("repository", args)) => repository_command::run(args),
        Some((
            operation @ (
                "update" | "search" | "show" | "resolve" | "get" | "list" | "verify" | "check"
                | "repair" | "remove" | "purge"
            ),
            args,
        )) => consumer_command::run(operation, args),
        _ => Err("missing command".into()),
    }
}

fn input() -> Arg {
    Arg::new("directory")
        .required(true)
        .value_parser(value_parser!(PathBuf))
        .help("Package source directory")
}

fn distribution() -> Arg {
    Arg::new("distribution")
        .long("distribution")
        .required(true)
        .help("Repository distribution")
}
