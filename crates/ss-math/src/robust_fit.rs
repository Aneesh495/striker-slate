use serde::{Deserialize, Serialize};

use crate::error::MathError;
use crate::homography::{estimate_homography_dlt, Homography3x3};
use crate::lin_alg::{solve_weighted_least_squares, DenseMat};
use crate::prng::SplitMix64;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HuberFitResult {
    pub coeffs: Vec<f64>,
    pub iterations: usize,
    pub weighted_rmse: f64,
    pub inlier_fraction: f64,
}

/// Fits linear model `A x ~= b` under Huber M-estimator loss via Iteratively
/// Reweighted Least Squares (IRLS), suppressing sporadic optical tracker outliers.
pub fn fit_huber_irls(
    design: &DenseMat,
    targets: &[f64],
    delta_huber: f64,
    max_iters: usize,
    ridge: f64,
) -> Result<HuberFitResult, MathError> {
    if design.rows == 0 || design.rows != targets.len() || design.cols == 0 {
        return Err(MathError::InvalidParameter {
            reason: "invalid dimensions for fit_huber_irls".to_string(),
        });
    }
    let m = design.rows;
    let d = design.cols;
    let mut weights = vec![1.0_f64; m];
    let mut coeffs = vec![0.0_f64; d];
    let mut iters = 0;

    for k in 0..max_iters.max(1) {
        iters = k + 1;
        coeffs = solve_weighted_least_squares(design, targets, &weights, ridge)?;

        let mut max_w_diff = 0.0_f64;
        for i in 0..m {
            let mut pred = 0.0;
            for j in 0..d {
                pred += design.get(i, j) * coeffs[j];
            }
            let r = (targets[i] - pred).abs();
            let nw = if r <= delta_huber {
                1.0
            } else {
                delta_huber / r.max(1e-12)
            };
            max_w_diff = max_w_diff.max((nw - weights[i]).abs());
            weights[i] = nw;
        }
        if max_w_diff < 1e-6 && k >= 2 {
            break;
        }
    }

    let mut sq_sum = 0.0;
    let mut w_sum = 0.0;
    let mut inliers = 0usize;
    for i in 0..m {
        let mut pred = 0.0;
        for j in 0..d {
            pred += design.get(i, j) * coeffs[j];
        }
        let r = targets[i] - pred;
        if r.abs() <= delta_huber * 1.5 {
            inliers += 1;
        }
        sq_sum += weights[i] * r * r;
        w_sum += weights[i];
    }

    Ok(HuberFitResult {
        coeffs,
        iterations: iters,
        weighted_rmse: (sq_sum / w_sum.max(1e-12)).sqrt(),
        inlier_fraction: inliers as f64 / m as f64,
    })
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RansacHomographyResult {
    pub homography: Homography3x3,
    pub inlier_indices: Vec<usize>,
    pub inlier_rmse_cm: f64,
}

/// Robustly estimates camera-to-board homography via RANSAC across noisy correspondences,
/// rejecting mismatched corner detections before polishing DLT on consensus inliers.
pub fn ransac_homography_dlt(
    correspondences: &[((f64, f64), (f64, f64))],
    inlier_thresh_cm: f64,
    iterations: usize,
    seed: u64,
) -> Result<RansacHomographyResult, MathError> {
    if correspondences.len() < 4 {
        return Err(MathError::InvalidParameter {
            reason: "RANSAC homography requires >= 4 correspondences".to_string(),
        });
    }
    let mut rng = SplitMix64::new(seed);
    let n = correspondences.len();
    let mut best_inliers: Vec<usize> = Vec::new();
    let mut best_score = f64::INFINITY;

    for _ in 0..iterations.max(24) {
        let mut pick = Vec::with_capacity(4);
        while pick.len() < 4 {
            let idx = rng.gen_range_usize(n);
            if !pick.contains(&idx) {
                pick.push(idx);
            }
        }
        let subset: Vec<_> = pick.iter().map(|&idx| correspondences[idx]).collect();
        let Ok((h_cand, _)) = estimate_homography_dlt(&subset) else {
            continue;
        };

        let mut inliers = Vec::new();
        let mut err_sum = 0.0;
        for (idx, &((u, v), (wx, wy))) in correspondences.iter().enumerate() {
            if let Ok((px, py)) = h_cand.apply(u, v) {
                let d = ((px - wx).powi(2) + (py - wy).powi(2)).sqrt();
                if d <= inlier_thresh_cm {
                    inliers.push(idx);
                    err_sum += d;
                }
            }
        }

        if inliers.len() > best_inliers.len()
            || (inliers.len() == best_inliers.len() && err_sum < best_score)
        {
            best_inliers = inliers;
            best_score = err_sum;
        }
    }

    if best_inliers.len() < 4 {
        let (h, rmse) = estimate_homography_dlt(correspondences)?;
        return Ok(RansacHomographyResult {
            homography: h,
            inlier_indices: (0..n).collect(),
            inlier_rmse_cm: rmse,
        });
    }

    let inlier_pairs: Vec<_> = best_inliers.iter().map(|&i| correspondences[i]).collect();
    let (refined_h, rmse) = estimate_homography_dlt(&inlier_pairs)?;
    Ok(RansacHomographyResult {
        homography: refined_h,
        inlier_indices: best_inliers,
        inlier_rmse_cm: rmse,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn huber_irls_and_ransac_reject_outliers() {
        // y = 2*x + 1 with one gross outlier
        let xs = [0.0, 1.0, 2.0, 3.0, 4.0, 5.0];
        let ys = [1.0, 3.0, 5.0, 45.0, 9.0, 11.0];
        let mut a = DenseMat::zeros(xs.len(), 2);
        for (i, &x) in xs.iter().enumerate() {
            a.set(i, 0, x);
            a.set(i, 1, 1.0);
        }
        let res = fit_huber_irls(&a, &ys, 0.8, 25, 1e-8).unwrap();
        assert!((res.coeffs[0] - 2.0).abs() < 0.15);
        assert!((res.coeffs[1] - 1.0).abs() < 0.25);

        let corr = vec![
            ((0.0, 0.0), (0.0, 0.0)),
            ((100.0, 0.0), (10.0, 0.0)),
            ((100.0, 100.0), (10.0, 10.0)),
            ((0.0, 100.0), (0.0, 10.0)),
            ((50.0, 50.0), (5.0, 5.0)),
            ((20.0, 80.0), (22.0, -9.0)), // corrupted marker
        ];
        let ran = ransac_homography_dlt(&corr, 0.25, 80, 12).unwrap();
        assert_eq!(ran.inlier_indices.len(), 5);
        assert!(ran.inlier_rmse_cm < 1e-4);
    }
}
