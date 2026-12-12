# RPS

**RPN Package System — discover, distribute and reuse mathematical programs for programmable RPN calculators.**

RPS provides a Rust package-management library and command-line publication tools for HP-15C-compatible programs. It separates mathematical software distribution from calculator execution, so programs can be collected, documented, versioned and distributed independently of any particular calculator application.

---

### Why RPS?

Decades of RPN programming knowledge are scattered across manuals, books, websites and community forums. RPS provides a common package and repository format for preserving and sharing that work, including explicit dependencies and documentation.

* **Preserve the machine** — Package management does not extend the native instruction set or change calculator execution semantics.
* **Open repositories** — Publish static repositories on a filesystem or web host; no central registry is required.
* **Reusable mathematics** — Describe dependencies and exported entry points explicitly rather than copying routines between programs.
* **Offline acquisition and reuse** — The library supports retaining verified archives and resolving locally available packages independently of repository availability.

---

### Key Capabilities

* **Package authoring** — TOML manifests, RPN source, documentation and license bundled into deterministic TAR.GZ archives.
* **Publication** — Initialize filesystem distributions, validate packages, publish immutable versions and generate repository indexes.
* **Repository and catalog management (library)** — Ordered sources, index refresh, searchable catalogs and exact publication provenance.
* **Dependency resolution (library)** — Semantic versions, exact dependencies, multi-root resolution and conflict detection.
* **Acquisition and storage (library)** — Memory, filesystem and HTTPS resource adapters, SHA-256 integrity checks and local inventory maintenance.

The CLI exposes publication, catalog search and package acquisition commands. Additional maintenance is available through the Rust library; calculator installation, linking and execution are outside RPS.

---

### Supported Platforms

The release workflow targets macOS (Apple silicon and Intel) and Linux (x86-64, Ubuntu 24.04 build environment). Platform release verification is pending the first successful automated release.

---

### Quick Start

#### 1. Build and install

Install Rust 1.99 or later using [rustup](https://rustup.rs/). Check out `rps` and `hp15c-isa` (version 0.3.0) as sibling directories. From the RPS root:

```sh
cargo install --locked --path apps/cli
rps --help
```

#### 2. Author a package

Create a directory named `square` containing exactly `manifest.toml`, `program.rpn`, `README.md` and `LICENSE`. For example, `manifest.toml`:

```toml
schema_version = "1.0.0"

[package]
name = "square"
version = "1.0.0"

[exports]
this = "A"

[metadata]
description = "Square the value in X"
license = "MIT"
categories = ["mathematics"]
keywords = ["square", "power"]
```

The corresponding `program.rpn`:

```text
LBL A
ENTER
MUL
RTN
```

Provide a README describing the calling convention and expected results, and the applicable license text. Package validation checks metadata and archive structure, not native instruction semantics or mathematical correctness.

#### 3. Validate and package

```sh
rps validate square
rps pack square --output .
rps inspect square_1.0.0.tar.gz
```

#### 4. Initialize and publish to a local repository

Use an absolute filesystem URI (percent-encode spaces and other reserved characters as needed):

```sh
REPOSITORY=file:///tmp/rps-example-repository/
rps repository init "$REPOSITORY" --distribution stable
rps publish square --repository "$REPOSITORY" --distribution stable
```

The repository contains `dists/stable/Packages.toml` and `pool/square_1.0.0.tar.gz`. Publish from a single writer; deployment to a web host is a separate operation.

---

### Command Reference

| Command | Description |
| :--- | :--- |
| `rps validate DIRECTORY` | Validate package metadata and archive construction. |
| `rps pack DIRECTORY [--output DIRECTORY]` | Build an archive in an existing output directory (default: current directory). |
| `rps inspect ARCHIVE` | Read and display the archive manifest. |
| `rps repository init URI --distribution NAME` | Initialize a filesystem distribution. |
| `rps publish DIRECTORY --repository URI --distribution NAME` | Publish to an initialized filesystem distribution. |
| `rps --help` / `rps --version` | Display help or version. |

---

### Architecture

```text
RPS CLI (apps/cli)
  └── Package library (crates/pkg)
        ├── Package and publisher
        ├── Repository and acquisition
        ├── Catalog and resolver
        ├── Store and manager
        └── hp15c-isa (independent dependency)
```

RPS has no dependency on the calculator engine or linker. Applications own persistent state and scheduling. The CLI uses the same package and publication implementations as library consumers.

---

### Documentation

* [Design specification](docs/DESIGN.md) — Architecture, package and repository contracts, and integration boundaries.
* [Contributing](CONTRIBUTING.md) — Development, testing and release workflow.

---

### License

RPS is open-source software licensed under the **[MIT License](LICENSE)**. Distributed programs retain their own applicable licenses.

### Consuming a repository

Create `~/.rps/sources.toml` with the repositories to search:

```toml
schema_version = "1.0.0"

[[repositories]]
uri = "https://rbuck.github.io/rpn-programs/"
distributions = ["stable"]
```

```sh
rps update
rps search photography
rps show exposure-value
rps resolve exposure-value@1.0.0
rps get exposure-value@1.0.0
rps list
```

`show` lists available publications (optionally restricted to an exact version).
`resolve` selects a dependency closure using the library's existing resolution
rules. Without a version, it selects the latest eligible version. Queries use
persisted indexes without network access. `update` saves successful and stale
indexes even when some sources fail, and returns a nonzero status on refresh
failures. Index documents are stored by fingerprint under `~/.rps/indexes/`,
with `inventory.toml` identifying the active snapshot. Old documents are retained.

This increment assumes a single writer and a POSIX `date` command for UTC
refresh timestamps. `get` resolves against the persisted catalog and retains
verified archives for the entire dependency closure. Already retained verified
archives are reused without contacting the repository. `list` reports retained
publication identities, including repository and distribution. The application
persists their integrity and provenance in `~/.rps/archives/inventory.toml`,
including successful acquisitions preceding a partial failure. Unreferenced
archives are not inferred to be retained packages. A catalog is still required
for `get`; local-only resolution is a separate library operation.
