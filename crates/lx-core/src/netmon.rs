//! The bookkeeping of ShareX's Network monitor (ShareX.Tools/Tools/NetworkMonitor/
//! NetworkMonitorViewModel.cs): latency samples kept for a day, connection changes, the summary
//! texts and the chart's scale. Probing is the platform's; this is the pure part.

/// NetworkMonitorSample: when, whether a target answered, and how fast (ms).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sample {
    pub at_ms: i64,
    pub success: bool,
    pub latency: Option<f64>,
}

/// NetworkMonitorEvent: the connection came up (true) or went down.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Event {
    pub at_ms: i64,
    pub connected: bool,
}

pub const MAX_EVENTS: usize = 1000;
pub const MAX_SAMPLE_AGE_MS: i64 = 24 * 3600 * 1000;

#[derive(Default, Debug)]
pub struct Monitor {
    pub samples: Vec<Sample>,
    /// Newest first.
    pub events: Vec<Event>,
    /// Unknown until the first probe settles.
    pub connected: Option<bool>,
}

/// A failed probe is tried again after a second unless the connection is already down
/// (ProbeOnceAsync's DisconnectConfirmationDelay).
pub fn needs_confirmation(success: bool, connected: Option<bool>) -> bool {
    !success && connected != Some(false)
}

/// .NET's "0" format: rounded half away from zero.
fn round0(v: f64) -> f64 {
    v.round()
}

/// "{0:0} ms".
pub fn ms_text(v: f64) -> String {
    format!("{} ms", round0(v) as i64)
}

/// "{0:0.0}%".
pub fn percent_text(v: f64) -> String {
    format!("{:.1}%", (v * 10.0).round() / 10.0)
}

impl Monitor {
    /// RunProbeAsync: every probe is a sample; samples older than a day go.
    pub fn add_sample(&mut self, s: Sample) {
        self.samples.push(s);
        let cutoff = s.at_ms - MAX_SAMPLE_AGE_MS;
        let old = self.samples.iter().take_while(|x| x.at_ms < cutoff).count();
        self.samples.drain(..old);
    }

    /// UpdateConnectionStateAsync: a change of state becomes an event (newest first, at most
    /// 1000 kept). Returns the event to write to the log.
    pub fn settle(&mut self, success: bool, at_ms: i64) -> Option<Event> {
        if self.connected == Some(success) {
            return None;
        }
        self.connected = Some(success);
        let e = Event { at_ms, connected: success };
        self.events.insert(0, e);
        self.events.truncate(MAX_EVENTS);
        Some(e)
    }

    /// The samples within the range (`None`: the whole session).
    pub fn visible(&self, range_ms: Option<i64>, now_ms: i64) -> Vec<Sample> {
        match range_ms {
            None => self.samples.clone(),
            Some(r) => self.samples.iter().copied().filter(|s| s.at_ms >= now_ms - r).collect(),
        }
    }

    pub fn disconnects(&self) -> usize {
        self.events.iter().filter(|e| !e.connected).count()
    }
}

/// Average latency of the answered samples, or "—".
pub fn average_text(visible: &[Sample]) -> String {
    let ok: Vec<f64> = visible.iter().filter(|s| s.success).filter_map(|s| s.latency).collect();
    if ok.is_empty() { "\u{2014}".into() } else { ms_text(ok.iter().sum::<f64>() / ok.len() as f64) }
}

/// Share of answered samples, or "—".
pub fn availability_text(visible: &[Sample]) -> String {
    if visible.is_empty() {
        return "\u{2014}".into();
    }
    percent_text(visible.iter().filter(|s| s.success).count() as f64 * 100.0 / visible.len() as f64)
}

/// The chart's top latency: the highest answered latency rounded up to 25, at least 50
/// (NetworkMonitorChart.Render).
pub fn chart_max(visible: &[Sample]) -> f64 {
    let m = visible.iter().filter(|s| s.success).filter_map(|s| s.latency).fold(0.0, f64::max);
    (m / 25.0).ceil().mul_add(25.0, 0.0).max(50.0)
}

/// The chart's time span: the range back from now, or the session from its first sample (a
/// minute back when there is none); under a second it becomes the last minute.
pub fn chart_span(range_ms: Option<i64>, first_ms: Option<i64>, now_ms: i64) -> (i64, i64) {
    let mut start = match range_ms {
        Some(r) => now_ms - r,
        None => first_ms.unwrap_or(now_ms - 60_000),
    };
    if now_ms - start < 1000 {
        start = now_ms - 60_000;
    }
    (start, now_ms)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(at: i64, ok: bool, ms: f64) -> Sample {
        Sample { at_ms: at, success: ok, latency: ok.then_some(ms) }
    }

    #[test]
    fn states_change_once_and_log_events() {
        let mut m = Monitor::default();
        assert!(needs_confirmation(false, None) && needs_confirmation(false, Some(true)) && !needs_confirmation(false, Some(false)));
        assert_eq!(m.settle(true, 1), Some(Event { at_ms: 1, connected: true }));
        assert_eq!(m.settle(true, 2), None);
        assert_eq!(m.settle(false, 3), Some(Event { at_ms: 3, connected: false }));
        assert_eq!(m.events[0].at_ms, 3, "newest first");
        assert_eq!(m.disconnects(), 1);
        for i in 0..2000 {
            m.settle(i % 2 == 0, 10 + i);
        }
        assert_eq!(m.events.len(), MAX_EVENTS);
    }

    #[test]
    fn samples_summaries_and_scale() {
        let mut m = Monitor::default();
        m.add_sample(s(0, true, 10.0));
        m.add_sample(s(1000, false, 0.0));
        m.add_sample(s(2000, true, 21.0));
        let v = m.visible(None, 2000);
        assert_eq!(average_text(&v), "16 ms");
        assert_eq!(availability_text(&v), "66.7%");
        assert_eq!(chart_max(&v), 50.0);
        assert_eq!(chart_max(&[s(0, true, 51.0)]), 75.0);
        assert_eq!(m.visible(Some(1500), 2000).len(), 2);
        assert_eq!(average_text(&[]), "\u{2014}");
        assert_eq!(ms_text(12.5), "13 ms");
        // A day later the first samples go.
        m.add_sample(s(MAX_SAMPLE_AGE_MS + 1500, true, 5.0));
        assert_eq!(m.samples.len(), 2);
        assert_eq!(chart_span(None, Some(5000), 5500), (5500 - 60_000, 5500));
        assert_eq!(chart_span(Some(300_000), None, 1_000_000), (700_000, 1_000_000));
    }
}
