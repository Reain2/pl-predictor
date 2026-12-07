# TODOLIST — `pl-predictor`

## Phase 0–5: Core Engine & Calibration (Completed)
- [x] Setup Rust toolchain, isolated git repo, and MDs
- [x] Ingest `openfootball/england` + `football-data.co.uk` (`2015-16`–`2026-27`, auto-refresh)
- [x] Leak-free rolling features + Elo regression + Home/Away split + Rest days
- [x] Dixon-Coles Poisson + Z-score/Temp-scaled Softmax + ECE + Explanations

## Phase 6: Ensemble, Market Benchmark, H2H & Season Breakdown (Completed)
- [x] Parse bookmaker odds (`AvgH`/`AvgD`/`AvgA`) -> vig-removed `Market Benchmark` + optional `HxG`/`AxG`
- [x] Build `Ensemble` model (blending Elo + Dixon-Coles + LogReg-Stats)
- [x] Add per-season Log-Loss & Accuracy breakdown in `/api/metrics`
- [x] Add last 5 Head-to-Head (H2H) matches + 5x5 scoreline grid to `/api/predict`
- [x] Add `POST /api/refresh` endpoint to force-refresh `2026-27` live without restart

## Phase 7: UI/UX Overhaul (`AGENT-FILES/` Design System) (Completed)
- [x] Apply `DESIGN-PALETTES.md` (Midnight black / Electric blue / Cantaloupe orange + Dark/Light/Sepia toggle, WCAG AA contrast)
- [x] Apply `DESIGN-TYPOGRAPHY.md` (`clamp()` scale, strong weight contrast, zero opacity-muted text)
- [x] Build 5-bin Calibration Reliability SVG chart + 5x5 Scoreline Heatmap + H2H panel + Season Breakdown view
- [x] Add Refresh Data button + clean mobile layout

## Phase 8: Live Gap-Fill, Active Filter, Market Blend & Learned Ensemble (Completed)
- [x] Fill `football-data.co.uk` matchday lag via ESPN public PL scoreboard (`dates=YYYYMMDD`) + run all live models on freshest merged tracker
- [x] Filter team dropdown to 20 active `2026-27` clubs by default (with historical toggle)
- [x] Add optional pre-match decimal odds (`odd_h`/`odd_d`/`odd_a`) -> vig-removed market implied, 50/50 blend, and value edge
- [x] Optimize Ensemble simplex weights `(w_elo, w_dc, w_lr)` walk-forward on prior out-of-fold predictions

## Phase 9: Beginner UX, Fixtures, Betslip & Drift Diagnostics (Completed)
- [x] Beginner Guide: plain-English `GUIDE.md` + in-app explainer for every indicator (Elo, xG, Log-Loss, ECE, Edge, …) — keep in sync as UI grows
- [x] Next Matchday Fixtures Panel (`ESPN` live): list upcoming `2026-27` fixtures with 1-click predict per pairing (`GET /api/fixtures`, next 8 days, loaded at build/refresh)
- [x] My Betslip Tracker (local browser storage): enter bets (match, pick, stake, odds) -> Kelly stake capped at 25% of bankroll, expected value vs `Market Blend`, accumulated expected/settled P&L vs 50/50 blend benchmark
- [x] Season-to-Date Model Form Trend Chart: cumulative Log-Loss/Brier by season (weighted by matches) to detect model drift early
- [x] Home/Away Bias Report: accuracy + calibration split by Home Wins / Draws / Away Wins (`outcome_breakdown` in `/api/metrics`)
- [x] Advanced Explainability: exact per-feature log-odds attribution from LogReg-Stats weights (`attribution` in `/api/predict`; heuristic prose kept, now backed by numbers)

## Phase 10: Whole-Repo Audit Fixes + De-Clutter (Completed)
- [x] Audit remediation: predict validation (teams/odds/date), refresh guard + real 6-hour auto-refresh, HTTP timeouts, atomic caches, ESPN gap-fill window/parallelism, live LogReg-Scores distribution fix, Dixon-Coles grid 11, frontend escaping/error handling, shareable prediction URLs (see `BUG.md`)
- [x] Removed gambling features: Betslip Tracker, Kelly stake hint, EV/P&L (user request — no betting helpers; market benchmark/blend kept as stats comparison)
- [x] Tabbed layout: **Predict** (picker + forecast) / **Fixtures** / **Backtest** (metrics, calibration, season, trend, bias) — one screen at a time instead of one long page
- [x] Browser screenshot QA fixes: `[hidden]` panel display override, light-theme inactive-tab contrast, hero `<code>` nowrap, odds placeholder truncation (desktop+mobile verified)

