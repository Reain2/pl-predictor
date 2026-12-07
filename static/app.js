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

let allMetrics = [];
let teamsData = { active: [], all: [] };

function pct(v) {
  return `${(v * 100).toFixed(1)}%`;
}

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
  teamsData = await teamsRes.json();
  allMetrics = await metricsRes.json();

  populateTeamSelects(preserveSelection);

  metricsBody.innerHTML = allMetrics
    .map((m, i) => {
      const cls = i === 0 || m.model_name.includes("Market") ? 'class="highlight-row"' : "";
      return `<tr ${cls}>
        <td><strong>${m.model_name}</strong></td>
        <td><code>${m.dataset}</code></td>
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
        <title>${b.bin_range} (n=${b.count}): Pred ${pct(b.avg_pred)} vs Actual ${pct(b.actual_freq)}</title>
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

  calChartEl.innerHTML = `<svg viewBox="0 0 ${W} ${H}" role="img" aria-label="Calibration reliability curve for ${metric.model_name}">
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
        <td><strong>${s.season}</strong></td>
        <td>${s.matches}</td>
        <td>${s.log_loss.toFixed(4)}</td>
        <td>${s.accuracy.toFixed(2)}%</td>
      </tr>`
    )
    .join("");
}

function renderTeamCard(label, team) {
  const pills = team.recent_form
    .map((r) => `<span class="pill ${r}">${r}</span>`)
    .join("");
  const shots = team.avg_shots != null ? `${team.avg_shots} (${team.avg_sot} SoT)` : "N/A";
  const lastDate = team.last_match_date || "N/A";
  const venueGoals = label === "Home" ? `${team.home_goals_for} (Home L5)` : `${team.away_goals_for} (Away L5)`;
  return `<div class="card">
    <h2>${label}: ${team.name}</h2>
    <div class="team-stat-row"><span>Elo Rating</span><strong>${team.elo}</strong></div>
    <div class="team-stat-row"><span>Last Match</span><strong>${lastDate}</strong></div>
    <div class="team-stat-row"><span>Goals For / Against (L5)</span><strong>${team.avg_goals_for} / ${team.avg_goals_against}</strong></div>
    <div class="team-stat-row"><span>Venue Scoring</span><strong>${venueGoals}</strong></div>
    <div class="team-stat-row"><span>Avg Shots (L5)</span><strong>${shots}</strong></div>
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
          return `<td class="heatmap-cell" style="background:${bg};color:${fg}" title="${homeName} ${i}-${j} ${awayName}">${pct(val)}</td>`;
        })
        .join("");
      return `<tr><th>${i}</th>${cells}</tr>`;
    })
    .join("");
  return `<table class="heatmap-table"><thead>${header}</thead><tbody>${rows}</tbody></table>`;
}

async function runPredict() {
  statusMsg.hidden = true;
  const home = homeSelect.value;
  const away = awaySelect.value;
  const params = new URLSearchParams({ home, away });
  if (oddHInput.value && oddDInput.value && oddAInput.value) {
    params.set("odd_h", oddHInput.value);
    params.set("odd_d", oddDInput.value);
    params.set("odd_a", oddAInput.value);
  }
  const res = await fetch(`/api/predict?${params.toString()}`);
  if (!res.ok) {
    statusMsg.textContent = await res.text();
    statusMsg.hidden = false;
    resultsEl.hidden = true;
    return;
  }
  const data = await res.json();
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
          <div class="kpi-label">${x.label}</div>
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
        <div class="kpi-label">${k.label}</div>
        <div class="kpi-val">${pct(k.val)}</div>
      </div>`
    )
    .join("");

  document.getElementById("top-scorelines").innerHTML =
    `<span class="meta">Most likely scorelines:</span>` +
    data.top_scorelines
      .map((s) => `<span class="chip">${s.score} (${pct(s.prob)})</span>`)
      .join("");

  teamCardsEl.innerHTML =
    renderTeamCard("Home", data.home_team) + renderTeamCard("Away", data.away_team);

  const expBox = (title, items) =>
    `<div class="exp-col"><h3>${title}</h3><ul>${items.map((i) => `<li>${i}</li>`).join("")}</ul></div>`;
  document.getElementById("explanation-grid").innerHTML =
    expBox(`${data.home_team.name} (Home)`, data.explanation.home_reasons) +
    expBox("Draw Likelihood", data.explanation.draw_reasons) +
    expBox(`${data.away_team.name} (Away)`, data.explanation.away_reasons);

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
          <span>${m.date} · ${m.home_team} vs ${m.away_team}</span>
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
          <strong>${m.model_name}</strong>
          <span class="meta">${m.dataset}</span>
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
  runPredict();
});

predictBtn.addEventListener("click", runPredict);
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

(async () => {
  await loadMetricsAndTeams(false);
  await runPredict();
})();
