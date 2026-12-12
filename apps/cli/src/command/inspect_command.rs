use clap::{Arg, ArgMatches, Command, value_parser};
use pkg::package::artifact::Artifact;
use std::{error::Error, path::PathBuf};

pub(super) fn command() -> Command {
    Command::new("inspect")
        .about("Inspect a package archive")
        .arg(
            Arg::new("archive")
                .required(true)
                .value_parser(value_parser!(PathBuf)),
        )
}

pub(super) fn run(args: &ArgMatches) -> Result<u8, Box<dyn Error>> {
    let artifact = Artifact::read_file_artifact(
        args.get_one::<PathBuf>("archive")
            .ok_or("missing archive")?,
    )?;
    println!("{}", artifact.inspect().package.manifest);
    Ok(0)
}
