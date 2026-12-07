# TODOLIST — `pl-predictor`

## Phase 0: Approval & Setup
- [x] User answers Open Questions in `PRD.md` and approves MDs
- [x] Install/verify Rust toolchain (`rustc 1.100.1`, `cargo 1.100.1`)
- [x] `git init` inside `pl-predictor/`, add `.gitignore`

## Phase 1: Data Ingestion & Comparison
- [x] Inspect `openfootball/england` schema & download historical seasons (11 seasons, 4,180 matches)
- [x] Inspect & download secondary dataset (`football-data.co.uk`, 11 seasons, 4,180 matches)
- [x] Normalize team names across both sources (34 canonical clubs)

## Phase 2: Feature Engineering (Leak-Free)
- [x] Chronological match store sorted by date
- [x] Rolling features (`goals_for`, `goals_against`, `shots`, `sot`, `corners`, `form`, `home_advantage`) strictly `< date`
- [x] Promoted-team prior handling

## Phase 3: Models & Evaluation
- [x] Implement Elo-Calibrated baseline (`openfootball/england`)
- [x] Implement `LogReg-Scores` (`openfootball/england`) and `LogReg-Stats` (`football-data.co.uk`)
- [x] Walk-forward backtest runner outputting Log-Loss, Brier, Accuracy comparison

## Phase 4: Web UI
- [x] `axum` server with `/api/teams`, `/api/predict`, `/api/metrics`
- [x] Clean frontend UI: team selector, H/D/A probability bars, model comparison table

## Phase 5: QA & GitHub Publish
- [x] Run unit tests + chronological leakage check + API smoke test
- [x] Verify `git status` (no `AGENT-FILES`, no `target/`, no `data/`)
- [ ] Create public GitHub repo `Reain2/pl-predictor` via `gh` and push
