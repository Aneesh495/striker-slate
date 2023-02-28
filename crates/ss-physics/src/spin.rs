use serde::{Deserialize, Serialize};
use ss_math::Vec2Fx;

/// Rotational state and moment of inertia (`I = 0.5 * m * r^2`) for a Carrom disk
/// supporting side-spin ("English"), tangential impulse torque, and rotational drag.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct DiskSpinState {
    pub omega_rad_s: f64,
    pub inertia_g_cm2: f64,
}

impl DiskSpinState {
    pub fn for_disk(mass_g: f64, radius_cm: f64, omega_rad_s: f64) -> Self {
        Self {
            omega_rad_s,
            inertia_g_cm2: 0.5 * mass_g * radius_cm * radius_cm,
        }
    }

    /// Surface contact point tangential velocity contribution `omega * r`.
    #[inline]
    pub fn rim_speed_cm_s(&self, radius_cm: f64) -> f64 {
        self.omega_rad_s * radius_cm
    }

    /// Applies torsional sliding damping on the playing surface over `dt_s`.
    pub fn decay_surface_spin(&mut self, mu_spin: f64, gravity_cm_s2: f64, dt_s: f64) -> f64 {
        if self.omega_rad_s.abs() < 1e-9 || mu_spin <= 0.0 {
            return 0.0;
        }
        let ke_before = 0.5 * self.inertia_g_cm2 * self.omega_rad_s * self.omega_rad_s;
        let alpha = (mu_spin * gravity_cm_s2 / 1.5).max(0.0);
        let sign = self.omega_rad_s.signum();
        let next = self.omega_rad_s - sign * alpha * dt_s;
        if next * sign <= 0.0 {
            self.omega_rad_s = 0.0;
        } else {
            self.omega_rad_s = next;
        }
        let ke_after = 0.5 * self.inertia_g_cm2 * self.omega_rad_s * self.omega_rad_s;
        (ke_before - ke_after).max(0.0)
    }
}

/// Resolves coupled linear + angular tangential impulse between two colliding disks
/// along unit tangent `t = (-ny, nx)` given normal impulse `jn`.
pub fn resolve_spin_coupled_impact(
    va: &mut Vec2Fx,
    vb: &mut Vec2Fx,
    spin_a: &mut DiskSpinState,
    spin_b: &mut DiskSpinState,
    ma: f64,
    mb: f64,
    ra: f64,
    rb: f64,
    t: (f64, f64),
    jn: f64,
    mu_contact: f64,
) -> f64 {
    if jn <= 0.0 || mu_contact <= 0.0 {
        return 0.0;
    }
    let (mut vax, mut vay) = va.to_f64_pair();
    let (mut vbx, mut vby) = vb.to_f64_pair();

    let ke_before = 0.5 * ma * (vax * vax + vay * vay)
        + 0.5 * mb * (vbx * vbx + vby * vby)
        + 0.5 * spin_a.inertia_g_cm2 * spin_a.omega_rad_s * spin_a.omega_rad_s
        + 0.5 * spin_b.inertia_g_cm2 * spin_b.omega_rad_s * spin_b.omega_rad_s;

    let vt_cm = (vbx - vax) * t.0 + (vby - vay) * t.1;
    let vt_contact = vt_cm + spin_b.omega_rad_s * rb + spin_a.omega_rad_s * ra;

    let inv_m_t = (1.0 / ma)
        + (1.0 / mb)
        + (ra * ra) / spin_a.inertia_g_cm2.max(1e-9)
        + (rb * rb) / spin_b.inertia_g_cm2.max(1e-9);
    let jt_raw = -vt_contact / inv_m_t;
    let jt_max = mu_contact * jn;
    let jt = jt_raw.clamp(-jt_max, jt_max);

    vax -= (jt / ma) * t.0;
    vay -= (jt / ma) * t.1;
    vbx += (jt / mb) * t.0;
    vby += (jt / mb) * t.1;
    spin_a.omega_rad_s -= (jt * ra) / spin_a.inertia_g_cm2.max(1e-9);
    spin_b.omega_rad_s -= (jt * rb) / spin_b.inertia_g_cm2.max(1e-9);

    *va = Vec2Fx::from_f64(vax, vay);
    *vb = Vec2Fx::from_f64(vbx, vby);

    let ke_after = 0.5 * ma * (vax * vax + vay * vay)
        + 0.5 * mb * (vbx * vbx + vby * vby)
        + 0.5 * spin_a.inertia_g_cm2 * spin_a.omega_rad_s * spin_a.omega_rad_s
        + 0.5 * spin_b.inertia_g_cm2 * spin_b.omega_rad_s * spin_b.omega_rad_s;

    (ke_before - ke_after).max(0.0)
}
