//! Shared operator colours for map markers, route lines and itinerary badges.
pub const STAGECOACH: &str = "#195aab";
pub const EMBER: &str = "#08783f";
pub const WALK: &str = "#526b80";
pub const STALE: &str = "#68727c";

pub fn service_colour(line: &str) -> &'static str {
    if line.trim().starts_with(['E', 'e']) {
        EMBER
    } else {
        STAGECOACH
    }
}
