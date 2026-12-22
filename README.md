# plumbob-async

[![CI](https://github.com/ashlar-display/plumbob-async/actions/workflows/ci.yml/badge.svg)](https://github.com/ashlar-display/plumbob-async/actions/workflows/ci.yml)
[![crates.io](https://img.shields.io/crates/v/plumbob-async.svg)](https://crates.io/crates/plumbob-async)
[![docs.rs](https://docs.rs/plumbob-async/badge.svg)](https://docs.rs/plumbob-async)
[![License: MPL-2.0](https://img.shields.io/badge/license-MPL--2.0-blue.svg)](LICENSE)
[![Rust 1.85+](https://img.shields.io/badge/rustc-1.85+-orange.svg)](https://blog.rust-lang.org/2025/02/20/Rust-1.85.0.html)
[![SLSA Level 2](https://slsa.dev/images/gh-badge-level2.svg)](https://slsa.dev)
[![trusted publishing only](https://img.shields.io/badge/dynamic/json?url=https%3A%2F%2Fcrates.io%2Fapi%2Fv1%2Fcrates%2Fplumbob-async&query=%24.crate.trustpub_only&label=trusted%20publishing%20only)](#verifying-releases)

> **Part of [Ashlar](https://ashlar-display.org)** — a display connection stack in Rust,
> HDMI 2.1 first: from EDID parsing through mode negotiation to FRL link training.
> See [all crates](https://ashlar-display.org/crates.html).

Async FRL link training state machine for HDMI 2.1.

`plumbob-async` is the async companion to [`plumbob`](https://crates.io/crates/plumbob).
It runs plumbob's link training state machine — `plumbob::lts::run`, which performs no
I/O itself — over an async `ScdcClient` and an async `FrlPhy`, `.await`ing each
operation, so training yields to the executor wherever the I/O waits. There is one state
machine for sync and async training: the outcomes, errors and traces are exactly
plumbob's. All shared protocol and training types are re-exported from `plumbob`.

## Usage

```sh
cargo add plumbob-async
```

Implement `ScdcClient` against your async SCDC transport, one method per register
operation (the async counterpart of `plumbob::ScdcClient`; see its documentation for what
each method must guarantee):

```rust
use plumbob_async::{
    ClearableUpdateFlags, FrlConfig, LtpRequests, ScdcClient, SourceTestConfig, UpdateFlags,
};

struct MyScdcClient { /* async I²C / DDC transport */ }
# #[derive(Debug)]
# struct MyError;
# impl plumbob_async::DdcError for MyError {
#     fn kind(&self) -> plumbob_async::DdcErrorKind { plumbob_async::DdcErrorKind::Other }
# }

impl ScdcClient for MyScdcClient {
    type Error = MyError;

    // Status_Flags_0 bit 6. Polled in LTS:2.
    async fn read_flt_ready(&mut self) -> Result<bool, MyError> { todo!() }
    // Update_0, all seven flags. Polled in LTS:3 and LTS:P.
    async fn read_update_flags(&mut self) -> Result<UpdateFlags, MyError> { todo!() }
    async fn clear_update_flags(&mut self, flags: ClearableUpdateFlags) -> Result<(), MyError> { todo!() }
    async fn read_ltp_requests(&mut self) -> Result<LtpRequests, MyError> { todo!() }
    async fn read_source_test_config(&mut self) -> Result<SourceTestConfig, MyError> { todo!() }
    async fn write_config_0_defaults(&mut self) -> Result<(), MyError> { todo!() }
    async fn write_frl_config(&mut self, config: FrlConfig) -> Result<(), MyError> { todo!() }
}
```

Construct an `FrlTrainer` and train over the rates to try, highest first; the sink's
requests for a lower rate step down through the list:

```rust
# use core::convert::Infallible;
# use plumbob_async::{
#     ClearableUpdateFlags, EqParams, FrlConfig, FrlOutput, LanePatterns, LtpReq, LtpRequests,
#     SourceTestConfig, UpdateFlags,
# };
# // A sink that trains at the first rate when `ready`, and never reports FLT_ready otherwise.
# struct Sink { ready: bool, passed: bool }
# impl plumbob_async::ScdcClient for Sink {
#     type Error = Infallible;
#     async fn read_flt_ready(&mut self) -> Result<bool, Infallible> { Ok(self.ready) }
#     async fn read_update_flags(&mut self) -> Result<UpdateFlags, Infallible> {
#         // FLT_update until the lanes are trained, then FRL_Start.
#         Ok(UpdateFlags::new(false, false, false, false, self.passed, !self.passed, false))
#     }
#     async fn clear_update_flags(&mut self, _: ClearableUpdateFlags) -> Result<(), Infallible> { Ok(()) }
#     async fn read_ltp_requests(&mut self) -> Result<LtpRequests, Infallible> {
#         self.passed = true;
#         Ok(LtpRequests::new(LtpReq::None, LtpReq::None, LtpReq::None, LtpReq::None))
#     }
#     async fn read_source_test_config(&mut self) -> Result<SourceTestConfig, Infallible> {
#         Ok(SourceTestConfig::default())
#     }
#     async fn write_config_0_defaults(&mut self) -> Result<(), Infallible> { Ok(()) }
#     async fn write_frl_config(&mut self, _: FrlConfig) -> Result<(), Infallible> { Ok(()) }
# }
# // The clock and delay: the delay advances the clock.
# #[derive(Clone, Default)]
# struct Time(std::rc::Rc<core::cell::Cell<u64>>);
# impl plumbob_async::Clock for Time {
#     fn now(&self) -> plumbob_async::Timestamp { plumbob_async::Timestamp::from_micros(self.0.get()) }
# }
# impl plumbob_async::Delay for Time {
#     async fn delay(&mut self, duration: core::time::Duration) {
#         self.0.set(self.0.get() + duration.as_micros() as u64);
#     }
# }
# // A PHY that accepts every call.
# struct Phy;
# impl plumbob_async::FrlPhy for Phy {
#     type Error = Infallible;
#     async fn set_frl_rate(&mut self, _: plumbob_async::HdmiForumFrl) -> Result<(), Infallible> { Ok(()) }
#     async fn send_ltp(&mut self, _: LanePatterns) -> Result<(), Infallible> { Ok(()) }
#     async fn set_frl_output(&mut self, _: FrlOutput) -> Result<(), Infallible> { Ok(()) }
#     async fn adjust_equalization(&mut self, _: EqParams) -> Result<(), Infallible> { Ok(()) }
# }
# fn main() {
#     // The example runs twice: a ready sink takes the `Success` arm, the other `FallbackRequired`.
#     for ready in [true, false] {
#         let sink = Sink { ready, passed: false };
#         let time = Time::default();
#         let trained = pollster::block_on(example(sink, Phy, time.clone(), time)).unwrap();
#         assert_eq!(trained, ready);
#     }
# }
# async fn example<S, P>(
#     scdc: S, phy: P, clock: impl plumbob_async::Clock, delay: impl plumbob_async::Delay,
# ) -> Result<bool, plumbob_async::TrainingError<S::Error, P::Error>>
# where S: plumbob_async::ScdcClient, P: plumbob_async::FrlPhy {
use plumbob_async::{FrlTrainer, HdmiForumFrl, TrainingConfig, TrainingOutcome};

// `clock` and `delay` are the platform's: hdmi-hal-async's `Clock` and `Delay`.
let mut trainer = FrlTrainer::new(scdc, phy, clock, delay);
let config = TrainingConfig::default();

let rates = [
    HdmiForumFrl::Rate12Gbps4Lanes,
    HdmiForumFrl::Rate10Gbps4Lanes,
    HdmiForumFrl::Rate6Gbps4Lanes,
];

let trained = trainer.train(&rates, &config).await?;
match trained.outcome {
    TrainingOutcome::Success { achieved_rate, .. } => println!("Trained at {achieved_rate:?}"),
    TrainingOutcome::FallbackRequired { reason, .. } => println!("No FRL link: {reason:?}"),
    _ => {}
}
for warning in trained.iter_warnings() {
    println!("Warning: {warning:?}");
}
# Ok(matches!(trained.outcome, TrainingOutcome::Success { .. }))
# }
```

After `Success`, start video on the PHY the trainer holds —
`trainer.phy_mut().set_frl_output(FrlOutput::Active).await`, with `FrlOutput` and the
`FrlPhy` trait imported from `plumbob_async` — or on the PHY `into_parts` returns. `scdc`, `scdc_mut`, `phy` and `phy_mut` give access to both in between.

The `FrlPhy` bound on `P` is `hdmi_hal_async::phy::FrlPhy`. The `FrlConfig`,
`TrainingConfig`, `Trained`, `TrainingOutcome`, `TrainingWarning`, `TrainingError`, and
all protocol types are re-exported from `plumbob` and are identical between the sync and
async APIs: `train` returns the outcome with the warnings the attempt produced, such as
a sink requesting an undefined pattern value.

### Multi-threaded executors

The plain traits promise nothing about their futures, so code generic over `ScdcClient`
and `FrlPhy` cannot spawn training on a multi-threaded executor. For that, implement the
`Send` twins, `SendScdcClient` and hdmi-hal-async's `SendFrlPhy` (re-exported): the same
methods, returning futures that are `Send`, with errors that are `Send`. With both,
a `SendDelay`, and a clock and cancel flag that are `Send + Sync`, the futures of `train`,
the other training methods and `exit_to_tmds` are `Send` in generic code
(`train_with_events` given a `Send` callback). Bound the code by the twins
alone, as below: adding `+ ScdcClient` or `+ FrlPhy`, which the twins imply anyway, makes
the compiler use that bound instead of the blanket implementation, and the futures are no
longer known to be `Send`:

```rust
use plumbob_async::{
    Clock, FrlTrainer, HdmiForumFrl, SendDelay, SendFrlPhy, SendScdcClient, TrainingConfig,
};
# use plumbob_async::{ClearableUpdateFlags, FrlConfig, LtpRequests, SourceTestConfig, UpdateFlags};
# struct MyThreadSafeScdcClient;
# #[derive(Debug)]
# struct MyError;
# impl plumbob_async::DdcError for MyError {
#     fn kind(&self) -> plumbob_async::DdcErrorKind { plumbob_async::DdcErrorKind::Other }
# }
# // A stand-in with tokio::spawn's bound: the future must be `Send + 'static`.
# mod tokio {
#     pub fn spawn<F: core::future::Future + Send + 'static>(_future: F) {}
# }

impl SendScdcClient for MyThreadSafeScdcClient {
    type Error = MyError;

    async fn read_flt_ready(&mut self) -> Result<bool, MyError> { todo!() }
    // … the other six methods, as for `ScdcClient`
#     async fn read_update_flags(&mut self) -> Result<UpdateFlags, MyError> { todo!() }
#     async fn clear_update_flags(&mut self, _: ClearableUpdateFlags) -> Result<(), MyError> { todo!() }
#     async fn read_ltp_requests(&mut self) -> Result<LtpRequests, MyError> { todo!() }
#     async fn read_source_test_config(&mut self) -> Result<SourceTestConfig, MyError> { todo!() }
#     async fn write_config_0_defaults(&mut self) -> Result<(), MyError> { todo!() }
#     async fn write_frl_config(&mut self, _: FrlConfig) -> Result<(), MyError> { todo!() }
}

fn spawn_training<C, P, K, D>(mut trainer: FrlTrainer<C, P, K, D>, rates: &'static [HdmiForumFrl])
where
    C: SendScdcClient + 'static,
    P: SendFrlPhy + 'static,
    K: Clock + Send + Sync + 'static,
    D: SendDelay + 'static,
{
    tokio::spawn(async move {
        match trainer.train(rates, &TrainingConfig::default()).await {
            Ok(trained) => println!("{:?}", trained.outcome),
            Err(_) => println!("training failed"),
        }
    });
}
```

A twin implementation is also an implementation of the plain trait, so it works with
code written against either. Import the trait your code is bounded by: with both in
scope, method calls on a twin implementation are ambiguous. Code that keeps the types
concrete needs no twins: its `train` future is `Send` when the client's, PHY's and delay's
futures and the error types are, and the clock and flag are `Sync`.

## Training procedure

The procedure is plumbob's — LTS:2 (prepare), LTS:3 (train), LTS:P (pass), with LTS:4
(lower rate) on the sink's request and LTS:L (FRL off at both ends) before every
`FallbackRequired` and after an I/O error — because it is plumbob's code: `FrlTrainer` runs `plumbob::lts::run`
over its async SCDC client and PHY. See
[plumbob's README](https://github.com/ashlar-display/plumbob#training-procedure) and
architecture document for the states, the time and retrain limits, and the per-lane rules.

`FallbackRequired { reason }` means no listed rate trained; `TrainingError` means a hard
I/O failure from the SCDC client or PHY. The two are kept distinct so a caller diagnosing
a failure knows whether it came from the protocol or the bus.

`trainer.exit_to_tmds().await` runs LTS:L on its own, to take a trained link down when
the display is disabled or unplugged, or before a mode change.

## Cancellation

To stop an attempt (a hot-unplug, a shutdown), give the trainer a cancel flag with
`with_cancel`: hdmi-hal's `Cancel`, which `&AtomicBool` implements. Training reads it
before each read of a wait and before each rate is configured, runs LTS:L, and `train`
returns `TrainingOutcome::Cancelled`. A wall-clock deadline is a `Cancel` over a clock.

`train` is not cancel-safe. Dropping its future — losing a `select!`, or hitting a
`timeout` — stops training wherever it is, and a dropped future cannot run LTS:L: the sink
may be left configured for an FRL rate and the PHY driving training patterns. After
dropping one, turn FRL off at both ends yourself:

```rust,ignore
select! {
    result = trainer.train(&rates, &config) => handle(result),
    _ = hot_unplug.wait() => {
        trainer.exit_to_tmds().await?;
    }
}
```

Every attempt also ends on its own: each wait has a time limit in `TrainingConfig` (unless
set otherwise), and ends in a defined state — with LTS:L already run, or, while the sink
sets `FLT_no_timeout` (compliance testing), with the link held for the test equipment
(`TrainingOutcome::NoTimeoutHold`).

## Diagnostics

Enable the `alloc` feature to get `train_traced` (and `train_at_rate_traced`), which
return a `TrainingTrace` alongside the result, whether that is an outcome or an error.
The trace and its stamped `TrainingEvent`s are plumbob's: a sync trace and an async trace
of the same sink over the same clock are identical.

```rust
# use core::convert::Infallible;
# use plumbob_async::{
#     ClearableUpdateFlags, EqParams, FrlConfig, FrlOutput, LanePatterns, LtpReq, LtpRequests,
#     SourceTestConfig, UpdateFlags,
# };
# // A sink that trains at the first rate when `ready`, and never reports FLT_ready otherwise.
# struct Sink { ready: bool, passed: bool }
# impl plumbob_async::ScdcClient for Sink {
#     type Error = Infallible;
#     async fn read_flt_ready(&mut self) -> Result<bool, Infallible> { Ok(self.ready) }
#     async fn read_update_flags(&mut self) -> Result<UpdateFlags, Infallible> {
#         // FLT_update until the lanes are trained, then FRL_Start.
#         Ok(UpdateFlags::new(false, false, false, false, self.passed, !self.passed, false))
#     }
#     async fn clear_update_flags(&mut self, _: ClearableUpdateFlags) -> Result<(), Infallible> { Ok(()) }
#     async fn read_ltp_requests(&mut self) -> Result<LtpRequests, Infallible> {
#         self.passed = true;
#         Ok(LtpRequests::new(LtpReq::None, LtpReq::None, LtpReq::None, LtpReq::None))
#     }
#     async fn read_source_test_config(&mut self) -> Result<SourceTestConfig, Infallible> {
#         Ok(SourceTestConfig::default())
#     }
#     async fn write_config_0_defaults(&mut self) -> Result<(), Infallible> { Ok(()) }
#     async fn write_frl_config(&mut self, _: FrlConfig) -> Result<(), Infallible> { Ok(()) }
# }
# // The clock and delay: the delay advances the clock.
# #[derive(Clone, Default)]
# struct Time(std::rc::Rc<core::cell::Cell<u64>>);
# impl plumbob_async::Clock for Time {
#     fn now(&self) -> plumbob_async::Timestamp { plumbob_async::Timestamp::from_micros(self.0.get()) }
# }
# impl plumbob_async::Delay for Time {
#     async fn delay(&mut self, duration: core::time::Duration) {
#         self.0.set(self.0.get() + duration.as_micros() as u64);
#     }
# }
# // A PHY that accepts every call.
# struct Phy;
# impl plumbob_async::FrlPhy for Phy {
#     type Error = Infallible;
#     async fn set_frl_rate(&mut self, _: plumbob_async::HdmiForumFrl) -> Result<(), Infallible> { Ok(()) }
#     async fn send_ltp(&mut self, _: LanePatterns) -> Result<(), Infallible> { Ok(()) }
#     async fn set_frl_output(&mut self, _: FrlOutput) -> Result<(), Infallible> { Ok(()) }
#     async fn adjust_equalization(&mut self, _: EqParams) -> Result<(), Infallible> { Ok(()) }
# }
# #[cfg(not(feature = "alloc"))]
# fn main() {}
# #[cfg(feature = "alloc")]
# fn main() {
#     use plumbob_async::HdmiForumFrl::{Rate10Gbps4Lanes, Rate12Gbps4Lanes, Rate6Gbps4Lanes};
#     let sink = Sink { ready: true, passed: false };
#     let time = Time::default();
#     let mut trainer = plumbob_async::FrlTrainer::new(sink, Phy, time.clone(), time);
#     let rates = [Rate12Gbps4Lanes, Rate10Gbps4Lanes, Rate6Gbps4Lanes];
#     let (ok, events) = pollster::block_on(example(&mut trainer, rates, Default::default()));
#     assert!(ok && events > 0);
# }
# #[cfg(feature = "alloc")]
# async fn example<S: plumbob_async::ScdcClient, P: plumbob_async::FrlPhy>(
#     trainer: &mut plumbob_async::FrlTrainer<S, P, impl plumbob_async::Clock, impl plumbob_async::Delay>,
#     rates: [plumbob_async::HdmiForumFrl; 3],
#     config: plumbob_async::TrainingConfig,
# ) -> (bool, usize) where S::Error: core::fmt::Debug, P::Error: core::fmt::Debug {
let (result, trace) = trainer.train_traced(&rates, &config).await;

println!("Result: {result:?}");
for event in &trace.events {
    println!("  {event:?}");
}
# (result.is_ok(), trace.events.len())
# }
```

Without an allocator, `train_with_events(&rates, &config, &mut |event| …).await` delivers
the same events as they occur, to a plain callback.

## Features

| Feature | Default | Description |
|---------|---------|-------------|
| `std`   | no      | Implies `alloc`; no additional API surface |
| `alloc` | no      | Enables `TrainingTrace`, `train_traced` and `train_at_rate_traced` |

No features are enabled by default.

## `no_std` builds

`plumbob-async` declares `#![no_std]` throughout. The bare crate provides full async
training without an allocator. The `alloc` feature adds `TrainingTrace`, `train_traced`
and `train_at_rate_traced`; `std` implies `alloc`.

```sh
# no_std, no heap
cargo add plumbob-async

# no_std + trace support
cargo add plumbob-async --features alloc

# std targets
cargo add plumbob-async --features std
```

No executor is assumed. The traits impose no constraint on which async runtime is used —
Embassy, Tokio, and async-std are all valid implementors.

## Stack position

```mermaid
flowchart LR
    dt["display-types"]
    hal["hdmi-hal"]
    hal_async["hdmi-hal-async"]
    plumbob["plumbob"]
    plumbob_async["plumbob-async"]

    dt --> hal --> hal_async --> plumbob_async
    dt --> plumbob --> plumbob_async
```

`plumbob-async` depends on `plumbob` for the state machine and all shared data types,
and on `hdmi-hal-async` for the async `FrlPhy` trait. It does not depend on any executor
or runtime crate.

## Out of scope

- **The training procedure** — it is `plumbob`'s (`plumbob::lts::run`); this crate
  supplies async I/O to it.
- **Rate fallback policy** — the caller decides which rates to pass to `train` and what
  to do with a `FallbackRequired`.
- **SCDC register decoding** — plumbob-async reads typed values from `ScdcClient` and
  does not decode raw register bytes.
- **PHY vendor sequences** — plumbob-async calls `FrlPhy` methods; the register
  sequences live in platform PHY backends.
- **A clock or timer** — the caller supplies the `Clock` and `Delay`; the waits and their
  limits are plumbob's. Awaiting the delay is what lets other tasks run: a `Delay` that
  blocks, or a `poll_interval` of zero over a bus that never waits, keeps the executor for
  a whole wait (see plumbob's architecture document for how long one call can take).
- **Executor dependency** — no runtime crate is in the dependency graph. The plain
  traits' futures are not required to be `Send`; for a multi-threaded executor, implement
  the `Send` twins (see "Multi-threaded executors").

## Documentation

- [`doc/architecture.md`](doc/architecture.md) — role, scope, the async trait and
  trainer, and design principles
- [`doc/model.md`](doc/model.md) — the re-exported types and the culvert-async boundary
- [`doc/testing.md`](doc/testing.md) — what the async driver's tests cover
- [`doc/setup.md`](doc/setup.md) — build, test, `no_std`, MSRV and coverage commands
- [`doc/roadmap.md`](doc/roadmap.md) — what comes next
- [`CONTRIBUTING.md`](CONTRIBUTING.md) — how to contribute, and how releases reach the
  crates that depend on plumbob-async

## Verifying releases

Releases are built on GitHub Actions and attested with
[SLSA Build Level 2](https://slsa.dev) provenance (from 0.2.0). To verify a release
`.crate` against its signed provenance, install the
[GitHub CLI](https://cli.github.com/) and run:

```sh
gh attestation verify plumbob-async-X.Y.Z.crate --repo ashlar-display/plumbob-async
```

The release from before the repository moved to the `ashlar-display` organization (0.2.0)
was attested under its previous owner, and verifies against it:

```sh
gh attestation verify plumbob-async-0.2.0.crate --owner DracoWhitefire \
  --signer-repo DracoWhitefire/plumbob-async
```

The attested `.crate` is attached to each
[GitHub release](https://github.com/ashlar-display/plumbob-async/releases).

Releases from 0.2.0 are uploaded through crates.io
[trusted publishing](https://rust-lang.github.io/rfcs/3691-trusted-publishing-cratesio.html): the publish
workflow obtains a short-lived token via OpenID Connect instead of using a stored
API token. crates.io can also reject uploads made with an API token for this crate;
the badge above shows whether that setting is on. Each version's publishing details,
including the workflow run and commit, are available from the crates.io API:

```sh
curl -A "your-tool (contact)" https://crates.io/api/v1/crates/plumbob-async/X.Y.Z
# see .version.trustpub_data
```

0.1.0 was uploaded by hand with an API token; it carries no provenance and has no GitHub
release.

## License

Licensed under the [Mozilla Public License 2.0](LICENSE).
