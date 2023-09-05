# Striker Slate Data Contracts and Schemas

Every external boundary in Striker Slate enforces explicit `schema_version` checks (`RULES_SCHEMA_VERSION = 1`, `NET_PROTOCOL_VERSION = 1`) and typed serialization via `serde`.

## 1. Core Simulation and Rules Contracts (`ss-rules`)

- **`BoardSpec`** ([crates/ss-rules/src/spec.rs](../crates/ss-rules/src/spec.rs)): Fixed-point `Q28.35` board dimensions and masses validated through `BoardSpec::validate()` prior to match creation. Rejects non-ICF playing surfaces (`!(73.50..=74.05).contains(&ps)`), invalid radius hierarchies (`striker <= coin` or `pocket <= striker`), or invalid mass hierarchies.
- **`RulesProfile`** ([crates/ss-rules/src/spec.rs](../crates/ss-rules/src/spec.rs)): Distinguishes `IcfOfficial` (`is_competition_official: true`, `queen_bonus_points: 3`, `queen_score_cap: 22`, `target_match_points: 29`, `max_boards_per_match: 8`, `break_attempts_limit: 3`) from casual and training variants (`is_competition_official: false`).
- **`MatchReplayV1` and CSN**: Self-contained turn sequence (`ReplayTurnV1`) storing pre-turn state hashes, striker `ShotIntent`, rule audit events, and final SHA-256 verification digest.

![CSN Replay Pipeline](images/csn_replay_pipeline.svg)

## 2. Network and UI Protocol (`ss-net`)

Key message contracts defined in [crates/ss-net/src/protocol.rs](../crates/ss-net/src/protocol.rs):

- **`RoomSnapshotView`**: Exposes `legal_intervals_cm`, active `pieces`, quantized `last_frames`, `last_audit_events`, canonical `state_hash`, and monotonic `ply_count`.
- **`SubmitShotResp`**: Returns `accepted`, idempotent `deduplicated` flag for retried `seq` requests, and updated `snapshot`.
- **`BotSuggestReq` / `BotSuggestResp`**: Requests noise-aware search hints (`BotDifficulty`, `BotStrategy`) and returns `seat`, `baseline_s_cm`, `aim_angle_rad`, `power_speed_cm_s`, `family`, `expected_utility`, `pocketing_probability`, `foul_probability`, and `pre_state_hash`.
- **`SyncDeltaResp` / `ReplayExportResp`**: Incremental turn log delta (`from_ply ..= latest_ply`) and full signed `MatchReplayV1` export.

## 3. Acceptance and Evidence Contracts (`ss-verify`)

Defined in [crates/ss-verify/src/campaign.rs](../crates/ss-verify/src/campaign.rs) and [crates/ss-verify/src/neg_controls.rs](../crates/ss-verify/src/neg_controls.rs):

- **`AcceptanceBundleManifest`** (`manifest.json`): Records `schema_version`, `source_revision` (git HEAD SHA), per-gate `GateStatus`, `file_sha256` map across every artifact JSON, and `all_gates_passed`.
- **`PortfolioDemoReport`** (`g03_portfolio_demo.json`): Stores deterministic `queen_cover_replay`, `due_fault_replay`, dual-surface bank diagnostics (`bank_fast_surface`, `bank_dry_surface`), and `online_pvp_reconnect_verified`.
- **`DecisionAuditEntry`**: Captures `state_snapshot`, `planner_seed`, `bot_cfg`, `recorded_intent`, `pre_state_hash`, `bank_info`, and `pocketed_ids` so G05 checks confirm decisions depend exclusively on pre-shot causal state.
- **`NegControlReport`**: Evaluates `AlteredQueenClaim`, `HiddenFutureAimNoise`, `InvalidBankReflectionPath`, and `AlteredPocketCollision` after recomputing `manifest.json` digests (`hashes_recomputed: true`), requiring `all_rejected: true`.

## 4. Calibration Origin Contract (`ss-calibrate`)

Defined in [crates/ss-calibrate/src/pipeline.rs](../crates/ss-calibrate/src/pipeline.rs):

- Every trajectory sample carries `MeasurementOrigin::Synthetic` or `MeasurementOrigin::RealPhysicalTrial`.
- `CalibrationReport` reports fitted surface parameters cleanly isolated by origin without implicit merging across synthetic benchmarks and physical camera datasets.
