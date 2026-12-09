# SQLite for Raft durability and DuckDB for experiment analysis

## Proposal and status

Consider SQLite as the **local durable storage adapter for each Raft node**, and DuckDB as a separate tool for analyzing experiment outputs. This is a proposed alternative, not implemented project functionality. The existing durability milestone specifies a project-owned checksummed write-ahead log (WAL), so adopting SQLite requires an explicit design change and revised acceptance tests. The two databases serve different purposes: neither replaces Raft consensus.

## SQLite: durable state for each Raft node

Each node would own a separate database file in its own runtime directory. SQLite would store that node's persisted Raft state, while the existing pure Raft core continues making protocol decisions. For example:

- **Hard state:** the current term and the candidate the node voted for in that term.
- **Log entries:** log index, term, entry type, and the canonical command bytes. The schema must enforce unique indexes and validate limits and encoding.
- **Node identity and format version:** metadata to reject the wrong node's database or an unsupported format. Initialization and restart must be distinguishable; a missing database must not silently become a blank replacement node.

These are proposed data categories, not an approved schema. The database is private to one node; it is not a shared database accessed by all three nodes. Raft still coordinates replication and majority commitment.

### Persistence ordering

The adapter consumes the core's persistence effects and performs each required atomic group in a SQLite transaction. For example, if a persistence batch changes hard state and replaces a conflicting suffix of the log, apply the required deletion, new entries, and hard-state update in the appropriate single transaction. Validate indexes, terms, payloads, and any boundary constraints before mutation.

Only after a transaction **successfully commits under the selected durability settings** should the adapter send the matching persistence-completion token back to the core. The existing effect coordinator can then release messages or other effects that depend on that completion. On a failed or uncertain commit, fail closed: stop dependent responses and apply effects, surface the error, and recover from storage rather than assuming success. Respect the core's ordering and token contract; SQLite transaction success is a local persistence event, not a Raft majority commitment or permission to reply to a client.

A committed client response still requires the existing Raft and application conditions, including majority replication and ordered application. Client retry keys and cached outcomes remain application-state responsibilities. Do not place SQLite calls or other I/O inside `src/raft/` or `src/execution/`.

### Configuration and storage assumptions

A candidate durable configuration is SQLite WAL journal mode with `synchronous=FULL`, set and verified on the relevant connections. SQLite documents an additional WAL synchronization at each transaction commit in this mode; `NORMAL` can lose recent committed transactions after a system crash or power loss. On macOS, evaluate `PRAGMA fullfsync=ON` and checkpoint synchronization settings against the project's existing `F_FULLFSYNC` requirement; verify actual SQLite/VFS behavior on supported builds and platforms before claiming equivalence. See [SQLite PRAGMA documentation](https://sqlite.org/pragma.html#pragma_synchronous) and [fullfsync](https://sqlite.org/pragma.html#pragma_fullfsync).

SQLite's own WAL is a database journal, distinct from the replicated Raft log stored in database tables. Manage the database together with its SQLite WAL and shared-memory files using SQLite-supported backup/checkpoint procedures; do not copy or delete individual live files casually. Define ownership, locking, checkpoints, disk-full handling, and database initialization before implementation. Successful synchronization still depends on the OS and hardware honoring flush requests.

### Restart and failure handling

On restart, open the existing database, validate identity and schema, restore the persisted term, vote and log, and reject malformed or inconsistent contents. The current project recovery policy starts commit and applied positions at zero and waits for Raft to establish commitment again; do not infer commitment solely because a log row survived. Rebuild application state only by applying entries once they are known committed under the existing contracts.

The custom-WAL plan requires explicit torn-tail and corruption handling. SQLite changes the failure surface: its journal recovery and database integrity rules replace the custom file format, but application-level validation and safe refusal still matter. Do not claim that byte-cut fixtures for the proposed custom WAL automatically apply to a SQLite database. Revise those tests and their acceptance criteria around supported SQLite recovery behavior, preserving equivalent safety objectives and documenting any coverage differences.

### Likely integration points

- `src/raft/effects.rs` and the existing Raft core contracts: consume persistence batches and completion tokens without putting I/O in the core.
- Proposed `src/storage/` adapter and recovery modules: own SQLite connection, schema, transaction boundaries, validation, and typed error handling. These modules are future work, not existing SQLite functionality.
- Future node runtime: own and serialize access to the adapter and prevent dependent responses when persistence fails.
- Existing `tests/raft_contracts.rs` and planned storage/recovery tests: verify persistence completion ordering, actual database recovery, and integration with the core.
- `Cargo.toml`, configuration, and milestone documents: record the selected library, versions, per-node paths, database settings, failure model, and revised storage design. Let Cargo manage `Cargo.lock`.

### Minimum verification

1. Restart after successful hard-state and log commits; verify term, vote, entries, node identity, and that commitment is not inferred from storage alone.
2. Kill a subprocess before, during, and after transactions; recover either the previous complete state or the committed new state, never a partially applied batch. Include suffix replacement and hard-state changes.
3. Inject commit, sync, disk-full, and other I/O failures where feasible; ensure no persistence completion or dependent successful response is issued on failure. An uncertain result must fail closed.
4. Test missing, wrong-node, unsupported-schema, corrupt, malformed, and inconsistent databases; refuse unsafe startup with a clear error.
5. Test the actual target platforms and SQLite configuration. Process-kill tests do not by themselves establish power-loss durability; state those limits. Compare recovered committed application state and retry behavior during later multi-node failure tests.
6. Measure commit latency and throughput under the same workload and durability assumptions used for comparisons. SQLite may shift cost and failure behavior; it should not be assumed faster without measurement.

## DuckDB: analyze results after experiments

DuckDB can query collected CSV or Parquet artifacts after a run. The project already uses partitioned Parquet for market data, and future experiments can write structured histories and metrics to separate files. DuckDB can read Parquet directly; see [DuckDB's Parquet documentation](https://duckdb.org/docs/stable/data/parquet/overview).

Useful analyses include:

- Compare replica log and state digests at the **same run and applied index**, while detecting missing indexes rather than treating missing rows as agreement.
- Summarize leader-election and recovery durations, request latency distributions, throughput, retries, and failure outcomes by scenario and seed.
- Compare the planned in-memory matcher, single-node durable system, memory-backed Raft cluster, and durable Raft cluster under explicitly matched workloads and settings.
- Join experiment measurements with run metadata: software revision, input trace identifier, node configuration, storage mode, seed, host, and scenario.

A typical workflow is to write immutable per-run outputs, validate their completeness and schema, query them with versioned DuckDB SQL, and export tables or charts for the report. Preserve raw event histories and reproducibility metadata alongside summaries. SQLite remains the runtime storage adapter; DuckDB is downstream analysis and must not participate in Raft decisions or mutate the state under test. If DuckDB is used for performance analysis, measure or isolate its resource usage so it does not distort the benchmark.

## Decision and next steps

Decide whether implementing a custom WAL is itself a course objective or whether SQLite's established transaction and recovery machinery better serves the research question. If SQLite is selected, revise the storage milestone and experimental baselines before implementation, specify schema and platform-specific durability assumptions, then validate with crash and I/O failure tests. DuckDB can be added independently for offline analysis when structured results are available.
