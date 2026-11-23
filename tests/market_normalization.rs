//! Exact source-text and stable-order adversarial normalization fixtures.

use rromes::common::CommandError;
use rromes::execution::command::{Command, MarketEventBody, Request, SCHEMA_VERSION};
use rromes::market::normalize::{
    DecimalError, NormalizationError, RawMarketBody, RawMarketRecord, normalize_records,
    parse_price_ticks, parse_quantity_lots, parse_timestamp_ns,
};

fn trade<'a>(timestamp: &'a str, px: &'a str, qty: &'a str) -> RawMarketRecord<'a> {
    RawMarketRecord {
        timestamp,
        body: RawMarketBody::Trade { px, qty },
    }
}

#[test]
fn required_decimal_470_9605_maps_to_exact_ticks() {
    assert_eq!(parse_price_ticks("470.9605"), Ok(4_709_605));
}

#[test]
fn required_large_decimal_preserves_all_source_digits() {
    assert_eq!(parse_price_ticks("9007199.2547"), Ok(90_071_992_547));
}

#[test]
fn required_sub_tick_decimal_is_rejected_without_rounding() {
    assert_eq!(
        parse_price_ticks("471.001212"),
        Err(DecimalError::Unrepresentable)
    );
    assert_eq!(
        parse_price_ticks("0.00001"),
        Err(DecimalError::Unrepresentable)
    );
    assert_eq!(
        parse_quantity_lots("1.5"),
        Err(DecimalError::Unrepresentable)
    );
}

#[test]
fn exact_exponents_and_trailing_zeroes_do_not_overflow_intermediates() {
    for (text, ticks) in [
        ("4.709605e2", 4_709_605),
        ("4709605e-4", 4_709_605),
        ("470.960500000000000000000", 4_709_605),
        ("100000000000000000000000000000000000000e-38", 10_000),
        ("0.0001000", 1),
        ("0", 0),
        ("-0.0000", 0),
    ] {
        assert_eq!(parse_price_ticks(text), Ok(ticks), "{text}");
    }
    assert_eq!(parse_quantity_lots("123.000e+2"), Ok(12_300));
    assert_eq!(parse_quantity_lots("1000e-3"), Ok(1));
}

#[test]
fn integer_limits_and_overflow_are_checked() {
    assert_eq!(parse_price_ticks("922337203685477.5807"), Ok(i64::MAX));
    assert_eq!(
        parse_price_ticks("922337203685477.5808"),
        Err(DecimalError::Overflow)
    );
    assert_eq!(
        parse_price_ticks("9223372036854775807"),
        Err(DecimalError::Overflow)
    );
    assert_eq!(parse_quantity_lots("9223372036854775807"), Ok(i64::MAX));
    assert_eq!(
        parse_quantity_lots("9223372036854775808"),
        Err(DecimalError::Overflow)
    );
    assert_eq!(
        parse_quantity_lots("18446744073709551616"),
        Err(DecimalError::Overflow)
    );
}

#[test]
fn malformed_nonfinite_and_negative_decimal_tokens_are_rejected() {
    for text in [
        "",
        " ",
        " 1",
        "1 ",
        "+1",
        ".1",
        "1.",
        "01",
        "00.1",
        "1e",
        "1e+",
        "1e-",
        "1e1.0",
        "--1",
        "NaN",
        "Infinity",
        "-Infinity",
        "null",
        "\"1.2\"",
        "1,2",
        "１２",
    ] {
        assert_eq!(
            parse_price_ticks(text),
            Err(DecimalError::Invalid),
            "{text}"
        );
        assert_eq!(
            parse_quantity_lots(text),
            Err(DecimalError::Invalid),
            "{text}"
        );
    }
    assert_eq!(parse_price_ticks("-0.01"), Err(DecimalError::Negative));
    assert_eq!(parse_quantity_lots("-1"), Err(DecimalError::Negative));
}

#[test]
fn extreme_exponents_have_exact_bounded_classification() {
    let exponent = "9".repeat(10_000);
    assert_eq!(
        parse_price_ticks(&format!("1e{exponent}")),
        Err(DecimalError::Overflow)
    );
    assert_eq!(
        parse_price_ticks(&format!("1e-{exponent}")),
        Err(DecimalError::Unrepresentable)
    );
    assert_eq!(parse_price_ticks(&format!("0e{exponent}")), Ok(0));
    assert_eq!(parse_quantity_lots(&format!("0e-{exponent}")), Ok(0));
}

#[test]
fn timestamps_normalize_offsets_and_preserve_nanoseconds() {
    assert_eq!(parse_timestamp_ns("1970-01-01T00:00:00Z"), Ok(0));
    assert_eq!(parse_timestamp_ns("1970-01-01T01:00:00+01:00"), Ok(0));
    assert_eq!(parse_timestamp_ns("1969-12-31T19:00:00-05:00"), Ok(0));
    assert_eq!(parse_timestamp_ns("1970-01-01T00:00:00.000000001Z"), Ok(1));
    assert_eq!(parse_timestamp_ns("1969-12-31T23:59:59.999999999Z"), Ok(-1));
    assert_eq!(
        parse_timestamp_ns("1970-01-01T00:00:00.123456789000Z"),
        Ok(123_456_789)
    );
}

#[test]
fn malformed_timestamps_and_sub_nanosecond_precision_are_rejected() {
    for timestamp in [
        "",
        "not-a-time",
        "2024-02-30T00:00:00Z",
        "2024-01-01",
        "2024-01-01T00:00:00",
        "2024-01-01 00:00:00Z",
        "2024-01-01T00:00:00+25:00",
        "2024-01-01T00:00:00Zjunk",
        "2024-01-01T00:00:00Z ",
        "2016-12-31T23:59:60Z",
    ] {
        assert_eq!(
            parse_timestamp_ns(timestamp),
            Err(NormalizationError::InvalidTimestamp),
            "{timestamp}"
        );
    }
    assert_eq!(
        parse_timestamp_ns("1970-01-01T00:00:00.1234567891Z"),
        Err(NormalizationError::TimestampPrecision)
    );
    assert_eq!(
        parse_timestamp_ns("1970-01-01T00:00:00.0000000000001Z"),
        Err(NormalizationError::TimestampPrecision)
    );
}

#[test]
fn timestamp_signed_nanosecond_bounds_are_checked() {
    assert_eq!(
        parse_timestamp_ns("2262-04-11T23:47:16.854775807Z"),
        Ok(i64::MAX)
    );
    assert_eq!(
        parse_timestamp_ns("1677-09-21T00:12:43.145224192Z"),
        Ok(i64::MIN)
    );
    for timestamp in [
        "2262-04-11T23:47:16.854775808Z",
        "1677-09-21T00:12:43.145224191Z",
        "9999-12-31T23:59:59Z",
    ] {
        assert_eq!(
            parse_timestamp_ns(timestamp),
            Err(NormalizationError::TimestampOverflow)
        );
    }
}

#[test]
fn stable_source_order_preserves_ties_regressions_and_mixed_kinds() {
    let records = [
        trade("1970-01-01T00:00:01Z", "470.9605", "1"),
        RawMarketRecord {
            timestamp: "1970-01-01T01:00:01+01:00",
            body: RawMarketBody::Quote {
                bid_px: "470.9605",
                bid_qty: "2",
                ask_px: "471.0000",
                ask_qty: "3",
            },
        },
        trade("1970-01-01T00:00:01Z", "9007199.2547", "4"),
        trade("1970-01-01T00:00:00Z", "1", "5"),
    ];
    let events = normalize_records(&records, 41).unwrap();
    assert_eq!(
        events.iter().map(|e| e.trace_seq).collect::<Vec<_>>(),
        [41, 42, 43, 44]
    );
    assert_eq!(
        events.iter().map(|e| e.event_ts_ns).collect::<Vec<_>>(),
        [1_000_000_000, 1_000_000_000, 1_000_000_000, 0]
    );
    assert!(matches!(events[0].body, MarketEventBody::Trade(t) if t.px == 4_709_605 && t.qty == 1));
    assert!(
        matches!(events[1].body, MarketEventBody::Quote(q) if q.bid_qty == 2 && q.ask_qty == 3)
    );
    assert!(
        matches!(events[2].body, MarketEventBody::Trade(t) if t.px == 90_071_992_547 && t.qty == 4)
    );
    assert_eq!(normalize_records(&records, 41).unwrap(), events);
    for event in events {
        let request = Request::new(
            SCHEMA_VERSION,
            99,
            event.trace_seq,
            Command::MarketEvent(event),
        )
        .unwrap();
        assert_eq!(Request::decode(&request.encode()).unwrap(), request);
    }
}

#[test]
fn absent_quote_sides_and_stateless_domain_validation_are_preserved() {
    let clear = RawMarketRecord {
        timestamp: "1970-01-01T00:00:00Z",
        body: RawMarketBody::Quote {
            bid_px: "0",
            bid_qty: "0",
            ask_px: "0",
            ask_qty: "0",
        },
    };
    assert!(normalize_records(&[clear], 1).is_ok());
    let crossed = RawMarketRecord {
        body: RawMarketBody::Quote {
            bid_px: "2",
            bid_qty: "1",
            ask_px: "1",
            ask_qty: "1",
        },
        ..clear
    };
    assert!(matches!(
        normalize_records(&[crossed], 1),
        Err(NormalizationError::Domain(
            CommandError::CrossedQuote { .. }
        ))
    ));
    assert!(matches!(
        normalize_records(&[trade(clear.timestamp, "0", "1")], 1),
        Err(NormalizationError::Domain(CommandError::NonPositivePrice(
            0
        )))
    ));
    assert!(normalize_records(&[trade(clear.timestamp, "0", "0")], 1).is_ok());
}

#[test]
fn sequence_bounds_and_invalid_record_abort_the_batch() {
    let records = [trade("1970-01-01T00:00:00Z", "1", "1"); 2];
    assert_eq!(
        normalize_records(&records, 0),
        Err(NormalizationError::InvalidSequence)
    );
    assert_eq!(
        normalize_records(&records, u64::MAX),
        Err(NormalizationError::SequenceOverflow)
    );
    assert_eq!(
        normalize_records(&records[..1], u64::MAX).unwrap()[0].trace_seq,
        u64::MAX
    );
    assert_eq!(normalize_records(&[], 1).unwrap(), []);
    let bad = [records[0], trade(records[0].timestamp, "471.001212", "1")];
    assert_eq!(
        normalize_records(&bad, 1),
        Err(NormalizationError::Decimal(DecimalError::Unrepresentable))
    );
}
