# Verified Benchmark and Acceptance Results

All measurements below were executed directly against revision `1df6d6d` using `--release` builds.

## 1. Acceptance Gate Summary (`striker-slate acceptance` & `verify`)

- **Source Revision**: `1df6d6df6993bb7aec45282f98a13f47c1b23ff9`
- **Merkle Root**: `8084f10e977aa6856c612133cacaec0e2c7670b22bcf1c35c0a7789027343d6c`
- **Workspace Test Suite**: `cargo test --workspace --release` (`128` passed, `0` failed across all `9` tested library crates)

| Gate | Requirement | Measured Outcome | Status |
| :--- | :--- | :--- | :--- |
| G01 | ICF Rules & CSN Replay Fidelity | Verified `5` mode replays (singles/doubles ICF + casual) and `6` built-in puzzles | PASS |
| G02 | 30,000+ Physics Scenarios vs Oracle | `30,000` scenarios, `95.41%` pocket agreement, `mean_pos_rmse=3.1209 cm`, `max_E_res=3.34e-6` | PASS |
| G03 | Calibration & Network Showcase | Origin-isolated synthetic calibration verified (`0` physical mixed); PvP reconnect + due/Queen demos passed | PASS |
| G04 | 3-Seed ML on Frozen Splits | `3` seeds trained (`101`, `202`, `303`), `200` held-out unseen layouts, `36` adverse matchups preserved | PASS |
| G05 | Zero-Future-Info Decision Audits | `7` source-bound decision audits recomputed identically without future leakage | PASS |
| G06 | Ranked Bot Tournament | `120` ranked games; `#1 Grandmaster-NoiseAware` (`255` pts for vs `192` against) | PASS |

## 2. G02 Physics vs Analytical / RK4 Oracle (`30,000` Scenarios)

![G02 Oracle Regime Breakdown](images/plot_g02_oracle_regimes.png)

Across all `30,000` simulated scenarios (`oracle_dt_s = 0.0002`, seed `20261222`):
- **Global Aggregates**: `pocket_agreement_rate = 95.41%`, `p50_pos_rmse_cm = 0.0470 cm`, `mean_pos_rmse_cm = 3.1209 cm`, `p95_pos_rmse_cm = 19.3146 cm`, `max_phys_energy_residual = 3.34e-6`, `max_phys_overlap_cm = 0.000381 cm`.
- **Adverse Failure Classification**: `None = 24,185`, `HighTrajectoryDrift = 4,437`, `PocketOutcomeMismatch = 1,378`.

| Regime (`3,750` each) | Pocket Agree | Mean RMSE (cm) | p95 RMSE (cm) | Max E Residual | Failures |
| :--- | ---: | ---: | ---: | ---: | ---: |
| `head-on-two-body` | `100.00%` | `0.0164` | `0.0509` | `1.23e-6` | `0` |
| `pocket-jaw-grazing` | `100.00%` | `0.0000` | `0.0000` | `1.96e-6` | `0` |
| `grazing-cut-edge` | `99.79%` | `0.2539` | `0.5009` | `2.45e-6` | `45` |
| `friction-profile-sweep` | `99.28%` | `0.4051` | `1.0436` | `2.00e-6` | `102` |
| `rapid-repeated-bounces` | `98.67%` | `0.7363` | `2.2677` | `3.34e-6` | `179` |
| `queen-cover-carom` | `96.99%` | `1.9432` | `10.0845` | `2.01e-6` | `467` |
| `simultaneous-cluster` | `89.81%` | `7.0950` | `30.3561` | `1.62e-6` | `1,370` |
| `full-break-rack` | `78.72%` | `14.5174` | `22.9721` | `1.29e-6` | `3,652` |

**Honest Interpretation of Dense-Cluster Divergence**: Two-body elastic/inelastic collisions and pocket-jaw drops align within `0.0164 cm` to sub-millimeter precision (`0` failures). By contrast, `full-break-rack` (`14.52 cm` mean RMSE) and `simultaneous-cluster` (`7.10 cm`) exhibit substantial trajectory divergence against the RK4 reference because micro-scale solver order Differences amplify exponentially across chaotic 19-coin cascading impacts (high Lyapunov exponent). Passivity projection keeps maximum kinetic energy drift strictly bounded at `<= 3.34e-6` even during dense breaks.

## 3. G04 Multi-Seed ML Evaluation, Ablations, and Calibrated Limitations

![G04 Held-Out Win Rates](images/plot_g04_heldout_winrates.png)

![G04 Learning Curves and Controlled Ablation](images/plot_g04_learning_ablation.png)

- **Held-Out Split**: `200` layouts isolated by canonical state hash (`held_out_test_hash = 126bc337...`) at equal candidate budget `14`.
- **Deterministic Win Rates**: `seed 101 = 63.5%` (`127/200`), `seed 202 = 62.5%` (`125/200`), `seed 303 = 61.3%` (`122/199` decisive) against both `GeometricBaseline` and `EqualBudgetGreedy`.
- **Noisy-Club Win Rates (Honest Degradation Under Motor Noise)**: `seed 101 = 53.3%` (`104/195`, 5 draws), `seed 202 = 53.3%` (`104/195`), lowering overall mean win rate across all 12 checks to `58.3%`. `36` adverse losses (`final_scores: [0, 3..5]`) are preserved explicitly in `g04_ml_report.json`. As noted by the self-audit: under high execution noise on tight clusters, shallow 1-ply value estimates lose ground compared to multi-sample Monte Carlo rollouts.
- **Controlled Ablation (`seed 101`)**:
  - `random-init-untrained`: validation policy top-1 accuracy `0.0%`, ECE `0.1119`
  - `stage1-only`: `20.8%` top-1 accuracy, ECE `0.1020`
  - `full-3stage-curriculum`: `25.0%` top-1 accuracy, ECE `0.0663`

## 4. G03/G05 Calibration and Ranked Tournament

![Synthetic Stop-Distance Calibration](images/plot_g03_calibration_slide.png)

- **Synthetic Calibration (`MeasurementOrigin::Synthetic`, `10` samples)**: Recovered `mu_striker = 0.0850`, `mu_coin = 0.1150`, `restitution_rail = 0.8400` with `mean_stop_distance_err_cm = 4.16e-5 cm` and verified the ICF 3.5-run travel test (`icf_three_half_runs_verified = true`). `physical_fit` remains explicitly `null` because no external physical video/CSV trials are attached.
- **Tournament (`120` games across 4 bots)**:
  1. `Grandmaster-NoiseAware`: `255` pts for, `192` against (`W=30 L=30 D=0`)
  2. `Master-NoiseAware`: `246` pts for, `221` against
  3. `Club-Greedy`: `206` pts for, `211` against
  4. `Novice-Geometric`: `165` pts for, `248` against
  *(Note: symmetric win/loss counts reflect paired side-swapped opening fairness schedules while score differentials track clearing margins.)*

## 5. Semantic Negative Controls and Runtime Performance

- **Negative Controls (`striker-slate neg-controls`)**: `4 / 4` controls rejected (`all_rejected: true`) even after full `manifest.json` SHA-256 hash recomputation (`hashes_recomputed: true`): `AlteredQueenClaim`, `HiddenFutureAimNoise`, `InvalidBankReflectionPath`, `AlteredPocketCollision`.
- **Release Throughput (`striker-slate bench --shots 60 --oracle 40`)**: `133.34` full shots/sec, `92.40` noise-aware bot decisions/sec, `973.17` oracle checks/sec.
- **Live Browser & API E2E (`node scripts/e2e_ui_test.mjs`)**: Verified `6` game mode rooms (including `icf-doubles`), idempotent `seq` shot deduplication, live CSN analysis, `bot-suggest`, and Playwright Chromium interactions with `0` console errors, `0` page errors, and `0` HTTP `>= 400` responses.
