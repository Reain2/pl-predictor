# GUIDE — What Every Number Means (Plain English)

> New to football stats? Start here. You only need to understand **ball** (who plays well,
> matches can swing on one goal). Every strange word below is explained with a football analogy first.

## 30-Second Version

1. Pick Home team + Away team → **Predict Match**.
2. The big % boxes are the model's best guess: **Home Win / Draw / Away Win**. They always add up to 100%.
3. The biggest % is the favourite — **not** a promise. A 60% favourite still loses/draws 40% of the time.
4. Football is random. Even the best model here is right only ~53 times in 100 (see "Accuracy").
   That is normal — always guessing "Home Win" would be right ~44 times in 100.
5. Scroll down to **Why This Prediction?** for the reasons, and the **Backtest** tables to check
   whether the model deserves trust at all.

---

## 1. The Three Probabilities (H / D / A)

| Box | Means | Example |
|---|---|---|
| Home Win % | Chance the home team wins, if this exact pairing was replayed many times | 58% = wins about 58 of 100 replays |
| Draw % | Chance nobody wins | ~24% is normal (draws are ~23.8% of all PL matches in our data: Home 44.3% / Draw 23.8% / Away 31.9%, 4,310 matches) |
| Away Win % | Chance the away team wins | |

- They are **relative chances, not scores**. 45/30/25 does not mean "close game guaranteed" — it means
  all three outcomes are quite possible.
- Why are draws always hard? A draw needs *both* teams to fail to beat each other, and one late goal
  destroys it. Models (and humans) under-predict draws most often.
- **Ensemble Forecast** (top card) = the final blended answer. The bars below it show each model
  separately so you can see if they agree or fight each other.

### Ensemble weights ("Elo 45% · Dixon-Coles 30% · LogReg 25%")
The final answer is a weighted average of 3 models, like picking a starting XI by blending three
pundits. Weights are not guessed — they are **learned from past seasons only** (simple grid search on
previous seasons' predictions), then shown so you can audit them. Re-learned every season, walk-forward style.

---

## 2. The Models (Model-by-Model Probabilities)

Think of each model as a different pundit with a different method:

| Model | Football analogy | What it uses |
|---|---|---|
| **Elo-Calibrated** | "Form table with memory" — a strength score per team (see Elo below) | Strength ratings + home advantage only |
| **Dixon-Coles Poisson** | "How many goals will each side score?" machine | Attack vs defence ratings → expected goals → % for every scoreline (2-1, 1-1, …) |
| **LogReg-Scores (Z+Temp)** | "Learns from patterns" — recent results whisper, it listens | Last-5 goals/points, Elo gap, rest days (scores only) |
| **LogReg-Stats (Z+Temp)** | Same learner, but watches the match properly | Above + shots, shots on target, corners, home/away splits |
| **Ensemble (Learned)** | Final panel average of Elo + Dixon-Coles + LogReg-Stats | The three above, weighted (see weights) |
| **Market Odds (Benchmark)** | The bookmakers' combined wisdom — the **ceiling to aim at**, not our model | Odds converted to % (see Market section) |

If all bars point the same way, confidence is more trustworthy. If they disagree wildly, treat the
match as uncertain — the model is telling you it does not know.

---

## 3. Team Card Numbers

### Elo rating — "strength points"
- Every team has one number (e.g. a top team might sit ~1,670, a struggling team ~1,450).
- **Higher = stronger.** Teams gain points by winning (more for beating strong teams / winning away),
  lose points by losing. Draws move points a little.
- Analogy: like a league table that remembers *who* you beat, not just wins. Beating the champions
  away earns more than beating the bottom team at home.
- Only the **gap** matters: +100 points ≈ clearly stronger side; the app also adds ~+65 points for
  playing at home before comparing (home advantage is real).
- Ratings drift toward average between seasons (squads change every summer), so a promoted team
  starts near average instead of "0 strength".
- Elo alone says nothing about *how many goals* — that is Dixon-Coles' job.

### Form pills (W / D / L)
- Last 5 matches, oldest → newest (rightmost pill = most recent game).
- **W** win · **D** draw · **L** loss, from that team's perspective.
- 5 games is a small sample: a team can win 5 while playing badly (lucky deflections). Prefer it as
  a hint, not proof.

### Goals For / Against (L5)
- Average goals scored / conceded per game over the last 5 matches with a league-average prior
  blended in (so one freak 5-0 does not explode the number).
- For ≥ 2.0 ≈ free-scoring form; Against ≥ 1.6 ≈ leaky (the "Why" panel flags this).

### Venue Scoring ("Home L5" / "Away L5")
- Same idea, split by stadium: how this team scores **at home** vs how the opponent scores **away**.
  Some teams are lions at home and lambs away — this catches that.

### Avg Shots / Shots on Target (SoT)
- **Shots** = any attempt. **SoT** = attempts on target (needed a save or a block on goal).
- SoT is the better danger signal: 15 shots with 2 on target = hopeful; 12 shots with 6 on target =
  real pressure. Corners ride along as extra pressure evidence. (Possession % is not used — neither
  free source provides it cleanly.)

### Last Match date
- Freshness check. If it is weeks ago, the model has not seen recent games yet (data source lag —
  hit **Refresh 2026-27**; recent gaps are auto-filled live, see Data section).

---

## 4. Expected Goals (xG badge, λ) & Scoreline Chips

- **xG 1.8 – 0.9** does **not** mean "final score will be 2-1". It means: *over many similar matches,
  this attack usually creates chances worth ~1.8 goals.*
- It comes from attack rating × opponent defence rating (Dixon-Coles), blended with real `HxG`/`AxG`
  chance-quality data when the source provides it.
- **Most likely scorelines** chips = the 3 most probable exact scores with %. Even the likeliest
  exact score is usually only ~10–15% — football has 20+ plausible scorelines.
- **Scoreline Matrix (heat)**: rows = home goals (0–4), columns = away goals (0–4). Colour = how
  likely that exact score is; diagonal cells (0-0, 1-1, 2-2) are draws. Cells shown only cover 0–4
  goals, and exact-score %s are small — that is correct, not a bug.

### Why This Prediction?
Plain-English reasons per outcome: Elo gap, home/away scoring splits, leaky defences (conceding),
shot-quality edge, and why the draw % is high/low (even teams, low total xG). Below it, **Exact Feature
Drivers** bars show the LogReg-Stats model's real maths: each feature's weight × this match's value,
as log-odds pushing toward (+) or against (−) the favourite. Orange = toward favourite, blue = against.

### Last 5 Head-to-Head (H2H)
Previous meetings between these two clubs with dates/scores. Useful story context, weak predictor:
squads, managers, and form have usually changed since. The model does not chase H2H history;
humans love it more than it deserves.

---

## 5. Market Blend & Value Edge (optional odds inputs)

Only appears if you type all three decimal odds (e.g. Home 1.85, Draw 3.60, Away 4.20).

- **Decimal odds → implied %**: rough chance = `1 ÷ odds` (1.85 → ~54%). Bookmakers add a margin
  ("vig/overround") so the three %s sum to **more** than 100% (often ~104–107%).
- **Market % (vig-removed)**: we rescale the three %s to sum to exactly 100% — the bookies' honest opinion.
- **Blend %**: 50% our Ensemble + 50% Market. Our model alone has blind spots (injuries, team news);
  the market has blind spots too. Blending is the humble option.
- **Edge = Model % − Market %** (percentage points):
  - **+13.5% green** → model rates the outcome *higher* than bookies. Possible value — or the model
    is wrong / odds already moved / a star is injured (model cannot see team news). Investigate, don't celebrate.
  - **Negative red** → bookies rate it higher than the model.
- Edge-positive is **not** free money. The Betslip Tracker (Section 10) only *calculates* Kelly/EV hints — it never places bets.

---

## 6. Backtest Numbers (the trust check) — lower is better, except Accuracy

The backtest replays history honestly: each season is predicted by models trained **only on earlier
seasons** (walk-forward). No peeking at the future ("leak-free"). ~3,500 matches per model.

| Metric | Plain meaning | Handy reference |
|---|---|---|
| **Log-Loss** | Punishment score. Confident-and-wrong is punished *hard*; hedged-and-wrong is punished gently. Lower = probabilities were more honest | Guessing all three equally = 1.099. Ours ≈ 0.977, Market ≈ 0.959 |
| **Brier Score** | Average distance between % said and what happened (0/100). Lower = closer guesses | ≈ 0.58 for our models; 0 would be a perfect crystal ball |
| **ECE** | Calibration gap in percentage points: "when we say 60%, do we win ~60%?" Lower = more honest | 0.0050 ≈ half a percentage point off — very honest |
| **Accuracy** | % of matches where the top pick was right | ~53% is *good* for football. Always-Home = 44.3% |

### Calibration Reliability Curve
- Dots = confidence buckets (e.g. "model said 50–60%"). Horizontal spot = said %, vertical spot =
  actually happened that often. Diagonal dashed line = perfect honesty.
- Dot **on** the line = wise. Dot **above** = under-confident (wins more than said). **Below** =
  over-confident (talks big, loses more). Hover a dot for counts.
- **Matches** column = how many games the score covers. Bigger = less likely a fluke.

### Season-by-Season Breakdown
Same scores split per season, so one freak season cannot hide. Watch for a model decaying over
seasons (drift) — see the cumulative trend chart and bias report in Section 10.

---

## 7. Data & Freshness (where numbers come from)

- `football-data.co.uk`: scores + shots/SoT/corners + bookmaker odds + xG columns where available.
- `openfootball/england`: scores/dates only — kept as a comparison dataset in the backtest.
- **ESPN live scoreboard** fills the newest matchday gap that `football-data.co.uk` has not uploaded yet
  (scores only until the main source catches up).
- **Refresh 2026-27** button = re-fetch the current season now instead of waiting for the 6-hour timer.
- Team dropdown shows the 20 active `2026-27` clubs by default; tick "historical" to also pick
  relegated clubs (their ratings are frozen history — predictions for them are museum pieces).

---

## 8. How to Read One Prediction (worked flow)

1. **Top boxes**: favourite and margin? e.g. 58/23/19 → home side likely, draw very much alive.
2. **xG badge + scoreline chips**: expect a 2-1 / 1-1 type game? Low total xG (<2.4 combined) pushes draws up.
3. **Model bars**: do all models agree? Disagreement = coin-flip warning.
4. **Why panel**: is the edge Elo, goals, or defence? Does it match what you know (injuries, rotation)?
5. **Team cards**: recent form, resting days, venue splits — sanity-check against real-world knowledge.
6. **(Optional) Odds**: type them in → Market/Blend/Edge. Green edge = double-check team news before believing it.
7. **Reality check**: draws ~24%, favourites lose all the time. Size any decision like an uncertain guess,
   because that is exactly what a probability is.

## 9. Limitations (what this app cannot see)

- Injuries, suspensions, lineups, manager changes, weather, referee, motivation (title race vs beach football).
- Randomness is the sport: deflected shots and wonder goals are not in any dataset.
- Draws are structurally hard to predict; a model can be well-calibrated yet never "call" many draws.
- The betting market is the hardest benchmark — beating it consistently is genuinely difficult.
  Our gap (Log-Loss ~0.977 vs Market ~0.959) is the honest size of that challenge today.

## 10. Phase 9 Panels (Fixtures, Betslip, Trend, Bias)

- **Next Matchday Fixtures**: upcoming ESPN fixtures (next 8 days). Click **Predict** on a row to load
  that pairing into the picker and run it. Dates are UTC kickoff times.
- **Season-to-Date Model Form Trend**: cumulative Log-Loss (orange) and Brier (blue) lines, weighted by
  matches played up to each season. Lines creeping up = the model is getting worse over time (drift);
  flat = stable. Switch model in the Season Breakdown dropdown above it.
- **Home / Away Bias Report**: the backtest split by what actually happened (Home Wins / Draws / Away Wins).
  "Avg Prob on Outcome" is the honest average % the model gave the true result. Draws are the tell:
  the model gives draws ~24% on average (about right) but rarely makes Draw its *top pick* (0–few %) —
  a draw is almost never the single most likely outcome, so it almost never wins the top-pick count.
  That is maths, not a bug.
- **My Betslip Tracker**: personal notebook stored **only in your browser** (localStorage — clear it and
  it's gone; nothing is sent anywhere). Predict a match → choose Pick (Home/Draw/Away), Odds, Stake,
  Bankroll → the hint line shows:
  - **Kelly stake hint**: full-Kelly suggestion capped at 25% of bankroll. Full Kelly fraction is
    `(p × (odds−1) − (1−p)) / (odds−1)` where p = model %; we cap the stake at 25% of bankroll
    and floor at 0 when the model sees no edge. Bigger edges get bigger stakes, but one bad read can't hurt much.
  - **EV (expected value)**: `stake × (model% × odds − 1)`. Positive = the maths favours you *if* the
    model's % is right. Also shown vs the 50/50 Market Blend % when odds were entered in the picker.
  - **Add Current Prediction as Bet** saves the slip; mark each bet won/lost/void later to see settled P&L.
  - Summary compares *expected* profit at model % vs at blend % — the blend is the humble benchmark.
  This is arithmetic help, not betting advice; the model cannot see injuries or team news.

---

*Short version lives in the app's "Guide: What the numbers mean" panel. Full detail is this file
(`GUIDE.md`, kept in sync as the UI grows). Numbers above verified against the live backtest
(`QA.md`) and dataset base rates on 2026-12-07.*
