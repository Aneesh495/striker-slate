use std::collections::BTreeMap;
use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::Path;

use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use ss_math::{quantile, Fixed};
use ss_physics::{simulate_bodies_raw, PhysicsConfig, STRIKER_BODY_INDEX, TOTAL_BODIES};
use ss_rules::BoardSpec;

use crate::analytic::simulate_oracle_analytic;
use crate::scenarios::{generate_scenarios, OracleScenario, ScenarioRegime};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum GeometricFailureKind {
    None,
    PocketOutcomeMismatch,
    HighTrajectoryDrift,
    EnergyBalanceExceeded,
    OverlapExceeded,
    SolverError,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScenarioDelta {
    pub id: usize,
    pub regime: String,
    pub pos_rmse_cm: f64,
    pub max_pos_diff_cm: f64,
    pub phys_energy_residual: f64,
    pub oracle_energy_residual: f64,
    pub rel_energy_diff: f64,
    pub pocket_match: bool,
    pub phys_overlap_cm: f64,
    pub oracle_overlap_cm: f64,
    pub failure_kind: GeometricFailureKind,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RegimeSummary {
    pub regime: String,
    pub count: usize,
    pub pocket_agreement_rate: f64,
    pub mean_pos_rmse_cm: f64,
    pub p95_pos_rmse_cm: f64,
    pub max_energy_residual: f64,
    pub mean_rel_energy_diff: f64,
    pub failure_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OracleComparisonReport {
    pub total_scenarios: usize,
    pub seed: u64,
    pub oracle_dt_s: f64,
    pub pocket_agreement_rate: f64,
    pub mean_pos_rmse_cm: f64,
    pub p50_pos_rmse_cm: f64,
    pub p95_pos_rmse_cm: f64,
    pub max_phys_energy_residual: f64,
    pub max_oracle_energy_residual: f64,
    pub max_phys_overlap_cm: f64,
    pub failure_breakdown: BTreeMap<String, usize>,
    pub regimes: Vec<RegimeSummary>,
    #[serde(skip)]
    pub sample_deltas: Vec<ScenarioDelta>,
}

/// Runs `ss-physics` against `ss-oracle` in parallel across `scenario_count` scenarios.
pub fn run_oracle_comparison(
    spec: &BoardSpec,
    scenario_count: usize,
    seed: u64,
    oracle_dt_s: f64,
) -> OracleComparisonReport {
    let scenarios = generate_scenarios(spec, scenario_count, seed);

    let deltas: Vec<ScenarioDelta> = scenarios
        .par_iter()
        .map(|sc| evaluate_one_scenario(spec, sc, oracle_dt_s))
        .collect();

    let mut pocket_matches = 0_usize;
    let mut rmses = Vec::with_capacity(deltas.len());
    let mut max_phys_res = 0.0_f64;
    let mut max_ora_res = 0.0_f64;
    let mut max_ov = 0.0_f64;
    let mut failure_breakdown: BTreeMap<String, usize> = BTreeMap::new();

    for d in &deltas {
        if d.pocket_match {
            pocket_matches += 1;
        }
        rmses.push(d.pos_rmse_cm);
        max_phys_res = max_phys_res.max(d.phys_energy_residual.abs());
        max_ora_res = max_ora_res.max(d.oracle_energy_residual.abs());
        max_ov = max_ov.max(d.phys_overlap_cm);
        let fk = format!("{:?}", d.failure_kind);
        *failure_breakdown.entry(fk).or_insert(0) += 1;
    }

    let mut regimes = Vec::new();
    for reg in ScenarioRegime::ALL {
        let name = reg.as_str();
        let sub: Vec<&ScenarioDelta> = deltas.iter().filter(|d| d.regime == name).collect();
        if sub.is_empty() {
            continue;
        }
        let n = sub.len();
        let pm = sub.iter().filter(|d| d.pocket_match).count();
        let sub_rmses: Vec<f64> = sub.iter().map(|d| d.pos_rmse_cm).collect();
        let mean_r = sub_rmses.iter().sum::<f64>() / (n as f64);
        let p95_r = quantile(&sub_rmses, 0.95);
        let max_er = sub
            .iter()
            .map(|d| d.phys_energy_residual.abs())
            .fold(0.0_f64, f64::max);
        let mean_rel_e = sub.iter().map(|d| d.rel_energy_diff).sum::<f64>() / (n as f64);
        let fail_c = sub
            .iter()
            .filter(|d| d.failure_kind != GeometricFailureKind::None)
            .count();

        regimes.push(RegimeSummary {
            regime: name.to_string(),
            count: n,
            pocket_agreement_rate: (pm as f64) / (n as f64),
            mean_pos_rmse_cm: mean_r,
            p95_pos_rmse_cm: p95_r,
            max_energy_residual: max_er,
            mean_rel_energy_diff: mean_rel_e,
            failure_count: fail_c,
        });
    }

    let total = deltas.len().max(1);
    let mean_rmse = rmses.iter().sum::<f64>() / (total as f64);

    OracleComparisonReport {
        total_scenarios: deltas.len(),
        seed,
        oracle_dt_s,
        pocket_agreement_rate: (pocket_matches as f64) / (total as f64),
        mean_pos_rmse_cm: mean_rmse,
        p50_pos_rmse_cm: quantile(&rmses, 0.50),
        p95_pos_rmse_cm: quantile(&rmses, 0.95),
        max_phys_energy_residual: max_phys_res,
        max_oracle_energy_residual: max_ora_res,
        max_phys_overlap_cm: max_ov,
        failure_breakdown,
        regimes,
        sample_deltas: deltas,
    }
}

fn evaluate_one_scenario(
    spec: &BoardSpec,
    sc: &OracleScenario,
    oracle_dt_s: f64,
) -> ScenarioDelta {
    let mut cfg = PhysicsConfig::default();
    cfg.surface = sc.surface.clone();
    cfg.max_sim_time_s = Fixed::from_f64(14.0);

    let phys_res = simulate_bodies_raw(sc.bodies, spec, &cfg);
    let ora = simulate_oracle_analytic(&sc.bodies, spec, &sc.surface, 14.0, oracle_dt_s);

    let trace = match phys_res {
        Ok(t) => t,
        Err(_) => {
            return ScenarioDelta {
                id: sc.id,
                regime: sc.regime.as_str().to_string(),
                pos_rmse_cm: 999.0,
                max_pos_diff_cm: 999.0,
                phys_energy_residual: 999.0,
                oracle_energy_residual: ora.energy_residual,
                rel_energy_diff: 1.0,
                pocket_match: false,
                phys_overlap_cm: 999.0,
                oracle_overlap_cm: ora.max_overlap_cm,
                failure_kind: GeometricFailureKind::SolverError,
            };
        }
    };

    let mut phys_pocket_set: Vec<usize> = trace
        .outcome
        .pocketed_pieces
        .iter()
        .map(|e| e.piece_id.0 as usize)
        .collect();
    if trace.outcome.striker_pocketed.is_some() {
        phys_pocket_set.push(STRIKER_BODY_INDEX);
    }
    phys_pocket_set.sort_unstable();

    let mut ora_pocket_set = ora.pocketed_indices.clone();
    ora_pocket_set.sort_unstable();
    let pocket_match = phys_pocket_set == ora_pocket_set;

    let mut sum_sq = 0.0_f64;
    let mut count = 0_usize;
    let mut max_diff = 0.0_f64;
    for i in 0..TOTAL_BODIES {
        let p_active = if i < 19 {
            trace.outcome.final_positions[i].1
        } else {
            trace.outcome.striker_pocketed.is_none()
        };
        let o_body = &ora.final_bodies[i];
        if p_active && o_body.active && i < 19 {
            let p_pos = trace.outcome.final_positions[i].2.to_f64_pair();
            let d = (p_pos.0 - o_body.x).hypot(p_pos.1 - o_body.y);
            sum_sq += d * d;
            max_diff = max_diff.max(d);
            count += 1;
        }
    }
    let pos_rmse = if count > 0 {
        (sum_sq / (count as f64)).sqrt()
    } else {
        0.0
    };

    let ke_scale = trace.energy.initial_ke_ergs.max(1.0);
    let rel_energy_diff = (trace.energy.residual_ergs - ora.energy_residual).abs() / ke_scale;

    let failure_kind = if trace.energy.residual_ergs.abs() > 1e-1 {
        GeometricFailureKind::EnergyBalanceExceeded
    } else if trace.stats.max_pairwise_overlap_cm > 0.06 {
        GeometricFailureKind::OverlapExceeded
    } else if !pocket_match {
        GeometricFailureKind::PocketOutcomeMismatch
    } else if pos_rmse > 3.5 {
        GeometricFailureKind::HighTrajectoryDrift
    } else {
        GeometricFailureKind::None
    };

    ScenarioDelta {
        id: sc.id,
        regime: sc.regime.as_str().to_string(),
        pos_rmse_cm: pos_rmse,
        max_pos_diff_cm: max_diff,
        phys_energy_residual: trace.energy.residual_ergs,
        oracle_energy_residual: ora.energy_residual,
        rel_energy_diff,
        pocket_match,
        phys_overlap_cm: trace.stats.max_pairwise_overlap_cm,
        oracle_overlap_cm: ora.max_overlap_cm,
        failure_kind,
    }
}

/// Writes per-scenario residual rows to CSV for downstream plotting and inspection.
pub fn write_oracle_csv(path: &Path, deltas: &[ScenarioDelta]) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let file = File::create(path)?;
    let mut w = BufWriter::new(file);
    writeln!(
        w,
        "id,regime,pos_rmse_cm,max_pos_diff_cm,phys_energy_residual,oracle_energy_residual,rel_energy_diff,pocket_match,phys_overlap_cm,oracle_overlap_cm,failure_kind"
    )?;
    for d in deltas {
        writeln!(
            w,
            "{},{},{:.6},{:.6},{:.6},{:.6},{:.8},{},{:.6},{:.6},{:?}",
            d.id,
            d.regime,
            d.pos_rmse_cm,
            d.max_pos_diff_cm,
            d.phys_energy_residual,
            d.oracle_energy_residual,
            d.rel_energy_diff,
            d.pocket_match,
            d.phys_overlap_cm,
            d.oracle_overlap_cm,
            d.failure_kind
        )?;
    }
    w.flush()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn oracle_comparison_smoke_across_all_regimes() {
        let spec = BoardSpec::icf_standard();
        let report = run_oracle_comparison(&spec, 160, 42, 0.0001);
        assert_eq!(report.total_scenarios, 160);
        assert!(report.pocket_agreement_rate >= 0.90, "agreement={}", report.pocket_agreement_rate);
        assert!(report.max_phys_energy_residual < 1e-2);
    }
}
