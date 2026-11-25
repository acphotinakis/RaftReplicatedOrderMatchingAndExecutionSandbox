//! Pure composed application. Replicated sessions and digests belong to m02-t03.
use super::{
    book::{Book, BookResult},
    command::{Command, Genesis, MarketEventBody, OrderId, Request, Side},
    portfolio::{Account, Portfolio},
    validation::ApplyError,
};
use std::collections::BTreeMap;

/// Market data retained as reference only; timestamps do not determine priority.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MarketReference {
    /// Last committed market sequence.
    pub last_trace_seq: u64,
    /// Last observed trade price.
    pub last_trade_px: Option<i64>,
    /// Last observed trade quantity.
    pub last_trade_qty: Option<i64>,
}
/// Composed deterministic state, with no I/O or ambient time.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AppState {
    genesis: Option<Genesis>,
    book: Option<Book>,
    portfolio: Portfolio,
    market: MarketReference,
    last_index: u64,
}
impl AppState {
    /// Empty state before Genesis.
    pub fn new() -> Self {
        Self::default()
    }
    /// Configured Genesis, if initialized.
    pub fn genesis(&self) -> Option<&Genesis> {
        self.genesis.as_ref()
    }
    /// Read-only book state.
    pub fn book(&self) -> Option<&Book> {
        self.book.as_ref()
    }
    /// Read-only portfolio state.
    pub fn portfolio(&self) -> &Portfolio {
        &self.portfolio
    }
    /// Read-only market reference.
    pub fn market(&self) -> &MarketReference {
        &self.market
    }
    /// Last committed index presented, including deterministic rejections.
    pub fn last_applied(&self) -> u64 {
        self.last_index
    }
    /// Apply one already-ordered request transactionally at its committed index.
    /// Session sequencing and cached outcomes are added by m02-t03; callers must
    /// not treat this component alone as a deduplicating replicated application.
    pub fn apply(&mut self, index: u64, request: &Request) -> Result<BookResult, ApplyError> {
        if index == 0 || index <= self.last_index {
            return Err(ApplyError::InvalidIndex);
        }
        let validation = Request::new(
            request.schema_version,
            request.client_id,
            request.request_sequence,
            request.command.clone(),
        );
        if let Err(error) = validation {
            self.last_index = index;
            return Err(error.into());
        }
        let mut next = self.clone();
        let result = match next.plan(index, request) {
            Ok(result) => result,
            Err(error) => {
                self.last_index = index;
                return Err(error);
            }
        };
        next.last_index = index;
        *self = next;
        Ok(result)
    }
    fn plan(&mut self, index: u64, request: &Request) -> Result<BookResult, ApplyError> {
        if let Command::Genesis(g) = &request.command {
            if self.genesis.is_some() {
                return Err(ApplyError::AlreadyInitialized);
            }
            let mut accounts = BTreeMap::new();
            for a in &g.accounts {
                if a.client_id == g.external_account || a.position < 0 || a.cash < 0 {
                    return Err(ApplyError::Bound);
                }
                if accounts
                    .insert(
                        a.client_id,
                        Account {
                            cash: a.cash,
                            position: a.position,
                            reserved_cash: 0,
                            reserved_qty: 0,
                        },
                    )
                    .is_some()
                {
                    return Err(ApplyError::Bound);
                }
            }
            accounts.insert(
                g.external_account,
                Account {
                    cash: 0,
                    position: 0,
                    reserved_cash: 0,
                    reserved_qty: 0,
                },
            );
            self.portfolio.accounts = accounts;
            self.book = Some(Book::new(g.external_account));
            self.genesis = Some(g.clone());
            return Ok(BookResult { fills: vec![] });
        }
        let g = self
            .genesis
            .as_ref()
            .ok_or(ApplyError::NotInitialized)?
            .clone();
        let result = match &request.command {
            Command::SubmitOrder(order) => {
                if request.client_id == g.external_account {
                    return Err(ApplyError::UnknownAccount);
                }
                if order.limit_px > g.max_price || order.qty > g.max_quantity {
                    return Err(ApplyError::Bound);
                }
                let account = self.portfolio.get_mut(request.client_id)?;
                match order.side {
                    Side::Buy => {
                        let amount = order
                            .limit_px
                            .checked_mul(order.qty)
                            .ok_or(ApplyError::Arithmetic)?;
                        let available = account
                            .cash
                            .checked_sub(account.reserved_cash)
                            .ok_or(ApplyError::Arithmetic)?;
                        if available < amount {
                            return Err(ApplyError::InsufficientCash);
                        }
                        account.reserved_cash = account
                            .reserved_cash
                            .checked_add(amount)
                            .ok_or(ApplyError::Arithmetic)?;
                    }
                    Side::Sell => {
                        let available = account
                            .position
                            .checked_sub(account.reserved_qty)
                            .ok_or(ApplyError::Arithmetic)?;
                        if available < order.qty {
                            return Err(ApplyError::InsufficientPosition);
                        }
                        account.reserved_qty = account
                            .reserved_qty
                            .checked_add(order.qty)
                            .ok_or(ApplyError::Arithmetic)?;
                    }
                }
                self.book
                    .as_mut()
                    .ok_or(ApplyError::NotInitialized)?
                    .submit(index, request.client_id, *order)?
            }
            Command::MarketEvent(event) => {
                if request.client_id != g.market_publisher {
                    return Err(ApplyError::Unauthorized);
                }
                if event.trace_seq <= self.market.last_trace_seq {
                    return Err(ApplyError::MarketSequenceRegression);
                }
                let book = self.book.as_mut().ok_or(ApplyError::NotInitialized)?;
                let result = match event.body {
                    MarketEventBody::Quote(q) => book.quote(index, q)?,
                    MarketEventBody::Trade(t) => {
                        self.market.last_trade_px = Some(t.px);
                        self.market.last_trade_qty = Some(t.qty);
                        book.trade(index, t)?
                    }
                };
                self.market.last_trace_seq = event.trace_seq;
                result
            }
            Command::Genesis(_) => return Err(ApplyError::AlreadyInitialized),
        };
        for fill in &result.fills {
            let (buyer, buy_limit, seller) = {
                let book = self.book.as_ref().ok_or(ApplyError::NotInitialized)?;
                let find = |id: OrderId| {
                    book.orders()
                        .find(|o| o.id == id)
                        .map(|o| (o.account, o.limit_px))
                        .ok_or(ApplyError::Arithmetic)
                };
                let (buyer, buy_limit) = find(fill.buy_order)?;
                let (seller, _) = find(fill.sell_order)?;
                (buyer, buy_limit, seller)
            };
            let amount = fill
                .px
                .checked_mul(fill.qty)
                .ok_or(ApplyError::Arithmetic)?;
            let buy_release = if buyer != g.external_account {
                buy_limit
                    .checked_mul(fill.qty)
                    .ok_or(ApplyError::Arithmetic)?
            } else {
                0
            };
            if buyer == seller {
                let a = self.portfolio.get_mut(buyer)?;
                if buyer != g.external_account {
                    a.reserved_cash = a
                        .reserved_cash
                        .checked_sub(buy_release)
                        .ok_or(ApplyError::Arithmetic)?;
                    a.reserved_qty = a
                        .reserved_qty
                        .checked_sub(fill.qty)
                        .ok_or(ApplyError::Arithmetic)?;
                }
            } else {
                let b = self.portfolio.get_mut(buyer)?;
                b.cash = b.cash.checked_sub(amount).ok_or(ApplyError::Arithmetic)?;
                b.position = b
                    .position
                    .checked_add(fill.qty)
                    .ok_or(ApplyError::Arithmetic)?;
                b.reserved_cash = b
                    .reserved_cash
                    .checked_sub(buy_release)
                    .ok_or(ApplyError::Arithmetic)?;
                let s = self.portfolio.get_mut(seller)?;
                s.cash = s.cash.checked_add(amount).ok_or(ApplyError::Arithmetic)?;
                s.position = s
                    .position
                    .checked_sub(fill.qty)
                    .ok_or(ApplyError::Arithmetic)?;
                if seller != g.external_account {
                    s.reserved_qty = s
                        .reserved_qty
                        .checked_sub(fill.qty)
                        .ok_or(ApplyError::Arithmetic)?;
                }
            }
        }
        for (id, a) in self.portfolio.accounts() {
            if id != g.external_account
                && (a.cash < 0
                    || a.position < 0
                    || a.reserved_cash < 0
                    || a.reserved_qty < 0
                    || a.reserved_cash > a.cash
                    || a.reserved_qty > a.position)
            {
                return Err(ApplyError::Arithmetic);
            }
        }
        Ok(result)
    }
}
