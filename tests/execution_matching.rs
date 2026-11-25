//! Hand-calculated matching traces and adversarial transition checks.
use rromes::execution::book::{Book, BookError, OrderStatus};
use rromes::execution::command::{Quote, Side, SubmitOrder, Trade};
use serde_json::Value;

fn order(side: Side, price: i64, qty: i64) -> SubmitOrder {
    SubmitOrder {
        side,
        limit_px: price,
        qty,
    }
}

#[test]
fn hand_calculated_golden_price_priority_and_remainder() {
    let fixture: Value =
        serde_json::from_str(include_str!("fixtures/golden/matching.json")).unwrap();
    for case in ["priority", "fifo"] {
        let fixture = &fixture[case];
        let mut book = Book::new(99);
        let mut fills = Vec::new();
        for input in fixture["inputs"].as_array().unwrap() {
            let side = if input["side"] == "buy" {
                Side::Buy
            } else {
                Side::Sell
            };
            fills.extend(
                book.submit(
                    input["index"].as_u64().unwrap(),
                    input["account"].as_u64().unwrap(),
                    order(
                        side,
                        input["price"].as_i64().unwrap(),
                        input["quantity"].as_i64().unwrap(),
                    ),
                )
                .unwrap()
                .fills,
            );
        }
        let expected = fixture["fills"].as_array().unwrap();
        assert_eq!(fills.len(), expected.len());
        for (fill, value) in fills.iter().zip(expected) {
            assert_eq!(
                (
                    fill.index,
                    u64::from(fill.ordinal),
                    fill.buy_order.log_index,
                    fill.sell_order.log_index,
                    fill.px,
                    fill.qty
                ),
                (
                    value["index"].as_u64().unwrap(),
                    value["ordinal"].as_u64().unwrap(),
                    value["buy_index"].as_u64().unwrap(),
                    value["sell_index"].as_u64().unwrap(),
                    value["price"].as_i64().unwrap(),
                    value["quantity"].as_i64().unwrap()
                )
            );
        }
        assert_eq!(
            book.orders().count(),
            fixture["orders"].as_array().unwrap().len()
        );
        for (actual, expected) in book.orders().zip(fixture["orders"].as_array().unwrap()) {
            assert_eq!(actual.id.log_index, expected["index"].as_u64().unwrap());
            assert_eq!(actual.remaining, expected["remaining"].as_i64().unwrap());
            assert_eq!(
                format!("{:?}", actual.status),
                expected["status"].as_str().unwrap()
            );
        }
        assert_eq!(
            book.resting(Side::Sell)
                .iter()
                .map(|x| x.id.log_index)
                .collect::<Vec<_>>(),
            fixture["resting_asks"]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| v.as_u64().unwrap())
                .collect::<Vec<_>>()
        );
    }
}

#[test]
fn same_price_fifo_and_non_crossing_remainder() {
    let mut b = Book::new(99);
    b.submit(1, 1, order(Side::Sell, 100, 2)).unwrap();
    b.submit(2, 2, order(Side::Sell, 100, 2)).unwrap();
    assert!(
        b.submit(3, 3, order(Side::Buy, 99, 3))
            .unwrap()
            .fills
            .is_empty()
    );
    let f = b.submit(4, 4, order(Side::Buy, 100, 3)).unwrap().fills;
    assert_eq!(
        f.iter()
            .map(|x| (x.sell_order.log_index, x.qty, x.px))
            .collect::<Vec<_>>(),
        vec![(1, 2, 100), (2, 1, 100)]
    );
    assert_eq!(b.resting(Side::Sell)[0].remaining, 1);
    assert_eq!(b.resting(Side::Buy)[0].limit_px, 99);
}

#[test]
fn quote_expires_old_liquidity_and_processes_bid_before_ask() {
    let mut b = Book::new(99);
    b.submit(1, 1, order(Side::Sell, 100, 2)).unwrap();
    b.submit(2, 2, order(Side::Buy, 98, 2)).unwrap();
    let f = b
        .quote(
            3,
            Quote {
                bid_px: 100,
                bid_qty: 3,
                ask_px: 101,
                ask_qty: 4,
            },
        )
        .unwrap()
        .fills;
    assert_eq!(
        f.iter()
            .map(|x| (
                x.ordinal,
                x.buy_order.ordinal,
                x.sell_order.log_index,
                x.px,
                x.qty
            ))
            .collect::<Vec<_>>(),
        vec![(0, 0, 1, 100, 2)]
    );
    assert_eq!(
        b.resting(Side::Buy)
            .iter()
            .map(|x| (x.id.log_index, x.remaining))
            .collect::<Vec<_>>(),
        vec![(3, 1), (2, 2)]
    );
    b.quote(
        4,
        Quote {
            bid_px: 0,
            bid_qty: 0,
            ask_px: 0,
            ask_qty: 0,
        },
    )
    .unwrap();
    assert_eq!(
        b.orders()
            .filter(|x| x.id.log_index == 3)
            .map(|x| x.status)
            .collect::<Vec<_>>(),
        vec![OrderStatus::Expired, OrderStatus::Expired]
    );
    assert_eq!(b.resting(Side::Buy).len(), 1);
    assert!(b.resting(Side::Sell).is_empty());
}

#[test]
fn quote_bid_aggressor_uses_resting_price_and_leaves_ask() {
    let mut b = Book::new(99);
    b.submit(1, 1, order(Side::Sell, 100, 2)).unwrap();
    b.submit(2, 2, order(Side::Buy, 99, 2)).unwrap();
    let f = b
        .quote(
            3,
            Quote {
                bid_px: 100,
                bid_qty: 2,
                ask_px: 101,
                ask_qty: 1,
            },
        )
        .unwrap()
        .fills;
    assert_eq!(f.len(), 1);
    // A non-crossed book and non-crossed quote cannot hit both sides here.
    assert_eq!((f[0].ordinal, f[0].px), (0, 100));
}

#[test]
fn rejected_operations_leave_book_unchanged() {
    let mut b = Book::new(99);
    b.submit(1, 1, order(Side::Buy, 10, 2)).unwrap();
    let before = b.clone();
    assert_eq!(
        b.quote(
            2,
            Quote {
                bid_px: 10,
                bid_qty: 1,
                ask_px: 9,
                ask_qty: 1
            }
        ),
        Err(BookError::InvalidOrder)
    );
    assert_eq!(
        b.submit(1, 1, order(Side::Buy, 10, 1)),
        Err(BookError::InvalidIndex)
    );
    assert_eq!(
        b.submit(2, 99, order(Side::Buy, 10, 1)),
        Err(BookError::ExternalAccount)
    );
    assert_eq!(b, before);
}

#[test]
fn trade_does_not_change_orders_or_generate_fills() {
    let mut b = Book::new(99);
    b.submit(1, 1, order(Side::Buy, 10, 2)).unwrap();
    let before: Vec<_> = b.orders().cloned().collect();
    assert!(
        b.trade(2, Trade { px: 10, qty: 5 })
            .unwrap()
            .fills
            .is_empty()
    );
    assert_eq!(b.orders().cloned().collect::<Vec<_>>(), before);
}

#[test]
fn hand_calculated_quote_expiry_golden() {
    let root: Value = serde_json::from_str(include_str!("fixtures/golden/matching.json")).unwrap();
    let q = &root["quote"];
    let initial = &q["initial"];
    let mut book = Book::new(99);
    book.submit(
        initial["index"].as_u64().unwrap(),
        initial["account"].as_u64().unwrap(),
        order(
            Side::Sell,
            initial["price"].as_i64().unwrap(),
            initial["quantity"].as_i64().unwrap(),
        ),
    )
    .unwrap();
    let fills = book
        .quote(
            q["quote_index"].as_u64().unwrap(),
            Quote {
                bid_px: q["bid_price"].as_i64().unwrap(),
                bid_qty: q["bid_qty"].as_i64().unwrap(),
                ask_px: q["ask_price"].as_i64().unwrap(),
                ask_qty: q["ask_qty"].as_i64().unwrap(),
            },
        )
        .unwrap()
        .fills;
    let f = &q["fill"];
    assert_eq!(fills.len(), 1);
    assert_eq!(
        (
            fills[0].index,
            u64::from(fills[0].ordinal),
            fills[0].buy_order.log_index,
            fills[0].sell_order.log_index,
            fills[0].px,
            fills[0].qty
        ),
        (
            f["index"].as_u64().unwrap(),
            f["ordinal"].as_u64().unwrap(),
            f["buy_index"].as_u64().unwrap(),
            f["sell_index"].as_u64().unwrap(),
            f["price"].as_i64().unwrap(),
            f["quantity"].as_i64().unwrap()
        )
    );
    fn check(book: &Book, expected: &Value) {
        let expected = expected.as_array().unwrap();
        assert_eq!(book.orders().count(), expected.len());
        for (actual, value) in book.orders().zip(expected) {
            assert_eq!(
                (
                    actual.id.log_index,
                    u64::from(actual.id.ordinal),
                    format!("{:?}", actual.status),
                    actual.remaining
                ),
                (
                    value["index"].as_u64().unwrap(),
                    value["ordinal"].as_u64().unwrap(),
                    value["status"].as_str().unwrap().to_owned(),
                    value["remaining"].as_i64().unwrap()
                )
            );
        }
    }
    check(&book, &q["before_clear"]);
    book.quote(
        q["clear_index"].as_u64().unwrap(),
        Quote {
            bid_px: 0,
            bid_qty: 0,
            ask_px: 0,
            ask_qty: 0,
        },
    )
    .unwrap();
    check(&book, &q["after_clear"]);
    assert!(book.resting(Side::Buy).is_empty());
    assert!(book.resting(Side::Sell).is_empty());
}

#[test]
fn large_resting_orders_are_valid_but_overflowing_fill_is_atomic() {
    let mut book = Book::new(99);
    book.submit(1, 1, order(Side::Sell, i64::MAX, 2)).unwrap();
    let before = book.clone();
    assert_eq!(
        book.submit(2, 2, order(Side::Buy, i64::MAX, 2)),
        Err(BookError::Overflow)
    );
    assert_eq!(book, before);
    let mut external = Book::new(99);
    external
        .quote(
            1,
            Quote {
                bid_px: 0,
                bid_qty: 0,
                ask_px: i64::MAX,
                ask_qty: 2,
            },
        )
        .unwrap();
    let before = external.clone();
    assert_eq!(
        external.submit(2, 2, order(Side::Buy, i64::MAX, 2)),
        Err(BookError::Overflow)
    );
    assert_eq!(external, before);
}
