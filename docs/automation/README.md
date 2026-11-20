# Local Unsloth task controller

The controller runs sequential OpenCode v2.3.0 sessions against Unsloth, reloading
the model before **every orchestrator and specialist session**, including context
continuations. Python 3.11+ and the installed OpenCode binary are the only runtime
dependencies. It does not require a cloud model or an additional agent framework.

Implemented commands: `scan`, `workspace`, `configure`, `prepare`, `preflight`,
`smoke`, `run`, `resume`, `status`, `dashboard`, `stop`, and `clear-stop`.

## Updating an existing campaign

Stop the old controller and dashboard with Ctrl-C in their respective terminals.
Run the updated module from the original repository root, using the terminal in
which `UNSLOTH_API_KEY` is set. Keep the existing campaign checkout and manifest.
The original module provides the updated controller code; the campaign remains
the isolated product checkout selected by `--repo`.

Test routing without advancing the task queue:

```bash
python3 -m scripts.raft_controller --repo /private/tmp/raft-campaign smoke \
  --manifest .raft-controller/run.toml --reload --dispatch
```

Expect `status: PASS`, `mode: dispatch`, `requests: 1`, and at most 8192 input
tokens. This probe reloads the model, validates the same settings as a normal
session, and requires the correct role/skill selection. It permits no tools and
uses at most 2048 output tokens and 180 seconds after reload. An oversize prompt,
extra generation, or tool request fails explicitly; the dispatcher never rolls
into a second session to continue reviewing code.

The one-generation budget is enforced by the controller gateway, not OpenCode's
`steps=1` option. That option inserts a trailing assistant "MAXIMUM STEPS REACHED"
prefill on the first call in v2.3.0; the observed Qwen response was a one-token,
empty stop. Dispatcher configuration therefore omits the harness step ceiling.
Each session now retains `completion.json` with its finish reason, token usage
and assistant text length. Empty completions fail explicitly with that diagnostic
path instead of only reporting a missing RAFT_RESULT marker.
The result parser accepts whitespace/newlines after `RAFT_RESULT`, including a
JSON object wrapped in Markdown fences. This changes presentation tolerance only;
the task, phase, verdict and role/skill selection still require validation.

Find the existing campaign ID with `status`, clear a previous stop flag if
needed, and resume that ID with the unchanged manifest:

```bash
python3 -m scripts.raft_controller --repo /private/tmp/raft-campaign status
python3 -m scripts.raft_controller --repo /private/tmp/raft-campaign clear-stop
caffeinate -i python3 -m scripts.raft_controller --repo /private/tmp/raft-campaign resume \
  --manifest .raft-controller/run.toml --run CAMPAIGN_ID
```

Resume preserves session/deadline budgets and product changes. For interrupted
old orchestrator sessions, the transcript remains on disk but is not injected
into a specialist's recovery packet. The next reviewer receives regenerated,
task-scoped review artifacts. A specialist's own interrupted work still receives
its saved recovery context.

Restart monitoring in a second terminal and refresh the browser:

```bash
python3 -m scripts.raft_controller --repo /private/tmp/raft-campaign dashboard
```

Open <http://127.0.0.1:8765>. The dashboard shows reload, startup, token counting,
waiting for inference, receiving a response, validation, and final session states,
with time in stage and last tool activity. Context data includes physical context,
the role input limit, request count and the number of bounded tool results. The
controller prints a heartbeat every 30 seconds while the harness is running and
prints each validation command when it starts. These stages report observed
activity; they do not estimate model completion time or distinguish prefill from
reasoning before the server sends response bytes.

## First campaign

Run these commands from the original repository root. The controller module stays
in that repository; `--repo` selects the isolated product checkout it operates on.

```bash
python3 -m scripts.raft_controller scan
python3 -m scripts.raft_controller workspace --destination /private/tmp/raft-campaign
```

The workspace command makes a local clone and copies the current tracked diff,
nonignored new files, and required `.agents/agents` and `.agents/skills` inputs.
It does not copy ignored credentials, datasets, runtime files, or `.opencode`
configuration. It records a content fingerprint and refuses a source tree that
changes during the copy. No user branch is committed, reset, merged or pushed.
Choose a persistent destination outside the source directory for a long campaign;
`/private/tmp/raft-campaign` is a convenient first smoke-test location.

Create an API credential in Unsloth Desktop and set `UNSLOTH_API_KEY` in this
terminal's environment. Do not put it in a manifest or commit it. The lifecycle
adapter requires access to `/api/inference/status`, `/unload`, `/load` and
`/chat/count_tokens`; an inference-only credential may not authorize those routes.
A 401/403 stops execution without attempting to extract Desktop session tokens.

When starting a dedicated Unsloth server for an external coding harness, add
`--disable-tools` to its existing launch command. This disables Unsloth's own
server-side executor; OpenCode's native file tools remain available according to
the controller's role permissions. Keep the intended model and load settings.
The controller additionally sends `enable_tools=false` and `mcp_enabled=false`
on every request and preserves the specialist's client-owned tool catalog. The
installed Unsloth routes that catalog through passthrough before applying the
process tool default. The dispatcher intentionally receives no tool catalog.
The global launch flag affects other Desktop/API clients sharing that server;
per-request control is what isolates this controller's requests.

Generate a nonsecret manifest from the currently loaded model:

```bash
python3 -m scripts.raft_controller configure --output .raft-controller/run.toml
python3 -m scripts.raft_controller --repo /private/tmp/raft-campaign preflight \
  --manifest .raft-controller/run.toml --online
```

`configure` reads model status and API model IDs; it does not reload. Review the
manifest. The supplied task policy adopts only `m00-t02` for code review, with
`m00-t01` accepted and `fbedbea` as its review base. Confirm the base describes the
implementation you intend to review. To start a new implementation task instead,
select `phase = "plan_review"` and name the accepted supplier task IDs. Task
packages are discovered without being marked accepted automatically.

The manifest pins your corrected settings: 131072 context, q4_0 KV, MTP, one
parallel slot, reasoning budget 768, batch 2048, micro-batch 1024, mmap, vision
disabled, GPU layers -1 and CPU MoE layers 0. Unsloth must report the expected
runtime verification fields after reload. Missing or mismatching fields are a
failure, not an implicit fallback. Other Unsloth defaults remain defaults; if you
use additional settings, add their load fields and corresponding verification
fields to the manifest before a live run.

Inspect a prompt without contacting the model:

```bash
python3 -m scripts.raft_controller --repo /private/tmp/raft-campaign prepare \
  --task m00-t02 --phase code_review
```

The first live probe explicitly reloads the model and makes a read-only request:

```bash
python3 -m scripts.raft_controller --repo /private/tmp/raft-campaign smoke \
  --manifest .raft-controller/run.toml --reload
```

Let your current Desktop agent finish before the probe or campaign. The adapter
first requests an unload with `force_cancel_active=false`; a busy backend must
refuse rather than terminate another conversation. Reloads affect the resident
model used by Desktop as well as the controller. Do not run competing clients
against the same model during a campaign.

Start the authorized queue after the smoke passes:

```bash
caffeinate -i python3 -m scripts.raft_controller --repo /private/tmp/raft-campaign run \
  --manifest .raft-controller/run.toml
```

`caffeinate` is optional and macOS-specific; it keeps this invocation awake without
changing global sleep settings. The controller prints the campaign ID and each
task/phase/session. The default deadline is eight hours; session and correction
budgets persist across resumes.

## Monitoring and recovery

In another terminal, from the original repository:

```bash
python3 -m scripts.raft_controller --repo /private/tmp/raft-campaign status
python3 -m scripts.raft_controller --repo /private/tmp/raft-campaign dashboard --port 8765
```

Open <http://127.0.0.1:8765>. The read-only dashboard shows tasks, phases, session
IDs, reload/profile hashes, exact input-token measurements, deadlines and run
status. Prompts, transcripts and model credentials are not served. Task handoffs
are local workflow data and can include code excerpts. This dashboard is intended
for a trusted local workstation, not public hosting.

The inference cards show server decode and prefill tokens/second when the backend
reports timings, output tokens, cached input tokens, time to first streamed output,
and request duration. Request output throughput divides reported output tokens by
elapsed request time, including prompt processing and network overhead; it differs
from server decode speed. Reasoning tokens are not added to completion tokens a
second time. Missing measurements appear as a dash, never an estimated token count
derived from characters or stream chunks. Usage is often available only when a
request finishes. Live samples are persisted at most once per second, with final
per-request receipts under each session's `metrics/` directory.

After updating the controller, restart only the dashboard with Ctrl-C and the same
dashboard command above, then refresh the page. Older sessions can show labelled
throughput from their last completed OpenCode step, including harness overhead.
New gateway measurements require requests from the updated controller; restart and
resume the campaign at a convenient stopping point to collect those measurements.

```bash
python3 -m scripts.raft_controller --repo /private/tmp/raft-campaign stop --after-phase
python3 -m scripts.raft_controller --repo /private/tmp/raft-campaign clear-stop
python3 -m scripts.raft_controller --repo /private/tmp/raft-campaign resume \
  --manifest .raft-controller/run.toml --run CAMPAIGN_ID
```

The stop flag takes effect at the next phase boundary. Ctrl-C ends the current
harness process group and retains state. Resume requires the same manifest,
retains all budgets, and reconstructs interrupted work from the last checkpoint.
It refuses to continue if a recorded harness PID may still be alive. Reconcile
that process before retrying; the controller does not kill an arbitrary reused
PID. A controller lease is inherited by the private harness process so a crashed
parent does not immediately permit another campaign to overlap it.

Task states `needs_decision`, `failed` and blocked dependencies are deliberately
visible. The runner continues other eligible branches. D-05 is required before
m06. Resolve a changed policy in a new reviewed run manifest; resume does not
silently rewrite authorization or reset attempts.
For a new run after source changes, create a new workspace snapshot from the
completed campaign (or integrate the changes before cloning again). A new run
does not silently adopt a checkout that differs from its recorded baseline.

## Execution guarantees and limits

- Every specialist phase gets the actual role body, required skill files, AGENTS.md, active
  TASK/PLAN, milestone brief and required supplier reports. Optional skills are
  constrained by the role's allowlist. The model is not expected to discover a
  role merely from its name.
- The dispatcher gets the actual orchestrator role, router skill and AGENTS.md,
  followed by a dispatch-only contract and structured routing metadata. TASK,
  PLAN, reports, source/diff paths and specialist recovery transcripts are omitted
  from this routing packet. All dispatcher tools are denied; its gateway also
  strips the tool catalog and permits one generation only.
- Native file edits are scoped to explicit task deliverables and role ownership.
  Shell, nested agents and other unapproved tools are denied. Validation commands
  run in the controller as argv, not through model-generated shell text. This is
  harness permission enforcement and post-session change auditing, not an OS
  sandbox against a compromised harness or malicious build script.
- Existing implementations require an explicit Git review base. New task runs
  capture baseline files before edits. Reviewers receive a generated diff and
  the exact current content fingerprint. Evidence writes do not invalidate their
  own source fingerprint.
- Review contents are restricted to declared task deliverables, TASK/PLAN/REPORT,
  and explicitly configured `tasks.<id>.supporting_paths`. Cargo.lock accompanies
  an owned Cargo.toml. A `review.json` manifest lists per-file patch paths and
  filenames/hashes of unrelated historical changes; unrelated diff bodies are
  omitted. Reviewers may read referenced specifications and supplier interfaces
  as context. They must not silently expand the review's change scope. Scope
  additions change the manifest and therefore require a new reviewed run rather
  than silently modifying an active run's authorization.
- Validation runs fmt, check, clippy, then explicitly configured behavioral tests.
  Cargo test listings and passing test counts must be nonzero. Existing Clippy
  warnings are retained; no lint suppression or test weakening is performed.
  Review/verification findings and failed checks route back for correction.
- The local HTTP gateway counts the actual assembled OpenAI messages and tools
  with Unsloth before forwarding each generation. At 85000 input tokens it asks
  for a handoff without tools; at 100000 it blocks generation and rotates from
  the saved transcript. Output and a 4096-token safety margin also constrain
  admission. A failed count stops the session instead of guessing.
- Specialist tool messages larger than 16000 UTF-8 bytes are saved in full under
  the session's `tool-results/` directory and replaced in context with an explicit
  archive reference and bounded excerpt. Counts apply to the resulting request.
  The model must inspect omitted source in smaller ranges; a truncated excerpt
  is not proof of a complete review. Read requests should use at most 200 lines.
- Every model request writes a checkpoint after previous tool results. A hard
  rollover or crash retains the last eight messages, bounded to 24000 characters,
  as recovery context. This is lossy historical data; the new session must inspect
  files and resolve uncertain actions. It does not promise perfect memory.
- A repeated malformed response, connection failure or ownership violation stops
  the run with retained diagnostics. It is not silently interpreted as success.
  Correction loops are bounded to three failures per task, and all sessions count
  against the run budget, including rollovers.
- No automatic push, merge or deletion of user work is implemented. Inspect the
  campaign checkout and evidence before integrating completed changes.

Runtime state is gitignored under the campaign's `.raft-controller/`: SQLite
journal, session packets, events, tokenizer checkpoints, model reload receipts,
baseline files and review diffs. Verifier evidence lives beside the task under
`evidence/controller-<run>-<attempt>/`. Implementer reports remain implementer-owned.

## Tests

```bash
python3 -m unittest discover -s scripts/raft_controller/tests -v
RAFT_TEST_OPENCODE=1 python3 -m unittest discover -s scripts/raft_controller/tests -v
```

The opt-in test invokes the installed OpenCode binary against a fake local model
server; it needs loopback socket permission. It never contacts or reloads the real
Unsloth model. Fake adapters establish controller behavior, not the reliability of
the Qwen model or the project's future Raft implementation.

The live reload/Qwen smoke requires your local API credential and is a separate
check. Do not claim a successful fake-server test establishes that live integration.
