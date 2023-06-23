use core::f64::consts::TAU;

/// In-place Radix-2 Cooley-Tukey Fast Fourier Transform for spectral analysis
/// of physical video tracking residuals and impact vibration frequencies.
pub fn fft_radix2(real: &mut [f64], imag: &mut [f64]) {
    let n = real.len();
    assert_eq!(n, imag.len());
    assert!(n.is_power_of_two(), "FFT length must be a power of 2");
    if n <= 1 {
        return;
    }

    // Bit-reversal permutation
    let mut j = 0_usize;
    for i in 1..n {
        let mut bit = n >> 1;
        while (j & bit) != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j ^= bit;
        if i < j {
            real.swap(i, j);
            imag.swap(i, j);
        }
    }

    let mut len = 2_usize;
    while len <= n {
        let half = len / 2;
        let ang_step = -TAU / (len as f64);
        let (w_len_s, w_len_c) = ang_step.sin_cos();
        for start in (0..n).step_by(len) {
            let mut wr = 1.0_f64;
            let mut wi = 0.0_f64;
            for k in 0..half {
                let u_idx = start + k;
                let v_idx = u_idx + half;
                let tr = wr * real[v_idx] - wi * imag[v_idx];
                let ti = wr * imag[v_idx] + wi * real[v_idx];
                real[v_idx] = real[u_idx] - tr;
                imag[v_idx] = imag[u_idx] - ti;
                real[u_idx] += tr;
                imag[u_idx] += ti;
                let next_wr = wr * w_len_c - wi * w_len_s;
                wi = wr * w_len_s + wi * w_len_c;
                wr = next_wr;
            }
        }
        len <<= 1;
    }
}

pub fn power_spectrum_db(signal: &[f64]) -> Vec<f64> {
    let n = signal.len().next_power_of_two();
    let mut re = vec![0.0_f64; n];
    let mut im = vec![0.0_f64; n];
    for (i, &v) in signal.iter().enumerate() {
        re[i] = v;
    }
    fft_radix2(&mut re, &mut im);
    let bins = n / 2 + 1;
    (0..bins)
        .map(|k| {
            let p = (re[k] * re[k] + im[k] * im[k]) / (n as f64);
            10.0 * p.max(1e-18).log10()
        })
        .collect()
}
