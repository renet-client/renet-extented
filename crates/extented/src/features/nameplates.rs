//! Nameplate ping indicator formatting and signal-bar calculation.

pub const NAMEPLATE_PING_POS_LEFT: i32 = 0;
pub const NAMEPLATE_PING_POS_RIGHT: i32 = 1;

pub const NAMEPLATE_PING_STYLE_CIRCLE: i32 = 0;
pub const NAMEPLATE_PING_STYLE_NUMBERS: i32 = 1;
pub const NAMEPLATE_PING_STYLE_SIGNAL: i32 = 2;

pub const NAMEPLATE_PING_SIGNAL_BARS: usize = 4;

/// Formats latency for the numeric nameplate ping style (`{ping}ms`).
pub fn format_nameplate_ping_ms(ping: i32) -> String {
    format!("{}ms", ping.max(0))
}

/// Maps latency in milliseconds to active signal bars (`0..=4`).
pub fn nameplate_ping_signal_bars(ping: i32) -> usize {
    if ping < 0 {
        0
    } else if ping <= 50 {
        4
    } else if ping <= 100 {
        3
    } else if ping <= 180 {
        2
    } else {
        1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ping_ms_formats_non_negative() {
        assert_eq!(format_nameplate_ping_ms(0), "0ms");
        assert_eq!(format_nameplate_ping_ms(42), "42ms");
        assert_eq!(format_nameplate_ping_ms(-5), "0ms");
    }

    #[test]
    fn signal_bars_map_latency_thresholds() {
        assert_eq!(nameplate_ping_signal_bars(-1), 0);
        assert_eq!(nameplate_ping_signal_bars(0), 4);
        assert_eq!(nameplate_ping_signal_bars(50), 4);
        assert_eq!(nameplate_ping_signal_bars(51), 3);
        assert_eq!(nameplate_ping_signal_bars(100), 3);
        assert_eq!(nameplate_ping_signal_bars(101), 2);
        assert_eq!(nameplate_ping_signal_bars(180), 2);
        assert_eq!(nameplate_ping_signal_bars(181), 1);
    }
}
