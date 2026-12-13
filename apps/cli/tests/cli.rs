use pkg::{
    PackageId, PackageManager, PublicationRequest, RepositorySpec, SourcesList, Url,
    repository::acquisition::{AcquisitionDispatcher, FileAcquirer},
    store::{PackageStore, StoreInventory},
};
use std::{
    fs,
    path::PathBuf,
    process::Command,
    sync::atomic::{AtomicU64, Ordering},
};

static NEXT: AtomicU64 = AtomicU64::new(0);
struct Directory(PathBuf);
impl Directory {
    fn new() -> Self {
        loop {
            let path = std::env::temp_dir().join(format!(
                "cpm-cli-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            match fs::create_dir(&path) {
                Ok(()) => return Self(path),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) => panic!("{e}"),
            }
        }
    }
}
impl Drop for Directory {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn run(args: &[&str], success: bool) {
    let home = Directory::new();
    run_with_home(args, success, &home.0);
}

fn run_with_home(args: &[&str], success: bool, home: &std::path::Path) {
    let output = Command::new(env!("CARGO_BIN_EXE_rps"))
        .env("HOME", home)
        .env("USERPROFILE", home)
        .args(args)
        .output()
        .unwrap();
    assert_eq!(
        output.status.success(),
        success,
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn publish_and_consume() {
    let temp = Directory::new();
    let input = temp.0.join("source");
    fs::create_dir(&input).unwrap();
    fs::write(
        input.join("manifest.toml"),
        r#"schema_version = "1.0.0"
[package]
name = "demo"
version = "1.0.0"
[exports]
this = "A"
[metadata]
description = "Example"
license = "MIT"
categories = ["mathematics"]
keywords = ["Power law"]
"#,
    )
    .unwrap();
    fs::write(input.join("program.rpn"), "LBL A\nRTN\n").unwrap();
    fs::write(input.join("README.md"), "Example").unwrap();
    fs::write(input.join("LICENSE"), "MIT").unwrap();
    let uri = Url::from_directory_path(temp.0.join("repository")).unwrap();
    let input_str = input.to_str().unwrap();
    run(&["validate", input_str], true);
    run(
        &["pack", input_str, "--output", temp.0.to_str().unwrap()],
        true,
    );
    run(
        &[
            "inspect",
            temp.0.join("demo_1.0.0.tar.gz").to_str().unwrap(),
        ],
        true,
    );
    run(
        &[
            "repository",
            "init",
            uri.as_str(),
            "--distribution",
            "stable",
        ],
        true,
    );
    let publish = [
        "publish",
        input_str,
        "--repository",
        uri.as_str(),
        "--distribution",
        "stable",
    ];
    run(&publish, true);
    let index = temp.0.join("repository/dists/stable/Packages.toml");
    let original = fs::read(&index).unwrap();
    #[cfg(unix)]
    {
        // Exercise separate CLI processes against the same persisted Sources list.
        let consumer_home = Directory::new();
        let config = consumer_home.0.join(".rps");
        fs::create_dir(&config).unwrap();
        fs::write(config.join("sources.toml"), format!(
            "schema_version = \"1.0.0\"\n[[repositories]]\nuri = \"{}\"\ndistributions = [\"stable\"]\n", uri
        )).unwrap();
        run_with_home(&["update"], true, &consumer_home.0);
        let consumer = |args: &[&str]| {
            Command::new(env!("CARGO_BIN_EXE_rps"))
                .env("HOME", &consumer_home.0)
                .env("USERPROFILE", &consumer_home.0)
                .args(args).output().unwrap()
        };
        let output = consumer(&["search", "Power law"]);
        assert!(output.status.success());
        assert_eq!(String::from_utf8(output.stdout).unwrap().trim(), "demo");
        let output = consumer(&["show", "demo@1.0.0"]);
        assert!(output.status.success());
        assert!(String::from_utf8(output.stdout).unwrap().contains("License: MIT"));
        let output = consumer(&["list"]);
        assert!(output.status.success());
        assert!(output.stdout.is_empty());
        let output = consumer(&["get", "demo@1.0.0"]);
        assert!(output.status.success());
        assert!(String::from_utf8_lossy(&output.stdout).contains("Acquired"));
        assert!(config.join("archives/inventory.toml").is_file());
        let output = consumer(&["list"]);
        assert!(output.status.success());
        assert!(String::from_utf8_lossy(&output.stdout).contains("demo@1.0.0"));
        let pool = temp.0.join("repository/pool");
        let offline_pool = temp.0.join("offline-pool");
        fs::rename(&pool, &offline_pool).unwrap();
        let output = consumer(&["get", "demo"]);
        assert!(output.status.success());
        assert!(String::from_utf8_lossy(&output.stdout).contains("Reused"));
        fs::rename(&offline_pool, &pool).unwrap();
        assert!(!consumer(&["get", "missing"]).status.success());
        assert!(consumer(&["list"]).status.success());
        // Remove the remote index temporarily: resolve must use persisted metadata.
        fs::remove_file(&index).unwrap();
        let output = consumer(&["resolve", "demo@1.0.0"]);
        assert!(output.status.success());
        assert!(String::from_utf8(output.stdout).unwrap().contains("demo@1.0.0"));
        assert!(!consumer(&["resolve", "demo@9.0.0"]).status.success());
        assert!(!consumer(&["resolve", "missing"]).status.success());
        assert!(!consumer(&["update"]).status.success());
        assert!(consumer(&["resolve", "demo"]).status.success());
        fs::write(&index, &original).unwrap();
        run_with_home(&["update"], true, &consumer_home.0);

        let output = consumer(&["verify", "demo@1.0.0"]);
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(String::from_utf8_lossy(&output.stdout).contains("Verified"));
        assert!(consumer(&["check"]).status.success());

        let archive = fs::read_dir(config.join("archives"))
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .find(|path| path.extension().is_some_and(|extension| extension == "gz"))
            .unwrap();
        let original_archive = fs::read(&archive).unwrap();
        fs::write(&archive, b"damaged archive").unwrap();
        assert!(!consumer(&["verify", "demo@1.0.0"]).status.success());
        let output = consumer(&["repair"]);
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(String::from_utf8_lossy(&output.stdout).contains("Repaired"));
        assert!(consumer(&["verify", "demo@1.0.0"]).status.success());
        assert!(consumer(&["check"]).status.success());
        assert_ne!(fs::read(&archive).unwrap(), b"damaged archive");
        assert_eq!(fs::read(&archive).unwrap(), original_archive);

        let output = consumer(&["remove", "demo"]);
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(String::from_utf8_lossy(&output.stdout).contains("Removed demo@1.0.0"));
        assert!(consumer(&["list"]).stdout.is_empty());
        assert!(!archive.exists());

        let output = consumer(&["get", "demo@1.0.0"]);
        assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
        let output = consumer(&["purge", "--archives"]);
        assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
        assert!(consumer(&["list"]).stdout.is_empty());
        let inventory = fs::read_to_string(config.join("archives/inventory.toml")).unwrap();
        assert!(!inventory.contains("[[packages]]"));

        let archives = config.join("archives");
        let orphan = archives.join(format!("demo_1.0.0_{}.tar.gz", "0".repeat(64)));
        fs::write(&orphan, b"orphan").unwrap();
        let unrelated = archives.join("notes.tar.gz");
        fs::write(&unrelated, b"keep").unwrap();
        assert!(!consumer(&["purge"]).status.success());
        assert!(!consumer(&["purge", "--archives", "--orphans"]).status.success());
        let output = consumer(&["purge", "--orphans"]);
        assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
        assert!(!orphan.exists());
        assert!(unrelated.exists());
    }
    let repository = temp.0.join("repository");
    for relative in [
        "index.html",
        "dists/index.html",
        "dists/stable/index.html",
        "pool/index.html",
    ] {
        fs::write(repository.join(relative), "<html>Repository</html>").unwrap();
    }
    let unexpected = repository.join("dists/unexpected.txt");
    fs::write(&unexpected, "unexpected").unwrap();
    let home = Directory::new();
    let output = Command::new(env!("CARGO_BIN_EXE_rps"))
        .env("HOME", &home.0)
        .env("USERPROFILE", &home.0)
        .args(publish)
        .output()
        .unwrap();
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("rps: publish: unexpected distribution entry"),
        "{stderr}"
    );
    assert!(stderr.contains(unexpected.to_str().unwrap()), "{stderr}");
    assert_eq!(fs::read(&index).unwrap(), original);
    fs::remove_file(unexpected).unwrap();
    #[cfg(unix)]
    {
        let html = repository.join("dists/index.html");
        fs::remove_file(&html).unwrap();
        std::os::unix::fs::symlink(repository.join("index.html"), &html).unwrap();
        run(&publish, false);
        fs::remove_file(&html).unwrap();
        fs::write(html, "<html>Repository</html>").unwrap();
    }
    run(&publish, true);
    assert_eq!(fs::read(&index).unwrap(), original);
    assert_eq!(
        fs::read_to_string(repository.join("dists/index.html")).unwrap(),
        "<html>Repository</html>"
    );
    run(
        &[
            "repository",
            "init",
            uri.as_str(),
            "--distribution",
            "experimental",
        ],
        true,
    );
    run(
        &[
            "publish",
            input_str,
            "--repository",
            uri.as_str(),
            "--distribution",
            "experimental",
        ],
        true,
    );
    fs::write(input.join("README.md"), "Changed").unwrap();
    run(&publish, false);
    assert_eq!(fs::read(&index).unwrap(), original);
    let mut sources = SourcesList::new();
    sources
        .add_repository(RepositorySpec {
            uri,
            distributions: vec!["stable".into()],
        })
        .unwrap();
    let mut acquisition = AcquisitionDispatcher::default();
    acquisition.register("file", FileAcquirer).unwrap();
    let store = temp.0.join("archives");
    fs::create_dir(&store).unwrap();
    let mut manager = PackageManager::new(
        sources,
        PackageStore::open(&store, StoreInventory::default()).unwrap(),
        acquisition,
    )
    .unwrap();
    assert_eq!(
        manager
            .update("2026-12-11T10:00:00Z".parse().unwrap())
            .unwrap()
            .updated_count(),
        1
    );
    assert_eq!(manager.search(" MATHEMATICS ").count(), 1);
    assert_eq!(manager.search("power LAW").count(), 1);
    let report = manager
        .get(&[PublicationRequest::Latest(PackageId("demo".into()))])
        .unwrap();
    assert_eq!(report.outcomes.len(), 1);
    assert!(manager.prepare_local(&report.closure).is_ok());
}

#[test]
fn publisher_category_policy() {
    let temp = Directory::new();
    let home = Directory::new();
    let input = temp.0.join("source");
    fs::create_dir(&input).unwrap();
    fs::write(input.join("program.rpn"), "LBL A\nRTN\n").unwrap();
    fs::write(input.join("README.md"), "Example").unwrap();
    fs::write(input.join("LICENSE"), "MIT").unwrap();
    fs::write(
        input.join("manifest.toml"),
        r#"schema_version = "1.0.0"
[package]
name = "demo"
version = "1.0.0"
[exports]
this = "A"
[metadata]
description = "Example"
license = "MIT"
categories = ["optics"]
"#,
    )
    .unwrap();
    let source = input.to_str().unwrap();
    let output = temp.0.to_str().unwrap();
    let uri = Url::from_directory_path(temp.0.join("repository")).unwrap();
    let validate = ["validate", source];
    let pack = ["pack", source, "--output", output];
    let publish = [
        "publish",
        source,
        "--repository",
        uri.as_str(),
        "--distribution",
        "stable",
    ];
    run(
        &[
            "repository",
            "init",
            uri.as_str(),
            "--distribution",
            "stable",
        ],
        true,
    );
    for args in [&validate[..], &pack[..], &publish[..]] {
        run_with_home(args, false, &home.0);
    }
    fs::create_dir(home.0.join(".rps")).unwrap();
    let config = home.0.join(".rps/keywords.toml");
    fs::write(&config, "categories = ['optics']\n").unwrap();
    for args in [&validate[..], &pack[..], &publish[..]] {
        run_with_home(args, true, &home.0);
    }
    fs::write(&config, "invalid TOML!").unwrap();
    run_with_home(&validate, false, &home.0);
    run_with_home(
        &[
            "inspect",
            temp.0.join("demo_1.0.0.tar.gz").to_str().unwrap(),
        ],
        true,
        &home.0,
    );
}
