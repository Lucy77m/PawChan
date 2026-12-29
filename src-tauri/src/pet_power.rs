// pattern: Mixed (pure state machine + low-overhead native polling shell)
//! Native power and fullscreen awareness for the desktop pet.
//!
//! The Windows probe uses `GetSystemPowerStatus` for AC/battery state and
//! `SHQueryUserNotificationState` for exclusive fullscreen / game / presentation
//! modes. Other platforms fall back to an always-plugged, never-fullscreen
//! sample so the rest of the application keeps working. The state machine is
//! pure and unit-tested; the Tauri shell only performs the small native probe
//! and applies window visibility changes.
use crate::commands::pet::{load_pet_config, FullscreenBehavior, PetConfig};
use crate::ipc::events::PetPowerStatusUpdated;
use crate::ipc::wire::emit;
use crate::lifecycle::TaskScope;
use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tauri::Manager;

pub const POWER_POLL_INTERVAL: Duration = Duration::from_secs(3);

/// Raw environmental sample. Kept separate from [`PetPowerStatus`] so tests can
/// inject deterministic probes without touching the OS.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PetPowerSample {
    pub on_battery: bool,
    pub fullscreen: bool,
}

/// Public IPC snapshot consumed by the pet window and settings UI.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct PetPowerStatus {
    pub on_battery: bool,
    pub fullscreen: bool,
    /// True while the pet or bubble window is temporarily hidden because of
    /// the `PauseAndHide` fullscreen policy. `PetConfig.enabled` is untouched.
    pub auto_hidden: bool,
}

pub type PowerProbe = Arc<dyn Fn() -> PetPowerSample + Send + Sync>;

#[cfg(windows)]
pub fn system_power_sample() -> PetPowerSample {
    use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
    use windows::Win32::UI::Shell::{
        SHQueryUserNotificationState, QUNS_BUSY, QUNS_PRESENTATION_MODE,
        QUNS_RUNNING_D3D_FULL_SCREEN,
    };

    let mut power = SYSTEM_POWER_STATUS::default();
    // ACLineStatus: 0 = offline/battery, 1 = online, 255 = unknown.
    let on_battery =
        unsafe { GetSystemPowerStatus(&mut power).is_ok() && power.ACLineStatus == 0 };
    let fullscreen = unsafe { SHQueryUserNotificationState() }.is_ok_and(|state| {
        state == QUNS_BUSY
            || state == QUNS_RUNNING_D3D_FULL_SCREEN
            || state == QUNS_PRESENTATION_MODE
    });
    PetPowerSample {
        on_battery,
        fullscreen,
    }
}

#[cfg(not(windows))]
pub fn system_power_sample() -> PetPowerSample {
    PetPowerSample::default()
}

/// Debug builds can read the sample from the file named by
/// `KOKORO_TEST_POWER_FILE` (words `battery` and `fullscreen`), so isolated
/// checks need neither an unplugged computer nor a real fullscreen window.
#[cfg(debug_assertions)]
fn injected_sample() -> Option<PetPowerSample> {
    let text = std::fs::read_to_string(std::env::var_os("KOKORO_TEST_POWER_FILE")?).ok()?;
    Some(PetPowerSample {
        on_battery: text.contains("battery"),
        fullscreen: text.contains("fullscreen"),
    })
}

#[cfg(not(debug_assertions))]
fn injected_sample() -> Option<PetPowerSample> {
    None
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct PowerDecision {
    pub(crate) status: PetPowerStatus,
    pub(crate) hide: bool,
    pub(crate) restore_pet: bool,
    pub(crate) restore_bubble: bool,
    pub(crate) changed: bool,
}

/// Pure state machine that turns raw samples plus the persisted policy into
/// visibility actions and a public status snapshot.
#[derive(Debug, Default)]
pub(crate) struct PetPowerMachine {
    status: PetPowerStatus,
    hid_pet: bool,
    hid_bubble: bool,
}

impl PetPowerMachine {
    pub(crate) fn status(&self) -> PetPowerStatus {
        self.status.clone()
    }

    pub(crate) fn evaluate(
        &mut self,
        sample: PetPowerSample,
        config: &PetConfig,
        pet_visible: bool,
        bubble_visible: bool,
    ) -> PowerDecision {
        let want_suppress = config.enabled
            && config.fullscreen_behavior == FullscreenBehavior::PauseAndHide
            && sample.fullscreen;

        let mut hide = false;
        let mut restore_pet = false;
        let mut restore_bubble = false;

        if want_suppress {
            // Hide windows that are still visible and were not hidden by an
            // earlier poll (for example a bubble opened during fullscreen).
            if (pet_visible && !self.hid_pet) || (bubble_visible && !self.hid_bubble) {
                self.hid_pet |= pet_visible;
                self.hid_bubble |= bubble_visible;
                hide = true;
            }
        } else if self.hid_pet || self.hid_bubble {
            if config.enabled {
                restore_pet = self.hid_pet;
                restore_bubble = self.hid_bubble;
            }
            self.hid_pet = false;
            self.hid_bubble = false;
        }

        let next = PetPowerStatus {
            on_battery: sample.on_battery,
            fullscreen: sample.fullscreen,
            auto_hidden: self.hid_pet || self.hid_bubble,
        };
        let changed = next != self.status;
        self.status = next.clone();
        PowerDecision {
            status: next,
            hide,
            restore_pet,
            restore_bubble,
            changed,
        }
    }
}

struct PetPowerInner {
    machine: Mutex<PetPowerMachine>,
    probe: PowerProbe,
}

#[derive(Clone)]
pub struct PetPowerRuntime {
    inner: Arc<PetPowerInner>,
}

impl PetPowerRuntime {
    pub fn new(probe: PowerProbe) -> Self {
        Self {
            inner: Arc::new(PetPowerInner {
                machine: Mutex::new(PetPowerMachine::default()),
                probe,
            }),
        }
    }

    pub fn system() -> Self {
        Self::new(Arc::new(|| {
            injected_sample().unwrap_or_else(system_power_sample)
        }))
    }

    pub fn status(&self) -> PetPowerStatus {
        self.inner
            .machine
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .status()
    }

    fn sample(&self) -> PetPowerSample {
        (self.inner.probe)()
    }

    /// Sample the environment, apply any fullscreen visibility policy and emit
    /// `pet-power-status-updated` only when the public status changed.
    pub(crate) fn refresh(&self, app: &tauri::AppHandle) -> PetPowerStatus {
        let sample = self.sample();
        let config = load_pet_config();
        let pet_visible = app
            .get_webview_window("pet")
            .is_some_and(|window| window.is_visible().unwrap_or(false));
        let bubble_visible = app
            .get_webview_window("bubble")
            .is_some_and(|window| window.is_visible().unwrap_or(false));

        let decision = {
            let mut machine = self
                .inner
                .machine
                .lock()
                .unwrap_or_else(|error| error.into_inner());
            machine.evaluate(sample, &config, pet_visible, bubble_visible)
        };

        if decision.hide {
            for label in ["pet", "bubble"] {
                let Some(window) = app.get_webview_window(label) else {
                    continue;
                };
                if !window.is_visible().unwrap_or(false) {
                    continue;
                }
                if let Err(error) = window.hide() {
                    tracing::warn!(
                        target: "pet-power",
                        label,
                        %error,
                        "failed to hide window for fullscreen PauseAndHide policy"
                    );
                }
            }
        }
        if decision.restore_pet {
            if let Some(window) = app.get_webview_window("pet") {
                if let Err(error) = window.show() {
                    tracing::warn!(
                        target: "pet-power",
                        %error,
                        "failed to restore pet window after fullscreen"
                    );
                }
            }
        }
        if decision.restore_bubble {
            if let Some(window) = app.get_webview_window("bubble") {
                if let Err(error) = window.show() {
                    tracing::warn!(
                        target: "pet-power",
                        %error,
                        "failed to restore bubble window after fullscreen"
                    );
                }
            }
        }

        if decision.changed {
            if let Err(error) = emit(app, PetPowerStatusUpdated(decision.status.clone())) {
                tracing::warn!(
                    target: "pet-power",
                    %error,
                    "failed to broadcast pet power status"
                );
            }
        }
        decision.status
    }
}

/// Register the low-overhead Service-scoped poller. `refresh` is called once
/// up front so the first status snapshot and fullscreen policy are immediate.
pub(crate) fn start_monitor(
    app: tauri::AppHandle,
    scope: TaskScope,
    runtime: PetPowerRuntime,
) {
    runtime.refresh(&app);
    let stop = scope.token().child_token();
    if let Err(error) = scope.spawn_durable("power-monitor", async move {
        loop {
            tokio::select! {
                biased;
                _ = stop.cancelled() => return,
                _ = tokio::time::sleep(POWER_POLL_INTERVAL) => {
                    runtime.refresh(&app);
                }
            }
        }
    }) {
        tracing::warn!(target: "pet-power", %error, "failed to register pet power monitor");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::pet::PetConfig;
    use std::sync::atomic::{AtomicUsize, Ordering};

    fn plugged_but_fullscreen() -> PetPowerSample {
        PetPowerSample {
            on_battery: false,
            fullscreen: true,
        }
    }

    fn paused_config() -> PetConfig {
        PetConfig {
            enabled: true,
            fullscreen_behavior: FullscreenBehavior::PauseAndHide,
            ..PetConfig::default()
        }
    }

    #[test]
    fn pause_and_hide_suppresses_then_restores_pet_and_bubble() {
        let mut machine = PetPowerMachine::default();
        let first = machine.evaluate(plugged_but_fullscreen(), &paused_config(), true, true);
        assert!(first.hide);
        assert!(!first.restore_pet && !first.restore_bubble);
        assert!(first.changed);
        assert_eq!(
            first.status,
            PetPowerStatus {
                on_battery: false,
                fullscreen: true,
                auto_hidden: true,
            }
        );

        // Repeated polls are quiet while windows are already hidden.
        let steady = machine.evaluate(plugged_but_fullscreen(), &paused_config(), false, false);
        assert!(!steady.hide);
        assert!(!steady.changed);
        assert!(steady.status.auto_hidden);

        let exit = machine.evaluate(
            PetPowerSample {
                on_battery: false,
                fullscreen: false,
            },
            &paused_config(),
            false,
            false,
        );
        assert!(exit.restore_pet && exit.restore_bubble);
        assert!(!exit.hide);
        assert!(exit.changed);
        assert!(!exit.status.auto_hidden);
    }

    #[test]
    fn fullscreen_restore_does_not_reopen_a_manually_hidden_pet() {
        let mut machine = PetPowerMachine::default();
        assert!(
            machine
                .evaluate(plugged_but_fullscreen(), &paused_config(), true, false)
                .hide
        );
        let config = PetConfig {
            enabled: false,
            ..paused_config()
        };
        let exit = machine.evaluate(
            PetPowerSample {
                on_battery: false,
                fullscreen: false,
            },
            &config,
            false,
            false,
        );
        assert!(!exit.restore_pet && !exit.restore_bubble);
        assert!(!exit.status.auto_hidden);
    }

    #[test]
    fn throttle_only_and_ignore_never_hide_the_pet() {
        for behavior in [FullscreenBehavior::ThrottleOnly, FullscreenBehavior::Ignore] {
            let mut machine = PetPowerMachine::default();
            let config = PetConfig {
                enabled: true,
                fullscreen_behavior: behavior,
                ..PetConfig::default()
            };
            let decision = machine.evaluate(plugged_but_fullscreen(), &config, true, true);
            assert!(!decision.hide && !decision.restore_pet && !decision.restore_bubble);
            assert!(!decision.status.auto_hidden);
            assert!(decision.status.fullscreen);
        }
    }

    #[test]
    fn changing_fullscreen_policy_to_ignore_restores_hidden_windows() {
        let mut machine = PetPowerMachine::default();
        assert!(
            machine
                .evaluate(plugged_but_fullscreen(), &paused_config(), true, false)
                .hide
        );
        let ignore = PetConfig {
            fullscreen_behavior: FullscreenBehavior::Ignore,
            ..paused_config()
        };
        let decision = machine.evaluate(plugged_but_fullscreen(), &ignore, false, false);
        assert!(decision.restore_pet);
        assert!(!decision.restore_bubble);
        assert!(!decision.status.auto_hidden);
    }

    #[test]
    fn battery_and_fullscreen_changes_drive_status_updates() {
        let mut machine = PetPowerMachine::default();
        let config = PetConfig {
            enabled: false,
            ..PetConfig::default()
        };
        let first = machine.evaluate(
            PetPowerSample {
                on_battery: true,
                fullscreen: false,
            },
            &config,
            false,
            false,
        );
        assert!(first.changed);
        assert!(first.status.on_battery);
        assert!(!first.hide);

        let same = machine.evaluate(
            PetPowerSample {
                on_battery: true,
                fullscreen: false,
            },
            &config,
            false,
            false,
        );
        assert!(!same.changed);
    }

    #[test]
    fn injected_probe_returns_deterministic_samples() {
        let calls = Arc::new(AtomicUsize::new(0));
        let calls_for_probe = calls.clone();
        let runtime = PetPowerRuntime::new(Arc::new(move || {
            calls_for_probe.fetch_add(1, Ordering::SeqCst);
            PetPowerSample {
                on_battery: true,
                fullscreen: false,
            }
        }));
        assert_eq!(runtime.status(), PetPowerStatus::default());
        assert_eq!(
            runtime.sample(),
            PetPowerSample {
                on_battery: true,
                fullscreen: false,
            }
        );
        assert_eq!(calls.load(Ordering::SeqCst), 1);
    }
}
