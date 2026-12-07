use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Outcome {
    Home,
    Draw,
    Away,
}

impl Outcome {
    pub fn from_goals(hg: u8, ag: u8) -> Self {
        if hg > ag {
            Outcome::Home
        } else if hg == ag {
            Outcome::Draw
        } else {
            Outcome::Away
        }
    }

    pub fn index(self) -> usize {
        match self {
            Outcome::Home => 0,
            Outcome::Draw => 1,
            Outcome::Away => 2,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MatchRecord {
    pub season: String,
    pub date: NaiveDate,
    pub home_team: String,
    pub away_team: String,
    pub home_goals: u8,
    pub away_goals: u8,
    pub home_shots: Option<f64>,
    pub away_shots: Option<f64>,
    pub home_sot: Option<f64>,
    pub away_sot: Option<f64>,
    pub home_corners: Option<f64>,
    pub away_corners: Option<f64>,
    pub home_xg: Option<f64>,
    pub away_xg: Option<f64>,
    pub market_probs: Option<Probs>,
}

impl MatchRecord {
    pub fn outcome(&self) -> Outcome {
        Outcome::from_goals(self.home_goals, self.away_goals)
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct Probs {
    pub home: f64,
    pub draw: f64,
    pub away: f64,
}

impl Probs {
    pub fn normalized(home: f64, draw: f64, away: f64) -> Self {
        let h = home.max(1e-6);
        let d = draw.max(1e-6);
        let a = away.max(1e-6);
        let sum = h + d + a;
        Self {
            home: h / sum,
            draw: d / sum,
            away: a / sum,
        }
    }

    pub fn as_array(&self) -> [f64; 3] {
        [self.home, self.draw, self.away]
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CalibrationBin {
    pub bin_range: String,
    pub avg_pred: f64,
    pub actual_freq: f64,
    pub count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SeasonMetric {
    pub season: String,
    pub matches: usize,
    pub log_loss: f64,
    pub brier_score: f64,
    pub accuracy: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OutcomeMetric {
    pub outcome: String,
    pub matches: usize,
    pub accuracy: f64,
    pub log_loss: f64,
    pub brier_score: f64,
    pub avg_prob_on_outcome: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FeatureImpact {
    pub feature: String,
    pub impact: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Fixture {
    pub date: String,
    pub home_team: String,
    pub away_team: String,
    pub status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelMetrics {
    pub model_name: String,
    pub dataset: String,
    pub matches_evaluated: usize,
    pub log_loss: f64,
    pub brier_score: f64,
    pub accuracy: f64,
    pub ece: f64,
    pub calibration_bins: Vec<CalibrationBin>,
    pub season_metrics: Vec<SeasonMetric>,
    pub outcome_breakdown: Vec<OutcomeMetric>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TeamSummary {
    pub name: String,
    pub elo: f64,
    pub matches_played: usize,
    pub last_match_date: Option<String>,
    pub recent_form: Vec<String>,
    pub avg_goals_for: f64,
    pub avg_goals_against: f64,
    pub home_goals_for: f64,
    pub away_goals_for: f64,
    pub avg_shots: Option<f64>,
    pub avg_sot: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScorelineProb {
    pub score: String,
    pub prob: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct H2HMatch {
    pub date: String,
    pub season: String,
    pub home_team: String,
    pub away_team: String,
    pub home_goals: u8,
    pub away_goals: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MatchExplanation {
    pub home_reasons: Vec<String>,
    pub draw_reasons: Vec<String>,
    pub away_reasons: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelPrediction {
    pub model_name: String,
    pub dataset: String,
    pub probs: Probs,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TeamsResponse {
    pub active: Vec<String>,
    pub all: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MarketBlend {
    pub market: Probs,
    pub blend: Probs,
    pub edge_home: f64,
    pub edge_draw: f64,
    pub edge_away: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PredictionResponse {
    pub home_team: TeamSummary,
    pub away_team: TeamSummary,
    pub expected_goals: (f64, f64),
    pub top_scorelines: Vec<ScorelineProb>,
    pub scoreline_grid: Vec<Vec<f64>>,
    pub h2h: Vec<H2HMatch>,
    pub explanation: MatchExplanation,
    pub attribution: Vec<FeatureImpact>,
    pub ensemble_weights: [f64; 3],
    pub market_blend: Option<MarketBlend>,
    pub models: Vec<ModelPrediction>,
}
