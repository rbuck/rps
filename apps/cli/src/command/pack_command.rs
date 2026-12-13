use clap::{Arg, ArgMatches, Command, value_parser};
use pkg::publisher;
use std::{error::Error, path::PathBuf};

pub(super) fn command() -> Command {
    Command::new("pack")
        .about("Construct a package archive")
        .arg(super::input())
        .arg(
            Arg::new("output")
                .long("output")
                .default_value(".")
                .value_parser(value_parser!(PathBuf))
                .help("Existing output directory"),
        )
}

pub(super) fn run(args: &ArgMatches) -> Result<u8, Box<dyn Error>> {
    let vocabulary = super::publisher_config::category_vocabulary()?;
    let path = publisher::pack(
        args.get_one::<PathBuf>("directory")
            .ok_or("missing directory")?,
        args.get_one::<PathBuf>("output").ok_or("missing output")?,
        &vocabulary,
    )?;
    println!("{}", path.display());
    Ok(0)
}
