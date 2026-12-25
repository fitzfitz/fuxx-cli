# M11bd Network Monitor Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans (the user's build mode, AGENTS.md) to
> implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** The resources popover gets a Network view: per tab (and fuxx's own), connections now, bytes sent and
received as fuxx saw them, and a tab opened to its hosts.

**Architecture:** `fuxx_term::network` (GPUI-free) reads `nettop` into flows, keeps a `Ledger` that adds each
connection's growth read to read per owner and per host, writes bytes, and looks up an address's reverse name. M11bb's
background read (`resources_watch::refresh_resources`) runs `flows` with its sample and `lsof`;
`status_bar/network_watch.rs` notes them in the ledger with owners from that same sample and asks for new names. The
resources popover's tree walk is pulled out of `pop_rows` and shared by `status_bar/network_rows.rs`;
`status_bar/network_popover.rs` draws the Network view's rows; the header gets a `Resources   Network` switch.

**Tech Stack:** Rust, GPUI (pinned), `/usr/bin/nettop`, `/usr/bin/dscacheutil`.

**Spec:** `docs/superpowers/specs/2026-12-25-network-monitor-design.md`

## Global Constraints

- No new crates or dependencies.
- `/usr/bin/nettop -n -L 1 -x -m tcp -J bytes_in,bytes_out`, capped at 2 s (`GIT_CAP`); exit 0 read, anything else
  failed (the last numbers stay). `out` is sent, `in` received.
- `/usr/bin/dscacheutil -q host -a ip_address <ip>`, capped at 2 s; asked once per address per session, at most 4
  (`NAMES_PER_READ`) per read, off the UI thread.
- Skipped flows: listening (`*` remote), loopback remotes (`127.0.0.0/8`, `::1`), lines that don't parse. IPv4-mapped
  IPv6 reads as IPv4. A process line's pid is after its last `.`.
- No timer of its own: `nettop` rides M11bb's read (every `RESOURCES_REFRESH` = 5 s, window seen, status bar on, not
  frozen).
- A host is listed while it has a connection now or for `RECENT` = 5 min after it last moved; its bytes stay in its
  owner's totals after it leaves the list. Hosts: largest sent first, then by address.
- Workspaces and tabs in the Network view: the Resources view's order and opened rows (one shared walk).
- Copy, verbatim: header words `Resources`, `Network`; columns `Now`, `Sent`, `Received`; foot
  `Counted every 5 s while fuxx's window is shown: a connection shorter than that can be missed.`; its hover
  `Connections to this Mac itself (localhost, a local proxy) aren't counted.`; fuxx's row `fuxx`.
- `bytes_text`: `0 B`…`1023 B`, whole `KB` below 1 MB, one-decimal `MB` / `GB` (1024-based, as `memory_text`).
- Files ≤ 800 lines for new ones; an existing file may not grow > 50 lines net (`scripts/check-file-size.sh`).
- Tests in sibling `*_tests.rs` / `tests.rs` files; per-task gate `scripts/gate.sh`; no screenshot runs per task.
- Fixtures made up (documentation addresses `192.0.2.x`, `198.51.100.x`, `203.0.113.x`, `2001:db8::/32`), never this
  Mac's real addresses. Never "ACP" in user-facing text. Commits as the repo's configured email, no AI trailer, files
  staged by name.

## Review Focus

1. A connection that closed between two reads: its owner's and host's totals don't drop. → Task 2
   `a_closed_connection_keeps_its_totals`.
2. A connection whose counts went down (a reused port/pid): counted afresh, never a negative or a wrap. → Task 2
   `counts_going_down_start_over`.
3. `nettop` failing or missing: no panic, the last numbers stay. → Task 1 `read_flows_failed_is_none`, Task 3
   `failed_read_keeps_the_ledger`.
4. A tab closed: its row and its hosts go, nothing of it kept. → Task 2 `retain_drops_a_gone_owner`, Task 3
   `failed_read_keeps_the_ledger` (the read retains the live owners).
5. An address with no reverse name, or a slow resolver: the address shows; each asked once, at most 4 a read. →
   Task 3 `names_asked_once_at_most_four`, `label_is_the_name_else_the_address`.

---

### Task 1: Read the flows; bytes and names

**Files:**
- Create: `crates/fuxx-term/src/network/mod.rs` (the door), `network/nettop.rs`, `network/nettop_tests.rs`,
  `network/tests.rs`, `network/fixtures/nettop.txt`
- Modify: `crates/fuxx-term/src/lib.rs` (`pub mod network;`)

**Interfaces:**
- Produces: `#[derive(Clone, Debug, PartialEq, Eq)] pub struct Flow { pub pid: u32, pub local: SocketAddr, pub remote: SocketAddr, pub sent: u64, pub received: u64 }`;
  `#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)] pub struct Traffic { pub sent: u64, pub received: u64 }`;
  `pub fn parse_nettop(text: &str) -> Vec<Flow>`; `pub fn flows(pids: &[u32]) -> Option<Vec<Flow>>` (blocks);
  `pub(crate) fn read_flows(ran: Ran, pids: &[u32]) -> Option<Vec<Flow>>`; `pub fn bytes_text(bytes: u64) -> String`;
  `pub fn parse_name(text: &str) -> Option<String>`; `pub fn reverse_name(ip: IpAddr) -> Option<String>` (blocks).

- [ ] **Step 1: Write the failing tests** (`nettop_tests.rs`, `tests.rs`) over the fixture: process lines `node.4100`
  and `EABackgroundSer.4200`; under the first `tcp4 192.168.0.5:50000<->203.0.113.7:443,1200,3400,`,
  `tcp6 2001:db8::5.50001<->2001:db8::9.443,10,20,`, a listening `tcp4 *:3000<->*:*,,,`, loopback
  `tcp4 127.0.0.1:50002<->127.0.0.1:8080,5,5,` and `tcp6 ::1.50003<->::1.9000,5,5,`, IPv4-mapped
  `tcp6 ::ffff:192.168.0.5.50004<->::ffff:198.51.100.3.443,7,8,`, a junk `tcp4 nonsense,,,`; under the second
  `tcp4 192.168.0.5:50005<->192.0.2.1:5223,1,2,`.
  - `parses_connections_under_their_process`: 4 flows; the first
    `Flow { pid: 4100, local: 192.168.0.5:50000, remote: 203.0.113.7:443, sent: 3400, received: 1200 }`.
  - `ipv6_port_after_the_last_dot`: a flow with remote `[2001:db8::9]:443`.
  - `skips_listening_loopback_and_junk`: no remote on port 3000, 8080 or 9000; 4 flows in all.
  - `mapped_ipv6_reads_as_ipv4`: a flow with remote `198.51.100.3:443` as `IpAddr::V4`.
  - `cut_short_name_pid_after_last_dot`: the last flow's pid is 4200.
  - `read_flows_keeps_the_pids_asked`: `read_flows(Ran::Exited(Some(0), fixture), &[4200])` → one flow, pid 4200.
  - `read_flows_failed_is_none`: `Ran::Exited(Some(1), _)`, `Ran::TimedOut`, `Ran::Failed` → `None`.
  - `bytes_text_units`: `0 → "0 B"`, `1023 → "1023 B"`, `1024 → "1 KB"`, `12_800 → "13 KB"`, `1_048_576 → "1.0 MB"`,
    `2_202_009 → "2.1 MB"`, `1_073_741_824 → "1.0 GB"`.
  - `parse_name_first_name`: `"name: sm-in-f95.1e100.net\nip_address: 192.0.2.1\n\n"` → `Some("sm-in-f95.1e100.net")`;
    `""` → `None`.
  - `flows_runs_on_this_mac` (the real tool): with a loopback connection the test holds to its own `TcpListener`,
    `flows(&[std::process::id()])` is `Some(v)` and no flow in `v` has a loopback remote.

- [ ] **Step 2: Run them to see them fail** — `cargo test -p fuxx-term network` → doesn't compile (no `network`).

- [ ] **Step 3: Implement** `parse_nettop` in `network/nettop.rs` (IPv4 `a.b.c.d:port`; IPv6 `addr.port`, split at
  the last `.`; `*` → skipped) and in `network/mod.rs` `flows` = `read_flows(run_capped_outcome(nettop, None, GIT_CAP), pids)`,
  `reverse_name` = `run_capped_bytes` of `dscacheutil` then `parse_name`, `bytes_text`. Module doc: what `nettop`
  shows, and that a process's counts cover only its open connections (the spec's fact).

- [ ] **Step 4: Run them** — `cargo test -p fuxx-term network` → all pass.

- [ ] **Step 5: Commit** — `feat(network): read each process's TCP connections and their bytes (M11bd)`.

### Task 2: The ledger

**Files:**
- Create: `crates/fuxx-term/src/network/ledger.rs`, `network/ledger_tests.rs`
- Modify: `crates/fuxx-term/src/network/mod.rs` (`pub use ledger::{Host, Ledger, RECENT};`)

**Interfaces:**
- Consumes: `Flow`, `Traffic` (Task 1); `fuxx_term::resources::Owner<T>`.
- Produces: `pub const RECENT: Duration` (5 min); `#[derive(Clone, Debug, PartialEq)] pub struct Host { pub ip: IpAddr, pub traffic: Traffic, pub now: u32, pub active: bool }`;
  `pub struct Ledger<T>` (`Default`); `impl<T: Clone + Eq + Hash> Ledger<T>`:
  `pub fn note(&mut self, flows: &[Flow], owner_of: impl Fn(u32) -> Option<Owner<T>>, now: Instant)`,
  `pub fn retain(&mut self, keep: impl Fn(&Owner<T>) -> bool)`, `pub fn owner(&self, o: &Owner<T>) -> (Traffic, u32)`
  (totals, connections now), `pub fn hosts(&self, o: &Owner<T>) -> Vec<Host>` (the listed ones, largest sent first,
  then by address), `pub fn addresses(&self) -> Vec<IpAddr>` (every listed host's, deduped).

- [ ] **Step 1: Write the failing tests** (`ledger_tests.rs`; a helper `flow(pid, local_port, remote, sent, received)`;
  owners `Owner::Tab(1)`, `Owner::Tab(2)`, `Owner::Fuxx` from a pid → owner map):
  - `growth_adds_read_to_read`: read 1 `(sent 100, received 10)`, read 2 the same connection `(150, 30)` → owner
    `(150, 30)`, 1 now.
  - `a_closed_connection_keeps_its_totals`: read 2 without it → totals unchanged, 0 now; the host still listed.
  - `counts_going_down_start_over`: read 2 `(40, 5)` after `(100, 10)` → `(140, 15)`.
  - `a_new_connection_adds_all_it_has`: a second connection in read 2 adds its whole counts.
  - `hosts_by_sent_then_address`: three hosts → sent desc, a tie by address.
  - `a_quiet_host_leaves_after_recent`: no connection, last moved `RECENT` before the read → not in `hosts`; the
    owner's totals keep its bytes.
  - `active_means_moved_this_read`: a host that grew this read is `active`; one that didn't isn't.
  - `a_pid_with_no_owner_is_not_counted`: `owner_of` → `None` → nothing counted.
  - `retain_drops_a_gone_owner`: `retain(|o| *o != Owner::Tab(2))` → `owner(&Owner::Tab(2)) == (Traffic::default(), 0)`,
    no hosts.

- [ ] **Step 2: Run them to see them fail** — `cargo test -p fuxx-term ledger` → doesn't compile.

- [ ] **Step 3: Implement** `Ledger`: connection key `(pid, local, remote)` → last `Traffic`; per owner `Traffic`; per
  `(owner, ip)` a host record (`Traffic`, connections now, last moved, active). `note` resets each host's `now` and
  `active`, adds growth, then drops hosts with `now == 0` last moved `RECENT` or more before `now`, and forgets
  connections not seen.

- [ ] **Step 4: Run them** — all pass.

- [ ] **Step 5: Commit** — `feat(network): a ledger adds each connection's growth per tab and host (M11bd)`.

### Task 3: Read with the resources; names

**Files:**
- Create: `crates/fuxx/src/status_bar/network_state.rs`, `network_state_tests.rs`, `network_watch.rs`
- Modify: `crates/fuxx/src/status_bar/resources_state.rs` (`pub network: NetworkState`), `resources_watch.rs` (the
  background job also returns `network::flows(&pids)`; after `note_ports`, `note_network(found_flows, cx)`),
  `status_bar/mod.rs` (modules)

**Interfaces:**
- Consumes: `fuxx_term::network::{flows, Flow, Ledger, reverse_name}`; `breakdown(sample, None, roots)`.
- Produces: `#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)] pub enum View { #[default] Resources, Network }`;
  `#[derive(Default)] pub struct NetworkState { pub view: View, pub ledger: Ledger<TabKey>, names: HashMap<IpAddr, Option<String>>, asking: HashSet<IpAddr> }`;
  `pub const NAMES_PER_READ: usize = 4`; `impl NetworkState { pub fn take(&mut self, found: Option<Vec<Flow>>, owner_of: impl Fn(u32) -> Option<Owner<TabKey>>, live: impl Fn(&Owner<TabKey>) -> bool, now: Instant); pub fn next_asks(&mut self) -> Vec<IpAddr>; pub fn named(&mut self, answers: Vec<(IpAddr, Option<String>)>); pub fn label(&self, ip: IpAddr) -> String }`;
  `Workspace::note_network(&mut self, found: Option<Vec<Flow>>, cx: &mut Context<Self>)`.

- [ ] **Step 1: Write the failing tests** (`network_state_tests.rs`):
  - `view_starts_on_resources`: `NetworkState::default().view == View::Resources`.
  - `names_asked_once_at_most_four`: six new addresses in the ledger → `next_asks()` gives 4, then 2, then none; after
    `named(vec![(a, None)])` that address is never asked again.
  - `label_is_the_name_else_the_address`: `"sm-in-f95.1e100.net"` once named; `"203.0.113.7"` with no name or before
    the answer.
  - `failed_read_keeps_the_ledger`: `take(None, …)` leaves the ledger as it was; `take(Some(flows), …)` notes them,
    then drops owners not `live`.

- [ ] **Step 2: Run them to see them fail** — `cargo test -p fuxx --bin fuxx network_state` → doesn't compile.

- [ ] **Step 3: Implement** `network_state.rs` and `network_watch.rs`: `note_network` maps pid → owner from
  `breakdown(sample, None, &roots)`; `live` = `Owner::Fuxx` or a tab the model still has; `take`; then `next_asks()` →
  one background job running `reverse_name` for each → `named(answers)` → `redraw_resources`. `resources_watch`: the
  background job runs `network::flows(&pids)` beside `procs::listeners`.

- [ ] **Step 4: Run them** — pass; `scripts/gate.sh` green (clippy's unused warnings for Task 4/5's consumers allowed
  at this commit, as M11bc's Task 3 ruled).

- [ ] **Step 5: Commit** — `feat(status-bar): the resources read notes each tab's traffic and names its hosts (M11bd)`.

### Task 4: The network rows, on a shared walk

**Files:**
- Modify: `crates/fuxx/src/status_bar/resources_rows.rs` (pull out `walk`; `pop_rows` on it)
- Create: `crates/fuxx/src/status_bar/network_rows.rs`, `network_rows_tests.rs`

**Interfaces:**
- Produces: `pub(crate) enum Node { Fuxx { open: bool }, Workspace { id: WorkspaceId, open: bool }, Tab { id: TabId, agent: bool, open: bool } }`;
  `pub(crate) fn walk(b: &Breakdown<TabId>, model: &Model, state: &Resources) -> Vec<Node>` (the visible nodes in the
  Resources view's order; a closed workspace hides its tabs);
  `#[derive(Clone, Copy, Debug, Default, PartialEq)] pub(crate) struct NetLine { pub traffic: Traffic, pub now: u32 }`;
  `pub(crate) enum NetRow { Fuxx { line: NetLine, open: bool }, Workspace { id: WorkspaceId, name: SharedString, line: NetLine, open: bool }, Tab { id: TabId, name: SharedString, agent: bool, line: NetLine, open: bool }, Host { label: String, ip: IpAddr, line: NetLine, active: bool }, Foot, Web }`;
  `pub(crate) fn net_rows(b: &Breakdown<TabId>, model: &Model, ws_name: impl Fn(WorkspaceId) -> SharedString, tab_name: impl Fn(TabId) -> SharedString, state: &Resources, browsers: bool) -> Vec<NetRow>`
  (`Web` before `Foot` with a browser tab open; `Foot` always last).

- [ ] **Step 1: Write the failing tests** (`network_rows_tests.rs`, reusing `resources_rows_tests`' model and
  breakdown helpers, made `pub(super)`):
  - The existing `resources_rows_tests` stay green on the walk (the refactor's check).
  - `network_rows_follow_the_resources_order`: the tabs in `net_rows` come in `pop_rows`' order.
  - `workspace_sums_its_tabs`: a workspace's `NetLine` = its tabs' traffic and connections summed.
  - `opened_tab_lists_its_hosts`: a tab in `toggled` → its `Host` rows right under it, largest sent first, `label`
    from the names.
  - `fuxx_row_opens_to_its_hosts`: `OpenKey::Fuxx` toggled → fuxx's hosts.
  - `foot_last_web_line_with_a_browser`: `Foot` last; `Web` only with `browsers`.

- [ ] **Step 2: Run them to see them fail** — `cargo test -p fuxx --bin fuxx network_rows` → doesn't compile.

- [ ] **Step 3: Implement** `walk` (lifted from `pop_rows` and `workspaces`), `pop_rows` over it, `net_rows`.

- [ ] **Step 4: Run them** — pass, with every `resources_rows` test.

- [ ] **Step 5: Commit** — `feat(status-bar): the network rows share the resources popover's tree (M11bd)`.

### Task 5: The Network view; scenes

**Files:**
- Create: `crates/fuxx/src/status_bar/network_popover.rs` (impl `Workspace`: `network_row`)
- Modify: `crates/fuxx/src/status_bar/resources_popover.rs` (the header switch; rows and columns by view)
- Create: `crates/fuxx/src/ui_shots/network.rs`; Modify: `ui_shots/mod.rs`, `ui_shots/registry.rs`

**Interfaces:**
- Consumes: `net_rows`, `NetRow`, `bytes_text`, `NetworkState`, `View`, `go_to_bar_tab`, `note`.
- Produces: `#[cfg(feature = "ui-shots")] NetworkState::set_for_shots(ledger: Ledger<TabKey>, names: Vec<(IpAddr, String)>)`;
  `NetworkState::switch_at: Rc<Cell<Option<Bounds<Pixels>>>>` (where the `Network` word was drawn, for the scene).

- [ ] **Step 1: Write the failing scenes** — `resources-network` (both themes, Visual): a workspace with a claude agent
  tab and a terminal tab, the ledger filled through `set_for_shots` (claude: two hosts, one active, one quiet with
  no connection now; the terminal: one host), the claude tab opened; the act clicks `Network` → `view == Network`,
  clicks `Resources` → back, clicks `Network` again for the shot. Asserts the view after each click, the popover's
  panel drawn, an active host's label in `ui.text` and the quiet one's in `ui.text_dim`. `resources-network-tab`
  (State, one theme): in the Network view, a tab's name clicked goes to that tab.

- [ ] **Step 2: Run them to see them fail** — `scripts/ui-shots.sh resources-network` → doesn't compile.

- [ ] **Step 3: Implement** the switch (two words; the chosen one `ui.text` and medium weight, the other
  `ui.text_dim`; a click sets `network.view` and redraws), the Network header's columns (`Now` 40, `Sent` 64,
  `Received` 64), `network_row` (chevrons and toggles as the resources rows; host rows indented under their tab, dim
  when not active, tooltip `<address> · <name>`; the foot line with its hover).

- [ ] **Step 4: Run** `scripts/ui-shots.sh resources-network` and `scripts/ui-shots.sh resources` → pass;
  `scripts/gate.sh` green.

- [ ] **Step 5: Commit** — `feat(status-bar): the resources popover's Network view (M11bd)`; then the full
  `scripts/ui-shots.sh`, the whole-branch review, the fix pass, the docs.
