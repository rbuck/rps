use clap::{Arg, ArgMatches, Command};
use pkg::{Url, publisher};
use std::{error::Error, path::PathBuf};

pub(super) fn command() -> Command {
    Command::new("publish")
        .about("Publish a package to a filesystem repository")
        .arg(super::input())
        .arg(super::distribution())
        .arg(
            Arg::new("repository")
                .long("repository")
                .required(true)
                .help("Destination file:// URI"),
        )
}

pub(super) fn run(args: &ArgMatches) -> Result<u8, Box<dyn Error>> {
    let uri = Url::parse(
        args.get_one::<String>("repository")
            .ok_or("missing repository")?,
    )?;
    let vocabulary = super::publisher_config::category_vocabulary()?;
    let publication = publisher::publish(
        args.get_one::<PathBuf>("directory")
            .ok_or("missing directory")?,
        &uri,
        args.get_one::<String>("distribution")
            .ok_or("missing distribution")?,
        &vocabulary,
    )?;
    println!(
        "Published {}@{}",
        publication.coordinate.id.0, publication.coordinate.version
    );
    Ok(0)
}
