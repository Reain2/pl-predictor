const homeSelect = document.getElementById("home-select");
const awaySelect = document.getElementById("away-select");
const swapBtn = document.getElementById("swap-btn");
const predictBtn = document.getElementById("predict-btn");
const errorMsg = document.getElementById("error-msg");
const resultsEl = document.getElementById("results");
const teamCardsEl = document.getElementById("team-cards");
const modelBarsEl = document.getElementById("model-bars");
const metricsBody = document.getElementById("metrics-body");

async function init() {
  const [teamsRes, metricsRes] = await Promise.all([
    fetch("/api/teams"),
    fetch("/api/metrics"),
  ]);
  const teams = await teamsRes.json();
  const metrics = await metricsRes.json();

  teams.forEach((t) => {
    homeSelect.add(new Option(t, t));
    awaySelect.add(new Option(t, t));
  });

  if (teams.includes("Arsenal")) homeSelect.value = "Arsenal";
  if (teams.includes("Chelsea")) awaySelect.value = "Chelsea";

  metricsBody.innerHTML = metrics
    .map(
      (m) => `<tr>
        <td><strong>${m.model_name}</strong></td>
        <td><code>${m.dataset}</code></td>
        <td>${m.matches_evaluated}</td>
        <td>${m.log_loss.toFixed(4)}</td>
        <td>${m.brier_score.toFixed(4)}</td>
        <td>${m.ece.toFixed(4)}</td>
        <td>${m.accuracy.toFixed(2)}%</td>
      </tr>`
    )
    .join("");

  await runPredict();
}

function renderTeamCard(label, team) {
  const pills = team.recent_form
    .map((r) => `<span class="pill ${r}">${r}</span>`)
    .join("");
  const shots = team.avg_shots != null ? `${team.avg_shots} (${team.avg_sot} SoT)` : "N/A";
  const lastDate = team.last_match_date || "N/A";
  return `<div class="card">
    <h2>${label}: ${team.name}</h2>
    <div class="team-stat-row"><span>Elo / Last Match</span><strong>${team.elo} (${lastDate})</strong></div>
    <div class="team-stat-row"><span>Goals For / Against (L5)</span><strong>${team.avg_goals_for} / ${team.avg_goals_against}</strong></div>
    <div class="team-stat-row"><span>Avg Shots (L5)</span><strong>${shots}</strong></div>
    <div class="form-pills">${pills}</div>
  </div>`;
}

function pct(v) {
  return `${(v * 100).toFixed(1)}%`;
}

async function runPredict() {
  errorMsg.hidden = true;
  const home = homeSelect.value;
  const away = awaySelect.value;
  const res = await fetch(`/api/predict?home=${encodeURIComponent(home)}&away=${encodeURIComponent(away)}`);
  if (!res.ok) {
    errorMsg.textContent = await res.text();
    errorMsg.hidden = false;
    resultsEl.hidden = true;
    return;
  }
  const data = await res.json();
  teamCardsEl.innerHTML =
    renderTeamCard("Home", data.home_team) + renderTeamCard("Away", data.away_team);

  const xgEl = document.getElementById("xg-summary");
  const topScores = data.top_scorelines.map((s) => `${s.score} (${pct(s.prob)})`).join(", ");
  xgEl.textContent = `Expected Goals (Dixon-Coles): ${data.home_team.name} ${data.expected_goals[0]} – ${data.expected_goals[1]} ${data.away_team.name} | Top scorelines: ${topScores}`;

  const expEl = document.getElementById("explanation-box");
  const listHtml = (title, items) =>
    `<div style="margin-bottom:0.6rem"><strong>${title}</strong><ul>${items.map((i) => `<li style="margin-left:1.2rem">${i}</li>`).join("")}</ul></div>`;
  expEl.innerHTML =
    listHtml(`${data.home_team.name} (Home) Drivers`, data.explanation.home_reasons) +
    listHtml("Draw Drivers", data.explanation.draw_reasons) +
    listHtml(`${data.away_team.name} (Away) Drivers`, data.explanation.away_reasons);

  modelBarsEl.innerHTML = data.models
    .map((m) => {
      const h = (m.probs.home * 100).toFixed(1);
      const d = (m.probs.draw * 100).toFixed(1);
      const a = (m.probs.away * 100).toFixed(1);
      return `<div>
        <div class="model-item-head">
          <strong>${m.model_name}</strong>
          <span class="ds">${m.dataset}</span>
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
init();
