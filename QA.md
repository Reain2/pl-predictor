# QA — `pl-predictor`

## Acceptance Criteria & Results
1. **No Data Leakage:** `features::tests::no_future_leakage` passed; rolling features and Elo strictly use matches `< date`.
2. **Dataset Comparison:** Both `openfootball/england` and `football-data.co.uk` parsed 4,180 matches each across 11 seasons (`2015-16` to `2025-26`) with 34 normalized clubs.
3. **Evaluation Metrics (Walk-Forward `2017-18` to `2025-26`, `n=3420`):**
   - `Elo-Calibrated` (`openfootball/england`): `LogLoss=0.9765`, `Brier=0.5801`, `ECE=0.0171`, `Acc=53.77%`
   - `Dixon-Coles Poisson` (`openfootball/england`): `LogLoss=0.9803`, `Brier=0.5825`, `ECE=0.0121`, `Acc=53.51%`
   - `LogReg-Scores (Z+Temp)` (`openfootball/england`): `LogLoss=0.9801`, `Brier=0.5824`, `ECE=0.0183`, `Acc=53.42%`
   - `LogReg-Stats (Z+Temp)` (`football-data.co.uk`): `LogLoss=0.9816`, `Brier=0.5830`, `ECE=0.0165`, `Acc=53.65%`
4. **Explainability:**
   - Every `/api/predict` response includes non-empty `home_reasons`, `draw_reasons`, `away_reasons`, `expected_goals`, and top 3 `top_scorelines`.
4. **Unit Tests:** `cargo test` — 5/5 passed (`elo_probs_sum_to_one`, `normalizes_known_aliases`, `no_future_leakage`, `parses_old_and_new_openfootball_formats`, `softmax_learns_separable_pattern`).
5. **Web API Smoke Test:** Verified `/api/teams`, `/api/metrics`, and `/api/predict?home=Arsenal&away=Chelsea` return valid JSON and probabilities summing to `1.0`.
6. **GitHub Hygiene:** Repo isolated inside `/Users/rain/Documents/GABUT/pl-predictor/` with `.gitignore` excluding `/target/`, `/data/`, `.DS_Store`, `.env`.
