# Operations Runbook

This runbook documents startup, diagnostics, server operation, room journaling, and troubleshooting for local and CI operators.

## 1. Environment Check (`doctor` and `preflight`)

```bash
cargo build --workspace --release
./target/release/striker-slate doctor
./target/release/striker-slate preflight --out-dir evidence/preflight
```

`doctor` validates `BoardSpec::icf_standard()`, powdered tournament surface parameters, built-in puzzles, and git revision metadata.

## 2. Running the Interactive Authoritative Server (`serve`)

Compile the TypeScript frontend once before serving:

```bash
tsc -p web/tsconfig.json
./target/release/striker-slate serve --host 127.0.0.1 --port 8788 --web-dir web --journal-dir evidence/journals
```

Endpoints exposed by `ss-net`:
- `GET /`: Serves `web/index.html` and compiled assets under `web/dist`.
- `GET /api/health`: Server liveness and schema metadata (`{"ok": true, "service": "striker-slate"}`).
- `GET /api/puzzles`: Built-in and extended ICF training puzzle definitions.
- `POST /api/rooms`: Create a new room (`local-hot-seat`, `private-online-pvp`, `solo-pve`, `training-puzzle`, `bot-vs-bot`, optional `doubles`).
- `POST /api/rooms/custom`: Create a custom board training room from editor layouts.
- `GET /api/rooms/{id}`: Fetch current authoritative board snapshot, active seat, scores, and spectator feed.
- `POST /api/rooms/{id}/shot`: Submit a turn with `seq` idempotency key and `player_token` to receive simulated trace frames.
- `POST /api/rooms/{id}/bot-suggest`: Request top noise-aware shot suggestion (`BotSuggestResp`).
- `POST /api/rooms/{id}/bot-step`: Advance one authoritative bot turn inside PvE or Bot-vs-Bot rooms.
- `GET /api/rooms/{id}/analysis`: Retrieve tactical board patterns and Carrom Shot Notation (`csn_text`).
- `GET /api/rooms/{id}/replay`: Export signed `MatchReplayV1` JSON and verification digest.
- `GET /api/rooms/{id}/sync`: Incremental turn delta sync from `from_ply`.
- `WS /ws/{id}`: Live stateful updates and heartbeat tracking.

## 3. Crash Recovery and Journals

When `--journal-dir` is supplied, every committed room turn appends a checksummed record. On restart or journal reload, `journal.rs` scans records sequentially, truncates any incomplete partial tail bytes caused by process termination mid-write, and restores the last clean turn snapshot deterministically.

## 4. Cleanup and Disk Management

Acceptance bundles (`evidence/`) and target artifacts (`target/`) can be audited or cleared anytime without touching source code:

```bash
make clean
rm -rf evidence/tmp_*
```
