//! Stage68 transport race (`docs/STAGE68_TRANSPORT_RACE_SURVEY.md`,
//! decisions 1a–5a).
//!
//! For a provider with a transport list, a connection that would try the
//! preferred transport races the **transport phase** of both: QUIC's dial,
//! or encrypted TCP's connect and pinned TLS. Nothing naming a target is
//! sent in that phase, so the loser is closed without an OPEN and the
//! receiver never contacts the target for it (Stage68 M1). The session phase
//! (OPEN, ACK) then runs on the winner alone, inside the unchanged Stage27
//! selection.
//!
//! - The preferred leg starts first; the alternative starts only if the
//!   preferred has not finished `HEAD_START` later (2a), or at once if the
//!   preferred fails earlier with no connection made.
//! - The first leg to finish its transport phase wins (3a).
//! - If the alternative wins while the preferred leg is still dialling, that
//!   leg is handed back so its result can still reach the skip window (4a).
//! - A leg reached and refused (`handshake` class) cancels the other (5a):
//!   the same peer key is behind both transports.

use std::{future::Future, pin::Pin};
use tokio::{
    io,
    time::{sleep, Duration},
};

pub(crate) const HEAD_START: Duration = Duration::from_millis(250);

/// One leg's transport phase.
pub(crate) type Leg<T> = Pin<Box<dyn Future<Output = io::Result<T>> + Send>>;

/// The preferred leg when the alternative won.
pub(crate) enum Behind<T> {
    /// It had already failed with no connection made.
    Failed(io::Error),
    /// It was still dialling.
    Pending(Leg<T>),
}

pub(crate) enum Raced<T> {
    /// The preferred leg finished first. `raced`: the alternative had
    /// started (and was then cancelled).
    Preferred { won: T, raced: bool },
    /// The alternative finished first.
    Alternative {
        won: T,
        preferred: Behind<T>,
        raced: bool,
    },
    /// A leg was reached and refused; the other was cancelled.
    Refused {
        error: io::Error,
        by_preferred: bool,
    },
    /// Neither leg made a connection.
    Failed {
        preferred: io::Error,
        alternative: io::Error,
    },
}

/// Races `preferred` against the leg `alternative` starts. `refused` says
/// whether an error means the peer was reached and refused.
pub(crate) async fn race<T>(
    mut preferred: Leg<T>,
    alternative: impl FnOnce() -> Leg<T>,
    head_start: Duration,
    refused: fn(&io::Error) -> bool,
) -> Raced<T> {
    // The head start: the preferred leg alone.
    tokio::select! {
        result = &mut preferred => {
            return match result {
                Ok(won) => Raced::Preferred { won, raced: false },
                Err(error) if refused(&error) => Raced::Refused { error, by_preferred: true },
                Err(failed) => match alternative().await {
                    Ok(won) => Raced::Alternative {
                        won,
                        preferred: Behind::Failed(failed),
                        raced: false,
                    },
                    Err(error) if refused(&error) => {
                        Raced::Refused { error, by_preferred: false }
                    }
                    Err(error) => Raced::Failed { preferred: failed, alternative: error },
                },
            };
        }
        _ = sleep(head_start) => {}
    }
    // Both legs.
    let mut other = alternative();
    let mut other_failed = None;
    loop {
        tokio::select! {
            result = &mut preferred => match result {
                Ok(won) => return Raced::Preferred { won, raced: true },
                Err(error) if refused(&error) => {
                    return Raced::Refused { error, by_preferred: true };
                }
                Err(failed) => {
                    let result = match other_failed {
                        Some(error) => Err(error),
                        None => other.await,
                    };
                    return match result {
                        Ok(won) => Raced::Alternative {
                            won,
                            preferred: Behind::Failed(failed),
                            raced: true,
                        },
                        Err(error) if refused(&error) => {
                            Raced::Refused { error, by_preferred: false }
                        }
                        Err(error) => Raced::Failed { preferred: failed, alternative: error },
                    };
                }
            },
            result = &mut other, if other_failed.is_none() => match result {
                Ok(won) => {
                    return Raced::Alternative {
                        won,
                        preferred: Behind::Pending(preferred),
                        raced: true,
                    };
                }
                Err(error) if refused(&error) => {
                    return Raced::Refused { error, by_preferred: false };
                }
                Err(error) => other_failed = Some(error),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    };
    use tokio::time::Instant;

    const HEAD: Duration = Duration::from_millis(60);

    fn refused(error: &io::Error) -> bool {
        error.kind() == io::ErrorKind::PermissionDenied
    }

    /// A leg that ends after `after` with `result`, and records whether it
    /// was started and whether it was dropped before ending.
    fn leg(
        after: u64,
        result: io::Result<&'static str>,
        started: Arc<AtomicBool>,
        cancelled: Arc<AtomicBool>,
    ) -> Leg<&'static str> {
        Box::pin(async move {
            started.store(true, Ordering::SeqCst);
            struct Guard(Arc<AtomicBool>, bool);
            impl Drop for Guard {
                fn drop(&mut self) {
                    if !self.1 {
                        self.0.store(true, Ordering::SeqCst);
                    }
                }
            }
            let mut guard = Guard(cancelled, false);
            sleep(Duration::from_millis(after)).await;
            guard.1 = true;
            result
        })
    }

    fn flags() -> (Arc<AtomicBool>, Arc<AtomicBool>) {
        (
            Arc::new(AtomicBool::new(false)),
            Arc::new(AtomicBool::new(false)),
        )
    }

    fn no_connection() -> io::Error {
        io::Error::new(io::ErrorKind::TimedOut, "no answer")
    }

    fn refusal() -> io::Error {
        io::Error::new(io::ErrorKind::PermissionDenied, "refused")
    }

    #[tokio::test]
    async fn a_fast_preferred_leg_never_starts_the_alternative() {
        let (started, cancelled) = flags();
        let (s, c) = (started.clone(), cancelled.clone());
        let raced = race(
            leg(5, Ok("quic"), flags().0, flags().1),
            move || leg(1, Ok("tcp"), s, c),
            HEAD,
            refused,
        )
        .await;
        assert!(matches!(
            raced,
            Raced::Preferred {
                won: "quic",
                raced: false
            }
        ));
        assert!(
            !started.load(Ordering::SeqCst),
            "no traffic on a healthy path"
        );
    }

    #[tokio::test]
    async fn the_alternative_starts_after_the_head_start_and_the_first_to_finish_wins() {
        let (alt_started, _) = flags();
        let (_, pref_cancelled) = flags();
        let at = Instant::now();
        let s = alt_started.clone();
        let raced = race(
            leg(5_000, Ok("quic"), flags().0, pref_cancelled.clone()),
            move || leg(10, Ok("tcp"), s, flags().1),
            HEAD,
            refused,
        )
        .await;
        let took = at.elapsed();
        assert!(
            took >= HEAD && took < HEAD + Duration::from_millis(500),
            "{took:?}"
        );
        let Raced::Alternative {
            won: "tcp",
            preferred: Behind::Pending(pending),
            raced: true,
        } = raced
        else {
            panic!("the alternative should win with the preferred still dialling");
        };
        assert!(alt_started.load(Ordering::SeqCst));
        assert!(
            !pref_cancelled.load(Ordering::SeqCst),
            "handed back, not cancelled"
        );
        drop(pending);
        assert!(pref_cancelled.load(Ordering::SeqCst));
    }

    #[tokio::test]
    async fn a_preferred_leg_that_finishes_first_cancels_the_started_alternative() {
        let (_, alt_cancelled) = flags();
        let c = alt_cancelled.clone();
        let raced = race(
            leg(120, Ok("quic"), flags().0, flags().1),
            move || leg(5_000, Ok("tcp"), flags().0, c),
            HEAD,
            refused,
        )
        .await;
        assert!(matches!(
            raced,
            Raced::Preferred {
                won: "quic",
                raced: true
            }
        ));
        assert!(alt_cancelled.load(Ordering::SeqCst), "the loser is closed");
    }

    #[tokio::test]
    async fn an_early_dial_failure_starts_the_alternative_at_once() {
        let at = Instant::now();
        let raced = race(
            leg(5, Err(no_connection()), flags().0, flags().1),
            || leg(5, Ok("tcp"), flags().0, flags().1),
            HEAD,
            refused,
        )
        .await;
        assert!(at.elapsed() < HEAD, "no head start after a failure");
        assert!(matches!(
            raced,
            Raced::Alternative {
                won: "tcp",
                preferred: Behind::Failed(_),
                raced: false
            }
        ));
    }

    #[tokio::test]
    async fn a_refusal_on_either_leg_cancels_the_other() {
        let (_, alt_cancelled) = flags();
        let c = alt_cancelled.clone();
        let raced = race(
            leg(120, Err(refusal()), flags().0, flags().1),
            move || leg(5_000, Ok("tcp"), flags().0, c),
            HEAD,
            refused,
        )
        .await;
        assert!(matches!(
            raced,
            Raced::Refused {
                by_preferred: true,
                ..
            }
        ));
        assert!(alt_cancelled.load(Ordering::SeqCst));

        let (_, pref_cancelled) = flags();
        let raced = race(
            leg(5_000, Ok("quic"), flags().0, pref_cancelled.clone()),
            || leg(10, Err(refusal()), flags().0, flags().1),
            HEAD,
            refused,
        )
        .await;
        assert!(matches!(
            raced,
            Raced::Refused {
                by_preferred: false,
                ..
            }
        ));
        assert!(pref_cancelled.load(Ordering::SeqCst));
    }

    #[tokio::test]
    async fn a_failed_alternative_leaves_the_preferred_leg_to_finish() {
        let raced = race(
            leg(200, Ok("quic"), flags().0, flags().1),
            || leg(10, Err(no_connection()), flags().0, flags().1),
            HEAD,
            refused,
        )
        .await;
        assert!(matches!(
            raced,
            Raced::Preferred {
                won: "quic",
                raced: true
            }
        ));
        let raced = race(
            leg(200, Err(no_connection()), flags().0, flags().1),
            || leg(10, Err(no_connection()), flags().0, flags().1),
            HEAD,
            refused,
        )
        .await;
        assert!(matches!(raced, Raced::Failed { .. }));
    }
}
