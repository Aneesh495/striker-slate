//! Deterministic fixed-point math, 2D vector geometry, quadratic TOI solvers,
//! reproducible PRNGs, canonical SHA-256 digests, and statistical bounds.

pub mod bezier_spline;
pub mod error;
pub mod fft_spectral;
pub mod fixed;
pub mod geometry2d;
pub mod hash;
pub mod histogram2d;
pub mod homography;
pub mod interval;
pub mod kalman;
pub mod kd_tree2d;
pub mod lin_alg;
pub mod matrix_ops;
pub mod optimization;
pub mod poly;
pub mod polynomial_roots;
pub mod prng;
pub mod random_fields;
pub mod robust_fit;
pub mod signal_filter;
pub mod spatial_hash;
pub mod spline;
pub mod stats;
pub mod vec2;

pub use bezier_spline::CubicBezier2D;
pub use error::MathError;
pub use fft_spectral::{fft_radix2, power_spectrum_db};
pub use fixed::Fixed;
pub use geometry2d::{
    capsule_overlaps_disk, convex_hull_2d, evaluate_corridor_clearance, point_to_segment_distance,
    segment_intersection, SightlineClearance,
};
pub use hash::{sha256_bytes, sha256_hex, DigestBuilder};
pub use histogram2d::SpatialHistogram2D;
pub use homography::{estimate_homography_dlt, Homography3x3, LensDistortion};
pub use interval::{classify_interval_disk_separation, GrazingInclusion, IntervalFx};
pub use kalman::DiskStateEkf;
pub use kd_tree2d::{KdPoint, KdTree2D};
pub use lin_alg::{solve_linear_system, solve_weighted_least_squares, DenseMat};
pub use matrix_ops::{jacobi_symmetric_eigen, mahalanobis_sq, EigenDecomposition};
pub use optimization::{golden_section_minimize, nelder_mead_minimize, OptimizationResult};
pub use poly::{solve_quadratic_smallest_nonneg, solve_toi_disks, solve_toi_disks_accelerated, ToiRoot};
pub use polynomial_roots::{
    eval_poly_horner, solve_cubic_real, solve_quadratic_real, solve_quartic_real, PolyRoots,
};
pub use prng::{ChaCha8Rng, NoiseSample, SplitMix64};
pub use random_fields::CoherentNoiseField2D;
pub use robust_fit::{fit_huber_irls, ransac_homography_dlt, HuberFitResult, RansacHomographyResult};
pub use signal_filter::{smooth_savitzky_golay_5pt, zero_phase_lowpass, KinematicsSample};
pub use spatial_hash::{Bvh2D, SpatialItem, UniformGrid2D};
pub use spline::{HermiteTrajectory, TrajectorySample};
pub use stats::{mean_std, quantile, wilson_interval, RunningStats, WilsonBounds};
pub use vec2::{Aabb2, Segment2, Vec2Fx};
