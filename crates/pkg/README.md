# Package Management — Architecture and Design

**Design baseline:** 2026-12-10 · PKG02B  
**Workspace crate:** `hpc15c-pkg` (current spelling; product naming remains open)

This document defines the package-management subsystem, its rationale, contracts, operational semantics, distribution model and integration with the iQ-15C calculator. It consolidates the earlier program-management specification and subsequent CPM architecture decisions. Accepted decisions supersede conflicting historical proposals. Sections marked *target* describe intended behavior, not claims of current implementation.

## 1. Purpose and values

**Extend the tooling, not the machine.**

The system makes historical and contemporary HP-15C programs discoverable, documented, testable, distributable and reusable. It preserves the programming knowledge of the community, including official handbooks, historical publications, enthusiast contributions and original programs. It supports applications that supply programs as well as users who author or download them.

- **Compatibility:** preserve original instructions, keyboard sequences, native representation, continuous program memory, resource constraints and execution semantics. No new architectural registers, labels, private runtime namespaces or dynamic linking.
- **Preservation and attribution:** distinguish original, transcribed, corrected, optimized and derived programs; preserve original listings and authorship where lawful and available. Record provenance, publication dates, pages, URLs, retrieval dates and modifications; never invent missing historical facts.
- **Verifiability:** retain worked examples, independent expected results, numerical tolerances and verification provenance. Distinguish engine testing from hardware verification.
- **Consumer control:** explicit acquisition and installation; repository ordering intentionally permits local overrides and alternative implementations.
- **Reproducibility and transparency:** deterministic resolution for a given inventory and policy, with selected repository and content digest recorded. Coordinates alone do not guarantee identical bytes because independent repositories may publish different contents.
- **Offline operation:** downloaded packages and cached catalogs remain usable without network access; calculator operation never depends on a repository.
- **Portability and simplicity:** static repositories, standard archive and metadata formats, no mandatory account, server, database or hosted API. No host-language executable code in packages.
- **Architectural integrity:** clear responsibility, narrow interfaces, independent subsystems, authoritative state owned once, and no dependency cycles. Flag suspected or confirmed architectural violations explicitly before introducing workarounds.

## 2. System boundaries

```mermaid
---
config:
  layout: grid
---
flowchart TD
    App[Application / frontend] --> Bridge[Bridge / orchestrator]
    Bridge --> Pkg[hpc15c-pkg]
    Bridge --> Kernel[Native kernel: parser, linker, machine]
    Pkg --> ISA[Public hp15c-isa]
    Kernel --> ISA
    Pkg --> Repo[Repositories and local package store]
```

Arrows denote dependencies or use, not ownership of the calculator state. The ISA is a separately published standard and typed instruction vocabulary; it is not a package manager or high-level source parser. The package manager may use ISA label types for manifest operands but must not interpret program bodies. The kernel has no package-manager dependency, and the package manager has no kernel/linker dependency. The bridge is the integration boundary and owns translation, orchestration and lifecycle coordination. The application owns persistent storage policy and paths.

| Component | Owns | Does not own |
|---|---|---|
| Package manager | Manifests, artifacts, repositories, catalogs, version/dependency resolution, acquisition, local inventory | Program parsing, linking, calculator memory, execution |
| Parser | Text-to-native-instruction conversion | Repository or package semantics |
| Linker | Native module analysis, symbol resolution, allocation, relocation, emitted instructions | Package coordinates, versions, network, persistent package state |
| Machine/kernel | Native memory, execution, actual resources, atomic program mutation | Repository metadata or package identity |
| Bridge/orchestrator | Package-to-module adaptation, worker boundary, residency associations, lifecycle | Independent duplicate machine state |
| Application | UI, storage configuration, persistence policy, scheduling | Independent resolver or linker implementation |

### 2.1 Workspace organization

The consolidated package crate is already present. Its required top-level organization is:

```text
hpc15c-pkg/
  Cargo.toml
  README.md
  src/
    lib.rs
    package/
    resolver/
    repository/
    catalog/
    store/
  tests/
```

`lib.rs` and `mod.rs` contain documentation, attributes, declarations and deliberate re-exports only. Domain types, traits, errors and algorithms belong in focused implementation files. Organize by cohesive responsibility, not by arbitrary size or a proliferation of crates. Artifact codecs belong under `package/`; index codecs under `repository/`. Catalog and store are currently placeholders. Avoid generic abstractions until needed; use traits where real substitutability exists (protocol adapters, version policy, acquisition/store boundaries as appropriate).

Longer term the workspace may consolidate native core, parser and linker into a kernel crate, retain the package manager as an independent crate, and retain the bridge as orchestrator. The public ISA remains independent. This is a logical target, not authorization for unrelated physical restructuring.

## 3. Independent inventories and identities

Repository configuration, repository metadata, locally possessed artifacts and calculator residency are distinct state domains. A catalog entry does not imply local possession; local possession does not imply installation; removing a local artifact does not unload a program. A resident native program may remain executable after its package or repository disappears.

| Identity | Meaning |
|---|---|
| Package ID | Stable machine-readable name, independent of labels, memory and version |
| Concrete coordinate | Package ID + exact SemVer |
| Request | Package ID + version selector (exact or future `latest`) |
| Repository-qualified coordinate | Repository URI + concrete repository-relative coordinate |
| Artifact location | Indexed relative filename resolved against repository URI |
| Content identity | SHA-256 of exact compressed archive bytes |
| Module identity | Opaque caller-assigned linker identifier, not a package coordinate |

Dependencies are repository-independent. The consumer chooses their source. Published versions are immutable within a repository across all distributions. Independent repositories may publish different contents for the same coordinate. Preserve repository provenance and digest in resolved and stored records. `latest` is an alias/selector, never a concrete manifest version or filesystem symlink.

## 4. Package contract (accepted target)

A package is the unit of acquisition, verification, distribution and versioning. It may contain several routines in one native program image. Authored directory and distribution archive have identical logical contents; there is no compilation or generated intermediate manifest in packaging.

```text
absolute-plus-x_1.0.0.tar.gz
  absolute-plus-x/
    manifest.toml
    program.rpn
    README.md
    LICENSE
```

All four files are mandatory. TAR.GZ is the sole initial distribution format; filenames follow `<package>_<version>.tar.gz`. The root directory is the package name. `README.md` describes usage; `LICENSE` supplies applicable terms. Earlier source-repository conventions included per-version `.gitignore`, `CHANGELOG.md` and test definitions; these are not additional mandatory archive entries. Provenance and tests remain ecosystem requirements, but their final optional artifact layout/schema is open. Do not introduce `values.yaml` or unrelated assets/examples/reference directories as mandatory contents.

```toml
schema_version = "1.0.0"

[package]
name = "absolute-plus-x"
version = "1.0.0"
# relocatable = true

[dependencies]
square = "1.0.0"
root = "1.0.0"

[imports]
A = "square"
B = "root"

[exports]
this = "C"

[metadata]
description = "Example program demonstrating external subroutine dependencies."
documentation = "README.md"
authors = ["Example Author"]
license = "MIT"
```

Required: schema version, package name/version, explicit exports, description and license. Relocatable defaults true; dependencies/imports may be omitted. Documentation and authors are optional metadata; defaulting documentation to README.md is proposed. License identifiers should preferably be SPDX. Schema version is a quoted SemVer string, independent of package and engine versions. Unknown operational fields are errors, not silently ignored; descriptive metadata can be extended without hiding operational requirements. Preserve original manifest and descriptive metadata in the eventual package representation. The exact name grammar and schema compatibility rules need final specification; the prototype accepts an ASCII letter followed by ASCII alphanumerics, hyphens, underscores or periods, whereas an earlier proposal favored lowercase hyphenated identifiers.

Exports map public symbol names to native local labels. `this = "A"` is an encouraged convention for a single public entry point, not a reserved symbol. No automatic export detection in the package manager: labels may be private, and parsing bodies belongs downstream. Authoring tools may suggest exports. Quote decimal label keys in TOML. Imports currently map a local label to a declared dependency's same-named export. **The `this` convention does not automatically change import binding:** a dependency exporting only `this` cannot satisfy a same-named `square` import under the current grammar. Qualified symbol syntax or an explicit binding contract remains to be settled; do not silently reinterpret `this`.

The program is human-readable native RPN source, preserving original instruction semantics. Textual conveniences must compile to native instructions. Shared numeric-aware parsing is planned in the engine workspace, not in the public ISA or package manager. Canonical native keystroke listings should be generatable. Package acquisition validates manifest and artifact, not program-body semantics.

### 4.1 Artifact processing

The builder validates required files and manifest, then writes the archive. The reader validates the archive and returns metadata, source and supporting contents. Normalize ordering, timestamps, ownership and modes for reproducible archives. The Rust artifact API provides build, read, inspect, verify and extract operations. Publishing uses static repositories and Rust tools sharing the package-manager API. Reader/writer should be reusable by CLI, index generator and acquisition without duplicating codecs. No pluggable archive-format framework is needed.

Reject malformed archives, duplicate member paths, absolute paths, traversal, symlinks, hard links, special files and entries outside the package root. Bound compressed bytes, decompressed bytes, entry count and individual file size. Validate identity against requested coordinate, and size/digest against trusted index before decoding. Do not extract untrusted archives into arbitrary filesystem locations. Initial artifact limits: 4 MiB per file, 16 MiB compressed and 17 MiB expanded. The initial archive supports exactly the four mandatory files and an optional root directory entry. Schema 1.0.0 is accepted exactly.

## 5. Repositories, sources and publishing

Repositories are independently configured sources, not necessarily one central authority. A public community repository can be the default, with mirrors, private repositories and local development repositories supported. Separate repository layout from transport; the same layout may be served by file or HTTPS. Git/SSH, Git release adapters and other protocols may be added later. Memory adapters support deterministic tests.

Proposed static layout (indexed paths are authoritative, not synthesized by the client):

```text
repository/
  dists/
    staging/Packages.toml
    stable/Packages.toml
  pool/
    square_1.0.0.tar.gz
    square_1.1.0.tar.gz
```

The pool is append-only. Identical republication is idempotent; changed bytes require a new version, even after withdrawal. Promotion changes distribution indexes only. Reject duplicate coordinates in malformed indexes. No physical `latest` directory, duplicate archive or symlink is needed. Repository indexes are distinct bootstrap artifacts, not packages with reserved names. Reuse the same acquisition infrastructure for indexes and package archives.

The ordered Sources configuration is restored into `SourcesList`. Illustrative persistence format:

```toml
schema_version = "1.0.0"
[[repositories]]
uri = "file:///Users/developer/repository/"
distributions = ["development"]
[[repositories]]
uri = "https://community.example.org/packages/"
distributions = ["stable"]
```

First source wins for an identical coordinate. Preserve lower-priority candidates and provenance so removal of an overriding repository reveals the next candidate. Protocol does not determine priority. Distinguish absence from protocol, integrity and decoding errors; do not silently fall through to another source on integrity failure. Exact policy for `latest` across repositories (repository-family precedence versus globally highest version) remains open; repository-first was recommended. The resolver derives `latest` from concrete SemVer versions, excluding prereleases by default. No persisted alias is required. Use one version-selection policy for catalog and local store, not competing implementations.

### 5.1 Intentional substitution

A dependency such as `square = "1.0.0"` does not specify a repository. A developer may publish a patched `square` at the same version in a higher-priority local repository, regenerate its index, run `update`, then `get`. Existing dependents need no edits. Removing the local source restores upstream selection. This is an intentional feature, not an accidental loophole. It also permits malicious or incompatible substitutions, so preserve provenance and digest and make selection inspectable. No automatic calculator mutation occurs. Repository pinning and qualified dependency syntax are deferred.

### 5.2 Index and publishing workflow

The index lists concrete coordinates, description, license, exact dependencies, repository-relative artifact filename, compressed size and SHA-256; richer searchable metadata may be added. Dependencies in the index permit complete resolution without downloading program artifacts. The manifest remains authoritative; verify consistency when acquiring. The accepted index format is `Packages.toml`:

```toml
schema_version = "1.0.0"
[[packages]]
name = "square"
version = "1.0.0"
description = "Compute the square of a number."
license = "MIT"
filename = "pool/square_1.0.0.tar.gz"
size = 1024
sha256 = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
```

Example size and digest are placeholders. Earlier JSONL/inventory proposals are superseded in direction by a per-repository index, but final serialization is open. Generate indexes by enumerating published archives, reading manifests through the shared codec, calculating exact byte size and digest, and writing metadata. Static publishing is the recommended first workflow: build, place archive, regenerate index, publish. A Rust tool reusing this crate is preferred over a second independent Python implementation. CI or a managed repository service may reuse the same APIs later. Publish coherent index snapshots; report digest conflicts rather than accepting unexpected bytes. Signed metadata or content-addressed retrieval can improve trust/race handling later; neither is required initially.

SHA-256 verifies integrity relative to the index, not publisher authenticity. HTTPS protects transport under its trust model; repository signing and key management are deferred. Local sources are trusted according to consumer configuration. Bound retrieval and validate paths/URIs; never let an index silently escape the intended repository trust boundary.

## 6. Public operations (target)

| API | Semantics |
|---|---|
| `add_repository` | Add validated repository definition, preserve order, reject duplicates |
| `remove_repository` | Remove source; proposed removal of its catalog contribution, without deleting artifacts |
| `update` | Refresh indexes for ALL configured sources and rebuild catalog; metadata only |
| `search` | Query local catalog, no network |
| `resolve` | Select coordinates, sources and complete dependency closure; target metadata-only |
| `get` | Resolve and acquire missing artifacts and dependencies into local store |
| `list` | Enumerate locally retained packages |
| `remove` | Remove local artifacts, not calculator programs |
| `restore` | Restore persisted package-manager state without network |

Repository addition and metadata refresh are separate operations (recommended); removal should reveal lower-priority candidates. `update` never downloads actual package archives, replaces/deletes local artifacts, parses instructions, links or changes calculator memory. Retain last successfully validated index on refresh failure, report per-source failure and replace metadata atomically; proposed policy is to allow successful sources to refresh independently. Optional automatic refresh belongs to application policy, is configurable/disableable, and updates metadata only; historical seven-day default was a proposal, not a requirement.

`get` consults local store, reuses verified matching artifacts, and acquires missing artifacts. A changed digest for a known repository publication is a conflict, not an upgrade. Offline use of already retained artifacts must remain possible. Retain independent source associations and deduplicate identical artifacts. Store is deliberate retained inventory, not an expendable cache. `flush` semantics remain undecided. No implicit upgrades, eviction, installation or unloading.

The catalog combines per-source indexes with provenance and precedence. Search should support exact ID/name first, normalized name next, categories/keywords next, description and other metadata last. Deterministic lexical search initially; filters may include author, compatibility, verification status and local availability. Residency filters are composed by the application/orchestrator, not owned by the catalog. Search and browse operate offline.

## 7. Resolution and acquisition

The current prototype resolves exact versions, one selected version per package ID in a closure. Multiple requested roots are supported, identical roots deduplicated preserving order, shared dependencies acquired once, cycles terminate by visited-package tracking, conflicts and coordinate mismatches reported with requesting dependency context. Cycles are not native execution loops; no blanket cycle rejection is required for this closure algorithm. Native subroutine depth remains a machine constraint. Empty requests fail; no partial closure is returned on failure (not a guarantee of rollback of future store writes). Advanced ranges, SAT solving and automatic upgrades are deferred.

### 7.1 Existing call path (post-PKG02B)

Source inspected: archive `c6b84165` with PKG02B applied. The caller currently assembles packages and invokes loader and calculator separately; no unified manager façade exists yet.

```text
Package::parse(manifest, program)
  -> PackageSpec::parse(manifest)
  -> Package { spec, source, manifest }

Loader<S>::load(&LoadRequest { programs })
  -> breadth-first dependency traversal
  -> PackageSource::acquire(coordinate)
     [SourcesResolver implementation]
     -> SourcesResolver::resolve(coordinate)
        -> ordered SourcesList repositories
        -> registered Resolver::resolve(repository, coordinate)
        -> first Some(PackageLocation { coordinate, uri })
     -> SourcesResolver::acquire(location)
        -> registered Resolver::acquire(location)
  -> coordinate validation, dependency enqueue, dedup/conflict checks
  -> PackageClosure { roots, packages }
```

`Resolver` adapters advertise schemes; duplicate scheme registration is rejected. `MemoryPackageSource` and `MemoryResolver` provide in-memory packages and repository partitioning. Current `VersionSelector`/`ExactVersionSelector` operate on concrete `Version` values, including exact prerelease/build metadata equality. `PackageSource` has an associated error type; repository and resolution errors preserve causes; `LoadError` reports acquisition, mismatch, conflict and empty request. File/HTTPS acquisition and index catalog remain future work; the local store exposes snapshot and restore contracts.

Current `PackageSpec` contains coordinate, exact dependencies, relocatable, imports and exports. `Package` retains spec and source only. The current parser accepts optional metadata but discards it, rejects top-level schema_version, and permits omitted exports; the older fixture filename is `package.toml`. These are transitional gaps to the accepted manifest/artifact contract, not intended final semantics. It uses ISA instruction conversion to validate label tokens, not to parse the program body.

### 7.2 Target call path

```text
update -> SourcesList -> acquire RepositoryIndex per source
       -> validate -> retain indexes -> rebuild PackageCatalog
resolve(requests) -> catalog lookup + shared version policy + precedence
       -> dependency closure of qualified coordinates, paths, digests, sizes
get(requests) -> resolve -> PackageStore lookup
       -> acquire missing/mismatched artifacts via protocol adapter
       -> verify -> decode -> validate -> retain -> return acquired closure
```

The catalog may bypass protocol-specific coordinate discovery and proceed directly to indexed artifact acquisition. Preserve the working prototype until catalog-driven replacement is ready; do not duplicate transport mechanisms. Distinguish request, resolved metadata and acquired contents in API contracts. Local-store and catalog persistence are application-owned; package manager provides logical access and export/restore contracts. Exact DTOs, trait signatures and storage layout are implementation work, not frozen by this document.

## 8. Calculator integration

Package management ends with acquired package contents. The bridge translates these into native module contracts. A caller supplying native instructions or local source must not need a package manager. Parser is stateless, shared and numeric-aware in the target; no injection framework is needed. Direct instruction sequences bypass parsing. Do not publish the high-level parser in hp15c-isa.

### 8.1 Existing installation call path

```text
caller -> Calculator::install(PackageClosure, available_registers)
  -> bridge package::prepare(closure) [caller side]
     -> validate single root, coordinate/dependency consistency
     -> translate PackageSpec -> ModuleSpec and ModuleId
     -> PreparedModule::parse(module_spec, source)
        -> native instruction parsing, symbols, resource analysis, relocations
     -> LinkRequest { primary, modules }
  -> Calculator::request -> Command::Install [worker channel]
  -> Worker::install
     -> reject busy machine
     -> analyze resident native instructions
     -> filter explicit scratch-register grant against resident/allocated resources
     -> LinkEnvironment (occupied labels, eligible registers, native byte capacity)
     -> LinkedProgram::link(request, environment, program_bytes)
        -> allocation/symbol resolution -> relocation/emission
     -> preserve displaced resident return boundary, check capacity
     -> Machine::append_program (atomic candidate validation/commit)
     -> LinkMap (module allocations)
```

Current linker contracts are `ModuleId`, `ModuleSpec`, `PreparedModule`, `LinkRequest`, `LinkEnvironment`, `LinkedProgram`, `LinkMap`, `ModuleAllocation`; the linker no longer imports package-manager types. The bridge currently requires one installation root even though acquisition supports many. Worker performs resident analysis using default `ModuleSpec` and rejects unmodeled resident constraints. No storage resizing occurs. The explicit grant is permission to overwrite scratch registers during execution, not permanent ownership. Direct native path is `caller -> parse_program (optional) -> Calculator::load(label, Vec<Instruction>) -> Command::Load -> worker -> native append`; it bypasses linker and retains native label semantics. `Calculator::input` and keyboard execution operate on the same machine.

### 8.2 Target kernel boundary

Move native load/link coordination, resident resource analysis and atomic installation to the kernel beside Machine; bridge owns orchestration, not machine algorithms. Generalize the existing load interface to accept native modules, relocation policy, imports/exports and opaque identities; retain native convenience loading and direct instruction input. The kernel derives resources/relocations itself, links against authoritative current state and commits atomically. It returns actual assignments and symbol bindings, which the orchestrator correlates with package coordinates. No separate CPM-specific kernel API or package metadata in machine state. Multiple modules can be linked as one transaction; reuse of resident dependencies requires validated symbol bindings. Exact unload/reuse contracts remain open.

The bridge orchestrator owns installation coordination. The worker currently constructs the native linking environment, invokes the linker, preserves program boundaries and invokes the core commit. During planned kernel consolidation these native responsibilities will be encapsulated behind a cohesive kernel installation operation; the bridge retains orchestration, package associations and serialized invocation. This is intentional transitional architecture, not a defect or prerequisite for PKG03. The linker entry-point organization remains a separate future cleanup.

### 8.3 Native compatibility and linking invariants

- All programs share continuous native program memory, labels, registers, flags and stack. No private runtime namespace or added memory.
- Each managed program image defines each label at most once, private or exported, fixed or relocatable. Repeated references are legal. Native manual programs retain duplicate-label forward-search behavior. Report duplicate source lines during preparation.
- Relocatable local labels/direct registers receive fixups where safe; fixed local resources retain identity. Imported labels receive symbol fixups even for fixed modules. Unresolved references, unsafe indirect/global constraints and unavailable resources must be diagnosed, not guessed. Relocation offsets are instruction indexes, not source lines.
- Respect implicit resources (statistics, I, flags, random state, matrix operations and dynamic allocation). Native complex/matrix/storage behavior remains runtime machine policy; no invented permanent reservations. Valid ISA instructions must not be blacklisted solely because execution implementation is unfinished.
- Resident resource availability derives from actual native instructions and allocation; zero-valued registers are not automatically free. Native STO does not establish permanent ownership. No duplicate authoritative resource ledger.
- Preserve intentional fall-through within one image; dependencies do not imply adjacency. Materialize native RTN at displaced automatic return boundaries, including resident memory, unless an authored terminal RTN suffices. A preceding skip may require an extra return. Reject terminal conditional/loop skip at displaced boundaries rather than permitting cross-image fall-through. Final image retains native automatic return. Count all emitted bytes, including inserted returns, in capacity checks.
- Deterministic allocation and emission, no I/O in linker. Failed installation must leave native state unchanged. Worker serializes access to machine; no stale snapshot/revision protocol is needed for the current synchronous native transaction.

## 9. Orchestration, residency and persistence (target)

Acquisition and parsing occur on the application side of the worker boundary; network operations must not block calculator execution. The bridge orchestrator owns package-to-resident associations, including selected coordinate, provenance/digest, module boundaries, assigned labels/registers and exported symbol mappings. These cannot all be reconstructed from native instructions. Do not persist duplicate machine resource state. Manual edits/reset may invalidate associations; validate before reuse or removal and never silently overwrite manually modified instructions. Shared dependencies must not be removed while required by another resident program. Unload preserves local artifacts; deleting local artifacts preserves residency. Updating resident code is explicit and transactional.

The application owns persistence of sources, catalog/indexes and deliberately retained artifacts. CPM exposes restore/export contracts. Native continuous memory remains separate and already contains linked executable instructions; startup must not require relinking or contacting repositories. Orchestrator restores its configuration and CPM context before native restore, then validates residency associations before readiness. On shutdown, the native prepare/commit lifecycle is coordinated with orchestrator persistence; intercept the completion/exit notification, persist auxiliary context, then forward exit. Existing source has `Calculator::open`, `shutdown`, `Command::PowerOff`, `Event::ShutdownComplete`; multi-participant persistence is target work, not implemented by those names alone. Cross-file atomicity, generation IDs or a common transaction container remain open. No network access is required for normal power-on/off.

## 10. Authoring, discovery and verification ecosystem

README documentation should cover purpose, mathematical method, inputs/outputs, units, modes, entry points, register/stack/flag side effects, memory, dependencies, worked examples, limitations and historical references. Distinguish AI-assisted reconstruction from original documentation. Public availability is not redistribution permission; where rights are unclear, catalog bibliographic references rather than distributing restricted content. Preserve authorship and distinguish maintainers/contributors; do not infer identities or unnecessarily republish contact information.

Community publishing should support standard version-control review, automated manifest/archive/index validation and independent program tests. Test definitions should cover entry point, initial stack/registers/flags/modes, expected values/errors, comparison tolerance, provenance and execution limits. Tests run in isolated calculator state, never the user's continuous memory. Expected results should come from published examples, analytic calculations, independent implementations or hardware, not merely the program under test. Verification classifications: cataloged, transcribed, tested, independently verified, hardware verified. Associate verification with version **and content digest** because independent repositories may differ. Richer metadata (categories, keywords, original sources, compatibility, contributors, publication history, verification status) is valuable; exact schema and test layout remain deferred. Generate human-readable listings from authoritative metadata where practical.

## 11. Tools and development sequence

CLI should reuse library APIs, not duplicate logic. Intended operations include build, inspect, verify, index, update, search, resolve, get, list and remove, plus explicitly separate `pkg-add-repository` and `pkg-remove-repository`. Exact executable naming/argument syntax is open. Static publishing and CLI are useful independently of the calculator frontend.

| Work package | Scope/status |
|---|---|
| PKG01 | Acquisition separated from preparation — user reports tests passed |
| PKG02 | Multiple-root resolution — user reports tests passed |
| PKG02A | Consolidated crate and strict modules — user reports tests passed |
| PKG02B | Linker independence and bridge translation — user reports tests passed |
| PKG03 | TAR.GZ, manifest, artifact reader/writer, integrity and safety |
| PKG04 | Local store and offline retention |
| PKG05 | Repository configuration, file/HTTPS acquisition |
| PKG06 | Index acquisition, validation, generation and refresh |
| PKG07 | Unified catalog and version selection |
| PKG08 | Cohesive public manager API |
| PKG09 | Persistence contracts |
| PKG10 | CLI/publishing tools |
| PKG11 | Conformance and documentation |

Work outside-in from operational contracts, retain proven algorithms, and change prototype interfaces where needed. No unrelated refactoring. Consolidated Git patches against exact committed baseline; verify forward/reverse application, clean restoration, whitespace, compilation/tests when available, and disclose unperformed checks. Flag architectural violations in all-bold warnings. Avoid implementation dumping grounds in module entry points.

### 11.1 Acceptance criteria

Build/read/inspect/verify artifacts; reject unsafe archives and malformed manifests; publish and index; configure ordered repositories; update metadata without any package download or store mutation; search offline; resolve multiple roots, shared dependencies, cycles and conflicts deterministically; detect coordinate/digest mismatch; acquire and reuse offline; reject same-repository publication conflicts and exercise local override/removal; restore persistent state; enumerate/remove local artifacts independently of residency; preserve native behavior and atomic failure; ensure package manager and linker have no mutual dependency. Test transport absence versus failure, corrupt index/artifact, refresh failure retention, precedence and no fallback on integrity failure. Test architecture independently of calculator instantiation. Run integration tests separately for bridge translation and native installation.

## 12. Open decisions and superseded historical proposals

Open: cross-repository latest precedence policy, import syntax for named exports including `this`, package name grammar, schema compatibility, optional metadata and test/provenance layout, archive limits and deterministic writer details, local retention and offline selection policy, persistence serialization and atomicity, CLI naming, qualified dependency pinning, signing, advanced versions, additional protocols, residency reconciliation/unload and kernel load API. These are not authorization to invent new requirements.

Superseded: mutable published versions; single mandatory authoritative repository for dependencies; package.toml as final distribution filename; package manager owning parsing/linking/installation; update meaning package upgrade; single-root acquisition; separate loader/package crates; catalog index as reserved package coordinate. Earlier broad program-management documentation remains valuable for preservation, testing and documentation but must not override these newer boundaries and semantics.

## 13. Basis and status

Consolidated from the CPM/solver design, repository and APT-style operations discussions (December 3–10, 2026), current PKG03 decisions, and `docs/PROGRAM-MANAGEMENT.md` in engine archive `c6b84165` with `hp15c-engine-pkg02b-c6b84165.patch` applied. Current call paths inspected in `crates/hpc15c-pkg/src/{package,resolver,repository}/`, `crates/hp15c-bridge/src/{lib,package,worker,persistence}.rs` and linker source. The exact post-formatting committed HEAD after PKG02B was not supplied; implementation descriptions refer to the reconstructed source, not a fresh checkout. User reported workspace tests passed; no new compilation/test run is claimed. No source changes are made by this document.

## PKG04 — Local package store

Repository layout is identical for file and HTTPS. Each selected distribution has an independent index under `dists/`; artifact paths are relative to the repository base. Ordered repositories and ordered distributions define effective sources. The flat append-only pool supports zero-copy promotion and withdrawal without deleting publication history. Publisher enforcement and catalog conflict detection are later work.

Client storage is separate: application-owned `sources.toml`, flattened `lists/` indexes keyed by source identity, and flattened `archives/` containing `inventory.toml` and `<name>_<version>_<sha256>.tar.gz`. The store receives the archive directory and logical inventory, not a platform-specific root. The application serializes snapshots; no TOML codec or automatic persistence is introduced here. Inventory contains only qualified coordinates and existing `ArtifactIntegrity` (size and digest); metadata is read from verified archives. Source identity is URI plus distribution, publication immutability is URI plus package coordinate. URI aliases are not inferred.

`PackageStore` supports open/snapshot, list/find/get/contains, verified read/verify, insert/associate and remove/abort_removal/finalize_removal. Temporary sibling files are synced before rename; verified files are reused. Missing/corrupt files are reported on access, never silently removed from inventory. Orphans are neither adopted nor deleted at startup. A single application owner must serialize access to the archive directory. Known publication conflicts are rejected across distributions; removed history is not retained by the client.

Removal is dependency-protected by the future orchestration layer, with explicit override, no cascade or autoremove. A pending removal blocks other mutations until aborted or finalized. Persist the new snapshot before finalization; abort on persistence failure. Finalization deletes only an unreferenced artifact. A deletion failure leaves an orphan, not a broken persisted reference.

Catalog and local resolution use the same resolver over different candidate populations. `get` acquires the complete closure, retaining verified partial acquisitions on failure; `load` is strictly local and native installation remains atomic. Removed sources are excluded from automatic selection but retained publications can be explicitly selected. Forced removal creates no exclusion: a later get reacquires missing dependencies. These orchestration behaviors are deferred. No lockfiles, eviction, separate storage backend or automatic network access.

Shared types belong in domain `types.rs`, errors in `error.rs`, implementation-private types stay local. Module roots contain only documentation, declarations and deliberate reexports. Store depends only on the package domain and existing artifact codec.

### PKG05 repository acquisition

`SourcesList` owns ordered validated `RepositorySpec` values; `SourcesSnapshot`
serializes the schema version and repositories for application-owned persistence.
Add appends, replace preserves position, move changes precedence, and removal
changes configuration only. Effective sources are derived from distribution order.
Latest selects the highest eligible version across configured sources; source
precedence breaks ties. The legacy resolver still resolves exact coordinates by
repository, not distribution, until index-driven resolution is available.

Repository locations use canonical directory URIs. Indexes are located at
`dists/<distribution>/Packages.toml`; artifacts at `pool/<name>_<version>.tar.gz`.
Relative paths cannot escape the base URI. Coordinate-specific filename checking
belongs to index validation. The acquisition dispatcher retrieves bounded bytes
using registered file, HTTPS or memory adapters. Filesystem acquisition is read-only;
repository-aware dispatch checks canonical path containment, not a race-proof sandbox.
HTTPS uses a reusable blocking reqwest client with Rustls, 10-second connection and
60-second request defaults, bounded HTTPS redirects, identity encoding and no
application-level retries. Public repositories only; credentials are deferred.
Acquisition must run off the UI and calculator worker threads. Validation and
retention remain separate. No index parsing, catalog refresh or publishing is
introduced here. Existing parsed-package memory resolution remains transitional.

### PKG06 — Repository indexes

Each configured source has one authoritative full `dists/<distribution>/Packages.toml` snapshot. Schema `1.0.0` requires `packages` (an explicit empty array withdraws all membership). Each publication declares name, exact SemVer version, nonblank description and license, canonical `pool/<name>_<version>.tar.gz` filename, positive bounded size, SHA-256 and optional exact dependencies. Unknown fields, duplicate coordinates, malformed documents and invalid paths are rejected atomically. Limits are 16 MiB and 50,000 publications. Dependency satisfiability is not an index validation concern.

`repository::index::RepositoryIndex` owns original bytes and validated records. `IndexSet` reconciles configured sources and refreshes via the existing repository-aware acquisition dispatcher. Publication identity is repository URI plus coordinate, independent of distribution. Established retained indexes and supplied artifact evidence constrain candidates; mutually conflicting new candidates are rejected without source-order preference. No permanent historical ledger is maintained. Independent repositories may publish different contents under the same coordinate. Artifact-to-publication metadata verification remains necessary when artifact acquisition is integrated.

Refresh reports are ordered by configuration and distinguish updated, unchanged, stale and unavailable sources. Failed refreshes retain last-known-valid documents; successful empty indexes replace membership. Stale records remain available to the future catalog. There is no expiration, automatic fallback, artifact acquisition or calculator mutation. Explicit discard and configuration removal remove active index state only.

The application owns persistence. `IndexSnapshot` contains an `IndexInventory` and original documents. The proposed filesystem layout uses `lists/inventory.toml` and `lists/<source-fingerprint>.toml`, with source fingerprint SHA-256 of normalized URI UTF-8, a null separator and distribution UTF-8. Inventory metadata includes state, optional UTC attempt/success timestamps and document SHA-256. Restore verifies inventory, fingerprints, structural validity and cross-source consistency without network access; unrelated valid documents survive individual failures. Unreferenced documents are not adopted. Durable multi-file transactions are deferred to PKG09. Refresh timestamps use the existing TOML datetime type and the caller supplies UTC values. The index module has no store, catalog, resolver or calculator dependency; the caller supplies minimal artifact evidence. Catalog construction, version selection, public update orchestration and publisher tooling remain deferred.

### Derived package catalog (PKG07)

`PackageCatalog::build(&sources, &indexes)` constructs an owned, read-only
snapshot of configured current and stale publications. Missing, unavailable and
unconfigured indexes contribute nothing. The catalog does not persist separately
or acquire resources. Rebuild it after configuration or index changes.

`packages`, `search`, `versions`, `candidates` and `publications` enumerate
borrowed results. `search` matches case-insensitive literal substrings of names
and descriptions, returning distinct package identities. `publication` looks up
an exact qualified coordinate; qualification identifies the source and version,
not a new logical package identity. Entries preserve freshness and precedence.

`resolve_catalog(&catalog, &requests)` resolves exact, latest stable or qualified
root requests into an owned `ResolvedClosure`. Selection compares SemVer
precedence before source precedence; equal-precedence distinct build variants
within the preferred source are ambiguous. Staleness does not affect selection.
Dependencies remain exact and repository-independent. The existing loader and
metadata resolver share the same dependency traversal implementation.

`resolve_local(&store, &sources, &requests)` uses verified retained archives to
obtain publication metadata without repository acquisition. The current adapter
reads eligible retained archives before traversal, so an unreadable eligible
archive can prevent resolution even if it is not ultimately selected. Removed
sources are excluded from ordinary selection but may be explicitly qualified.

The resolved closure preserves selected metadata independently of catalog
replacement. It is not an acquired `PackageClosure`. Acquisition and manifest
consistency verification against the resolved publication, coordinated state
adoption and the operational `PackageManager` façade remain subsequent work.
Neither catalog construction nor catalog resolution requires the calculator.
