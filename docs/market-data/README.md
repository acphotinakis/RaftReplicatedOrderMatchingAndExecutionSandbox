# Market Data Pipeline Contracts

This directory contains OpenAPI documentation and sample payloads for historical market data ingested from the **Alpaca Market Data v2 API**.

---

## Data Types & Ingestion Roles

The sandbox ingests historical US equities data (primary symbol: `SPY`):

| Data Feed | Endpoint / Doc | Ingestion Frequency | Role in Replay Engine |
| :--- | :--- | :--- | :--- |
| **Historical Bars** | [`historical-bars.md`](historical-bars.md) | 1-minute OHLCV aggregates | Coarse baseline replay and volume profiling. |
| **Historical Quotes** | [`historical-quotes.md`](historical-quotes.md) | Nanosecond NBBO (bid/ask) | Primary driver for Central Limit Order Book (CLOB) bid/ask book generation. |
| **Historical Trades** | [`historical-trades.md`](historical-trades.md) | Nanosecond tick executions | Tape walk matching, volume-weighted pricing, and trade execution verification. |

---

## Storage & Partitioning Layout

Ingested market data is processed by `src/market/storage/` and stored in Hive-partitioned Apache Parquet files using Arrow schemas:

```
data/
├── raw/                                           # Staged JSON/CSV downloads
└── parquet/                                       # Final Arrow/Parquet storage
    └── symbol=SPY/
        └── date=YYYY-MM-DD/
            ├── bars.parquet
            ├── quotes.parquet
            └── trades.parquet
```

---

## Sample Data & Fetch Scripts

Refer to [`samples/`](samples/) for sample responses and test vectors:
* `historical_bars.json`
* `historical_quotes.json`
* `historical_trades.json`
* `pull_data.sh`
