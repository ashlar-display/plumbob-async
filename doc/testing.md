# Testing Strategy

The training state machine is `plumbob::lts::run`, and plumbob's test suite covers it:
every link training state, time limit, per-lane rule, fallback and trace event.
plumbob-async adds no training logic, so its tests check the part it does add — driving
that state machine through async I/O. No real hardware, network or async runtime is
required beyond the executor used to drive the tests.

## Executor

Tests use [`pollster`](https://docs.rs/pollster) via `#[pollster::test]`. Pollster is a
minimal single-threaded executor that blocks on a future inline — it has no scheduler,
no I/O reactor, and no thread pool. It is a dev-dependency only and does not appear in
the library's dependency graph.

The library itself imposes no executor constraint. Any runtime that can drive an `async fn`
(Embassy, Tokio, async-std) can use `FrlTrainer`.

## Test structure (`src/trainer/tests.rs`)

- `Sink` — a scripted async `ScdcClient`: `FLT_ready` after N polls, then each set of
  per-lane requests posted with `FLT_update` once `Config_1` holds an FRL rate, then
  `FRL_start`. It can raise `Source_Test_Update` before training, change
  `Source_Test_Configuration` (raising `Source_Test_Update`) once LTS:3 begins, fail any
  one operation, and make every operation wait. It records the flags it is asked to clear,
  its `Config_0` writes and the `FrlConfig`s written.
- `SendSink` and `SendPhy` — the same doubles behind the `Send` twins, `SendScdcClient`
  and `SendFrlPhy`.
- `Phy` — an async `FrlPhy` that records the rates, patterns, output modes and
  equalization it is given, with the same failure and waiting options.
- `SimTime` — the clock and delay: only the delay advances the clock, and it can wait too.
- Waiting is real: `WaitOnce` is a future that returns `Pending` once and wakes itself
  before completing, so the executor has to poll the training future again.

The tests check:

- A full training run through async I/O, with the per-lane patterns, the gap-only output
  and the TxFFE reset and raise reaching the PHY, and exactly the `Update_0` clears and
  `Config_1` writes plumbob makes reaching the sink
- **I/O that waits gives the same result** as I/O that does not, compared trace for trace
  (requires `alloc`)
- A `Source_Test_Update` during LTS:3: the new register read, the flag cleared, and the
  new `TxFfeRestrictions` sent to the PHY with the lanes' levels
- A fallback turning the PHY's FRL off
- `TrainingError::Scdc` and `TrainingError::Phy` carrying the error from every SCDC and
  PHY operation the state machine uses
- The traced methods recording the rates, the config and the events (requires `alloc`)
- `train_with_events` reporting each event as it occurs over waiting I/O, without `alloc`
- **The `Send` twins in generic code**: a function generic over `SendScdcClient` and
  `SendFrlPhy` must return a `Send` future that trains, runs `exit_to_tmds`, trains with
  events and (with `alloc`) traced; it compiles only if all of them are `Send`, and it runs
  over a sink that waits
- **The twin forwards every operation unchanged**: the same scripted sink through the
  plain client and through `SendSink` gives the same result, events, sink records and
  PHY records
- The waits awaited on the delay, a cancel flag stopping an attempt through LTS:L, and
  `exit_to_tmds_with_events`
- Undefined LTP requests coming back as `TrainingWarning`s
- The accessors (`scdc`, `scdc_mut`, `phy`, `phy_mut`) and the test doubles' operations
  that training does not use
- `exit_to_tmds` over async I/O: the LTS:L steps reaching both ends, each end's error on
  failure, and recovering a `train` future dropped mid-training (polled by hand over
  waiting I/O, then dropped with the sink still configured for FRL)

The tests that compare or inspect traces are compiled only with the `alloc` feature. CI
runs the suite with `std`, with `alloc` only and with no features.

## Builds

CI runs the tests with `std`, with `alloc` only and with no features, on stable and on the
MSRV, and builds the `alloc`-only and bare configurations for `thumbv7em-none-eabi`, which
has no `std`. The README's examples run as doctests: the training examples against a
hidden mock sink and PHY under `pollster`, once with a sink that trains (the `Success`
arm) and once with one that never reports `FLT_ready` (the fallback), with hidden asserts
on the outcome and the trace. The multi-threaded example compiles through a hidden
stand-in with `tokio::spawn`'s `Send + 'static` bound, so the doctest checks that
`train`'s future can be spawned from code bounded by the `Send` twins; the unit tests
cover the other methods' futures.

## Coverage

CI measures line coverage with `cargo-llvm-cov` over the `std` feature set. The baseline
is stored in `.coverage-baseline`; CI fails if coverage drops more than 0.1 percentage points below it.

## Mutation testing

Coverage shows which lines the tests run; mutation testing shows whether they would notice
those lines being wrong. [`cargo-mutants`](https://mutants.rs) makes one small change at a
time and runs the tests again: a change no test fails on is a missed mutant.

On a pull request CI tests the mutants in the changed lines and fails on a miss. Weekly, and
by hand, it tests all of them and keeps the misses in one issue labelled `mutants`. A mutant
that no test can catch is excluded in `.cargo/mutants.toml`, with the reason, and listed in
`.cargo/mutants-excluded.txt`.

## Philosophy

The state machine runs identically against simulated and real `ScdcClient` / `FrlPhy`
implementations, and identically sync and async, because it is the same function. Tests
of training behaviour belong in `plumbob`; tests here cover the async driver. Hardware is
never a test dependency.
