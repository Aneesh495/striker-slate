# Walkthrough 4: Acceptance Replay Verification and Semantic Negative Controls

This walkthrough details how `ss-verify` audits full G01-G06 evidence bundles independently of file-level SHA-256 digests and detects adversarial bundle tampering.

## 1. Acceptance Bundle Structure and Merkle Indexing

- **Source**: [crates/ss-verify/src/campaign.rs](../../crates/ss-verify/src/campaign.rs), [crates/ss-verify/src/evidence_index.rs](../../crates/ss-verify/src/evidence_index.rs)
- Running `striker-slate acceptance` emits gate artifacts (`g01_replays.json`, `g02_oracle_report.json`, `g03_portfolio_demo.json`, `g04_ml_report.json`, `g05_calibration_report.json`) plus `manifest.json` storing git SHA, rule profile metadata, and per-file SHA-256 digests.
- `evidence_index.rs` constructs a canonical Merkle tree and human-readable markdown scorecard (`bundle-audit`).

![Acceptance Gate DAG](../images/acceptance_gate_dag.png)

## 2. Independent Semantic Verification (`ss-verify::verifier`)

- **Source**: [crates/ss-verify/src/verifier.rs](../../crates/ss-verify/src/verifier.rs), [crates/ss-verify/src/determinism_cross_check.rs](../../crates/ss-verify/src/determinism_cross_check.rs)
- `verify_acceptance_bundle` performs five semantic checks beyond comparing `manifest.json` hashes:
  1. Re-simulates recorded CSN turns through `ss-rules` and `ss-physics` to confirm every pocketed event, Queen claim legality, foul due restoration, and final state hash matches deterministically.
  2. Checks G02 oracle residual bounds across all `30,000+` scenarios (`total >= min_oracle_scenarios`) without unchecked velocity divergence or energy violations.
  3. Verifies G04 multi-seed ML evaluation (`seeds >= 3`), zero train/val/held-out hash overlap in the frozen split manifest, and held-out superiority over random and heuristic baselines.
  4. Audits G05 synthetic-vs-real data origin isolation (`MeasurementOrigin::Synthetic` vs `MeasurementOrigin::RealPhysicalTrial`) and zero-future-info causal frame horizons.

![Negative Control Rejection Pipeline](../images/negative_control_rejection.png)

## 3. Semantic Negative Control Validation (`neg-controls`)

- **Source**: [crates/ss-verify/src/neg_controls.rs](../../crates/ss-verify/src/neg_controls.rs), [crates/ss-verify/src/replay_tamper_suite.rs](../../crates/ss-verify/src/replay_tamper_suite.rs)
- For a verified bundle, `run_negative_controls` clones the directory into four isolated tamper directories, applies targeted semantic corruptions, and recomputes every SHA-256 digest in `manifest.json` via `recompute_manifest_hashes`:
  - `AlteredQueenClaim`: marks `claim_queen = true` on a stroke where Queen was not pocketed or pending.
  - `HiddenFutureAimNoise`: alters causal evaluation metadata so optimization relies on post-shot information.
  - `InvalidBankReflectionPath`: corrupts bank geometry or outcome consistency beyond physical reflection bounds.
  - `AlteredPocketCollision`: injects pocket outcome state inconsistent with physical `BoardSpec` trajectories.
- `neg-controls` passes only when `all_rejected == true` across all four re-hashed cheat bundles.
