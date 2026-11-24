//! Pure bar reveal schedule. Submission and application belong to an outer driver.

use super::bar_adapter::{
    BarError, BarParameters, BarTraceMetadata, ClosedBar, IntentDisposition, StrategyCallback,
    clear_quote,
};
use super::trace::{TraceError, TraceManifest};
use crate::execution::command::{MAX_REQUEST_SEQUENCE, MarketEvent};

/// One scheduled action; each is returned only after the previous call completes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReplayAction {
    /// Opening synthetic quote or subsequent liquidity clear.
    Market(MarketEvent),
    /// Closed-bar callback results; submission belongs to the outer driver.
    Decision(Vec<IntentDisposition>),
}

/// Sequential, synchronous reveal scheduler. The caller must process each action
/// fully before requesting the next. In particular it must apply the opening and
/// clear events before requesting the callback decision, and handle all decision
/// outcomes before requesting the next opening quote.
pub struct BarReplay<'a, S> {
    bars: &'a [ClosedBar],
    params: BarParameters,
    strategy: S,
    index: usize,
    phase: Phase,
    next_seq: u64,
}

#[derive(Clone, Copy)]
enum Phase {
    Open,
    Clear,
    Decision,
    Done,
}

impl<'a, S: StrategyCallback> BarReplay<'a, S> {
    /// Create a fresh trace schedule with explicit parameters and first sequence 1.
    pub fn new(
        bars: &'a [ClosedBar],
        params: BarParameters,
        strategy: S,
        first_seq: u64,
    ) -> Result<Self, BarError> {
        params.validate()?;
        if first_seq > MAX_REQUEST_SEQUENCE {
            return Err(BarError::Overflow);
        }
        if first_seq != 1 {
            return Err(BarError::InvalidParameters);
        }
        // Validate all bars before any output so malformed future data cannot
        // interrupt a partially generated run. No strategy is given this slice.
        for bar in bars {
            params.opening_quote(bar)?;
        }
        let count = u64::try_from(bars.len())
            .map_err(|_| BarError::Overflow)?
            .checked_mul(2)
            .ok_or(BarError::Overflow)?;
        if count > 0 {
            let last = first_seq.checked_add(count - 1).ok_or(BarError::Overflow)?;
            if last > MAX_REQUEST_SEQUENCE {
                return Err(BarError::Overflow);
            }
        }
        Ok(Self {
            bars,
            params,
            strategy,
            index: 0,
            phase: if bars.is_empty() {
                Phase::Done
            } else {
                Phase::Open
            },
            next_seq: first_seq,
        })
    }

    /// Frozen run metadata for the manifest-producing caller.
    pub fn parameters(&self) -> BarParameters {
        self.params
    }

    /// Build a bar trace with metadata bound to this scheduler and its bars.
    ///
    /// Each opening and clear event must exactly match the scheduler's inputs;
    /// the generic trace builder remains available for non-bar market traces.
    pub fn build_manifest(
        &self,
        mut manifest: TraceManifest,
        events: &[MarketEvent],
    ) -> Result<(TraceManifest, Vec<u8>), TraceError> {
        let expected = self
            .bars
            .len()
            .checked_mul(2)
            .ok_or(TraceError::Integrity)?;
        if events.len() != expected {
            return Err(TraceError::Integrity);
        }
        for (bar, pair) in self.bars.iter().zip(events.as_chunks::<2>().0) {
            let opening = self
                .params
                .opening_quote(bar)
                .map_err(|_| TraceError::Integrity)?;
            if pair[0].body != opening
                || pair[0].event_ts_ns != bar.open_ts_ns
                || pair[1].body != clear_quote()
                || pair[1].event_ts_ns != bar.close_ts_ns
            {
                return Err(TraceError::Integrity);
            }
        }
        manifest.bar = Some(BarTraceMetadata::new(self.params).map_err(|_| TraceError::Integrity)?);
        manifest.build(events)
    }

    /// Expose the strategy after the run, e.g. to inspect recorded observations.
    pub fn into_strategy(self) -> S {
        self.strategy
    }

    /// Advance by one action, invoking the callback only after the clear action.
    pub fn next_action(&mut self) -> Result<Option<ReplayAction>, BarError> {
        let bar = match self.bars.get(self.index) {
            Some(bar) => bar,
            None => return Ok(None),
        };
        match self.phase {
            Phase::Open => {
                let event = MarketEvent {
                    trace_seq: self.next_seq,
                    event_ts_ns: bar.open_ts_ns,
                    body: self.params.opening_quote(bar)?,
                };
                self.next_seq = self.next_seq.checked_add(1).ok_or(BarError::Overflow)?;
                self.phase = Phase::Clear;
                Ok(Some(ReplayAction::Market(event)))
            }
            Phase::Clear => {
                let event = MarketEvent {
                    trace_seq: self.next_seq,
                    event_ts_ns: bar.close_ts_ns,
                    body: clear_quote(),
                };
                if self.index + 1 < self.bars.len() {
                    self.next_seq = self.next_seq.checked_add(1).ok_or(BarError::Overflow)?;
                }
                self.phase = Phase::Decision;
                Ok(Some(ReplayAction::Market(event)))
            }
            Phase::Decision => {
                let intents = self.strategy.on_bar_close(bar);
                // A rejected decision halts this scheduler rather than invoking the
                // callback twice and duplicating its strategy-side effects.
                self.phase = Phase::Done;
                let decision =
                    self.params
                        .decide(bar, intents, self.index + 1 < self.bars.len())?;
                self.index += 1;
                self.phase = if self.index < self.bars.len() {
                    Phase::Open
                } else {
                    Phase::Done
                };
                Ok(Some(ReplayAction::Decision(decision)))
            }
            Phase::Done => Ok(None),
        }
    }
}
