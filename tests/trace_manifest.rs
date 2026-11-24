use rromes::execution::command::{
    Command, MarketEvent, MarketEventBody, Request, SCHEMA_VERSION, Trade,
};
use rromes::market::trace::TraceManifest;
fn fixture() -> (TraceManifest, Vec<MarketEvent>) {
    let m = TraceManifest {
        manifest_version: "1.0.0".into(),
        trace_id: "x".into(),
        source: "test".into(),
        symbol: "SPY".into(),
        scale_exponent: -4,
        start_time: "1970-01-01T00:00:00Z".into(),
        end_time: "1970-01-02T00:00:00Z".into(),
        event_count: 0,
        sha256: String::new(),
        generated_at: "1970-01-01T00:00:00Z".into(),
        publisher_id: 42,
        bar: None,
    };
    let e = MarketEvent {
        trace_seq: 1,
        event_ts_ns: 1,
        body: MarketEventBody::Trade(Trade {
            px: 4709605,
            qty: 2,
        }),
    };
    (m, vec![e])
}
#[test]
fn identical_input_produces_identical_trace_and_hash() {
    let (m, e) = fixture();
    let a = m.clone().build(&e).unwrap();
    let b = m.build(&e).unwrap();
    assert_eq!(a, b);
    assert_eq!(a.0.verify(&a.1).unwrap().payloads().len(), 1);
}
#[test]
fn payload_equals_canonical_request() {
    let (m, e) = fixture();
    let (m, bytes) = m.build(&e).unwrap();
    let verified = m.verify(&bytes).unwrap();
    let request = Request::new(SCHEMA_VERSION, 42, 1, Command::MarketEvent(e[0].clone())).unwrap();
    assert_eq!(verified.payloads()[0], request.encode());
}
#[test]
fn mutation_and_truncation_are_rejected_before_replay() {
    let (m, e) = fixture();
    let (m, bytes) = m.build(&e).unwrap();
    let mut changed = bytes.clone();
    changed[2] ^= 1;
    assert!(m.verify(&changed).is_err());
    assert!(m.verify(&bytes[..bytes.len() - 1]).is_err());
    let mut wrong = m.clone();
    wrong.event_count += 1;
    assert!(wrong.verify(&bytes).is_err());
}
#[test]
fn publication_refuses_overwrite_and_verifies_before_replay() {
    let (m, e) = fixture();
    let (m, bytes) = m.build(&e).unwrap();
    let root = std::env::temp_dir().join(format!("rromes-trace-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    rromes::market::trace::publish(&root, &m, &bytes).unwrap();
    let (_, verified) = rromes::market::trace::load_published(&root).unwrap();
    assert_eq!(verified.payloads().len(), 1);
    assert!(rromes::market::trace::publish(&root, &m, &bytes).is_err());
    std::fs::write(root.join("trace.jsonl"), b"broken").unwrap();
    assert!(rromes::market::trace::load_published(&root).is_err());
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn sequence_must_start_at_one_and_have_no_gaps() {
    let (m, e) = fixture();
    let mut starts_late = e[0].clone();
    starts_late.trace_seq = 41;
    assert!(m.clone().build(&[starts_late]).is_err());
    let mut skipped = e[0].clone();
    skipped.trace_seq = 3;
    assert!(m.clone().build(&[e[0].clone(), skipped]).is_err());
    let mut second = e[0].clone();
    second.trace_seq = 2;
    assert!(m.build(&[e[0].clone(), second]).is_ok());
}

#[test]
fn verification_rejects_forged_gap_with_recomputed_hash() {
    use sha2::{Digest, Sha256};
    let (m, mut events) = fixture();
    events[0].trace_seq = 2;
    let request = Request::new(
        SCHEMA_VERSION,
        42,
        2,
        Command::MarketEvent(events[0].clone()),
    )
    .unwrap();
    let mut bytes = serde_json::to_vec(&rromes::market::trace::TraceRecord {
        request_bytes: request.encode(),
    })
    .unwrap();
    bytes.push(b'\n');
    let mut forged = m;
    forged.event_count = 1;
    forged.sha256 = Sha256::digest(&bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    assert!(forged.verify(&bytes).is_err());
    events[0].trace_seq = (i64::MAX as u64) + 1;
    assert!(forged.build(&events).is_err());
}

#[test]
fn bar_metadata_survives_publication_and_invalid_metadata_fails() {
    use rromes::market::bar_adapter::{BarParameters, BarTraceMetadata};
    let (mut manifest, events) = fixture();
    let metadata = BarTraceMetadata::new(BarParameters {
        half_spread: 5,
        size: 3,
        collar: 10,
    })
    .unwrap();
    manifest.bar = Some(metadata);
    let (manifest, bytes) = manifest.build(&events).unwrap();
    let root = std::env::temp_dir().join(format!("rromes-trace-bar-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    rromes::market::trace::publish(&root, &manifest, &bytes).unwrap();
    let (loaded, _) = rromes::market::trace::load_published(&root).unwrap();
    assert_eq!(loaded.bar, Some(metadata));
    std::fs::remove_dir_all(root).unwrap();
    let mut invalid = loaded;
    invalid.bar.as_mut().unwrap().version = 2;
    assert!(invalid.verify(&bytes).is_err());
}
