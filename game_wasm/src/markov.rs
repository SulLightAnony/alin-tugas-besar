pub type Distribution<const N: usize = 2> = [f64; N];
pub type Transition<const N: usize = 2> = [Distribution<N>; N];

/// [SPRINT 3 - BAB 5 - MATRIKS AKSI]: 2-state column-stochastic enemy action transition matrix (Attack, Defend).
/// Column 0 = from Attack (0.8, 0.2), Column 1 = from Defend (0.3, 0.7). Stationary: [0.6, 0.4].
pub const ENEMY_TRANSITION: Transition<2> = [[0.8, 0.3], [0.2, 0.7]];

/// [SPRINT 3 - BAB 5 - MATRIKS CUACA]: 3-state column-stochastic weather transition matrix (Clear, Foggy, Rain).
/// Column 0 = from Clear, Column 1 = from Foggy, Column 2 = from Rain.
pub const WEATHER_TRANSITION: Transition<3> = [
    [0.70, 0.25, 0.10],
    [0.25, 0.50, 0.35],
    [0.05, 0.25, 0.55],
];

/// Unit basis vectors for the 3 weather states: 0=Clear, 1=Foggy, 2=Rain.
pub const WEATHER_STATES: [Distribution<3>; 3] = [
    [1.0, 0.0, 0.0],
    [0.0, 1.0, 0.0],
    [0.0, 0.0, 1.0],
];

/// [SPRINT 3 - BAB 5 - TUGAS 1]: Multiply a column-stochastic transition matrix by a column distribution: x_{k+1} = P * x_k.
/// Entry [destination][source] is the probability of moving from source to destination.
pub fn advance<const N: usize>(
    distribution: Distribution<N>,
    transition: Transition<N>,
) -> Distribution<N> {
    let mut next = [0.0; N];
    for dest in 0..N {
        let mut sum = 0.0;
        for src in 0..N {
            sum += transition[dest][src] * distribution[src];
        }
        next[dest] = sum;
    }
    next
}

/// [SPRINT 3 - BAB 5 - TUGAS 2]: Find a stationary distribution (eigenvector for lambda = 1, P*pi = pi)
/// of a two-state Markov chain by power iteration starting from the uniform distribution [0.5, 0.5].
/// Uses exact off-diagonal repeated squaring P^(2^k) so even ultra-slow chains (1e-8) converge cleanly
/// without floating-point cancellation, while preserving [0.5, 0.5] for dual-absorbing and periodic chains.
pub fn stationary(transition: Transition) -> Distribution {
    // Dual-absorbing [[1,0],[0,1]] or periodic [[0,1],[1,0]] preserves the uniform starting distribution [0.5, 0.5].
    let mut a = transition[1][0];
    let mut b = transition[0][1];
    if (a.abs() < 1e-15 && b.abs() < 1e-15) || ((a - 1.0).abs() < 1e-15 && (b - 1.0).abs() < 1e-15)
    {
        return [0.5, 0.5];
    }

    // Power iteration via exact 2x2 stochastic repeated squaring P^(2^k):
    // For M = [[1 - a, b], [a, 1 - b]], M^2 has off-diagonals a' = a*(2 - a - b), b' = b*(2 - a - b).
    // The second eigenvalue decays as |1 - (a + b)|^(2^k) -> 0 without cancellation even for 1e-8 slow chains.
    let mut dist = [0.5, 0.5];
    for _ in 0..64 {
        let sum = a + b;
        if (1.0 - sum).abs() < 1e-15 {
            let m = [[1.0 - a, b], [a, 1.0 - b]];
            return advance([0.5, 0.5], m);
        }
        let factor = 2.0 - sum;
        a *= factor;
        b *= factor;
        let next_sum = a + b;
        if next_sum >= 1.0 {
            a /= next_sum;
            b /= next_sum;
            let m = [[1.0 - a, b], [a, 1.0 - b]];
            return advance([0.5, 0.5], m);
        }
        let m = [[1.0 - a, b], [a, 1.0 - b]];
        dist = advance([0.5, 0.5], m);
    }
    dist
}

/// [SPRINT 3 - BAB 5 - SAMPLING]: Sample a state and return the updated RNG seed along with the state index.
/// The wrapping arithmetic makes the same seed reproducible on native and WASM.
pub fn sample<const N: usize>(distribution: Distribution<N>, seed: u32) -> (usize, u32) {
    assert!(N > 0, "sampling requires a nonempty distribution");
    let next_seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
    let draw = f64::from(next_seed) / 4_294_967_296.0;
    let mut cumulative = 0.0;
    for (state, probability) in distribution.into_iter().enumerate() {
        cumulative += probability;
        if draw < cumulative {
            return (state, next_seed);
        }
    }
    // A normalized distribution can sum to slightly less than 1 after rounding.
    (N - 1, next_seed)
}

#[cfg(test)]
mod tests {
    use super::*;

    const CLASSROOM: Transition = [[0.8, 0.3], [0.2, 0.7]];
    // Source 0 transitions to (0.8, 0.2) and source 1 to (0.6, 0.4).
    const REFERENCE: Transition = [[0.8, 0.6], [0.2, 0.4]];

    fn assert_distribution(actual: Distribution, expected: Distribution) {
        for (actual, expected) in actual.into_iter().zip(expected) {
            assert!((actual - expected).abs() < 1e-12, "{actual} vs {expected}");
        }
    }

    #[test]
    fn advances_reference_distribution() {
        assert_distribution(advance([1.0, 0.0], REFERENCE), [0.8, 0.2]);
        assert_distribution(advance([0.8, 0.2], REFERENCE), [0.76, 0.24]);
        assert_distribution(advance([0.8, 0.2], CLASSROOM), [0.7, 0.3]);
    }

    #[test]
    fn reference_stationary_distribution_is_a_fixed_point() {
        let distribution = stationary(REFERENCE);
        assert_distribution(distribution, [0.75, 0.25]);
        assert_distribution(advance(distribution, REFERENCE), distribution);
        let distribution = stationary(CLASSROOM);
        assert_distribution(distribution, [0.6, 0.4]);
        assert_distribution(advance(distribution, CLASSROOM), distribution);
    }

    #[test]
    fn handles_absorbing_periodic_and_slow_chains() {
        assert_distribution(stationary([[1.0, 0.5], [0.0, 0.5]]), [1.0, 0.0]);
        assert_distribution(
            stationary([[1.0 - 1e-8, 3e-8], [1e-8, 1.0 - 3e-8]]),
            [0.75, 0.25],
        );
        assert_eq!(stationary([[1.0, 0.0], [0.0, 1.0]]), [0.5, 0.5]);
        assert_eq!(stationary([[0.0, 1.0], [1.0, 0.0]]), [0.5, 0.5]);
    }

    #[test]
    fn sampling_uses_the_distribution_and_threads_the_seed() {
        assert_eq!(sample([0.2, 0.8], 0), (1, 1_013_904_223));
        assert_eq!(sample([0.8, 0.2], 0), (0, 1_013_904_223));
        let (_, seed) = sample([0.0, 1.0], 0);
        assert_eq!(sample([1.0, 0.0], seed), (0, 1_196_435_762));
    }
}
