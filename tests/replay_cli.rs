//! Integration tests for `replay-runtime`: integer 5/20 SMA crossover, warmup,
//! no-lookahead isolation, integer overflow, final `NoNextBar`, two-client
//! lockstep replay with stable retry keys, TOML configs, and CLI parsing
//! preserving existing ingestion/plot commands (`D-16`).

use std::collections::BTreeMap;
use std::path::Path;

use clap::Parser;

use rromes::{
    args::{CliArgs, MarketCommand},
    client::{ClientReply, RetryingClient},
    common::{DeterministicRng, MarketConfig, StrategyConfig},
    execution::{
        book::BookResult,
        command::{Command, MarketEvent, MarketEventBody, Quote, Request, Side},
        sessions::ApplyResponse,
    },
    market::{
        bar_adapter::{ClosedBar, NotSubmittedReason, OrderIntent, StrategyCallback},
        trace::TraceManifest,
    },
    replay::{ClusterSubmitter, LockstepReplayDriver, ReplayDriverError},
    strategy::{SmaCrossover, SmaSignal, StrategyError},
};

fn make_bar(idx: usize, close: i64) -> ClosedBar {
    let base_ts = (idx as i64 + 1) * 60_000_000_000;
    ClosedBar {
        open_ts_ns: base_ts,
        close_ts_ns: base_ts + 59_000_000_000,
        open: close,
        high: close + 100,
        low: close - 100,
        close,
        volume: 1_000,
    }
}

struct RecordingSubmitter {
    submissions: Vec<(u64, Vec<u8>)>,
    faults: Vec<ClientReply>,
}

impl RecordingSubmitter {
    fn new(faults: Vec<ClientReply>) -> Self {
        Self {
            submissions: Vec::new(),
            faults,
        }
    }
}

impl ClusterSubmitter for RecordingSubmitter {
    fn submit_bytes(&mut self, target_node: u64, request_bytes: Vec<u8>) -> ClientReply {
        self.submissions.push((target_node, request_bytes));
        if !self.faults.is_empty() {
            self.faults.remove(0)
        } else {
            ClientReply::Outcome(ApplyResponse {
                duplicate: false,
                outcome: Ok(BookResult { fills: Vec::new() }),
            })
        }
    }
}

#[test]
fn sma_crossover_warmup_no_lookahead_and_no_short_selling() {
    let cfg = StrategyConfig::from_toml_file(Path::new("config/strategy.toml"))
        .expect("parse config/strategy.toml");
    assert_eq!(
        (cfg.short_window, cfg.long_window, cfg.order_qty_lots),
        (5, 20, 10)
    );

    // Bars 0..19: flat/declining closes; bar 19 is the 20th bar (warmup completes).
    let mut prefix_bars: Vec<ClosedBar> = (0..19).map(|i| make_bar(i, 10_000)).collect();
    // Bar 19 stays flat (10_000) -> neutral, no intent.
    prefix_bars.push(make_bar(19, 10_000));
    // Bar 20 jumps to 12_000 -> bullish crossover (20 * 52_000 > 5 * 202_000).
    prefix_bars.push(make_bar(20, 12_000));

    let mut sma_a = SmaCrossover::from_config(&cfg).unwrap();
    let mut intents_a = Vec::new();
    for (i, bar) in prefix_bars.iter().enumerate() {
        let out = sma_a.on_bar_close(bar);
        if i < 19 {
            assert!(!sma_a.is_warmed_up(), "must not warm up before bar 20");
            assert!(out.is_empty(), "must not emit during warmup");
        }
        intents_a.push(out);
    }
    assert!(sma_a.is_warmed_up());
    assert_eq!(sma_a.last_signal(), Some(SmaSignal::Bullish));
    assert_eq!(
        intents_a[20],
        vec![OrderIntent {
            side: Side::Buy,
            quantity: 10
        }]
    );

    // No-lookahead check: append radically different future bars; prefix intents 0..21 are identical.
    let mut extended_bars = prefix_bars.clone();
    for i in 21..30 {
        extended_bars.push(make_bar(i, 1_000));
    }
    let mut sma_b = SmaCrossover::from_config(&cfg).unwrap();
    let mut intents_b = Vec::new();
    for bar in extended_bars.iter().take(21) {
        intents_b.push(sma_b.on_bar_close(bar));
    }
    assert_eq!(intents_a, intents_b);

    // Bearish signal when flat emits no short-sell order.
    let mut sma_flat = SmaCrossover::from_config(&cfg).unwrap();
    for i in 0..19 {
        assert!(sma_flat.on_bar_close(&make_bar(i, 10_000)).is_empty());
    }
    assert!(sma_flat.on_bar_close(&make_bar(19, 5_000)).is_empty());
    assert_eq!(sma_flat.last_signal(), Some(SmaSignal::Bearish));
    assert!(!sma_flat.in_position());
}

#[test]
fn sma_crossover_integer_overflow_fails_closed() {
    let mut sma = SmaCrossover::new(5, 20, 10).unwrap();
    for i in 0..19 {
        sma.evaluate_bar(&make_bar(i, i64::MAX / 2)).unwrap();
    }
    let err = sma.evaluate_bar(&make_bar(19, i64::MAX / 2)).unwrap_err();
    assert_eq!(err, StrategyError::ArithmeticOverflow);

    // StrategyCallback::on_bar_close must fail closed (empty intents, overflowed flag).
    let mut sma_cb = SmaCrossover::new(5, 20, 10).unwrap();
    for i in 0..20 {
        let intents = sma_cb.on_bar_close(&make_bar(i, i64::MAX / 2));
        assert!(intents.is_empty());
    }
    assert!(sma_cb.overflowed());
}

#[test]
fn lockstep_replay_final_no_next_bar_and_two_client_identities() {
    let market = MarketConfig::from_toml_file(Path::new("config/market.toml"))
        .expect("parse config/market.toml");
    let strategy_cfg = StrategyConfig::from_toml_file(Path::new("config/strategy.toml"))
        .expect("parse config/strategy.toml");

    // Duplicate client identity must be rejected.
    assert!(matches!(
        LockstepReplayDriver::new(1, 1, vec![1, 2, 3], Some(1), 42, 8),
        Err(ReplayDriverError::DuplicateClientIdentity(1))
    ));

    let mut bars: Vec<ClosedBar> = (0..20).map(|i| make_bar(i, 10_000)).collect();
    // Bar 20 (final bar) triggers a bullish crossover; BarReplay must mark it NoNextBar.
    bars.push(make_bar(20, 12_000));

    let mut driver = LockstepReplayDriver::new(
        market.market_publisher_id,
        strategy_cfg.strategy_client_id,
        vec![1, 2, 3],
        Some(1),
        42,
        8,
    )
    .unwrap();
    let strategy = SmaCrossover::from_config(&strategy_cfg).unwrap();
    let mut submitter = RecordingSubmitter::new(Vec::new());

    let (report, _strategy_out) = driver
        .run_bar_lockstep(&mut submitter, &market, &bars, strategy)
        .unwrap();

    // 21 bars * 2 market events (Open + Clear) = 42 market events; + 1 Genesis = 43 publisher requests.
    assert_eq!(report.market_events_applied, 42);
    assert_eq!(report.orders_applied, 0);
    assert_eq!(
        report.not_submitted,
        vec![(
            OrderIntent {
                side: Side::Buy,
                quantity: 10
            },
            NotSubmittedReason::NoNextBar
        )]
    );
    assert_eq!(driver.publisher().next_sequence(), 44);
    assert_eq!(driver.strategy_client().next_sequence(), 1);

    // Verify all 43 submissions came from publisher_id with contiguous sequences 1..=43.
    assert_eq!(submitter.submissions.len(), 43);
    for (idx, (_target, bytes)) in submitter.submissions.iter().enumerate() {
        let req = Request::decode(bytes).unwrap();
        assert_eq!(req.client_id, market.market_publisher_id);
        assert_eq!(req.request_sequence, (idx + 1) as u64);
    }
}

#[test]
fn lockstep_replay_stable_retry_keys_and_identical_bytes() {
    let market = MarketConfig::from_toml_file(Path::new("config/market.toml")).unwrap();
    let mut driver = LockstepReplayDriver::new(1, 2, vec![1, 2, 3], Some(1), 99, 10).unwrap();

    // Inject NotLeader, Retryable, and Timeout before definitive Outcome on attempt 4.
    let mut submitter = RecordingSubmitter::new(vec![
        ClientReply::NotLeader {
            leader_hint: Some(2),
        },
        ClientReply::Retryable,
        ClientReply::Timeout,
    ]);

    let resp = driver
        .submit_command(&mut submitter, true, Command::Genesis(market.to_genesis()))
        .unwrap();
    assert!(resp.outcome.is_ok());

    // All 4 attempts must carry the exact same canonical Request bytes and (client_id=1, seq=1).
    assert_eq!(submitter.submissions.len(), 4);
    assert_eq!(submitter.submissions[0].0, 1);
    assert_eq!(submitter.submissions[1].0, 2); // redirected via leader_hint
    for pair in submitter.submissions.windows(2) {
        assert_eq!(
            pair[0].1, pair[1].1,
            "retry mutated canonical request bytes!"
        );
    }
    let decoded = Request::decode(&submitter.submissions[0].1).unwrap();
    assert_eq!((decoded.client_id, decoded.request_sequence), (1, 1));
    assert_eq!(driver.publisher().next_sequence(), 2);

    // Also verify run_verified_trace replays normalized payloads verbatim via prepare_encoded_request.
    let events = vec![
        MarketEvent {
            trace_seq: 1,
            event_ts_ns: 1_000,
            body: MarketEventBody::Quote(Quote {
                bid_px: 9_900,
                bid_qty: 10,
                ask_px: 10_100,
                ask_qty: 10,
            }),
        },
        MarketEvent {
            trace_seq: 2,
            event_ts_ns: 2_000,
            body: MarketEventBody::Quote(Quote {
                bid_px: 9_950,
                bid_qty: 10,
                ask_px: 10_150,
                ask_qty: 10,
            }),
        },
    ];
    let manifest = TraceManifest {
        manifest_version: "1.0.0".to_string(),
        trace_id: "test-trace".to_string(),
        source: "unit".to_string(),
        symbol: "SPY".to_string(),
        scale_exponent: -4,
        start_time: "1970-01-01T00:00:00Z".to_string(),
        end_time: "1970-01-01T00:01:00Z".to_string(),
        event_count: 0,
        sha256: String::new(),
        generated_at: "2026-01-01T00:02:00Z".to_string(),
        bar: None,
        publisher_id: 1,
    };
    let (built_manifest, jsonl) = manifest.build(&events).unwrap();
    let verified = built_manifest.verify(&jsonl).unwrap();

    let mut trace_driver = LockstepReplayDriver::new(1, 2, vec![1, 2, 3], Some(1), 7, 5).unwrap();
    let mut trace_submitter = RecordingSubmitter::new(vec![ClientReply::Timeout]);
    let trace_report = trace_driver
        .run_verified_trace(&mut trace_submitter, market.to_genesis(), &verified)
        .unwrap();
    assert_eq!(trace_report.payloads_applied, 2);
    // Genesis retried once (2 attempts) + 2 trace payloads (1 attempt each) = 4 submissions.
    assert_eq!(trace_submitter.submissions.len(), 4);
    assert_eq!(trace_submitter.submissions[2].1, verified.payloads()[0]);
    assert_eq!(trace_submitter.submissions[3].1, verified.payloads()[1]);

    // Sanity check RetryingClient::new directly with DeterministicRng.
    let mut rc = RetryingClient::new(1, vec![1, 2, 3], None).unwrap();
    let _ = rc.prepare_encoded_request(vec![1, 2, 3]).unwrap();
    assert_eq!(rc.pending_bytes(), Some(&[1u8, 2, 3][..]));
    let mut rng = DeterministicRng::new(1);
    let _ = rc.on_reply(ClientReply::Retryable, &mut rng);
}

#[test]
fn market_strategy_toml_configs_and_cli_regression_fixtures() {
    let market = MarketConfig::from_toml_file(Path::new("config/market.toml")).unwrap();
    assert_eq!(market.symbol, "SPY");
    assert_eq!(market.price_scale_exp, -4);
    assert_eq!(market.initial_accounts.len(), 2);

    let strategy = StrategyConfig::from_toml_file(Path::new("config/strategy.toml")).unwrap();
    assert_eq!(strategy.short_window, 5);
    assert_eq!(strategy.long_window, 20);
    assert!(!strategy.allow_short);

    // Invalid configs must fail closed.
    let bad_market = std::fs::read_to_string("config/market.toml")
        .unwrap()
        .replace("price_scale_exp = -4", "price_scale_exp = -2");
    assert!(MarketConfig::from_toml_str(&bad_market).is_err());

    let bad_strategy = std::fs::read_to_string("config/strategy.toml")
        .unwrap()
        .replace("allow_short = false", "allow_short = true");
    assert!(StrategyConfig::from_toml_str(&bad_strategy).is_err());

    // Existing ingestion/plot CLI commands continue to parse cleanly (D-16).
    let list = CliArgs::try_parse_from(["rromes", "list"]).unwrap();
    assert!(matches!(list.command, MarketCommand::List));

    let bars = CliArgs::try_parse_from(["rromes", "bars", "--symbols", "SPY"]).unwrap();
    assert!(matches!(bars.command, MarketCommand::Bars { .. }));

    let quotes = CliArgs::try_parse_from(["rromes", "quotes", "--symbols", "SPY"]).unwrap();
    assert!(matches!(quotes.command, MarketCommand::Quotes { .. }));

    let trades = CliArgs::try_parse_from(["rromes", "trades", "--symbols", "SPY"]).unwrap();
    assert!(matches!(trades.command, MarketCommand::Trades { .. }));

    let plot =
        CliArgs::try_parse_from(["rromes", "plot", "--symbol", "SPY", "--data-type", "bars"])
            .unwrap();
    assert!(matches!(plot.command, MarketCommand::Plot { .. }));

    // New cluster CLI commands (node, replay, inspect).
    let node =
        CliArgs::try_parse_from(["rromes", "node", "--node-id", "1", "--init-fresh"]).unwrap();
    assert!(matches!(
        node.command,
        MarketCommand::Node {
            node_id: 1,
            init_fresh: true,
            ..
        }
    ));

    let replay = CliArgs::try_parse_from(["rromes", "replay"]).unwrap();
    assert!(matches!(replay.command, MarketCommand::Replay { .. }));

    let inspect =
        CliArgs::try_parse_from(["rromes", "inspect", "--node-id", "2", "--count", "10"]).unwrap();
    assert!(matches!(
        inspect.command,
        MarketCommand::Inspect {
            node_id: 2,
            count: 10,
            ..
        }
    ));
    let _ = BTreeMap::<u64, u64>::new();
}
