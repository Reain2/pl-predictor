mod features;
mod ingest;
mod model;
mod teams;
mod types;

use axum::{
    extract::{Query, State},
    http::{HeaderMap, StatusCode},
    response::Json,
    routing::{get, post},
    Router,
};
use chrono::NaiveDate;
use features::FeatureTracker;
use model::{
    evaluate_and_train_scores, evaluate_and_train_stats, explain_match, predict_dixon_coles,
    predict_elo, predict_ensemble, SoftmaxModel,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::env;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::RwLock;
use tower_http::services::ServeDir;
use types::{
    Fixture, H2HMatch, MarketBlend, MatchRecord, ModelMetrics, ModelPrediction,
    PredictionResponse, Probs, TeamsResponse,
};

const STAT_FEATURE_NAMES: [&str; 13] = [
    "Elo gap (incl. home bonus)",
    "Home attack vs away defence",
    "Away attack vs home defence",
    "Venue scoring edge",
    "Recent points edge",
    "Expected-goals gap",
    "Total expected goals",
    "Elo gap size (certainty)",
    "Rest-days edge",
    "Shots created edge",
    "Shots on target edge",
    "Corners edge",
    "Combined shot quality",
];

const MANUAL_REFRESH_COOLDOWN: Duration = Duration::from_secs(60);
const AUTO_REFRESH_INTERVAL: Duration = Duration::from_secs(6 * 3600);
const FIXTURES_TTL: Duration = Duration::from_secs(600);

struct AppState {
    active_teams: Vec<String>,
    all_teams: Vec<String>,
    metrics: Vec<ModelMetrics>,
    fd_matches: Vec<MatchRecord>,
    fd_tracker: FeatureTracker,
    of_lr: SoftmaxModel<9>,
    fd_lr: SoftmaxModel<13>,
    ensemble_weights: [f64; 3],
    latest_match_date: String,
    fixtures: Vec<Fixture>,
    fixtures_loaded_at: Option<Instant>,
    refresh_in_progress: bool,
    last_refresh_at: Option<Instant>,
}

type SharedState = Arc<RwLock<AppState>>;

#[derive(Deserialize)]
struct PredictQuery {
    home: String,
    away: String,
    date: Option<String>,
    odd_h: Option<f64>,
    odd_d: Option<f64>,
    odd_a: Option<f64>,
}

/// Normalize aliases (e.g. "Manchester United FC" -> "Man United") and reject
/// empty, duplicate, or unknown teams instead of silently predicting with priors.
fn validate_teams(
    home: &str,
    away: &str,
    all_teams: &[String],
) -> Result<(String, String), (StatusCode, String)> {
    let home = teams::normalize_team(home);
    let away = teams::normalize_team(away);
    if home.is_empty() || away.is_empty() {
        return Err((StatusCode::BAD_REQUEST, "Team names must not be empty".into()));
    }
    if home == away {
        return Err((
            StatusCode::BAD_REQUEST,
            "Home and away teams must be different".into(),
        ));
    }
    if !all_teams.contains(&home) {
        return Err((StatusCode::BAD_REQUEST, format!("Unknown home team: {home}")));
    }
    if !all_teams.contains(&away) {
        return Err((StatusCode::BAD_REQUEST, format!("Unknown away team: {away}")));
    }
    Ok((home, away))
}

/// Odds are all-or-nothing: a partial set used to vanish silently (`market_blend: None`).
fn validate_odds(q: &PredictQuery) -> Result<Option<(f64, f64, f64)>, (StatusCode, String)> {
    let values = [q.odd_h, q.odd_d, q.odd_a];
    if values.iter().all(|v| v.is_none()) {
        return Ok(None);
    }
    let (oh, od, oa) = match (q.odd_h, q.odd_d, q.odd_a) {
        (Some(h), Some(d), Some(a)) => (h, d, a),
        _ => {
            return Err((
                StatusCode::BAD_REQUEST,
                "Provide all three decimal odds (home, draw, away) or none".into(),
            ))
        }
    };
    if ![oh, od, oa].iter().all(|v| v.is_finite() && *v > 1.0) {
        return Err((
            StatusCode::BAD_REQUEST,
            "Decimal odds must be finite and greater than 1.0".into(),
        ));
    }
    Ok(Some((oh, od, oa)))
}

/// Accept `YYYY-MM-DD` or the first 10 chars of an ISO timestamp (ESPN fixtures).
fn parse_prediction_date(value: &Option<String>) -> Result<Option<NaiveDate>, (StatusCode, String)> {
    let Some(raw) = value.as_deref().map(str::trim) else {
        return Ok(None);
    };
    if raw.is_empty() {
        return Ok(None);
    }
    let day = raw.get(..10).unwrap_or(raw);
    let boundary_ok = raw.len() == 10
        || raw
            .get(10..)
            .map(|rest| rest.starts_with('T') || rest.starts_with(' '))
            .unwrap_or(false);
    let parsed = if boundary_ok {
        NaiveDate::parse_from_str(day, "%Y-%m-%d").ok()
    } else {
        None
    };
    parsed.map(Some).ok_or_else(|| {
        (
            StatusCode::BAD_REQUEST,
            format!("Invalid date '{raw}': expected YYYY-MM-DD"),
        )
    })
}

#[derive(Serialize)]
struct RefreshResponse {
    football_data_matches: usize,
    active_teams: usize,
    latest_match_date: String,
}

async fn build_state(force_refresh: bool, include_fixtures: bool) -> Result<AppState, String> {
    let data_dir = env::var("DATA_DIR").unwrap_or_else(|_| "data".into());
    let (of_matches, fd_matches) =
        ingest::load_datasets(Path::new(&data_dir), force_refresh).await?;
    let latest_match_date = fd_matches
        .last()
        .map(|m| m.date.to_string())
        .unwrap_or_else(|| "N/A".into());
    println!(
        "Loaded {} openfootball matches, {} football-data+live matches (latest: {}).",
        of_matches.len(),
        fd_matches.len(),
        latest_match_date
    );

    let (m_elo, m_dc, m_of_lr, _of_lr, _of_tracker) =
        evaluate_and_train_scores(&of_matches, "openfootball/england");
    // Live LogReg-Scores uses a model trained on the same football-data tracker it is
    // served from; `_of_lr` above is only scored in the openfootball backtest.
    let (m_ens, m_fd_lr, m_mkt, ensemble_weights, fd_lr, fd_tracker, of_lr) =
        evaluate_and_train_stats(&fd_matches, "football-data + live");

    let metrics = vec![m_ens, m_elo, m_dc, m_of_lr, m_fd_lr, m_mkt];
    println!(
        "\n=== Walk-Forward Backtest (2017-18 to present) | Learned Ensemble Weights: Elo={:.2}, DC={:.2}, LR={:.2} ===",
        ensemble_weights[0], ensemble_weights[1], ensemble_weights[2]
    );
    for m in &metrics {
        println!(
            "{:<30} | {:<21} | n={:<4} | LogLoss={:.4} | Brier={:.4} | ECE={:.4} | Acc={:.2}%",
            m.model_name,
            m.dataset,
            m.matches_evaluated,
            m.log_loss,
            m.brier_score,
            m.ece,
            m.accuracy
        );
    }

    let current_season = fd_matches
        .last()
        .map(|m| m.season.as_str())
        .unwrap_or("2026-27");
    let mut all_set = BTreeSet::new();
    let mut active_set = BTreeSet::new();
    for m in &fd_matches {
        all_set.insert(m.home_team.clone());
        all_set.insert(m.away_team.clone());
        if m.season == current_season {
            active_set.insert(m.home_team.clone());
            active_set.insert(m.away_team.clone());
        }
    }

    let (fixtures, fixtures_loaded_at) = if include_fixtures {
        let fixtures = ingest::load_upcoming_fixtures().await;
        println!("Loaded {} upcoming ESPN fixtures.", fixtures.len());
        (fixtures, Some(Instant::now()))
    } else {
        (Vec::new(), None)
    };

    Ok(AppState {
        active_teams: active_set.into_iter().collect(),
        all_teams: all_set.into_iter().collect(),
        metrics,
        fd_matches,
        fd_tracker,
        of_lr,
        fd_lr,
        ensemble_weights,
        latest_match_date,
        fixtures,
        fixtures_loaded_at,
        refresh_in_progress: false,
        last_refresh_at: None,
    })
}

fn bind_addr() -> String {
    let host = env::var("HOST").unwrap_or_else(|_| "127.0.0.1".into());
    let port: u16 = env::var("PORT")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(3000);
    format!("{host}:{port}")
}

/// Optional guard for public deploys: when `PL_REFRESH_TOKEN` is set, `/api/refresh`
/// requires a matching `x-refresh-token` header. Unset = local-only behaviour unchanged.
fn refresh_authorized(headers: &HeaderMap) -> bool {
    let Ok(expected) = env::var("PL_REFRESH_TOKEN") else {
        return true;
    };
    if expected.trim().is_empty() {
        return true;
    }
    headers
        .get("x-refresh-token")
        .and_then(|v| v.to_str().ok())
        .map(|v| v == expected)
        .unwrap_or(false)
}

async fn perform_refresh(
    state: &SharedState,
    force_refresh: bool,
    min_interval: Duration,
) -> Result<RefreshResponse, (StatusCode, String)> {
    let started_at = Instant::now();
    {
        let mut st = state.write().await;
        if st.refresh_in_progress {
            return Err((
                StatusCode::CONFLICT,
                "Refresh already in progress".into(),
            ));
        }
        if let Some(last) = st.last_refresh_at {
            let elapsed = last.elapsed();
            if elapsed < min_interval {
                let retry = min_interval.saturating_sub(elapsed).as_secs() + 1;
                return Err((
                    StatusCode::TOO_MANY_REQUESTS,
                    format!("Refresh cooldown: retry in {retry}s"),
                ));
            }
        }
        st.refresh_in_progress = true;
        st.last_refresh_at = Some(started_at);
    }

    match build_state(force_refresh, true).await {
        Ok(mut new_state) => {
            let resp = RefreshResponse {
                football_data_matches: new_state.fd_matches.len(),
                active_teams: new_state.active_teams.len(),
                latest_match_date: new_state.latest_match_date.clone(),
            };
            new_state.refresh_in_progress = false;
            new_state.last_refresh_at = Some(started_at);
            *state.write().await = new_state;
            Ok(resp)
        }
        Err(e) => {
            state.write().await.refresh_in_progress = false;
            Err((StatusCode::INTERNAL_SERVER_ERROR, e))
        }
    }
}

async fn refresh_fixtures_cache(state: SharedState) {
    let fresh = ingest::load_upcoming_fixtures().await;
    let mut st = state.write().await;
    st.fixtures = fresh;
    st.fixtures_loaded_at = Some(Instant::now());
}

/// The documented 6-hour timer: rebuilds state in the background (cache-aware, so
/// unchanged files only cost a retrain) without blocking the running server.
async fn auto_refresh_loop(state: SharedState) {
    loop {
        tokio::time::sleep(AUTO_REFRESH_INTERVAL).await;
        match perform_refresh(&state, false, AUTO_REFRESH_INTERVAL).await {
            Ok(_) => println!("Background 6-hour refresh complete."),
            Err((status, msg)) => {
                eprintln!("Background refresh skipped/failed ({status}): {msg}")
            }
        }
    }
}

#[tokio::main]
async fn main() {
    println!("Loading Premier League datasets (openfootball + football-data.co.uk + ESPN live)...");
    // Fixtures load in the background so a slow ESPN cannot delay binding the server.
    let state: SharedState = Arc::new(RwLock::new(
        build_state(false, false)
            .await
            .expect("Failed to load datasets"),
    ));
    tokio::spawn(refresh_fixtures_cache(state.clone()));
    tokio::spawn(auto_refresh_loop(state.clone()));

    let static_dir = env::var("STATIC_DIR").unwrap_or_else(|_| "static".into());
    let app = Router::new()
        .route("/api/teams", get(get_teams))
        .route("/api/metrics", get(get_metrics))
        .route("/api/predict", get(get_predict))
        .route("/api/refresh", post(post_refresh))
        .route("/api/fixtures", get(get_fixtures))
        .fallback_service(ServeDir::new(static_dir))
        .with_state(state);

    let addr = bind_addr();
    println!("\nServer running at http://{addr}");
    let listener = tokio::net::TcpListener::bind(addr).await.unwrap();
    axum::serve(listener, app).await.unwrap();
}

async fn get_teams(State(state): State<SharedState>) -> Json<TeamsResponse> {
    let st = state.read().await;
    Json(TeamsResponse {
        active: st.active_teams.clone(),
        all: st.all_teams.clone(),
    })
}

async fn get_metrics(State(state): State<SharedState>) -> Json<Vec<ModelMetrics>> {
    Json(state.read().await.metrics.clone())
}

async fn get_fixtures(State(state): State<SharedState>) -> Json<Vec<Fixture>> {
    let (fixtures, stale) = {
        let st = state.read().await;
        let stale = st
            .fixtures_loaded_at
            .map(|t| t.elapsed() >= FIXTURES_TTL)
            .unwrap_or(true);
        (st.fixtures.clone(), stale)
    };
    if !stale {
        return Json(fixtures);
    }
    let fresh = ingest::load_upcoming_fixtures().await;
    {
        let mut st = state.write().await;
        st.fixtures = fresh.clone();
        st.fixtures_loaded_at = Some(Instant::now());
    }
    Json(fresh)
}

async fn post_refresh(
    State(state): State<SharedState>,
    headers: HeaderMap,
) -> Result<Json<RefreshResponse>, (StatusCode, String)> {
    if !refresh_authorized(&headers) {
        return Err((
            StatusCode::UNAUTHORIZED,
            "Valid x-refresh-token header required".into(),
        ));
    }
    perform_refresh(&state, true, MANUAL_REFRESH_COOLDOWN)
        .await
        .map(Json)
}

async fn get_predict(
    State(state): State<SharedState>,
    Query(q): Query<PredictQuery>,
) -> Result<Json<PredictionResponse>, (StatusCode, String)> {
    let st = state.read().await;
    let (home, away) = validate_teams(&q.home, &q.away, &st.all_teams)?;
    let date = parse_prediction_date(&q.date)?;
    let odds = validate_odds(&q)?;

    // All live models run on the freshest merged tracker (football-data.co.uk + ESPN live)
    let (h_elo, a_elo) = st.fd_tracker.elos(&home, &away);
    let elo_probs = predict_elo(h_elo, a_elo);
    let (lam_h, lam_a) = st.fd_tracker.expected_goals(&home, &away);
    let (dc_probs, top_scorelines, scoreline_grid) = predict_dixon_coles(lam_h, lam_a);
    let fd_feat = st.fd_tracker.extract_stat_features(&home, &away, date);
    let fd_probs = st.fd_lr.predict(&fd_feat);
    let attribution = st.fd_lr.attribution(&fd_feat, &STAT_FEATURE_NAMES);
    let score_feat = st.fd_tracker.extract_score_features(&home, &away, date);
    let score_probs = st.of_lr.predict(&score_feat);
    let ens_probs = predict_ensemble(elo_probs, dc_probs, fd_probs, st.ensemble_weights);

    let market_blend = match odds {
        Some((oh, od, oa)) => {
            let market = Probs::normalized(1.0 / oh, 1.0 / od, 1.0 / oa);
            let blend = Probs::normalized(
                0.5 * ens_probs.home + 0.5 * market.home,
                0.5 * ens_probs.draw + 0.5 * market.draw,
                0.5 * ens_probs.away + 0.5 * market.away,
            );
            Some(MarketBlend {
                market,
                blend,
                edge_home: ((ens_probs.home - market.home) * 1000.0).round() / 1000.0,
                edge_draw: ((ens_probs.draw - market.draw) * 1000.0).round() / 1000.0,
                edge_away: ((ens_probs.away - market.away) * 1000.0).round() / 1000.0,
            })
        }
        _ => None,
    };

    let home_summary = st.fd_tracker.summary(&home);
    let away_summary = st.fd_tracker.summary(&away);
    let explanation = explain_match(
        &home_summary,
        &away_summary,
        (lam_h * 100.0).round() / 100.0,
        (lam_a * 100.0).round() / 100.0,
        ens_probs,
    );

    let h2h: Vec<H2HMatch> = st
        .fd_matches
        .iter()
        .rev()
        .filter(|m| {
            (m.home_team == home && m.away_team == away)
                || (m.home_team == away && m.away_team == home)
        })
        .take(5)
        .map(|m| H2HMatch {
            date: m.date.to_string(),
            season: m.season.clone(),
            home_team: m.home_team.clone(),
            away_team: m.away_team.clone(),
            home_goals: m.home_goals,
            away_goals: m.away_goals,
        })
        .collect();

    Ok(Json(PredictionResponse {
        home_team: home_summary,
        away_team: away_summary,
        expected_goals: ((lam_h * 100.0).round() / 100.0, (lam_a * 100.0).round() / 100.0),
        top_scorelines,
        scoreline_grid,
        h2h,
        explanation,
        attribution,
        ensemble_weights: st.ensemble_weights,
        market_blend,
        models: vec![
            ModelPrediction {
                model_name: "Ensemble (Learned Elo+DC+LR)".into(),
                dataset: "football-data + live".into(),
                probs: ens_probs,
            },
            ModelPrediction {
                model_name: "Elo-Calibrated".into(),
                dataset: "football-data + live".into(),
                probs: elo_probs,
            },
            ModelPrediction {
                model_name: "Dixon-Coles Poisson".into(),
                dataset: "football-data + live".into(),
                probs: dc_probs,
            },
            ModelPrediction {
                model_name: "LogReg-Stats (Z+Temp)".into(),
                dataset: "football-data + live".into(),
                probs: fd_probs,
            },
            ModelPrediction {
                model_name: "LogReg-Scores (Z+Temp)".into(),
                dataset: "football-data + live".into(),
                probs: score_probs,
            },
        ],
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn query(home: &str, away: &str) -> PredictQuery {
        PredictQuery {
            home: home.into(),
            away: away.into(),
            date: None,
            odd_h: None,
            odd_d: None,
            odd_a: None,
        }
    }

    #[test]
    fn predict_validation_rejects_unknown_and_alias_duplicates() {
        let teams = vec!["Man United".to_string(), "Chelsea".into()];
        assert_eq!(
            validate_teams("Manchester United FC", "Chelsea FC", &teams).unwrap(),
            ("Man United".into(), "Chelsea".into())
        );
        assert_eq!(
            validate_teams("Manchester United", "Man United FC", &teams)
                .unwrap_err()
                .0,
            StatusCode::BAD_REQUEST
        );
        assert_eq!(
            validate_teams("Fake FC", "Chelsea", &teams).unwrap_err().0,
            StatusCode::BAD_REQUEST
        );
        assert_eq!(
            validate_teams("", "Chelsea", &teams).unwrap_err().0,
            StatusCode::BAD_REQUEST
        );
    }

    #[test]
    fn odds_are_all_or_nothing_and_above_one() {
        let mut q = query("Arsenal", "Chelsea");
        assert!(validate_odds(&q).unwrap().is_none());
        q.odd_h = Some(1.85);
        assert_eq!(validate_odds(&q).unwrap_err().0, StatusCode::BAD_REQUEST);
        q.odd_d = Some(3.6);
        q.odd_a = Some(1.0);
        assert_eq!(validate_odds(&q).unwrap_err().0, StatusCode::BAD_REQUEST);
        q.odd_a = Some(4.2);
        assert_eq!(validate_odds(&q).unwrap(), Some((1.85, 3.6, 4.2)));
    }

    #[test]
    fn prediction_date_accepts_date_and_espn_timestamp() {
        assert_eq!(
            parse_prediction_date(&Some("2026-12-12".into())).unwrap(),
            NaiveDate::from_ymd_opt(2026, 12, 12)
        );
        assert_eq!(
            parse_prediction_date(&Some("2026-12-12T15:00Z".into())).unwrap(),
            NaiveDate::from_ymd_opt(2026, 12, 12)
        );
        assert_eq!(
            parse_prediction_date(&Some("12/12/2026".into())).unwrap_err().0,
            StatusCode::BAD_REQUEST
        );
    }
}
