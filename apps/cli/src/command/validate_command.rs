use clap::{ArgMatches, Command};
use pkg::publisher;
use std::{error::Error, path::PathBuf};

pub(super) fn command() -> Command {
    Command::new("validate")
        .about("Validate a package source directory")
        .arg(super::input())
}

pub(super) fn run(args: &ArgMatches) -> Result<u8, Box<dyn Error>> {
    let vocabulary = super::publisher_config::category_vocabulary()?;
    let artifact = publisher::validate(
        args.get_one::<PathBuf>("directory")
            .ok_or("missing directory")?,
        &vocabulary,
    )?;
    println!("Valid: {}", artifact.filename());
    Ok(0)
}
