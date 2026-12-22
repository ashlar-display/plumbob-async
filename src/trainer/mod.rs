use core::time::Duration;

use display_types::cea861::hdmi_forum::HdmiForumFrl;
use hdmi_hal_async::cancel::{Cancel, NoCancel};
use hdmi_hal_async::phy::FrlPhy;
use hdmi_hal_async::time::{Clock, Delay, Timestamp};
use hdmi_hal_async::{EqParams, FrlOutput, LanePatterns};
use plumbob::ClearableUpdateFlags;
use plumbob::lts::{self, TrainingIo};

#[cfg(feature = "alloc")]
use alloc::vec::Vec;

use crate::client::ScdcClient;
use crate::{
    ExitError, FrlConfig, LtpRequests, SourceTestConfig, Trained, TrainingConfig, TrainingError,
    TrainingEvent, UpdateFlags,
};

#[cfg(feature = "alloc")]
use crate::TrainingTrace;

type Error<C, P> = TrainingError<<C as ScdcClient>::Error, <P as FrlPhy>::Error>;
type Done<C, P> = Trained<<C as ScdcClient>::Error, <P as FrlPhy>::Error>;
#[cfg(feature = "alloc")]
type Traced<C, P> = (Result<Done<C, P>, Error<C, P>>, TrainingTrace);

/// The central async training type. Owns an async `ScdcClient` and `FrlPhy`, the
/// [`Clock`] and async [`Delay`] its waits run on, and a cancel flag ([`NoCancel`] unless
/// [`with_cancel`](Self::with_cancel) gives one).
///
/// The async counterpart to [`plumbob::FrlTrainer`]: it runs plumbob's state machine,
/// [`plumbob::lts::run`], awaiting each SCDC and PHY operation and each delay, so it yields
/// to the executor wherever they wait. Reusable across training attempts; use
/// [`into_parts`](Self::into_parts) to recover the parts.
///
/// # Cancellation
///
/// Stop an attempt with the cancel flag: training reads it before each read of a wait and
/// before each rate is configured, runs LTS:L and returns
/// [`TrainingOutcome::Cancelled`](crate::TrainingOutcome::Cancelled). A wall-clock deadline
/// is a [`Cancel`] over a clock.
///
/// [`train`](Self::train) is not cancel-safe. Dropping its future — a `select!` against
/// a hot-unplug, a `timeout` — stops training wherever it is: the sink may be configured
/// for an FRL rate and the PHY driving training patterns, and no LTS:L runs, since a
/// future cannot await anything once dropped. Call [`exit_to_tmds`](Self::exit_to_tmds)
/// afterwards to turn FRL off at both ends.
pub struct FrlTrainer<C, P, K, D, X = NoCancel> {
    scdc: C,
    phy: P,
    clock: K,
    delay: D,
    cancel: X,
}

impl<C: ScdcClient, P: FrlPhy, K: Clock, D: Delay> FrlTrainer<C, P, K, D, NoCancel> {
    /// Constructs a new `FrlTrainer` owning the given parts, never cancelled.
    pub fn new(scdc: C, phy: P, clock: K, delay: D) -> Self {
        Self {
            scdc,
            phy,
            clock,
            delay,
            cancel: NoCancel,
        }
    }
}

impl<C: ScdcClient, P: FrlPhy, K: Clock, D: Delay, X: Cancel> FrlTrainer<C, P, K, D, X> {
    /// The same trainer with `cancel` as its cancel flag.
    ///
    /// Training reads it at entry, before each read of a wait and before each rate is
    /// configured, never inside LTS:L, and never clears it: reset it before the next
    /// attempt. A flag set during a delay is seen when the delay ends.
    pub fn with_cancel<X2: Cancel>(self, cancel: X2) -> FrlTrainer<C, P, K, D, X2> {
        FrlTrainer {
            scdc: self.scdc,
            phy: self.phy,
            clock: self.clock,
            delay: self.delay,
            cancel,
        }
    }

    /// Consumes the trainer and returns the SCDC client, PHY, clock, delay and cancel flag.
    pub fn into_parts(self) -> (C, P, K, D, X) {
        (self.scdc, self.phy, self.clock, self.delay, self.cancel)
    }

    /// The clock the waits are measured on.
    pub fn clock(&self) -> &K {
        &self.clock
    }

    /// The SCDC client.
    pub fn scdc(&self) -> &C {
        &self.scdc
    }

    /// The SCDC client, mutably.
    pub fn scdc_mut(&mut self) -> &mut C {
        &mut self.scdc
    }

    /// The PHY.
    pub fn phy(&self) -> &P {
        &self.phy
    }

    /// The PHY, mutably: after `Success`, for example, to start video with
    /// `set_frl_output(FrlOutput::Active)`.
    pub fn phy_mut(&mut self) -> &mut P {
        &mut self.phy
    }

    /// LTS:L on demand: stops the training patterns, turns the PHY's FRL off (entering no
    /// other mode; entering TMDS is the TMDS bring-up's, through hdmi-hal-async's
    /// `TmdsPhy`), turns FRL off in `Config_1`, which returns the sink to TMDS, and clears
    /// `FLT_update` if it is set.
    ///
    /// The async counterpart to [`plumbob::FrlTrainer::exit_to_tmds`]: for taking an FRL
    /// link down when the display is disabled or unplugged, before a mode change, after
    /// an error that did not lead to LTS:L (`TmdsExit::Skipped` or `HeldUnderTest`), and
    /// after a dropped
    /// [`train`](Self::train) future (see [Cancellation](Self#cancellation)). Safe to call
    /// in any state, and again. Every step is attempted even when one fails.
    pub async fn exit_to_tmds(&mut self) -> Result<(), ExitError<C::Error, P::Error>> {
        self.exit_to_tmds_with_events(&mut |_| {}).await
    }

    /// Like [`exit_to_tmds`](Self::exit_to_tmds), calling `record` with each event: at most
    /// [`MAX_EXIT_EVENTS`](crate::MAX_EXIT_EVENTS).
    pub async fn exit_to_tmds_with_events<F: FnMut(TrainingEvent)>(
        &mut self,
        record: &mut F,
    ) -> Result<(), ExitError<C::Error, P::Error>> {
        let mut io = AsyncIo {
            scdc: &mut self.scdc,
            phy: &mut self.phy,
            clock: &self.clock,
            delay: &mut self.delay,
            cancel: &self.cancel,
        };
        lts::exit_to_tmds(&mut io, record).await
    }

    /// Trains at a single rate: `train(&[rate], config)`.
    pub async fn train_at_rate(
        &mut self,
        rate: HdmiForumFrl,
        config: &TrainingConfig,
    ) -> Result<Done<C, P>, Error<C, P>> {
        self.train(&[rate], config).await
    }

    /// Trains over `rates` in order, stepping down when the sink requests it.
    ///
    /// The async counterpart to [`plumbob::FrlTrainer::train`], with the same outcomes and
    /// errors. Not cancel-safe: see [Cancellation](Self#cancellation).
    pub async fn train(
        &mut self,
        rates: &[HdmiForumFrl],
        config: &TrainingConfig,
    ) -> Result<Done<C, P>, Error<C, P>> {
        self.train_with_events(rates, config, &mut |_| {}).await
    }

    /// Like [`train_at_rate`](Self::train_at_rate), and also returns a [`TrainingTrace`]
    /// of the attempt, whatever its result.
    #[cfg(feature = "alloc")]
    pub async fn train_at_rate_traced(
        &mut self,
        rate: HdmiForumFrl,
        config: &TrainingConfig,
    ) -> Traced<C, P> {
        self.train_traced(&[rate], config).await
    }

    /// Like [`train`](Self::train), and also returns a [`TrainingTrace`] of the attempt.
    ///
    /// The trace is returned whatever the result, so an attempt that ended in a
    /// [`TrainingError`] can be explained as well.
    #[cfg(feature = "alloc")]
    pub async fn train_traced(
        &mut self,
        rates: &[HdmiForumFrl],
        config: &TrainingConfig,
    ) -> Traced<C, P> {
        let mut events = Vec::new();
        let result = self
            .train_with_events(rates, config, &mut |event| events.push(event))
            .await;
        (result, TrainingTrace::new(rates.to_vec(), *config, events))
    }

    /// Like [`train`](Self::train), calling `record` with each [`TrainingEvent`] as it
    /// occurs: the events `train_traced` (with `alloc`) collects, without an
    /// allocator. `record` is a plain callback; it is called between I/O operations, never
    /// while one is awaited.
    pub async fn train_with_events<F: FnMut(TrainingEvent)>(
        &mut self,
        rates: &[HdmiForumFrl],
        config: &TrainingConfig,
        record: &mut F,
    ) -> Result<Done<C, P>, Error<C, P>> {
        let mut io = AsyncIo {
            scdc: &mut self.scdc,
            phy: &mut self.phy,
            clock: &self.clock,
            delay: &mut self.delay,
            cancel: &self.cancel,
        };
        lts::run(&mut io, rates, config, record).await
    }
}

/// [`TrainingIo`] over the trainer's parts.
struct AsyncIo<'a, C, P, K, D, X> {
    scdc: &'a mut C,
    phy: &'a mut P,
    clock: &'a K,
    delay: &'a mut D,
    cancel: &'a X,
}

impl<C: ScdcClient, P: FrlPhy, K: Clock, D: Delay, X: Cancel> TrainingIo
    for AsyncIo<'_, C, P, K, D, X>
{
    type ScdcError = C::Error;
    type PhyError = P::Error;

    async fn read_flt_ready(&mut self) -> Result<bool, C::Error> {
        self.scdc.read_flt_ready().await
    }

    async fn read_update_flags(&mut self) -> Result<UpdateFlags, C::Error> {
        self.scdc.read_update_flags().await
    }

    async fn clear_update_flags(&mut self, flags: ClearableUpdateFlags) -> Result<(), C::Error> {
        self.scdc.clear_update_flags(flags).await
    }

    async fn read_ltp_requests(&mut self) -> Result<LtpRequests, C::Error> {
        self.scdc.read_ltp_requests().await
    }

    async fn read_source_test_config(&mut self) -> Result<SourceTestConfig, C::Error> {
        self.scdc.read_source_test_config().await
    }

    async fn write_config_0_defaults(&mut self) -> Result<(), C::Error> {
        self.scdc.write_config_0_defaults().await
    }

    async fn write_frl_config(&mut self, config: FrlConfig) -> Result<(), C::Error> {
        self.scdc.write_frl_config(config).await
    }

    async fn set_frl_rate(&mut self, rate: HdmiForumFrl) -> Result<(), P::Error> {
        self.phy.set_frl_rate(rate).await
    }

    async fn send_ltp(&mut self, patterns: LanePatterns) -> Result<(), P::Error> {
        self.phy.send_ltp(patterns).await
    }

    async fn set_frl_output(&mut self, output: FrlOutput) -> Result<(), P::Error> {
        self.phy.set_frl_output(output).await
    }

    async fn adjust_equalization(&mut self, params: EqParams) -> Result<(), P::Error> {
        self.phy.adjust_equalization(params).await
    }

    fn now(&self) -> Timestamp {
        self.clock.now()
    }

    async fn delay(&mut self, duration: Duration) {
        self.delay.delay(duration).await;
    }

    fn cancelled(&self) -> bool {
        self.cancel.is_cancelled()
    }
}

#[cfg(test)]
mod tests;
