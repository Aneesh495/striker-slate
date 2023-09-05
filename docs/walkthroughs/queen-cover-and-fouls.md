# Walkthrough 2: Queen Cover, Moon-Cut Validation, and Foul State Machine

This walkthrough follows turn-level adjudication inside `ss-rules` after `ss-physics` returns an immutable `ShotOutcome`.

## 1. Pre-Shot Legality and Moon-Cut Adjudication

- **Source**: [crates/ss-rules/src/placement.rs](../../crates/ss-rules/src/placement.rs), [crates/ss-rules/src/opening_validator.rs](../../crates/ss-rules/src/opening_validator.rs)
- Prior to simulating physics, `MatchState` validates the striker center along the active player's baseline (`baseline_half_len_cm = 23.50 cm`, `baseline_center_offset_cm = 25.26 cm`, `base_circle_radius_cm = 1.59 cm`).
- Partial overlap with pieces blocking the striker placement region is rejected in ICF official mode (`forgive_partial_base_circle_overlap = false`).
- If the active player commits an illegal moon-cut obstruction in ICF official mode, `validate_placement` rejects the stroke pre-simulation, whereas casual profiles can permit it while keeping `is_competition_official = false`.

![ICF Turn FSM](../images/icf_turn_fsm.png)

## 2. Break Attempts and Counter-Clockwise Seating

- **Source**: [crates/ss-rules/src/fsm.rs](../../crates/ss-rules/src/fsm.rs), [crates/ss-rules/src/doubles_rotation.rs](../../crates/ss-rules/src/doubles_rotation.rs)
- At board opening, the breaking seat holds up to `break_attempts_limit = 3` attempts before turn rotation if no coin is disturbed or pocketed per break condition.
- In doubles play (`doubles_enabled = true`), seats are ordered counter-clockwise (`Seat 0 -> Seat 1 -> Seat 2 -> Seat 3`) so opposing partners sit opposite each other (`0 & 2` vs `1 & 3`) and passes rotate right-hand.

## 3. Queen Eligibility, Cover State, and Score Cap

- **Source**: [crates/ss-rules/src/queen_edge_cases.rs](../../crates/ss-rules/src/queen_edge_cases.rs), [crates/ss-rules/src/endgame_adjudicator.rs](../../crates/ss-rules/src/endgame_adjudicator.rs)
- Pocketing the red Queen transitions the match into a pending-cover state requiring an own-color coin pocketed either on the same stroke or the immediately following stroke, without committing a striker foul.
- Dropping the team's final coin while the Queen remains uncovered triggers `forfeit_board_if_last_coin_with_uncovered_queen = true` in official ICF matches.
- Once a team reaches `queen_score_cap = 22` points (toward `target_match_points = 29` across `max_boards_per_match = 8`), covering the Queen awards `+0` bonus (`queen_bonus_points = 3` applies strictly below `22`).

## 4. Striker Fouls, Dues, and Batch Restoration

- **Source**: [crates/ss-rules/src/foul_ledger.rs](../../crates/ss-rules/src/foul_ledger.rs), [crates/ss-rules/src/foul_recovery.rs](../../crates/ss-rules/src/foul_recovery.rs)
- Pocketing the striker returns one already-pocketed own coin to the center circle (or records a due obligation in `foul_ledger` if zero own coins have been pocketed yet) and forfeits pending Queen credit, placing returned pieces without center-stack overlap via `foul_recovery.rs`.
