# Architecture

## Role

`plumbob-async` is the async companion to `plumbob`: FRL link training for async SCDC and
PHY implementations. It does not have a training state machine of its own. It runs
plumbob's — [`plumbob::lts::run`], an `async fn` that performs no I/O itself — over an
async `ScdcClient` and an async `FrlPhy`, `.await`ing each operation, so training yields
to the executor wherever the I/O waits.

Because there is one state machine, sync and async training behave identically and every
fix reaches both.

The crate is suitable for cooperative async runtimes on embedded targets (Embassy) and OS
targets (Tokio, async-std); it depends on no runtime.

---

## Scope

plumbob-async covers:

- `ScdcClient`: the async typed SCDC interface trait, the counterpart of
  `plumbob::ScdcClient`, and its `Send` twin `SendScdcClient`,
- `FrlTrainer<C, P, K, D, X>`: owns an async `ScdcClient` and `FrlPhy`, a clock, an async
  delay and a cancel flag, and runs
  `plumbob::lts::run` over them (`train`, `train_at_rate`, their traced forms and
  `train_with_events`), and runs LTS:L on its own (`exit_to_tmds`),
- re-exports of the shared protocol and training types from `plumbob`.

The following are out of scope:

- **The training procedure itself** — LTS:2 → LTS:3 → LTS:P, LTS:4, LTS:L, the time
  limits and the retrain limit are `plumbob`'s; see its architecture document.
- **Rate fallback policy** — the caller decides which rates to pass to `train` and what
  to do with a `FallbackRequired`.
- **SCDC register decoding** — plumbob-async reads typed values from `ScdcClient` and
  does not decode raw register bytes.
- **PHY vendor sequences** — plumbob-async calls `FrlPhy` methods; the register sequences
  are in platform PHY backends.
- **A clock or timer** — the caller supplies hdmi-hal-async's `Clock` and `Delay`; the
  waits and their limits are `plumbob`'s.
- **Executor dependency** — the traits impose no constraint on which async runtime is used.

---

## Dependencies

```
display-types    ─┐
hdmi-hal         ─┼─►  hdmi-hal-async  ─┐
                  │                      │
plumbob          ─┴──────────────────────┴─►  plumbob-async
```

- `plumbob` — the state machine (`plumbob::lts`) and all shared types, re-exported here
- `hdmi-hal-async` — the async `FrlPhy` and the `hdmi-hal` data types it re-exports
- `display-types` — `HdmiForumFrl`

`culvert-async` implements `plumbob_async::ScdcClient` for its `Scdc<T>` behind a
`plumbob-async` cargo feature, as `culvert` does for `plumbob::ScdcClient`.

---

## Async `ScdcClient`

The async counterpart to `plumbob::ScdcClient`: the same seven operations with the same
meaning and implementer obligations, each an `async fn`.

```rust
pub trait ScdcClient {
    type Error: DdcError;

    async fn read_flt_ready(&mut self) -> Result<bool, Self::Error>;
    async fn read_update_flags(&mut self) -> Result<UpdateFlags, Self::Error>;
    async fn clear_update_flags(&mut self, flags: ClearableUpdateFlags) -> Result<(), Self::Error>;
    async fn read_ltp_requests(&mut self) -> Result<LtpRequests, Self::Error>;
    async fn read_source_test_config(&mut self) -> Result<SourceTestConfig, Self::Error>;
    async fn write_config_0_defaults(&mut self) -> Result<(), Self::Error>;
    async fn write_frl_config(&mut self, config: FrlConfig) -> Result<(), Self::Error>;
}
```

MSRV is `1.85`, which includes stable `async fn` in traits (stabilised in `1.75`); the
`async-trait` crate is not needed. The futures are not required to be `Send` and the
trait is not object-safe — the same trade-offs `embedded-hal-async` and `hdmi-hal-async`
accept.

### `Send` futures: `SendScdcClient`

With concrete `ScdcClient` and `FrlPhy` types whose futures and error types are `Send`,
the `train` future is `Send` and can be spawned on a multi-threaded runtime
(`train_with_events` also needs a `Send` callback). Code generic over the
plain traits cannot spawn it, whatever it bounds the types by: an `async fn` in a trait
promises nothing about its future. For that code, `SendScdcClient` is `ScdcClient`'s
`Send` twin, as `SendFrlPhy` (re-exported from hdmi-hal-async) is `FrlPhy`'s: the same
methods, each returning a future that is `Send`, a `Send` error, and `Send` as a
supertrait, since the futures borrow the client mutably. A blanket implementation makes
every `SendScdcClient` an `ScdcClient`, so `FrlTrainer` takes either; with both twins,
a `SendDelay` and a `Sync` clock and cancel flag, the futures of every training method and
of `exit_to_tmds` are `Send` in generic code.
A test checks this at compile time, generic over the twins. The code must be bounded by
the twins alone: with `C: SendScdcClient + ScdcClient` the compiler uses the explicit
`ScdcClient` bound rather than the blanket implementation, and the futures are opaque
again (not known to be `Send`); likewise `+ FrlPhy`.

The blanket implementation costs this crate one option: it cannot add forwarding
implementations of `ScdcClient` (for `&mut C` or `Box<C>`), which would overlap with it
(E0119). Other crates lose nothing: they implement `ScdcClient` for their own types as
before, and the orphan rule never let them write a blanket implementation of it.

This needs plumbob 0.3.1: plumbob 0.2.0 and 0.3.0 held a `Cell` across `.await`s in
`plumbob::lts::run`, so no training future was `Send`, concrete or not. Return-type
notation would let callers bound the plain traits' futures instead, and replace the
twins, once it is stable.

---

## `FrlTrainer<C, P, K, D, X = NoCancel>`

```rust
impl<C: ScdcClient, P: FrlPhy, K: Clock, D: Delay, X: Cancel> FrlTrainer<C, P, K, D, X> {
    pub fn new(scdc: C, phy: P, clock: K, delay: D) -> Self;      // X = NoCancel
    pub fn with_cancel<X2: Cancel>(self, cancel: X2) -> FrlTrainer<C, P, K, D, X2>;
    pub fn into_parts(self) -> (C, P, K, D, X);
    pub fn clock(&self) -> &K;
    pub fn scdc(&self) -> &C;
    pub fn scdc_mut(&mut self) -> &mut C;
    pub fn phy(&self) -> &P;
    pub fn phy_mut(&mut self) -> &mut P;
    pub async fn exit_to_tmds(&mut self) -> Result<(), ExitError<C::Error, P::Error>>;
    pub async fn exit_to_tmds_with_events<F: FnMut(TrainingEvent)>(&mut self, record: &mut F)
        -> Result<(), ExitError<C::Error, P::Error>>;

    pub async fn train(&mut self, rates: &[HdmiForumFrl], config: &TrainingConfig)
        -> Result<Trained<..>, TrainingError<..>>;
    pub async fn train_at_rate(&mut self, rate: HdmiForumFrl, config: &TrainingConfig)
        -> Result<Trained<..>, TrainingError<..>>;

    #[cfg(feature = "alloc")]
    pub async fn train_traced(&mut self, rates: &[HdmiForumFrl], config: &TrainingConfig)
        -> (Result<Trained<..>, TrainingError<..>>, TrainingTrace);
    #[cfg(feature = "alloc")]
    pub async fn train_at_rate_traced(&mut self, rate: HdmiForumFrl, config: &TrainingConfig)
        -> (Result<Trained<..>, TrainingError<..>>, TrainingTrace);
    pub async fn train_with_events<F: FnMut(TrainingEvent)>(&mut self,
        rates: &[HdmiForumFrl], config: &TrainingConfig, record: &mut F)
        -> Result<Trained<..>, TrainingError<..>>;
}
```

`FrlPhy` is `hdmi_hal_async::phy::FrlPhy`. The API matches `plumbob::FrlTrainer`, with
the training methods `async`.

Each training method runs `plumbob::lts::run` over a private adapter that implements
`plumbob::lts::TrainingIo` by `.await`ing the trainer's `ScdcClient`, `FrlPhy` and `Delay`,
and reading its `Clock` and `Cancel`. The
outcomes, errors and `TrainingEvent`s are therefore exactly plumbob's: a sync trace and an
async trace of the same sink over the same clock are identical. `exit_to_tmds` runs `plumbob::lts::exit_to_tmds`
over the same adapter.

### Cancellation

`train` is not cancel-safe, and cannot be made so. Dropping its future stops the state
machine at whichever `.await` it was suspended on — possibly with `Config_1` holding an
FRL rate and the PHY driving per-lane patterns — and a dropped future cannot await
anything, so no drop guard can run LTS:L; async I/O has no synchronous fallback to call
from `Drop`. A transport transaction in flight may also be abandoned part-way.

The trainer itself is unaffected: it holds no state between calls, so it can train again
or run `exit_to_tmds` straight away. The documented recovery is that a caller who drops
a `train` future calls `exit_to_tmds()` before anything else.

The way to stop an attempt is the cancel flag (`with_cancel`), for an unplug, a shutdown or
a wall-clock deadline: training stops at its next check, runs LTS:L and returns
`TrainingOutcome::Cancelled`. plumbob's architecture document ("Stopping early") says where
the flag is read. A flag set during a delay is seen when the delay ends.

---

## Re-exports

All consumer-facing types from `plumbob` are re-exported so callers have a single import
path:

```rust
pub use plumbob::{
    CancelPoint, ClearableUpdateFlags, DdcError, DdcErrorKind, ExitError, ExitStatus,
    FallbackReason, FfeLevels, FrlConfig, FrlStartWait, LtpReq, LtpRequests, MAX_EXIT_EVENTS,
    MAX_SINK_EVENTS_PER_PASS, MAX_SOURCE_TEST_EVENTS_PER_PASS, MAX_WARNINGS, OnFfeChange, RateList, RefusalReason,
    SourceTestConfig, TmdsExit, Trained, TrainingConfig, TrainingEnd, TrainingError,
    TrainingEvent, TrainingEventKind, TrainingOutcome, TrainingStep, TrainingWarning,
    UpdateFlags, lts::MAX_READS_WITHOUT_PROGRESS, max_events,
};
#[cfg(feature = "alloc")]
pub use plumbob::TrainingTrace;
```

`HdmiForumFrl` comes from `display-types`; the `hdmi-hal` data types (`LanePatterns`,
`FrlOutput`, `EqParams`, `TxFfeRestrictions`, …), `Cancel`, `NoCancel`, `Clock`, `Delay`,
`SendDelay` and `Timestamp` from `hdmi-hal-async`.

---

## Module Structure

```
src/
  lib.rs              — #![no_std], re-exports, module declarations, crate-level docs
  client.rs           — the async ScdcClient trait and its Send twin
  trainer/mod.rs      — FrlTrainer and its TrainingIo adapter
  trainer/tests.rs    — tests of the async driver
```

---

## `no_std`, `alloc`, and Features

plumbob-async declares `#![no_std]` and `#![forbid(unsafe_code)]`. The feature tiers
mirror `plumbob`'s:

| Feature | Adds |
|---|---|
| *(none)* | Full async training, no heap use |
| `alloc` | `TrainingTrace`, `train_traced` and `train_at_rate_traced` |
| `std` | Implies `alloc` |

The `alloc` and `std` features enable the corresponding features on the `plumbob`
dependency, which provides `TrainingTrace`. CI builds the crate with no features and with
`alloc` for `thumbv7em-none-eabi`, a target without `std`.

---

## Design Principles

The principles are `plumbob`'s:

- **Interfaces owned by consumers.** plumbob-async defines the interface its dependencies
  must satisfy (`ScdcClient`) rather than depending on a concrete implementation.
- **One implementation, sync and async.** The state machine is `plumbob::lts::run`; this
  crate supplies async I/O to it and adds no training logic, so the two cannot diverge.
- **Deterministic and testable.** The state machine is tested in `plumbob`; this crate's
  tests drive it through async I/O, including I/O that actually waits. No hardware is
  required for any test.
- **Policy at the right layer.** plumbob-async implements the standard's procedure, not strategy.
- **No unsafe code.** `#![forbid(unsafe_code)]`.
- **Type reuse over duplication.** All protocol and training types live in `plumbob` and
  are re-exported here. There is no parallel type hierarchy.
- **Attested releases.** Every release is published through a GitHub Actions workflow
  that signs the `.crate` package with [SLSA Build Level 2](https://slsa.dev) provenance.
  Verify with `gh attestation verify <file> --repo ashlar-display/plumbob-async` (the release from
  before the move to the `ashlar-display` organization: see "Verifying releases" in the
  README).

[`plumbob::lts::run`]: https://docs.rs/plumbob/latest/plumbob/lts/fn.run.html
