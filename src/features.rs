use crate::types::{MatchRecord, TeamSummary};
use std::collections::{HashMap, VecDeque};

const WINDOW: usize = 5;
const INITIAL_ELO: f64 = 1420.0;
const ELO_K: f64 = 20.0;
const HOME_ELO_ADV: f64 = 65.0;

#[derive(Debug, Clone)]
struct TeamHistory {
    elo: f64,
    matches_played: usize,
    recent_gf: VecDeque<f64>,
    recent_ga: VecDeque<f64>,
    recent_pts: VecDeque<f64>,
    recent_shots: VecDeque<f64>,
    recent_sot: VecDeque<f64>,
    recent_corners: VecDeque<f64>,
    recent_results: VecDeque<String>,
}

impl TeamHistory {
    fn new() -> Self {
        Self {
            elo: INITIAL_ELO,
            matches_played: 0,
            recent_gf: VecDeque::with_capacity(WINDOW),
            recent_ga: VecDeque::with_capacity(WINDOW),
            recent_pts: VecDeque::with_capacity(WINDOW),
            recent_shots: VecDeque::with_capacity(WINDOW),
            recent_sot: VecDeque::with_capacity(WINDOW),
            recent_corners: VecDeque::with_capacity(WINDOW),
            recent_results: VecDeque::with_capacity(WINDOW),
        }
    }

    fn push_bounded(q: &mut VecDeque<f64>, val: f64) {
        if q.len() >= WINDOW {
            q.pop_front();
        }
        q.push_back(val);
    }

    fn avg_with_prior(q: &VecDeque<f64>, prior: f64) -> f64 {
        if q.is_empty() {
            return prior;
        }
        let n = q.len() as f64;
        let sum: f64 = q.iter().sum();
        // Smooth blend with prior when < WINDOW matches played
        (sum + prior * (WINDOW as f64 - n).max(0.0)) / (n.max(WINDOW as f64))
    }

    fn avg_opt(q: &VecDeque<f64>) -> Option<f64> {
        if q.is_empty() {
            None
        } else {
            Some(q.iter().sum::<f64>() / q.len() as f64)
        }
    }
}

#[derive(Debug, Clone)]
pub struct FeatureTracker {
    teams: HashMap<String, TeamHistory>,
}

impl FeatureTracker {
    pub fn new() -> Self {
        Self {
            teams: HashMap::new(),
        }
    }

    /// Extract score-only features (7 dims) strictly BEFORE updating with `m`.
    pub fn extract_score_features(&self, home: &str, away: &str) -> [f64; 7] {
        let h = self.teams.get(home);
        let a = self.teams.get(away);

        let h_elo = h.map(|t| t.elo).unwrap_or(INITIAL_ELO);
        let a_elo = a.map(|t| t.elo).unwrap_or(INITIAL_ELO);
        let elo_diff = (h_elo + HOME_ELO_ADV - a_elo) / 400.0;

        let h_gf = h.map(|t| TeamHistory::avg_with_prior(&t.recent_gf, 1.35)).unwrap_or(1.35);
        let h_ga = h.map(|t| TeamHistory::avg_with_prior(&t.recent_ga, 1.35)).unwrap_or(1.35);
        let a_gf = a.map(|t| TeamHistory::avg_with_prior(&t.recent_gf, 1.35)).unwrap_or(1.35);
        let a_ga = a.map(|t| TeamHistory::avg_with_prior(&t.recent_ga, 1.35)).unwrap_or(1.35);

        let h_pts = h.map(|t| TeamHistory::avg_with_prior(&t.recent_pts, 1.3)).unwrap_or(1.3);
        let a_pts = a.map(|t| TeamHistory::avg_with_prior(&t.recent_pts, 1.3)).unwrap_or(1.3);

        [
            elo_diff,
            (h_gf - a_ga) / 2.0,
            (a_gf - h_ga) / 2.0,
            (h_pts - a_pts) / 3.0,
            h_gf / 3.0,
            a_gf / 3.0,
            1.0, // bias / home-advantage intercept
        ]
    }

    /// Extract full features including shots, shots on target, corners (11 dims) strictly BEFORE updating.
    pub fn extract_stat_features(&self, home: &str, away: &str) -> [f64; 11] {
        let base = self.extract_score_features(home, away);
        let h = self.teams.get(home);
        let a = self.teams.get(away);

        let h_shots = h.map(|t| TeamHistory::avg_with_prior(&t.recent_shots, 12.5)).unwrap_or(12.5);
        let a_shots = a.map(|t| TeamHistory::avg_with_prior(&t.recent_shots, 12.5)).unwrap_or(12.5);
        let h_sot = h.map(|t| TeamHistory::avg_with_prior(&t.recent_sot, 4.3)).unwrap_or(4.3);
        let a_sot = a.map(|t| TeamHistory::avg_with_prior(&t.recent_sot, 4.3)).unwrap_or(4.3);
        let h_cor = h.map(|t| TeamHistory::avg_with_prior(&t.recent_corners, 5.1)).unwrap_or(5.1);
        let a_cor = a.map(|t| TeamHistory::avg_with_prior(&t.recent_corners, 5.1)).unwrap_or(5.1);

        [
            base[0],
            base[1],
            base[2],
            base[3],
            base[4],
            base[5],
            (h_shots - a_shots) / 10.0,
            (h_sot - a_sot) / 5.0,
            (h_cor - a_cor) / 5.0,
            (h_sot + a_sot) / 10.0,
            1.0,
        ]
    }

    pub fn elos(&self, home: &str, away: &str) -> (f64, f64) {
        let h = self.teams.get(home).map(|t| t.elo).unwrap_or(INITIAL_ELO);
        let a = self.teams.get(away).map(|t| t.elo).unwrap_or(INITIAL_ELO);
        (h, a)
    }

    /// Update state AFTER match `m` has been played.
    pub fn update(&mut self, m: &MatchRecord) {
        let (h_elo, a_elo) = self.elos(&m.home_team, &m.away_team);
        let exp_h = 1.0 / (1.0 + 10_f64.powf((a_elo - (h_elo + HOME_ELO_ADV)) / 400.0));
        let (actual_h, h_pts, a_pts, h_res, a_res) = if m.home_goals > m.away_goals {
            (1.0, 3.0, 0.0, "W", "L")
        } else if m.home_goals == m.away_goals {
            (0.5, 1.0, 1.0, "D", "D")
        } else {
            (0.0, 0.0, 3.0, "L", "W")
        };

        let gd = (m.home_goals as i32 - m.away_goals as i32).abs().max(1) as f64;
        let mov_mult = gd.ln_1p();
        let delta = ELO_K * mov_mult * (actual_h - exp_h);

        let hg = m.home_goals as f64;
        let ag = m.away_goals as f64;

        let h_entry = self.teams.entry(m.home_team.clone()).or_insert_with(TeamHistory::new);
        h_entry.elo += delta;
        h_entry.matches_played += 1;
        TeamHistory::push_bounded(&mut h_entry.recent_gf, hg);
        TeamHistory::push_bounded(&mut h_entry.recent_ga, ag);
        TeamHistory::push_bounded(&mut h_entry.recent_pts, h_pts);
        if let Some(s) = m.home_shots { TeamHistory::push_bounded(&mut h_entry.recent_shots, s); }
        if let Some(s) = m.home_sot { TeamHistory::push_bounded(&mut h_entry.recent_sot, s); }
        if let Some(c) = m.home_corners { TeamHistory::push_bounded(&mut h_entry.recent_corners, c); }
        if h_entry.recent_results.len() >= WINDOW { h_entry.recent_results.pop_front(); }
        h_entry.recent_results.push_back(h_res.to_string());

        let a_entry = self.teams.entry(m.away_team.clone()).or_insert_with(TeamHistory::new);
        a_entry.elo -= delta;
        a_entry.matches_played += 1;
        TeamHistory::push_bounded(&mut a_entry.recent_gf, ag);
        TeamHistory::push_bounded(&mut a_entry.recent_ga, hg);
        TeamHistory::push_bounded(&mut a_entry.recent_pts, a_pts);
        if let Some(s) = m.away_shots { TeamHistory::push_bounded(&mut a_entry.recent_shots, s); }
        if let Some(s) = m.away_sot { TeamHistory::push_bounded(&mut a_entry.recent_sot, s); }
        if let Some(c) = m.away_corners { TeamHistory::push_bounded(&mut a_entry.recent_corners, c); }
        if a_entry.recent_results.len() >= WINDOW { a_entry.recent_results.pop_front(); }
        a_entry.recent_results.push_back(a_res.to_string());
    }

    pub fn summary(&self, team: &str) -> TeamSummary {
        match self.teams.get(team) {
            Some(t) => TeamSummary {
                name: team.to_string(),
                elo: (t.elo * 10.0).round() / 10.0,
                matches_played: t.matches_played,
                recent_form: t.recent_results.iter().cloned().collect(),
                avg_goals_for: (TeamHistory::avg_with_prior(&t.recent_gf, 1.35) * 100.0).round() / 100.0,
                avg_goals_against: (TeamHistory::avg_with_prior(&t.recent_ga, 1.35) * 100.0).round() / 100.0,
                avg_shots: TeamHistory::avg_opt(&t.recent_shots).map(|v| (v * 10.0).round() / 10.0),
                avg_sot: TeamHistory::avg_opt(&t.recent_sot).map(|v| (v * 10.0).round() / 10.0),
            },
            None => TeamSummary {
                name: team.to_string(),
                elo: INITIAL_ELO,
                matches_played: 0,
                recent_form: vec![],
                avg_goals_for: 1.35,
                avg_goals_against: 1.35,
                avg_shots: None,
                avg_sot: None,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;

    #[test]
    fn no_future_leakage() {
        let m1 = MatchRecord {
            season: "2024-25".into(),
            date: NaiveDate::from_ymd_opt(2024, 8, 17).unwrap(),
            home_team: "Arsenal".into(),
            away_team: "Wolves".into(),
            home_goals: 2,
            away_goals: 0,
            home_shots: Some(18.0),
            away_shots: Some(9.0),
            home_sot: Some(6.0),
            away_sot: Some(3.0),
            home_corners: Some(8.0),
            away_corners: Some(2.0),
        };
        let mut t1 = FeatureTracker::new();
        let f_before = t1.extract_score_features("Arsenal", "Wolves");
        t1.update(&m1);
        let f_after = t1.extract_score_features("Arsenal", "Wolves");

        // Before m1, Arsenal and Wolves had identical priors; after m1, Arsenal's Elo/form increased.
        assert_ne!(f_before[0], f_after[0]);
        assert!(f_after[0] > f_before[0]);
    }
}
