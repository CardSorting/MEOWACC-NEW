// [LAYER: DOMAIN]
//! Official Mark Glickman Glicko-2 Rating System for MEOW/ACC Pooled Competitive Chess.
//!
//! Implements the complete Glicko-2 specification (including Illinois-method volatility
//! root finding, inactivity RD expansion, rating floor/ceiling clamping, and match stakes
//! previews for Win / Draw / Loss outcomes). Zero I/O.

use crate::domain::chess::types::{
    ChessColor, ChessOutcome, ChessPlayerRating, ChessStakesPreview, RATING_CEILING, RATING_FLOOR,
};

const GLICKO2_SCALE: f64 = 173.7178;
const GLICKO2_BASE: f64 = 1500.0;
const TAU: f64 = 0.5;
const CONVERGENCE_TOLERANCE: f64 = 1e-6;
const MIN_RD: f64 = 30.0;
const MAX_RD: f64 = 350.0;
const MIN_VOLATILITY: f64 = 0.01;
const MAX_VOLATILITY: f64 = 0.20;
const INACTIVITY_PERIOD_MS: f64 = 7.0 * 24.0 * 60.0 * 60.0 * 1000.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Glicko2Rating {
    pub rating: f64,
    pub rd: f64,
    pub volatility: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Glicko2Result {
    pub opponent_rating: f64,
    pub opponent_rd: f64,
    /// `1.0` = win, `0.5` = draw, `0.0` = loss.
    pub score: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MatchRatingOutcome {
    pub white_after: Glicko2Rating,
    pub black_after: Glicko2Rating,
    pub white_delta: i32,
    pub black_delta: i32,
}

impl From<&ChessPlayerRating> for Glicko2Rating {
    fn from(p: &ChessPlayerRating) -> Self {
        Self {
            rating: p.rating,
            rd: p.rd,
            volatility: p.volatility,
        }
    }
}

fn sanitize_finite(val: f64, fallback: f64) -> f64 {
    if val.is_finite() {
        val
    } else {
        fallback
    }
}

fn to_mu(rating: f64) -> f64 {
    (sanitize_finite(rating, GLICKO2_BASE).clamp(RATING_FLOOR, RATING_CEILING) - GLICKO2_BASE)
        / GLICKO2_SCALE
}

fn to_phi(rd: f64) -> f64 {
    sanitize_finite(rd, MAX_RD).clamp(MIN_RD, MAX_RD) / GLICKO2_SCALE
}

fn from_mu(mu: f64) -> f64 {
    sanitize_finite(mu * GLICKO2_SCALE + GLICKO2_BASE, GLICKO2_BASE)
        .clamp(RATING_FLOOR, RATING_CEILING)
}

fn from_phi(phi: f64) -> f64 {
    sanitize_finite(phi * GLICKO2_SCALE, MAX_RD).clamp(MIN_RD, MAX_RD)
}

fn g(phi: f64) -> f64 {
    let pi = std::f64::consts::PI;
    1.0 / (1.0 + 3.0 * phi * phi / (pi * pi)).sqrt()
}

fn expected_score_internal(mu: f64, opp_mu: f64, opp_phi: f64) -> f64 {
    let exponent = (-g(opp_phi) * (mu - opp_mu)).clamp(-60.0, 60.0);
    1.0 / (1.0 + exponent.exp())
}

/// Public expected win probability (`0.0..=1.0`) accounting for opponent rating uncertainty.
pub fn expected_score(player: Glicko2Rating, opponent: Glicko2Rating) -> f64 {
    expected_score_internal(
        to_mu(player.rating),
        to_mu(opponent.rating),
        to_phi(opponent.rd),
    )
}

/// Applies gentle inactivity RD expansion when a player returns after extended idle periods.
pub fn apply_inactivity_decay(
    rating: Glicko2Rating,
    last_match_at_ms: Option<u64>,
    now_ms: u64,
) -> Glicko2Rating {
    let Some(last) = last_match_at_ms else {
        return rating;
    };
    if now_ms <= last {
        return rating;
    }
    let periods = ((now_ms - last) as f64 / INACTIVITY_PERIOD_MS).min(52.0);
    if periods < 1.0 {
        return rating;
    }
    let phi = to_phi(rating.rd);
    let sigma = rating.volatility.clamp(MIN_VOLATILITY, MAX_VOLATILITY);
    let decayed_phi = (phi * phi + periods * sigma * sigma).sqrt();
    Glicko2Rating {
        rating: rating.rating,
        rd: from_phi(decayed_phi),
        volatility: sigma,
    }
}

/// Core Mark Glickman Glicko-2 update across 0 or more results in a rating period.
pub fn update_glicko2(player: Glicko2Rating, results: &[Glicko2Result]) -> Glicko2Rating {
    let clean_rating =
        sanitize_finite(player.rating, GLICKO2_BASE).clamp(RATING_FLOOR, RATING_CEILING);
    let clean_rd = sanitize_finite(player.rd, MAX_RD).clamp(MIN_RD, MAX_RD);
    let sigma = sanitize_finite(player.volatility, 0.06).clamp(MIN_VOLATILITY, MAX_VOLATILITY);
    let mu = to_mu(clean_rating);
    let phi = to_phi(clean_rd);

    if results.is_empty() {
        let phi_star = (phi * phi + sigma * sigma).sqrt();
        return Glicko2Rating {
            rating: clean_rating,
            rd: from_phi(phi_star),
            volatility: sigma,
        };
    }

    let mut inv_v = 0.0;
    let mut delta_sum = 0.0;

    for res in results {
        let opp_mu = to_mu(res.opponent_rating);
        let opp_phi = to_phi(res.opponent_rd);
        let score = sanitize_finite(res.score, 0.5).clamp(0.0, 1.0);
        let g_j = g(opp_phi);
        let e_j = expected_score_internal(mu, opp_mu, opp_phi);
        inv_v += g_j * g_j * e_j * (1.0 - e_j);
        delta_sum += g_j * (score - e_j);
    }

    if !inv_v.is_finite() || inv_v <= 1e-12 {
        return Glicko2Rating {
            rating: clean_rating,
            rd: clean_rd,
            volatility: sigma,
        };
    }

    let v = 1.0 / inv_v;
    let delta = v * delta_sum;

    // Step 5: Compute new volatility sigma' via Illinois root-finding algorithm.
    let a = (sigma * sigma).ln();
    let tau2 = TAU * TAU;
    let phi2 = phi * phi;
    let delta2 = delta * delta;

    let f = |x: f64| -> f64 {
        let ex = x.exp();
        let denom = phi2 + v + ex;
        let left = (ex * (delta2 - phi2 - v - ex)) / (2.0 * denom * denom);
        let right = (x - a) / tau2;
        left - right
    };

    let mut upper_a = a;
    let mut upper_b = if delta2 > phi2 + v {
        (delta2 - phi2 - v).ln()
    } else {
        let mut k = 1.0;
        while f(a - k * TAU) < 0.0 && k < 64.0 {
            k += 1.0;
        }
        a - k * TAU
    };

    let mut f_a = f(upper_a);
    let mut f_b = f(upper_b);
    let mut iter = 0;

    while (upper_b - upper_a).abs() > CONVERGENCE_TOLERANCE && iter < 100 {
        let denom = f_b - f_a;
        if denom.abs() < 1e-15 {
            break;
        }
        let c = upper_a + (upper_a - upper_b) * f_a / denom;
        let f_c = f(c);
        if f_c * f_b <= 0.0 {
            upper_a = upper_b;
            f_a = f_b;
        } else {
            f_a *= 0.5;
        }
        upper_b = c;
        f_b = f_c;
        iter += 1;
    }

    let sigma_prime = (upper_a / 2.0).exp().clamp(MIN_VOLATILITY, MAX_VOLATILITY);
    let phi_star = (phi2 + sigma_prime * sigma_prime).sqrt();
    let phi_prime = 1.0 / (1.0 / (phi_star * phi_star) + inv_v).sqrt();
    let mu_prime = mu + phi_prime * phi_prime * delta_sum;

    Glicko2Rating {
        rating: from_mu(mu_prime),
        rd: from_phi(phi_prime),
        volatility: sigma_prime,
    }
}

/// Computes simultaneous Glicko-2 updates for both players of a single rated chess match.
pub fn resolve_head_to_head_match(
    white: Glicko2Rating,
    black: Glicko2Rating,
    outcome: ChessOutcome,
) -> Option<MatchRatingOutcome> {
    let white_score = outcome.score_for(ChessColor::White)?;
    let black_score = outcome.score_for(ChessColor::Black)?;

    let white_after = update_glicko2(
        white,
        &[Glicko2Result {
            opponent_rating: black.rating,
            opponent_rd: black.rd,
            score: white_score,
        }],
    );
    let black_after = update_glicko2(
        black,
        &[Glicko2Result {
            opponent_rating: white.rating,
            opponent_rd: white.rd,
            score: black_score,
        }],
    );

    let white_delta = white_after.rating.round() as i32 - white.rating.round() as i32;
    let black_delta = black_after.rating.round() as i32 - black.rating.round() as i32;

    Some(MatchRatingOutcome {
        white_after,
        black_after,
        white_delta,
        black_delta,
    })
}

/// Pre-computes exact Win / Draw / Loss ELO delta previews shown in the match HUD.
pub fn preview_stakes(player: Glicko2Rating, opponent: Glicko2Rating) -> ChessStakesPreview {
    let base = player.rating.round() as i32;
    let calc = |score: f64| -> i32 {
        let updated = update_glicko2(
            player,
            &[Glicko2Result {
                opponent_rating: opponent.rating,
                opponent_rd: opponent.rd,
                score,
            }],
        );
        updated.rating.round() as i32 - base
    };
    ChessStakesPreview {
        win_delta: calc(1.0),
        draw_delta: calc(0.5),
        loss_delta: calc(0.0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn glickman_paper_worked_example_matches_reference_precision() {
        // Official Mark Glickman Glicko-2 paper example:
        // Player: 1500, RD 200, vol 0.06
        // Opponents: (1400, RD 30, win 1.0), (1550, RD 100, loss 0.0), (1700, RD 300, loss 0.0)
        // Reference result: rating = 1464.06, RD = 151.52, vol = 0.05999
        let player = Glicko2Rating {
            rating: 1500.0,
            rd: 200.0,
            volatility: 0.06,
        };
        let results = [
            Glicko2Result {
                opponent_rating: 1400.0,
                opponent_rd: 30.0,
                score: 1.0,
            },
            Glicko2Result {
                opponent_rating: 1550.0,
                opponent_rd: 100.0,
                score: 0.0,
            },
            Glicko2Result {
                opponent_rating: 1700.0,
                opponent_rd: 300.0,
                score: 0.0,
            },
        ];
        let updated = update_glicko2(player, &results);
        assert!(
            (updated.rating - 1464.06).abs() < 0.1,
            "expected ~1464.06, got {}",
            updated.rating
        );
        assert!(
            (updated.rd - 151.52).abs() < 0.1,
            "expected ~151.52, got {}",
            updated.rd
        );
        assert!(
            (updated.volatility - 0.05999).abs() < 0.0005,
            "expected ~0.05999, got {}",
            updated.volatility
        );
    }

    #[test]
    fn upset_yields_larger_delta_than_expected_win_and_bounds_hold() {
        let underdog = Glicko2Rating {
            rating: 1200.0,
            rd: 70.0,
            volatility: 0.06,
        };
        let favorite = Glicko2Rating {
            rating: 1800.0,
            rd: 70.0,
            volatility: 0.06,
        };
        let upset = resolve_head_to_head_match(underdog, favorite, ChessOutcome::WhiteWin).unwrap();
        let expected =
            resolve_head_to_head_match(underdog, favorite, ChessOutcome::BlackWin).unwrap();
        assert!(upset.white_delta > expected.black_delta);
        assert!(upset.white_delta > 20);
        assert!(upset.black_delta < -20);
        assert!(expected.black_delta >= 0);

        let stakes = preview_stakes(underdog, favorite);
        assert_eq!(stakes.win_delta, upset.white_delta);
        assert!(stakes.draw_delta > 0);
        assert!(stakes.loss_delta <= 0);
    }

    #[test]
    fn non_finite_and_extreme_spread_inputs_never_produce_nan_or_inf() {
        let corrupted = Glicko2Rating {
            rating: f64::NAN,
            rd: f64::INFINITY,
            volatility: f64::NEG_INFINITY,
        };
        let sanitized = update_glicko2(
            corrupted,
            &[Glicko2Result {
                opponent_rating: f64::NAN,
                opponent_rd: f64::NAN,
                score: f64::NAN,
            }],
        );
        assert!(sanitized.rating.is_finite());
        assert!(sanitized.rd.is_finite());
        assert!(sanitized.volatility.is_finite());

        // Extreme 3400-point spread: min floor vs max ceiling
        let floor_player = Glicko2Rating {
            rating: RATING_FLOOR,
            rd: 350.0,
            volatility: 0.20,
        };
        let ceil_player = Glicko2Rating {
            rating: RATING_CEILING,
            rd: 30.0,
            volatility: 0.01,
        };
        let extreme = resolve_head_to_head_match(floor_player, ceil_player, ChessOutcome::WhiteWin)
            .expect("extreme spread must converge cleanly");
        assert!(extreme.white_after.rating.is_finite());
        assert!(extreme.black_after.rating.is_finite());
        assert!(
            extreme.white_after.rating >= RATING_FLOOR
                && extreme.white_after.rating <= RATING_CEILING
        );
        assert!(
            extreme.black_after.rating >= RATING_FLOOR
                && extreme.black_after.rating <= RATING_CEILING
        );
    }

    #[test]
    fn aborted_match_produces_no_rating_update() {
        let a = Glicko2Rating {
            rating: 1500.0,
            rd: 200.0,
            volatility: 0.06,
        };
        assert!(resolve_head_to_head_match(a, a, ChessOutcome::Aborted).is_none());
    }
}
