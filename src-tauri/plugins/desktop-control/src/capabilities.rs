use crate::station::Station;

pub const AGENT_DESKTOP: &str = "agent-desktop";
pub const BROWSER_STATION: &str = "browser-station";
pub const DESKTOP_STATION: &str = "desktop-station";
pub const SHELL: &str = "shell";

pub fn announced(station: Option<&Station>) -> Vec<&'static str> {
    let mut runs = vec![AGENT_DESKTOP];
    if cfg!(unix) {
        runs.push(SHELL);
    }
    if station.is_some_and(Station::is_runnable) {
        runs.extend([BROWSER_STATION, DESKTOP_STATION]);
    }
    runs
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_computer_without_the_browser_station_still_runs_the_desktop_and_its_shell() {
        let runs = announced(None);

        assert!(runs.contains(&AGENT_DESKTOP));
        assert_eq!(runs.contains(&SHELL), cfg!(unix));
        assert!(!runs.contains(&BROWSER_STATION));
        assert!(!runs.contains(&DESKTOP_STATION));
    }
}
