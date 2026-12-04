#!/usr/bin/env python3
"""Drive an ACP agent over stdio from a steps file and record what it says (M11av Task 0).

Usage: python3 -I scripts/acp-probe.py --out RAW.jsonl --cwd DIR [--permission allow_once|allow_always|reject_once]
                                       STEPS.json -- PROGRAM [ARGS...]

STEPS.json is a list of requests to send in order, each {"method", "params"} plus optional
"cancel_after" (seconds: send session/cancel that long after this request) and "timeout" (seconds to
wait for its answer, default 300). "$SESSION" in params becomes the session id from the last
session/new or session/load; "$CWD" becomes --cwd.

The agent's own requests are answered as a client would: fs/* for real, terminal/* by running the
command for real (60 s cap), session/request_permission by --permission, anything else with -32601.
Writes the agent's stdout lines to RAW.jsonl, what was sent to RAW.sent.jsonl, stderr to RAW.stderr.
The output is raw: put it through `record-agent-fixture.py --scrub-file` before it becomes a fixture.
A recording tool only; fuxx never runs it.

--codex (M11ax): Codex's `codex app-server` dialect instead. "$SESSION" is the thread id (thread/start,
thread/resume); "$TURN" the last turn/start's turn id. A step may say "notify": true (send it without an id),
"until": "<method>" (after the answer, wait for that notification, e.g. "turn/completed") and
"interrupt_after": seconds (send turn/interrupt that long after the step). Approvals are answered by
--permission (allow_once → accept, allow_always → acceptForSession, reject_once → decline); a question
(item/tool/requestUserInput) by each question's first option.
"""
import argparse
import json
import os
import queue
import subprocess
import sys
import threading
import time

parser = argparse.ArgumentParser()
parser.add_argument("--out", required=True)
parser.add_argument("--cwd", required=True)
parser.add_argument("--permission", default="allow_once")
parser.add_argument("--codex", action="store_true")
parser.add_argument("steps")
parser.add_argument("command", nargs=argparse.REMAINDER)
args = parser.parse_args()
command = args.command[1:] if args.command[:1] == ["--"] else args.command
steps = json.load(open(args.steps))
stem = args.out[: -len(".jsonl")] if args.out.endswith(".jsonl") else args.out

agent = subprocess.Popen(command, cwd=args.cwd, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                         stderr=open(stem + ".stderr", "w"), text=True, bufsize=1)
lines = queue.Queue()


def read_stdout():
    for line in agent.stdout:
        lines.put(line)
    lines.put(None)


threading.Thread(target=read_stdout, daemon=True).start()
out = open(args.out, "w")
sent = open(stem + ".sent.jsonl", "w")
terminals = {}
session = None
turn = None
CODEX_DECISION = {"allow_once": "accept", "allow_always": "acceptForSession", "reject_once": "decline"}


def send(msg):
    text = json.dumps(msg)
    sent.write(text + "\n")
    sent.flush()
    agent.stdin.write(text + "\n")
    agent.stdin.flush()


def fill(value):
    if isinstance(value, str):
        return value.replace("$SESSION", session or "").replace("$TURN", turn or "").replace("$CWD", args.cwd)
    if isinstance(value, list):
        return [fill(v) for v in value]
    if isinstance(value, dict):
        return {k: fill(v) for k, v in value.items()}
    return value


def answer(msg):
    method, params, rid = msg["method"], msg.get("params", {}), msg["id"]
    try:
        if args.codex and method.endswith("/requestApproval"):
            result = {"decision": CODEX_DECISION.get(args.permission, "accept")}
        elif args.codex and method == "item/tool/requestUserInput":
            result = {"answers": {q["id"]: {"answers": [(q.get("options") or [{"label": ""}])[0]["label"]]}
                                  for q in params.get("questions", [])}}
        elif method == "session/request_permission":
            kinds = {o.get("kind"): o["optionId"] for o in params.get("options", [])}
            pick = kinds.get(args.permission) or next(iter(kinds.values()), None)
            outcome = {"outcome": "selected", "optionId": pick} if pick else {"outcome": "cancelled"}
            result = {"outcome": outcome}
        elif method == "fs/read_text_file":
            with open(params["path"]) as f:
                result = {"content": f.read()}
        elif method == "fs/write_text_file":
            os.makedirs(os.path.dirname(params["path"]), exist_ok=True)
            with open(params["path"], "w") as f:
                f.write(params["content"])
            result = {}
        elif method == "terminal/create":
            tid = "term-%d" % (len(terminals) + 1)
            run = subprocess.run([params["command"], *params.get("args", [])],
                                 cwd=params.get("cwd") or args.cwd, capture_output=True, text=True, timeout=60)
            terminals[tid] = (run.stdout + run.stderr, run.returncode)
            result = {"terminalId": tid}
        elif method == "terminal/output":
            text, code = terminals[params["terminalId"]]
            result = {"output": text, "truncated": False, "exitStatus": {"exitCode": code}}
        elif method == "terminal/wait_for_exit":
            result = {"exitCode": terminals[params["terminalId"]][1]}
        elif method in ("terminal/kill", "terminal/release"):
            result = {}
        else:
            send({"jsonrpc": "2.0", "id": rid, "error": {"code": -32601, "message": "method not found"}})
            return
        send({"jsonrpc": "2.0", "id": rid, "result": result})
    except Exception as e:  # a client-side failure, said back to the agent
        send({"jsonrpc": "2.0", "id": rid, "error": {"code": -32603, "message": str(e)}})


def pump_until(want_id, deadline, cancel_at, until=None):
    global session, turn
    while time.time() < deadline:
        if cancel_at and time.time() >= cancel_at:
            if args.codex:
                send({"jsonrpc": "2.0", "id": 9000, "method": "turn/interrupt",
                      "params": {"threadId": session, "turnId": turn}})
            else:
                send({"jsonrpc": "2.0", "method": "session/cancel", "params": {"sessionId": session}})
            cancel_at = None
        try:
            line = lines.get(timeout=0.5)
        except queue.Empty:
            continue
        if line is None:
            return None
        out.write(line if line.endswith("\n") else line + "\n")
        out.flush()
        try:
            msg = json.loads(line)
        except ValueError:
            continue
        if "method" in msg and "id" in msg:
            answer(msg)
        elif until and msg.get("method") == until:
            return msg
        elif msg.get("id") == want_id:
            result = msg.get("result") or {}
            sid = result.get("sessionId") or (result.get("thread") or {}).get("id")
            if sid:
                session = sid
            if (result.get("turn") or {}).get("id"):
                turn = result["turn"]["id"]
            if until and "error" not in msg:
                want_id = None
                continue
            return msg
    if want_id != -1:
        print("timed out waiting for id %s" % want_id, file=sys.stderr)
    return None


for n, step in enumerate(steps, start=1):
    params = fill(step.get("params", {}))
    if step["method"] == "session/load":
        session = params.get("sessionId")
    if step.get("notify"):
        send({"jsonrpc": "2.0", "method": step["method"], "params": params})
        continue
    send({"jsonrpc": "2.0", "id": n, "method": step["method"], "params": params})
    after = step.get("cancel_after", step.get("interrupt_after"))
    cancel_at = time.time() + after if after is not None else None
    reply = pump_until(n, time.time() + step.get("timeout", 300), cancel_at, step.get("until"))
    print("%s -> %s" % (step["method"], "error" if reply is None or "error" in reply else "ok"), file=sys.stderr)

pump_until(-1, time.time() + 3, None)  # let trailing notifications land
agent.terminate()
print("session %s" % session, file=sys.stderr)
