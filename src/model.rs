use crate::features::FeatureTracker;
use crate::types::{
    CalibrationBin, FeatureImpact, MatchExplanation, MatchRecord, ModelMetrics, Outcome,
    OutcomeMetric, Probs, ScorelineProb, SeasonMetric, TeamSummary,
};
use std::collections::BTreeMap;

fn poisson_pmf(k: usize, lambda: f64) -> f64 {
    let mut fact = 1.0_f64;
    for i in 2..=k {
        fact *= i as f64;
    }
    lambda.powi(k as i32) * (-lambda).exp() / fact
}

fn dixon_coles_tau(hg: usize, ag: usize, lam_h: f64, lam_a: f64, rho: f64) -> f64 {
    match (hg, ag) {
        (0, 0) => (1.0 - lam_h * lam_a * rho).max(0.01),
        (0, 1) => (1.0 + lam_h * rho).max(0.01),
        (1, 0) => (1.0 + lam_a * rho).max(0.01),
        (1, 1) => (1.0 - rho).max(0.01),
        _ => 1.0,
    }
}

pub fn predict_dixon_coles(lam_h: f64, lam_a: f64) -> (Probs, Vec<ScorelineProb>, Vec<Vec<f64>>) {
    const MAX_G: usize = 11;
    const GRID_N: usize = 5;
    const RHO: f64 = -0.10;
    let mut p_h = 0.0;
    let mut p_d = 0.0;
    let mut p_a = 0.0;
    let mut scores = Vec::with_capacity(MAX_G * MAX_G);
    let mut raw_grid = vec![vec![0.0; GRID_N]; GRID_N];

    for i in 0..MAX_G {
        let ph_i = poisson_pmf(i, lam_h);
        for j in 0..MAX_G {
            let pa_j = poisson_pmf(j, lam_a);
            let p = ph_i * pa_j * dixon_coles_tau(i, j, lam_h, lam_a, RHO);
            if i > j {
                p_h += p;
            } else if i == j {
                p_d += p;
            } else {
                p_a += p;
            }
            if i < GRID_N && j < GRID_N {
                raw_grid[i][j] = p;
            }
            scores.push((format!("{i}-{j}"), p));
        }
    }

    let total: f64 = scores.iter().map(|s| s.1).sum::<f64>().max(1e-9);
    for row in &mut raw_grid {
        for cell in row.iter_mut() {
            *cell = (*cell / total * 10000.0).round() / 10000.0;
        }
    }

    scores.sort_by(|a, b| {
        b.1.partial_cmp(&a.1)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let top_scores = scores
        .into_iter()
        .take(3)
        .map(|(score, p)| ScorelineProb {
            score,
            prob: (p / total * 1000.0).round() / 1000.0,
        })
        .collect();

    (Probs::normalized(p_h, p_d, p_a), top_scores, raw_grid)
}

pub fn predict_elo(home_elo: f64, away_elo: f64) -> Probs {
    let p_exp = 1.0 / (1.0 + 10_f64.powf((away_elo - (home_elo + 65.0)) / 400.0));
    let diff = (p_exp - 0.5) / 0.35;
    let p_draw = (0.28 * (-diff * diff).exp()).clamp(0.08, 0.32);
    let p_home = (p_exp - 0.5 * p_draw).clamp(0.02, 0.95);
    let p_away = (1.0 - p_home - p_draw).clamp(0.02, 0.95);
    Probs::normalized(p_home, p_draw, p_away)
}

pub fn predict_ensemble(elo: Probs, dc: Probs, lr: Probs, w: [f64; 3]) -> Probs {
    Probs::normalized(
        w[0] * elo.home + w[1] * dc.home + w[2] * lr.home,
        w[0] * elo.draw + w[1] * dc.draw + w[2] * lr.draw,
        w[0] * elo.away + w[1] * dc.away + w[2] * lr.away,
    )
}

pub fn fit_ensemble_weights(oof: &[(Probs, Probs, Probs, Outcome)]) -> [f64; 3] {
    if oof.len() < 100 {
        return [0.45, 0.30, 0.25];
    }
    let mut best_w = [0.45, 0.30, 0.25];
    let mut best_loss = f64::INFINITY;
    for i in 0..=20 {
        for j in 0..=(20 - i) {
            let k = 20 - i - j;
            let w = [i as f64 * 0.05, j as f64 * 0.05, k as f64 * 0.05];
            let mut loss = 0.0;
            for &(p_e, p_d, p_l, y) in oof {
                let p = predict_ensemble(p_e, p_d, p_l, w).as_array();
                loss -= p[y.index()].max(1e-9).ln();
            }
            if loss < best_loss {
                best_loss = loss;
                best_w = w;
            }
        }
    }
    [
        (best_w[0] * 100.0).round() / 100.0,
        (best_w[1] * 100.0).round() / 100.0,
        (best_w[2] * 100.0).round() / 100.0,
    ]
}

#[derive(Debug, Clone)]
pub struct SoftmaxModel<const D: usize> {
    mean: [f64; D],
    std: [f64; D],
    bias: [f64; 3],
    weights: [[f64; D]; 3],
    temperature: f64,
}

impl<const D: usize> SoftmaxModel<D> {
    pub fn new() -> Self {
        Self {
            mean: [0.0; D],
            std: [1.0; D],
            bias: [0.0; 3],
            weights: [[0.0; D]; 3],
            temperature: 1.0,
        }
    }

    fn standardize(&self, x: &[f64; D]) -> [f64; D] {
        let mut z = [0.0; D];
        for j in 0..D {
            z[j] = ((x[j] - self.mean[j]) / self.std[j]).clamp(-5.0, 5.0);
        }
        z
    }

    fn logits_std(&self, z: &[f64; D]) -> [f64; 3] {
        let mut logits = self.bias;
        for c in 0..3 {
            for j in 0..D {
                logits[c] += self.weights[c][j] * z[j];
            }
        }
        logits
    }

    fn softmax_from_logits(logits: [f64; 3], temp: f64) -> Probs {
        let t = temp.max(0.2);
        let scaled = [logits[0] / t, logits[1] / t, logits[2] / t];
        let max_l = scaled.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        Probs::normalized(
            (scaled[0] - max_l).exp(),
            (scaled[1] - max_l).exp(),
            (scaled[2] - max_l).exp(),
        )
    }

    pub fn predict(&self, x: &[f64; D]) -> Probs {
        let z = self.standardize(x);
        Self::softmax_from_logits(self.logits_std(&z), self.temperature)
    }

    /// Exact per-feature log-odds contribution toward the predicted (argmax) class,
    /// relative to the average class logit: `(W[pred][j] - mean_c W[c][j]) * z[j] / T`.
    /// Sum over features = (logit_pred - mean_logit) / T. Positive pushes toward the favourite.
    pub fn attribution(&self, x: &[f64; D], names: &[&str]) -> Vec<FeatureImpact> {
        let z = self.standardize(x);
        let probs = self.predict(x).as_array();
        let pred = probs
            .iter()
            .enumerate()
            .max_by(|a, b| {
                a.1.partial_cmp(b.1)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .map(|(i, _)| i)
            .unwrap_or(0);
        let temp = self.temperature.max(0.2);
        let mut out: Vec<FeatureImpact> = (0..D.min(names.len()))
            .map(|j| {
                let mean_w = (self.weights[0][j] + self.weights[1][j] + self.weights[2][j]) / 3.0;
                let impact = (self.weights[pred][j] - mean_w) * z[j] / temp;
                FeatureImpact {
                    feature: names[j].to_string(),
                    impact: (impact * 10000.0).round() / 10000.0,
                }
            })
            .collect();
        out.sort_by(|a, b| {
            b.impact
                .abs()
                .partial_cmp(&a.impact.abs())
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        out
    }

    pub fn fit(&mut self, samples: &[([f64; D], Outcome)], epochs: usize, lr: f64, l2: f64) {
        if samples.is_empty() {
            return;
        }
        let split = if samples.len() >= 100 {
            (samples.len() * 4) / 5
        } else {
            samples.len()
        };
        let train_slice = &samples[..split];
        let cal_slice = &samples[split..];

        let n = train_slice.len() as f64;
        let mut mean = [0.0; D];
        for (x, _) in train_slice {
            for j in 0..D {
                mean[j] += x[j];
            }
        }
        for j in 0..D {
            mean[j] /= n;
        }
        let mut var = [0.0; D];
        for (x, _) in train_slice {
            for j in 0..D {
                var[j] += (x[j] - mean[j]).powi(2);
            }
        }
        let mut std = [1.0; D];
        for j in 0..D {
            std[j] = (var[j] / n).sqrt().max(1e-6);
        }
        self.mean = mean;
        self.std = std;

        let std_samples: Vec<([f64; D], Outcome)> = train_slice
            .iter()
            .map(|(x, y)| (self.standardize(x), *y))
            .collect();

        for _ in 0..epochs {
            let mut grad_b = [0.0; 3];
            let mut grad_w = [[0.0; D]; 3];
            for (z, y) in &std_samples {
                let probs = Self::softmax_from_logits(self.logits_std(z), 1.0).as_array();
                let y_idx = y.index();
                for c in 0..3 {
                    let target = if c == y_idx { 1.0 } else { 0.0 };
                    let err = probs[c] - target;
                    grad_b[c] += err;
                    for j in 0..D {
                        grad_w[c][j] += err * z[j];
                    }
                }
            }
            for c in 0..3 {
                self.bias[c] -= lr * (grad_b[c] / n);
                for j in 0..D {
                    let g = grad_w[c][j] / n + l2 * self.weights[c][j];
                    self.weights[c][j] -= lr * g;
                }
            }
        }

        if !cal_slice.is_empty() {
            let mut best_t = 1.0;
            let mut best_loss = f64::INFINITY;
            for step in 12..=40 {
                let t = step as f64 * 0.05;
                let mut loss = 0.0;
                for (x, y) in cal_slice {
                    let z = self.standardize(x);
                    let p = Self::softmax_from_logits(self.logits_std(&z), t).as_array();
                    loss -= p[y.index()].max(1e-9).ln();
                }
                if loss < best_loss {
                    best_loss = loss;
                    best_t = t;
                }
            }
            self.temperature = best_t;
        }
    }
}

pub struct EvalAccumulator {
    count: usize,
    log_loss_sum: f64,
    brier_sum: f64,
    correct: usize,
    bins: [(f64, f64, usize); 5],
    by_season: BTreeMap<String, (usize, f64, f64, usize)>,
    by_outcome: [(usize, f64, f64, usize, f64); 3],
}

impl EvalAccumulator {
    pub fn new() -> Self {
        Self {
            count: 0,
            log_loss_sum: 0.0,
            brier_sum: 0.0,
            correct: 0,
            bins: [(0.0, 0.0, 0); 5],
            by_season: BTreeMap::new(),
            by_outcome: [(0, 0.0, 0.0, 0, 0.0); 3],
        }
    }

    fn bin_index(p: f64) -> usize {
        if p < 0.40 {
            0
        } else if p < 0.50 {
            1
        } else if p < 0.60 {
            2
        } else if p < 0.70 {
            3
        } else {
            4
        }
    }

    pub fn record(&mut self, season: &str, probs: Probs, actual: Outcome) {
        let p = probs.as_array();
        let idx = actual.index();
        let ll = -p[idx].max(1e-9).ln();
        self.count += 1;
        self.log_loss_sum += ll;

        let mut brier = 0.0;
        for c in 0..3 {
            let y = if c == idx { 1.0 } else { 0.0 };
            brier += (p[c] - y).powi(2);
        }
        self.brier_sum += brier;

        let (pred_idx, &max_p) = p
            .iter()
            .enumerate()
            .max_by(|a, b| {
                a.1.partial_cmp(b.1)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .unwrap_or((0, &0.0));
        let hit_bool = pred_idx == idx;
        if hit_bool {
            self.correct += 1;
        }

        let b = Self::bin_index(max_p);
        self.bins[b].0 += max_p;
        self.bins[b].1 += if hit_bool { 1.0 } else { 0.0 };
        self.bins[b].2 += 1;

        let entry = self.by_season.entry(season.to_string()).or_insert((0, 0.0, 0.0, 0));
        entry.0 += 1;
        entry.1 += ll;
        entry.2 += brier;
        if hit_bool {
            entry.3 += 1;
        }

        let o = &mut self.by_outcome[idx];
        o.0 += 1;
        o.1 += ll;
        o.2 += brier;
        if hit_bool {
            o.3 += 1;
        }
        o.4 += p[idx];
    }

    pub fn finish(self, model_name: &str, dataset: &str) -> ModelMetrics {
        let n = self.count.max(1) as f64;
        let labels = ["<40%", "40–50%", "50–60%", "60–70%", "70%+"];
        let mut ece = 0.0;
        let mut calibration_bins = Vec::new();
        for (i, &(sum_p, sum_hit, cnt)) in self.bins.iter().enumerate() {
            if cnt > 0 {
                let avg_pred = sum_p / cnt as f64;
                let actual_freq = sum_hit / cnt as f64;
                ece += (cnt as f64 / n) * (avg_pred - actual_freq).abs();
                calibration_bins.push(CalibrationBin {
                    bin_range: labels[i].to_string(),
                    avg_pred: (avg_pred * 1000.0).round() / 1000.0,
                    actual_freq: (actual_freq * 1000.0).round() / 1000.0,
                    count: cnt,
                });
            }
        }

        let season_metrics = self
            .by_season
            .into_iter()
            .map(|(season, (cnt, ll_sum, brier_sum, corr))| SeasonMetric {
                season,
                matches: cnt,
                log_loss: (ll_sum / cnt.max(1) as f64 * 10000.0).round() / 10000.0,
                brier_score: (brier_sum / cnt.max(1) as f64 * 10000.0).round() / 10000.0,
                accuracy: (corr as f64 / cnt.max(1) as f64 * 10000.0).round() / 100.0,
            })
            .collect();

        let outcome_labels = ["Home Wins", "Draws", "Away Wins"];
        let outcome_breakdown = self
            .by_outcome
            .iter()
            .enumerate()
            .filter(|(_, o)| o.0 > 0)
            .map(|(i, o)| {
                let cnt = o.0.max(1) as f64;
                OutcomeMetric {
                    outcome: outcome_labels[i].to_string(),
                    matches: o.0,
                    accuracy: (o.3 as f64 / cnt * 10000.0).round() / 100.0,
                    log_loss: (o.1 / cnt * 10000.0).round() / 10000.0,
                    brier_score: (o.2 / cnt * 10000.0).round() / 10000.0,
                    avg_prob_on_outcome: (o.4 / cnt * 10000.0).round() / 10000.0,
                }
            })
            .collect();

        ModelMetrics {
            model_name: model_name.to_string(),
            dataset: dataset.to_string(),
            matches_evaluated: self.count,
            log_loss: (self.log_loss_sum / n * 10000.0).round() / 10000.0,
            brier_score: (self.brier_sum / n * 10000.0).round() / 10000.0,
            accuracy: (self.correct as f64 / n * 10000.0).round() / 100.0,
            ece: (ece * 10000.0).round() / 10000.0,
            calibration_bins,
            season_metrics,
            outcome_breakdown,
        }
    }
}

pub fn evaluate_and_train_scores(
    matches: &[MatchRecord],
    dataset_name: &str,
) -> (ModelMetrics, ModelMetrics, ModelMetrics, SoftmaxModel<9>, FeatureTracker) {
    let mut tracker = FeatureTracker::new();
    let mut rows: Vec<(String, [f64; 9], (f64, f64), (f64, f64), Outcome)> =
        Vec::with_capacity(matches.len());

    for m in matches {
        let feat = tracker.extract_score_features(&m.home_team, &m.away_team, Some(m.date));
        let elos = tracker.elos(&m.home_team, &m.away_team);
        let xg = tracker.expected_goals(&m.home_team, &m.away_team);
        rows.push((m.season.clone(), feat, elos, xg, m.outcome()));
        tracker.update(m);
    }

    let mut seasons: Vec<String> = rows.iter().map(|r| r.0.clone()).collect();
    seasons.dedup();

    let mut elo_eval = EvalAccumulator::new();
    let mut dc_eval = EvalAccumulator::new();
    let mut lr_eval = EvalAccumulator::new();

    for season in seasons.iter().skip(2) {
        let train: Vec<([f64; 9], Outcome)> = rows
            .iter()
            .filter(|r| &r.0 < season)
            .map(|r| (r.1, r.4))
            .collect();
        let mut model = SoftmaxModel::<9>::new();
        model.fit(&train, 300, 0.15, 1e-2);

        for r in rows.iter().filter(|r| &r.0 == season) {
            elo_eval.record(&r.0, predict_elo(r.2 .0, r.2 .1), r.4);
            let (dc_probs, _, _) = predict_dixon_coles(r.3 .0, r.3 .1);
            dc_eval.record(&r.0, dc_probs, r.4);
            lr_eval.record(&r.0, model.predict(&r.1), r.4);
        }
    }

    let full_train: Vec<([f64; 9], Outcome)> = rows.iter().map(|r| (r.1, r.4)).collect();
    let mut final_model = SoftmaxModel::<9>::new();
    final_model.fit(&full_train, 350, 0.15, 1e-2);

    (
        elo_eval.finish("Elo-Calibrated", dataset_name),
        dc_eval.finish("Dixon-Coles Poisson", dataset_name),
        lr_eval.finish("LogReg-Scores (Z+Temp)", dataset_name),
        final_model,
        tracker,
    )
}

pub fn evaluate_and_train_stats(
    matches: &[MatchRecord],
    dataset_name: &str,
) -> (
    ModelMetrics,
    ModelMetrics,
    ModelMetrics,
    [f64; 3],
    SoftmaxModel<13>,
    FeatureTracker,
    SoftmaxModel<9>,
) {
    let mut tracker = FeatureTracker::new();
    let mut rows: Vec<(String, [f64; 13], (f64, f64), (f64, f64), Option<Probs>, Outcome)> =
        Vec::with_capacity(matches.len());

    for m in matches {
        let feat = tracker.extract_stat_features(&m.home_team, &m.away_team, Some(m.date));
        let elos = tracker.elos(&m.home_team, &m.away_team);
        let xg = tracker.expected_goals(&m.home_team, &m.away_team);
        rows.push((m.season.clone(), feat, elos, xg, m.market_probs, m.outcome()));
        tracker.update(m);
    }

    let mut seasons: Vec<String> = rows.iter().map(|r| r.0.clone()).collect();
    seasons.dedup();

    let mut ens_eval = EvalAccumulator::new();
    let mut lr_eval = EvalAccumulator::new();
    let mut mkt_eval = EvalAccumulator::new();
    let mut oof_history: Vec<(Probs, Probs, Probs, Outcome)> = Vec::new();

    for season in seasons.iter().skip(2) {
        let train: Vec<([f64; 13], Outcome)> = rows
            .iter()
            .filter(|r| &r.0 < season)
            .map(|r| (r.1, r.5))
            .collect();
        let mut model = SoftmaxModel::<13>::new();
        model.fit(&train, 300, 0.15, 1e-2);

        // Learn simplex weights strictly from prior seasons' out-of-fold predictions
        let w = fit_ensemble_weights(&oof_history);
        let mut season_oof = Vec::new();

        for r in rows.iter().filter(|r| &r.0 == season) {
            let p_elo = predict_elo(r.2 .0, r.2 .1);
            let (p_dc, _, _) = predict_dixon_coles(r.3 .0, r.3 .1);
            let p_lr = model.predict(&r.1);
            let p_ens = predict_ensemble(p_elo, p_dc, p_lr, w);

            ens_eval.record(&r.0, p_ens, r.5);
            lr_eval.record(&r.0, p_lr, r.5);
            if let Some(mp) = r.4 {
                mkt_eval.record(&r.0, mp, r.5);
            }
            season_oof.push((p_elo, p_dc, p_lr, r.5));
        }
        oof_history.extend(season_oof);
    }

    let final_weights = fit_ensemble_weights(&oof_history);
    let full_train: Vec<([f64; 13], Outcome)> = rows.iter().map(|r| (r.1, r.5)).collect();
    let mut final_model = SoftmaxModel::<13>::new();
    final_model.fit(&full_train, 350, 0.15, 1e-2);

    // Final scores-only model for live serving: first 9 of the same football-data
    // features, so training and serving distributions match (the openfootball-trained
    // twin is only used for its backtest row).
    let score_train: Vec<([f64; 9], Outcome)> = rows
        .iter()
        .map(|r| {
            let mut f = [0.0; 9];
            f.copy_from_slice(&r.1[..9]);
            (f, r.5)
        })
        .collect();
    let mut final_score_model = SoftmaxModel::<9>::new();
    final_score_model.fit(&score_train, 350, 0.15, 1e-2);

    (
        ens_eval.finish("Ensemble (Learned Elo+DC+LR)", dataset_name),
        lr_eval.finish("LogReg-Stats (Z+Temp)", dataset_name),
        mkt_eval.finish("Market Odds (Benchmark)", dataset_name),
        final_weights,
        final_model,
        tracker,
        final_score_model,
    )
}

pub fn explain_match(
    home: &TeamSummary,
    away: &TeamSummary,
    lam_h: f64,
    lam_a: f64,
    probs: Probs,
) -> MatchExplanation {
    let mut home_reasons = Vec::new();
    let mut draw_reasons = Vec::new();
    let mut away_reasons = Vec::new();

    let elo_gap = home.elo - away.elo;
    if elo_gap > 40.0 {
        home_reasons.push(format!(
            "{} holds a +{:.0} Elo rating edge plus home advantage.",
            home.name, elo_gap
        ));
    } else if elo_gap < -40.0 {
        away_reasons.push(format!(
            "{} holds a +{:.0} Elo rating edge despite playing away.",
            away.name, -elo_gap
        ));
    }

    if home.home_goals_for >= away.away_goals_for + 0.3 {
        home_reasons.push(format!(
            "{} scores {:.2} goals/game at home vs {:.2} away for {}.",
            home.name, home.home_goals_for, away.away_goals_for, away.name
        ));
    } else if away.away_goals_for >= home.home_goals_for + 0.3 {
        away_reasons.push(format!(
            "{} scores {:.2} goals/game away vs {:.2} at home for {}.",
            away.name, away.away_goals_for, home.home_goals_for, home.name
        ));
    }

    if away.avg_goals_against >= 1.6 {
        home_reasons.push(format!(
            "{} is conceding {:.2} goals/game in last 5 matches.",
            away.name, away.avg_goals_against
        ));
    }
    if home.avg_goals_against >= 1.6 {
        away_reasons.push(format!(
            "{} is conceding {:.2} goals/game in last 5 matches.",
            home.name, home.avg_goals_against
        ));
    }

    if let (Some(hs), Some(as_)) = (home.avg_sot, away.avg_sot) {
        if hs - as_ >= 1.2 {
            home_reasons.push(format!(
                "Shot quality edge: {:.1} vs {:.1} shots on target/game (L5).",
                hs, as_
            ));
        } else if as_ - hs >= 1.2 {
            away_reasons.push(format!(
                "Shot quality edge: {:.1} vs {:.1} shots on target/game (L5).",
                as_, hs
            ));
        }
    }

    if elo_gap.abs() <= 55.0 {
        draw_reasons.push(format!(
            "Evenly matched Elo ({:.0} vs {:.0}) keeps win margins tight.",
            home.elo, away.elo
        ));
    }
    if lam_h + lam_a <= 2.45 {
        draw_reasons.push(format!(
            "Low expected total goals ({:.2} xG combined) increases 0-0 / 1-1 draw likelihood.",
            lam_h + lam_a
        ));
    }
    if probs.draw >= 0.27 && draw_reasons.is_empty() {
        draw_reasons.push("Balanced recent form and attack/defense ratings raise draw probability.".into());
    }
    if draw_reasons.is_empty() {
        draw_reasons.push(format!(
            "Draw ({:.1}%) is below league average (~25%) due to strength/xG gap ({:.2} vs {:.2}).",
            probs.draw * 100.0,
            lam_h,
            lam_a
        ));
    }

    if home_reasons.is_empty() {
        home_reasons.push(format!("Home pitch advantage (~+65 Elo) supports {}.", home.name));
    }
    if away_reasons.is_empty() {
        away_reasons.push(format!(
            "{} faces an uphill away test ({:.2} xG expected).",
            away.name, lam_a
        ));
    }

    MatchExplanation {
        home_reasons,
        draw_reasons,
        away_reasons,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn elo_and_dc_probs_sum_to_one() {
        let p = predict_elo(1650.0, 1450.0);
        assert!((p.home + p.draw + p.away - 1.0).abs() < 1e-9);
        assert!(p.home > p.away);

        let (dc, scores, grid) = predict_dixon_coles(1.8, 0.9);
        assert!((dc.home + dc.draw + dc.away - 1.0).abs() < 1e-9);
        assert_eq!(scores.len(), 3);
        assert_eq!(grid.len(), 5);
        assert!(dc.home > dc.away);

        // Extreme lambdas: truncated grid must still normalize sanely.
        let (extreme, scores, _) = predict_dixon_coles(4.2, 3.8);
        assert!((extreme.home + extreme.draw + extreme.away - 1.0).abs() < 1e-9);
        assert!(extreme.home > 0.0 && extreme.draw > 0.0 && extreme.away > 0.0);
        assert!(scores.iter().all(|s| s.prob.is_finite()));
    }

    #[test]
    fn softmax_learns_separable_pattern() {
        let mut m = SoftmaxModel::<2>::new();
        let data = vec![
            ([2.0, 0.0], Outcome::Home),
            ([1.8, 0.1], Outcome::Home),
            ([0.0, 0.0], Outcome::Draw),
            ([-2.0, 0.0], Outcome::Away),
            ([-1.8, -0.1], Outcome::Away),
        ];
        m.fit(&data, 200, 0.2, 1e-4);
        let p_home = m.predict(&[2.0, 0.0]);
        let p_away = m.predict(&[-2.0, 0.0]);
        assert!(p_home.home > p_home.away);
        assert!(p_away.away > p_away.home);
    }

    #[test]
    fn ensemble_weight_search_prefers_accurate_model() {
        let good = Probs::normalized(0.85, 0.10, 0.05);
        let bad = Probs::normalized(0.20, 0.40, 0.40);
        let oof: Vec<_> = (0..120).map(|_| (bad, good, bad, Outcome::Home)).collect();
        let w = fit_ensemble_weights(&oof);
        assert!((w[0] + w[1] + w[2] - 1.0).abs() < 1e-6);
        assert!(w[1] >= 0.9);
    }

    #[test]
    fn attribution_pushes_toward_argmax_class() {
        let mut m = SoftmaxModel::<2>::new();
        m.weights[0][0] = 2.0; // home logit strongly driven by feature 0
        let a = m.attribution(&[2.0, 0.0], &["elo", "noise"]);
        assert_eq!(a[0].feature, "elo");
        assert!(a[0].impact > 0.0);
        assert_eq!(a.len(), 2);
    }
}
