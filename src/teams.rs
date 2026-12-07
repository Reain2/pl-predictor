/// Normalize team names across `openfootball/england` and `football-data.co.uk`.
pub fn normalize_team(raw: &str) -> String {
    let trimmed = raw.trim();
    match trimmed {
        "Arsenal" | "Arsenal FC" => "Arsenal",
        "Aston Villa" | "Aston Villa FC" => "Aston Villa",
        "Bournemouth" | "AFC Bournemouth" => "Bournemouth",
        "Brentford" | "Brentford FC" => "Brentford",
        "Brighton" | "Brighton & Hove Albion" | "Brighton & Hove Albion FC" => "Brighton",
        "Burnley" | "Burnley FC" => "Burnley",
        "Cardiff" | "Cardiff City" | "Cardiff City FC" => "Cardiff",
        "Chelsea" | "Chelsea FC" => "Chelsea",
        "Coventry" | "Coventry City" | "Coventry City FC" => "Coventry",
        "Crystal Palace" | "Crystal Palace FC" => "Crystal Palace",
        "Everton" | "Everton FC" => "Everton",
        "Fulham" | "Fulham FC" => "Fulham",
        "Huddersfield" | "Huddersfield Town" | "Huddersfield Town AFC" => "Huddersfield",
        "Hull" | "Hull City" | "Hull City AFC" => "Hull",
        "Ipswich" | "Ipswich Town" | "Ipswich Town FC" => "Ipswich",
        "Leeds" | "Leeds United" | "Leeds United FC" => "Leeds",
        "Leicester" | "Leicester City" | "Leicester City FC" => "Leicester",
        "Liverpool" | "Liverpool FC" => "Liverpool",
        "Luton" | "Luton Town" | "Luton Town FC" => "Luton",
        "Man City" | "Manchester City" | "Manchester City FC" => "Man City",
        "Man United" | "Man United FC" | "Manchester United" | "Manchester United FC" => "Man United",
        "Middlesbrough" | "Middlesbrough FC" => "Middlesbrough",
        "Newcastle" | "Newcastle United" | "Newcastle United FC" => "Newcastle",
        "Norwich" | "Norwich City" | "Norwich City FC" => "Norwich",
        "Nott'm Forest" | "Nottingham Forest" | "Nottingham Forest FC" => "Nottingham Forest",
        "Sheffield United" | "Sheffield Utd" | "Sheffield United FC" => "Sheffield United",
        "Southampton" | "Southampton FC" => "Southampton",
        "Stoke" | "Stoke City" | "Stoke City FC" => "Stoke",
        "Sunderland" | "Sunderland AFC" | "Sunderland FC" => "Sunderland",
        "Swansea" | "Swansea City" | "Swansea City AFC" => "Swansea",
        "Tottenham" | "Tottenham Hotspur" | "Tottenham Hotspur FC" => "Tottenham",
        "Watford" | "Watford FC" => "Watford",
        "West Brom" | "West Bromwich Albion" | "West Bromwich Albion FC" => "West Brom",
        "West Ham" | "West Ham United" | "West Ham United FC" => "West Ham",
        "Wolves" | "Wolverhampton Wanderers" | "Wolverhampton Wanderers FC" => "Wolves",
        other => other,
    }
    .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_known_aliases() {
        assert_eq!(normalize_team("Manchester United FC"), "Man United");
        assert_eq!(normalize_team("Man United"), "Man United");
        assert_eq!(normalize_team("Wolverhampton Wanderers FC"), "Wolves");
        assert_eq!(normalize_team("Nott'm Forest"), "Nottingham Forest");
        assert_eq!(normalize_team("Brighton & Hove Albion FC"), "Brighton");
    }
}
