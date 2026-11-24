//! Bar replay information-boundary and deterministic scheduling fixtures.
use rromes::execution::command::{MarketEventBody, Side};
use rromes::market::bar_adapter::{
    BarParameters, ClosedBar, IntentDisposition, NotSubmittedReason, OrderIntent, StrategyCallback,
};
use rromes::market::replay::{BarReplay, ReplayAction};

#[derive(Default)]
struct Recorder {
    observed: Vec<ClosedBar>,
}
impl StrategyCallback for Recorder {
    fn on_bar_close(&mut self, bar: &ClosedBar) -> Vec<OrderIntent> {
        self.observed.push(*bar);
        vec![OrderIntent {
            side: Side::Buy,
            quantity: 3,
        }]
    }
}
fn bar(open: i64, close: i64, time: i64) -> ClosedBar {
    ClosedBar {
        open_ts_ns: time,
        close_ts_ns: time + 1,
        open,
        high: open.max(close) + 10,
        low: open.min(close) - 10,
        close,
        volume: 10,
    }
}
fn params() -> BarParameters {
    BarParameters {
        half_spread: 2,
        size: 7,
        collar: 5,
    }
}

#[test]
fn opening_clear_and_callback_precede_next_open() {
    let bars = [bar(100, 110, 0), bar(500, 510, 2)];
    let mut replay = BarReplay::new(&bars, params(), Recorder::default(), 1).unwrap();
    assert_eq!(replay.parameters(), params());
    let Some(ReplayAction::Market(open)) = replay.next_action().unwrap() else {
        panic!()
    };
    assert_eq!(open.trace_seq, 1);
    assert!(
        matches!(open.body, MarketEventBody::Quote(q) if (q.bid_px,q.ask_px,q.bid_qty,q.ask_qty)==(98,102,7,7))
    );
    let Some(ReplayAction::Market(clear)) = replay.next_action().unwrap() else {
        panic!()
    };
    assert_eq!(clear.trace_seq, 2);
    assert!(matches!(clear.body, MarketEventBody::Quote(q) if (q.bid_qty,q.ask_qty)==(0,0)));
    let Some(ReplayAction::Decision(intents)) = replay.next_action().unwrap() else {
        panic!()
    };
    assert!(
        matches!(&intents[..], [IntentDisposition::Submit(order)] if order.limit_px == 115 && order.qty==3)
    );
    let Some(ReplayAction::Market(next)) = replay.next_action().unwrap() else {
        panic!()
    };
    assert!(matches!(next.body, MarketEventBody::Quote(q) if q.bid_px == 498));
    replay.next_action().unwrap();
    let Some(ReplayAction::Decision(final_intents)) = replay.next_action().unwrap() else {
        panic!()
    };
    assert!(matches!(
        &final_intents[..],
        [IntentDisposition::NotSubmitted {
            reason: NotSubmittedReason::NoNextBar,
            ..
        }]
    ));
    assert_eq!(replay.next_action().unwrap(), None);
    assert_eq!(replay.into_strategy().observed, bars);
}

#[test]
fn collar_spread_and_size_are_explicit_and_integer_only() {
    let mut cfg = params();
    cfg.half_spread = 6;
    cfg.size = 9;
    cfg.collar = 8;
    let b = bar(100, 110, 0);
    assert!(
        matches!(cfg.opening_quote(&b).unwrap(), MarketEventBody::Quote(q) if (q.bid_px,q.ask_px,q.bid_qty,q.ask_qty)==(94,106,9,9))
    );
    let intents = vec![
        OrderIntent {
            side: Side::Buy,
            quantity: 1,
        },
        OrderIntent {
            side: Side::Sell,
            quantity: 2,
        },
    ];
    let decisions = cfg.decide(&b, intents, true).unwrap();
    assert!(
        matches!(&decisions[..], [IntentDisposition::Submit(buy),IntentDisposition::Submit(sell)] if buy.limit_px == 118 && sell.limit_px == 102)
    );
}

#[test]
fn final_close_intent_is_not_submitted() {
    let bars = [bar(100, 110, 0)];
    let mut replay = BarReplay::new(&bars, params(), Recorder::default(), 1).unwrap();
    replay.next_action().unwrap();
    replay.next_action().unwrap();
    assert!(
        matches!(replay.next_action().unwrap(), Some(ReplayAction::Decision(v)) if matches!(&v[..],[IntentDisposition::NotSubmitted {reason:NotSubmittedReason::NoNextBar,..}]))
    );
}

#[test]
fn invalid_parameters_bars_and_sequence_overflow_are_rejected() {
    use rromes::market::bar_adapter::BarError;
    let bars = [bar(100, 110, 0)];
    assert!(matches!(
        BarReplay::new(
            &bars,
            BarParameters {
                half_spread: 0,
                ..params()
            },
            Recorder::default(),
            1
        ),
        Err(BarError::InvalidParameters)
    ));
    assert!(matches!(
        BarReplay::new(&bars, params(), Recorder::default(), u64::MAX),
        Err(BarError::Overflow)
    ));
    assert!(matches!(
        BarReplay::new(&[bar(1, 2, 0)], params(), Recorder::default(), 1),
        Err(BarError::InvalidBar)
    ));
}

#[test]
fn replay_events_build_and_verify_as_canonical_trace() {
    use rromes::market::bar_adapter::BarTraceMetadata;
    use rromes::market::trace::TraceManifest;
    let bars = [bar(100, 110, 0), bar(200, 210, 2)];
    let mut replay = BarReplay::new(&bars, params(), Recorder::default(), 1).unwrap();
    let mut events = Vec::new();
    while let Some(action) = replay.next_action().unwrap() {
        if let ReplayAction::Market(event) = action {
            events.push(event);
        }
    }
    let manifest = TraceManifest {
        manifest_version: "1.0.0".into(),
        trace_id: "bar".into(),
        source: "test".into(),
        symbol: "SPY".into(),
        scale_exponent: -4,
        start_time: "1970-01-01T00:00:00Z".into(),
        end_time: "1970-01-02T00:00:00Z".into(),
        event_count: 0,
        sha256: String::new(),
        generated_at: "1970-01-01T00:00:00Z".into(),
        publisher_id: 42,
        bar: Some(BarTraceMetadata::new(params()).unwrap()),
    };
    let (manifest, bytes) = replay.build_manifest(manifest, &events).unwrap();
    assert_eq!(manifest.verify(&bytes).unwrap().payloads().len(), 4);
    assert_eq!(manifest.bar.unwrap().parameters, params());
    let mut wrong = events.clone();
    wrong[0].body = wrong[1].body;
    assert!(replay.build_manifest(manifest, &wrong).is_err());
    assert!(BarReplay::new(&bars, params(), Recorder::default(), 2).is_err());
}
