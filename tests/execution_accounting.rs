use rromes::execution::{
    command::{
        Command, Genesis, GenesisAccount, MarketEvent, MarketEventBody, Quote, Request,
        SCHEMA_VERSION, Side, SubmitOrder, Trade,
    },
    state::AppState,
    validation::ApplyError,
};
fn run(
    s: &mut AppState,
    index: u64,
    request: &Request,
) -> Result<rromes::execution::book::BookResult, ApplyError> {
    let mut request = request.clone();
    request.request_sequence = s
        .sessions()
        .get(&request.client_id)
        .map_or(1, |row| row.sequence + 1);
    s.apply(index, &request)?.outcome
}
fn req(id: u64, command: Command) -> Request {
    Request::new(SCHEMA_VERSION, id, 1, command).unwrap()
}
fn setup() -> AppState {
    let mut s = AppState::new();
    run(
        &mut s,
        1,
        &req(
            0,
            Command::Genesis(Genesis {
                instrument: b"SPY".to_vec(),
                price_scale_exp: -4,
                accounts: vec![
                    GenesisAccount {
                        client_id: 1,
                        cash: 1000,
                        position: 10,
                    },
                    GenesisAccount {
                        client_id: 2,
                        cash: 1000,
                        position: 10,
                    },
                ],
                market_publisher: 99,
                external_account: 98,
                max_price: 1000,
                max_quantity: 1000,
            }),
        ),
    )
    .unwrap();
    s
}
fn order(side: Side, limit_px: i64, qty: i64) -> Command {
    Command::SubmitOrder(SubmitOrder {
        side,
        limit_px,
        qty,
    })
}
fn event(seq: u64, body: MarketEventBody) -> Request {
    req(
        99,
        Command::MarketEvent(MarketEvent {
            trace_seq: seq,
            event_ts_ns: 0,
            body,
        }),
    )
}
fn assert_economic_eq(a: &AppState, b: &AppState) {
    assert_eq!(a.genesis(), b.genesis());
    assert_eq!(a.book(), b.book());
    assert_eq!(a.portfolio(), b.portfolio());
    assert_eq!(a.market(), b.market());
}
#[test]
fn reservations_price_improvement_and_conservation() {
    let mut s = setup();
    run(&mut s, 2, &req(2, order(Side::Sell, 80, 4))).unwrap();
    assert_eq!(s.portfolio().account(2).unwrap().reserved_qty, 4);
    let result = run(&mut s, 3, &req(1, order(Side::Buy, 100, 6))).unwrap();
    assert_eq!(result.fills.len(), 1);
    assert_eq!(result.fills[0].px, 80);
    let b = s.portfolio().account(1).unwrap();
    let a = s.portfolio().account(2).unwrap();
    assert_eq!((b.cash, b.position, b.reserved_cash), (680, 14, 200));
    assert_eq!((a.cash, a.position, a.reserved_qty), (1320, 6, 0));
    assert_eq!(b.cash + a.cash, 2000);
    assert_eq!(b.position + a.position, 20);
}
#[test]
fn reject_insufficient_and_bounds_without_any_mutation() {
    let mut s = setup();
    let before = s.clone();
    assert_eq!(
        run(&mut s, 2, &req(1, order(Side::Buy, 1000, 2))),
        Err(ApplyError::InsufficientCash)
    );
    assert_economic_eq(&s, &before);
    assert_eq!(s.last_applied(), 2);
    assert_eq!(
        run(&mut s, 2, &req(1, order(Side::Sell, 1, 1))),
        Err(ApplyError::InvalidIndex)
    );
    assert_eq!(
        run(&mut s, 3, &req(1, order(Side::Sell, 1, 11))),
        Err(ApplyError::InsufficientPosition)
    );
    assert_economic_eq(&s, &before);
    assert_eq!(
        run(&mut s, 4, &req(1, order(Side::Buy, 1001, 1))),
        Err(ApplyError::Bound)
    );
    assert_economic_eq(&s, &before);
    run(&mut s, 5, &req(1, order(Side::Buy, 1, 1))).unwrap();
}
#[test]
fn quote_fill_expiry_and_trade_reference_only() {
    let mut s = setup();
    run(&mut s, 2, &req(1, order(Side::Buy, 100, 5))).unwrap();
    let q = Quote {
        bid_px: 80,
        bid_qty: 2,
        ask_px: 90,
        ask_qty: 3,
    };
    let result = run(&mut s, 3, &event(1, MarketEventBody::Quote(q))).unwrap();
    assert_eq!(result.fills.len(), 1);
    let b = s.portfolio().account(1).unwrap();
    assert_eq!((b.cash, b.position, b.reserved_cash), (700, 13, 200));
    let external = s.portfolio().account(98).unwrap();
    assert_eq!((external.cash, external.position), (300, -3));
    let previous = s.book().unwrap().orders().cloned().collect::<Vec<_>>();
    let portfolio = s.portfolio().clone();
    run(
        &mut s,
        4,
        &event(2, MarketEventBody::Trade(Trade { px: 95, qty: 8 })),
    )
    .unwrap();
    assert_eq!(s.portfolio(), &portfolio);
    assert_eq!(
        s.book().unwrap().orders().cloned().collect::<Vec<_>>(),
        previous
    );
    assert_eq!(
        (
            s.market().last_trade_px,
            s.market().last_trade_qty,
            s.market().last_trace_seq
        ),
        (Some(95), Some(8), 2)
    );
    run(
        &mut s,
        5,
        &event(
            3,
            MarketEventBody::Quote(Quote {
                bid_px: 0,
                bid_qty: 0,
                ask_px: 0,
                ask_qty: 0,
            }),
        ),
    )
    .unwrap();
    assert_eq!(s.portfolio(), &portfolio);
    assert_eq!(s.portfolio().account(1).unwrap().reserved_cash, 200);
}
#[test]
fn authorization_and_sequence_fail_without_mutation() {
    let mut s = setup();
    let before = s.clone();
    let bad = req(
        1,
        Command::MarketEvent(MarketEvent {
            trace_seq: 1,
            event_ts_ns: 0,
            body: MarketEventBody::Trade(Trade { px: 1, qty: 1 }),
        }),
    );
    assert_eq!(run(&mut s, 2, &bad), Err(ApplyError::Unauthorized));
    assert_economic_eq(&s, &before);
    run(
        &mut s,
        3,
        &event(1, MarketEventBody::Trade(Trade { px: 1, qty: 1 })),
    )
    .unwrap();
    let before = s.clone();
    assert_eq!(
        run(
            &mut s,
            4,
            &event(1, MarketEventBody::Trade(Trade { px: 2, qty: 2 }))
        ),
        Err(ApplyError::MarketSequenceRegression)
    );
    assert_economic_eq(&s, &before);
}
#[test]
fn self_match_releases_both_reservations_without_balance_changes() {
    let mut s = setup();
    run(&mut s, 2, &req(1, order(Side::Sell, 80, 3))).unwrap();
    run(&mut s, 3, &req(1, order(Side::Buy, 100, 5))).unwrap();
    let a = s.portfolio().account(1).unwrap();
    assert_eq!(
        (a.cash, a.position, a.reserved_cash, a.reserved_qty),
        (1000, 10, 200, 0)
    );
}
#[test]
fn actual_settlement_overflow_rolls_back_all_state() {
    let mut s = AppState::new();
    run(
        &mut s,
        1,
        &req(
            0,
            Command::Genesis(Genesis {
                instrument: b"X".to_vec(),
                price_scale_exp: -4,
                accounts: vec![
                    GenesisAccount {
                        client_id: 1,
                        cash: 100,
                        position: 0,
                    },
                    GenesisAccount {
                        client_id: 2,
                        cash: i64::MAX,
                        position: 1,
                    },
                ],
                market_publisher: 99,
                external_account: 98,
                max_price: 100,
                max_quantity: 10,
            }),
        ),
    )
    .unwrap();
    run(&mut s, 2, &req(2, order(Side::Sell, 10, 1))).unwrap();
    let before = s.clone();
    assert_eq!(
        run(&mut s, 3, &req(1, order(Side::Buy, 10, 1))),
        Err(ApplyError::Arithmetic)
    );
    assert_economic_eq(&s, &before);
}

#[test]
fn external_bid_and_ask_settle_multiple_clients_with_conservation() {
    let mut s = setup();
    run(&mut s, 2, &req(1, order(Side::Buy, 100, 3))).unwrap();
    run(&mut s, 3, &req(2, order(Side::Sell, 110, 4))).unwrap();
    // A noncrossed quote can hit both sides at resting prices.
    let result = run(
        &mut s,
        5,
        &event(
            1,
            MarketEventBody::Quote(Quote {
                bid_px: 110,
                bid_qty: 2,
                ask_px: 111,
                ask_qty: 2,
            }),
        ),
    )
    .unwrap();
    assert_eq!(result.fills.len(), 1);
    assert_eq!((result.fills[0].px, result.fills[0].qty), (110, 2));
    let result = run(
        &mut s,
        6,
        &event(
            2,
            MarketEventBody::Quote(Quote {
                bid_px: 90,
                bid_qty: 1,
                ask_px: 100,
                ask_qty: 2,
            }),
        ),
    )
    .unwrap();
    assert_eq!(result.fills.len(), 1);
    assert_eq!((result.fills[0].px, result.fills[0].qty), (100, 2));
    let a = s.portfolio().account(1).unwrap();
    let b = s.portfolio().account(2).unwrap();
    let ext = s.portfolio().account(98).unwrap();
    assert_eq!((a.cash, a.position, a.reserved_cash), (800, 12, 100));
    assert_eq!((b.cash, b.position, b.reserved_qty), (1220, 8, 2));
    assert_eq!((ext.cash, ext.position), (-20, 0));
    assert_eq!(a.cash + b.cash + ext.cash, 2000);
    assert_eq!(a.position + b.position + ext.position, 20);
}

#[test]
fn multi_fill_releases_each_resting_buyer_reservation() {
    let mut s = setup();
    run(&mut s, 2, &req(1, order(Side::Buy, 100, 2))).unwrap();
    run(&mut s, 3, &req(2, order(Side::Buy, 90, 3))).unwrap();
    let result = run(
        &mut s,
        4,
        &event(
            1,
            MarketEventBody::Quote(Quote {
                bid_px: 0,
                bid_qty: 0,
                ask_px: 80,
                ask_qty: 4,
            }),
        ),
    )
    .unwrap();
    assert_eq!(
        result
            .fills
            .iter()
            .map(|f| (f.px, f.qty))
            .collect::<Vec<_>>(),
        [(100, 2), (90, 2)]
    );
    let a = s.portfolio().account(1).unwrap();
    let b = s.portfolio().account(2).unwrap();
    let ext = s.portfolio().account(98).unwrap();
    assert_eq!((a.cash, a.position, a.reserved_cash), (800, 12, 0));
    assert_eq!((b.cash, b.position, b.reserved_cash), (820, 12, 90));
    assert_eq!((ext.cash, ext.position), (380, -4));
    assert_eq!(a.cash + b.cash + ext.cash, 2000);
    assert_eq!(a.position + b.position + ext.position, 20);
}
