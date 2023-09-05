# Striker Slate Rules and Geometry Matrix

Every dimension, mass, rule constraint, and profile distinction enforced in [crates/ss-rules/src/spec.rs](../crates/ss-rules/src/spec.rs) and [crates/ss-rules/src/fsm.rs](../crates/ss-rules/src/fsm.rs) is audited explicitly below.

## Official ICF Board Dimensions (`BoardSpec::icf_standard`)

| Parameter | Field Name | Value | Unit |
| :--- | :--- | :--- | :--- |
| Playing surface inner square | `playing_surface_cm` | `74.00` | cm |
| Half-board span | `half_board_cm` | `37.00` | cm |
| Corner pocket diameter | `pocket_diameter_cm` | `4.45` | cm |
| Corner pocket radius | `pocket_radius_cm` | `2.225` | cm |
| Pocket center offset (`+/-x`, `+/-y`) | `pocket_center_offset_cm` | `34.40` | cm |
| Inner corner fillet radius | `corner_inner_radius_cm` | `2.60` | cm |
| Carromman diameter / radius | `coin_diameter_cm` / `coin_radius_cm` | `3.10` / `1.55` | cm |
| Carromman mass | `coin_mass_g` | `5.375` | g |
| Striker diameter / radius | `striker_diameter_cm` / `striker_radius_cm` | `4.10` / `2.05` | cm |
| Striker mass | `striker_mass_g` | `15.0` | g |
| Baseline length / half-length | `baseline_length_cm` / `baseline_half_len_cm` | `47.0` / `23.50` | cm |
| Baseline centerline offset | `baseline_center_offset_cm` | `25.26` | cm |
| Baseline band width | `baseline_band_width_cm` | `3.18` | cm |
| Base circle radius | `base_circle_radius_cm` | `1.59` | cm |
| Center inner / outer circle radius | `center_circle_radius_cm` / `outer_circle_radius_cm` | `1.59` / `8.50` | cm |

![Pocket Jaw Bevel Geometry](images/pocket_jaw_bevel.svg)

## Rules Profiles Comparison

| Rule / Constraint | `IcfOfficial` (Singles / Doubles) | `CasualFreestyle` | `CasualFast` | `TrainingPuzzle` |
| :--- | :--- | :--- | :--- | :--- |
| `is_competition_official` | `true` | `false` | `false` | `false` |
| Moon-cut obstruction rejected | Yes | Configurable / No | Configurable / No | Scenario-dependent |
| Break attempts before rotation | `3` | Configurable | Configurable | N/A |
| Queen bonus (`queen_bonus_points`) | `+3` | `+3` | Variant | Scenario-dependent |
| Queen score cap (`queen_score_cap`) | `22` | N/A or variant | Variant | Scenario-dependent |
| Last coin with uncovered Queen forfeit | Yes (`true`) | Optional | Optional | Scenario-dependent |
| Match target points / board cap | `29` pts / `8` boards | Custom | Fast target | Single puzzle |
| Forgive partial base circle overlap | `false` | Permissive | Permissive | Strict |
| Striker speed bounds (`cm/s`) | `18.0 ..= 420.0` | Bounded | Bounded | Bounded |
| Shot clock (seconds) | `10` | Extended | Fast | Unlimited |

![Doubles Counter-Clockwise Seating Order](images/doubles_rotation_order.svg)

## Implemented Competition Mechanics

1. **Right-Hand Counter-Clockwise Doubles Rotation**: In doubles matches (`doubles_enabled = true`), seats progress `0 -> 1 -> 2 -> 3 -> 0` with opposing partners paired across the center circle (`0 & 2` vs `1 & 3`).
2. **Queen Cover Lifecycle**: Pocketing the Queen opens a cover window resolved immediately on the same shot (if an own coin also drops cleanly) or the very next stroke. Failing to cover or committing a striker foul restores the Queen cleanly to the center circle without overlapping other resting coins.
3. **Striker Fouls and Dues**: Dropping the striker penalizes the offending team by returning one already-pocketed own coin (or recording an unsettled due piece applied as soon as an own coin is pocketed).
4. **CSN Portability**: Every turn across any rules profile exports to Carrom Shot Notation (`ss-rules::notation`) for offline deterministic verification via `striker-slate export-csn` and `striker-slate replay-inspect`.
