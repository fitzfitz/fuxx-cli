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


def send(msg):
    text = json.dumps(msg)
    sent.write(text + "\n")
    sent.flush()
    agent.stdin.write(text + "\n")
    agent.stdin.flush()


def fill(value):
    if isinstance(value, str):
        return value.replace("$SESSION", session or "").replace("$CWD", args.cwd)
    if isinstance(value, list):
        return [fill(v) for v in value]
    if isinstance(value, dict):
        return {k: fill(v) for k, v in value.items()}
    return value


def answer(msg):
    method, params, rid = msg["method"], msg.get("params", {}), msg["id"]
    try:
        if method == "session/request_permission":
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


def pump_until(want_id, deadline, cancel_at):
    global session
    while time.time() < deadline:
        if cancel_at and time.time() >= cancel_at:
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
        elif msg.get("id") == want_id:
            sid = (msg.get("result") or {}).get("sessionId")
            if sid:
                session = sid
            return msg
    if want_id != -1:
        print("timed out waiting for id %s" % want_id, file=sys.stderr)
    return None


for n, step in enumerate(steps, start=1):
    params = fill(step.get("params", {}))
    if step["method"] == "session/load":
        session = params.get("sessionId")
    send({"jsonrpc": "2.0", "id": n, "method": step["method"], "params": params})
    cancel_at = time.time() + step["cancel_after"] if "cancel_after" in step else None
    reply = pump_until(n, time.time() + step.get("timeout", 300), cancel_at)
    print("%s -> %s" % (step["method"], "error" if reply is None or "error" in reply else "ok"), file=sys.stderr)

pump_until(-1, time.time() + 3, None)  # let trailing notifications land
agent.terminate()
print("session %s" % session, file=sys.stderr)
