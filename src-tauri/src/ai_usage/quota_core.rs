// SPDX-License-Identifier: GPL-3.0-only
//! Transport-independent AI quota core. No credentials, I/O, network or polling.
//! Provider adapters must supply only the documented, explicitly selected quota bucket.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Provider {
    ChatGpt,
    Claude,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reading {
    Current(u16),
    Stale,
    Unavailable,
}
#[derive(Clone, Copy, Debug)]
pub struct RawWindow {
    pub minutes: u32,
    pub used_percent: Option<f64>,
    pub resets_at_unix_secs: Option<u64>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Window {
    pub minutes: u32,
    pub reading: Reading,
    pub resets_at_unix_secs: Option<u64>,
}
#[derive(Clone, Copy, Debug)]
pub struct Observation {
    /// Monotonic timestamp of provider data receipt, taken in the same time domain as `now`.
    pub received_mono_ms: u64,
    pub windows: [Option<RawWindow>; 2],
}
#[derive(Clone, Copy, Debug)]
pub struct Clock {
    pub now_mono_ms: u64,
    pub now_unix_secs: Option<u64>,
}
#[derive(Clone, Copy, Debug, Default)]
pub struct Consent {
    pub master: bool,
    pub chatgpt: bool,
    pub claude: bool,
    pub lcd_share: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Surface {
    Island,
    Settings,
    Lcd,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProviderView {
    pub provider: Provider,
    pub windows: [Option<Window>; 2],
}
impl Consent {
    fn permits(self, provider: Provider, surface: Surface) -> bool {
        self.master
            && (surface != Surface::Lcd || self.lcd_share)
            && match provider {
                Provider::ChatGpt => self.chatgpt,
                Provider::Claude => self.claude,
            }
    }
}
fn normalize(raw: RawWindow, received: u64, clock: Clock, max_age_ms: u64) -> Option<Window> {
    if raw.minutes == 0 {
        return None;
    }
    let reset = raw.resets_at_unix_secs.filter(|r| *r > 0);
    let reading = match raw
        .used_percent
        .filter(|x| x.is_finite() && (0.0..=100.0).contains(x))
    {
        None => Reading::Unavailable,
        Some(value) => {
            let age_valid = clock
                .now_mono_ms
                .checked_sub(received)
                .is_some_and(|age| age <= max_age_ms);
            let before_reset = reset.is_none_or(|r| clock.now_unix_secs.is_some_and(|now| now < r));
            if age_valid && before_reset {
                Reading::Current((value * 10.0).round() as u16)
            } else {
                Reading::Stale
            }
        }
    };
    Some(Window {
        minutes: raw.minutes,
        reading,
        resets_at_unix_secs: reset,
    })
}
/// Disabled providers are absent. Enabled providers with no observation remain explicitly empty.
/// No fallback to zero, no synthetic reset, no aggregation across provider buckets.
pub fn project(
    provider: Provider,
    observation: Option<Observation>,
    consent: Consent,
    surface: Surface,
    clock: Clock,
    max_age_ms: u64,
) -> Option<ProviderView> {
    if !consent.permits(provider, surface) {
        return None;
    }
    let mut windows = [None, None];
    if let Some(observation) = observation {
        for raw in observation.windows.into_iter().flatten() {
            if let Some(window) = normalize(raw, observation.received_mono_ms, clock, max_age_ms) {
                // Duplicate duration is ambiguous; reject BOTH measurements rather than choose arbitrarily.
                if windows[0].is_some_and(|w: Window| w.minutes == window.minutes) {
                    windows[0] = Some(Window {
                        minutes: window.minutes,
                        reading: Reading::Unavailable,
                        resets_at_unix_secs: None,
                    });
                } else if windows[0].is_none() {
                    windows[0] = Some(window);
                } else {
                    windows[1] = Some(window);
                }
            }
        }
        if let (Some(a), Some(b)) = (windows[0], windows[1]) {
            if a.minutes > b.minutes {
                windows.swap(0, 1);
            }
        }
    }
    Some(ProviderView { provider, windows })
}
/// Highest current percentage per provider. Tie: shorter duration. Stale and missing never win.
pub fn highest(view: &ProviderView) -> Option<Window> {
    view.windows
        .iter()
        .flatten()
        .filter(|w| matches!(w.reading, Reading::Current(_)))
        .copied()
        .max_by_key(|w| match w.reading {
            Reading::Current(v) => (v, std::cmp::Reverse(w.minutes)),
            _ => (0, std::cmp::Reverse(w.minutes)),
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    const NOW: Clock = Clock {
        now_mono_ms: 1000,
        now_unix_secs: Some(100),
    };
    const ON: Consent = Consent {
        master: true,
        chatgpt: true,
        claude: true,
        lcd_share: true,
    };
    fn raw(minutes: u32, percent: Option<f64>, reset: Option<u64>) -> RawWindow {
        RawWindow {
            minutes,
            used_percent: percent,
            resets_at_unix_secs: reset,
        }
    }
    fn obs(a: RawWindow, b: Option<RawWindow>) -> Observation {
        Observation {
            received_mono_ms: 950,
            windows: [Some(a), b],
        }
    }
    fn view(o: Observation) -> ProviderView {
        project(Provider::ChatGpt, Some(o), ON, Surface::Island, NOW, 60).unwrap()
    }
    #[test]
    fn default_off() {
        assert!(project(
            Provider::ChatGpt,
            None,
            Consent::default(),
            Surface::Island,
            NOW,
            60
        )
        .is_none());
    }
    #[test]
    fn provider_opt_in() {
        let c = Consent {
            chatgpt: false,
            ..ON
        };
        assert!(project(Provider::ChatGpt, None, c, Surface::Island, NOW, 60).is_none());
        assert!(project(Provider::Claude, None, c, Surface::Island, NOW, 60).is_some());
    }
    #[test]
    fn lcd_requires_separate_share() {
        let c = Consent {
            lcd_share: false,
            ..ON
        };
        assert!(project(Provider::Claude, None, c, Surface::Lcd, NOW, 60).is_none());
        assert!(project(Provider::Claude, None, c, Surface::Settings, NOW, 60).is_some());
    }
    #[test]
    fn revoke_hides_cached_snapshot() {
        let data = obs(raw(300, Some(70.0), None), None);
        let c = Consent {
            master: false,
            ..ON
        };
        assert!(project(Provider::ChatGpt, Some(data), c, Surface::Lcd, NOW, 60).is_none());
    }
    #[test]
    fn no_observation_is_empty_not_zero() {
        assert_eq!(
            project(Provider::Claude, None, ON, Surface::Island, NOW, 60)
                .unwrap()
                .windows,
            [None, None]
        );
    }
    #[test]
    fn zero_and_full_are_real() {
        let v = view(obs(
            raw(300, Some(0.0), None),
            Some(raw(10080, Some(100.0), None)),
        ));
        assert_eq!(v.windows[0].unwrap().reading, Reading::Current(0));
        assert_eq!(highest(&v).unwrap().reading, Reading::Current(1000));
    }
    #[test]
    fn rejects_invalid_percent() {
        for v in [f64::NAN, f64::INFINITY, -0.1, 100.1] {
            assert_eq!(
                view(obs(raw(300, Some(v), None), None)).windows[0]
                    .unwrap()
                    .reading,
                Reading::Unavailable
            );
        }
    }
    #[test]
    fn no_inferred_reset() {
        assert_eq!(
            view(obs(raw(300, Some(3.1), None), None)).windows[0]
                .unwrap()
                .resets_at_unix_secs,
            None
        );
    }
    #[test]
    fn expires_at_reset() {
        assert_eq!(
            view(obs(raw(300, Some(60.0), Some(100)), None)).windows[0]
                .unwrap()
                .reading,
            Reading::Stale
        );
    }
    #[test]
    fn stale_by_age() {
        let o = Observation {
            received_mono_ms: 900,
            ..obs(raw(300, Some(60.0), None), None)
        };
        assert_eq!(view(o).windows[0].unwrap().reading, Reading::Stale);
    }
    #[test]
    fn future_monotonic_observation_rejected() {
        let o = Observation {
            received_mono_ms: 1001,
            ..obs(raw(300, Some(60.0), None), None)
        };
        assert_eq!(view(o).windows[0].unwrap().reading, Reading::Stale);
    }
    #[test]
    fn reset_requires_wall_clock() {
        let c = Clock {
            now_unix_secs: None,
            ..NOW
        };
        let o = obs(raw(300, Some(40.0), Some(123)), None);
        assert_eq!(
            project(Provider::ChatGpt, Some(o), ON, Surface::Island, c, 60)
                .unwrap()
                .windows[0]
                .unwrap()
                .reading,
            Reading::Stale
        );
    }
    #[test]
    fn dynamic_duration_and_order() {
        let v = view(obs(
            raw(10080, Some(20.0), None),
            Some(raw(180, Some(30.0), None)),
        ));
        assert_eq!(v.windows[0].unwrap().minutes, 180);
        assert_eq!(highest(&v).unwrap().minutes, 180);
    }
    #[test]
    fn stale_cannot_win() {
        let v = view(obs(
            raw(300, Some(99.0), Some(100)),
            Some(raw(10080, Some(3.0), None)),
        ));
        assert_eq!(highest(&v).unwrap().minutes, 10080);
    }
    #[test]
    fn equal_percent_shorter_window_wins() {
        let v = view(obs(
            raw(10080, Some(31.0), None),
            Some(raw(300, Some(31.0), None)),
        ));
        assert_eq!(highest(&v).unwrap().minutes, 300);
    }
    #[test]
    fn duplicate_duration_unavailable() {
        let v = view(obs(
            raw(300, Some(15.0), None),
            Some(raw(300, Some(90.0), None)),
        ));
        assert_eq!(v.windows[0].unwrap().reading, Reading::Unavailable);
        assert!(highest(&v).is_none());
    }
    #[test]
    fn unknown_duration_omitted() {
        let v = view(obs(raw(0, Some(55.0), None), None));
        assert_eq!(v.windows, [None, None]);
    }
    #[test]
    fn precision_tenths() {
        assert_eq!(
            view(obs(raw(300, Some(12.34), None), None)).windows[0]
                .unwrap()
                .reading,
            Reading::Current(123)
        );
    }
}
