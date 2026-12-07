use crate::types::{MatchRecord, TeamSummary};
use chrono::NaiveDate;
use std::collections::{HashMap, VecDeque};

const WINDOW: usize = 5;
const INITIAL_ELO: f64 = 1420.0;
const ELO_MEAN: f64 = 1500.0;
const ELO_K: f64 = 20.0;
const HOME_ELO_ADV: f64 = 65.0;

#[derive(Debug, Clone)]
pub struct TeamHistory {
    pub elo: f64,
    pub att: f64, // log-scale attack strength
    pub def: f64, // log-scale defense weakness (higher = concedes more)
    pub matches_played: usize,
    pub last_season: Option<String>,
    pub last_date: Option<NaiveDate>,
    pub recent_gf: VecDeque<f64>,
    pub recent_ga: VecDeque<f64>,
    pub recent_pts: VecDeque<f64>,
    pub home_gf: VecDeque<f64>,
    pub home_ga: VecDeque<f64>,
    pub away_gf: VecDeque<f64>,
    pub away_ga: VecDeque<f64>,
    pub recent_shots: VecDeque<f64>,
    pub recent_sot: VecDeque<f64>,
    pub recent_corners: VecDeque<f64>,
    pub recent_results: VecDeque<String>,
}

impl TeamHistory {
    fn new() -> Self {
        Self {
            elo: INITIAL_ELO,
            att: 0.0,
            def: 0.0,
            matches_played: 0,
            last_season: None,
            last_date: None,
            recent_gf: VecDeque::with_capacity(WINDOW),
            recent_ga: VecDeque::with_capacity(WINDOW),
            recent_pts: VecDeque::with_capacity(WINDOW),
            home_gf: VecDeque::with_capacity(WINDOW),
            home_ga: VecDeque::with_capacity(WINDOW),
            away_gf: VecDeque::with_capacity(WINDOW),
            away_ga: VecDeque::with_capacity(WINDOW),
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
        (sum + prior * (WINDOW as f64 - n).max(0.0)) / n.max(WINDOW as f64)
    }

    fn avg_opt(q: &VecDeque<f64>) -> Option<f64> {
        if q.is_empty() {
            None
        } else {
            Some(q.iter().sum::<f64>() / q.len() as f64)
        }
    }

    fn maybe_regress_season(&mut self, season: &str) {
        if let Some(prev) = &self.last_season {
            if prev != season {
                self.elo = 0.75 * self.elo + 0.25 * ELO_MEAN;
                self.att *= 0.75;
                self.def *= 0.75;
            }
        }
    }

    fn rest_days(&self, date: NaiveDate) -> f64 {
        match self.last_date {
            Some(d) => (date - d).num_days().clamp(2, 14) as f64,
            None => 7.0,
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

    /// Expected goals (lambda_home, lambda_away) from Dixon-Coles style log-linear strengths.
    pub fn expected_goals(&self, home: &str, away: &str) -> (f64, f64) {
        let h = self.teams.get(home);
        let a = self.teams.get(away);
        let h_att = h.map(|t| t.att).unwrap_or(0.0);
        let h_def = h.map(|t| t.def).unwrap_or(0.0);
        let a_att = a.map(|t| t.att).unwrap_or(0.0);
        let a_def = a.map(|t| t.def).unwrap_or(0.0);

        // Baseline league home avg ~1.52, away avg ~1.20
        let lam_h = (1.52_f64.ln() + h_att + a_def).exp().clamp(0.35, 4.2);
        let lam_a = (1.20_f64.ln() + a_att + h_def).exp().clamp(0.25, 3.8);
        (lam_h, lam_a)
    }

    /// Extract score-only features (9 dims) strictly BEFORE updating with `m`.
    pub fn extract_score_features(&self, home: &str, away: &str, date: Option<NaiveDate>) -> [f64; 9] {
        let h = self.teams.get(home);
        let a = self.teams.get(away);

        let h_elo = h.map(|t| t.elo).unwrap_or(INITIAL_ELO);
        let a_elo = a.map(|t| t.elo).unwrap_or(INITIAL_ELO);
        let elo_diff = (h_elo + HOME_ELO_ADV - a_elo) / 400.0;

        let h_gf = h.map(|t| TeamHistory::avg_with_prior(&t.recent_gf, 1.35)).unwrap_or(1.35);
        let h_ga = h.map(|t| TeamHistory::avg_with_prior(&t.recent_ga, 1.35)).unwrap_or(1.35);
        let a_gf = a.map(|t| TeamHistory::avg_with_prior(&t.recent_gf, 1.35)).unwrap_or(1.35);
        let a_ga = a.map(|t| TeamHistory::avg_with_prior(&t.recent_ga, 1.35)).unwrap_or(1.35);

        let h_home_gf = h.map(|t| TeamHistory::avg_with_prior(&t.home_gf, 1.50)).unwrap_or(1.50);
        let a_away_gf = a.map(|t| TeamHistory::avg_with_prior(&t.away_gf, 1.20)).unwrap_or(1.20);

        let h_pts = h.map(|t| TeamHistory::avg_with_prior(&t.recent_pts, 1.3)).unwrap_or(1.3);
        let a_pts = a.map(|t| TeamHistory::avg_with_prior(&t.recent_pts, 1.3)).unwrap_or(1.3);

        let (lam_h, lam_a) = self.expected_goals(home, away);
        let rest_diff = match date {
            Some(d) => {
                let hr = h.map(|t| t.rest_days(d)).unwrap_or(7.0);
                let ar = a.map(|t| t.rest_days(d)).unwrap_or(7.0);
                (hr - ar) / 7.0
            }
            None => 0.0,
        };

        [
            elo_diff,
            h_gf - a_ga,
            a_gf - h_ga,
            h_home_gf - a_away_gf,
            h_pts - a_pts,
            lam_h - lam_a,
            lam_h + lam_a,
            elo_diff.abs(),
            rest_diff,
        ]
    }

    /// Extract full features including shots, shots on target, corners (13 dims) strictly BEFORE updating.
    pub fn extract_stat_features(&self, home: &str, away: &str, date: Option<NaiveDate>) -> [f64; 13] {
        let b = self.extract_score_features(home, away, date);
        let h = self.teams.get(home);
        let a = self.teams.get(away);

        let h_shots = h.map(|t| TeamHistory::avg_with_prior(&t.recent_shots, 12.5)).unwrap_or(12.5);
        let a_shots = a.map(|t| TeamHistory::avg_with_prior(&t.recent_shots, 12.5)).unwrap_or(12.5);
        let h_sot = h.map(|t| TeamHistory::avg_with_prior(&t.recent_sot, 4.3)).unwrap_or(4.3);
        let a_sot = a.map(|t| TeamHistory::avg_with_prior(&t.recent_sot, 4.3)).unwrap_or(4.3);
        let h_cor = h.map(|t| TeamHistory::avg_with_prior(&t.recent_corners, 5.1)).unwrap_or(5.1);
        let a_cor = a.map(|t| TeamHistory::avg_with_prior(&t.recent_corners, 5.1)).unwrap_or(5.1);

        [
            b[0],
            b[1],
            b[2],
            b[3],
            b[4],
            b[5],
            b[6],
            b[7],
            b[8],
            h_shots - a_shots,
            h_sot - a_sot,
            h_cor - a_cor,
            h_sot + a_sot,
        ]
    }

    pub fn elos(&self, home: &str, away: &str) -> (f64, f64) {
        let h = self.teams.get(home).map(|t| t.elo).unwrap_or(INITIAL_ELO);
        let a = self.teams.get(away).map(|t| t.elo).unwrap_or(INITIAL_ELO);
        (h, a)
    }

    /// Update state AFTER match `m` has been played.
    pub fn update(&mut self, m: &MatchRecord) {
        // Apply inter-season Elo regression before computing match update
        self.teams
            .entry(m.home_team.clone())
            .or_insert_with(TeamHistory::new)
            .maybe_regress_season(&m.season);
        self.teams
            .entry(m.away_team.clone())
            .or_insert_with(TeamHistory::new)
            .maybe_regress_season(&m.season);

        let (h_elo, a_elo) = self.elos(&m.home_team, &m.away_team);
        let (lam_h, lam_a) = self.expected_goals(&m.home_team, &m.away_team);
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
        let eff_hg = m.home_xg.map(|x| 0.6 * hg + 0.4 * x).unwrap_or(hg);
        let eff_ag = m.away_xg.map(|x| 0.6 * ag + 0.4 * x).unwrap_or(ag);
        let lr_att = 0.05;
        let err_h = eff_hg - lam_h;
        let err_a = eff_ag - lam_a;

        let h_entry = self.teams.entry(m.home_team.clone()).or_insert_with(TeamHistory::new);
        h_entry.elo += delta;
        h_entry.att = (h_entry.att + lr_att * err_h).clamp(-1.2, 1.2);
        h_entry.def = (h_entry.def + lr_att * err_a).clamp(-1.2, 1.2);
        h_entry.matches_played += 1;
        h_entry.last_season = Some(m.season.clone());
        h_entry.last_date = Some(m.date);
        TeamHistory::push_bounded(&mut h_entry.recent_gf, hg);
        TeamHistory::push_bounded(&mut h_entry.recent_ga, ag);
        TeamHistory::push_bounded(&mut h_entry.home_gf, hg);
        TeamHistory::push_bounded(&mut h_entry.home_ga, ag);
        TeamHistory::push_bounded(&mut h_entry.recent_pts, h_pts);
        if let Some(s) = m.home_shots { TeamHistory::push_bounded(&mut h_entry.recent_shots, s); }
        if let Some(s) = m.home_sot { TeamHistory::push_bounded(&mut h_entry.recent_sot, s); }
        if let Some(c) = m.home_corners { TeamHistory::push_bounded(&mut h_entry.recent_corners, c); }
        if h_entry.recent_results.len() >= WINDOW { h_entry.recent_results.pop_front(); }
        h_entry.recent_results.push_back(h_res.to_string());

        let a_entry = self.teams.entry(m.away_team.clone()).or_insert_with(TeamHistory::new);
        a_entry.elo -= delta;
        a_entry.att = (a_entry.att + lr_att * err_a).clamp(-1.2, 1.2);
        a_entry.def = (a_entry.def + lr_att * err_h).clamp(-1.2, 1.2);
        a_entry.matches_played += 1;
        a_entry.last_season = Some(m.season.clone());
        a_entry.last_date = Some(m.date);
        TeamHistory::push_bounded(&mut a_entry.recent_gf, ag);
        TeamHistory::push_bounded(&mut a_entry.recent_ga, hg);
        TeamHistory::push_bounded(&mut a_entry.away_gf, ag);
        TeamHistory::push_bounded(&mut a_entry.away_ga, hg);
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
                last_match_date: t.last_date.map(|d| d.to_string()),
                recent_form: t.recent_results.iter().cloned().collect(),
                avg_goals_for: (TeamHistory::avg_with_prior(&t.recent_gf, 1.35) * 100.0).round() / 100.0,
                avg_goals_against: (TeamHistory::avg_with_prior(&t.recent_ga, 1.35) * 100.0).round() / 100.0,
                home_goals_for: (TeamHistory::avg_with_prior(&t.home_gf, 1.50) * 100.0).round() / 100.0,
                away_goals_for: (TeamHistory::avg_with_prior(&t.away_gf, 1.20) * 100.0).round() / 100.0,
                avg_shots: TeamHistory::avg_opt(&t.recent_shots).map(|v| (v * 10.0).round() / 10.0),
                avg_sot: TeamHistory::avg_opt(&t.recent_sot).map(|v| (v * 10.0).round() / 10.0),
            },
            None => TeamSummary {
                name: team.to_string(),
                elo: INITIAL_ELO,
                matches_played: 0,
                last_match_date: None,
                recent_form: vec![],
                avg_goals_for: 1.35,
                avg_goals_against: 1.35,
                home_goals_for: 1.50,
                away_goals_for: 1.20,
                avg_shots: None,
                avg_sot: None,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_future_leakage() {
        let d1 = NaiveDate::from_ymd_opt(2024, 8, 17).unwrap();
        let d2 = NaiveDate::from_ymd_opt(2024, 8, 24).unwrap();
        let m1 = MatchRecord {
            season: "2024-25".into(),
            date: d1,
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
            home_xg: None,
            away_xg: None,
            market_probs: None,
        };
        let mut t1 = FeatureTracker::new();
        let f_before = t1.extract_score_features("Arsenal", "Wolves", Some(d1));
        t1.update(&m1);
        let f_after = t1.extract_score_features("Arsenal", "Wolves", Some(d2));

        assert_ne!(f_before[0], f_after[0]);
        assert!(f_after[0] > f_before[0]);
    }
}
