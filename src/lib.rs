//! Async FRL link training state machine for HDMI 2.1.
//!
//! `plumbob-async` is the async companion to [`plumbob`]. Its [`FrlTrainer`] runs
//! plumbob's state machine, [`plumbob::lts::run`], over an async [`ScdcClient`] and an
//! async `FrlPhy`, so sync and async training are the same procedure. All shared
//! protocol and training types are re-exported from `plumbob`.
//!
//! The futures of the plain traits are not required to be `Send`. To spawn training on a
//! multi-threaded executor from code generic over the client and PHY, implement their
//! `Send` twins, [`SendScdcClient`] and [`SendFrlPhy`]; every twin is also an
//! implementation of the plain trait.
//!
//! The waits are timed on a [`Clock`] and an async [`Delay`] the trainer is given, and a
//! [`Cancel`] flag stops an attempt. With the twins, a spawned trainer also needs a
//! [`SendDelay`] and a clock and flag that are `Sync`.
//!
//! # Features
//!
//! - **`alloc`** — enables `TrainingTrace`, `FrlTrainer::train_traced` and
//!   `FrlTrainer::train_at_rate_traced`.
//! - **`std`** — implies `alloc`; no additional API surface.

#![no_std]
#![cfg_attr(docsrs, feature(doc_cfg))]
#![forbid(unsafe_code)]
#![deny(missing_docs)]
#![allow(async_fn_in_trait)]

#[cfg(feature = "alloc")]
extern crate alloc;

mod client;
mod trainer;

pub use client::{ScdcClient, SendScdcClient};
pub use trainer::FrlTrainer;

pub use plumbob::{
    CancelPoint, ClearableUpdateFlags, DdcError, DdcErrorKind, ExitError, ExitStatus,
    FallbackReason, FfeLevels, FrlConfig, FrlStartWait, LtpReq, LtpRequests, MAX_EXIT_EVENTS,
    MAX_SINK_EVENTS_PER_PASS, MAX_SOURCE_TEST_EVENTS_PER_PASS, MAX_WARNINGS, OnFfeChange, RateList,
    RefusalReason, SourceTestConfig, TmdsExit, Trained, TrainingConfig, TrainingEnd, TrainingError,
    TrainingEvent, TrainingEventKind, TrainingOutcome, TrainingStep, TrainingWarning, UpdateFlags,
    lts::MAX_READS_WITHOUT_PROGRESS, max_events,
};

#[cfg(feature = "alloc")]
pub use plumbob::TrainingTrace;

// The FRL rate and the async PHY interface `FrlTrainer` drives (and its `Send` twin),
// re-exported from `hdmi-hal-async` so that callers and PHY implementations use the same
// versions plumbob-async does without depending on that crate themselves. A plain comment:
// a doc comment here would head the inlined documentation of every item re-exported.
pub use hdmi_hal_async::cancel::{Cancel, NoCancel};
pub use hdmi_hal_async::phy::{FrlPhy, SendFrlPhy};
pub use hdmi_hal_async::time::{Clock, Delay, SendDelay, Timestamp};
pub use hdmi_hal_async::{
    EqParams, FrlOutput, HdmiForumFrl, LaneEqParams, LanePatterns, LtpPattern, TxFfeLevel,
    TxFfeRestrictions,
};

// Compiles and runs the README's examples as doctests.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeDoctests;
