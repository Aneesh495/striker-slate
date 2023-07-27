use serde::{Deserialize, Serialize};

use crate::error::MathError;
use crate::lin_alg::{solve_linear_system, DenseMat};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EigenDecomposition {
    pub eigenvalues: Vec<f64>,
    pub eigenvectors_cols: Vec<Vec<f64>>,
    pub iterations_used: usize,
    pub off_diag_norm: f64,
}

/// Computes all real eigenvalues and orthonormal eigenvectors of a symmetric `n x n`
/// matrix via classical Jacobi cyclic rotations, sorted descending by eigenvalue.
pub fn jacobi_symmetric_eigen(mat: &DenseMat, max_iters: usize) -> Result<EigenDecomposition, MathError> {
    if mat.rows != mat.cols || mat.rows == 0 {
        return Err(MathError::InvalidParameter {
            reason: "Jacobi eigensolver requires non-empty square matrix".to_string(),
        });
    }
    let n = mat.rows;
    let mut a = mat.clone();
    // Symmetrize input defensively
    for i in 0..n {
        for j in (i + 1)..n {
            let avg = 0.5 * (a.get(i, j) + a.get(j, i));
            a.set(i, j, avg);
            a.set(j, i, avg);
        }
    }

    let mut v = DenseMat::identity(n);
    let mut iters = 0;

    for sweep in 0..max_iters.max(n * n * 5) {
        iters = sweep + 1;
        let mut max_val = 0.0_f64;
        let mut p = 0usize;
        let mut q = 1usize;
        for i in 0..n {
            for j in (i + 1)..n {
                let val = a.get(i, j).abs();
                if val > max_val {
                    max_val = val;
                    p = i;
                    q = j;
                }
            }
        }
        if max_val < 1e-12 || n < 2 {
            break;
        }

        let app = a.get(p, p);
        let aqq = a.get(q, q);
        let apq = a.get(p, q);
        let tau = (aqq - app) / (2.0 * apq);
        let t = if tau >= 0.0 {
            1.0 / (tau + (1.0 + tau * tau).sqrt())
        } else {
            -1.0 / (-tau + (1.0 + tau * tau).sqrt())
        };
        let c = 1.0 / (1.0 + t * t).sqrt();
        let s = t * c;

        a.set(p, p, app - t * apq);
        a.set(q, q, aqq + t * apq);
        a.set(p, q, 0.0);
        a.set(q, p, 0.0);

        for k in 0..n {
            if k != p && k != q {
                let akp = a.get(k, p);
                let akq = a.get(k, q);
                let np = c * akp - s * akq;
                let nq = s * akp + c * akq;
                a.set(k, p, np);
                a.set(p, k, np);
                a.set(k, q, nq);
                a.set(q, k, nq);
            }
            let vkp = v.get(k, p);
            let vkq = v.get(k, q);
            v.set(k, p, c * vkp - s * vkq);
            v.set(k, q, s * vkp + c * vkq);
        }
    }

    let mut off_norm = 0.0;
    for i in 0..n {
        for j in (i + 1)..n {
            off_norm += a.get(i, j) * a.get(i, j);
        }
    }

    let mut pairs: Vec<(f64, Vec<f64>)> = (0..n)
        .map(|j| {
            let col: Vec<f64> = (0..n).map(|r| v.get(r, j)).collect();
            (a.get(j, j), col)
        })
        .collect();
    pairs.sort_by(|x, y| y.0.total_cmp(&x.0));

    Ok(EigenDecomposition {
        eigenvalues: pairs.iter().map(|p| p.0).collect(),
        eigenvectors_cols: pairs.into_iter().map(|p| p.1).collect(),
        iterations_used: iters,
        off_diag_norm: off_norm.sqrt(),
    })
}

/// Computes squared Mahalanobis distance `(x - mu)^T Sigma^{-1} (x - mu)` with optional ridge.
pub fn mahalanobis_sq(x: &[f64], mean: &[f64], cov: &DenseMat, ridge: f64) -> Result<f64, MathError> {
    let n = x.len();
    if mean.len() != n || cov.rows != n || cov.cols != n || n == 0 {
        return Err(MathError::InvalidParameter {
            reason: "dimension mismatch in mahalanobis_sq".to_string(),
        });
    }
    let mut reg_cov = cov.clone();
    for i in 0..n {
        reg_cov.set(i, i, reg_cov.get(i, i) + ridge.max(1e-12));
    }
    let diff: Vec<f64> = x.iter().zip(mean.iter()).map(|(a, b)| a - b).collect();
    let inv_diff = solve_linear_system(&reg_cov, &diff)?;
    Ok(diff.iter().zip(inv_diff.iter()).map(|(a, b)| a * b).sum())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jacobi_eigen_recovers_symmetric_eigenpairs_and_mahalanobis() {
        let mut m = DenseMat::zeros(3, 3);
        m.set(0, 0, 4.0);
        m.set(0, 1, 1.0);
        m.set(1, 0, 1.0);
        m.set(1, 1, 3.0);
        m.set(2, 2, 2.0);
        let eig = jacobi_symmetric_eigen(&m, 100).unwrap();
        assert!(eig.off_diag_norm < 1e-10);
        let sum_eigs: f64 = eig.eigenvalues.iter().sum();
        assert!((sum_eigs - 9.0).abs() < 1e-9);

        let d2 = mahalanobis_sq(&[2.0, 0.0, 0.0], &[0.0, 0.0, 0.0], &DenseMat::identity(3), 0.0).unwrap();
        assert!((d2 - 4.0).abs() < 1e-9);
    }
}
