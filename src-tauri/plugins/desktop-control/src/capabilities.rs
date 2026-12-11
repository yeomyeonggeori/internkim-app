use crate::station::Station;

pub const AGENT_DESKTOP: &str = "agent-desktop";
pub const BROWSER_STATION: &str = "browser-station";

pub fn announced(station: Option<&Station>) -> Vec<&'static str> {
    if station.is_some_and(Station::is_runnable) {
        return vec![AGENT_DESKTOP, BROWSER_STATION];
    }
    vec![AGENT_DESKTOP]
}
