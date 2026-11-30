# Preserve exact market prices for replay

## Issue

The existing market-data ingestion models store Alpaca prices as `f64` binary floating-point values. Most decimal prices do not have an exact binary representation. Once the original decimal token has been converted to `f64`, the original decimal value and its precision cannot always be recovered with certainty. This is a limitation of the ingestion and storage path, not a missing decimal parser in the execution core.

## Why it matters

Replicated execution needs the same exact price on every node and must be able to reproduce an experiment from its input. A rounded or ambiguously reconstructed input can result in an incorrect tick value or make it impossible to verify that a replay used the provider's original price. In particular, values with precision finer than the configured tick size must be rejected rather than silently rounded. Existing floating-point datasets can still be useful for charts and analysis; the concern is establishing exact provenance for deterministic replay.

## Intended solution and existing support

Preserve the provider's original decimal text or JSON number token before converting it to binary floating point. Convert that original decimal directly into integer price ticks using the existing exact parser. One tick is $0.0001, so `$10.1234` becomes **101,234 ticks**. Reject values that are negative, malformed, out of range, or not exactly representable in whole ticks; do not recover the value by formatting an `f64` back into text.

`src/market/normalize.rs` already implements `parse_price_ticks` and normalization from original decimal text, including rejection of nonzero fractional ticks. The remaining work is to connect a precision-preserving input path to this existing functionality and retain enough source information for reproducible traces. The current work should not be described as requiring a rewrite of the existing parser.

## Code locations to address

- **HTTP response decoding — `src/market/alpaca/client.rs`:** The synchronous and asynchronous `get_json` paths deserialize response bytes with `serde_json::from_slice`. Introduce or connect a replay-oriented decoding path that retains original decimal number tokens before deserialization into `f64` models. Ensure it handles the provider's actual JSON representation.
- **Provider data models — `src/market/alpaca/models/trades.rs`, `quotes.rs`, and `bars.rs`:** Trade, bid/ask, and OHLCV price fields currently use `f64`. Provide precision-preserving representations for replay input, or a separate raw representation; keep any compatibility needs of download and plotting consumers explicit.
- **Download and storage — `src/market/download/trades.rs`, `quotes.rs`, and `src/market/storage/parquet/{trades,quotes,bars}.rs`:** The downloaders consume provider models, while Parquet price columns currently use `Float64`. If exact replay reads saved datasets, persist original decimal tokens or exact tick values in a documented format and connect the replay reader to that format. Do not treat existing float-only files as proof of original decimal values.
- **Normalization and trace publication — `src/market/normalize.rs` and `src/market/trace.rs`:** Feed the preserved tokens into the existing exact normalization path before creating verified trace records. Trace manifests and records should identify or bind the exact input used. Inspect the future replay integration for any path that converts through `f64`.
- **Tests — `tests/market_normalization.rs`, `tests/trace_manifest.rs`, and ingestion tests:** Add end-to-end coverage from representative provider JSON through saved input and trace creation, including `$10.1234` → `101234`, trailing zeros, a nonzero sub-tick value, overflow, and a case where float-only input is rejected for exact replay. Preserve tests for the existing plotting/download behavior if its format remains supported.

## Open design choice

Choose whether to retain raw provider tokens, store normalized integer ticks alongside existing data, or both. Raw tokens preserve source auditability; integer ticks make replay simpler. Record the schema and provenance and account for older float-only files explicitly. This note identifies the work; it does not claim the precision-preserving ingestion path is already implemented.
