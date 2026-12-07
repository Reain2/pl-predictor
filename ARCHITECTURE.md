# ARCHITECTURE — `pl-predictor`

## Proposed Stack (Pending Rust Install Approval)
- **Language:** Rust (edition 2021+)
- **Web Server & API:** `axum` + `tokio` + `tower-http` (static files + CORS)
- **Data / Serialization:** `serde`, `serde_json`, `csv`, `chrono`, `reqwest`
- **ML / Math:** Custom Elo + Poisson/Dixon-Coles + Multinomial Logistic Regression (`ndarray` / `nalgebra` or `linfa` — keep minimal, zero Python dependency)
- **Frontend:** Lightweight static HTML + CSS + vanilla JS served by `axum` (no heavy SPA build step needed for v1)

## Data & Leakage Rules
1. **Chronological ordering:** Sort all matches by `(date, match_id)`.
2. **Feature window:** For match at date `t`, compute rolling features (overall L5, home-only L5, away-only L5, rest days) using **only** matches with `date < t`.
3. **Inter-season Elo regression:** At each team's first match of a new season, regress Elo 25% toward `1500.0`.
4. **Promoted teams:** Initialize Elo to `1420.0` and blend rolling stats with league-mean priors when `games_played < 5`.
5. **Fold-safe preprocessing:** Compute Z-score `(mean, std)` and Temperature Scaling `T` strictly from each walk-forward training fold.
6. **Evaluation:** Walk-forward by season (train on seasons `1..k`, evaluate on `k+1`), reporting Log-Loss, Brier Score, 3-class Accuracy, and ECE (5-bin).

## Directory Layout
```
pl-predictor/
├── .gitignore          # target/, data/raw/, .DS_Store, .env
├── Cargo.toml
├── PRD.md
├── ARCHITECTURE.md
├── TODOLIST.md
├── BUG.md
├── QA.md
├── data/               # downloaded/cached datasets (gitignored raw files)
├── src/
│   ├── main.rs         # CLI / axum server entrypoint
│   ├── ingest/         # openfootball + secondary CSV parsers
│   ├── features/       # chronological rolling features + Elo
│   ├── model/          # Poisson/Elo baseline + Logistic Regression + eval
│   └── web/            # axum routes (/api/predict, /api/metrics, /api/teams)
└── static/             # index.html, app.js, style.css
```

## Git Isolation
- `git init` strictly inside `/Users/rain/Documents/GABUT/pl-predictor/`.
- Never initialize git in `/Users/rain/Documents/GABUT/`.
- Verify `git ls-files` before first push to ensure `AGENT-FILES/` or secrets are absent.
