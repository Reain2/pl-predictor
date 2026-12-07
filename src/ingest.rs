use crate::teams::normalize_team;
use crate::types::{Fixture, MatchRecord, Probs};
use chrono::{Duration, NaiveDate, Utc};
use std::collections::HashSet;
use std::fs;
use std::path::Path;
use std::time::Duration as HttpDuration;

const SEASONS: &[(&str, &str)] = &[
    ("2015-16", "1516"),
    ("2016-17", "1617"),
    ("2017-18", "1718"),
    ("2018-19", "1819"),
    ("2019-20", "1920"),
    ("2020-21", "2021"),
    ("2021-22", "2122"),
    ("2022-23", "2223"),
    ("2023-24", "2324"),
    ("2024-25", "2425"),
    ("2025-26", "2526"),
    ("2026-27", "2627"),
];

fn needs_refresh(path: &Path, is_current_season: bool) -> bool {
    if !path.exists() {
        return true;
    }
    if !is_current_season {
        return false;
    }
    match fs::metadata(path).and_then(|m| m.modified()) {
        Ok(mtime) => mtime.elapsed().map(|d| d.as_secs() > 6 * 3600).unwrap_or(true),
        Err(_) => true,
    }
}

fn http_client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .user_agent("pl-predictor/0.1")
        .timeout(HttpDuration::from_secs(10))
        .connect_timeout(HttpDuration::from_secs(5))
        .build()
        .map_err(|e| e.to_string())
}

/// Write via a sibling temp file + rename so a crash mid-write cannot corrupt the cache.
fn write_atomic(path: &Path, text: &str) -> std::io::Result<()> {
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, text)?;
    fs::rename(&tmp, path)
}

async fn fetch_espn_body(client: &reqwest::Client, day: NaiveDate) -> Option<String> {
    let ymd = day.format("%Y%m%d");
    let url = format!(
        "https://site.api.espn.com/apis/site/v2/sports/soccer/eng.1/scoreboard?dates={ymd}"
    );
    let resp = client.get(&url).send().await.ok()?;
    if !resp.status().is_success() {
        return None;
    }
    resp.text().await.ok()
}

pub async fn load_datasets(
    data_dir: &Path,
    force_refresh: bool,
) -> Result<(Vec<MatchRecord>, Vec<MatchRecord>), String> {
    let of_dir = data_dir.join("openfootball");
    let fd_dir = data_dir.join("football_data");
    fs::create_dir_all(&of_dir).map_err(|e| e.to_string())?;
    fs::create_dir_all(&fd_dir).map_err(|e| e.to_string())?;

    let client = http_client()?;

    let mut of_matches = Vec::new();
    let mut fd_matches = Vec::new();

    for (idx, (of_season, fd_code)) in SEASONS.iter().enumerate() {
        let is_current = idx + 1 == SEASONS.len();

        // 1. openfootball/england
        let of_path = of_dir.join(format!("{of_season}.txt"));
        if (force_refresh && is_current) || needs_refresh(&of_path, is_current) {
            let url = format!(
                "https://raw.githubusercontent.com/openfootball/england/master/{of_season}/1-premierleague.txt"
            );
            if let Ok(resp) = client.get(&url).send().await {
                if resp.status().is_success() {
                    if let Ok(text) = resp.text().await {
                        let _ = write_atomic(&of_path, &text);
                    }
                }
            }
        }
        if of_path.exists() {
            let text = fs::read_to_string(&of_path).map_err(|e| e.to_string())?;
            of_matches.extend(parse_openfootball(of_season, &text));
        }

        // 2. football-data.co.uk
        let fd_path = fd_dir.join(format!("{fd_code}.csv"));
        if (force_refresh && is_current) || needs_refresh(&fd_path, is_current) {
            let url = format!("https://www.football-data.co.uk/mmz4281/{fd_code}/E0.csv");
            if let Ok(resp) = client.get(&url).send().await {
                if resp.status().is_success() {
                    if let Ok(text) = resp.text().await {
                        if text.contains("HomeTeam") {
                            let _ = write_atomic(&fd_path, &text);
                        }
                    }
                }
            }
        }
        if fd_path.exists() {
            let text = fs::read_to_string(&fd_path).map_err(|e| e.to_string())?;
            fd_matches.extend(parse_football_data(of_season, &text));
        }
    }

    of_matches.sort_by_key(|m| m.date);
    fd_matches.sort_by_key(|m| m.date);

    // 3. Gap-fill recent completed matches newer than football-data.co.uk via ESPN public scoreboard
    let current_season = SEASONS.last().map(|s| s.0).unwrap_or("2026-27");
    if let Some(max_fd_date) = fd_matches.last().map(|m| m.date) {
        let espn_cache = data_dir.join("espn_recent.json");
        // Start one day early so same-day matches missing from football-data are filled too.
        let espn_matches = load_espn_gap(
            &client,
            &espn_cache,
            current_season,
            max_fd_date - Duration::days(1),
            force_refresh,
        )
        .await;
        let existing: HashSet<(NaiveDate, String, String)> = fd_matches
            .iter()
            .map(|m| (m.date, m.home_team.clone(), m.away_team.clone()))
            .collect();
        let mut added = 0usize;
        for m in espn_matches {
            if m.date >= max_fd_date
                && !existing.contains(&(m.date, m.home_team.clone(), m.away_team.clone()))
            {
                fd_matches.push(m);
                added += 1;
            }
        }
        if added > 0 {
            fd_matches.sort_by_key(|m| m.date);
            println!("Appended {added} live completed matches from ESPN scoreboard.");
        }
    }

    Ok((of_matches, fd_matches))
}

async fn load_espn_gap(
    client: &reqwest::Client,
    cache_path: &Path,
    season: &str,
    after_date: NaiveDate,
    force_refresh: bool,
) -> Vec<MatchRecord> {
    if !force_refresh && !needs_refresh(cache_path, true) {
        if let Ok(text) = fs::read_to_string(cache_path) {
            if let Ok(cached) = serde_json::from_str::<Vec<MatchRecord>>(&text) {
                return cached;
            }
        }
    }

    let today = Utc::now().date_naive();
    if today <= after_date {
        return Vec::new();
    }

    let mut out = Vec::new();
    let start = after_date + Duration::days(1);
    let max_days = 45;
    let mut handles = Vec::new();
    let total_days = (today - start).num_days().max(0) + 1;
    // Long lags: fetch the newest `max_days` window rather than the oldest days.
    let first_offset = total_days.saturating_sub(max_days);
    for offset in first_offset..total_days {
        let day = start + Duration::days(offset);
        let client = client.clone();
        let season = season.to_string();
        handles.push(tokio::spawn(async move {
            fetch_espn_body(&client, day)
                .await
                .map(|text| parse_espn_scoreboard(&season, &text))
                .unwrap_or_default()
        }));
    }
    for handle in handles {
        if let Ok(mut day_matches) = handle.await {
            out.append(&mut day_matches);
        }
    }

    if let Ok(json) = serde_json::to_string(&out) {
        let _ = write_atomic(cache_path, &json);
    }
    out
}

pub fn parse_espn_scoreboard(season: &str, body: &str) -> Vec<MatchRecord> {
    let Ok(val) = serde_json::from_str::<serde_json::Value>(body) else {
        return Vec::new();
    };
    let Some(events) = val.get("events").and_then(|v| v.as_array()) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for ev in events {
        let completed = ev
            .pointer("/status/type/completed")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        if !completed {
            continue;
        }
        let Some(date_str) = ev.get("date").and_then(|v| v.as_str()) else {
            continue;
        };
        let Some(date) = date_str
            .get(..10)
            .and_then(|s| NaiveDate::parse_from_str(s, "%Y-%m-%d").ok())
        else {
            continue;
        };
        let Some(comps) = ev
            .pointer("/competitions/0/competitors")
            .and_then(|v| v.as_array())
        else {
            continue;
        };
        let (mut home, mut away, mut hg, mut ag) = (None, None, None, None);
        for c in comps {
            let side = c.get("homeAway").and_then(|v| v.as_str()).unwrap_or("");
            let name = c.pointer("/team/displayName").and_then(|v| v.as_str());
            let score = c
                .get("score")
                .and_then(|v| v.as_str())
                .and_then(|s| s.parse::<u8>().ok());
            if side == "home" {
                home = name.map(normalize_team);
                hg = score;
            } else if side == "away" {
                away = name.map(normalize_team);
                ag = score;
            }
        }
        if let (Some(home_team), Some(away_team), Some(home_goals), Some(away_goals)) =
            (home, away, hg, ag)
        {
            out.push(MatchRecord {
                season: season.to_string(),
                date,
                home_team,
                away_team,
                home_goals,
                away_goals,
                home_shots: None,
                away_shots: None,
                home_sot: None,
                away_sot: None,
                home_corners: None,
                away_corners: None,
                home_xg: None,
                away_xg: None,
                market_probs: None,
            });
        }
    }
    out
}

/// Upcoming (non-completed) fixtures from one ESPN scoreboard payload.
pub fn parse_espn_fixtures(body: &str) -> Vec<Fixture> {
    let Ok(val) = serde_json::from_str::<serde_json::Value>(body) else {
        return Vec::new();
    };
    let Some(events) = val.get("events").and_then(|v| v.as_array()) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for ev in events {
        let completed = ev
            .pointer("/status/type/completed")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        if completed {
            continue;
        }
        let Some(date) = ev.get("date").and_then(|v| v.as_str()) else {
            continue;
        };
        let Some(comps) = ev
            .pointer("/competitions/0/competitors")
            .and_then(|v| v.as_array())
        else {
            continue;
        };
        let (mut home, mut away) = (None, None);
        for c in comps {
            let side = c.get("homeAway").and_then(|v| v.as_str()).unwrap_or("");
            let name = c.pointer("/team/displayName").and_then(|v| v.as_str());
            if side == "home" {
                home = name.map(normalize_team);
            } else if side == "away" {
                away = name.map(normalize_team);
            }
        }
        if let (Some(home_team), Some(away_team)) = (home, away) {
            let status = ev
                .pointer("/status/type/state")
                .and_then(|v| v.as_str())
                .unwrap_or("pre")
                .to_string();
            out.push(Fixture {
                date: date.to_string(),
                home_team,
                away_team,
                status,
            });
        }
    }
    out
}

/// Fetch the next 8 days of ESPN PL fixtures (today..+7). Best-effort: failures yield fewer/empty.
pub async fn load_upcoming_fixtures() -> Vec<Fixture> {
    let Ok(client) = http_client() else {
        return Vec::new();
    };
    let today = Utc::now().date_naive();
    let mut out = Vec::new();
    let mut handles = Vec::new();
    for offset in 0..=7 {
        let day = today + Duration::days(offset);
        let client = client.clone();
        handles.push(tokio::spawn(async move {
            fetch_espn_body(&client, day)
                .await
                .map(|text| parse_espn_fixtures(&text))
                .unwrap_or_default()
        }));
    }
    for handle in handles {
        if let Ok(mut day_fixtures) = handle.await {
            out.append(&mut day_fixtures);
        }
    }
    out.sort_by(|a, b| a.date.cmp(&b.date));
    out
}

fn month_num(m: &str) -> Option<u32> {
    match m {
        "Jan" => Some(1),
        "Feb" => Some(2),
        "Mar" => Some(3),
        "Apr" => Some(4),
        "May" => Some(5),
        "Jun" => Some(6),
        "Jul" => Some(7),
        "Aug" => Some(8),
        "Sep" => Some(9),
        "Oct" => Some(10),
        "Nov" => Some(11),
        "Dec" => Some(12),
        _ => None,
    }
}

fn parse_date_header(line: &str, start_year: i32, end_year: i32, passed_new_year: &mut bool) -> Option<NaiveDate> {
    let trimmed = line.trim();
    let parts: Vec<&str> = trimmed.split_whitespace().collect();
    if parts.len() < 3 || parts.len() > 4 {
        return None;
    }
    let day_names = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
    if !day_names.contains(&parts[0]) {
        return None;
    }
    let month = month_num(parts[1])?;
    let day: u32 = parts[2].parse().ok()?;
    let year = if parts.len() == 4 {
        let y: i32 = parts[3].parse().ok()?;
        if y > start_year {
            *passed_new_year = true;
        }
        y
    } else {
        if month <= 6 {
            *passed_new_year = true;
        }
        if *passed_new_year {
            end_year
        } else {
            start_year
        }
    };
    NaiveDate::from_ymd_opt(year, month, day)
}

fn strip_leading_time(s: &str) -> &str {
    let trimmed = s.trim();
    if trimmed.len() >= 5 && trimmed.as_bytes()[2] == b':' {
        if trimmed[..2].bytes().all(|b| b.is_ascii_digit())
            && trimmed[3..5].bytes().all(|b| b.is_ascii_digit())
        {
            return trimmed[5..].trim();
        }
    }
    trimmed
}

fn parse_score_token(tok: &str) -> Option<(u8, u8)> {
    let (h, a) = tok.split_once('-')?;
    let hg: u8 = h.parse().ok()?;
    let ag: u8 = a.parse().ok()?;
    Some((hg, ag))
}

pub fn parse_openfootball(season: &str, content: &str) -> Vec<MatchRecord> {
    let start_year: i32 = season[..4].parse().unwrap_or(2024);
    let end_year = start_year + 1;
    let mut passed_new_year = false;
    let mut current_date: Option<NaiveDate> = None;
    let mut out = Vec::new();

    for raw_line in content.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with('=') || line.starts_with('▪') {
            continue;
        }
        if let Some(d) = parse_date_header(line, start_year, end_year, &mut passed_new_year) {
            current_date = Some(d);
            continue;
        }
        let Some(date) = current_date else {
            continue;
        };

        let body = strip_leading_time(line);
        // Remove optional halftime parenthetical like `(1-0)`
        let body_no_ht = if let Some(idx) = body.find('(') {
            let before = body[..idx].trim_end();
            let after = body[idx..].find(')').map(|end| body[idx + end + 1..].trim_start()).unwrap_or("");
            if after.is_empty() {
                before.to_string()
            } else {
                format!("{before}  {after}")
            }
        } else {
            body.to_string()
        };

        // Format 2: `Home Team   v Away Team   1-0`
        if let Some((left, right)) = body_no_ht.split_once(" v ") {
            let home_raw = left.trim();
            let tokens: Vec<&str> = right.split_whitespace().collect();
            if let Some((&last, rest)) = tokens.split_last() {
                if let Some((hg, ag)) = parse_score_token(last) {
                    let away_raw = rest.join(" ");
                    if !home_raw.is_empty() && !away_raw.is_empty() {
                        out.push(MatchRecord {
                            season: season.to_string(),
                            date,
                            home_team: normalize_team(home_raw),
                            away_team: normalize_team(&away_raw),
                            home_goals: hg,
                            away_goals: ag,
                            home_shots: None,
                            away_shots: None,
                            home_sot: None,
                            away_sot: None,
                            home_corners: None,
                            away_corners: None,
                            home_xg: None,
                            away_xg: None,
                            market_probs: None,
                        });
                    }
                }
            }
            continue;
        }

        // Format 1: `Home Team   1-0   Away Team`
        let tokens: Vec<&str> = body_no_ht.split_whitespace().collect();
        if let Some(score_pos) = tokens.iter().position(|t| parse_score_token(t).is_some()) {
            if score_pos > 0 && score_pos + 1 < tokens.len() {
                let (hg, ag) = parse_score_token(tokens[score_pos]).unwrap();
                let home_raw = tokens[..score_pos].join(" ");
                let away_raw = tokens[score_pos + 1..].join(" ");
                out.push(MatchRecord {
                    season: season.to_string(),
                    date,
                    home_team: normalize_team(&home_raw),
                    away_team: normalize_team(&away_raw),
                    home_goals: hg,
                    away_goals: ag,
                    home_shots: None,
                    away_shots: None,
                    home_sot: None,
                    away_sot: None,
                    home_corners: None,
                    away_corners: None,
                    home_xg: None,
                    away_xg: None,
                    market_probs: None,
                });
            }
        }
    }

    out
}

pub fn parse_football_data(season: &str, content: &str) -> Vec<MatchRecord> {
    let cleaned = content.trim_start_matches('\u{feff}');
    let mut rdr = csv::ReaderBuilder::new()
        .flexible(true)
        .from_reader(cleaned.as_bytes());

    let headers = match rdr.headers() {
        Ok(h) => h.clone(),
        Err(_) => return Vec::new(),
    };

    let idx = |name: &str| headers.iter().position(|h| h.trim() == name);
    let (Some(i_date), Some(i_home), Some(i_away), Some(i_hg), Some(i_ag)) = (
        idx("Date"),
        idx("HomeTeam"),
        idx("AwayTeam"),
        idx("FTHG"),
        idx("FTAG"),
    ) else {
        return Vec::new();
    };

    let i_hs = idx("HS");
    let i_as = idx("AS");
    let i_hst = idx("HST");
    let i_ast = idx("AST");
    let i_hc = idx("HC");
    let i_ac = idx("AC");
    let i_hxg = idx("HxG");
    let i_axg = idx("AxG");
    let i_avgh = idx("AvgH").or_else(|| idx("BbAvH")).or_else(|| idx("B365H"));
    let i_avgd = idx("AvgD").or_else(|| idx("BbAvD")).or_else(|| idx("B365D"));
    let i_avga = idx("AvgA").or_else(|| idx("BbAvA")).or_else(|| idx("B365A"));

    let mut out = Vec::new();
    for rec in rdr.records().flatten() {
        let date_str = rec.get(i_date).unwrap_or("").trim();
        let date = NaiveDate::parse_from_str(date_str, "%d/%m/%Y")
            .or_else(|_| NaiveDate::parse_from_str(date_str, "%d/%m/%y"));
        let Ok(date) = date else { continue };

        let home_raw = rec.get(i_home).unwrap_or("").trim();
        let away_raw = rec.get(i_away).unwrap_or("").trim();
        let Ok(hg) = rec.get(i_hg).unwrap_or("").trim().parse::<u8>() else {
            continue;
        };
        let Ok(ag) = rec.get(i_ag).unwrap_or("").trim().parse::<u8>() else {
            continue;
        };

        let opt_f64 = |opt_i: Option<usize>| -> Option<f64> {
            // `parse::<f64>` accepts NaN/inf literals; keep poisoned values out of features.
            opt_i
                .and_then(|i| rec.get(i))
                .and_then(|s| s.trim().parse::<f64>().ok())
                .filter(|v| v.is_finite())
        };

        let market_probs = match (opt_f64(i_avgh), opt_f64(i_avgd), opt_f64(i_avga)) {
            (Some(oh), Some(od), Some(oa)) if oh > 1.0 && od > 1.0 && oa > 1.0 => {
                Some(Probs::normalized(1.0 / oh, 1.0 / od, 1.0 / oa))
            }
            _ => None,
        };

        out.push(MatchRecord {
            season: season.to_string(),
            date,
            home_team: normalize_team(home_raw),
            away_team: normalize_team(away_raw),
            home_goals: hg,
            away_goals: ag,
            home_shots: opt_f64(i_hs),
            away_shots: opt_f64(i_as),
            home_sot: opt_f64(i_hst),
            away_sot: opt_f64(i_ast),
            home_corners: opt_f64(i_hc),
            away_corners: opt_f64(i_ac),
            home_xg: opt_f64(i_hxg),
            away_xg: opt_f64(i_axg),
            market_probs,
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_old_and_new_openfootball_formats() {
        let old = "\
Sat Aug 8
  12:45  Manchester United        1-0 (1-0)  Tottenham Hotspur
  15:00  AFC Bournemouth          0-1 (0-0)  Aston Villa
";
        let m1 = parse_openfootball("2015-16", old);
        assert_eq!(m1.len(), 2);
        assert_eq!(m1[0].home_team, "Man United");
        assert_eq!(m1[0].away_team, "Tottenham");
        assert_eq!(m1[0].home_goals, 1);
        assert_eq!(m1[0].away_goals, 0);

        let new = "\
  Fri Aug 16 2024
    20:00  Manchester United FC    v Fulham FC                1-0 (0-0)
  Sat Aug 17
    15:00  Arsenal FC              v Wolverhampton Wanderers FC  2-0 (1-0)
";
        let m2 = parse_openfootball("2024-25", new);
        assert_eq!(m2.len(), 2);
        assert_eq!(m2[0].home_team, "Man United");
        assert_eq!(m2[0].away_team, "Fulham");
        assert_eq!(m2[1].home_team, "Arsenal");
        assert_eq!(m2[1].away_team, "Wolves");
    }

    #[test]
    fn parses_upcoming_espn_fixtures_only() {
        let body = r#"{"events":[
          {"date":"2026-12-12T15:00Z","status":{"type":{"completed":false,"state":"pre"}},"competitions":[{"competitors":[{"homeAway":"home","team":{"displayName":"Liverpool FC"}},{"homeAway":"away","team":{"displayName":"Leeds United"}}]}]},
          {"date":"2026-12-11T20:00Z","status":{"type":{"completed":true,"state":"post"}},"competitions":[{"competitors":[{"homeAway":"home","team":{"displayName":"Arsenal"}},{"homeAway":"away","team":{"displayName":"Chelsea"}}]}]}
        ]}"#;
        let f = parse_espn_fixtures(body);
        assert_eq!(f.len(), 1);
        assert_eq!(f[0].home_team, "Liverpool");
        assert_eq!(f[0].away_team, "Leeds");
        assert_eq!(f[0].status, "pre");
    }

    #[test]
    fn parses_espn_completed_and_rejects_nonfinite_stats() {
        let body = r#"{"events":[
          {"date":"2026-12-06T17:30Z","status":{"type":{"completed":true}},"competitions":[{"competitors":[{"homeAway":"home","team":{"displayName":"Arsenal FC"},"score":"2"},{"homeAway":"away","team":{"displayName":"Chelsea"},"score":"1"}]}]},
          {"date":"2026-12-12T15:00Z","status":{"type":{"completed":false}},"competitions":[{"competitors":[{"homeAway":"home","team":{"displayName":"Liverpool"}},{"homeAway":"away","team":{"displayName":"Leeds United"}}]}]}
        ]}"#;
        let m = parse_espn_scoreboard("2026-27", body);
        assert_eq!(m.len(), 1);
        assert_eq!((m[0].home_goals, m[0].away_goals), (2, 1));

        let csv = "Date,HomeTeam,AwayTeam,FTHG,FTAG,HS,HxG,AvgH,AvgD,AvgA\n\
                   16/08/2025,Arsenal,Chelsea,2,1,NaN,inf,1.85,3.60,4.20\n\
                   17/08/2025,Liverpool,Leeds,1,1,10,1.2,NaN,3.60,4.20";
        let fd = parse_football_data("2025-26", csv);
        assert_eq!(fd.len(), 2);
        assert!(fd[0].home_shots.is_none() && fd[0].home_xg.is_none());
        assert!(fd[0].market_probs.is_some());
        assert!(fd[1].market_probs.is_none());
    }
}
