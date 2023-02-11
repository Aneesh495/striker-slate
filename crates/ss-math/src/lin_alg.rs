use crate::error::MathError;

/// Dense row-major `rows x cols` matrix in `f64` for calibration least-squares
/// and continuous shot optimization.
#[derive(Debug, Clone, PartialEq)]
pub struct DenseMat {
    pub rows: usize,
    pub cols: usize,
    pub data: Vec<f64>,
}

impl DenseMat {
    pub fn zeros(rows: usize, cols: usize) -> Self {
        Self {
            rows,
            cols,
            data: vec![0.0; rows * cols],
        }
    }

    pub fn identity(n: usize) -> Self {
        let mut m = Self::zeros(n, n);
        for i in 0..n {
            m.set(i, i, 1.0);
        }
        m
    }

    #[inline]
    pub fn get(&self, r: usize, c: usize) -> f64 {
        self.data[r * self.cols + c]
    }

    #[inline]
    pub fn set(&mut self, r: usize, c: usize, v: f64) {
        self.data[r * self.cols + c] = v;
    }

    pub fn transpose(&self) -> Self {
        let mut out = Self::zeros(self.cols, self.rows);
        for r in 0..self.rows {
            for c in 0..self.cols {
                out.set(c, r, self.get(r, c));
            }
        }
        out
    }

    pub fn matmul(&self, rhs: &Self) -> Result<Self, MathError> {
        if self.cols != rhs.rows {
            return Err(MathError::InvalidParameter {
                reason: format!(
                    "matrix dimension mismatch: {}x{} * {}x{}",
                    self.rows, self.cols, rhs.rows, rhs.cols
                ),
            });
        }
        let mut out = Self::zeros(self.rows, rhs.cols);
        for i in 0..self.rows {
            for k in 0..self.cols {
                let a = self.get(i, k);
                for j in 0..rhs.cols {
                    out.data[i * rhs.cols + j] += a * rhs.get(k, j);
                }
            }
        }
        Ok(out)
    }

    pub fn mul_vec(&self, v: &[f64]) -> Result<Vec<f64>, MathError> {
        if self.cols != v.len() {
            return Err(MathError::InvalidParameter {
                reason: "matrix-vector dimension mismatch".to_string(),
            });
        }
        let mut out = vec![0.0; self.rows];
        for r in 0..self.rows {
            let mut sum = 0.0;
            for c in 0..self.cols {
                sum += self.get(r, c) * v[c];
            }
            out[r] = sum;
        }
        Ok(out)
    }
}

/// Solves a dense linear system `A x = b` via partial-pivoted Gaussian elimination.
pub fn solve_linear_system(a: &DenseMat, b: &[f64]) -> Result<Vec<f64>, MathError> {
    if a.rows != a.cols || a.rows != b.len() {
        return Err(MathError::InvalidParameter {
            reason: "system must be square and match rhs length".to_string(),
        });
    }
    let n = a.rows;
    let mut mat = a.clone();
    let mut rhs = b.to_vec();

    for col in 0..n {
        let mut pivot_row = col;
        let mut best_abs = mat.get(col, col).abs();
        for r in (col + 1)..n {
            let v = mat.get(r, col).abs();
            if v > best_abs {
                best_abs = v;
                pivot_row = r;
            }
        }
        if best_abs < 1e-13 {
            return Err(MathError::DegenerateGeometry {
                reason: format!("singular matrix at pivot {col}"),
            });
        }
        if pivot_row != col {
            for c in 0..n {
                let tmp = mat.get(col, c);
                mat.set(col, c, mat.get(pivot_row, c));
                mat.set(pivot_row, c, tmp);
            }
            rhs.swap(col, pivot_row);
        }
        let diag = mat.get(col, col);
        for r in (col + 1)..n {
            let factor = mat.get(r, col) / diag;
            if factor == 0.0 {
                continue;
            }
            for c in col..n {
                let nv = mat.get(r, c) - factor * mat.get(col, c);
                mat.set(r, c, nv);
            }
            rhs[r] -= factor * rhs[col];
        }
    }

    let mut x = vec![0.0; n];
    for i in (0..n).rev() {
        let mut sum = rhs[i];
        for j in (i + 1)..n {
            sum -= mat.get(i, j) * x[j];
        }
        x[i] = sum / mat.get(i, i);
    }
    Ok(x)
}

/// Solves ridge-regularized weighted least squares `(A^T W A + lambda I) x = A^T W b`.
pub fn solve_weighted_least_squares(
    a: &DenseMat,
    b: &[f64],
    weights: &[f64],
    ridge_lambda: f64,
) -> Result<Vec<f64>, MathError> {
    if a.rows != b.len() || a.rows != weights.len() {
        return Err(MathError::InvalidParameter {
            reason: "least squares row count mismatch".to_string(),
        });
    }
    let m = a.rows;
    let n = a.cols;
    let mut ata = DenseMat::zeros(n, n);
    let mut atb = vec![0.0; n];

    for i in 0..m {
        let w = weights[i].max(0.0);
        for r in 0..n {
            let ar = a.get(i, r);
            atb[r] += w * ar * b[i];
            for c in 0..n {
                let cur = ata.get(r, c);
                ata.set(r, c, cur + w * ar * a.get(i, c));
            }
        }
    }
    for i in 0..n {
        ata.set(i, i, ata.get(i, i) + ridge_lambda);
    }
    solve_linear_system(&ata, &atb)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn least_squares_recovers_linear_model() {
        let mut a = DenseMat::zeros(4, 2);
        let b = [3.0, 5.0, 7.0, 9.0];
        let w = [1.0; 4];
        for i in 0..4 {
            a.set(i, 0, 1.0);
            a.set(i, 1, (i + 1) as f64);
        }
        let x = solve_weighted_least_squares(&a, &b, &w, 1e-9).unwrap();
        assert!((x[0] - 1.0).abs() < 1e-5);
        assert!((x[1] - 2.0).abs() < 1e-5);
    }
}
