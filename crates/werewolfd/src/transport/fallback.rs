//! Stage67 transport fallback and return
//! (`docs/STAGE67_TRANSPORT_FALLBACK_SURVEY.md`, decisions 1a–4a).
//!
//! A Fang opened with a transport list (`quic,tcp` or `tcp,quic`) gives each
//! direct provider a preferred path and one alternative. Every local
//! connection still goes through the Stage27 selection (`failover.rs`): an
//! attempt is abandoned only before its ACK verifies, so no application byte
//! is ever replayed. This module holds the per-provider memory (S67-D3a):
//!
//! - a `dial` failure of the preferred transport (no connection was made)
//!   opens a **skip window**: new connections go straight to the
//!   alternative for 30 s, doubling on each repeat up to 5 min;
//! - when the window ends, exactly one connection (the **probe**) tries the
//!   preferred transport again, while the others keep skipping it;
//! - any established session over the preferred transport closes the
//!   window and resets the doubling;
//! - a `handshake` failure (the peer was reached and refused) neither opens
//!   a window nor moves to the alternative: the refusal would be the same
//!   over the other transport, and retrying it would only look like probing.
//!
//! Nothing here sends anything on the wire. Each switch and each return is
//! logged once; a switch happens at most once per window (at least 30 s).
//!
//! Stage68 (`race.rs`) races the two transports' setup instead of trying
//! them one after the other; this module also counts those races and holds
//! the one slot for a preferred dial that outlives its connection (S68-D4a).

use std::sync::{Arc, Mutex};
use tokio::time::{Duration, Instant};

pub(crate) const FIRST_WINDOW: Duration = Duration::from_secs(30);
pub(crate) const MAX_WINDOW: Duration = Duration::from_secs(300);

/// What a connection does with the preferred transport.
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub(crate) enum Plan {
    /// Try the preferred transport, then the alternative.
    Preferred,
    /// The window has ended and this connection is the probe.
    Probe,
    /// Inside the window (or another connection is probing): alternative only.
    Skip,
}

/// How an attempt over the preferred transport ended before or at
/// establishment.
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub(crate) enum Outcome {
    Established,
    DialFailed,
    HandshakeFailed,
    /// The attempt ended for another reason (window end, cancellation).
    Abandoned,
}

#[derive(Debug, Default)]
struct State {
    /// Consecutive windows opened since the last preferred success.
    windows: u32,
    skip_until: Option<Instant>,
    probing: bool,
    last_switch: Option<(Instant, &'static str)>,
    sessions: [u64; 2],
    /// Stage68: connections where the alternative leg started, and which
    /// leg won each of them.
    races: u64,
    race_wins: [u64; 2],
    /// Stage68: a lost preferred dial is still running for this provider.
    background: bool,
}

/// One provider's preference between its two transports.
#[derive(Debug)]
pub(crate) struct Preference {
    label: String,
    order: [&'static str; 2],
    state: Mutex<State>,
}

impl Preference {
    pub(crate) fn new(label: &str, order: [&'static str; 2]) -> Self {
        Self {
            label: label.to_string(),
            order,
            state: Mutex::new(State::default()),
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, State> {
        self.state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// What a new connection does at `now`.
    pub(crate) fn plan(&self, now: Instant) -> Plan {
        let mut state = self.lock();
        match state.skip_until {
            None => Plan::Preferred,
            Some(until) if now < until || state.probing => Plan::Skip,
            Some(_) => {
                state.probing = true;
                Plan::Probe
            }
        }
    }

    /// The preferred attempt of a connection planned `plan` ended `outcome`.
    pub(crate) fn preferred_ended(&self, plan: Plan, outcome: Outcome, now: Instant) {
        let mut state = self.lock();
        if plan == Plan::Probe {
            state.probing = false;
        }
        match outcome {
            Outcome::Established | Outcome::HandshakeFailed => {
                // The peer answered over the preferred transport.
                if state.skip_until.take().is_some() {
                    state.last_switch = Some((now, self.order[0]));
                    eprintln!(
                        "🦷 {}: {} answers again; new connections use it",
                        self.label, self.order[0]
                    );
                }
                state.windows = 0;
            }
            Outcome::DialFailed => {
                // Only the first failure of a burst opens (or extends) a
                // window; concurrent failures inside it do not double it.
                if state.skip_until.is_some_and(|until| now < until) {
                    return;
                }
                let window = FIRST_WINDOW
                    .saturating_mul(1 << state.windows.min(4))
                    .min(MAX_WINDOW);
                state.windows = state.windows.saturating_add(1);
                state.skip_until = Some(now + window);
                if state.last_switch.map(|(_, to)| to) != Some(self.order[1]) {
                    state.last_switch = Some((now, self.order[1]));
                }
                eprintln!(
                    "🦷 {}: {} unreachable (dial); new connections use {} for {} s",
                    self.label,
                    self.order[0],
                    self.order[1],
                    window.as_secs()
                );
            }
            Outcome::Abandoned => {}
        }
    }

    /// A session over `index` (0 preferred, 1 alternative) was established.
    pub(crate) fn served(&self, index: usize) {
        self.lock().sessions[index] += 1;
    }

    /// Stage68: a race in which the alternative leg started; `winner` is
    /// the leg that won (0 preferred, 1 alternative), `None` if neither.
    pub(crate) fn raced(&self, winner: Option<usize>) {
        let mut state = self.lock();
        state.races += 1;
        if let Some(index) = winner {
            state.race_wins[index] += 1;
        }
    }

    /// Stage68: takes the provider's one slot for a lost preferred dial to
    /// go on in the background; `false` if one is already running.
    pub(crate) fn take_background(&self) -> bool {
        let mut state = self.lock();
        !std::mem::replace(&mut state.background, true)
    }

    pub(crate) fn release_background(&self) {
        self.lock().background = false;
    }

    /// `fang list`'s view of this provider.
    pub(crate) fn describe(&self, now: Instant) -> serde_json::Value {
        let state = self.lock();
        let current = match state.skip_until {
            Some(until) if now < until => serde_json::json!({
                "using": self.order[1],
                "retry_preferred_in_s": (until - now).as_secs(),
            }),
            Some(_) => serde_json::json!({ "using": self.order[1], "retry_preferred_in_s": 0 }),
            None => serde_json::json!({ "using": self.order[0] }),
        };
        serde_json::json!({
            "order": self.order,
            "state": current,
            "sessions": { self.order[0]: state.sessions[0], self.order[1]: state.sessions[1] },
            "races": state.races,
            "race_wins": { self.order[0]: state.race_wins[0], self.order[1]: state.race_wins[1] },
            "last_switch": state.last_switch.map(|(at, to)| serde_json::json!({
                "to": to,
                "seconds_ago": now.saturating_duration_since(at).as_secs(),
            })),
        })
    }
}

/// Ends a probe that never reported (its connection was cancelled), so the
/// next connection can probe instead.
pub(crate) struct PreferredAttempt {
    preference: Arc<Preference>,
    plan: Plan,
    reported: bool,
}

impl PreferredAttempt {
    pub(crate) fn new(preference: &Arc<Preference>, plan: Plan) -> Self {
        Self {
            preference: preference.clone(),
            plan,
            reported: false,
        }
    }

    pub(crate) fn report(mut self, outcome: Outcome) {
        self.reported = true;
        self.preference
            .preferred_ended(self.plan, outcome, Instant::now());
    }
}

impl Drop for PreferredAttempt {
    fn drop(&mut self) {
        if !self.reported {
            self.preference
                .preferred_ended(self.plan, Outcome::Abandoned, Instant::now());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn quic_tcp() -> Preference {
        Preference::new("fang_test to wolf-b", ["quic", "tcp"])
    }

    #[test]
    fn a_dial_failure_opens_a_doubling_window_up_to_five_minutes() {
        let p = quic_tcp();
        let t0 = Instant::now();
        assert_eq!(p.plan(t0), Plan::Preferred);
        p.preferred_ended(Plan::Preferred, Outcome::DialFailed, t0);
        assert_eq!(p.plan(t0 + Duration::from_secs(29)), Plan::Skip);
        let mut at = t0 + FIRST_WINDOW;
        let mut expected = FIRST_WINDOW;
        for _ in 0..6 {
            assert_eq!(p.plan(at), Plan::Probe);
            p.preferred_ended(Plan::Probe, Outcome::DialFailed, at);
            expected = (expected * 2).min(MAX_WINDOW);
            assert_eq!(p.plan(at + expected - Duration::from_millis(1)), Plan::Skip);
            at += expected;
        }
        assert_eq!(expected, MAX_WINDOW);
    }

    #[test]
    fn only_one_connection_probes_and_a_cancelled_probe_frees_the_slot() {
        let p = Arc::new(quic_tcp());
        let t0 = Instant::now();
        p.preferred_ended(Plan::Preferred, Outcome::DialFailed, t0);
        let after = t0 + FIRST_WINDOW;
        assert_eq!(p.plan(after), Plan::Probe);
        assert_eq!(p.plan(after), Plan::Skip, "a second probe while one is out");
        drop(PreferredAttempt::new(&p, Plan::Probe)); // cancelled, never reported
        assert_eq!(p.plan(after), Plan::Probe);
    }

    #[test]
    fn success_or_a_reached_peer_closes_the_window_and_resets_doubling() {
        for outcome in [Outcome::Established, Outcome::HandshakeFailed] {
            let p = quic_tcp();
            let t0 = Instant::now();
            p.preferred_ended(Plan::Preferred, Outcome::DialFailed, t0);
            let probe = t0 + FIRST_WINDOW;
            assert_eq!(p.plan(probe), Plan::Probe);
            p.preferred_ended(Plan::Probe, outcome, probe);
            assert_eq!(p.plan(probe), Plan::Preferred);
            p.preferred_ended(Plan::Preferred, Outcome::DialFailed, probe);
            assert_eq!(p.plan(probe + FIRST_WINDOW), Plan::Probe, "back to 30 s");
        }
    }

    #[test]
    fn concurrent_failures_inside_a_window_do_not_extend_it() {
        let p = quic_tcp();
        let t0 = Instant::now();
        p.preferred_ended(Plan::Preferred, Outcome::DialFailed, t0);
        p.preferred_ended(
            Plan::Preferred,
            Outcome::DialFailed,
            t0 + Duration::from_secs(4),
        );
        assert_eq!(p.plan(t0 + FIRST_WINDOW), Plan::Probe);
    }

    #[test]
    fn a_handshake_failure_never_opens_a_window() {
        let p = quic_tcp();
        let t0 = Instant::now();
        p.preferred_ended(Plan::Preferred, Outcome::HandshakeFailed, t0);
        p.preferred_ended(Plan::Preferred, Outcome::Abandoned, t0);
        assert_eq!(p.plan(t0), Plan::Preferred);
    }

    #[test]
    fn describe_shows_state_sessions_and_last_switch() {
        let p = quic_tcp();
        let t0 = Instant::now();
        p.served(0);
        p.preferred_ended(Plan::Preferred, Outcome::DialFailed, t0);
        p.served(1);
        p.served(1);
        let shown = p.describe(t0 + Duration::from_secs(10));
        assert_eq!(shown["order"], serde_json::json!(["quic", "tcp"]));
        assert_eq!(shown["state"]["using"], "tcp");
        assert_eq!(shown["state"]["retry_preferred_in_s"], 20);
        assert_eq!(shown["sessions"]["quic"], 1);
        assert_eq!(shown["sessions"]["tcp"], 2);
        assert_eq!(shown["last_switch"]["to"], "tcp");
        assert_eq!(shown["last_switch"]["seconds_ago"], 10);
        assert_eq!(shown["races"], 0);
    }

    #[test]
    fn races_are_counted_and_one_background_dial_runs_at_a_time() {
        let p = quic_tcp();
        p.raced(Some(1));
        p.raced(Some(0));
        p.raced(None);
        let shown = p.describe(Instant::now());
        assert_eq!(shown["races"], 3);
        assert_eq!(shown["race_wins"]["quic"], 1);
        assert_eq!(shown["race_wins"]["tcp"], 1);
        assert!(p.take_background());
        assert!(!p.take_background(), "a second background dial");
        p.release_background();
        assert!(p.take_background());
    }
}
