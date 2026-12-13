use clap::{Arg, ArgAction, ArgMatches, Command};
use pkg::{
    PackageCoordinate, PackageId, PublicationRequest, RemovePolicy, RemoveRequest, RemoveTarget,
    Version,
};
use std::error::Error;

pub(super) fn configure(command: Command) -> Command {
    command
        .subcommand(Command::new("update").about("Refresh repository indexes"))
        .subcommand(Command::new("search").about("Search the package catalog")
            .arg(Arg::new("query").required(true)))
        .subcommand(Command::new("show").about("Show available package publications")
            .arg(Arg::new("package").required(true)))
        .subcommand(Command::new("resolve").about("Resolve a package and its dependencies")
            .arg(Arg::new("package").required(true)))
        .subcommand(Command::new("get").about("Acquire and retain a package and its dependencies")
            .arg(Arg::new("package").required(true)))
        .subcommand(Command::new("list").about("List locally retained packages"))
        .subcommand(Command::new("verify").about("Verify retained package artifacts")
            .arg(Arg::new("package").required(true)))
        .subcommand(Command::new("check").about("Check all retained packages and dependencies"))
        .subcommand(Command::new("repair").about("Repair damaged retained package artifacts"))
        .subcommand(
            Command::new("remove")
                .about("Remove a retained package")
                .arg(Arg::new("package").required(true))
                .arg(
                    Arg::new("force")
                        .long("force")
                        .action(ArgAction::SetTrue)
                        .help("Allow removal even when retained packages depend on the target"),
                ),
        )
        .subcommand(
            Command::new("purge")
                .about("Purge retained archive data")
                .arg(
                    Arg::new("archives")
                        .long("archives")
                        .action(ArgAction::SetTrue)
                        .help("Remove all retained package associations and their unreferenced archives"),
                )
                .arg(
                    Arg::new("orphans")
                        .long("orphans")
                        .action(ArgAction::SetTrue)
                        .help("Remove unreferenced archive files only"),
                ),
        )
}

fn request(value: &str) -> Result<PublicationRequest, Box<dyn Error>> {
    let (name, version) = match value.split_once('@') {
        Some((name, version)) => (name, Some(Version::parse(version)?)),
        None => (value, None),
    };
    if name.is_empty() {
        return Err("missing package name".into());
    }
    let id = PackageId(name.into());
    Ok(match version {
        Some(version) => PublicationRequest::Exact(PackageCoordinate { id, version }),
        None => PublicationRequest::Latest(id),
    })
}

pub(super) fn run(operation: &str, args: &ArgMatches) -> Result<u8, Box<dyn Error>> {
    let state = super::consumer_state::State::open(matches!(
        operation,
        "update" | "get" | "repair"
    ))?;
    let mut manager = state.manager;
    match operation {
        "update" => {
            let report = manager.update(super::consumer_state::utc_now()?)?;
            super::consumer_state::save_indexes(&state.directory, manager.indexes())?;
            for result in &report.sources {
                println!("{} {}: {:?}", result.source.uri, result.source.distribution, result.outcome);
            }
            println!("{} packages available", manager.catalog().len());
            return Ok(u8::from(report.has_failures()));
        }
        "search" => {
            for id in manager.search(args.get_one::<String>("query").ok_or("missing query")?) {
                println!("{}", id.0);
            }
        }
        "show" => {
            let value = args
                .get_one::<String>("package")
                .ok_or("missing package")?;
            let request = request(value)?;
            let (id, version) = match &request {
                PublicationRequest::Latest(id) => (id, None),
                PublicationRequest::Exact(coordinate) => (&coordinate.id, Some(&coordinate.version)),
                PublicationRequest::Qualified(_) => unreachable!(),
            };
            let mut found = false;
            for entry in manager.catalog().candidates(id) {
                let p = entry.publication();
                if version.is_some_and(|v| v != &p.coordinate.version) {
                    continue;
                }
                found = true;
                println!("Package: {}\nVersion: {}\nDescription: {}\nLicense: {}", p.coordinate.id.0, p.coordinate.version, p.description, p.license);
                println!("Repository: {}\nDistribution: {}\nIndex: {:?}", entry.source().uri, entry.source().distribution, entry.freshness());
                println!("Categories: {}\nKeywords: {}", p.categories.join(", "), p.keywords.join(", "));
                for (id, version) in &p.dependencies {
                    println!("Depends: {}@{}", id.0, version);
                }
                println!();
            }
            if !found {
                return Err(format!("package not found: {value}").into());
            }
        }
        "resolve" => {
            let request = request(args.get_one::<String>("package").ok_or("missing package")?)?;
            let closure = manager.resolve(&[request])?;
            for entry in closure.publications() {
                println!("{}@{}  {} {}", entry.coordinate().id.0, entry.coordinate().version, entry.source().uri, entry.source().distribution);
            }
        }
        "get" => {
            let request = request(args.get_one::<String>("package").ok_or("missing package")?)?;
            let result = manager.get(&[request]);
            // Acquisition may partially succeed. Persist all retained evidence before
            // reporting the acquisition error to the caller.
            super::archive_inventory::save(&state.directory, &manager.store().snapshot())?;
            let report = result?;
            for (entry, outcome) in report.outcomes {
                println!("{}@{}  {} {}: {:?}", entry.coordinate.id.0, entry.coordinate.version, entry.source.uri, entry.source.distribution, outcome);
            }
        }
        "list" => {
            for entry in manager.list() {
                let coordinate = &entry.coordinate;
                println!("{}@{}  {} {}", coordinate.coordinate.id.0, coordinate.coordinate.version, coordinate.source.uri, coordinate.source.distribution);
            }
        }
        "verify" => {
            let value = args
                .get_one::<String>("package")
                .ok_or("missing package")?;
            let request = request(value)?;
            let (id, version) = match &request {
                PublicationRequest::Latest(id) => (id, None),
                PublicationRequest::Exact(coordinate) => (&coordinate.id, Some(&coordinate.version)),
                PublicationRequest::Qualified(_) => unreachable!(),
            };
            let coordinates: Vec<_> = manager
                .list()
                .filter(|entry| {
                    &entry.coordinate.coordinate.id == id
                        && version.is_none_or(|version| {
                            &entry.coordinate.coordinate.version == version
                        })
                })
                .map(|entry| entry.coordinate.clone())
                .collect();
            if coordinates.is_empty() {
                return Err(format!("package is not retained: {value}").into());
            }
            let mut failed = false;
            for coordinate in coordinates {
                let label = format!(
                    "{}@{}  {} {}",
                    coordinate.coordinate.id.0,
                    coordinate.coordinate.version,
                    coordinate.source.uri,
                    coordinate.source.distribution
                );
                match manager.verify(&coordinate) {
                    Ok(()) => println!("{label}: Verified"),
                    Err(error) => {
                        eprintln!("{label}: Failed: {error}");
                        failed = true;
                    }
                }
            }
            return Ok(u8::from(failed));
        }
        "check" => {
            let issues = manager.check();
            if issues.is_empty() {
                println!("All retained packages and dependencies are healthy.");
            } else {
                for issue in issues {
                    match issue {
                        pkg::CheckIssue::Artifact(coordinate, error) => eprintln!(
                            "{}@{}  {} {}: artifact verification failed: {}",
                            coordinate.coordinate.id.0,
                            coordinate.coordinate.version,
                            coordinate.source.uri,
                            coordinate.source.distribution,
                            error
                        ),
                        pkg::CheckIssue::Dependency(coordinate, error) => eprintln!(
                            "{}@{}  {} {}: dependency check failed: {}",
                            coordinate.coordinate.id.0,
                            coordinate.coordinate.version,
                            coordinate.source.uri,
                            coordinate.source.distribution,
                            error
                        ),
                    }
                }
                return Ok(1);
            }
        }
        "remove" => {
            let value = args
                .get_one::<String>("package")
                .ok_or("missing package")?;
            let request = request(value)?;
            let target = match request {
                PublicationRequest::Latest(id) => RemoveTarget::Package(id),
                PublicationRequest::Exact(coordinate) => RemoveTarget::Coordinate(coordinate),
                PublicationRequest::Qualified(coordinate) => RemoveTarget::Qualified(coordinate),
            };
            let policy = if args.get_flag("force") {
                RemovePolicy::Force
            } else {
                RemovePolicy::ProtectDependents
            };
            let receipt = manager.remove(&RemoveRequest {
                targets: vec![target],
                policy,
            })?;
            let removed = receipt
                .packages()
                .iter()
                .map(|entry| {
                    format!(
                        "{}@{}  {} {}",
                        entry.coordinate.coordinate.id.0,
                        entry.coordinate.coordinate.version,
                        entry.coordinate.source.uri,
                        entry.coordinate.source.distribution,
                    )
                })
                .collect::<Vec<_>>();
            if let Err(error) = super::archive_inventory::save(
                &state.directory,
                &manager.store().snapshot(),
            ) {
                if let Err(rollback) = manager.abort_removal(receipt) {
                    return Err(format!(
                        "could not persist removal inventory ({error}); rollback also failed ({rollback})"
                    ).into());
                }
                return Err(error);
            }
            manager.finalize_removal(receipt)?;
            for package in &removed {
                println!("Removed {package}");
            }
            return Ok(0);
        }
        "purge" => {
            let archives = args.get_flag("archives");
            let orphans = args.get_flag("orphans");
            if archives == orphans {
                return Err("specify exactly one of --archives or --orphans".into());
            }
            if archives {
                let receipt = manager.purge_archives()?;
                let count = receipt.packages().len();
                if let Err(error) = super::archive_inventory::save(
                    &state.directory,
                    &manager.store().snapshot(),
                ) {
                    if let Err(rollback) = manager.abort_removal(receipt) {
                        return Err(format!(
                            "could not persist archive inventory ({error}); rollback also failed ({rollback})"
                        ).into());
                    }
                    return Err(error);
                }
                manager.finalize_removal(receipt)?;
                let removed = manager.purge_orphans()?;
                println!(
                    "Removed {count} retained package associations and {} orphan archives.",
                    removed.len()
                );
            } else {
                let removed = manager.purge_orphans()?;
                println!("Removed {} orphan archives.", removed.len());
            }
        }
        "repair" => {
            let report = manager.repair();
            // Repair can succeed for some artifacts and fail for others. Persist the
            // resulting store snapshot before reporting individual failures.
            super::archive_inventory::save(&state.directory, &manager.store().snapshot())?;
            let mut failed = false;
            if report.outcomes.is_empty() {
                println!("No damaged retained package artifacts found.");
            }
            for (coordinate, outcome) in report.outcomes {
                let label = format!(
                    "{}@{}  {} {}",
                    coordinate.coordinate.id.0,
                    coordinate.coordinate.version,
                    coordinate.source.uri,
                    coordinate.source.distribution
                );
                match outcome {
                    Ok(outcome) => println!("{label}: {outcome:?}"),
                    Err(error) => {
                        eprintln!("{label}: Repair failed: {error}");
                        failed = true;
                    }
                }
            }
            return Ok(u8::from(failed));
        }
        _ => return Err("unknown consumer command".into()),
    }
    Ok(0)
}
