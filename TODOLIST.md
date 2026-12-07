# TODOLIST — `pl-predictor`

## Phase 0–4: MVP (Completed)
- [x] Setup Rust toolchain, isolated git repo, and MDs
- [x] Ingest `openfootball/england` + `football-data.co.uk` (4,180 matches each, 34 clubs)
- [x] Leak-free rolling features + Elo + LogReg models + walk-forward eval
- [x] Basic `axum` server + web UI + public GitHub push (`Reain2/pl-predictor`)

## Phase 5: Calibration, Features & Explainability (Completed)
- [x] Inter-season Elo regression (25% toward 1500)
- [x] Home/Away split rolling L5 form + rest days feature
- [x] Dixon-Coles Poisson model (`λ_home`, `λ_away`, `ρ` draw adjustment, top scorelines)
- [x] Per-fold Z-score standardization + Temperature Scaling (`T`)
- [x] Add ECE (Expected Calibration Error) + 5-bin reliability curve to metrics
- [x] Add match outcome explanation engine (why Home/Away favored, why Draw is high/low)
- [x] Wire explanations, expected goals, and ECE into API + minimal UI text

## Phase 6: UI/UX Overhaul (Later)
- [ ] Redesign UI/UX using `AGENT-FILES/` design system (`DESIGN-PALETTES.md`, `DESIGN-TYPOGRAPHY.md`)
- [ ] Add interactive calibration reliability chart + scoreline heatmap
- [ ] Improve mobile layout, team badges/search, and visual hierarchy
