# Experiment Plan and Acceptance Protocol

Striker Slate validates simulation correctness, rule fidelity, search strength, learning generalization, and calibration discipline through six sequential acceptance gates (`G01` through `G06`) and four semantic negative controls.

![Acceptance Gate Dependency Graph](images/acceptance_gate_dag.svg)

## Gate Definitions

1. **G01 (ICF Rules and CSN Fidelity)**:
   - Initializes canonical 19-coin hexagonal ICF board (`9` White, `9` Black, `1` Red Queen).
   - Verifies break attempts, moon-cut legality under `IcfOfficial` vs casual profiles, Queen pocket + cover state machine transitions, striker foul due settlement, and CSN round-trip deterministic hash matching.
2. **G02 (30,000+ Physics Oracle Validation)**:
   - Executes at least `30,000` test scenarios across elastic two-body collisions, oblique grazing cuts, multi-rail cushion bounces, high-speed pocket drop vs lip-bounce envelopes, spin friction decay, and 19-coin break energy budgets against analytical closed-form and RK4 baselines.
   - Records error distribution percentiles (`mean`, `p95`, `max`) and explicitly characterizes boundary edge failures without hiding adverse regimes.
3. **G03 (Headless Tournament and Foul/Due Match Integrity)**:
   - Plays multi-game matches verifying striker-foul restoration, doubles turn rotation, due settlement, and noise-aware bot behavior.
4. **G04 (3-Seed DeepSets / TD-Lambda Generalization on Frozen Splits)**:
   - Generates canonical board layouts and hashes every position into zero-overlap `Train`, `Val`, and `HeldOut` partitions (`200+` held-out states).

![Frozen Split Registry Zero Leakage](images/frozen_split_leakage.svg)

   - Trains `3` independent random seeds (`evaluate_multi_seed_campaign`) and measures held-out win rate and confidence bounds against random and baseline heuristics alongside controlled ablations (`striker-slate ablation`).
5. **G05 (Data-Origin-Isolated Calibration and Zero-Future-Info Fit)**:
   - Generates `MeasurementOrigin::Synthetic` trials, solves 4-corner homography DLT, filters trajectories causally with Savitzky-Golay windows, fits surface friction and rail restitution, and rejects any future-frame leak or unlabelled origin mixing.
6. **G06 (Evidence Manifest and Semantic Negative Controls)**:
   - Indexes every JSON artifact via SHA-256 + Merkle root and subjects the bundle verifier to `AlteredQueenClaim`, `HiddenFutureAimNoise`, `InvalidBankReflectionPath`, and `AlteredPocketCollision` after recomputing `manifest.json` SHA-256 digests (`neg-controls`).

![Calibration Origin Isolation](images/calibration_origin_isolation.svg)
