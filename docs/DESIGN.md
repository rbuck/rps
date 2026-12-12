# RPS — Design Specification

## Purpose and boundaries

RPS distributes mathematical software without changing the native calculator architecture. The `pkg` library depends on `hp15c-isa` for typed manifest labels, not on the engine, kernel or linker. Program bodies are retained as authored text; native parsing, linking, resource allocation and execution belong to the calculator subsystem.

The CLI (`apps/cli`) uses Clap's builder API and delegates publication to the library. The library supports both coordinated operations through `PackageManager` and independently usable lower-level components. Do not duplicate domain algorithms in the CLI.

## Components

| Module | Responsibility |
| --- | --- |
| `package` | Manifest, coordinates, symbol declarations, archive format and integrity |
| `publisher` | Filesystem repository initialization, packing and publication |
| `repository` | Source configuration, resource acquisition, index parsing and refresh |
| `catalog` | Derived searchable view of configured repository indexes |
| `resolver` | Version selection, dependency closure and local resolution |
| `store` | Verified local archive retention and inventory |
| `manager` | Coordinated configuration, resolution, acquisition and maintenance |

## Package contract

Schema version `1.0.0` uses TOML metadata. Required fields are `package.name`, `package.version`, `metadata.description`, `metadata.license` and at least one `exports` entry. Names begin with an ASCII letter and contain ASCII letters, digits, hyphens, underscores or periods. Versions are semantic versions. `package.relocatable` defaults to true. Optional `dependencies` specify exact versions; `imports` map native labels to declared dependency names. `exports` maps symbol names to native labels. Optional documentation metadata must refer to `README.md`; authors may be an array of strings. Optional `metadata.categories` and `metadata.keywords` are arrays of nonblank strings; omitted arrays are empty. Order and spelling are preserved.

A package archive contains exactly the four authored files under a package-name directory: `manifest.toml`, `program.rpn`, `README.md`, `LICENSE`. Archive construction normalizes timestamps, ownership and permissions. The reader enforces archive and file limits; SHA-256 and size identify the retained bytes. Package validation does not establish mathematical correctness, legal permission to distribute, or native program validity.

## Repository contract

A repository URI identifies a root with `dists/<distribution>/Packages.toml` indexes and a shared `pool/<name>_<version>.tar.gz`. Index schema `1.0.0` records coordinates, description, license, optional categories and keywords, exact dependencies, canonical filename, size and SHA-256. A publication is qualified by repository URI and distribution as well as package coordinate.

Within a repository, a coordinate identifies immutable content across distributions. Independent repositories may publish different bytes for the same coordinate. The publisher requires a single writer, retains identical archives idempotently, rejects conflicting bytes and writes the archive before the index. Failed publication can leave an unreferenced archive. Deployment and Git operations are outside the publisher.

## Resolution and persistence

Configured sources, retained indexes, local archive possession and calculator residency are independent. The catalog is derived from indexes and source precedence; it is not a separate authoritative persistent database. Refresh retains stale indexes on per-source failures. Resolution selects versions before source precedence, supports exact qualified requests and rejects incompatible dependency versions. Local resolution does not acquire missing packages.

Applications own durable persistence, storage paths and scheduling. Store removal is staged: persist the revised inventory before finalizing physical deletion, or abort the removal if persistence fails. Do not infer repository provenance from an unreferenced archive. The manager is synchronous; there is no implicit background refresh or calculator mutation.

## Integration direction (target)

The optional orchestrator will consume RPS and the engine's opt-in native module API (proposed feature `native-modules`). Existing calculator APIs must remain available and unchanged. The engine and kernel must not depend on RPS in the target architecture. The orchestrator translates package declarations into native module specifications; native resource allocation and residency remain authoritative in the engine. Both API surfaces operate on the same calculator instance and worker, without feature-dependent persistence incompatibility.

The primordial `rpn-programs` repository is an ordinary consumer of released RPS tooling, not a privileged or required source. Program provenance, redistribution rights and independently checked numerical results belong with the curated program collection.

## Historical design record

The [original package-management design](../crates/pkg/README.md) is retained for historical context. It predates the independent RPS workspace and several implemented milestones; its old crate names, bridge integration proposals and implementation status are not current authority. This document describes the current boundaries and distinguishes future integration from implemented functionality.

Catalog search matches package names, descriptions, categories and keywords by case-insensitive substring. Publication metadata must match the archive, including both discovery arrays. Empty arrays are omitted from serialized indexes. Older indexes without these fields remain readable; older strict index readers cannot read enriched indexes.
