//! Quantiles of samples.

pub struct Summary {
    pub p50: f64,
    pub p90: f64,
    pub p99: f64,
    pub p999: f64,
    pub max: f64,
    pub mean: f64,
    /// The share of the samples that are 2 µs or more.
    pub slow_share: f64,
}

impl Summary {
    pub fn of(samples: &[f64]) -> Self {
        let sorted = sorted(samples);
        Self {
            p50: at(&sorted, 0.5),
            p90: at(&sorted, 0.9),
            p99: at(&sorted, 0.99),
            p999: at(&sorted, 0.999),
            max: sorted[sorted.len() - 1],
            mean: sorted.iter().sum::<f64>() / sorted.len() as f64,
            slow_share: sorted.iter().filter(|ns| **ns >= 2_000.0).count() as f64
                / sorted.len() as f64,
        }
    }
}

/// Returns the sample at `quantile` (nearest rank).
pub fn quantile(samples: &[f64], quantile: f64) -> f64 {
    at(&sorted(samples), quantile)
}

pub fn median(samples: &[f64]) -> f64 {
    quantile(samples, 0.5)
}

fn sorted(samples: &[f64]) -> Vec<f64> {
    let mut sorted = samples.to_vec();
    sorted.sort_by(f64::total_cmp);
    sorted
}

fn at(sorted: &[f64], quantile: f64) -> f64 {
    let rank = (quantile * sorted.len() as f64).ceil() as usize;
    sorted[rank.clamp(1, sorted.len()) - 1]
}
