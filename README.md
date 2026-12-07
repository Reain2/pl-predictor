# pl-predictor

Premier League match outcome predictor (Home Win / Draw / Away Win) built in Rust (`axum`), comparing **scores/dates-only** models against **match-stats** models using leak-free walk-forward evaluation.

**New here? Read [GUIDE.md](GUIDE.md) first** — plain-English explanation of every indicator (Elo, xG, probabilities, Log-Loss, ECE, market edge, …). A short version also lives in the app under "Guide: What the numbers mean".

## Datasets
- `openfootball/england` (scores, dates — `2015-16` to `2025-26`, backtest only)
- `football-data.co.uk` (scores, dates, shots, shots on target, corners, xG/odds where available — `2015-16` to `2026-27`)
- ESPN public PL scoreboard: fills the newest matchday gap football-data has not uploaded yet, plus the upcoming-fixtures panel (best-effort, no API key)

## Models (walk-forward backtest, live serving on the football-data + ESPN tracker)
- **Ensemble (learned Elo+DC+LR weights)** — headline prediction
- **Elo-Calibrated**, **Dixon-Coles Poisson**, **LogReg-Scores** — backtested on `openfootball/england`; the live LogReg-Scores is retrained on the football-data tracker features it is served from
- **LogReg-Stats** (`football-data + live` — adds L5 shots/SoT/corners, rest days, venue splits; exact per-feature attribution in `/api/predict`)
- **Market Odds (Benchmark)** — vig-removed bookmaker odds from the dataset
- Optional decimal odds in the picker → 50/50 market blend + edge (`odd_h`/`odd_d`/`odd_a`, all-or-nothing)

## Run
```bash
cargo test
cargo run
# Open http://127.0.0.1:3000
```

Config via environment (all optional): `HOST` (default `127.0.0.1`), `PORT` (default `3000`),
`DATA_DIR`, `STATIC_DIR`. Set `PL_REFRESH_TOKEN` to require an `x-refresh-token` header on
`POST /api/refresh` when deploying publicly. The server auto-refreshes datasets every 6 hours
in the background (`Refresh 2026-27` button forces it now, with a 60s cooldown). Predictions are
shareable: `?home=Arsenal&away=Chelsea&date=2026-12-12&odd_h=…` pre-fills the picker.
