use clap::{ArgMatches, Command};
use pkg::package::artifact::Artifact;
use std::{error::Error, path::PathBuf};

pub(super) fn command() -> Command {
    Command::new("validate")
        .about("Validate a package source directory")
        .arg(super::input())
}

pub(super) fn run(args: &ArgMatches) -> Result<u8, Box<dyn Error>> {
    let artifact = Artifact::build(
        args.get_one::<PathBuf>("directory")
            .ok_or("missing directory")?,
    )?;
    println!("Valid: {}", artifact.filename());
    Ok(0)
}
