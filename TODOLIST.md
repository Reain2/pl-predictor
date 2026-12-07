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
