# Walkthrough 3: Noise-Aware Shot Search, CRN Optimization, and Endgame DP

This walkthrough covers how `ss-search` transforms a deterministic board state into a noise-robust `ShotIntent` using geometric candidates, Common Random Numbers (CRN), CEM refinement, and exact depth-2 endgame planning.

## 1. Candidate Family Enumeration

- **Source**: [crates/ss-search/src/candidates.rs](../../crates/ss-search/src/candidates.rs), [crates/ss-search/src/two_rail_bank.rs](../../crates/ss-search/src/two_rail_bank.rs), [crates/ss-search/src/carom_chain_planner.rs](../../crates/ss-search/src/carom_chain_planner.rs)
- For the active player's baseline segment (`[-23.50, 23.50] cm`), candidate generators sample direct cut lines, follow-throughs, back-rail bounces, two-rail banks (`two_rail_bank.rs`), two-coin kiss combinations (`carom_chain_planner.rs`), and opening break sweeps (`cluster_break_opt.rs`).
- Pocket corridor angles and thin-cut angular tolerances are weighted upfront via `pocket_line_scorer.rs`.

![Noise-Aware Search and CRN Pipeline](../images/search_crn_pipeline.png)

## 2. Common Random Numbers (CRN) Utility Evaluation

- **Source**: [crates/ss-search/src/optimizer.rs](../../crates/ss-search/src/optimizer.rs), [crates/ss-search/src/rollout_scheduler.rs](../../crates/ss-search/src/rollout_scheduler.rs)
- Inside `evaluate_intent_under_noise`, `s_i = 0` always runs `NoiseSample::zero()` alongside `mc_samples` draws generated from `ChaCha8Rng::from_seed(eval_seed)` scaled by `(sigma_x_cm, sigma_angle_rad, sigma_power_frac)`.
- Because every candidate perturbation sees identical random noise vectors, `expected_noisy_utility`, `pocketing_probability`, and `foul_probability` compare cleanly without independent Monte Carlo jitter flipping ranks.
- Sequential halving (`rollout_scheduler.rs`) concentrates rollout cycles onto surviving high-utility candidates.

## 3. DeepSets / Heuristic Utility and Post-Cap Adjustment

- **Source**: [crates/ss-search/src/utility.rs](../../crates/ss-search/src/utility.rs), [crates/ss-search/src/heuristic_weights.rs](../../crates/ss-search/src/heuristic_weights.rs), [crates/ss-learn/src/cross_attn_net.rs](../../crates/ss-learn/src/cross_attn_net.rs)
- Utility scoring accounts for coin remaining balance, Queen score cap tapering (reducing Queen incentive toward zero above the 22-point cap), open opponent hangers (`threat_horizon.rs`), and optional learned DeepSets critic priors.

## 4. Exact Depth-2 Endgame Switch

- **Source**: [crates/ss-search/src/endgame_dp.rs](../../crates/ss-search/src/endgame_dp.rs), [crates/ss-search/src/queen_cover_planner.rs](../../crates/ss-search/src/queen_cover_planner.rs)
- Once `<= 5` pieces remain on board, `optimizer.rs` triggers `exact_endgame_value` depth-2 continuation evaluation, explicitly checking two-ply Queen-pot plus cover paths and avoiding premature last-coin foul traps.
