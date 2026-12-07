# QA — `pl-predictor`

## Acceptance Criteria & Results
1. **No Data Leakage:** `features::tests::no_future_leakage` passed; rolling features and Elo strictly use matches `< date`.
2. **Dataset Comparison:** Both `openfootball/england` and `football-data.co.uk` parsed 4,180 matches each across 11 seasons (`2015-16` to `2025-26`) with 34 normalized clubs.
3. **Evaluation Metrics (Walk-Forward `2017-18` to `2025-26`, `n=3420`):**
   - `Elo-Calibrated` (`openfootball/england`): `LogLoss=0.9832`, `Brier=0.5841`, `Acc=53.83%`
   - `LogReg-Scores` (`openfootball/england`): `LogLoss=0.9807`, `Brier=0.5832`, `Acc=53.60%`
   - `LogReg-Stats` (`football-data.co.uk`): `LogLoss=0.9817`, `Brier=0.5839`, `Acc=53.63%`
4. **Unit Tests:** `cargo test` — 5/5 passed (`elo_probs_sum_to_one`, `normalizes_known_aliases`, `no_future_leakage`, `parses_old_and_new_openfootball_formats`, `softmax_learns_separable_pattern`).
5. **Web API Smoke Test:** Verified `/api/teams`, `/api/metrics`, and `/api/predict?home=Arsenal&away=Chelsea` return valid JSON and probabilities summing to `1.0`.
6. **GitHub Hygiene:** Repo isolated inside `/Users/rain/Documents/GABUT/pl-predictor/` with `.gitignore` excluding `/target/`, `/data/`, `.DS_Store`, `.env`.
