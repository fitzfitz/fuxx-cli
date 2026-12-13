---
tags: [development, input, research]
---

> [!note] Input (2026-12-11). A research agent ran one small background command on each agent and path fuxx supports
> and recorded what fuxx is sent. **Decided 2026-12-13:** the nine open questions below were answered with the
> recommended picks ("go") and folded into M11bj ("1 yes"); see `docs/superpowers/specs/2026-12-10-one-door-design.md`
> "Background shells, per agent", [[12 - Scope]] and [[40 - Roadmap]].

# Background shells for every agent: what each agent sends

*Written 2026-12-11 by a research agent. No product code was changed. Each cell in the tables is marked:*
- ***V*** (verified): *seen in a real run on this Mac. The runs used Claude Code 2.1.345, `claude-agent-acp` 0.114.0
  (Claude Agent SDK 0.3.333, ACP SDK 2.12.0), agy 1.5.26, Codex 0.174.0, Gemini CLI 0.72.0 and opencode 1.19.6.*
- ***U*** (unverified): *read in the agent's own source, its changelog or the protocol docs, but not triggered.*

## The problem

You opened a Native Claude tab (the ACP path) and Claude ran a command with `run_in_background`. fuxx showed the
call's row as finished (green dot) and the turn as Done. There was no shells tab (`▣ 1/1`), no "running in the
background · 4m 12s" row, and no banner when the command ended. You had no way to see that the shell was still
running. You want this solved for every agent fuxx supports.

fuxx already has a model for background shells that works with any agent. Chore 16 of [[93 - Milestone 11ar - Subagents]]
added the events `Event::ShellStarted` and `Event::ShellEnded` (`crates/fuxx/src/providers/mod.rs:741-756`) and the
■ action `Action::StopShell` (`mod.rs:1055`). The conversation keeps the shells (`agent_shells.rs`,
`agent_conversation.rs:481-510`). On screen there is the shells tab and its popover, the "running in the background"
row, and the end banner. **Only Claude's stream-json path sends these events**
(`crates/fuxx/src/providers/claude/shells.rs`). No other path does.

## Which way fuxx runs each agent today

- **Claude and agy** have two ways in:
  - Terminal Agentic: their stream-json. This is the **default** (`agent-protocol = terminal`, `providers/protocol.rs:113-141`).
  - Native: ACP, through `claude-agent-acp` or `agy acp`.
- **Codex** runs only the Native way, over its own `codex app-server` (`crates/fuxx-codex`).
- **Gemini** (`gemini --acp`), **opencode** (`opencode acp`) and any agent you add with `custom-agent` run only over
  ACP (`providers/protocol.rs:70-77`, [[96 - Milestone 11ax - More Agents]]).

## One thing that affects every agent

When a turn ends, fuxx marks every call row that is still running as finished. `Conversation::settle()`
(`agent_conversation.rs:1441-1478`) runs on `TurnDone` and sets `running = false`, and the row shows as done.

Some agents keep the call's own status at "running" for as long as the shell runs: agy's daemon commands and Codex.
fuxx turns those rows green at Done. A later `ToolFinished` still updates the row, but the shell is already
invisible by then. This explains the green dot on more than just Claude.

## What the agents give (Claude and agy)

| | Claude, stream-json (default) | Claude, Native (ACP) | agy, stream-json (default) | agy, Native (ACP) |
|---|---|---|---|---|
| Has background commands | Bash `run_in_background: true` (V) | the same Bash call (V) | `run_command` that passes its `WaitMsBeforeAsync` (≤ 10 s, the model sets it); a dev server sets `IsDaemon: true` (V) | the same `run_command` (V) |
| Start signal | `system task_started` {task_id, tool_use_id, description, `is_backgrounded: true`, `task_type: local_bash`} + `background_tasks_changed`; the result names the output file (V) | **as fuxx connects today:** only the call: `rawInput.run_in_background: true`, `_meta.claudeCode.toolResponse.backgroundTaskId`, then status `completed` with the "Command running in background with ID … Output is being written to …" text (V). With extras, see "Claude Native" below | the `run_command` step stays `ACTIVE`; only the transcript says "running as a background task with task id `<conv>/task-2`" and names the log (V) | the call stays `in_progress` (V) |
| Output | a file `…/tasks/<id>.output`, growing (V); no stream | the same file (V); live output of a background shell only in the adapter's ACP v2 core (U, source) | a log `~/.gemini/antigravity-cli/brain/<conv>/.system_generated/tasks/task-N.log`, growing (V); not on the stream | the same log, named only in the model's words (V) |
| End signal | `task_updated` + `task_notification` {status completed/failed/killed, `output_file`, summary "… (exit code 0)"} (V) | **today: none for the shell.** Only Claude's wake turn shows it (V) | non-daemon: the step goes `DONE` with "Command exited with code 0" (V). Daemon: **nothing on the stream**; the transcript gets a `SYSTEM_MESSAGE` `sender=<conv>/task-2 … finished with result` (V) | the call goes `completed` with `rawOutput.exit_code` (V) |
| Turn and wake-up | the turn ends at once; when the shell ends, Claude starts its own turn (a new `init` … `result`) (V) | the prompt ends at once; Claude's own turn comes as chunks plus a `usage_update` with `_meta._claude/origin.kind: "task-notification"` (V) | non-daemon: the turn waits, so `result` comes only after the shell and the model's reply. The reply "started" is **held back** until the shell ends (V). Daemon: `result` at once; the model's wake reply goes only to the transcript (V) | non-daemon: `session/prompt` stays open until the shell ends (20 s and 100 s runs) (V). Daemon: the prompt ends at once, and the end and the wake reply arrive outside any prompt (V) |
| Stop one | control request `stop_task {task_id}` (V, chore 16) | only with the AIR extra: `_session/async_task/stop` (V); otherwise none | none from fuxx; the model's own `manage_task kill` (U, agy changelog) | none; cancelling or closing the session stops them (U, agy changelog) |
| Dies with the process | yes: the output file ended in `[killed]` when the CLI quit (V, Native run) | the same (V) | U | U (changelog: closing stops them) |
| Reopened conversation | Claude starts its own turn saying the shell "didn't finish before the previous session ended" (V on Native; U on stream-json) | the replay shows the call as `completed`; finished shells are replayed only with the AIR extra; then the same turn of Claude's own (V) | U | U |
| What fuxx does today | `providers/claude/shells.rs` → `ShellStarted`/`ShellEnded`; ■ → `stop_task` (`claude.rs:2273`) | green row; ■ writes nothing (`acp/actions.rs:84`); the wake turn is closed by the "own turns" chore (`fuxx-acp/src/session/updates.rs:93-99`) | a running row until `result`, then `settle()` makes it green; ■ writes nothing (`agy.rs:1135`) | the same green row at Done. **From the code (not run in the app):** the late update and the wake reply start an "own turn" (`updates.rs:22-33`), which only Claude's `usage_update` ends, so the tab may keep working until your next message |

## What the agents give (Codex, Gemini, opencode, any ACP agent)

| | Codex (`app-server`) | Gemini (ACP) | opencode (ACP) | A generic ACP agent |
|---|---|---|---|---|
| Has background commands | yes: `exec_command` returns at `yield_time_ms` and the process keeps running (a "background terminal") (V) | `run_shell_command` with `is_background: true` (V) | **no**: its bash tool tells the model to use `&`; the model ran `nohup … & disown` (V) | v1 (what fuxx speaks): no such idea, only tool call statuses. v2 preview: a `background` list (U, schema/docs) |
| Start signal | `item/started` `commandExecution` {id, command, cwd, `processId`, `source: unifiedExecStartup`, status `inProgress`} (V) | the call `completed` at once: "Command moved to background (PID: 72301). Output hidden. Press Ctrl+B to view." (V) | the call `completed` at once with "(no output)" (V) | v2: the call lists a terminal; `state_update.background` [{type terminal, terminalId}] (U) |
| Output | live `item/commandExecution/outputDelta`, also after the turn (V); no file | a log `~/.gemini/tmp/background-processes/background-<pid>.log`, growing (V) | none (sent to `/dev/null` by the model) (V) | v2: `terminal_output_chunk` (base64) and `terminal_update.output` (U) |
| End signal | `item/completed` (old turn id) {status, `exitCode`, durationMs, aggregatedOutput} (V) | **none** to the host (V, 40 s); the model gets a note only when `backgroundCompletionBehavior` is not the default `silent` (U, source) | none (V) | v2: `terminal_update.exitStatus` {exitCode, signal} (U) |
| Turn and wake-up | `turn/completed` at once while the item is still `inProgress`; **the model is not woken** (V) | the turn ends at once; no wake-up (V) | the turn ends at once (V) | v2: the session goes `idle` while the list is not empty (U) |
| Stop one | experimental `thread/backgroundTerminals/terminate {threadId, processId}` → `{terminated: true}`, then `item/completed` status `failed`, exitCode -1 (V). There are also `…/list` (itemId, processId, command, cwd, osPid, cpu, memory) and `…/clean` (V) | none from fuxx (the model has `list_background_processes` / `read_background_output`) (U, source) | none | v2: `terminal/cancel` when the terminal has `capabilities.cancel` (U) |
| Dies with the process | when the whole process group gets SIGTERM, which is what fuxx does (`agent_process.rs`): yes (V). When only the server is SIGKILLed, the shell is orphaned and keeps running (V) | U | no: the model detaches it on purpose (V) | v2: closing the session stops it (U) |
| Reopened conversation | `thread/resume` said nothing about the command (V) | U | n/a | v2: `session/resume` replays, then a fresh `background` list (U) |
| What fuxx does today | `fuxx-codex/src/session/items.rs:224` → `ToolStarted`; `turn/completed` → `settle()` makes it green; the later `item/completed` → `ToolFinished` (items.rs:241); `outputDelta` and the background-terminal methods aren't used | green row; nothing more | green row; nothing more | fuxx sends `protocolVersion: 1` and declares neither the terminal extension nor AIR (`fuxx-acp/src/wire/types.rs:213-231`) |

## Claude Native: three ways to get the signals (all three were run)

With what fuxx declares today, the adapter sends nothing about the shell after its call. It sends more when fuxx
asks for it at `initialize` or `session/new`:

1. **AIR "async tasks"** (JetBrains' extension). fuxx declares
   `clientCapabilities._meta.jetbrains.air = {version: 1, capabilities: ["asyncTasks"]}`. Then fuxx gets:
   - `async_task_spawned` {asyncTaskId (= Claude's task id), name, `taskType: "shell"`, description, `canStop`, toolCallId}
   - `async_task_progress` {outputFilePath}
   - on the Bash call: `_meta.jetbrains.air.asyncTasks.backgrounded: true`
   - `async_task_state_update` {state completed / failed / stopped}
   - a separate "Claude is working" task for its wake turn, whose description carries the summary "… completed (exit code 0)"

   ■ is `_session/async_task/stop {sessionId, asyncTaskId}` → `{stopped: true}`, then state `stopped` and a `notice`
   "Task stopped by user". On a reload, finished shells are replayed and still-running ones are not (their process
   is gone). All of this is V.

   The costs:
   - The adapter then treats fuxx as JetBrains AIR, and other output changes too. For example, a running
     foreground command's output is no longer streamed (`v1/background-work.js`), and the call's input gets an AIR
     shape (V, seen in the captures).
   - The state update for a completed shell lost its summary, so the exit code is only in the wake task (V).
2. **Zed's terminal extension** (`_meta.terminal_output` / `terminal_output_delta`). The Bash call gets a terminal
   (`terminal_info`). A background call's terminal stays open, and it gets `terminal_exit` (exit code `null`) when
   the shell ends (V). Nothing is streamed while a background shell runs in ACP v1: the adapter streams only
   *foreground* commands (V). This corrects [[Idea Pool]] "Live output of background shells". It has no stop.
3. **Claude's raw messages.** fuxx sends `session/new` `_meta.claudeCode.emitRawSDKMessages` with a filter
   (`task_started`, `task_updated`, `task_notification`, `background_tasks_changed`). The adapter then forwards
   exactly the stream-json messages as `_claude/sdkMessage` notifications (V), so today's `claude/shells.rs` reader
   could read them as they are. It has no stop.

## What this means for the design

**The shape every agent can map to.** The current `ShellStarted {id, call, description, command, output}` and
`ShellEnded {id, end, output}` already fit. They would need four optional additions:
- an **exit code** (Codex, agy and Claude's summary give one; Gemini and Zed's terminal don't)
- **live output** pushed by the agent (only Codex)
- whether ■ works for this shell
- for Gemini, a **PID**

The id is the agent's own:
- Claude's task id
- Codex's `processId` (or the item id)
- agy's `<conv>/task-N` (or the ACP call id)
- Gemini's PID

**One rule covers three paths with no agent knowledge.** On agy Native (daemon), Codex, and agy stream (daemon),
the call itself stays "running" past the end of the turn. "A call still running when its turn ends is a background
shell" would make those rows and the shells tab correct. It would change only what `settle()` does to such rows.
Claude Native, Gemini and opencode mark the call done at once, so they need the agent's extra signals or nothing
can be shown.

**What differs per agent:**

| | Start and end | Exit code | Output | ■ Stop | Wake-up turn |
|---|---|---|---|---|---|
| Claude, stream-json | ✓ (today) | ✓ (summary) | file | ✓ `stop_task` | ✓ (Claude's own turn) |
| Claude, Native | needs one of the three extras | AIR: wake task only; raw: ✓ | file | only with AIR | ✓ (closed by `usage_update`) |
| agy, stream-json | the ACTIVE step plus its transcript (as subagents do, note 93) | ✓ (step or transcript) | log file | ✗ | non-daemon: inside the turn; daemon: transcript only |
| agy, Native | the call's own status | ✓ `rawOutput.exit_code` | log file (only in the model's words) | ✗ (cancel or close stops all) | daemon: comes outside a prompt, with no `usage_update` |
| Codex | the item's own status | ✓ | live deltas, no file | ✓ experimental `backgroundTerminals/terminate` | ✗ none |
| Gemini | start only (a PID in the text); the end could be found only by watching the PID | ✗ | log file by PID | only by killing the PID itself | ✗ (silent by default) |
| opencode | ✗ nothing to see | ✗ | ✗ | ✗ | ✗ |

**Two side findings:**
- The agy non-daemon stream path holds the model's later steps back until the shell ends. Today a 20-second shell
  shows as a 20-second running row with the reply arriving late. That is honest, but it is not "in the background".
- The agy daemon path ends the turn and then wakes up outside it, on stream-json and Native alike. Native fuxx may
  leave such a turn open (see the agy Native row above).

## Open questions only you can decide

1. **Claude Native:** which way?
   - AIR async tasks: everything, including ■, but fuxx presents itself as JetBrains AIR, and that changes other output.
   - Claude's raw messages: reuses today's reader, but no ■.
   - Zed's terminal extension: an end signal only.
   - Raw messages for the signals plus ■ through AIR is possible only if AIR is declared anyway.
2. **Codex:** use the experimental `thread/backgroundTerminals/list` / `terminate` for ■ and the list? fuxx already
   opts in to the experimental API.
3. **The general rule:** should a call that is still running at the end of its turn count as a background shell for
   every agent, ahead of per-agent code?
4. **agy stream-json:** follow its transcript for the start, the log, the end and the daemon's wake reply, as
   subagents do? Or leave the stream path as it is and point to Native?
5. **Gemini:** show its shells by watching the PID and its log file (no exit code), and stop one by killing that PID?
   That means fuxx would kill a process it didn't start. Or leave Gemini out?
6. **opencode:** it has no background shells. Say "not supported" and nothing more?
7. **agy's wake-up after a daemon ends** comes with no `usage_update`. How should fuxx end that turn: on the next
   idle moment, or on a timer?
8. **Live output:** in scope? Codex pushes it; Claude, agy and Gemini only have files that fuxx can follow (the
   popover already reads the last lines of Claude's file).
9. **On reopen:** should a shell that was running when fuxx closed show as "stopped" in the reopened conversation?
   Claude says so itself; the others say nothing.

## Evidence and what's kept

- **Runs:** one small turn per agent and path, each starting `echo start; sleep N; echo done` in the background
  (haiku for Claude, `gemini-3.5-flash-lite` for Gemini, because the default model's free quota was 0). Extra runs:
  Claude Native with each of the three extras, an AIR ■ stop, a killed process and its reload; agy with a 100-second
  shell and a daemon on both paths; Codex with list and terminate, a killed server and a resume, and a process-group
  SIGTERM. Claude stream-json was also re-run on 2.1.345 and matches the chore 16 recording
  (`claude-background-shells.jsonl`, 2.1.331).
- **Kept as fixtures** (trimmed, private details removed, paths as `/tmp/fx` and `~`), for the milestone's tests:
  - `crates/fuxx-acp/tests/fixtures/`:
    - `acp-claude-background.jsonl` (as fuxx connects today)
    - `-tasks.jsonl` (AIR)
    - `-stop.jsonl` (AIR ■)
    - `-raw.jsonl` (raw messages)
    - `-load.jsonl` (reload after the process died)
    - `acp-agy-background.jsonl` and `acp-agy-background-daemon.jsonl`
    - `acp-gemini-background.jsonl`
    - `acp-opencode-background.jsonl`
  - `crates/fuxx-codex/tests/fixtures/codex-background.jsonl` and `codex-background-stop.jsonl`
  - `crates/fuxx/src/providers/fixtures/agy-background.jsonl` and `agy-background-daemon.jsonl` (stream-json)
- **Not checked:**
  - agy and Gemini on a reload
  - agy's ■ (it has none for the host)
  - Gemini's `backgroundCompletionBehavior` settings
  - ACP v2 in a real run (the Claude adapter has a v2 core, but fuxx speaks v1)
  - how the agy daemon's late wake-up actually looks in the fuxx app (read from the code only)
- **Sources read:**
  - the adapter's `dist/async-tasks.js`, `air-extension.js`, `tool-calls/background.js`, `v1/background-work.js` and
    `v1/async-task-stop.js`
  - the ACP SDK 2.12.0 schemas (v1 and v2)
  - Context7 (`/agentclientprotocol/agent-client-protocol`: the v2 Background Work RFD)
  - `codex app-server generate-json-schema --experimental`
  - Gemini CLI's bundled `ShellExecutionService`
  - agy's built-in changelog
