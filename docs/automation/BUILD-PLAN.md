# Unsloth milestone controller build plan

Status: Proposed implementation design. This file does not accept product tasks or start agents.

## Objective and verified baseline

Run the existing Raft milestone workflow with a local Unsloth model, sequential role sessions, a model reload before every session, durable task state, context rollover, and reproducible acceptance evidence. Keep the controller outside the pure Rust cores.

Observed during this planning pass:

- OpenCode v2.3.0 is installed. Its `run` command supports `--agent`, `--format json`, explicit session IDs and `--standalone`.
- `.agents/agents/` contains orchestrator, planner, implementer, reviewer and verifier definitions. `.opencode/` contains additional local definitions/configuration.
- The two project OpenCode configurations default to older MLX endpoints; one Qwen definition advertises only 65,536 context tokens. Do not inherit those settings accidentally.
- There are 24 TASK/PLAN packages under `docs/milestones/`. Milestone dependencies expand to every constituent task.
- The roadmap and individual task records can lag implementation reports. Import is discovery, never automatic acceptance.
- Installed Unsloth's `LoadRequest` supports `force_reload`, and `UnloadRequest` defaults to refusing to interrupt active generation. These are local implementation observations, not a stable public lifecycle API contract.

The user supplied these intended settings: local GGUF path, UD-Q4_K_XL, context 131072, q4_0 KV cache, MTP, one parallel slot, reasoning budget 768, batch 2048, micro-batch 1024, mmap, vision disabled, GPU layers -1, CPU MoE layers 0. Preserve unspecified settings by capturing the resolved current profile. The actual local model path and runtime settings must be discovered before reload; do not guess a filename or silently fall back to model defaults.

## Design

Use Python 3.11+ standard-library facilities for the controller: sqlite3, subprocess, urllib, json, pathlib, argparse and a localhost status server. Use the installed OpenCode harness for file tools and model interaction. Do not build another coding-agent tool loop or add a web framework for the first version.

The controller owns scheduling, leases, budgets, evidence identities and transitions. The model orchestrator chooses an action within the eligible set and reports structured reasoning. The controller validates that action and starts the named role. No nested harness subagents: every role gets a separate top-level session, ensuring the requested reload boundary and one active model generation.

Suggested implementation ownership:

| Path | Responsibility |
|---|---|
| `scripts/raft_controller/__main__.py` | CLI and command dispatch |
| `scripts/raft_controller/catalog.py` | TASK metadata, DAG validation, package fingerprints |
| `scripts/raft_controller/state.py` | SQLite transactions, leases, events, recovery |
| `scripts/raft_controller/prompts.py` | Bootstrap, role/skill loading, bounded task packet |
| `scripts/raft_controller/unsloth.py` | Authenticated lifecycle adapter and profile verification |
| `scripts/raft_controller/opencode.py` | Version-specific sessions, events, cancellation and usage adapter |
| `scripts/raft_controller/runner.py` | Phase execution, retries and acceptance checks |
| `scripts/raft_controller/status.py` | CLI status and localhost read-only dashboard |
| `scripts/raft_controller/prompts/*.md` | Fixed bootstrap, handoff and role-output contracts |
| `scripts/raft_controller/tests/` | Controller unit and fake-adapter integration tests |
| `config/raft-controller.example.toml` | Nonsecret model policy, budgets and task selection |
| `docs/automation/README.md` | Setup, operations, recovery and limitations |

Store runtime DB, generated configuration, sessions and raw events under a new gitignored `.raft-controller/` directory. Keep secrets in environment variables; never include them in prompts, status responses, CLI arguments or evidence. Inject credentials into child environment only where required, and avoid dumping generated provider configuration.

## Execution and acceptance state

Use explicit phases: `discovered`, `plan`, `plan_review`, `implementation`, `code_review`, `verification`, `complete`, `needs_decision`, `failed`. Store running/interrupted status separately from the phase. Existing agreeing packages may enter plan review without being rewritten.

Tables: runs, tasks, dependencies, sessions, phase_attempts, decisions, evidence and append-only events. Each session records task/phase/role, parent handoff, model-profile hash, prompt hash, selected skills, harness version, last usage measurement and terminal reason. Evidence records include command argv, exit status, test count and source snapshot identity.

- Task IDs are unique; reject missing dependencies, cycles and TASK/map disagreements.
- Track authorization separately from completion. A run manifest names its authorized task set and accepted decision records. This user request authorizes building the controller; it is not a declaration that every proposed product contract is accepted.
- Import reports as candidates requiring reconciliation. A report that says PASS is not independent evidence by itself.
- Preserve D-05 as a gate before m06. A blocked task does not stop other eligible branches.
- Reports, review and verifier evidence must agree on an exact code snapshot. A code change invalidates stale review and verification.
- Use the evidence ownership table in AGENT-WORKFLOW.md: implementer owns REPORT.md, reviewer is read-only, verifier owns evidence. Existing role prose conflicting with that table must be reconciled in generated instructions and enforcement.
- Maximum three failed correction attempts per phase, plus configurable total sessions and run deadline. Context rollover does not reset failure or total-session budgets.

## Fresh session lifecycle

For every orchestrator or specialist session:

1. Acquire the controller/model lease and record the intended task, phase and profile before external work.
2. Confirm the prior session and its tool subprocesses have stopped. Refuse to force-cancel an unrelated Desktop conversation.
3. Invoke the version-tested Unsloth load adapter with `force_reload=true` and the captured profile. Inspect in-band errors as well as HTTP status; poll readiness with a deadline.
4. Verify model identity, context 131072 and required settings. If the response cannot establish a required setting, report it as unverified and stop the smoke test; do not claim equivalence.
5. Create a new OpenCode session with isolated provider configuration, explicit model and role. Never use implicit `--continue` or inherit the shared user's background server configuration.
6. Load AGENTS.md, the selected canonical role body, static controller contract and that role's required skill files. Resolve skill names explicitly from the project's allowed catalog. Hash included instructions. Add optional skills only from the role allowlist.
7. Add a bounded packet: task and plan, milestone brief, relevant spec references, accepted supplier evidence, current source identity and prior handoff/findings. Read referenced source on demand; do not concatenate the entire docs tree.
8. Stream events to disk; validate the structured terminal result. Exit zero or a final chat message alone is insufficient for phase success.
9. Persist results transactionally, retire the session and schedule the next action.

The fixed orchestrator output schema contains task_id, phase, selected_role, selected_skills, rationale and blockers. Specialist output contains verdict, changed_paths, evidence references, unresolved findings and handoff. Validate task IDs, allowed transitions, paths and enum values in code. Treat all model output as data; never execute model-supplied shell strings as controller instructions.

## OpenCode adapter and enforcement

Pin adapter behavior to the installed v2.3.0 CLI/API after a smoke test. Current docs describe standalone execution and structured events, but exact event shapes, usage accounting and cancellation must be captured from this installed binary.

Use a private harness instance with explicit configuration. Test configuration precedence against both root and `.opencode/` configs and user-level settings. A provider overlay alone may not remove inherited tools, MCP servers or plugins. If full isolation cannot be established, fail preflight and use a clean controller-managed checkout/configuration root.

Translate role instructions into actual harness tool permissions; Markdown/TOML prose is not enforcement. Reviewer and orchestrator cannot edit product code. Keep shell commands narrowly permitted, with controller-owned validation commands run as argv arrays. Do not use blanket auto-approval to solve overnight permission prompts. File tool restrictions alone do not prevent shell writes: validate denial with shell redirection, interpreter and subprocess attempts before claiming a read-only role is enforced.

Use a dedicated checkout/worktree for the campaign and record its baseline; do not run beside an active agent editing the same checkout. Refuse an unexplained dirty baseline. Capture the full reviewed change, including added files and relevant configuration, with content hashes; HEAD alone does not identify uncommitted code. Keep task evidence separate from the source fingerprint to avoid evidence writes invalidating their own snapshot. Do not push, merge, reset user changes or remove files automatically.

## Context and recovery

Initial user-visible policy: prepare handoff at 85000 input tokens; rotate at 100000. These are provisional limits within a 131072 context, not capacity measurements. Check full assembled prompt + allowed output + margin before each generation wherever the harness exposes a preflight hook.

- Normalize provider usage into effective input size; determine whether cached input is included or separate using fixtures and a live probe. Never add usage across turns to estimate current context, or double-count cache/reasoning fields.
- Label exact versus estimated usage. Output truncation, elapsed time and turn count are not token measurements.
- The CLI emits usage after steps. If it cannot enforce a boundary before the next request, use the harness API/plugin interception point; do not present after-step monitoring as guaranteed overflow prevention.
- Bound tool results and store full logs outside prompts. Retain automatic compaction only as a fallback until rollover interception is verified.
- Request handoff at a safe tool boundary, save it atomically, then close the session, reload, and bootstrap a fresh continuation. Save progress during execution, not only near overflow.
- On context error or crash without a final handoff, reconstruct from persisted events, diff and evidence; mark last action uncertain. Reconcile tool outcomes before repeating edits or commands.
- Persist intent before launching/reloading; record the outcome after it. Crash recovery reconciles outstanding intents and child PIDs before another session can acquire the single slot. Do not replay a task blindly.

## Build sequence and acceptance scenarios

### C1: Offline catalog, database and prompt builder

Implement catalog/state/prompts and `scan`, `status`, `prepare --task ... --phase ...`. Add run policy and dedicated checkout checks. `prepare` writes an inspectable prompt/config packet without contacting Unsloth.

Acceptance: discover exactly 24 current tasks; expand milestone dependencies; reject cycles, unknown IDs and metadata conflicts; preserve Proposed versus accepted; discover current reports without crediting them automatically; demonstrate task/role/skill selection. Missing skills and conflicting reports produce actionable failures. Run `python3 -m unittest discover -s scripts/raft_controller/tests`.

### C2: Model lifecycle and one read-only session

Implement lifecycle and OpenCode adapters. Validate local model profile and authentication requirements read-only first. Only the explicitly invoked smoke command reloads the model. Run a read-only probe in the isolated checkout, exercising reload, readiness, fresh session, required skill loading and JSON result collection.

Acceptance: same intended profile after reload; new session ID each time; explicit Unsloth provider/model routing despite existing MLX defaults; HTTP-200-with-error, readiness timeout, authentication rejection and busy Desktop generation handled correctly. No product implementation during the probe.

### C3: Single-task full workflow

Implement bounded orchestrator dispatch, plan audit, implementation, exact-diff review and verification. Pin task-specific validation argv in a reviewed execution manifest; do not scrape arbitrary fenced commands into shell execution. Enforce fmt/check/clippy/targeted tests in that order, require nonzero substantive test listings, and record existing warning baseline rather than requiring an invented warning-free project.

Acceptance: a fixture implementation passes all phases; a failing review returns to implementation; changed source invalidates review; zero-test filters, wrong-revision evidence, malformed results, missing deliverables and role-boundary edits cannot complete a task. For the live first campaign, reconcile m00-t02's existing implementation/report and missing acceptance before selecting successor work.

### C4: Rollover, interruption and restart

Implement token interception, periodic checkpoints, safe cancellation and resume. Use a deliberately small fake context budget to force multiple rollovers cheaply.

Acceptance: each continuation has a new session and observed reload; in-flight tools finish or are reconciled; restart after reload, during an edit, after a test and before DB commit cannot duplicate acceptance or lose the dependency cursor. Tool timeout and disconnected event stream terminate with durable diagnostics. Live rollover probe confirms token interpretation and safe boundary behavior on v2.3.0.

### C5: Overnight queue and dashboard

Enable multi-task scheduling only after C1-C4 pass. Add stop-after-current-phase, run deadline, three-attempt limits, no-progress detection, controller locking and a read-only localhost dashboard. Display milestone/task/phase, role, session ID, model profile, input/context tokens, estimation status, rollovers, last activity, evidence and blockers. A second controller must not acquire the same campaign/model lease.

Acceptance: dependency-respecting fixture campaign completes across restarts; one blocked branch permits another; unresolved D-05 prevents m06; repeated corrections stop without weakening tests. Verify the Mac remains awake for an explicitly launched overnight run; do not alter global sleep settings.

## Proposed CLI, not commands currently implemented

```text
python3 -m scripts.raft_controller scan
python3 -m scripts.raft_controller status
python3 -m scripts.raft_controller prepare --task m00-t02 --phase code_review
python3 -m scripts.raft_controller smoke --reload
python3 -m scripts.raft_controller run --manifest <authorized-run.toml>
python3 -m scripts.raft_controller resume --run <id>
python3 -m scripts.raft_controller stop --after-phase
```

## References and validation

- Project workflow: ../milestones/AGENT-WORKFLOW.md and ../milestones/README.md.
- Canonical role and skill inputs: `.agents/agents/*.md`, `.agents/skills/*/SKILL.md` (currently local/gitignored; deployment must check availability).
- OpenCode CLI: https://opencode.ai/docs/cli/ and https://opencode.ai/docs/api.
- Unsloth integration: https://unsloth.ai/docs/integrations/unsloth-start.
- Installed lifecycle schema: `studio/backend/models/inference.py`, LoadRequest/UnloadRequest in the local Unsloth installation. Resolve route prefix/auth from the installed app before using it; do not assume an inference API key authorizes lifecycle endpoints.

Every implementation slice must include its meaningful controller tests, then the repository-required ordered Rust checks. Fake-adapter tests establish controller behavior, not live model reliability or real Raft guarantees. This planning document changes no runtime behavior.
