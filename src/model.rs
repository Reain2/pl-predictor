use crate::features::FeatureTracker;
use crate::types::{MatchRecord, ModelMetrics, Outcome, Probs};

pub fn predict_elo(home_elo: f64, away_elo: f64) -> Probs {
    let p_exp = 1.0 / (1.0 + 10_f64.powf((away_elo - (home_elo + 65.0)) / 400.0));
    let diff = (p_exp - 0.5) / 0.35;
    let p_draw = (0.28 * (-diff * diff).exp()).clamp(0.08, 0.32);
    let p_home = (p_exp - 0.5 * p_draw).clamp(0.02, 0.95);
    let p_away = (1.0 - p_home - p_draw).clamp(0.02, 0.95);
    Probs::normalized(p_home, p_draw, p_away)
}

#[derive(Debug, Clone)]
pub struct SoftmaxModel<const D: usize> {
    weights: [[f64; D]; 3],
}

impl<const D: usize> SoftmaxModel<D> {
    pub fn new() -> Self {
        Self {
            weights: [[0.0; D]; 3],
        }
    }

    pub fn predict(&self, x: &[f64; D]) -> Probs {
        let mut logits = [0.0; 3];
        for c in 0..3 {
            let mut s = 0.0;
            for j in 0..D {
                s += self.weights[c][j] * x[j];
            }
            logits[c] = s;
        }
        let max_l = logits.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        let exps: [f64; 3] = [
            (logits[0] - max_l).exp(),
            (logits[1] - max_l).exp(),
            (logits[2] - max_l).exp(),
        ];
        Probs::normalized(exps[0], exps[1], exps[2])
    }

    pub fn fit(&mut self, samples: &[([f64; D], Outcome)], epochs: usize, lr: f64, l2: f64) {
        if samples.is_empty() {
            return;
        }
        let n = samples.len() as f64;
        for _ in 0..epochs {
            let mut grad = [[0.0; D]; 3];
            for (x, y) in samples {
                let probs = self.predict(x).as_array();
                let y_idx = y.index();
                for c in 0..3 {
                    let target = if c == y_idx { 1.0 } else { 0.0 };
                    let err = probs[c] - target;
                    for j in 0..D {
                        grad[c][j] += err * x[j];
                    }
                }
            }
            for c in 0..3 {
                for j in 0..D {
                    let g = grad[c][j] / n + l2 * self.weights[c][j];
                    self.weights[c][j] -= lr * g;
                }
            }
        }
    }
}

pub struct EvalAccumulator {
    count: usize,
    log_loss_sum: f64,
    brier_sum: f64,
    correct: usize,
}

impl EvalAccumulator {
    pub fn new() -> Self {
        Self {
            count: 0,
            log_loss_sum: 0.0,
            brier_sum: 0.0,
            correct: 0,
        }
    }

    pub fn record(&mut self, probs: Probs, actual: Outcome) {
        let p = probs.as_array();
        let idx = actual.index();
        self.count += 1;
        self.log_loss_sum -= p[idx].max(1e-9).ln();

        let mut brier = 0.0;
        for c in 0..3 {
            let y = if c == idx { 1.0 } else { 0.0 };
            brier += (p[c] - y).powi(2);
        }
        self.brier_sum += brier;

        let pred_idx = p
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.partial_cmp(b.1).unwrap())
            .map(|(i, _)| i)
            .unwrap_or(0);
        if pred_idx == idx {
            self.correct += 1;
        }
    }

    pub fn finish(self, model_name: &str, dataset: &str) -> ModelMetrics {
        let n = self.count.max(1) as f64;
        ModelMetrics {
            model_name: model_name.to_string(),
            dataset: dataset.to_string(),
            matches_evaluated: self.count,
            log_loss: (self.log_loss_sum / n * 10000.0).round() / 10000.0,
            brier_score: (self.brier_sum / n * 10000.0).round() / 10000.0,
            accuracy: (self.correct as f64 / n * 10000.0).round() / 100.0,
        }
    }
}

pub fn evaluate_and_train_scores(
    matches: &[MatchRecord],
    dataset_name: &str,
) -> (ModelMetrics, ModelMetrics, SoftmaxModel<7>, FeatureTracker) {
    let mut tracker = FeatureTracker::new();
    let mut rows: Vec<(String, [f64; 7], (f64, f64), Outcome)> = Vec::with_capacity(matches.len());

    for m in matches {
        let feat = tracker.extract_score_features(&m.home_team, &m.away_team);
        let elos = tracker.elos(&m.home_team, &m.away_team);
        rows.push((m.season.clone(), feat, elos, m.outcome()));
        tracker.update(m);
    }

    let mut seasons: Vec<String> = rows.iter().map(|r| r.0.clone()).collect();
    seasons.dedup();

    let mut elo_eval = EvalAccumulator::new();
    let mut lr_eval = EvalAccumulator::new();

    // Walk-forward starting from 3rd season so first 2 seasons warm up history
    for season in seasons.iter().skip(2) {
        let train: Vec<([f64; 7], Outcome)> = rows
            .iter()
            .filter(|r| &r.0 < season)
            .map(|r| (r.1, r.3))
            .collect();
        let mut model = SoftmaxModel::<7>::new();
        model.fit(&train, 300, 0.15, 1e-3);

        for r in rows.iter().filter(|r| &r.0 == season) {
            elo_eval.record(predict_elo(r.2 .0, r.2 .1), r.3);
            lr_eval.record(model.predict(&r.1), r.3);
        }
    }

    let full_train: Vec<([f64; 7], Outcome)> = rows.iter().map(|r| (r.1, r.3)).collect();
    let mut final_model = SoftmaxModel::<7>::new();
    final_model.fit(&full_train, 350, 0.15, 1e-3);

    (
        elo_eval.finish("Elo-Calibrated", dataset_name),
        lr_eval.finish("LogReg-Scores", dataset_name),
        final_model,
        tracker,
    )
}

pub fn evaluate_and_train_stats(
    matches: &[MatchRecord],
    dataset_name: &str,
) -> (ModelMetrics, SoftmaxModel<11>, FeatureTracker) {
    let mut tracker = FeatureTracker::new();
    let mut rows: Vec<(String, [f64; 11], Outcome)> = Vec::with_capacity(matches.len());

    for m in matches {
        let feat = tracker.extract_stat_features(&m.home_team, &m.away_team);
        rows.push((m.season.clone(), feat, m.outcome()));
        tracker.update(m);
    }

    let mut seasons: Vec<String> = rows.iter().map(|r| r.0.clone()).collect();
    seasons.dedup();

    let mut lr_eval = EvalAccumulator::new();
    for season in seasons.iter().skip(2) {
        let train: Vec<([f64; 11], Outcome)> = rows
            .iter()
            .filter(|r| &r.0 < season)
            .map(|r| (r.1, r.2))
            .collect();
        let mut model = SoftmaxModel::<11>::new();
        model.fit(&train, 300, 0.15, 1e-3);

        for r in rows.iter().filter(|r| &r.0 == season) {
            lr_eval.record(model.predict(&r.1), r.2);
        }
    }

    let full_train: Vec<([f64; 11], Outcome)> = rows.iter().map(|r| (r.1, r.2)).collect();
    let mut final_model = SoftmaxModel::<11>::new();
    final_model.fit(&full_train, 350, 0.15, 1e-3);

    (
        lr_eval.finish("LogReg-Stats (Shots/SoT/Corners)", dataset_name),
        final_model,
        tracker,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn elo_probs_sum_to_one() {
        let p = predict_elo(1650.0, 1450.0);
        let sum = p.home + p.draw + p.away;
        assert!((sum - 1.0).abs() < 1e-9);
        assert!(p.home > p.away);
    }

    #[test]
    fn softmax_learns_separable_pattern() {
        let mut m = SoftmaxModel::<2>::new();
        let data = vec![
            ([2.0, 1.0], Outcome::Home),
            ([1.8, 1.0], Outcome::Home),
            ([0.0, 1.0], Outcome::Draw),
            ([-2.0, 1.0], Outcome::Away),
            ([-1.8, 1.0], Outcome::Away),
        ];
        m.fit(&data, 200, 0.2, 1e-4);
        let p_home = m.predict(&[2.0, 1.0]);
        let p_away = m.predict(&[-2.0, 1.0]);
        assert!(p_home.home > p_home.away);
        assert!(p_away.away > p_away.home);
    }
}
