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
   - Baseline: Elo-Calibrated + **Dixon-Coles Poisson** (expected goals `λ_home`, `λ_away`, low-score draw correction `ρ`, top scorelines).
   - Feature model: Z-score standardized Multinomial Logistic Regression + **Temperature Scaling** (`openfootball` scores vs `football-data.co.uk` stats, including Home/Away splits, rest days, inter-season Elo regression).
   - Evaluated via walk-forward season splits (Log-Loss, Brier Score, Accuracy, **ECE / 5-bin reliability**).
4. **Explainability:**
   - Per-match explanation: why Home/Away is favored or losing, why Draw probability is high/low, expected goals (`λ`), and top 3 likely scorelines.
5. **Web UI:**
   - Pick Home Team vs Away Team -> output Win / Draw / Loss probabilities + explanations + recent form.
   - Model & dataset comparison view (Log-Loss, Brier, Accuracy, ECE).
   - *(UI/UX visual overhaul deferred to v2 per `TODOLIST.md`.)*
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
