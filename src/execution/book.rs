//! Pure integer-only price-time matching. Portfolio and session updates are owned
//! by later composed-apply tasks; this module never performs settlement.
use super::command::{Fill, OrderId, Quote, Side, SubmitOrder, Trade};
use std::collections::BTreeMap;
use thiserror::Error;

/// Matching failure; the original book remains unchanged on every error.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum BookError {
    /// Log position must strictly advance and be nonzero.
    #[error("log index must advance")]
    InvalidIndex,
    /// Price, quantity or quote spread is invalid.
    #[error("invalid order or quote")]
    InvalidOrder,
    /// A client must not use the reserved external account.
    #[error("external account is reserved")]
    ExternalAccount,
    /// Integer notional or fill ordinal exceeded its supported range.
    #[error("matching arithmetic overflow")]
    Overflow,
}

/// Lifecycle of an accepted order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OrderStatus {
    /// No fills yet.
    Open,
    /// At least one fill and a resting remainder.
    PartiallyFilled,
    /// Fully filled.
    Filled,
    /// External remainder expired on a subsequent quote.
    Expired,
}

/// Retained order, including terminal statuses.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Order {
    /// Committed position and ordinal, also price-time priority.
    pub id: OrderId,
    /// Account that owns the order.
    pub account: u64,
    /// Buy or sell.
    pub side: Side,
    /// Limit in integer ticks.
    pub limit_px: i64,
    /// Initial lots.
    pub original: i64,
    /// Unfilled lots (including expired remainder).
    pub remaining: i64,
    /// Current status.
    pub status: OrderStatus,
}

/// One transition's fills, in execution order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BookResult {
    /// Fills at resting prices; ordinal is shared across both quote sides.
    pub fills: Vec<Fill>,
}

/// Deterministic single-instrument book with retained order history.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Book {
    external_account: u64,
    last_index: u64,
    orders: BTreeMap<(u64, u32), Order>,
}

impl Book {
    /// Create an empty book with a reserved external account.
    pub fn new(external_account: u64) -> Self {
        Self {
            external_account,
            last_index: 0,
            orders: BTreeMap::new(),
        }
    }

    /// All accepted orders, ordered by their committed identifiers.
    pub fn orders(&self) -> impl Iterator<Item = &Order> {
        self.orders.values()
    }

    /// Resting side in best-price then committed-priority order.
    pub fn resting(&self, side: Side) -> Vec<&Order> {
        let mut orders: Vec<_> = self
            .orders
            .values()
            .filter(|o| {
                o.side == side
                    && matches!(o.status, OrderStatus::Open | OrderStatus::PartiallyFilled)
            })
            .collect();
        orders.sort_by(|a, b| {
            let price = match side {
                Side::Buy => b.limit_px.cmp(&a.limit_px),
                Side::Sell => a.limit_px.cmp(&b.limit_px),
            };
            price.then_with(|| (a.id.log_index, a.id.ordinal).cmp(&(b.id.log_index, b.id.ordinal)))
        });
        orders
    }

    fn check_index(&self, index: u64) -> Result<(), BookError> {
        if index == 0 || index <= self.last_index {
            Err(BookError::InvalidIndex)
        } else {
            Ok(())
        }
    }

    /// Match a client GTC limit order. Arithmetic failures do not mutate self.
    pub fn submit(
        &mut self,
        index: u64,
        account: u64,
        order: SubmitOrder,
    ) -> Result<BookResult, BookError> {
        self.check_index(index)?;
        if account == self.external_account {
            return Err(BookError::ExternalAccount);
        }
        if order.limit_px <= 0 || order.qty <= 0 {
            return Err(BookError::InvalidOrder);
        }
        let mut planned = self.clone();
        let mut fills = Vec::new();
        planned.match_order(index, 0, account, order, &mut fills)?;
        planned.last_index = index;
        *self = planned;
        Ok(BookResult { fills })
    }

    /// Expire previous external orders, then process bid before ask atomically.
    pub fn quote(&mut self, index: u64, quote: Quote) -> Result<BookResult, BookError> {
        self.check_index(index)?;
        if quote.bid_qty < 0
            || quote.ask_qty < 0
            || (quote.bid_qty > 0 && quote.bid_px <= 0)
            || (quote.ask_qty > 0 && quote.ask_px <= 0)
            || (quote.bid_qty > 0 && quote.ask_qty > 0 && quote.bid_px >= quote.ask_px)
        {
            return Err(BookError::InvalidOrder);
        }
        let mut planned = self.clone();
        for order in planned.orders.values_mut() {
            if order.account == planned.external_account
                && matches!(
                    order.status,
                    OrderStatus::Open | OrderStatus::PartiallyFilled
                )
            {
                order.status = OrderStatus::Expired;
            }
        }
        let mut fills = Vec::new();
        for (ordinal, side, price, qty) in [
            (0, Side::Buy, quote.bid_px, quote.bid_qty),
            (1, Side::Sell, quote.ask_px, quote.ask_qty),
        ] {
            if qty > 0 {
                planned.match_order(
                    index,
                    ordinal,
                    planned.external_account,
                    SubmitOrder {
                        side,
                        limit_px: price,
                        qty,
                    },
                    &mut fills,
                )?;
            }
        }
        planned.last_index = index;
        *self = planned;
        Ok(BookResult { fills })
    }

    /// Trade is economically inert; advancing its log position prevents reuse.
    /// Market reference updates belong to the composed apply layer.
    pub fn trade(&mut self, index: u64, _trade: Trade) -> Result<BookResult, BookError> {
        self.check_index(index)?;
        self.last_index = index;
        Ok(BookResult { fills: Vec::new() })
    }

    fn match_order(
        &mut self,
        index: u64,
        ordinal: u32,
        account: u64,
        request: SubmitOrder,
        fills: &mut Vec<Fill>,
    ) -> Result<(), BookError> {
        let id = OrderId {
            log_index: index,
            ordinal,
        };
        let opposite = match request.side {
            Side::Buy => Side::Sell,
            Side::Sell => Side::Buy,
        };
        let candidates: Vec<_> = self
            .resting(opposite)
            .iter()
            .filter(|o| match request.side {
                Side::Buy => o.limit_px <= request.limit_px,
                Side::Sell => o.limit_px >= request.limit_px,
            })
            .map(|o| (o.id.log_index, o.id.ordinal))
            .collect();
        let mut remaining = request.qty;
        let mut had_fills = false;
        for key in candidates {
            if remaining == 0 {
                break;
            }
            let Some(resting) = self.orders.get_mut(&key) else {
                return Err(BookError::InvalidOrder);
            };
            let qty = remaining.min(resting.remaining);
            resting
                .limit_px
                .checked_mul(qty)
                .ok_or(BookError::Overflow)?;
            let fill_ordinal = u32::try_from(fills.len()).map_err(|_| BookError::Overflow)?;
            let (buy_order, sell_order) = match request.side {
                Side::Buy => (id, resting.id),
                Side::Sell => (resting.id, id),
            };
            fills.push(Fill {
                index,
                ordinal: fill_ordinal,
                buy_order,
                sell_order,
                px: resting.limit_px,
                qty,
            });
            remaining -= qty;
            resting.remaining -= qty;
            resting.status = if resting.remaining == 0 {
                OrderStatus::Filled
            } else {
                OrderStatus::PartiallyFilled
            };
            had_fills = true;
        }
        let status = if remaining == 0 {
            OrderStatus::Filled
        } else if had_fills {
            OrderStatus::PartiallyFilled
        } else {
            OrderStatus::Open
        };
        self.orders.insert(
            (index, ordinal),
            Order {
                id,
                account,
                side: request.side,
                limit_px: request.limit_px,
                original: request.qty,
                remaining,
                status,
            },
        );
        Ok(())
    }
}
