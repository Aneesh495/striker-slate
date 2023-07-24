use crate::error::MathError;

/// Real roots of a polynomial sorted ascending.
#[derive(Debug, Clone, PartialEq)]
pub struct PolyRoots {
    pub roots: Vec<f64>,
    pub max_residual: f64,
}

#[inline]
pub fn eval_poly_horner(coeffs_desc: &[f64], x: f64) -> f64 {
    let mut acc = 0.0_f64;
    for &c in coeffs_desc {
        acc = acc * x + c;
    }
    acc
}

#[inline]
fn eval_poly_deriv(coeffs_desc: &[f64], x: f64) -> f64 {
    let n = coeffs_desc.len();
    if n <= 1 {
        return 0.0;
    }
    let mut acc = 0.0_f64;
    for (idx, &c) in coeffs_desc[..n - 1].iter().enumerate() {
        let deg = (n - 1 - idx) as f64;
        acc = acc * x + c * deg;
    }
    acc
}

/// Solves `a*x^2 + b*x + c = 0` using numerically stable Citardauq form.
pub fn solve_quadratic_real(a: f64, b: f64, c: f64) -> Vec<f64> {
    if a.abs() < 1e-14 {
        if b.abs() < 1e-14 {
            return Vec::new();
        }
        return vec![-c / b];
    }
    let disc = b * b - 4.0 * a * c;
    if disc < -1e-12 {
        return Vec::new();
    }
    let disc_clamped = disc.max(0.0).sqrt();
    if disc_clamped == 0.0 {
        return vec![-b / (2.0 * a)];
    }
    let q = -0.5 * (b + b.signum() * disc_clamped);
    let mut r1 = q / a;
    let mut r2 = if q.abs() > 1e-15 { c / q } else { r1 };
    if r1 > r2 {
        std::mem::swap(&mut r1, &mut r2);
    }
    if (r1 - r2).abs() < 1e-12 {
        vec![0.5 * (r1 + r2)]
    } else {
        vec![r1, r2]
    }
}

/// Solves depressed + shifted real cubic `a*x^3 + b*x^2 + c*x + d = 0` via Cardano/trigonometric formula
/// followed by Newton-Raphson polishing.
pub fn solve_cubic_real(a: f64, b: f64, c: f64, d: f64) -> Result<PolyRoots, MathError> {
    if !a.is_finite() || !b.is_finite() || !c.is_finite() || !d.is_finite() {
        return Err(MathError::InvalidParameter {
            reason: "non-finite cubic coefficient".to_string(),
        });
    }
    if a.abs() < 1e-14 {
        let mut r = solve_quadratic_real(b, c, d);
        r.sort_by(|x, y| x.total_cmp(y));
        let max_res = r
            .iter()
            .map(|&x| eval_poly_horner(&[b, c, d], x).abs())
            .fold(0.0_f64, f64::max);
        return Ok(PolyRoots {
            roots: r,
            max_residual: max_res,
        });
    }

    let b1 = b / a;
    let c1 = c / a;
    let d1 = d / a;

    let shift = b1 / 3.0;
    let p = c1 - b1 * shift;
    let q = (2.0 * b1 * b1 * b1 - 9.0 * b1 * c1 + 27.0 * d1) / 27.0;
    let disc = (q * 0.5).powi(2) + (p / 3.0).powi(3);

    let mut roots = if disc > 1e-14 {
        let s = disc.sqrt();
        let u = (-0.5 * q + s).cbrt();
        let v = (-0.5 * q - s).cbrt();
        vec![u + v - shift]
    } else if disc.abs() <= 1e-14 {
        if q.abs() < 1e-14 {
            vec![-shift]
        } else {
            let u = (-0.5 * q).cbrt();
            vec![2.0 * u - shift, -u - shift]
        }
    } else {
        let r = (-p / 3.0).max(0.0).sqrt();
        let phi_arg = (-0.5 * q / (r * r * r).max(1e-18)).clamp(-1.0, 1.0);
        let phi = phi_arg.acos() / 3.0;
        let step = 2.0 * std::f64::consts::PI / 3.0;
        vec![
            2.0 * r * phi.cos() - shift,
            2.0 * r * (phi + step).cos() - shift,
            2.0 * r * (phi + 2.0 * step).cos() - shift,
        ]
    };

    let coeffs = [a, b, c, d];
    polish_roots(&coeffs, &mut roots);
    let max_res = roots
        .iter()
        .map(|&x| eval_poly_horner(&coeffs, x).abs())
        .fold(0.0_f64, f64::max);

    Ok(PolyRoots {
        roots,
        max_residual: max_res,
    })
}

/// Solves quartic `c4*x^4 + c3*x^3 + c2*x^2 + c1*x + c0 = 0` via Ferrari resolvent cubic.
pub fn solve_quartic_real(c4: f64, c3: f64, c2: f64, c1: f64, c0: f64) -> Result<PolyRoots, MathError> {
    if ![c4, c3, c2, c1, c0].iter().all(|x| x.is_finite()) {
        return Err(MathError::InvalidParameter {
            reason: "non-finite quartic coefficient".to_string(),
        });
    }
    if c4.abs() < 1e-14 {
        return solve_cubic_real(c3, c2, c1, c0);
    }

    let a = c3 / c4;
    let b = c2 / c4;
    let c = c1 / c4;
    let d = c0 / c4;

    let a2 = a * a;
    let shift = -0.25 * a;
    let p = -0.375 * a2 + b;
    let q = 0.125 * a2 * a - 0.5 * a * b + c;
    let r = -0.01171875 * a2 * a2 + 0.0625 * a2 * b - 0.25 * a * c + d;

    let mut roots = Vec::new();
    if q.abs() < 1e-12 {
        // Biquadratic y^4 + p y^2 + r = 0
        for z in solve_quadratic_real(1.0, p, r) {
            if z >= -1e-12 {
                let sz = z.max(0.0).sqrt();
                roots.push(sz + shift);
                if sz > 1e-12 {
                    roots.push(-sz + shift);
                }
            }
        }
    } else {
        // Resolvent cubic: y^3 - (p/2) y^2 - r y + (4pr - q^2)/8 = 0
        let res_cubic = solve_cubic_real(1.0, -0.5 * p, -r, 0.5 * p * r - 0.125 * q * q)?;
        let mut chosen_y = res_cubic.roots[0];
        for &ry in &res_cubic.roots {
            if 2.0 * ry - p > 0.0 {
                chosen_y = ry;
                break;
            }
        }
        let w2 = (2.0 * chosen_y - p).max(0.0);
        let w = w2.sqrt();
        if w > 1e-12 {
            let term = 0.5 * q / w;
            for yr in solve_quadratic_real(1.0, w, chosen_y - term) {
                roots.push(yr + shift);
            }
            for yr in solve_quadratic_real(1.0, -w, chosen_y + term) {
                roots.push(yr + shift);
            }
        }
    }

    let coeffs = [c4, c3, c2, c1, c0];
    polish_roots(&coeffs, &mut roots);
    let max_res = roots
        .iter()
        .map(|&x| eval_poly_horner(&coeffs, x).abs())
        .fold(0.0_f64, f64::max);

    Ok(PolyRoots {
        roots,
        max_residual: max_res,
    })
}

fn polish_roots(coeffs: &[f64], roots: &mut Vec<f64>) {
    for x in roots.iter_mut() {
        for _ in 0..8 {
            let fx = eval_poly_horner(coeffs, *x);
            let dfx = eval_poly_deriv(coeffs, *x);
            if fx.abs() < 1e-14 || dfx.abs() < 1e-15 {
                break;
            }
            let step = (fx / dfx).clamp(-1.0, 1.0);
            *x -= step;
        }
    }
    roots.sort_by(|a, b| a.total_cmp(b));
    roots.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cubic_and_quartic_solvers_recover_all_real_roots() {
        // (x - 1)(x - 2)(x + 3) = x^3 - 7x + 6
        let cub = solve_cubic_real(1.0, 0.0, -7.0, 6.0).unwrap();
        assert_eq!(cub.roots.len(), 3);
        assert!((cub.roots[0] + 3.0).abs() < 1e-9);
        assert!((cub.roots[1] - 1.0).abs() < 1e-9);
        assert!((cub.roots[2] - 2.0).abs() < 1e-9);

        // (x - 1)(x - 2)(x + 1)(x + 3) = x^4 + x^3 - 7x^2 - x + 6
        let qrt = solve_quartic_real(1.0, 1.0, -7.0, -1.0, 6.0).unwrap();
        assert_eq!(qrt.roots.len(), 4);
        assert!((qrt.roots[0] + 3.0).abs() < 1e-7);
        assert!((qrt.roots[1] + 1.0).abs() < 1e-7);
        assert!((qrt.roots[2] - 1.0).abs() < 1e-7);
        assert!((qrt.roots[3] - 2.0).abs() < 1e-7);
    }
}
