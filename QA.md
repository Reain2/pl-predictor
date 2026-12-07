# QA — `pl-predictor`

## Automated Tests (`cargo test`)
- `teams::tests::normalizes_known_aliases` — PASS
- `features::tests::no_future_leakage` — PASS
- `ingest::tests::parses_old_and_new_openfootball_formats` — PASS
- `model::tests::elo_and_dc_probs_sum_to_one` — PASS
- `model::tests::softmax_learns_separable_pattern` — PASS
- `model::tests::ensemble_weight_search_prefers_accurate_model` — PASS
- `model::tests::attribution_pushes_toward_argmax_class` — PASS
- `ingest::tests::parses_upcoming_espn_fixtures_only` — PASS
- `ingest::tests::parses_espn_completed_and_rejects_nonfinite_stats` — PASS
- `tests::predict_validation_rejects_unknown_and_alias_duplicates` — PASS
- `tests::odds_are_all_or_nothing_and_above_one` — PASS
- `tests::prediction_date_accepts_date_and_espn_timestamp` — PASS

## Walk-Forward Backtest (`2017-18` to `2026-27`, verified 2026-12-07)
Datasets: `openfootball/england` (4,240 matches), `football-data.co.uk` + ESPN live scoreboard (4,320 matches, through `2026-12-06`).
Learned walk-forward Ensemble weights: `Elo=0.45`, `Dixon-Coles=0.30`, `LogReg=0.25`.

| Model | Dataset | Matches | Log-Loss | Brier | ECE | Accuracy |
|---|---|---|---|---|---|---|
| Ensemble (Learned Elo+DC+LR) | `football-data + live` | 3560 | **0.9773** | **0.5809** | **0.0044** | 53.23% |
| Elo-Calibrated | `openfootball/england` | 3480 | 0.9779 | 0.5811 | 0.0179 | 53.62% |
| Dixon-Coles Poisson | `openfootball/england` | 3480 | 0.9821 | 0.5838 | 0.0129 | 53.28% |
| LogReg-Scores (Z+Temp) | `openfootball/england` | 3480 | 0.9813 | 0.5833 | 0.0178 | 53.25% |
| LogReg-Stats (Z+Temp) | `football-data + live` | 3560 | 0.9847 | 0.5852 | 0.0171 | 53.23% |
| Market Odds (Benchmark) | `football-data + live` | 3550 | 0.9594 | 0.5688 | 0.0172 | 54.76% |

## API Smoke Checks
- `GET /api/teams` — 200 OK (`active`: 20 clubs in `2026-27`, `all`: 35 clubs)
- `GET /api/metrics` — 200 OK (6 models with 5-bin calibration + per-season breakdown)
- `GET /api/predict?home=Arsenal&away=Chelsea&odd_h=1.85&odd_d=3.60&odd_a=4.20` — 200 OK (Arsenal last `2026-12-06`, Chelsea last `2026-12-05`, `ensemble_weights`, `market_blend`, 5x5 grid, H2H, explanations)
- `POST /api/refresh` — 200 OK (single-flight + 60s cooldown; optional `PL_REFRESH_TOKEN` header guard; background 6-hour auto-refresh loop)
- `GET /api/predict?home=Fake%20FC&away=Chelsea` — 400 `Unknown home team` (aliases normalized first: `Manchester United FC` → `Man United`)
- `GET /api/predict?...&odd_h=1.85` (partial odds) — 400 all-or-nothing; odds `<= 1.0` — 400; bad `date` — 400
- `GET /api/predict?home=Arsenal&away=Chelsea&date=2026-12-12T15:00Z&odd_*` — 200 OK (ESPN timestamp accepted, rest-days feature active)
- Shareable URL: picker state syncs to `?home=&away=&date=&odd_*=` and pre-fills on load
- `GET /api/fixtures` — 200 OK (10 upcoming ESPN fixtures verified 2026-12-07, e.g. Fulham vs Brentford 2026-12-12)
- `GET /api/predict?...&odd_*` — includes `attribution` (13 LogReg-Stats features, sorted by |impact|; Elo gap top for Arsenal vs Chelsea)
- `GET /api/metrics` — `season_metrics` now include `brier_score`; new `outcome_breakdown` (Ensemble: Home Wins n=1568 Acc 81.95%, Draws n=841 Acc 0.0% AvgProb 24.48%, Away Wins n=1151 Acc 53.17%)
- Frontend — `node --check static/app.js` OK; homepage serves fixtures list, attribution, trend, bias table panels (betslip/Kelly/EV removed 2026-12-07 — no gambling features)
- Browser QA (Playwright, desktop 1440×900 + mobile 375×812, 2026-12-07): no console errors / HTTP ≥400; tab panels hide correctly (`[hidden]` fix), inactive tab readable in dark+light, no horizontal overflow. Screenshots: `/tmp/pl-qa2/*-fix.png` (uncommitted)
