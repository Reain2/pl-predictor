# QA — `pl-predictor`

## Automated Tests (`cargo test`)
- `teams::tests::normalizes_known_aliases` — PASS
- `features::tests::no_future_leakage` — PASS
- `ingest::tests::parses_old_and_new_openfootball_formats` — PASS
- `model::tests::elo_and_dc_probs_sum_to_one` — PASS
- `model::tests::softmax_learns_separable_pattern` — PASS

## Walk-Forward Backtest (`2017-18` to `2026-27`, verified 2026-12-07)
Datasets: `openfootball/england` (4,240 matches), `football-data.co.uk` (4,310 matches, through `2026-12-02`).

| Model | Dataset | Matches | Log-Loss | Brier | ECE | Accuracy |
|---|---|---|---|---|---|---|
| Ensemble (Elo+DC+LogReg) | `football-data.co.uk` | 3550 | **0.9754** | **0.5797** | **0.0054** | 53.46% |
| Elo-Calibrated | `openfootball/england` | 3480 | 0.9779 | 0.5811 | 0.0179 | 53.62% |
| Dixon-Coles Poisson | `openfootball/england` | 3480 | 0.9818 | 0.5837 | 0.0111 | 53.28% |
| LogReg-Scores (Z+Temp) | `openfootball/england` | 3480 | 0.9813 | 0.5833 | 0.0178 | 53.25% |
| LogReg-Stats (Z+Temp) | `football-data.co.uk` | 3550 | 0.9839 | 0.5847 | 0.0163 | 53.32% |
| Market Odds (Benchmark) | `football-data.co.uk` | 3550 | 0.9594 | 0.5688 | 0.0172 | 54.76% |

## API Smoke Checks
- `GET /api/teams` — 200 OK (35 clubs)
- `GET /api/metrics` — 200 OK (6 models with 5-bin calibration + per-season breakdown)
- `GET /api/predict?home=Arsenal&away=Chelsea` — 200 OK (ensemble, 5x5 grid, H2H, explanations)
- `POST /api/refresh` — 200 OK (`{"openfootball_matches":3480,"football_data_matches":4310,"teams":35}`)
