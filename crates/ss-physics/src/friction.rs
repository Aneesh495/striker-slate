use ss_math::{Fixed, Vec2Fx};

/// Computes constant Coulomb deceleration vector `a` for a moving disk,
/// along with exact stopping time `t_stop` when speed drops to zero.
#[inline]
pub fn body_deceleration(vel: Vec2Fx, decel_mag: Fixed) -> (Vec2Fx, Fixed) {
    let speed = vel.norm();
    if speed <= Fixed::EPSILON || decel_mag <= Fixed::ZERO {
        return (Vec2Fx::ZERO, Fixed::from_f64(1e4));
    }
    let dir = Vec2Fx::new(vel.x / speed, vel.y / speed);
    let accel = -dir.scale(decel_mag);
    let t_stop = speed / decel_mag;
    (accel, t_stop)
}

/// Integrates position and velocity under constant deceleration `accel` over `dt`,
/// clamping velocity cleanly to zero if `dt >= t_stop`, and returns `(new_pos, new_vel, work_done)`.
pub fn advance_body_analytic(
    pos: Vec2Fx,
    vel: Vec2Fx,
    accel: Vec2Fx,
    mass_g: Fixed,
    dt: Fixed,
    stop_thresh: Fixed,
) -> (Vec2Fx, Vec2Fx, f64) {
    if dt <= Fixed::ZERO || vel == Vec2Fx::ZERO {
        return (pos, vel, 0.0);
    }
    let v0_f = vel.to_f64_pair();
    let speed0 = (v0_f.0 * v0_f.0 + v0_f.1 * v0_f.1).sqrt();
    let a_f = accel.to_f64_pair();
    let decel = (a_f.0 * a_f.0 + a_f.1 * a_f.1).sqrt();
    let dt_f = dt.to_f64();

    if decel > 1e-12 {
        let t_stop = speed0 / decel;
        let eff_dt = dt_f.min(t_stop);
        let nx = pos.x.to_f64() + v0_f.0 * eff_dt + 0.5 * a_f.0 * eff_dt * eff_dt;
        let ny = pos.y.to_f64() + v0_f.1 * eff_dt + 0.5 * a_f.1 * eff_dt * eff_dt;
        let vx = if dt_f >= t_stop { 0.0 } else { v0_f.0 + a_f.0 * eff_dt };
        let vy = if dt_f >= t_stop { 0.0 } else { v0_f.1 + a_f.1 * eff_dt };
        let new_speed = (vx * vx + vy * vy).sqrt();
        let (final_vx, final_vy) = if new_speed < stop_thresh.to_f64() {
            (0.0, 0.0)
        } else {
            (vx, vy)
        };
        let ke0 = 0.5 * mass_g.to_f64() * (v0_f.0 * v0_f.0 + v0_f.1 * v0_f.1);
        let ke1 = 0.5 * mass_g.to_f64() * (final_vx * final_vx + final_vy * final_vy);
        let work = (ke0 - ke1).max(0.0);
        return (
            Vec2Fx::from_f64(nx, ny),
            Vec2Fx::from_f64(final_vx, final_vy),
            work,
        );
    }

    let nx = pos.x + vel.x * dt;
    let ny = pos.y + vel.y * dt;
    (Vec2Fx::new(nx, ny), vel, 0.0)
}
