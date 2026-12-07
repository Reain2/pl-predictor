const homeSelect = document.getElementById("home-select");
const awaySelect = document.getElementById("away-select");
const swapBtn = document.getElementById("swap-btn");
const predictBtn = document.getElementById("predict-btn");
const refreshBtn = document.getElementById("refresh-btn");
const statusMsg = document.getElementById("status-msg");
const resultsEl = document.getElementById("results");
const teamCardsEl = document.getElementById("team-cards");
const modelBarsEl = document.getElementById("model-bars");
const metricsBody = document.getElementById("metrics-body");
const calModelSelect = document.getElementById("cal-model-select");
const seasonModelSelect = document.getElementById("season-model-select");
const calChartEl = document.getElementById("cal-chart");
const seasonBody = document.getElementById("season-body");
const historicalToggle = document.getElementById("historical-toggle");
const oddHInput = document.getElementById("odd-h");
const oddDInput = document.getElementById("odd-d");
const oddAInput = document.getElementById("odd-a");
const marketCard = document.getElementById("market-card");
const marketGrid = document.getElementById("market-grid");
const fixturesList = document.getElementById("fixtures-list");
const fixturesStatus = document.getElementById("fixtures-status");
const attributionList = document.getElementById("attribution-list");
const outcomeBody = document.getElementById("outcome-body");
const seasonTrendEl = document.getElementById("season-trend");

let allMetrics = [];
let teamsData = { active: [], all: [] };
let lastPrediction = null;
let predictionDate = "";

function esc(s) {
  return String(s).replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" }[c]));
}

function pct(v) {
  return `${(v * 100).toFixed(1)}%`;
}

function syncPredictionUrl(home, away, date) {
  const url = new URL(window.location.href);
  url.searchParams.set("home", home);
  url.searchParams.set("away", away);
  if (date) url.searchParams.set("date", date);
  else url.searchParams.delete("date");
  const odds = [
    ["odd_h", oddHInput.value],
    ["odd_d", oddDInput.value],
    ["odd_a", oddAInput.value],
  ];
  if (odds.every(([, v]) => String(v).trim() !== "")) {
    odds.forEach(([k, v]) => url.searchParams.set(k, String(v).trim()));
  } else {
    odds.forEach(([k]) => url.searchParams.delete(k));
  }
  window.history.replaceState(null, "", url.toString());
}

function activateTab(name) {
  document.querySelectorAll("[data-tab]").forEach((b) => {
    const on = b.dataset.tab === name;
    b.classList.toggle("active", on);
    b.setAttribute("aria-selected", String(on));
    document.getElementById("tab-" + b.dataset.tab).hidden = !on;
  });
}
document.querySelectorAll("[data-tab]").forEach((b) =>
  b.addEventListener("click", () => activateTab(b.dataset.tab))
);

function populateTeamSelects(preserveSelection = false) {
  const prevHome = homeSelect.value;
  const prevAway = awaySelect.value;
  const list = historicalToggle.checked ? teamsData.all : teamsData.active;

  homeSelect.innerHTML = "";
  awaySelect.innerHTML = "";
  list.forEach((t) => {
    homeSelect.add(new Option(t, t));
    awaySelect.add(new Option(t, t));
  });

  if (preserveSelection && list.includes(prevHome) && list.includes(prevAway)) {
    homeSelect.value = prevHome;
    awaySelect.value = prevAway;
  } else {
    if (list.includes("Arsenal")) homeSelect.value = "Arsenal";
    if (list.includes("Chelsea")) awaySelect.value = "Chelsea";
  }
}

// Theme switcher (Dark / Light / Sepia from AGENT-FILES/DESIGN-PALETTES.md)
document.querySelectorAll("[data-theme-set]").forEach((btn) => {
  btn.addEventListener("click", () => {
    const theme = btn.getAttribute("data-theme-set");
    document.documentElement.setAttribute("data-theme", theme);
    document.querySelectorAll("[data-theme-set]").forEach((b) => b.classList.remove("active"));
    btn.classList.add("active");
    if (allMetrics.length) renderCalibrationChart(allMetrics[calModelSelect.selectedIndex || 0]);
  });
});

async function loadMetricsAndTeams(preserveSelection = false) {
  const [teamsRes, metricsRes] = await Promise.all([
    fetch("/api/teams"),
    fetch("/api/metrics"),
  ]);
  if (!teamsRes.ok) throw new Error(`Teams failed (${teamsRes.status}): ${await teamsRes.text()}`);
  if (!metricsRes.ok) throw new Error(`Metrics failed (${metricsRes.status}): ${await metricsRes.text()}`);
  teamsData = await teamsRes.json();
  allMetrics = await metricsRes.json();

  populateTeamSelects(preserveSelection);

  metricsBody.innerHTML = allMetrics
    .map((m, i) => {
      const cls = i === 0 || m.model_name.includes("Market") ? 'class="highlight-row"' : "";
      return `<tr ${cls}>
        <td><strong>${esc(m.model_name)}</strong></td>
        <td><code>${esc(m.dataset)}</code></td>
        <td>${m.matches_evaluated}</td>
        <td>${m.log_loss.toFixed(4)}</td>
        <td>${m.brier_score.toFixed(4)}</td>
        <td>${m.ece.toFixed(4)}</td>
        <td>${m.accuracy.toFixed(2)}%</td>
      </tr>`;
    })
    .join("");

  calModelSelect.innerHTML = "";
  seasonModelSelect.innerHTML = "";
  allMetrics.forEach((m, idx) => {
    calModelSelect.add(new Option(m.model_name, idx));
    seasonModelSelect.add(new Option(m.model_name, idx));
  });

  if (allMetrics.length) {
    renderCalibrationChart(allMetrics[0]);
    renderSeasonTable(allMetrics[0]);
  }
}

function renderCalibrationChart(metric) {
  const bins = metric.calibration_bins || [];
  const W = 420, H = 260, pad = 42;
  const x = (p) => pad + ((p - 0.3) / 0.6) * (W - 2 * pad);
  const y = (p) => H - pad - ((p - 0.3) / 0.6) * (H - 2 * pad);

  const pts = bins.map((b) => `${x(b.avg_pred).toFixed(1)},${y(b.actual_freq).toFixed(1)}`).join(" ");
  const circles = bins
    .map((b) => {
      const cx = x(b.avg_pred).toFixed(1);
      const cy = y(b.actual_freq).toFixed(1);
      return `<circle cx="${cx}" cy="${cy}" r="5" fill="var(--acc)" stroke="var(--ink-dom)" stroke-width="1.5">
        <title>${esc(b.bin_range)} (n=${b.count}): Pred ${pct(b.avg_pred)} vs Actual ${pct(b.actual_freq)}</title>
      </circle>`;
    })
    .join("");

  const ticks = [0.3, 0.45, 0.6, 0.75, 0.9];
  const grid = ticks
    .map((t) => {
      const px = x(t).toFixed(1);
      const py = y(t).toFixed(1);
      return `<line x1="${pad}" y1="${py}" x2="${W - pad}" y2="${py}" stroke="var(--border)" stroke-width="1" />
        <text x="${pad - 6}" y="${Number(py) + 4}" text-anchor="end" font-size="11" fill="var(--ink-sub)">${Math.round(t * 100)}%</text>
        <text x="${px}" y="${H - pad + 16}" text-anchor="middle" font-size="11" fill="var(--ink-sub)">${Math.round(t * 100)}%</text>`;
    })
    .join("");

  calChartEl.innerHTML = `<svg viewBox="0 0 ${W} ${H}" role="img" aria-label="Calibration reliability curve for ${esc(metric.model_name)}">
    ${grid}
    <line x1="${x(0.3)}" y1="${y(0.3)}" x2="${x(0.9)}" y2="${y(0.9)}" stroke="var(--ink-sub)" stroke-dasharray="4 4" stroke-width="1.5" />
    <polyline fill="none" stroke="var(--sup)" stroke-width="2.5" points="${pts}" />
    ${circles}
    <text x="${W / 2}" y="${H - 6}" text-anchor="middle" font-size="11" fill="var(--ink-sub)">Predicted Confidence</text>
  </svg>`;
}

function renderSeasonTable(metric) {
  seasonBody.innerHTML = (metric.season_metrics || [])
    .map(
      (s) => `<tr>
        <td><strong>${esc(s.season)}</strong></td>
        <td>${s.matches}</td>
        <td>${s.log_loss.toFixed(4)}</td>
        <td>${(s.brier_score ?? 0).toFixed(4)}</td>
        <td>${s.accuracy.toFixed(2)}%</td>
      </tr>`
    )
    .join("");
  renderSeasonTrend(metric);
  renderOutcomeBias(metric);
}

function renderSeasonTrend(metric) {
  const rows = metric.season_metrics || [];
  if (!rows.length) {
    seasonTrendEl.innerHTML = `<p class="meta">No season data.</p>`;
    return;
  }
  let cumM = 0, cumLL = 0, cumBr = 0;
  const pts = rows.map((s) => {
    cumM += s.matches;
    cumLL += s.log_loss * s.matches;
    cumBr += (s.brier_score || 0) * s.matches;
    return { season: s.season, ll: cumLL / cumM, br: cumBr / cumM };
  });
  const W = 520, H = 240, pad = 44;
  const maxV = Math.max(1.1, ...pts.map((p) => Math.max(p.ll, p.br))) * 1.05;
  const x = (i) => pad + (pts.length === 1 ? (W - 2 * pad) / 2 : (i / (pts.length - 1)) * (W - 2 * pad));
  const y = (v) => H - pad - (v / maxV) * (H - 2 * pad);
  const line = (key) => pts.map((p, i) => `${x(i).toFixed(1)},${y(p[key]).toFixed(1)}`).join(" ");
  const dots = pts
    .map(
      (p, i) => `<circle cx="${x(i)}" cy="${y(p.ll)}" r="4" fill="var(--acc)"><title>${esc(p.season)} cum Log-Loss ${p.ll.toFixed(4)}</title></circle>
      <circle cx="${x(i)}" cy="${y(p.br)}" r="4" fill="var(--sup)"><title>${esc(p.season)} cum Brier ${p.br.toFixed(4)}</title></circle>`
    )
    .join("");
  const ticks = [0, maxV / 2, maxV]
    .map((t) => `<text x="${pad - 6}" y="${y(t) + 4}" text-anchor="end" font-size="11" fill="var(--ink-sub)">${t.toFixed(2)}</text>`)
    .join("");
  seasonTrendEl.innerHTML = `<svg viewBox="0 0 ${W} ${H}" role="img" aria-label="Cumulative log-loss and Brier trend for ${esc(metric.model_name)}">
    ${ticks}
    <polyline fill="none" stroke="var(--acc)" stroke-width="2.5" points="${line("ll")}" />
    <polyline fill="none" stroke="var(--sup)" stroke-width="2.5" points="${line("br")}" />
    ${dots}
    <text x="${pad}" y="${H - 14}" font-size="11" fill="var(--ink-sub)">${esc(pts[0].season)}</text>
    <text x="${W - pad}" y="${H - 14}" text-anchor="end" font-size="11" fill="var(--ink-sub)">${esc(pts[pts.length - 1].season)}</text>
    <text x="${pad + 8}" y="20" font-size="12" fill="var(--acc-ink)">— Cum Log-Loss</text>
    <text x="${pad + 140}" y="20" font-size="12" fill="var(--ink-sub)">— Cum Brier</text>
  </svg>`;
}

function renderOutcomeBias(metric) {
  const rows = metric.outcome_breakdown || [];
  outcomeBody.innerHTML = rows.length
    ? rows
        .map(
          (o) => `<tr>
            <td><strong>${esc(o.outcome)}</strong></td>
            <td>${o.matches}</td>
            <td>${o.accuracy.toFixed(2)}%</td>
            <td>${o.log_loss.toFixed(4)}</td>
            <td>${o.brier_score.toFixed(4)}</td>
            <td>${pct(o.avg_prob_on_outcome)}</td>
          </tr>`
        )
        .join("")
    : `<tr><td colspan="6" class="meta">No outcome breakdown (restart server to rebuild backtest).</td></tr>`;
}

function renderTeamCard(label, team) {
  const pills = team.recent_form
    .map((r) => `<span class="pill ${esc(r)}">${esc(r)}</span>`)
    .join("");
  const shots = team.avg_shots != null ? `${team.avg_shots} (${team.avg_sot} SoT)` : "N/A";
  const lastDate = team.last_match_date || "N/A";
  const venueGoals = label === "Home" ? `${team.home_goals_for} (Home L5)` : `${team.away_goals_for} (Away L5)`;
  return `<div class="card">
    <h2>${esc(label)}: ${esc(team.name)}</h2>
    <div class="team-stat-row"><span>Elo Rating</span><strong>${team.elo}</strong></div>
    <div class="team-stat-row"><span>Last Match</span><strong>${esc(lastDate)}</strong></div>
    <div class="team-stat-row"><span>Goals For / Against (L5)</span><strong>${team.avg_goals_for} / ${team.avg_goals_against}</strong></div>
    <div class="team-stat-row"><span>Venue Scoring</span><strong>${esc(venueGoals)}</strong></div>
    <div class="team-stat-row"><span>Avg Shots (L5)</span><strong>${esc(shots)}</strong></div>
    <div class="form-pills"><span class="meta">Form:</span> ${pills}</div>
  </div>`;
}

function renderHeatmap(grid, homeName, awayName) {
  const maxVal = Math.max(...grid.flat(), 0.01);
  const header = `<tr><th>H \\ A</th>${[0, 1, 2, 3, 4].map((c) => `<th>${c}</th>`).join("")}</tr>`;
  const rows = grid
    .map((row, i) => {
      const cells = row
        .map((val, j) => {
          const ratio = val / maxVal;
          const bg = ratio > 0.65 ? "var(--acc)" : ratio > 0.35 ? "var(--sup)" : "var(--surface-alt)";
          const fg = ratio > 0.65 ? "var(--ink-on-acc)" : ratio > 0.35 ? "var(--ink-sup)" : "var(--ink-dom)";
          return `<td class="heatmap-cell" style="background:${bg};color:${fg}" title="${esc(homeName)} ${i}-${j} ${esc(awayName)}">${pct(val)}</td>`;
        })
        .join("");
      return `<tr><th>${i}</th>${cells}</tr>`;
    })
    .join("");
  return `<table class="heatmap-table"><thead>${header}</thead><tbody>${rows}</tbody></table>`;
}

async function loadFixtures() {
  fixturesStatus.textContent = "Loading upcoming fixtures…";
  try {
    const res = await fetch("/api/fixtures");
    if (!res.ok) throw new Error(await res.text());
    const list = await res.json();
    fixturesStatus.textContent = list.length
      ? `${list.length} upcoming fixture${list.length === 1 ? "" : "s"} (ESPN live, next 8 days)`
      : "No upcoming fixtures in next 8 days (ESPN). Try Refresh 2026-27 later.";
    fixturesList.innerHTML = list
      .map((f) => {
        const when = String(f.date).replace("T", " ").replace("Z", "").slice(0, 16) + " UTC";
        return `<div class="fixture-row">
          <span><strong>${esc(f.home_team)}</strong> vs <strong>${esc(f.away_team)}</strong> <span class="meta">· ${esc(when)}${f.status === "in" ? " · LIVE" : ""}</span></span>
          <button type="button" class="btn-secondary" data-home="${esc(f.home_team)}" data-away="${esc(f.away_team)}" data-date="${esc(f.date)}">Predict</button>
        </div>`;
      })
      .join("");
  } catch (err) {
    fixturesStatus.textContent = `Fixtures unavailable: ${err.message}`;
    fixturesList.innerHTML = "";
  }
}

fixturesList.addEventListener("click", (e) => {
  const btn = e.target.closest("button[data-home]");
  if (!btn) return;
  const has = (sel, v) => [...sel.options].some((o) => o.value === v);
  if (!has(homeSelect, btn.dataset.home) || !has(awaySelect, btn.dataset.away)) {
    historicalToggle.checked = true;
    populateTeamSelects(true);
  }
  if (has(homeSelect, btn.dataset.home)) homeSelect.value = btn.dataset.home;
  if (has(awaySelect, btn.dataset.away)) awaySelect.value = btn.dataset.away;
  predictionDate = btn.dataset.date ? btn.dataset.date.slice(0, 10) : "";
  activateTab("predict");
  runPredict();
  resultsEl.scrollIntoView({ behavior: "smooth", block: "start" });
});


async function runPredict() {
  statusMsg.hidden = true;
  const home = homeSelect.value;
  const away = awaySelect.value;
  const params = new URLSearchParams({ home, away });
  if (predictionDate) params.set("date", predictionDate);
  if (oddHInput.value && oddDInput.value && oddAInput.value) {
    params.set("odd_h", oddHInput.value);
    params.set("odd_d", oddDInput.value);
    params.set("odd_a", oddAInput.value);
  }
  syncPredictionUrl(home, away, predictionDate);
  let data;
  try {
    const res = await fetch(`/api/predict?${params.toString()}`);
    if (!res.ok) throw new Error(await res.text() || `Predict failed (${res.status})`);
    data = await res.json();
  } catch (err) {
    statusMsg.textContent = `Prediction failed: ${err.message}`;
    statusMsg.hidden = false;
    resultsEl.hidden = true;
    return;
  }
  lastPrediction = data;
  const ens = data.models[0].probs;
  const best = Math.max(ens.home, ens.draw, ens.away);

  const [wElo, wDc, wLr] = data.ensemble_weights || [0.45, 0.3, 0.25];
  document.getElementById("weights-meta").textContent =
    `Walk-forward learned weights: Elo ${Math.round(wElo * 100)}% · Dixon-Coles ${Math.round(wDc * 100)}% · LogReg ${Math.round(wLr * 100)}%`;

  document.getElementById("xg-badge").textContent =
    `xG: ${data.home_team.name} ${data.expected_goals[0]} – ${data.expected_goals[1]} ${data.away_team.name}`;

  if (data.market_blend) {
    const mb = data.market_blend;
    const fmtEdge = (e) => {
      const sign = e >= 0 ? "+" : "";
      const cls = e >= 0 ? "edge-pos" : "edge-neg";
      return `<span class="${cls}">${sign}${(e * 100).toFixed(1)}%</span>`;
    };
    marketGrid.innerHTML = [
      { label: `${data.home_team.name} (H)`, m: mb.market.home, b: mb.blend.home, e: mb.edge_home },
      { label: "Draw (D)", m: mb.market.draw, b: mb.blend.draw, e: mb.edge_draw },
      { label: `${data.away_team.name} (A)`, m: mb.market.away, b: mb.blend.away, e: mb.edge_away },
    ]
      .map(
        (x) => `<div class="kpi-box">
          <div class="kpi-label">${esc(x.label)}</div>
          <div class="kpi-val">${pct(x.b)}</div>
          <div class="meta">Market: ${pct(x.m)} · Edge: ${fmtEdge(x.e)}</div>
        </div>`
      )
      .join("");
    marketCard.hidden = false;
  } else {
    marketCard.hidden = true;
  }

  document.getElementById("ensemble-kpis").innerHTML = [
    { label: `${data.home_team.name} Win (H)`, val: ens.home },
    { label: "Draw (D)", val: ens.draw },
    { label: `${data.away_team.name} Win (A)`, val: ens.away },
  ]
    .map(
      (k) => `<div class="kpi-box ${k.val === best ? "top-pick" : ""}">
        <div class="kpi-label">${esc(k.label)}</div>
        <div class="kpi-val">${pct(k.val)}</div>
      </div>`
    )
    .join("");

  document.getElementById("top-scorelines").innerHTML =
    `<span class="meta">Most likely scorelines:</span>` +
    data.top_scorelines
      .map((s) => `<span class="chip">${esc(s.score)} (${pct(s.prob)})</span>`)
      .join("");

  teamCardsEl.innerHTML =
    renderTeamCard("Home", data.home_team) + renderTeamCard("Away", data.away_team);

  const expBox = (title, items) =>
    `<div class="exp-col"><h3>${esc(title)}</h3><ul>${items.map((i) => `<li>${esc(i)}</li>`).join("")}</ul></div>`;
  document.getElementById("explanation-grid").innerHTML =
    expBox(`${data.home_team.name} (Home)`, data.explanation.home_reasons) +
    expBox("Draw Likelihood", data.explanation.draw_reasons) +
    expBox(`${data.away_team.name} (Away)`, data.explanation.away_reasons);

  const attr = data.attribution || [];
  const maxAbs = Math.max(...attr.map((a) => Math.abs(a.impact)), 1e-9);
  attributionList.innerHTML = attr.length
    ? attr
        .map((a) => {
          const w = Math.min(100, (Math.abs(a.impact) / maxAbs) * 100).toFixed(1);
          const fill = a.impact >= 0
            ? `<div class="attr-fill-pos" style="width:${w}%"></div>`
            : `<div class="attr-fill-neg" style="width:${w}%"></div>`;
          return `<div class="attr-row">
            <span>${esc(a.feature)}</span>
            <div class="attr-track">${fill}</div>
            <span class="attr-val ${a.impact >= 0 ? "edge-pos" : "edge-neg"}">${a.impact >= 0 ? "+" : ""}${a.impact.toFixed(2)}</span>
          </div>`;
        })
        .join("")
    : `<p class="meta">No attribution returned (restart server).</p>`;

  document.getElementById("heatmap-wrap").innerHTML = renderHeatmap(
    data.scoreline_grid,
    data.home_team.name,
    data.away_team.name
  );

  const h2hEl = document.getElementById("h2h-list");
  if (!data.h2h.length) {
    h2hEl.innerHTML = `<p class="meta">No recent Premier League meetings in dataset.</p>`;
  } else {
    h2hEl.innerHTML = data.h2h
      .map(
        (m) => `<div class="h2h-row">
          <span>${esc(m.date)} · ${esc(m.home_team)} vs ${esc(m.away_team)}</span>
          <span class="h2h-score">${m.home_goals} – ${m.away_goals}</span>
        </div>`
      )
      .join("");
  }

  modelBarsEl.innerHTML = data.models
    .map((m) => {
      const h = (m.probs.home * 100).toFixed(1);
      const d = (m.probs.draw * 100).toFixed(1);
      const a = (m.probs.away * 100).toFixed(1);
      return `<div>
        <div class="model-item-head">
          <strong>${esc(m.model_name)}</strong>
          <span class="meta">${esc(m.dataset)}</span>
        </div>
        <div class="bar-track">
          <div class="bar-seg bar-home" style="width:${h}%">H ${pct(m.probs.home)}</div>
          <div class="bar-seg bar-draw" style="width:${d}%">D ${pct(m.probs.draw)}</div>
          <div class="bar-seg bar-away" style="width:${a}%">A ${pct(m.probs.away)}</div>
        </div>
      </div>`;
    })
    .join("");

  resultsEl.hidden = false;
}

swapBtn.addEventListener("click", () => {
  const tmp = homeSelect.value;
  homeSelect.value = awaySelect.value;
  awaySelect.value = tmp;
  predictionDate = "";
  runPredict();
});

predictBtn.addEventListener("click", () => {
  predictionDate = "";
  runPredict();
});
historicalToggle.addEventListener("change", () => {
  populateTeamSelects(true);
  runPredict();
});
calModelSelect.addEventListener("change", () =>
  renderCalibrationChart(allMetrics[calModelSelect.selectedIndex])
);
seasonModelSelect.addEventListener("change", () =>
  renderSeasonTable(allMetrics[seasonModelSelect.selectedIndex])
);

refreshBtn.addEventListener("click", async () => {
  refreshBtn.disabled = true;
  refreshBtn.textContent = "Refreshing...";
  statusMsg.hidden = true;
  try {
    const res = await fetch("/api/refresh", { method: "POST" });
    if (!res.ok) throw new Error(await res.text());
    const info = await res.json();
    await loadMetricsAndTeams(true);
    await runPredict();
    await loadFixtures();
    statusMsg.textContent = `Refreshed: ${info.football_data_matches} matches (${info.active_teams} active clubs, latest match ${info.latest_match_date}).`;
    statusMsg.hidden = false;
  } catch (err) {
    statusMsg.textContent = `Refresh failed: ${err.message}`;
    statusMsg.hidden = false;
  } finally {
    refreshBtn.disabled = false;
    refreshBtn.textContent = "Refresh 2026-27";
  }
});

function applyUrlPrediction() {
  const q = new URLSearchParams(window.location.search);
  const home = q.get("home");
  const away = q.get("away");
  const has = (sel, v) => v && [...sel.options].some((o) => o.value === v);
  if (has(homeSelect, home)) homeSelect.value = home;
  if (has(awaySelect, away)) awaySelect.value = away;
  predictionDate = q.get("date") || "";
  if (q.has("odd_h")) oddHInput.value = q.get("odd_h");
  if (q.has("odd_d")) oddDInput.value = q.get("odd_d");
  if (q.has("odd_a")) oddAInput.value = q.get("odd_a");
}

(async () => {
  try {
    await loadMetricsAndTeams(false);
  } catch (err) {
    statusMsg.textContent = `Failed to load teams/metrics: ${err.message}`;
    statusMsg.hidden = false;
    return;
  }
  applyUrlPrediction();
  await runPredict();
  loadFixtures();
})();
