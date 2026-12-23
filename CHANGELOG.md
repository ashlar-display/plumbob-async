# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.6.0] - 2026-12-23

### Breaking changes

- **Requires plumbob 0.7**, whose waits are timed rather than counted: see plumbob's
  changelog for `TrainingConfig`, the events and the outcomes.
- **`FrlTrainer::new` takes a clock and an async delay** (hdmi-hal-async's `Clock` and
  `Delay`), the type is `FrlTrainer<C, P, K, D, X>`, and `into_parts` returns five parts.
- **`ScdcClient`'s and `SendScdcClient`'s methods no longer have to wait** the poll
  interval, and their `Error` must implement `DdcError`.
- **`Trained` and `TrainingOutcome` take the SCDC and PHY error types.**

### Added

- `FrlTrainer::with_cancel`, `clock` and `exit_to_tmds_with_events`.
- Re-exports of plumbob's new types and constants, and of `Cancel`, `NoCancel`, `Clock`,
  `Delay`, `SendDelay`, `Timestamp`, `DdcError` and `DdcErrorKind`.

### Internal

- Mutation testing (cargo-mutants) runs the shared workflow in `ashlar-display/.github`: on
  pull requests for the changed lines, weekly in full.

## [0.5.0] - 2026-12-21

### Breaking changes

- **Requires plumbob 0.6 and hdmi-hal-async 0.5** (the requirements were `0.5` and `0.4`):
  plumbob-async drives plumbob's training core over hdmi-hal-async's traits.
- **Requires display-types 0.8.1** (the requirement was `>=0.4.3, <0.7`), so plumbob-async
  builds alongside piaf 0.11 and concordance 0.5. The `HdmiForumFrl` in plumbob-async's API
  is now display-types 0.8's, the type concordance 0.5 chooses a rate in.

### Internal

- Coverage runs the shared steps in `ashlar-display/.github`, and the ratchet commit is signed.
- Coverage runs in its own `coverage.yml`.
- Release Tag and Publish use the shared workflows from `ashlar-display/.github`. Release
  Tag waits for CI and coverage; publish runs `ci.yml` itself on the release tag and refuses
  a git dependency. Releases verify with `gh attestation verify` as before.
- **Release Prep calls the shared workflow in `ashlar-display/.github`** (pinned to v1.0.0),
  which the crates keep in one place. Besides `cargo semver-checks`, it finds breaking changes
  that the check cannot see: a public dependency whose requirement no longer accepts a release
  the last one accepted, and a `### Breaking changes` heading under `[Unreleased]`; either one
  makes the release at least minor. A requested minor bump is no longer refused for a breaking
  change, and the checkout keeps no git credentials while the crate builds.

## [0.4.1] - 2026-11-30

### Changed

- **Accepts display-types 0.6** (the requirement is `>=0.4.3, <0.7`), so plumbob-async
  builds alongside piaf 0.8 and concordance 0.4 (with plumbob 0.5.1 and hdmi-hal-async
  0.4.1). It uses none of the display-types types that changed in 0.6.

### Internal

- **The tests' `pollster` dev-dependency moved from 0.3 to 1.0**; `#[pollster::test]`
  is unchanged, and 1.0 needs Rust 1.69, within this crate's MSRV.

## [0.4.0] - 2026-11-22

### Breaking changes

- **Requires hdmi-hal-async 0.4 and plumbob 0.5**, both on hdmi-hal 0.7:
  the PHY trait and the types this crate re-exports and drives are theirs.
- **Requires hdmi-hal-async's PHY traits by link mode.** The PHY trait plumbob-async drives
  is `FrlPhy`, hdmi-hal-async's new name for `HdmiPhy`, and its `Send` twin `SendFrlPhy`
  (was `SendHdmiPhy`), both re-exported under those names; there is no alias.
  Implementations rename the traits; `set_scrambling` is no longer part of them (it is
  `TmdsPhy`'s, which plumbob-async does not use), and `FrlPhy::Error` is bounded by
  `core::fmt::Debug`.
- **LTS:L turns the PHY's FRL off instead of returning it to TMDS.** It still calls
  `set_frl_rate(HdmiForumFrl::NotSupported)`, which now means "FRL off" and enters no other
  mode; the sink is back in TMDS as before. A caller that continues in TMDS enters it at the
  source through hdmi-hal-async's `TmdsPhy`.

### Added

- **docs.rs marks the items that need a feature** (`alloc`) with the `doc_cfg` badge,
  enabled only in docs.rs builds; docs.rs builds with every feature.

### Changed

- **The README's Ashlar block links the stack's crate list** instead of naming every crate,
  so it no longer goes stale on crates.io when a crate is added.

### Internal

- **The README's Rust examples run as doctests** (`ReadmeDoctests` in `lib.rs`, compiled
  only for `cargo test`): the training examples against a hidden mock sink and PHY under
  `pollster`, once with a sink that trains and once with one that never reports
  `FLT_ready`, with hidden asserts on the outcome and the trace; the client sketches with
  hidden types; the multi-threaded example through a hidden stand-in with
  `tokio::spawn`'s `Send + 'static` bound, so the doctest checks that `train`'s future can
  be spawned. The `select!` sketch is marked `ignore`: it depends on the executor.
- **The published `.crate` holds only what the crate needs**: `include` in `Cargo.toml`
  limits it to the sources, `doc/`, the README, changelog and license; it also shipped the
  CI workflows, Dependabot configuration, coverage baseline, `.gitignore` and
  `CONTRIBUTING.md`.
- **The documentation is built as docs.rs builds it, weekly**: `docs.yml` runs
  `cargo doc --all-features` with nightly and `--cfg docsrs` (and `-D warnings`), so a
  nightly change to the `doc_cfg` feature badges shows up before it breaks a docs.rs build.
- **CI runs with a read-only token by default**: `ci.yml` sets `permissions: contents: read`;
  the coverage job keeps the write permissions it needs to open its ratchet PR. The test job
  ran with the repository's default token permissions.
- **CI's test job does not keep the checkout's git credentials** (`persist-credentials:
  false`); it never pushes. The coverage job keeps them to push its ratchet branch.
- **CI fails on a `[patch]` section in `Cargo.toml`**, on `main` and in the publish
  workflow's `verify` job: `cargo package` drops it, so a release built with one would not
  build from crates.io.
- **Clippy lints the tests too, in every feature set** (`--all-targets`, with `std`, with
  `alloc` only and with no features), in CI and in the publish workflow's `verify` job; it
  linted only the library, with `std`.
- **rustdoc runs with every feature and `-D warnings`**, as docs.rs builds, in CI and in
  the publish workflow's `verify` job: `-D missing_docs` alone let broken intra-doc links
  through.
- **The tests run with `alloc` only too**, in CI and in the publish workflow's `verify`
  job; that build was only compiled.
- **The MSRV is checked**: an `MSRV` job in CI and in the publish workflow (which waits for
  it) runs the tests in every feature set and the bare-metal builds on the `rust-version`
  from `Cargo.toml` (1.85) with `cargo msrv verify`; the crate declared it, and nothing
  checked it.
- **The coverage job's cache is keyed on the Rust version** as well as `Cargo.lock`, so a
  `target/` built by an older Rust is not restored: `cargo llvm-cov clean --workspace`
  leaves its instrumented binaries behind, and the report would count their lines as
  uncovered (it did so in other Ashlar crates after the update to Rust 1.100). The
  coverage run is `--locked`, as the other jobs are.
- **`doc/setup.md` lists the checks CI runs**: clippy and the tests in every feature set,
  rustdoc with every feature and the MSRV check; the coverage tolerance is 0.1 percentage
  points, not 0.1%.
- **`doc/testing.md` describes the builds** CI runs the tests in, and the README doctests.
- **`CONTRIBUTING.md` matches the CI checks** (clippy over all targets in every feature set,
  rustdoc with `-D warnings`, the bare-metal builds, the MSRV, a tolerance of 0.1
  percentage points), states the provenance rule for claims about HDMI behaviour, and has a
  publishing section on the crates plumbob-async builds on and re-exports.
- **The README's documentation list links `doc/setup.md`, `doc/roadmap.md` and
  `CONTRIBUTING.md`.**
- **The docs give the coverage tolerance as 0.1 percentage points everywhere** (as CI
  checks it, not 0.1%), and `doc/setup.md` installs the cargo-msrv version CI pins
  (0.19.6).
- **The MSRV job shows why it failed**: `cargo msrv verify` runs without
  `--output-format minimal`, which printed only `true` or `false` and dropped the compiler
  error.
- **`doc/setup.md` says to measure the coverage baseline with the Rust version CI uses**:
  Rust versions count lines differently, so a baseline measured with another version can
  fail CI without a change in coverage.

## [0.3.1] - 2026-11-03

### Changed

- **`display-types` requirement widened to `>=0.4.3, <0.6`**, so both 0.4.3 and 0.5 are
  accepted, as in hdmi-hal. The display-types items plumbob-async uses are the same in both, so this
  is not a breaking change: an existing dependency on display-types 0.4 keeps resolving, and
  one on 0.5 now lines up with plumbob-async's.

### Internal

- **Release prep checks semver against the release as built** when the published baseline
  no longer builds from crates.io (its dependency ranges now resolve to versions it does
  not compile against): it compares with the release tag built from its own `Cargo.lock`.
  A semver check that reaches no verdict now stops the job instead of counting as a
  breaking change, which had turned the display-types widening into a minor bump.

## [0.3.0] - 2026-10-25

### Breaking changes

- **`read_ced` is removed from `ScdcClient` and `SendScdcClient`, and the `CedCount` and
  `CedCounters` re-exports with it**, as in plumbob. Training never read the CED counters;
  a diagnostics method on the link training trait only made every implementation carry
  one. Implementations delete their `read_ced`. To read the counters, use the SCDC
  implementation directly (culvert-async's `read_ced`), or a trait of your own in the
  integration layer.
- **Requires plumbob 0.4 and hdmi-hal-async 0.3, on hdmi-hal 0.6.** The PHY interface
  re-exported from hdmi-hal-async (`HdmiPhy`, `SendHdmiPhy`, `EqParams`, `FrlOutput`,
  `LaneEqParams`, `LanePatterns`, `LtpPattern`, `TxFfeLevel`, `TxFfeRestrictions`) is now
  built on hdmi-hal 0.6's types: a PHY implementing the previous hdmi-hal-async's
  `HdmiPhy` no longer fits `FrlTrainer`. Move plumbob (0.4), hdmi-hal-async (0.3) and
  hdmi-hal (0.6) alongside this crate; the traits themselves are unchanged. `HdmiForumFrl` is
  display-types' and is unaffected.

### Changed

- **`UpdateFlags::ced_update` and `rsed_update` (re-exported from plumbob) are documented
  as what they are seen to be:** set by the sink and kept until the source clears them, a
  hint at most. They no longer say the counters "have been updated".
- **The docs count seven `ScdcClient` operations**, not eight, now that `read_ced` is gone,
  and the test sink no longer claims to return CED counts.

- **Part of Ashlar** — the README now opens with a block naming the
  [Ashlar](https://ashlar-display.org) stack and linking the other crates in it. Keywords
  are aligned across the stack, with `ashlar` and `hdmi` on every crate; `ashlar` and
  `async` are added, `frl` and `embedded` are dropped. Categories gain `no-std::no-alloc`.
  The crate's `homepage` is now the Ashlar website.
- **Moved to the `ashlar-display` organization** — the repository is now
  `ashlar-display/plumbob-async` (the old URLs redirect), and `repository` points there.
  Releases are attested and published from the new repository; 0.2.0, attested before the
  move, verifies with `--owner DracoWhitefire --signer-repo DracoWhitefire/plumbob-async`
  (see "Verifying releases" in the README). The code of conduct is now the organization's,
  shared by every Ashlar repository; the repository's own copy is removed.

## [0.2.0] - 2026-10-17

### Breaking changes

- **`FrlTrainer` runs plumbob's link training state machine.** Training now follows the
  HDMI 2.1 link training states (LTS:2 → LTS:3 → LTS:P, with LTS:4 and LTS:L) by running
  `plumbob::lts::run` over the async SCDC client and PHY, instead of a copy of plumbob's
  previous four-phase loop. Sync and async training are the same procedure, with the same
  outcomes, errors and traces; see plumbob's changelog for the procedure's changes.
- **`ScdcClient` has one method per register operation**, the async counterparts of
  plumbob's: `read_flt_ready`, `read_update_flags`, `clear_update_flags`,
  `read_ltp_requests`, `read_source_test_config`, `write_config_0_defaults`,
  `write_frl_config` and `read_ced`. `read_training_status` and the `TrainingStatus`
  re-export are removed.
- **`TrainingOutcome::FallbackRequired` carries a `reason`** (a `FallbackReason`), and
  `TrainingConfig`, `LtpReq`, `FfeLevels`, `FrlConfig` and `TrainingEvent` follow
  plumbob's new definitions.
- **`TrainingError` reports what happened to the link**, as in plumbob: an SCDC or PHY
  error is followed by LTS:L, the variants are `Scdc { error, exit }` and
  `Phy { error, exit }` with `exit` a `TmdsExit`, and a fallback whose LTS:L fails is
  `ExitFailed { reason, error }`. Turn the exit after an error off with
  `TrainingConfig::exit_to_tmds_on_error`; while the sink sets `FLT_no_timeout` an error
  holds the link instead (`TmdsExit::HeldUnderTest`). A rate list the procedure cannot run
  is rejected before any I/O with `InvalidRates { index, rate }` or `NoRates`, and
  `TrainingError` is now `#[non_exhaustive]`.
- **`TrainingOutcome::NoTimeoutHold { rate }`**, as in plumbob: while the sink sets
  `FLT_no_timeout`, a poll cap that runs out leaves the link as it is for the test
  equipment instead of falling back. The enum was already `#[non_exhaustive]`, so a match
  compiles unchanged and reaches its wildcard arm; handle the variant explicitly, since
  the link is left in FRL.
- **`train` and `train_at_rate` return `Trained`**, as in plumbob: the outcome with the
  attempt's `TrainingWarning`s, read with `warnings()` (a slice) or `iter_warnings()`, the
  same API with and without `alloc` (`Trained`, `TrainingWarning` and `MAX_WARNINGS` are
  re-exported).
- **The traced methods return the trace whatever the result**, as in plumbob:
  `(Result<Trained, TrainingError>, TrainingTrace)` instead of
  `Result<(TrainingOutcome, TrainingTrace), TrainingError>`.
- **`TrainingTrace` records the list of rates**, as in plumbob: its `rate` field is
  replaced by `rates`, and `TrainingTrace::new` takes the rates.
- **Every struct variant of `TrainingOutcome`, `TrainingError`, `TrainingWarning` and
  `TrainingEvent` is `#[non_exhaustive]`**, as in plumbob, so a later release can add a
  field to one without breaking callers. Patterns need `..` (`TrainingOutcome::Success {
  achieved_rate, .. }`), and code outside plumbob cannot build these variants: tests that
  compare an outcome, error or trace with `assert_eq!` against a constructed value match
  on it instead (`matches!`, or a pattern with `..`).
- **The SCDC types mirror culvert's**, as in plumbob. `FrlConfig::rate` is renamed
  `frl_rate`. `FrlConfig`, `LtpRequests`, `CedCounters`, `UpdateFlags` and
  `SourceTestConfig` are `#[non_exhaustive]`: build `FrlConfig`, `LtpRequests` and
  `CedCounters` with `new(…)`, and `UpdateFlags` and `SourceTestConfig` with `new(…)` or
  by setting fields on the default. `UpdateFlags` has all seven `Update_0` flags and
  `SourceTestConfig` all six `Source_Test_Configuration` bits, and
  `TrainingEvent::SourceTestConfigRead` carries the register as read (`config`). An
  `ScdcClient` fills every field in `read_update_flags` and `read_source_test_config`, and
  its `clear_update_flags` takes a `ClearableUpdateFlags`: every flag but `RR_Test`, which
  the source never clears.
- **`plumbob` updated to 0.3.1**: `FrlTrainer` runs plumbob 0.3's state machine and
  re-exports its types; the entries marked "as in plumbob" come from it. See plumbob's
  changelog. 0.3.1 is needed for `Send` futures: plumbob 0.2.0 and 0.3.0 kept state in the
  training future that is not `Send`.
- **`hdmi-hal-async` updated to 0.2.1**: `FrlTrainer`'s PHY implements hdmi-hal-async
  0.2's `HdmiPhy`. Implementations must take the per-lane `send_ltp(LanePatterns)`, add
  `set_frl_output(FrlOutput)`, use `LtpPattern`'s variants (HDMI 2.1 values; `new` is
  removed) and apply the TxFFE level now carried in `LaneEqParams`. See hdmi-hal-async's
  changelog.
- **`display-types` updated to 0.4**, as across the stack.

### Added

- **`SendScdcClient`, the `Send` twin of `ScdcClient`**, for spawning training on a
  multi-threaded executor from code generic over the client and PHY: the same methods,
  each returning a future that is `Send`, with a `Send` error. Every `SendScdcClient` is
  an `ScdcClient` through a blanket implementation; implement one of the two. With it
  and hdmi-hal-async's `SendHdmiPhy` (now re-exported), the futures of every training
  method and of `exit_to_tmds` are `Send` in generic code (`train_with_events` given a
  `Send` callback). Bound the code by the twins alone: an added `+ ScdcClient` or
  `+ HdmiPhy` bound makes the futures opaque again. Import only the trait the code is
  bounded by: with both in scope, method calls on a twin implementation are ambiguous.
- **The tester's TxFFE restrictions reach the PHY**, as in plumbob. The three TxFFE bits
  of `Source_Test_Configuration` (pre-shoot only, de-emphasis only, no FFE) go to
  `HdmiPhy::adjust_equalization` as `TxFfeRestrictions` (re-exported), with every
  equalization of the attempt; when a `Source_Test_Update` seen on any LTS:3 or LTS:P poll
  changes them, the lanes' levels are sent again with the new restrictions at once. A
  `Source_Test_Update` is handled on every such poll, also without `FLT_update`. How to
  combine the bits is the PHY's (see hdmi-hal-async 0.2.1 and hdmi-hal 0.5.1).
- **`FrlTrainer::train(rates, config)`** trains over a list of rates, stepping down when
  the sink requests it; `train_at_rate` is `train` with one rate. `train_traced` joins
  `train_at_rate_traced`.
- **`FrlTrainer::phy`, `phy_mut`, `scdc` and `scdc_mut`**, as in plumbob.
- Re-exports of `HdmiForumFrl`, the async `HdmiPhy` and the PHY types, from
  `hdmi-hal-async`, so callers and PHY implementations need no direct dependency on it.
- **`FrlTrainer::exit_to_tmds`** — LTS:L on demand, as in plumbob: to take an FRL link
  down when the display is disabled or unplugged, before a mode change, or after a dropped
  `train` future.
- **Cancellation is documented**: `train` is not cancel-safe, since a dropped future
  cannot run LTS:L; the README and architecture document say to call `exit_to_tmds`
  afterwards and to prefer the poll limits over external timeouts. For a wall-clock
  deadline or a cancel signal, the documented way is plumbob's: the `ScdcClient` fails one
  polled read with its own error, so training stops through LTS:L and `train` returns
  `TrainingError::Scdc`, with both ends in TMDS (unless `exit_to_tmds_on_error` is off or
  the sink sets `FLT_no_timeout`).
- Re-exports of `FallbackReason`, `LtpRequests`, `UpdateFlags`, `ClearableUpdateFlags`,
  `SourceTestConfig`, `TmdsExit` and `ExitError`, so an `ScdcClient` implementation needs
  no direct dependency on plumbob.
- **`FrlTrainer::train_with_events`** delivers each `TrainingEvent` to a callback as it
  occurs, and `TrainingEvent` is re-exported without the `alloc` feature, so targets
  without an allocator get the full reasoning too.
- **SLSA Build Level 2 provenance** — release artifacts are attested via
  `actions/attest-build-provenance` and verified with
  `gh attestation verify <file> --repo DracoWhitefire/plumbob-async`.

### Internal

- **CI builds for a `no_std` target** — the `Build (no_std)` and `Build (alloc only)`
  steps now build for `thumbv7em-none-eabi`. They previously built for the host, where
  `std` is always available, so they could not catch a dependency that enables `std` (as
  hdmi-hal did through `display-types`).
  The publish workflow runs the same build steps.
- **Tests compile without the `alloc` feature** — the tests that use the traced methods
  are gated on `alloc`, and CI and the publish workflow also run the tests with no
  features, so plain `cargo test` builds again.
- **A test covers a `Source_Test_Update` during training** — the test sink can change
  `Source_Test_Configuration` in LTS:3, and the test checks that the new register is read,
  the flag cleared and the new TxFFE restrictions sent to the PHY. The test it replaces
  passed whether or not the flag was raised.
- **Publishing uses crates.io trusted publishing** — `publish.yml` obtains a short-lived
  token through OIDC (`rust-lang/crates-io-auth-action`, revoked at the end of the job, and
  short-lived regardless) instead of the long-lived `CARGO_REGISTRY_TOKEN` secret. The
  upload job runs in the `release` environment, which only `v*` tags can deploy to and
  which requires a maintainer's approval. Quality gates moved to a separate `verify` job,
  so no dependency build scripts run and no cache is restored where publishing credentials
  exist. The attested `.crate` is kept as a separate copy; after upload the job fails if
  crates.io's checksum differs from it, and that same copy is attached to the GitHub
  release. Re-running a partially failed publish reuses an existing GitHub release.
  `publish.yml` refuses tags that do not match the `Cargo.toml` version, and gains a
  `workflow_dispatch` trigger for `release-tag` (tags pushed with `GITHUB_TOKEN` start no
  push-triggered workflows); dispatches against a non-tag ref are skipped.
- **Release summary before approval** — `publish.yml` gains a `summary` job that shows the
  crate, version and commit, changes since the previous published release (ignoring
  pre-release or malformed tags, and flagging a baseline that is not on crates.io), changes
  to workflow, toolchain and build configuration, manifest changes, the changelog section,
  and the `.crate` sha256 with a command to reproduce it, on the run page while the publish
  job waits for approval. The publish job refuses to attest a package whose sha256 differs
  from the reviewed one.
- **Release workflows** — `release-prep` picks the version bump with `cargo-semver-checks`
  (`auto`, or checks an explicit bump), stamps the changelog, refreshes `Cargo.lock` and
  opens a `Release vX.Y.Z` PR. `release-tag` checks that CI passed on `develop` (and says so
  when the run has not finished yet), promotes `develop` to `main` through a
  `release-promote/v*` branch and PR, fails if that merge fails, tags only when `main` holds
  exactly the promoted tree, and dispatches `publish.yml` for the tag; it also accepts a
  squash-merged release commit (`Release vX.Y.Z (#N)`). Both fail when started from a branch
  other than `develop`. Releases were previously tagged by hand.
- **No CI run on promotion PRs** — CI no longer runs on pull requests into `main`. The only
  ones are `release-tag`'s `release-promote/*` PRs, whose content already passed CI on
  `develop`; opened by `github-actions[bot]`, their runs would be held for approval and
  listed as `action_required` or failed.
- **Supply-chain hardening for CI** — every third-party action is pinned to a commit SHA
  of a release tag, with `dependabot.yml` keeping the pins and `Cargo.lock` current
  (lockfile-only: version requirements stay a deliberate choice). The Rust toolchain itself
  still follows `stable`. `cargo-semver-checks` and `cargo-llvm-cov` are installed as
  checksum-verified prebuilt binaries by the pinned `install-action`. The security audit
  also runs weekly, with read-only repository permissions.
- **README documents release provenance** — a badge shows whether crates.io requires trusted
  publishing for this crate, and "Verifying releases" now states which versions carry SLSA
  provenance and are uploaded through trusted publishing (from 0.2.0; it previously claimed
  every release was attested), that 0.1.0 was uploaded by hand with an API token, and how
  to look up a version's publishing details on crates.io.

## [0.1.0] - 2026-04-04

### Added

**Async FRL training state machine**

- `FrlTrainer<C, P>` — central type owning an async `ScdcClient` and async `HdmiPhy`;
  reusable across rate-fallback attempts without reconstruction between calls
- `async fn train_at_rate` — runs the full four-phase FRL training sequence, yielding to
  the executor between poll iterations rather than spinning
- `async fn train_at_rate_traced` — traced variant returning `(TrainingOutcome, TrainingTrace)`;
  requires the `alloc` feature

**`ScdcClient` trait**

- `ScdcClient` — async mirror of `plumbob::ScdcClient`. Methods:
  `async fn write_frl_config`, `async fn read_training_status`, `async fn read_ced`.
- Uses stable `async fn` in traits (AFIT, stabilised in Rust 1.75); no `async-trait`
  proc-macro dependency.

**Re-exports from `plumbob`**

All protocol and training types are re-exported at the crate root rather than duplicated:
`LtpReq`, `FfeLevels`, `FrlConfig`, `TrainingStatus`, `CedCount`, `CedCounters`,
`TrainingConfig`, `TrainingOutcome`, `TrainingError`. `TrainingEvent` and `TrainingTrace`
are re-exported under the `alloc` feature.

**Project infrastructure**

- `#![no_std]`, `#![forbid(unsafe_code)]`
- `#![allow(async_fn_in_trait)]` — targets single-threaded embedded executors (e.g.
  Embassy) where `Send` bounds on futures are not required, following the same
  decision made by `embedded-hal-async`.
- `alloc` feature enables `TrainingTrace` and `train_at_rate_traced`; `std` implies `alloc`.
- Full rustdoc coverage enforced via `cargo rustdoc --features std -- -D missing_docs`.
- 100% line coverage measured with `cargo-llvm-cov`; baseline stored in
  `.coverage-baseline`.
- Unit tests using `pollster` as the test executor; 49 tests covering all state machine
  branches, all error propagation paths, and all trace event sequences across both feature
  tiers.
