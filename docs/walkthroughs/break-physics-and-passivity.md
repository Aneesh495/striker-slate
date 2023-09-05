# Walkthrough 1: Break Physics, Swept TOI, and PGS Passivity

This walkthrough traces how a break or multi-ball shot transitions from a normalized `ShotIntent` to contact-cluster impulse resolution and pocket captures.

## 1. Intent Ingestion and Deterministic Aim Vectors

- **Source**: [crates/ss-rules/src/spec.rs](../../crates/ss-rules/src/spec.rs), [crates/ss-math/src/fixed.rs](../../crates/ss-math/src/fixed.rs)
- All coordinates enter in signed `Q28.35` fixed-point centimeters (`Fixed::from_f64_checked`).
- Striker placement (`base_x_cm`), launch angle (`angle_rad`), and launch speed (`speed_cm_s`, clamped between `min_striker_speed_cm_s = 18.0` and `max_striker_speed_cm_s = 420.0` in ICF official mode) are projected to velocity components using 60-iteration integer CORDIC trigonometry rather than platform `libm`.

## 2. Continuous Collision Detection (TOI) and Spatial Broadphase

- **Source**: [crates/ss-physics/src/engine.rs](../../crates/ss-physics/src/engine.rs), [crates/ss-physics/src/toi.rs](../../crates/ss-physics/src/toi.rs), [crates/ss-physics/src/broadphase.rs](../../crates/ss-physics/src/broadphase.rs)
- Each active body advances along swept velocity intervals up to the earliest predicted disk-disk or disk-wall time of impact (`TOI`).
- Corner jaws near `+ / - 34.40 cm` switch to radial jaw fillet and pocket bevel checks (`corner_inner_radius_cm = 2.60 cm`, `pocket_radius_cm = 2.225 cm`). High-speed rim grazes deflect off the bevel rather than falsely trapping the disk.

![Swept TOI and PGS Passivity Step](../images/pgs_passivity_step.png)

## 3. Connected Cluster Flood-Fill and PGS Impulses

- **Source**: [crates/ss-physics/src/solver.rs](../../crates/ss-physics/src/solver.rs), [crates/ss-physics/src/break_energy_budget.rs](../../crates/ss-physics/src/break_energy_budget.rs), [crates/ss-physics/src/impulse_balance.rs](../../crates/ss-physics/src/impulse_balance.rs)
- Upon disk contact (`resolve_disk_contact_cluster`), `solver.rs` flood-fills every active disk within a `0.002 cm` (`20`-micron) touch tolerance so stacked 19-coin ICF racks solve simultaneously rather than in arbitrary pair index order.
- Projected Gauss-Seidel (PGS) iterates normal restitution (`restitution_rail` / coin restitution) alongside Coulomb clamped tangential impulses (`contact_friction_mu`).

## 4. Thermodynamic Passivity Enforcement

- Total cluster kinetic energy is evaluated immediately before and after PGS iterations.
- Whenever numerical stiffness or oblique multi-body locking produces a positive kinetic energy delta (`KE_after > KE_before`), velocities within the cluster are scaled by the exact passive ratio so `dKE <= 0`.
- Surface friction decelerates residual translational and angular spin (`spin_engine.rs`) down to zero, calibrated so standard tournament powder supports ICF three-and-a-half-board travel runs.
