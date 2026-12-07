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
}

type SharedState = Arc<RwLock<AppState>>;

#[derive(Deserialize)]
struct PredictQuery {
    home: String,
    away: String,
    odd_h: Option<f64>,
    odd_d: Option<f64>,
    odd_a: Option<f64>,
}

#[derive(Serialize)]
struct RefreshResponse {
    football_data_matches: usize,
    active_teams: usize,
    latest_match_date: String,
}

async fn build_state(force_refresh: bool) -> Result<AppState, String> {
    let (of_matches, fd_matches) = ingest::load_datasets(Path::new("data"), force_refresh).await?;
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

    let (m_elo, m_dc, m_of_lr, of_lr, _of_tracker) =
        evaluate_and_train_scores(&of_matches, "openfootball/england");
    let (m_ens, m_fd_lr, m_mkt, ensemble_weights, fd_lr, fd_tracker) =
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

    let fixtures = ingest::load_upcoming_fixtures().await;
    println!("Loaded {} upcoming ESPN fixtures.", fixtures.len());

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
    })
}

#[tokio::main]
async fn main() {
    println!("Loading Premier League datasets (openfootball + football-data.co.uk + ESPN live)...");
    let state: SharedState = Arc::new(RwLock::new(
        build_state(false).await.expect("Failed to load datasets"),
    ));

    let app = Router::new()
        .route("/api/teams", get(get_teams))
        .route("/api/metrics", get(get_metrics))
        .route("/api/predict", get(get_predict))
        .route("/api/refresh", post(post_refresh))
        .route("/api/fixtures", get(get_fixtures))
        .fallback_service(ServeDir::new("static"))
        .with_state(state);

    let addr = "127.0.0.1:3000";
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
    Json(state.read().await.fixtures.clone())
}

async fn post_refresh(
    State(state): State<SharedState>,
) -> Result<Json<RefreshResponse>, (StatusCode, String)> {
    let new_state = build_state(true)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e))?;
    let resp = RefreshResponse {
        football_data_matches: new_state.fd_matches.len(),
        active_teams: new_state.active_teams.len(),
        latest_match_date: new_state.latest_match_date.clone(),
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

    // All live models run on the freshest merged tracker (football-data.co.uk + ESPN live)
    let (h_elo, a_elo) = st.fd_tracker.elos(&q.home, &q.away);
    let elo_probs = predict_elo(h_elo, a_elo);
    let (lam_h, lam_a) = st.fd_tracker.expected_goals(&q.home, &q.away);
    let (dc_probs, top_scorelines, scoreline_grid) = predict_dixon_coles(lam_h, lam_a);
    let fd_feat = st.fd_tracker.extract_stat_features(&q.home, &q.away, None);
    let fd_probs = st.fd_lr.predict(&fd_feat);
    let attribution = st.fd_lr.attribution(&fd_feat, &STAT_FEATURE_NAMES);
    let score_feat = st.fd_tracker.extract_score_features(&q.home, &q.away, None);
    let score_probs = st.of_lr.predict(&score_feat);
    let ens_probs = predict_ensemble(elo_probs, dc_probs, fd_probs, st.ensemble_weights);

    let market_blend = match (q.odd_h, q.odd_d, q.odd_a) {
        (Some(oh), Some(od), Some(oa)) if oh > 1.0 && od > 1.0 && oa > 1.0 => {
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
