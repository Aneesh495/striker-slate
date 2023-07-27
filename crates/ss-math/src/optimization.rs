use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OptimizationResult {
    pub x: Vec<f64>,
    pub f_val: f64,
    pub evals: usize,
    pub converged: bool,
}

/// 1D Golden-Section minimization on `[lo, hi]` for unimodal scalar objectives
/// (e.g., optimal striker cut speed along an unconstrained lane).
pub fn golden_section_minimize<F: FnMut(f64) -> f64>(
    mut f: F,
    mut lo: f64,
    mut hi: f64,
    tol: f64,
    max_iters: usize,
) -> (f64, f64, usize) {
    let phi = 0.618_033_988_749_894_9_f64;
    let mut c = hi - phi * (hi - lo);
    let mut d = lo + phi * (hi - lo);
    let mut fc = f(c);
    let mut fd = f(d);
    let mut evals = 2usize;

    for _ in 0..max_iters {
        if (hi - lo).abs() < tol {
            break;
        }
        if fc < fd {
            hi = d;
            d = c;
            fd = fc;
            c = hi - phi * (hi - lo);
            fc = f(c);
        } else {
            lo = c;
            c = d;
            fc = fd;
            d = lo + phi * (hi - lo);
            fd = f(d);
        }
        evals += 1;
    }

    if fc <= fd {
        (c, fc, evals)
    } else {
        (d, fd, evals)
    }
}

/// Derivative-free Nelder-Mead simplex minimizer for continuous shot tuning
/// `(baseline_s_cm, aim_angle_rad, speed_cm_s)` in low dimensions.
pub fn nelder_mead_minimize<F: FnMut(&[f64]) -> f64>(
    mut f: F,
    x0: &[f64],
    initial_step: &[f64],
    tol: f64,
    max_evals: usize,
) -> OptimizationResult {
    let n = x0.len();
    assert_eq!(n, initial_step.len());
    let mut simplex: Vec<(Vec<f64>, f64)> = Vec::with_capacity(n + 1);
    simplex.push((x0.to_vec(), f(x0)));
    for i in 0..n {
        let mut p = x0.to_vec();
        p[i] += if initial_step[i].abs() > 1e-12 {
            initial_step[i]
        } else {
            0.05
        };
        let v = f(&p);
        simplex.push((p, v));
    }
    let mut evals = n + 1;
    let mut converged = false;

    while evals < max_evals {
        simplex.sort_by(|a, b| a.1.total_cmp(&b.1));
        let spread = simplex
            .iter()
            .map(|p| (p.1 - simplex[0].1).abs())
            .fold(0.0_f64, f64::max);
        if spread < tol {
            converged = true;
            break;
        }

        // Centroid of best n points
        let mut centroid = vec![0.0_f64; n];
        for i in 0..n {
            for j in 0..n {
                centroid[j] += simplex[i].0[j];
            }
        }
        for c in &mut centroid {
            *c /= n as f64;
        }

        let worst = &simplex[n].0;
        let xr: Vec<f64> = centroid
            .iter()
            .zip(worst.iter())
            .map(|(&c, &w)| c + 1.0 * (c - w))
            .collect();
        let fr = f(&xr);
        evals += 1;

        if fr < simplex[0].1 {
            let xe: Vec<f64> = centroid
                .iter()
                .zip(xr.iter())
                .map(|(&c, &r)| c + 2.0 * (r - c))
                .collect();
            let fe = f(&xe);
            evals += 1;
            simplex[n] = if fe < fr { (xe, fe) } else { (xr, fr) };
        } else if fr < simplex[n - 1].1 {
            simplex[n] = (xr, fr);
        } else {
            let xc: Vec<f64> = if fr < simplex[n].1 {
                centroid
                    .iter()
                    .zip(xr.iter())
                    .map(|(&c, &r)| c + 0.5 * (r - c))
                    .collect()
            } else {
                centroid
                    .iter()
                    .zip(worst.iter())
                    .map(|(&c, &w)| c + 0.5 * (w - c))
                    .collect()
            };
            let fc = f(&xc);
            evals += 1;
            if fc < simplex[n].1 {
                simplex[n] = (xc, fc);
            } else {
                let best_x = simplex[0].0.clone();
                for i in 1..=n {
                    for j in 0..n {
                        simplex[i].0[j] = best_x[j] + 0.5 * (simplex[i].0[j] - best_x[j]);
                    }
                    simplex[i].1 = f(&simplex[i].0);
                    evals += 1;
                }
            }
        }
    }

    simplex.sort_by(|a, b| a.1.total_cmp(&b.1));
    OptimizationResult {
        x: simplex[0].0.clone(),
        f_val: simplex[0].1,
        evals,
        converged,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn golden_section_and_nelder_mead_converge_to_minima() {
        let (x_min, val, _) = golden_section_minimize(|x| (x - 3.25).powi(2), -2.0, 8.0, 1e-7, 80);
        assert!((x_min - 3.25).abs() < 1e-5);
        assert!(val < 1e-10);

        // Rosenbrock-style valley minimum at (1.0, 2.0)
        let res = nelder_mead_minimize(
            |v| (v[0] - 1.0).powi(2) + 4.0 * (v[1] - 2.0).powi(2),
            &[-1.5, 3.8],
            &[0.4, 0.4],
            1e-9,
            600,
        );
        assert!(res.converged);
        assert!((res.x[0] - 1.0).abs() < 1e-3);
        assert!((res.x[1] - 2.0).abs() < 1e-3);
    }
}
