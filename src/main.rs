mod features;
mod ingest;
mod model;
mod teams;
mod types;

use axum::{
    extract::{Query, State},
    http::StatusCode,
    response::Json,
    routing::{get, post},
    Router,
};
use features::FeatureTracker;
use model::{
    evaluate_and_train_scores, evaluate_and_train_stats, explain_match, predict_dixon_coles,
    predict_elo, predict_ensemble, SoftmaxModel,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Arc;
use tokio::sync::RwLock;
use tower_http::services::ServeDir;
use types::{H2HMatch, MatchRecord, ModelMetrics, ModelPrediction, PredictionResponse};

struct AppState {
    teams: Vec<String>,
    metrics: Vec<ModelMetrics>,
    fd_matches: Vec<MatchRecord>,
    of_tracker: FeatureTracker,
    fd_tracker: FeatureTracker,
    of_lr: SoftmaxModel<9>,
    fd_lr: SoftmaxModel<13>,
}

type SharedState = Arc<RwLock<AppState>>;

#[derive(Deserialize)]
struct PredictQuery {
    home: String,
    away: String,
}

#[derive(Serialize)]
struct RefreshResponse {
    openfootball_matches: usize,
    football_data_matches: usize,
    teams: usize,
}

async fn build_state(force_refresh: bool) -> Result<AppState, String> {
    let (of_matches, fd_matches) = ingest::load_datasets(Path::new("data"), force_refresh).await?;
    println!(
        "Loaded {} openfootball matches, {} football-data matches.",
        of_matches.len(),
        fd_matches.len()
    );

    let (m_elo, m_dc, m_of_lr, of_lr, of_tracker) =
        evaluate_and_train_scores(&of_matches, "openfootball/england");
    let (m_ens, m_fd_lr, m_mkt, fd_lr, fd_tracker) =
        evaluate_and_train_stats(&fd_matches, "football-data.co.uk");

    let metrics = vec![m_ens, m_elo, m_dc, m_of_lr, m_fd_lr, m_mkt];
    println!("\n=== Walk-Forward Backtest (2017-18 to present) ===");
    for m in &metrics {
        println!(
            "{:<26} | {:<21} | n={:<4} | LogLoss={:.4} | Brier={:.4} | ECE={:.4} | Acc={:.2}%",
            m.model_name,
            m.dataset,
            m.matches_evaluated,
            m.log_loss,
            m.brier_score,
            m.ece,
            m.accuracy
        );
    }

    let mut team_set = BTreeSet::new();
    for m in &fd_matches {
        team_set.insert(m.home_team.clone());
        team_set.insert(m.away_team.clone());
    }
    let teams: Vec<String> = team_set.into_iter().collect();

    Ok(AppState {
        teams,
        metrics,
        fd_matches,
        of_tracker,
        fd_tracker,
        of_lr,
        fd_lr,
    })
}

#[tokio::main]
async fn main() {
    println!("Loading Premier League datasets (openfootball + football-data.co.uk)...");
    let state: SharedState = Arc::new(RwLock::new(
        build_state(false).await.expect("Failed to load datasets"),
    ));

    let app = Router::new()
        .route("/api/teams", get(get_teams))
        .route("/api/metrics", get(get_metrics))
        .route("/api/predict", get(get_predict))
        .route("/api/refresh", post(post_refresh))
        .fallback_service(ServeDir::new("static"))
        .with_state(state);

    let addr = "127.0.0.1:3000";
    println!("\nServer running at http://{addr}");
    let listener = tokio::net::TcpListener::bind(addr).await.unwrap();
    axum::serve(listener, app).await.unwrap();
}

async fn get_teams(State(state): State<SharedState>) -> Json<Vec<String>> {
    Json(state.read().await.teams.clone())
}

async fn get_metrics(State(state): State<SharedState>) -> Json<Vec<ModelMetrics>> {
    Json(state.read().await.metrics.clone())
}

async fn post_refresh(
    State(state): State<SharedState>,
) -> Result<Json<RefreshResponse>, (StatusCode, String)> {
    let new_state = build_state(true)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e))?;
    let resp = RefreshResponse {
        openfootball_matches: new_state.metrics.get(1).map(|m| m.matches_evaluated).unwrap_or(0),
        football_data_matches: new_state.fd_matches.len(),
        teams: new_state.teams.len(),
    };
    *state.write().await = new_state;
    Ok(Json(resp))
}

async fn get_predict(
    State(state): State<SharedState>,
    Query(q): Query<PredictQuery>,
) -> Result<Json<PredictionResponse>, (StatusCode, String)> {
    if q.home == q.away {
        return Err((
            StatusCode::BAD_REQUEST,
            "Home and away teams must be different".into(),
        ));
    }

    let st = state.read().await;

    // Freshest football-data tracker for Ensemble + Dixon-Coles + Stats
    let (fd_h_elo, fd_a_elo) = st.fd_tracker.elos(&q.home, &q.away);
    let fd_elo_probs = predict_elo(fd_h_elo, fd_a_elo);
    let (lam_h, lam_a) = st.fd_tracker.expected_goals(&q.home, &q.away);
    let (dc_probs, top_scorelines, scoreline_grid) = predict_dixon_coles(lam_h, lam_a);
    let fd_feat = st.fd_tracker.extract_stat_features(&q.home, &q.away, None);
    let fd_probs = st.fd_lr.predict(&fd_feat);
    let ens_probs = predict_ensemble(fd_elo_probs, dc_probs, fd_probs);

    // openfootball models for comparison
    let (of_h_elo, of_a_elo) = st.of_tracker.elos(&q.home, &q.away);
    let of_elo_probs = predict_elo(of_h_elo, of_a_elo);
    let of_feat = st.of_tracker.extract_score_features(&q.home, &q.away, None);
    let of_probs = st.of_lr.predict(&of_feat);

    let home_summary = st.fd_tracker.summary(&q.home);
    let away_summary = st.fd_tracker.summary(&q.away);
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
            (m.home_team == q.home && m.away_team == q.away)
                || (m.home_team == q.away && m.away_team == q.home)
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
        models: vec![
            ModelPrediction {
                model_name: "Ensemble (Elo+DC+LogReg)".into(),
                dataset: "football-data.co.uk".into(),
                probs: ens_probs,
            },
            ModelPrediction {
                model_name: "Dixon-Coles Poisson".into(),
                dataset: "football-data.co.uk".into(),
                probs: dc_probs,
            },
            ModelPrediction {
                model_name: "LogReg-Stats (Z+Temp)".into(),
                dataset: "football-data.co.uk".into(),
                probs: fd_probs,
            },
            ModelPrediction {
                model_name: "Elo-Calibrated".into(),
                dataset: "openfootball/england".into(),
                probs: of_elo_probs,
            },
            ModelPrediction {
                model_name: "LogReg-Scores (Z+Temp)".into(),
                dataset: "openfootball/england".into(),
                probs: of_probs,
            },
        ],
    }))
}
