//! Shared operator and service colours for markers, route lines and badges.
pub const LOCAL: &str = "#ffae00";
pub const EXPRESS: &str = "#c92b38";
pub const EMBER: &str = "#007f78";
pub const WALK: &str = "#526b80";
pub const STALE: &str = "#68727c";
pub const DARK_TEXT: &str = "#172c42";
pub const LIGHT_TEXT: &str = "#ffffff";
pub const AMBER_OUTLINE: &str = "#805000";
pub const FLIXBUS: &str = "#a9e83b";
pub const LOTHIAN: &str = "#8b1828";
pub const FIRST_BUS: &str = "#7838aa";
pub const CITYLINK: &str = "#87cefa";
pub const HIGHLAND: &str = "#ffffff";

pub fn service_colour(line: &str) -> &'static str {
    let line = line.trim();
    if line.starts_with(['E', 'e']) {
        return EMBER;
    }
    match line.bytes().take_while(u8::is_ascii_digit).count() {
        1 | 2 => LOCAL,
        _ => EXPRESS,
    }
}
pub fn operator_colour(operator: &str, line: &str) -> &'static str {
    match operator {
        "Highland Council" => HIGHLAND,
        "Scottish Citylink" => CITYLINK,
        "First Bus" => FIRST_BUS,
        "FlixBus" => FLIXBUS,
        "Lothian Buses" => LOTHIAN,
        _ => service_colour(line),
    }
}
pub fn operator_foreground(operator: &str, line: &str) -> &'static str {
    match operator {
        "Highland Council" | "Scottish Citylink" | "FlixBus" => DARK_TEXT,
        "First Bus" | "Lothian Buses" => LIGHT_TEXT,
        _ => service_foreground(line),
    }
}

pub fn service_foreground(line: &str) -> &'static str {
    if service_colour(line) == LOCAL {
        DARK_TEXT
    } else {
        LIGHT_TEXT
    }
}
