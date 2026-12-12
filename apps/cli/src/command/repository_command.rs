use clap::{Arg, ArgMatches, Command};
use pkg::{Url, publisher};
use std::error::Error;

pub(super) fn command() -> Command {
    Command::new("repository")
        .about("Manage repositories")
        .subcommand_required(true)
        .subcommand(
            Command::new("init")
                .about("Initialize a filesystem distribution")
                .arg(
                    Arg::new("repository")
                        .required(true)
                        .help("Destination file:// URI"),
                )
                .arg(super::distribution()),
        )
}

pub(super) fn run(args: &ArgMatches) -> Result<u8, Box<dyn Error>> {
    match args.subcommand() {
        Some(("init", args)) => {
            let uri = Url::parse(
                args.get_one::<String>("repository")
                    .ok_or("missing repository")?,
            )?;
            publisher::initialize(
                &uri,
                args.get_one::<String>("distribution")
                    .ok_or("missing distribution")?,
            )?;
            println!("Initialized {uri}");
            Ok(0)
        }
        _ => Err("missing repository command".into()),
    }
}
