# BUG — `pl-predictor`

## Audit remediation (2026-12-07, whole-repo audit fixes)

- **BUG-001 Fixed — `/api/predict` accepted unknown/duplicate teams.** Aliases normalized
  via `teams::normalize_team`; empty, unknown, or post-normalization-duplicate teams now
  return `400` instead of silently predicting from priors. Partial/invalid odds likewise
  `400` (all-or-nothing, finite, `> 1.0`).
- **BUG-002 Fixed — fixture dates ignored live.** `?date=` (or ESPN ISO timestamp) parsed
  and passed into feature extraction, so rest-days works for fixture predictions, not just training.
- **BUG-003 Fixed — `POST /api/refresh` unguarded.** Single-flight + 60s cooldown (`409`/`429`),
  optional `PL_REFRESH_TOKEN` header guard; real background 6-hour auto-refresh loop added
  (guide previously claimed a timer that did not exist).
- **BUG-004 Fixed — HTTP clients had no timeout; cache writes non-atomic.** 10s total / 5s
  connect timeouts, temp-file+rename cache writes, `NaN`/`inf` stats rejected at parse.
- **BUG-005 Fixed — ESPN gap-fill missed same-day matches and capped at 14 days sequential.**
  Window now starts a day early, covers newest 45 days, fetched in parallel (fixtures too,
  with a 10-minute server-side TTL cache).
- **BUG-006 Fixed — live LogReg-Scores trained on openfootball, served football-data features.**
  Live scores model now trained on the first 9 football-data tracker features (same distribution).
- **BUG-007 Fixed — Dixon-Coles grid truncated at 7 goals; `partial_cmp().unwrap()` panics on NaN.**
  Grid widened to 11; comparators fall back to `Ordering::Equal`.
- **BUG-008 Fixed — dead `home_ga`/`away_ga` venue-conceded queues written, never read.**
  Removed; venue attack split already covered by `home_gf`/`away_gf` preview features.
- **BUG-009 Fixed — frontend fetch failures unhandled; unescaped `innerHTML` interpolations;
  colliding numeric bet IDs; misleading "quarter-capped" Kelly label.** All interpolations
  escaped, errors surfaced via status message, bet IDs are UUIDs, Kelly label states the
  25%-of-bankroll cap. Fixture clicks now pass the fixture date; predictions sync to a shareable URL.

## Template
- **ID:** BUG-001
- **Status:** Open | Fixed
- **Summary:** ...
- **Repro:** ...
- **Root Cause / Fix:** ...
