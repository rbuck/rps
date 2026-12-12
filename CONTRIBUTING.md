# Contributing

## Set up a development shell

Install Rust and Cargo with [rustup](https://rustup.rs/). The workspace declares Rust 1.99 as its minimum supported version. Check out `hp15c-isa` version 0.3.0 beside `rps`; the workspace resolves it through `../hp15c-isa`.

```text
projects/
  hp15c-isa/
  rps/
```

From the RPS repository root:

```sh
rustup component add rustfmt clippy llvm-tools-preview
cargo build --workspace --locked
cargo run --locked -p rps -- --help
```

## Build and test

```sh
cargo fmt --all -- --check
cargo check --workspace --locked --all-targets
cargo test --workspace --locked -- --test-threads=1
cargo clippy --workspace --locked --all-targets --all-features -- -D warnings
cargo build --workspace --locked
```

To format code, run `cargo fmt --all`. To install the CLI for manual testing, run `cargo install --locked --path apps/cli`.

## Coverage and dependency checks

```sh
cargo install --locked cargo-llvm-cov
cargo llvm-cov --workspace --locked --html --fail-under-lines 80 -- --test-threads=1
cargo install --locked cargo-audit
cargo install --locked cargo-deny
cargo audit
cargo deny check
```

The HTML report is generated under `target/llvm-cov/html/`. Prefer tests of public behavior, error paths and state transitions over tests written only to increase coverage. Use deterministic memory and filesystem fixtures; do not require public network services for ordinary tests.

## Architecture and contributions

Read [the design specification](docs/DESIGN.md) before changing public contracts. Keep the library independent of the calculator engine. Use the existing Clap builder API; do not duplicate library behavior in the CLI. Keep changes focused, retain typed errors and preserve existing public contracts. Document new commands and tests alongside implementation changes.

## Preparing and publishing a release

The version in the root `Cargo.toml` (`workspace.package.version`) is the release version for both `rps` and `pkg`. The Git tag must be `v` followed by that version. The release workflow validates the tag against the CLI package, calls CI and publishes a GitHub release when a `v*` tag is pushed.

1. Update the workspace version. Refresh the lockfile with `cargo check --workspace`; review the `rps` and `pkg` entries and avoid unrelated dependency updates.
2. Run the build, test, formatting, Clippy, coverage and dependency checks above.
3. Commit and push to `master`. Wait for **Continuous integration** to pass before tagging. CI checks out the ISA repository from the same GitHub owner at ref `0.3.0`; confirm that ref exists and is accessible before the first build.
4. Create and push an annotated tag matching the actual package version:

   ```sh
   VERSION=0.1.0
   git tag -a "v$VERSION" -m "rps $VERSION"
   git push origin "v$VERSION"
   ```

   Check that the tag does not already exist. Do not move or reuse a published release tag.
5. Monitor **Release packaging**. It validates the version, runs CI, builds the supported targets, packages the binary and license, generates checksums, smoke tests the Linux archive and publishes generated release notes.
6. Confirm the release contains `rps-aarch64-apple-darwin.tar.gz`, `rps-x86_64-apple-darwin.tar.gz`, `rps-x86_64-unknown-linux-gnu.tar.gz` and `SHA256SUMS.txt`. Download the appropriate archive and checksum file, verify the checksum, extract into a temporary directory and run `rps/bin/rps --help` and `rps/bin/rps --version`. Install the verified executable into a directory on your `PATH` if desired.

## Sharing a source baseline

Run `bash scripts/archive.sh` from the repository root to archive committed HEAD. Pass a Git ref to archive another commit. The archive filename includes the UTC timestamp and short commit ID; uncommitted changes are not included.
