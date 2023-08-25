use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImpulseEventRecord {
    pub seq: usize,
    pub time_s: f64,
    pub body_a: usize,
    pub body_b: usize,
    pub normal_impulse_g_cm_s: f64,
    pub tangent_impulse_g_cm_s: f64,
    pub normal_rel_vel_before: f64,
    pub normal_rel_vel_after: f64,
    pub energy_lost_ergs: f64,
}

/// Structured post-shot collision impulse ledger tracking peak impacts, restitution
/// adherence, and thermodynamic passivity per contact pair.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ImpulseEventLedger {
    pub records: Vec<ImpulseEventRecord>,
    pub total_energy_lost_ergs: f64,
    pub non_passive_violations: usize,
}

impl ImpulseEventLedger {
    pub fn record_impact(
        &mut self,
        time_s: f64,
        body_a: usize,
        body_b: usize,
        jn: f64,
        jt: f64,
        vn_before: f64,
        vn_after: f64,
        energy_lost_ergs: f64,
    ) {
        let seq = self.records.len();
        if energy_lost_ergs < -1e-3 {
            self.non_passive_violations += 1;
        }
        self.total_energy_lost_ergs += energy_lost_ergs.max(0.0);
        self.records.push(ImpulseEventRecord {
            seq,
            time_s,
            body_a,
            body_b,
            normal_impulse_g_cm_s: jn,
            tangent_impulse_g_cm_s: jt,
            normal_rel_vel_before: vn_before,
            normal_rel_vel_after: vn_after,
            energy_lost_ergs,
        });
    }

    pub fn peak_normal_impulse(&self) -> f64 {
        self.records
            .iter()
            .map(|r| r.normal_impulse_g_cm_s)
            .fold(0.0_f64, f64::max)
    }

    pub fn effective_restitution_mean(&self) -> Option<f64> {
        let ratios: Vec<f64> = self
            .records
            .iter()
            .filter(|r| r.normal_rel_vel_before.abs() > 1e-6)
            .map(|r| (-r.normal_rel_vel_after / r.normal_rel_vel_before).clamp(0.0, 1.0))
            .collect();
        if ratios.is_empty() {
            None
        } else {
            Some(ratios.iter().sum::<f64>() / ratios.len() as f64)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn impulse_ledger_tracks_restitution_and_passivity() {
        let mut ledger = ImpulseEventLedger::default();
        ledger.record_impact(0.05, 19, 0, 1400.0, 40.0, -200.0, 170.0, 12500.0);
        ledger.record_impact(0.06, 0, 1, 800.0, 15.0, -100.0, 85.0, 4200.0);
        assert_eq!(ledger.non_passive_violations, 0);
        assert!((ledger.effective_restitution_mean().unwrap() - 0.85).abs() < 1e-6);
        assert!((ledger.peak_normal_impulse() - 1400.0).abs() < 1e-6);
    }
}
