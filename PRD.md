# PRD — Premier League Match Outcome Predictor (`pl-predictor`)

## Goal
Predict Premier League match outcomes (**Home Win / Draw / Away Win**) with calibrated probabilities using historical match data, and compare models/datasets via a local web UI.

## Non-Goals (v1)
- Live match scraping or real-time betting odds integration
- Player-level / injury / lineup data
- Deep learning / neural networks
- User accounts, auth, or cloud database

## Core Features
1. **Multi-Source Data Ingestion & Comparison:**
   - Source A: `openfootball/england` (scores, dates, teams)
   - Source B: Secondary source with match stats (shots, shots on target, etc. — e.g. `football-data.co.uk` CSVs)
   - Compare predictive performance (Source A only vs Source A + B stats).
2. **Leak-Free Feature Engineering:**
   - Strictly chronological rolling stats (goals scored/conceded, shots, recent form, home advantage) computed *before* kickoff.
   - Promoted-team fallback prior for teams without prior PL history.
3. **Models & Walk-Forward Evaluation:**
   - Baseline: Elo + Poisson / Dixon-Coles (scores/dates only).
   - Feature model: Multinomial Logistic Regression / Gradient Boosted or Linear model with match stats.
   - Evaluated via walk-forward season splits (Log-Loss, Brier Score, Accuracy).
4. **Web UI:**
   - Pick Home Team vs Away Team -> output Win / Draw / Loss probabilities + key recent form/stats.
   - Model & dataset comparison view (metrics per season/model).
5. **Public GitHub Repo:**
   - Isolated git repo inside `/Users/rain/Documents/GABUT/pl-predictor/` pushed to `Reain2/pl-predictor` (public).
   - Zero leakage of `/Users/rain/Documents/GABUT/AGENT-FILES/` or sibling folders.

## Decisions
- Project folder: `/Users/rain/Documents/GABUT/pl-predictor`
- Stack: Pure Rust (`axum` web server + custom Elo/Poisson & Logistic Regression)
- Data sources: `openfootball/england` (scores/dates) + `football-data.co.uk` CSVs (shots, shots on target, corners, cards). Possession % omitted unless a verified free source provides it cleanly.
- Season range: 10 seasons (`2015/16`–present, ~3,800 matches) for stronger walk-forward evaluation; Elo + rolling windows naturally weight recent form.
- GitHub: Public repo `Reain2/pl-predictor`, isolated `git init` inside `pl-predictor/`.

## Open Questions
None. Ready for Phase 0–1 execution.
