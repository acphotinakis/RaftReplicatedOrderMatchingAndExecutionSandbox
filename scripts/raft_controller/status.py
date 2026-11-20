"""Local read-only campaign status, without prompts or credentials."""

import json
import time
from collections.abc import Callable
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from typing import Any

from .metrics import read_metrics
from .state import State


def summary(state: State) -> dict[str, Any]:
    """Return task state and the latest persisted preflight usage."""
    sessions = state.rows("sessions")
    for session in sessions:
        metrics = read_metrics(state.directory / "sessions" / session["id"])
        if metrics is not None:
            session["metrics"] = metrics
        progress_path = state.directory / "sessions" / session["id"] / "progress.json"
        if progress_path.is_file():
            progress = json.loads(progress_path.read_text())
            progress["age_seconds"] = round(max(0, time.time() - progress["at"]), 1)
            progress["stage_seconds"] = round(
                max(0, time.time() - progress.get("stage_started", progress["at"])), 1
            )
            session["progress"] = progress
        native = state.directory / "sessions" / session["id"] / "native-session.json"
        if native.is_file():
            session["harness_id"] = json.loads(native.read_text())["id"]
        usage = state.directory / "sessions" / session["id"] / "usage.json"
        if usage.is_file():
            session["context_usage"] = json.loads(usage.read_text())
    activity_path = state.directory / "activity.json"
    return {
        "runs": [
            {key: value for key, value in row.items() if key != "manifest"}
            for row in state.rows("runs")
        ],
        "tasks": state.rows("tasks"),
        "sessions": sessions,
        "stop_requested": (state.directory / "stop-after-phase").exists(),
        "activity": (
            json.loads(activity_path.read_text()) if activity_path.is_file() else None
        ),
    }


def serve(
    directory: Path,
    port: int,
    on_ready: Callable[[ThreadingHTTPServer], None] | None = None,
) -> None:
    """Serve a polling dashboard bound exclusively to IPv4 loopback."""

    class Handler(BaseHTTPRequestHandler):
        def log_message(self, format: str, *args: Any) -> None:
            return

        def do_GET(self) -> None:
            if self.path == "/api/status":
                state = State(directory)
                try:
                    data = json.dumps(summary(state)).encode()
                finally:
                    state.close()
                content_type = "application/json"
            elif self.path == "/":
                data = DASHBOARD.encode()
                content_type = "text/html; charset=utf-8"
            else:
                self.send_error(404)
                return
            self.send_response(200)
            self.send_header("Content-Type", content_type)
            self.send_header("Cache-Control", "no-store")
            self.send_header("X-Content-Type-Options", "nosniff")
            self.send_header("Content-Length", str(len(data)))
            self.end_headers()
            self.wfile.write(data)

    with ThreadingHTTPServer(("127.0.0.1", port), Handler) as server:
        print(f"Dashboard: http://127.0.0.1:{server.server_port}", flush=True)
        if on_ready:
            on_ready(server)
        server.serve_forever()


DASHBOARD = """<!doctype html><meta charset="utf-8"><title>Raft task tracker</title>
<meta name="viewport" content="width=device-width,initial-scale=1">
<style>body{font:16px system-ui;margin:2rem auto;padding:0 1rem;max-width:960px;background:#101820;color:#e8eef3}
table{width:100%;border-collapse:collapse}td,th{text-align:left;padding:12px;border-bottom:1px solid #354551}
progress{width:100%;height:24px}pre{white-space:pre-wrap;overflow-wrap:anywhere}h1{font-size:2rem}
.muted{color:#b8c6d1}section{background:#1b2832;padding:20px;border-radius:12px;margin:24px 0}
.metrics{display:grid;grid-template-columns:repeat(auto-fit,minmax(180px,1fr));gap:12px}.metric{background:#243743;border-radius:8px;padding:14px}.metric strong{display:block;font-size:1.6rem;margin-top:6px}.metric span{color:#b8c6d1;font-size:.85rem}</style>
<h1>Raft task tracker</h1><p id="run" role="status">Loading campaign...</p>
<section><h2>Current session</h2><p id="session">No sessions yet</p><p id="activity" role="status"></p>
<label for="context" id="usage">Context usage unavailable</label>
<progress id="context" max="131072" value="0"></progress></section>
<section><h2>Inference metrics</h2><p id="metric-source" class="muted">Waiting for measurements</p>
<div class="metrics" id="metrics"></div>
<p class="muted">Server decode and prefill rates use backend timings. Request throughput includes prompt processing and network time. Rates appear only when real token counts are reported; stream chunks are not counted as tokens.</p></section>
<h2>Tasks</h2><table><thead><tr><th>Task</th><th>Phase</th><th>Corrections</th></tr></thead><tbody id="tasks"></tbody></table>
<details><summary>Execution details</summary><pre id="details"></pre></details>
<p class="muted">Local, read-only view. Refreshes every two seconds.</p><script>
const el=id=>document.getElementById(id);
const metricFields=[['generation_tps','Server decode',' tok/s'],['prefill_tps','Server prefill',' tok/s'],['request_output_tps','Request output throughput',' tok/s'],['output_tokens','Reported output tokens',''],['first_output_seconds','First streamed output',' s'],['elapsed_seconds','Request duration',' s'],['cached_tokens','Cached input tokens','']];
function renderMetrics(m){el('metrics').replaceChildren();el('metric-source').textContent=m?`${m.source==='harness_step'?'Last completed OpenCode step (includes harness overhead)':'Request '+m.request_index+' - '+m.status} - token source: ${m.output_source??'awaiting usage'}${m.updated_at?' - sample '+Math.max(0,Date.now()/1000-m.updated_at).toFixed(0)+'s ago':''}`:'Waiting for measurements';
for(const [key,label,unit] of metricFields){const box=document.createElement('div');box.className='metric';const name=document.createElement('span');name.textContent=label;const value=document.createElement('strong');const n=m?.[key];value.textContent=typeof n==='number'&&Number.isFinite(n)?n.toLocaleString(undefined,{maximumFractionDigits:key.endsWith('_tokens')?0:2})+unit:'\u2014';box.append(name,value);el('metrics').append(box)}}
async function refresh(){try{const r=await fetch('/api/status');const s=await r.json();
const run=s.runs.at(-1);el('run').textContent=run?`Campaign ${run.status} - ${run.sessions} sessions${s.stop_requested?' - stopping after current phase':''}`:'No campaign started';
el('tasks').replaceChildren();for(const task of s.tasks.filter(t=>t.run_id===run?.id)){
const row=document.createElement('tr');for(const value of [task.id,task.phase,task.failures]){
const cell=document.createElement('td');cell.textContent=value;row.append(cell)}el('tasks').append(row)}
const session=s.sessions.at(-1);if(session){el('session').textContent=`${session.task_id} / ${session.role} / ${session.status}`;
renderMetrics(session.metrics);
const p=session.progress;el('activity').textContent=p?`${p.stage.replaceAll('_',' ')} - ${p.stage_seconds}s in stage${p.last_tool?' - last tool: '+p.last_tool+' ('+p.last_tool_status+')':''}`:'Stage information unavailable for this older session';
if(s.activity?.stage==='validating'&&s.activity.at>(p?.at??0))el('activity').textContent='Validating: '+s.activity.command.join(' ');
const u=session.context_usage;if(u){el('context').max=u.context;el('context').value=u.input_tokens;
el('usage').textContent=`${u.input_tokens.toLocaleString()} / ${u.context.toLocaleString()} input tokens (${(100*u.input_tokens/u.context).toFixed(1)}%) - role input limit: ${(u.input_limit??u.context).toLocaleString()} - requests: ${u.requests}${u.trimmed_tool_results?' - bounded tool results: '+u.trimmed_tool_results:''}`}}
el('details').textContent=JSON.stringify(s,null,2)}catch(e){el('run').textContent='Status unavailable'}}
renderMetrics(null);refresh();setInterval(refresh,2000)</script>"""
