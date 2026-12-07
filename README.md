# pl-predictor

Premier League match outcome predictor (Home Win / Draw / Away Win) built in Rust (`axum`), comparing **scores/dates-only** models against **match-stats** models using leak-free walk-forward evaluation.

**New here? Read [GUIDE.md](GUIDE.md) first** — plain-English explanation of every indicator (Elo, xG, probabilities, Log-Loss, ECE, market edge, …). A short version also lives in the app under "Guide: What the numbers mean".

## Datasets
- `openfootball/england` (scores, dates — `2015-16` to `2025-26`)
- `football-data.co.uk` (scores, dates, shots, shots on target, corners — `2015-16` to `2025-26`)

## Models
- **Elo-Calibrated** (`openfootball/england`)
- **LogReg-Scores** (`openfootball/england` — Elo + L5 goals/points)
- **LogReg-Stats** (`football-data.co.uk` — adds L5 shots, shots on target, corners)

## Run
```bash
cargo test
cargo run
# Open http://127.0.0.1:3000
```
