mod features;
mod ingest;
mod model;
mod teams;
mod types;

use axum::{
    extract::{Query, State},
    http::StatusCode,
    response::Json,
    routing::get,
    Router,
};
use features::FeatureTracker;
use model::{
    evaluate_and_train_scores, evaluate_and_train_stats, explain_match, predict_dixon_coles,
    predict_elo, SoftmaxModel,
};
use serde::Deserialize;
use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Arc;
use tower_http::services::ServeDir;
use types::{ModelMetrics, ModelPrediction, PredictionResponse};

struct AppState {
    teams: Vec<String>,
    metrics: Vec<ModelMetrics>,
    of_tracker: FeatureTracker,
    fd_tracker: FeatureTracker,
    of_lr: SoftmaxModel<9>,
    fd_lr: SoftmaxModel<13>,
}

#[derive(Deserialize)]
struct PredictQuery {
    home: String,
    away: String,
}

#[tokio::main]
async fn main() {
    println!("Loading Premier League datasets (openfootball + football-data.co.uk)...");
    let (of_matches, fd_matches) = ingest::load_datasets(Path::new("data"))
        .await
        .expect("Failed to load datasets");

    println!(
        "Loaded {} openfootball matches, {} football-data matches.",
        of_matches.len(),
        fd_matches.len()
    );

    let (m_elo, m_dc, m_of_lr, of_lr, of_tracker) =
        evaluate_and_train_scores(&of_matches, "openfootball/england");
    let (m_fd_lr, fd_lr, fd_tracker) =
        evaluate_and_train_stats(&fd_matches, "football-data.co.uk");

    let metrics = vec![m_elo, m_dc, m_of_lr, m_fd_lr];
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

    let state = Arc::new(AppState {
        teams,
        metrics,
        of_tracker,
        fd_tracker,
        of_lr,
        fd_lr,
    });

    let app = Router::new()
        .route("/api/teams", get(get_teams))
        .route("/api/metrics", get(get_metrics))
        .route("/api/predict", get(get_predict))
        .fallback_service(ServeDir::new("static"))
        .with_state(state);

    let addr = "127.0.0.1:3000";
    println!("\nServer running at http://{addr}");
    let listener = tokio::net::TcpListener::bind(addr).await.unwrap();
    axum::serve(listener, app).await.unwrap();
}

async fn get_teams(State(state): State<Arc<AppState>>) -> Json<Vec<String>> {
    Json(state.teams.clone())
}

async fn get_metrics(State(state): State<Arc<AppState>>) -> Json<Vec<ModelMetrics>> {
    Json(state.metrics.clone())
}

async fn get_predict(
    State(state): State<Arc<AppState>>,
    Query(q): Query<PredictQuery>,
) -> Result<Json<PredictionResponse>, (StatusCode, String)> {
    if q.home == q.away {
        return Err((
            StatusCode::BAD_REQUEST,
            "Home and away teams must be different".into(),
        ));
    }

    let (h_elo, a_elo) = state.of_tracker.elos(&q.home, &q.away);
    let elo_probs = predict_elo(h_elo, a_elo);

    let (lam_h, lam_a) = state.of_tracker.expected_goals(&q.home, &q.away);
    let (dc_probs, top_scorelines) = predict_dixon_coles(lam_h, lam_a);

    let of_feat = state.of_tracker.extract_score_features(&q.home, &q.away, None);
    let of_probs = state.of_lr.predict(&of_feat);

    let fd_feat = state.fd_tracker.extract_stat_features(&q.home, &q.away, None);
    let fd_probs = state.fd_lr.predict(&fd_feat);

    let home_summary = state.fd_tracker.summary(&q.home);
    let away_summary = state.fd_tracker.summary(&q.away);
    let explanation = explain_match(
        &home_summary,
        &away_summary,
        (lam_h * 100.0).round() / 100.0,
        (lam_a * 100.0).round() / 100.0,
        fd_probs,
    );

    Ok(Json(PredictionResponse {
        home_team: home_summary,
        away_team: away_summary,
        expected_goals: ((lam_h * 100.0).round() / 100.0, (lam_a * 100.0).round() / 100.0),
        top_scorelines,
        explanation,
        models: vec![
            ModelPrediction {
                model_name: "Elo-Calibrated".into(),
                dataset: "openfootball/england".into(),
                probs: elo_probs,
            },
            ModelPrediction {
                model_name: "Dixon-Coles Poisson".into(),
                dataset: "openfootball/england".into(),
                probs: dc_probs,
            },
            ModelPrediction {
                model_name: "LogReg-Scores (Z+Temp)".into(),
                dataset: "openfootball/england".into(),
                probs: of_probs,
            },
            ModelPrediction {
                model_name: "LogReg-Stats (Z+Temp)".into(),
                dataset: "football-data.co.uk".into(),
                probs: fd_probs,
            },
        ],
    }))
}
