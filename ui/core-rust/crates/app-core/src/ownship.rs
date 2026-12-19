// SPDX-FileCopyrightText: 2026 Aerobag contributors
//
// SPDX-License-Identifier: AGPL-3.0-or-later

use serde::{Deserialize, Serialize};

use crate::geometry::LatLon;

// Allow intermittent reception, but never renew a fix just because it was redelivered.
const DEFAULT_STALE_AFTER_MS: i64 = 10_000;
const LIVE_NETWORK_STALE_AFTER_MS: i64 = 15_000;
const FEET_PER_NAUTICAL_MILE: f64 = 6076.12;
const FEET_PER_METER: f64 = 3.280_839_895_013_123;
const VERTICAL_SPEED_HISTORY_RETENTION_MS: i64 = 20_000;
const VERTICAL_SPEED_RECENCY_HALF_LIFE_MS: f64 = 6_000.0;
const VERTICAL_SPEED_MIN_SPAN_MS: i64 = 2_000;
const VERTICAL_SPEED_MIN_SAMPLES: usize = 3;
const VERTICAL_SPEED_DEFAULT_ACCURACY_M: f64 = 10.0;
const VERTICAL_SPEED_MIN_ACCURACY_M: f64 = 3.0;
const VERTICAL_SPEED_MAX_ACCURACY_M: f64 = 30.0;
const VERTICAL_SPEED_ROBUST_ITERATIONS: usize = 2;
const VERTICAL_SPEED_MIN_OUTLIER_THRESHOLD_FT: f64 = 3.0 * FEET_PER_METER;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SituationRingCandidate {
    pub radius_nm: f64,
    pub label: String,
}

pub fn situation_ring_candidates() -> Vec<SituationRingCandidate> {
    const FEET_CANDIDATES: [u32; 7] = [500, 800, 1_000, 1_500, 2_000, 3_000, 5_000];
    const NM_CANDIDATES: [f64; 18] = [
        1.0, 1.5, 2.0, 3.0, 5.0, 8.0, 10.0, 15.0, 20.0, 30.0, 50.0, 80.0, 100.0, 150.0, 200.0,
        300.0, 500.0, 800.0,
    ];

    FEET_CANDIDATES
        .into_iter()
        .map(|feet| SituationRingCandidate {
            radius_nm: f64::from(feet) / FEET_PER_NAUTICAL_MILE,
            label: format!("{feet}ft"),
        })
        .chain(NM_CANDIDATES.into_iter().map(|nm| SituationRingCandidate {
            radius_nm: nm,
            label: format_nm_label(nm),
        }))
        .collect()
}

fn format_nm_label(nm: f64) -> String {
    if nm.fract() == 0.0 {
        format!("{}nm", nm as u32)
    } else {
        format!("{nm}nm")
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct OwnshipSourceId(pub String);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OwnshipSourceKind {
    DeviceGps,
    ExternalGps,
    ExternalAhrs,
    GpxPlayback,
    AdsbTrackPlayback,
    LiveNetworkTrack,
    FlightPlanSimulator,
    BadAutopilot,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OwnshipMode {
    None,
    Live,
    Replay,
    Simulated,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OwnshipBannerSeverity {
    Info,
    Caution,
    Warning,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OwnshipControlTone {
    Ready,
    Unavailable,
    Neutral,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OwnshipLauncherTextTone {
    Normal,
    Unavailable,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SourceConnectionState {
    Unavailable,
    Searching,
    Connected,
    Stale,
    Failed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OwnshipSourcePowerState {
    Running,
    Paused,
    Sleeping,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SituationKinematics {
    pub position: LatLon,
    pub track_deg_true: Option<f64>,
    pub heading_deg_true: Option<f64>,
    pub ground_speed_kt: Option<f64>,
    pub altitude_msl_ft: Option<f64>,
    pub pressure_altitude_ft: Option<f64>,
    pub vertical_speed_fpm: Option<f64>,
    pub event_time_epoch_ms: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SituationSample {
    pub source_id: OwnshipSourceId,
    pub source_kind: OwnshipSourceKind,
    pub event_time_epoch_ms: i64,
    pub received_time_epoch_ms: i64,
    pub position: Option<LatLon>,
    #[serde(default)]
    pub horizontal_accuracy_m: Option<f64>,
    #[serde(default)]
    pub vertical_accuracy_m: Option<f64>,
    pub track_deg_true: Option<f64>,
    pub heading_deg_true: Option<f64>,
    pub ground_speed_kt: Option<f64>,
    pub altitude_msl_ft: Option<f64>,
    pub pressure_altitude_ft: Option<f64>,
    #[serde(default)]
    pub vertical_speed_fpm: Option<f64>,
}

impl SituationSample {
    pub(crate) fn from_native(input: &crate::NativePositionInput) -> Option<Self> {
        match input {
            crate::NativePositionInput::Gnss {
                fix,
                delivered_epoch_ms,
                delivered_elapsed_ms,
            } => {
                if fix.fix_elapsed_ms <= 0
                    || fix.fix_elapsed_ms > fix.callback_elapsed_ms
                    || fix.callback_elapsed_ms > *delivered_elapsed_ms
                    || !(-90.0..=90.0).contains(&fix.latitude)
                    || !(-180.0..=180.0).contains(&fix.longitude)
                    || !fix.horizontal_accuracy_m.is_finite()
                    || fix.horizontal_accuracy_m < 0.0
                {
                    return None;
                }
                // Include both OS latency and time waiting for geoid I/O or the
                // session lock. Never compare a GNSS UTC clock with device UTC.
                let age_ms = delivered_elapsed_ms - fix.fix_elapsed_ms;
                let msl = fix.msl_altitude_m.filter(|m| m.is_finite());
                Some(Self {
                    source_id: OwnshipSourceId(fix.source_id.clone()),
                    source_kind: OwnshipSourceKind::DeviceGps,
                    event_time_epoch_ms: delivered_epoch_ms.checked_sub(age_ms)?,
                    received_time_epoch_ms: *delivered_epoch_ms,
                    position: Some(LatLon {
                        lat: fix.latitude,
                        lon: fix.longitude,
                    }),
                    horizontal_accuracy_m: Some(fix.horizontal_accuracy_m),
                    vertical_accuracy_m: msl
                        .and(fix.msl_accuracy_m)
                        .filter(|m| m.is_finite() && *m >= 0.0),
                    track_deg_true: fix.bearing_deg.filter(|v| (0.0..360.0).contains(v)),
                    heading_deg_true: None,
                    ground_speed_kt: fix
                        .speed_mps
                        .filter(|v| v.is_finite() && *v >= 0.0)
                        .map(|v| v * 3600.0 / 1852.0),
                    altitude_msl_ft: msl.map(|m| m * FEET_PER_METER),
                    pressure_altitude_ft: None,
                    vertical_speed_fpm: None,
                })
            }
            crate::NativePositionInput::Simulation {
                source_id,
                epoch_ms,
                latitude,
                longitude,
                track_deg_true,
                ground_speed_kt,
                altitude_msl_ft,
            } => Some(Self {
                source_id: OwnshipSourceId(source_id.clone()),
                source_kind: OwnshipSourceKind::FlightPlanSimulator,
                event_time_epoch_ms: *epoch_ms,
                received_time_epoch_ms: *epoch_ms,
                position: Some(LatLon {
                    lat: *latitude,
                    lon: *longitude,
                }),
                horizontal_accuracy_m: None,
                vertical_accuracy_m: None,
                track_deg_true: Some(*track_deg_true),
                heading_deg_true: None,
                ground_speed_kt: Some(*ground_speed_kt),
                altitude_msl_ft: Some(*altitude_msl_ft),
                pressure_altitude_ft: None,
                vertical_speed_fpm: None,
            }),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OwnshipSourceStatus {
    pub source_id: OwnshipSourceId,
    pub source_kind: OwnshipSourceKind,
    pub display_name: String,
    pub connection_state: SourceConnectionState,
    pub last_event_time_epoch_ms: Option<i64>,
    pub last_received_time_epoch_ms: Option<i64>,
    pub stale_after_ms: i64,
    pub selectable: bool,
    pub enabled: bool,
    pub auto_eligible: bool,
    pub active: bool,
    pub provides_position: bool,
    pub provides_heading: bool,
    pub provides_track: bool,
    pub provides_speed: bool,
    pub provides_altitude: bool,
    pub status_label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub power_state: Option<OwnshipSourcePowerState>,
    pub latest_sample: Option<SituationSample>,
    #[serde(default)]
    pub recent_samples: Vec<SituationSample>,
}

impl OwnshipSourceStatus {
    /// All freshness checks and the UI wakeup use this same exclusive deadline.
    fn expiry_epoch_ms(&self) -> Option<i64> {
        if self.source_kind == OwnshipSourceKind::FlightPlanSimulator {
            return None;
        }
        let sample = self.latest_sample.as_ref()?;
        let received = sample.received_time_epoch_ms;
        let anchor = if self.source_kind == OwnshipSourceKind::DeviceGps {
            sample.event_time_epoch_ms.min(received)
        } else {
            received
        };
        Some(anchor.saturating_add(self.stale_after_ms).saturating_add(1))
    }

    fn lose_device_fix(&mut self) {
        if self.source_kind == OwnshipSourceKind::DeviceGps {
            self.latest_sample = None;
            self.recent_samples.clear();
        }
    }

    fn set_power(&mut self, power: Option<OwnshipSourcePowerState>) {
        self.power_state = power;
        if power_state_suspended(power) && self.source_kind == OwnshipSourceKind::DeviceGps {
            self.lose_device_fix();
            self.connection_state = SourceConnectionState::Searching;
            self.status_label = "Searching".into();
        }
    }

    fn has_live_position(&self) -> bool {
        self.enabled
            && !power_state_suspended(self.power_state)
            && self.connection_state == SourceConnectionState::Connected
            && self
                .latest_sample
                .as_ref()
                .is_some_and(|sample| sample.position.is_some())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OwnshipSelectionPolicy {
    Auto,
    Manual { source_id: OwnshipSourceId },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OwnshipSelectionCommand {
    Auto,
    Source { source_id: OwnshipSourceId },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OwnshipPolicy {
    pub selection: OwnshipSelectionPolicy,
    pub source_priority: Vec<OwnshipSourceId>,
    pub allow_auto_replay: bool,
    pub allow_auto_simulated: bool,
}

impl Default for OwnshipPolicy {
    fn default() -> Self {
        Self {
            selection: OwnshipSelectionPolicy::Auto,
            source_priority: Vec::new(),
            allow_auto_replay: false,
            allow_auto_simulated: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ResolvedOwnshipState {
    pub mode: OwnshipMode,
    pub active_source_id: Option<OwnshipSourceId>,
    pub active_source_kind: Option<OwnshipSourceKind>,
    pub kinematics: Option<SituationKinematics>,
    pub banner_text: String,
    pub banner_severity: OwnshipBannerSeverity,
    pub guidance_enabled: bool,
    pub sequencing_enabled: bool,
}

impl Default for ResolvedOwnshipState {
    fn default() -> Self {
        Self::none()
    }
}

impl ResolvedOwnshipState {
    pub fn none() -> Self {
        Self {
            mode: OwnshipMode::None,
            active_source_id: None,
            active_source_kind: None,
            kinematics: None,
            banner_text: "NO GPS POSITION".to_string(),
            banner_severity: OwnshipBannerSeverity::Warning,
            guidance_enabled: false,
            sequencing_enabled: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OwnshipRenderState {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub altitude_intercept: Option<app_ui_contracts::session::GeographicLineAnnotation>,
    pub mode: OwnshipMode,
    pub banner_text: String,
    pub banner_severity: OwnshipBannerSeverity,
    pub draw_aircraft: bool,
    pub draw_predictor: bool,
    pub draw_cdi: bool,
    pub position: Option<LatLon>,
    pub track_deg_true: Option<f64>,
    pub orientation_deg: Option<f64>,
    pub magnetic_variation_deg: Option<f64>,
    pub speed_kt: Option<f64>,
    pub altitude_msl_ft: Option<f64>,
    pub pressure_altitude_ft: Option<f64>,
    pub terrain_altitude_bucket_ft: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OwnshipSourceMenuItem {
    pub source_id: OwnshipSourceId,
    pub source_kind: OwnshipSourceKind,
    pub label: String,
    pub launcher_label: String,
    pub tone: OwnshipControlTone,
    pub enabled: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub disabled_reason: Option<String>,
    pub active: bool,
    pub status_label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub power_state: Option<OwnshipSourcePowerState>,
    #[serde(default)]
    pub keep_tray_open_on_select: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SituationControlMenuItem {
    pub input: SituationControlInput,
    pub label: String,
    pub enabled: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub disabled_reason: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OwnshipTextAction {
    pub action_id: String,
    pub label: String,
    pub value: String,
    pub placeholder: String,
    pub submit_label: String,
    pub enabled: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub disabled_reason: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OwnshipControlModel {
    pub mode: OwnshipMode,
    pub selection: OwnshipSelectionCommand,
    pub launcher_label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub launcher_symbol_id: Option<String>,
    pub launcher_tone: OwnshipControlTone,
    pub launcher_text_tone: OwnshipLauncherTextTone,
    pub sources: Vec<OwnshipSourceMenuItem>,
    pub situation_controls: Vec<SituationControlMenuItem>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text_action: Option<OwnshipTextAction>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_refresh_epoch_ms: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OwnshipUiState {
    pub render: OwnshipRenderState,
    pub controls: OwnshipControlModel,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OwnshipState {
    pub policy: OwnshipPolicy,
    pub resolved: ResolvedOwnshipState,
    pub render: OwnshipRenderState,
    pub controls: OwnshipControlModel,
    pub sources: Vec<OwnshipSourceStatus>,
}

impl Default for OwnshipState {
    fn default() -> Self {
        let resolved = ResolvedOwnshipState::default();
        Self {
            policy: OwnshipPolicy::default(),
            render: project_render_state(&resolved),
            controls: OwnshipControlModel {
                mode: resolved.mode,
                selection: OwnshipSelectionCommand::Auto,
                launcher_label: "No GPS".to_string(),
                launcher_symbol_id: None,
                launcher_tone: OwnshipControlTone::Unavailable,
                launcher_text_tone: OwnshipLauncherTextTone::Unavailable,
                sources: Vec::new(),
                situation_controls: situation_control_handler_for_mode(OwnshipMode::None)
                    .menu_items(),
                text_action: None,
                next_refresh_epoch_ms: None,
            },
            resolved,
            sources: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OwnshipSourceRegistration {
    pub source_id: OwnshipSourceId,
    pub source_kind: OwnshipSourceKind,
    pub display_name: String,
    pub selectable: bool,
    pub auto_eligible: bool,
    #[serde(default)]
    pub stale_after_ms: Option<i64>,
    #[serde(default)]
    pub power_state: Option<OwnshipSourcePowerState>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OwnshipSourceStatusUpdate {
    pub source_id: OwnshipSourceId,
    pub connection_state: SourceConnectionState,
    pub enabled: bool,
    pub status_label: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SituationControlInput {
    SkipBackward,
    FastRewind,
    FastForward,
    SkipForward,
    Pause,
    Resume,
}

pub fn register_source(
    state: &OwnshipState,
    registration: OwnshipSourceRegistration,
) -> OwnshipState {
    let mut next = state.clone();
    let stale_after_ms = registration
        .stale_after_ms
        .filter(|value| *value > 0)
        .unwrap_or_else(|| {
            if registration.source_kind == OwnshipSourceKind::LiveNetworkTrack {
                LIVE_NETWORK_STALE_AFTER_MS
            } else {
                DEFAULT_STALE_AFTER_MS
            }
        });
    match next
        .sources
        .iter_mut()
        .find(|source| source.source_id == registration.source_id)
    {
        Some(existing) => {
            existing.source_kind = registration.source_kind;
            existing.display_name = registration.display_name;
            existing.selectable = registration.selectable;
            existing.auto_eligible = registration.auto_eligible;
            existing.stale_after_ms = stale_after_ms;
            existing.set_power(registration.power_state);
        }
        None => next.sources.push(OwnshipSourceStatus {
            source_id: registration.source_id,
            source_kind: registration.source_kind,
            display_name: registration.display_name,
            connection_state: SourceConnectionState::Unavailable,
            last_event_time_epoch_ms: None,
            last_received_time_epoch_ms: None,
            stale_after_ms,
            selectable: registration.selectable,
            enabled: true,
            auto_eligible: registration.auto_eligible,
            active: false,
            provides_position: true,
            provides_heading: matches!(
                registration.source_kind,
                OwnshipSourceKind::ExternalAhrs
                    | OwnshipSourceKind::FlightPlanSimulator
                    | OwnshipSourceKind::BadAutopilot
            ),
            provides_track: !matches!(registration.source_kind, OwnshipSourceKind::ExternalAhrs),
            provides_speed: true,
            provides_altitude: matches!(
                registration.source_kind,
                OwnshipSourceKind::ExternalAhrs
                    | OwnshipSourceKind::FlightPlanSimulator
                    | OwnshipSourceKind::BadAutopilot
            ),
            status_label: "Unavailable".to_string(),
            power_state: registration.power_state,
            latest_sample: None,
            recent_samples: Vec::new(),
        }),
    }
    refresh(&next)
}

pub fn set_source_power_paused(
    state: &OwnshipState,
    source_id: &OwnshipSourceId,
    paused: bool,
) -> OwnshipState {
    let mut next = state.clone();
    let Some(source) = next
        .sources
        .iter_mut()
        .find(|source| source.source_id == *source_id && source.power_state.is_some())
    else {
        return next;
    };
    source.set_power(Some(if paused {
        OwnshipSourcePowerState::Paused
    } else {
        OwnshipSourcePowerState::Running
    }));
    if paused {
        next.policy.selection = OwnshipSelectionPolicy::Manual {
            source_id: source_id.clone(),
        };
    }
    refresh(&next)
}

pub fn set_source_power_sleeping(
    state: &OwnshipState,
    source_id: &OwnshipSourceId,
    sleeping: bool,
) -> OwnshipState {
    let mut next = state.clone();
    let Some(source) = next
        .sources
        .iter_mut()
        .find(|source| source.source_id == *source_id)
    else {
        return next;
    };
    source.set_power(match (source.power_state, sleeping) {
        (Some(OwnshipSourcePowerState::Running), true) => Some(OwnshipSourcePowerState::Sleeping),
        (Some(OwnshipSourcePowerState::Sleeping), false) => Some(OwnshipSourcePowerState::Running),
        (power_state, _) => power_state,
    });
    refresh(&next)
}

fn power_state_suspended(power_state: Option<OwnshipSourcePowerState>) -> bool {
    matches!(
        power_state,
        Some(OwnshipSourcePowerState::Paused | OwnshipSourcePowerState::Sleeping)
    )
}

pub fn update_source_status(
    state: &OwnshipState,
    update: OwnshipSourceStatusUpdate,
) -> OwnshipState {
    let mut next = state.clone();
    if let Some(source) = next
        .sources
        .iter_mut()
        .find(|source| source.source_id == update.source_id)
    {
        source.connection_state = update.connection_state;
        source.enabled = update.enabled;
        source.status_label = update.status_label;
        if !source.enabled || source.connection_state != SourceConnectionState::Connected {
            source.lose_device_fix();
        }
    }
    refresh(&next)
}

pub fn set_policy(state: &OwnshipState, policy: OwnshipPolicy) -> OwnshipState {
    let mut next = state.clone();
    next.policy = policy;
    refresh(&next)
}

pub fn select_source(state: &OwnshipState, selection: OwnshipSelectionCommand) -> OwnshipState {
    let mut next = state.clone();
    next.policy.selection = match selection {
        OwnshipSelectionCommand::Auto => OwnshipSelectionPolicy::Auto,
        OwnshipSelectionCommand::Source { source_id } => {
            OwnshipSelectionPolicy::Manual { source_id }
        }
    };
    refresh(&next)
}

pub fn push_sample(state: &OwnshipState, sample: SituationSample) -> OwnshipState {
    push_sample_at(state, sample, latest_receipt(state))
}

pub(crate) fn push_sample_at(
    state: &OwnshipState,
    sample: SituationSample,
    now_epoch_ms: i64,
) -> OwnshipState {
    let now_epoch_ms = now_epoch_ms.max(sample.received_time_epoch_ms);
    let mut next = state.clone();
    match next
        .sources
        .iter_mut()
        .find(|source| source.source_id == sample.source_id)
    {
        Some(source) => apply_sample(source, sample),
        None => {
            let mut source = OwnshipSourceStatus {
                source_id: sample.source_id.clone(),
                source_kind: sample.source_kind,
                display_name: sample.source_id.0.clone(),
                connection_state: SourceConnectionState::Connected,
                last_event_time_epoch_ms: None,
                last_received_time_epoch_ms: None,
                stale_after_ms: DEFAULT_STALE_AFTER_MS,
                selectable: true,
                enabled: true,
                auto_eligible: true,
                active: false,
                provides_position: sample.position.is_some(),
                provides_heading: sample.heading_deg_true.is_some(),
                provides_track: sample.track_deg_true.is_some(),
                provides_speed: sample.ground_speed_kt.is_some(),
                provides_altitude: sample.altitude_msl_ft.is_some()
                    || sample.pressure_altitude_ft.is_some(),
                status_label: "Connected".to_string(),
                power_state: None,
                latest_sample: None,
                recent_samples: Vec::new(),
            };
            apply_sample(&mut source, sample);
            next.sources.push(source);
        }
    }
    refresh_at(&next, now_epoch_ms)
}

fn apply_sample(source: &mut OwnshipSourceStatus, sample: SituationSample) {
    if sample.source_kind == OwnshipSourceKind::DeviceGps {
        if power_state_suspended(source.power_state)
            || source
                .last_event_time_epoch_ms
                .is_some_and(|last| sample.event_time_epoch_ms <= last)
        {
            return;
        }
        if source
            .expiry_epoch_ms()
            .is_some_and(|expires| sample.event_time_epoch_ms >= expires)
            || sample.altitude_msl_ft.is_none()
        {
            source.recent_samples.clear();
        }
        source.enabled = true;
    }
    source.source_kind = sample.source_kind;
    source.last_event_time_epoch_ms = Some(sample.event_time_epoch_ms);
    source.last_received_time_epoch_ms = Some(sample.received_time_epoch_ms);
    source.connection_state = SourceConnectionState::Connected;
    source.status_label = "Connected".to_string();
    source.provides_position = sample.position.is_some();
    source.provides_heading = sample.heading_deg_true.is_some();
    source.provides_track = sample.track_deg_true.is_some();
    source.provides_speed = sample.ground_speed_kt.is_some();
    source.provides_altitude =
        sample.altitude_msl_ft.is_some() || sample.pressure_altitude_ft.is_some();
    source.latest_sample = Some(sample.clone());
    source.recent_samples.push(sample);
    prune_recent_samples(source);
}

fn prune_recent_samples(source: &mut OwnshipSourceStatus) {
    let Some(latest_time) = source
        .latest_sample
        .as_ref()
        .map(|sample| sample.event_time_epoch_ms)
    else {
        source.recent_samples.clear();
        return;
    };
    source.recent_samples.retain(|sample| {
        latest_time
            .checked_sub(sample.event_time_epoch_ms)
            .is_some_and(|age_ms| (0..=VERTICAL_SPEED_HISTORY_RETENTION_MS).contains(&age_ms))
    });
}

fn latest_receipt(state: &OwnshipState) -> i64 {
    state
        .sources
        .iter()
        .filter_map(|source| source.last_received_time_epoch_ms)
        .max()
        .unwrap_or(0)
}

fn refresh(state: &OwnshipState) -> OwnshipState {
    refresh_at(state, latest_receipt(state))
}

pub fn refresh_at(state: &OwnshipState, now_epoch_ms: i64) -> OwnshipState {
    let mut next = state.clone();
    next.resolved = resolve_state(&next.policy, &mut next.sources, now_epoch_ms);
    next.render = project_render_state(&next.resolved);
    next.controls = project_controls(&next.policy, &next.sources, next.resolved.mode);
    next
}

fn resolve_state(
    policy: &OwnshipPolicy,
    sources: &mut [OwnshipSourceStatus],
    now_epoch_ms: i64,
) -> ResolvedOwnshipState {
    for source in sources.iter_mut() {
        source.active = false;
        if source.enabled
            && source.latest_sample.is_some()
            && source
                .expiry_epoch_ms()
                .is_some_and(|deadline| now_epoch_ms >= deadline)
        {
            source.lose_device_fix();
            source.connection_state = SourceConnectionState::Stale;
            source.status_label = "Stale".to_string();
        }
    }

    if let OwnshipSelectionPolicy::Manual { source_id } = &policy.selection {
        if let Some(source) = sources.iter().find(|source| {
            source.source_id == *source_id && power_state_suspended(source.power_state)
        }) {
            return ResolvedOwnshipState {
                banner_text: match source.power_state {
                    Some(OwnshipSourcePowerState::Sleeping) => "GPS SLEEPING".to_string(),
                    _ => "GPS PAUSED".to_string(),
                },
                ..ResolvedOwnshipState::none()
            };
        }
    }

    let selected = match &policy.selection {
        OwnshipSelectionPolicy::Manual { source_id } => sources.iter_mut().find(|source| {
            source.source_id == *source_id && source.selectable && source.has_live_position()
        }),
        OwnshipSelectionPolicy::Auto => {
            if let Some(found) = pick_by_priority(sources, &policy.source_priority, policy) {
                Some(found)
            } else {
                sources
                    .iter_mut()
                    .find(|source| is_candidate(source, policy))
            }
        }
    };

    let Some(source) = selected else {
        return ResolvedOwnshipState::none();
    };

    source.active = true;
    let sample = match source.latest_sample.as_ref() {
        Some(sample) => sample,
        None => return ResolvedOwnshipState::none(),
    };
    let position = match sample.position {
        Some(position) => position,
        None => return ResolvedOwnshipState::none(),
    };

    let mode = mode_for_kind(source.source_kind);
    let banner_text = match mode {
        OwnshipMode::None => "NO GPS POSITION".to_string(),
        OwnshipMode::Live => "LIVE POSITION".to_string(),
        OwnshipMode::Replay => "REPLAY".to_string(),
        OwnshipMode::Simulated => "SIMULATED POSITION".to_string(),
    };
    let banner_severity = match mode {
        OwnshipMode::None => OwnshipBannerSeverity::Warning,
        OwnshipMode::Live => OwnshipBannerSeverity::Info,
        OwnshipMode::Replay | OwnshipMode::Simulated => OwnshipBannerSeverity::Caution,
    };
    let kinematics = SituationKinematics {
        position,
        track_deg_true: sample.track_deg_true,
        heading_deg_true: sample.heading_deg_true,
        ground_speed_kt: sample.ground_speed_kt,
        altitude_msl_ft: sample.altitude_msl_ft,
        pressure_altitude_ft: sample.pressure_altitude_ft,
        vertical_speed_fpm: sample
            .vertical_speed_fpm
            .filter(|vertical_speed_fpm| vertical_speed_fpm.is_finite())
            .or_else(|| filtered_vertical_speed_fpm(source, sample)),
        event_time_epoch_ms: sample.event_time_epoch_ms,
    };

    ResolvedOwnshipState {
        mode,
        active_source_id: Some(source.source_id.clone()),
        active_source_kind: Some(source.source_kind),
        kinematics: Some(kinematics),
        banner_text,
        banner_severity,
        guidance_enabled: mode != OwnshipMode::None,
        sequencing_enabled: mode != OwnshipMode::None,
    }
}

fn pick_by_priority<'a>(
    sources: &'a mut [OwnshipSourceStatus],
    priority: &[OwnshipSourceId],
    policy: &OwnshipPolicy,
) -> Option<&'a mut OwnshipSourceStatus> {
    for source_id in priority {
        if let Some(index) = sources
            .iter()
            .position(|source| source.source_id == *source_id && is_candidate(source, policy))
        {
            return sources.get_mut(index);
        }
    }
    None
}

fn is_candidate(source: &OwnshipSourceStatus, policy: &OwnshipPolicy) -> bool {
    source.auto_eligible
        && source.has_live_position()
        && match mode_for_kind(source.source_kind) {
            OwnshipMode::Replay => policy.allow_auto_replay,
            OwnshipMode::Simulated => policy.allow_auto_simulated,
            OwnshipMode::Live | OwnshipMode::None => true,
        }
}

fn mode_for_kind(kind: OwnshipSourceKind) -> OwnshipMode {
    match kind {
        OwnshipSourceKind::DeviceGps
        | OwnshipSourceKind::ExternalGps
        | OwnshipSourceKind::ExternalAhrs => OwnshipMode::Live,
        OwnshipSourceKind::GpxPlayback | OwnshipSourceKind::AdsbTrackPlayback => {
            OwnshipMode::Replay
        }
        OwnshipSourceKind::LiveNetworkTrack => OwnshipMode::Live,
        OwnshipSourceKind::FlightPlanSimulator | OwnshipSourceKind::BadAutopilot => {
            OwnshipMode::Simulated
        }
    }
}

fn project_render_state(resolved: &ResolvedOwnshipState) -> OwnshipRenderState {
    let track_deg_true = resolved
        .kinematics
        .as_ref()
        .and_then(|kinematics| kinematics.track_deg_true);
    let orientation_deg = resolved
        .kinematics
        .as_ref()
        .and_then(|kinematics| kinematics.heading_deg_true.or(kinematics.track_deg_true));
    let speed_kt = resolved
        .kinematics
        .as_ref()
        .and_then(|kinematics| kinematics.ground_speed_kt);
    let altitude_msl_ft = resolved
        .kinematics
        .as_ref()
        .and_then(|kinematics| kinematics.altitude_msl_ft);
    let pressure_altitude_ft = resolved
        .kinematics
        .as_ref()
        .and_then(|kinematics| kinematics.pressure_altitude_ft);
    let terrain_altitude_bucket_ft =
        crate::terrain_altitude_bucket_ft(altitude_msl_ft.or(pressure_altitude_ft));

    OwnshipRenderState {
        altitude_intercept: None,
        mode: resolved.mode,
        banner_text: resolved.banner_text.clone(),
        banner_severity: resolved.banner_severity,
        draw_aircraft: resolved.kinematics.is_some(),
        draw_predictor: resolved.kinematics.is_some() && speed_kt.is_some(),
        draw_cdi: resolved.guidance_enabled,
        position: resolved
            .kinematics
            .as_ref()
            .map(|kinematics| kinematics.position),
        track_deg_true,
        orientation_deg,
        magnetic_variation_deg: None,
        speed_kt,
        altitude_msl_ft,
        pressure_altitude_ft,
        terrain_altitude_bucket_ft,
    }
}

fn filtered_vertical_speed_fpm(
    source: &OwnshipSourceStatus,
    latest: &SituationSample,
) -> Option<f64> {
    sample_altitude_ft(latest).filter(|altitude_ft| altitude_ft.is_finite())?;
    estimate_vertical_speed_fpm(
        source.recent_samples.iter().filter_map(|sample| {
            Some((
                sample.event_time_epoch_ms,
                sample_altitude_ft(sample)?,
                sample.vertical_accuracy_m,
            ))
        }),
        latest.event_time_epoch_ms,
    )
}

pub(crate) fn estimate_vertical_speed_fpm(
    samples: impl Iterator<Item = (i64, f64, Option<f64>)>,
    latest_epoch_ms: i64,
) -> Option<f64> {
    let points = samples
        .filter_map(|(time, altitude_ft, accuracy)| {
            let age_ms = latest_epoch_ms.checked_sub(time)?;
            if !(0..=VERTICAL_SPEED_HISTORY_RETENTION_MS).contains(&age_ms) {
                return None;
            }
            if !altitude_ft.is_finite() {
                return None;
            }
            let accuracy_m = accuracy
                .filter(|accuracy_m| accuracy_m.is_finite() && *accuracy_m > 0.0)
                .unwrap_or(VERTICAL_SPEED_DEFAULT_ACCURACY_M)
                .clamp(VERTICAL_SPEED_MIN_ACCURACY_M, VERTICAL_SPEED_MAX_ACCURACY_M);
            let recency_weight =
                2.0_f64.powf(-(age_ms as f64) / VERTICAL_SPEED_RECENCY_HALF_LIFE_MS);
            Some(VerticalSpeedPoint {
                time_seconds: -(age_ms as f64) / 1_000.0,
                altitude_ft,
                base_weight: recency_weight / accuracy_m.powi(2),
            })
        })
        .collect::<Vec<_>>();
    if points.len() < VERTICAL_SPEED_MIN_SAMPLES {
        return None;
    }
    let span_seconds = points.iter().map(|point| point.time_seconds).fold(
        (f64::INFINITY, f64::NEG_INFINITY),
        |(minimum, maximum), time| (minimum.min(time), maximum.max(time)),
    );
    if (span_seconds.1 - span_seconds.0) * 1_000.0 < VERTICAL_SPEED_MIN_SPAN_MS as f64 {
        return None;
    }

    let mut weights = points
        .iter()
        .map(|point| point.base_weight)
        .collect::<Vec<_>>();
    let mut fit = weighted_vertical_speed_fit(&points, &weights)?;
    for _ in 0..VERTICAL_SPEED_ROBUST_ITERATIONS {
        let residuals = points
            .iter()
            .map(|point| {
                (point.altitude_ft
                    - (fit.intercept_ft + fit.slope_ft_per_second * point.time_seconds))
                    .abs()
            })
            .collect::<Vec<_>>();
        let threshold_ft = (2.5 * median(&residuals)?).max(VERTICAL_SPEED_MIN_OUTLIER_THRESHOLD_FT);
        weights = points
            .iter()
            .zip(residuals)
            .map(|(point, residual_ft)| {
                point.base_weight * (threshold_ft / residual_ft.max(f64::EPSILON)).min(1.0)
            })
            .collect();
        fit = weighted_vertical_speed_fit(&points, &weights)?;
    }
    Some(fit.slope_ft_per_second * 60.0)
}

fn sample_altitude_ft(sample: &SituationSample) -> Option<f64> {
    sample.altitude_msl_ft.or(sample.pressure_altitude_ft)
}

struct VerticalSpeedPoint {
    time_seconds: f64,
    altitude_ft: f64,
    base_weight: f64,
}

struct VerticalSpeedFit {
    intercept_ft: f64,
    slope_ft_per_second: f64,
}

fn weighted_vertical_speed_fit(
    points: &[VerticalSpeedPoint],
    weights: &[f64],
) -> Option<VerticalSpeedFit> {
    if points.len() != weights.len() || points.is_empty() {
        return None;
    }
    let weight_sum = weights.iter().sum::<f64>();
    if !weight_sum.is_finite() || weight_sum <= 0.0 {
        return None;
    }
    let mean_time_seconds = points
        .iter()
        .zip(weights)
        .map(|(point, weight)| point.time_seconds * weight)
        .sum::<f64>()
        / weight_sum;
    let mean_altitude_ft = points
        .iter()
        .zip(weights)
        .map(|(point, weight)| point.altitude_ft * weight)
        .sum::<f64>()
        / weight_sum;
    let denominator = points
        .iter()
        .zip(weights)
        .map(|(point, weight)| weight * (point.time_seconds - mean_time_seconds).powi(2))
        .sum::<f64>();
    if !denominator.is_finite() || denominator <= 0.0 {
        return None;
    }
    let slope_ft_per_second = points
        .iter()
        .zip(weights)
        .map(|(point, weight)| {
            weight
                * (point.time_seconds - mean_time_seconds)
                * (point.altitude_ft - mean_altitude_ft)
        })
        .sum::<f64>()
        / denominator;
    if !slope_ft_per_second.is_finite() {
        return None;
    }
    Some(VerticalSpeedFit {
        intercept_ft: mean_altitude_ft - slope_ft_per_second * mean_time_seconds,
        slope_ft_per_second,
    })
}

fn median(values: &[f64]) -> Option<f64> {
    if values.is_empty() || values.iter().any(|value| !value.is_finite()) {
        return None;
    }
    let mut ordered = values.to_vec();
    ordered.sort_by(f64::total_cmp);
    let middle = ordered.len() / 2;
    if ordered.len().is_multiple_of(2) {
        Some((ordered[middle - 1] + ordered[middle]) / 2.0)
    } else {
        Some(ordered[middle])
    }
}

fn project_controls(
    policy: &OwnshipPolicy,
    sources: &[OwnshipSourceStatus],
    mode: OwnshipMode,
) -> OwnshipControlModel {
    let mut menu_sources = sources
        .iter()
        .filter(|source| source.selectable)
        .map(|source| project_source_menu_item(source, policy))
        .collect::<Vec<_>>();
    menu_sources.sort_by(|left, right| {
        source_menu_rank(left.source_kind)
            .cmp(&source_menu_rank(right.source_kind))
            .then_with(|| left.label.cmp(&right.label))
            .then_with(|| left.source_id.0.cmp(&right.source_id.0))
    });
    let selected = menu_sources.iter().find(|source| source.active).cloned();
    let selected_mode = selected
        .as_ref()
        .map(|source| mode_for_kind(source.source_kind))
        .unwrap_or(mode);
    let launcher_label = selected
        .as_ref()
        .map(|source| source.launcher_label.clone())
        .unwrap_or_else(|| "No GPS".to_string());
    let launcher_tone = selected
        .as_ref()
        .map(|source| source.tone)
        .unwrap_or(OwnshipControlTone::Unavailable);
    let launcher_text_tone = launcher_text_tone_for_control_tone(launcher_tone);

    OwnshipControlModel {
        mode,
        selection: match &policy.selection {
            OwnshipSelectionPolicy::Auto => OwnshipSelectionCommand::Auto,
            OwnshipSelectionPolicy::Manual { source_id } => OwnshipSelectionCommand::Source {
                source_id: source_id.clone(),
            },
        },
        launcher_label,
        launcher_symbol_id: selected
            .as_ref()
            .and_then(|source| match source.source_kind {
                OwnshipSourceKind::DeviceGps => Some("source_device".into()),
                OwnshipSourceKind::ExternalGps | OwnshipSourceKind::ExternalAhrs => {
                    Some("source_receiver".into())
                }
                OwnshipSourceKind::LiveNetworkTrack => Some("source_internet".into()),
                _ => None,
            }),
        launcher_tone,
        launcher_text_tone,
        sources: menu_sources,
        situation_controls: selected
            .as_ref()
            .filter(|source| source.power_state.is_some())
            .map(power_control_menu_items)
            .unwrap_or_else(|| situation_control_handler_for_mode(selected_mode).menu_items()),
        text_action: None,
        next_refresh_epoch_ms: next_source_refresh_epoch_ms(sources),
    }
}

fn project_source_menu_item(
    source: &OwnshipSourceStatus,
    policy: &OwnshipPolicy,
) -> OwnshipSourceMenuItem {
    let launcher_label = source_launcher_label(source);
    let enabled = source.selectable && source.enabled;
    OwnshipSourceMenuItem {
        source_id: source.source_id.clone(),
        source_kind: source.source_kind,
        label: source_menu_label(source),
        launcher_label,
        tone: source_control_tone(source),
        enabled,
        disabled_reason: (!enabled).then(|| source_disabled_reason(source)),
        active: source.active || source_selected_by_policy(source, policy),
        status_label: source.status_label.clone(),
        power_state: source.power_state,
        keep_tray_open_on_select: source.source_kind == OwnshipSourceKind::LiveNetworkTrack
            && source.connection_state == SourceConnectionState::Unavailable,
    }
}

fn power_control_menu_items(source: &OwnshipSourceMenuItem) -> Vec<SituationControlMenuItem> {
    let paused = power_state_suspended(source.power_state);
    vec![
        SituationControlMenuItem {
            input: SituationControlInput::Pause,
            label: "⏸".to_string(),
            enabled: !paused,
            disabled_reason: paused.then(|| "GPS is already paused.".to_string()),
        },
        SituationControlMenuItem {
            input: SituationControlInput::Resume,
            label: "▶".to_string(),
            enabled: paused,
            disabled_reason: (!paused).then(|| "GPS is already running.".to_string()),
        },
    ]
}

fn next_source_refresh_epoch_ms(sources: &[OwnshipSourceStatus]) -> Option<i64> {
    sources
        .iter()
        .filter(|source| {
            source.enabled
                && !power_state_suspended(source.power_state)
                && source.connection_state == SourceConnectionState::Connected
        })
        .filter_map(OwnshipSourceStatus::expiry_epoch_ms)
        .min()
}

fn source_disabled_reason(source: &OwnshipSourceStatus) -> String {
    if !source.selectable {
        return "This ownship source cannot be selected.".to_string();
    }
    if source.status_label.trim().is_empty() {
        "This ownship source is unavailable.".to_string()
    } else {
        source.status_label.clone()
    }
}

fn source_selected_by_policy(source: &OwnshipSourceStatus, policy: &OwnshipPolicy) -> bool {
    matches!(
        &policy.selection,
        OwnshipSelectionPolicy::Manual { source_id } if *source_id == source.source_id
    )
}

fn source_menu_label(source: &OwnshipSourceStatus) -> String {
    match source.source_kind {
        OwnshipSourceKind::DeviceGps => "GPS".to_string(),
        OwnshipSourceKind::ExternalGps => source.display_name.clone(),
        OwnshipSourceKind::ExternalAhrs => "AHARS".to_string(),
        OwnshipSourceKind::GpxPlayback | OwnshipSourceKind::AdsbTrackPlayback => {
            "Replay".to_string()
        }
        OwnshipSourceKind::LiveNetworkTrack => "ADS-B".to_string(),
        OwnshipSourceKind::FlightPlanSimulator => "Plan\nPreview".to_string(),
        OwnshipSourceKind::BadAutopilot => "Bad AP".to_string(),
    }
}

fn source_menu_rank(kind: OwnshipSourceKind) -> u8 {
    match kind {
        OwnshipSourceKind::DeviceGps | OwnshipSourceKind::ExternalGps => 0,
        OwnshipSourceKind::FlightPlanSimulator => 1,
        OwnshipSourceKind::GpxPlayback | OwnshipSourceKind::AdsbTrackPlayback => 2,
        OwnshipSourceKind::BadAutopilot => 3,
        OwnshipSourceKind::LiveNetworkTrack => 4,
        OwnshipSourceKind::ExternalAhrs => 5,
    }
}

trait SituationControlHandler {
    fn controls_enabled(&self) -> bool;

    fn disabled_reason(&self) -> Option<String> {
        (!self.controls_enabled()).then(|| {
            "Replay and plan preview controls are not available for this ownship source."
                .to_string()
        })
    }

    fn menu_items(&self) -> Vec<SituationControlMenuItem> {
        let enabled = self.controls_enabled();
        let disabled_reason = self.disabled_reason();
        vec![
            SituationControlMenuItem {
                input: SituationControlInput::SkipBackward,
                label: "⏮  <".to_string(),
                enabled,
                disabled_reason: disabled_reason.clone(),
            },
            SituationControlMenuItem {
                input: SituationControlInput::FastRewind,
                label: "⏪  (".to_string(),
                enabled,
                disabled_reason: disabled_reason.clone(),
            },
            SituationControlMenuItem {
                input: SituationControlInput::FastForward,
                label: "⏩  )".to_string(),
                enabled,
                disabled_reason: disabled_reason.clone(),
            },
            SituationControlMenuItem {
                input: SituationControlInput::SkipForward,
                label: "⏭  >".to_string(),
                enabled,
                disabled_reason,
            },
        ]
    }
}

struct DisabledSituationControlHandler;
struct ReplaySituationControlHandler;
struct PlanPreviewSituationControlHandler;

impl SituationControlHandler for DisabledSituationControlHandler {
    fn menu_items(&self) -> Vec<SituationControlMenuItem> {
        Vec::new()
    }
    fn controls_enabled(&self) -> bool {
        false
    }
}

impl SituationControlHandler for ReplaySituationControlHandler {
    fn controls_enabled(&self) -> bool {
        true
    }
}

impl SituationControlHandler for PlanPreviewSituationControlHandler {
    fn controls_enabled(&self) -> bool {
        true
    }
}

fn situation_control_handler_for_mode(mode: OwnshipMode) -> Box<dyn SituationControlHandler> {
    match mode {
        OwnshipMode::Replay => Box::new(ReplaySituationControlHandler),
        OwnshipMode::Simulated => Box::new(PlanPreviewSituationControlHandler),
        OwnshipMode::None | OwnshipMode::Live => Box::new(DisabledSituationControlHandler),
    }
}

fn source_launcher_label(source: &OwnshipSourceStatus) -> String {
    match source.power_state {
        Some(OwnshipSourcePowerState::Paused) => return "GPS PAUSED".to_string(),
        Some(OwnshipSourcePowerState::Sleeping) => return "GPS SLEEPING".to_string(),
        _ => {}
    }
    match source.source_kind {
        OwnshipSourceKind::DeviceGps => gps_launcher_label(source).to_string(),
        OwnshipSourceKind::ExternalGps => {
            format!("{}: {}", source.display_name, gps_launcher_label(source))
        }
        OwnshipSourceKind::ExternalAhrs => "AHARS".to_string(),
        OwnshipSourceKind::GpxPlayback => format!("Replay: {}", gps_launcher_label(source)),
        OwnshipSourceKind::AdsbTrackPlayback => "Replay".to_string(),
        OwnshipSourceKind::LiveNetworkTrack => "ADS-B".to_string(),
        OwnshipSourceKind::FlightPlanSimulator => "Plan Preview".to_string(),
        OwnshipSourceKind::BadAutopilot => "Bad AP".to_string(),
    }
}

fn gps_launcher_label(source: &OwnshipSourceStatus) -> &'static str {
    if source.has_live_position() {
        "GPS"
    } else {
        "No GPS"
    }
}

fn source_control_tone(source: &OwnshipSourceStatus) -> OwnshipControlTone {
    if !source.enabled {
        return OwnshipControlTone::Unavailable;
    }
    if power_state_suspended(source.power_state) {
        return OwnshipControlTone::Neutral;
    }
    match source.source_kind {
        OwnshipSourceKind::DeviceGps | OwnshipSourceKind::ExternalGps => {
            if gps_launcher_label(source) == "GPS" {
                OwnshipControlTone::Ready
            } else {
                OwnshipControlTone::Unavailable
            }
        }
        OwnshipSourceKind::GpxPlayback => {
            if gps_launcher_label(source) == "GPS" {
                OwnshipControlTone::Neutral
            } else {
                OwnshipControlTone::Unavailable
            }
        }
        OwnshipSourceKind::ExternalAhrs
        | OwnshipSourceKind::AdsbTrackPlayback
        | OwnshipSourceKind::LiveNetworkTrack
        | OwnshipSourceKind::FlightPlanSimulator
        | OwnshipSourceKind::BadAutopilot => OwnshipControlTone::Neutral,
    }
}

fn launcher_text_tone_for_control_tone(tone: OwnshipControlTone) -> OwnshipLauncherTextTone {
    match tone {
        OwnshipControlTone::Unavailable => OwnshipLauncherTextTone::Unavailable,
        OwnshipControlTone::Ready | OwnshipControlTone::Neutral => OwnshipLauncherTextTone::Normal,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn render_state_keeps_ground_track_separate_from_heading_orientation() {
        let render = project_render_state(&ResolvedOwnshipState {
            mode: OwnshipMode::Live,
            active_source_id: Some(OwnshipSourceId("gps".to_string())),
            active_source_kind: Some(OwnshipSourceKind::ExternalAhrs),
            kinematics: Some(SituationKinematics {
                position: LatLon {
                    lat: 47.0,
                    lon: -122.0,
                },
                track_deg_true: Some(42.0),
                heading_deg_true: Some(47.0),
                ground_speed_kt: Some(120.0),
                altitude_msl_ft: None,
                pressure_altitude_ft: None,
                vertical_speed_fpm: None,
                event_time_epoch_ms: 1_000,
            }),
            banner_text: "AHRS".to_string(),
            banner_severity: OwnshipBannerSeverity::Info,
            guidance_enabled: true,
            sequencing_enabled: true,
        });

        assert_eq!(render.track_deg_true, Some(42.0));
        assert_eq!(render.orientation_deg, Some(47.0));
    }

    #[test]
    fn stale_or_missing_sources_resolve_to_none() {
        let state = push_sample(
            &OwnshipState::default(),
            SituationSample {
                source_id: OwnshipSourceId("gps".to_string()),
                source_kind: OwnshipSourceKind::DeviceGps,
                event_time_epoch_ms: 10_000,
                received_time_epoch_ms: 10_000,
                position: Some(LatLon {
                    lat: 47.0,
                    lon: -122.0,
                }),
                horizontal_accuracy_m: None,
                vertical_accuracy_m: None,
                track_deg_true: Some(90.0),
                heading_deg_true: None,
                ground_speed_kt: Some(120.0),
                altitude_msl_ft: None,
                pressure_altitude_ft: None,
                vertical_speed_fpm: None,
            },
        );
        let state = push_sample(
            &state,
            SituationSample {
                source_id: OwnshipSourceId("other".to_string()),
                source_kind: OwnshipSourceKind::DeviceGps,
                event_time_epoch_ms: 10_000 + DEFAULT_STALE_AFTER_MS + 1,
                received_time_epoch_ms: 10_000 + DEFAULT_STALE_AFTER_MS + 1,
                position: None,
                horizontal_accuracy_m: None,
                vertical_accuracy_m: None,
                track_deg_true: None,
                heading_deg_true: None,
                ground_speed_kt: None,
                altitude_msl_ft: None,
                pressure_altitude_ft: None,
                vertical_speed_fpm: None,
            },
        );

        assert_eq!(state.resolved.mode, OwnshipMode::None);
        assert_eq!(state.resolved.banner_text, "NO GPS POSITION");
        assert!(!state.render.draw_aircraft);
        assert!(!state.render.draw_cdi);
    }

    #[test]
    fn selected_unavailable_gps_uses_unavailable_launcher_text_tone() {
        let state = register_source(
            &OwnshipState::default(),
            OwnshipSourceRegistration {
                source_id: OwnshipSourceId("gps".to_string()),
                source_kind: OwnshipSourceKind::DeviceGps,
                display_name: "GPS".to_string(),
                selectable: true,
                auto_eligible: true,
                stale_after_ms: None,
                power_state: None,
            },
        );
        let state = update_source_status(
            &state,
            OwnshipSourceStatusUpdate {
                source_id: OwnshipSourceId("gps".to_string()),
                connection_state: SourceConnectionState::Searching,
                enabled: true,
                status_label: "Searching".to_string(),
            },
        );
        let state = select_source(
            &state,
            OwnshipSelectionCommand::Source {
                source_id: OwnshipSourceId("gps".to_string()),
            },
        );

        assert_eq!(state.controls.launcher_label, "No GPS");
        assert_eq!(
            state.controls.launcher_text_tone,
            OwnshipLauncherTextTone::Unavailable
        );
    }

    #[test]
    fn pausing_gps_keeps_it_selected_and_removes_live_ownship() {
        let source_id = OwnshipSourceId("gps".to_string());
        let state = register_source(
            &OwnshipState::default(),
            OwnshipSourceRegistration {
                source_id: source_id.clone(),
                source_kind: OwnshipSourceKind::DeviceGps,
                display_name: "GPS".to_string(),
                selectable: true,
                auto_eligible: true,
                stale_after_ms: None,
                power_state: Some(OwnshipSourcePowerState::Running),
            },
        );
        let state = push_sample(
            &state,
            SituationSample {
                source_id: source_id.clone(),
                source_kind: OwnshipSourceKind::DeviceGps,
                event_time_epoch_ms: 1_000,
                received_time_epoch_ms: 1_000,
                position: Some(LatLon {
                    lat: 47.0,
                    lon: -122.0,
                }),
                horizontal_accuracy_m: None,
                vertical_accuracy_m: None,
                track_deg_true: Some(90.0),
                heading_deg_true: None,
                ground_speed_kt: Some(120.0),
                altitude_msl_ft: Some(2_000.0),
                pressure_altitude_ft: None,
                vertical_speed_fpm: None,
            },
        );

        let paused = set_source_power_paused(&state, &source_id, true);

        assert_eq!(
            paused.policy.selection,
            OwnshipSelectionPolicy::Manual {
                source_id: source_id.clone(),
            }
        );
        assert_eq!(paused.resolved.mode, OwnshipMode::None);
        assert_eq!(paused.resolved.banner_text, "GPS PAUSED");
        assert_eq!(paused.controls.launcher_label, "GPS PAUSED");
        assert!(paused.controls.sources[0].active);
        assert!(!paused.render.draw_aircraft);
        assert_eq!(
            paused
                .controls
                .situation_controls
                .iter()
                .filter(|control| control.enabled)
                .map(|control| control.input)
                .collect::<Vec<_>>(),
            vec![SituationControlInput::Resume]
        );

        let resumed = set_source_power_paused(&paused, &source_id, false);
        assert!(!resumed.render.draw_aircraft);
        assert_eq!(resumed.controls.launcher_label, "No GPS");
        let fresh = push_sample(&resumed, sample_with_altitude("gps", 2_000, 2_000.0, None));
        assert_eq!(fresh.resolved.mode, OwnshipMode::Live);
        assert_eq!(fresh.controls.launcher_label, "GPS");
        assert!(fresh.render.draw_aircraft);
    }

    #[test]
    fn inactivity_sleep_is_transient_and_cannot_resume_a_user_pause() {
        let source_id = OwnshipSourceId("gps".to_string());
        let state = register_source(
            &OwnshipState::default(),
            OwnshipSourceRegistration {
                source_id: source_id.clone(),
                source_kind: OwnshipSourceKind::DeviceGps,
                display_name: "GPS".to_string(),
                selectable: true,
                auto_eligible: true,
                stale_after_ms: None,
                power_state: Some(OwnshipSourcePowerState::Running),
            },
        );
        let state = select_source(
            &state,
            OwnshipSelectionCommand::Source {
                source_id: source_id.clone(),
            },
        );

        let sleeping = set_source_power_sleeping(&state, &source_id, true);
        assert_eq!(
            sleeping.sources[0].power_state,
            Some(OwnshipSourcePowerState::Sleeping)
        );
        assert_eq!(sleeping.resolved.banner_text, "GPS SLEEPING");
        assert_eq!(sleeping.controls.launcher_label, "GPS SLEEPING");

        let awake = set_source_power_sleeping(&sleeping, &source_id, false);
        assert_eq!(
            awake.sources[0].power_state,
            Some(OwnshipSourcePowerState::Running)
        );

        let manually_paused = set_source_power_paused(&sleeping, &source_id, true);
        let still_paused = set_source_power_sleeping(&manually_paused, &source_id, false);
        assert_eq!(
            still_paused.sources[0].power_state,
            Some(OwnshipSourcePowerState::Paused)
        );
        assert_eq!(still_paused.resolved.banner_text, "GPS PAUSED");
    }

    #[test]
    fn gps_survives_seven_second_gaps_but_expires_after_ten_seconds() {
        let state = push_sample(
            &OwnshipState::default(),
            SituationSample {
                source_id: OwnshipSourceId("gps".to_string()),
                source_kind: OwnshipSourceKind::DeviceGps,
                event_time_epoch_ms: 1_000,
                received_time_epoch_ms: 1_000,
                position: Some(LatLon {
                    lat: 47.0,
                    lon: -122.0,
                }),
                horizontal_accuracy_m: None,
                vertical_accuracy_m: None,
                track_deg_true: Some(90.0),
                heading_deg_true: None,
                ground_speed_kt: Some(120.0),
                altitude_msl_ft: None,
                pressure_altitude_ft: None,
                vertical_speed_fpm: None,
            },
        );
        assert_eq!(state.controls.next_refresh_epoch_ms, Some(11_001));
        assert_eq!(state.resolved.mode, OwnshipMode::Live);

        for now in [7_000, 8_000, 11_000] {
            let live = refresh_at(&state, now);
            assert_eq!(live.resolved.mode, OwnshipMode::Live);
            assert!(live.render.draw_aircraft);
            assert_eq!(live.controls.launcher_label, "GPS");
            assert_eq!(live.controls.next_refresh_epoch_ms, Some(11_001));
        }

        let stale = refresh_at(&state, 11_001);

        assert_eq!(stale.resolved.mode, OwnshipMode::None);
        assert_eq!(
            stale.sources[0].connection_state,
            SourceConnectionState::Stale
        );
        assert!(!stale.render.draw_aircraft);
        assert_eq!(stale.controls.next_refresh_epoch_ms, None);
    }

    #[test]
    fn gnss_input_preserves_measurement_time_and_independent_fields() {
        let mut raw = serde_json::json!({
            "kind":"gnss","delivered_epoch_ms":500_000,"delivered_elapsed_ms":14_000,
            "fix":{"source_id":"android-gps","fix_elapsed_ms":10_000,"callback_elapsed_ms":10_020,
                   "fix_utc_epoch_ms":98_123_456,"latitude":47.67845,"longitude":-122.30912,
                   "horizontal_accuracy_m":5.0,"ellipsoid_altitude_m":77.6,"ellipsoid_accuracy_m":1.0,
                   "msl_altitude_m":100.34946,"msl_accuracy_m":0.64,"msl_from_geoid":false,
                   "speed_mps":10.0,"bearing_deg":42.0,"mock":false}
        });
        let decode = |value: &serde_json::Value| {
            SituationSample::from_native(&serde_json::from_value(value.clone()).unwrap())
        };
        let sample = decode(&raw).unwrap();
        assert_eq!(sample.event_time_epoch_ms, 496_000);
        assert_eq!(sample.received_time_epoch_ms, 500_000);
        assert!((sample.altitude_msl_ft.unwrap() - 329.2305).abs() < 0.001);
        assert_eq!(sample.vertical_accuracy_m, Some(0.64));
        assert_eq!(sample.pressure_altitude_ft, None);
        assert_eq!(sample.track_deg_true, Some(42.0));
        assert_eq!(sample.heading_deg_true, None);
        assert!((sample.ground_speed_kt.unwrap() - 19.43844).abs() < 0.0001);
        let state = push_sample(&OwnshipState::default(), sample);
        assert_eq!(state.controls.next_refresh_epoch_ms, Some(506_001));

        // Missing MSL must not reuse the previous altitude or substitute HAE.
        raw["fix"]["msl_altitude_m"] = serde_json::Value::Null;
        raw["fix"]["fix_elapsed_ms"] = 10_010.into();
        raw["fix"]["speed_mps"] = (-1).into();
        let horizontal = decode(&raw).unwrap();
        assert_eq!(horizontal.vertical_accuracy_m, None);
        let state = push_sample(&state, horizontal);
        assert!(state.render.draw_aircraft);
        assert_eq!(state.render.altitude_msl_ft, None);
        assert_eq!(state.render.speed_kt, None);
        assert!(state.resolved.guidance_enabled);

        for (field, invalid) in [
            ("latitude", 91),
            ("longitude", -181),
            ("horizontal_accuracy_m", -1),
            ("fix_elapsed_ms", 0),
            ("fix_elapsed_ms", 10_021),
            ("callback_elapsed_ms", 14_001),
        ] {
            let mut bad = raw.clone();
            bad["fix"][field] = invalid.into();
            assert!(decode(&bad).is_none(), "{field}={invalid}");
        }
    }

    #[test]
    fn delayed_device_fixes_do_not_extend_navigation_past_the_measurement_deadline() {
        let mut fix = sample_with_altitude("gps", 1_000, 100.0, None);
        fix.received_time_epoch_ms = 9_000;
        let state = push_sample(&OwnshipState::default(), fix.clone());
        assert!(state.render.draw_aircraft);
        assert_eq!(state.controls.next_refresh_epoch_ms, Some(11_001));
        let lost = refresh_at(&state, 11_001);
        assert!(!lost.render.draw_aircraft);
        assert!(!lost.resolved.sequencing_enabled);

        // Even a newly delivered location is useless if it sat in a queue.
        fix.event_time_epoch_ms = 2_000;
        fix.received_time_epoch_ms = 16_000;
        let late = push_sample(&lost, fix);
        assert!(!late.render.draw_aircraft);
        assert!(!late.resolved.guidance_enabled);
        assert_eq!(late.controls.next_refresh_epoch_ms, None);
        let recovered = push_sample(&late, sample_with_altitude("gps", 17_000, 500.0, None));
        assert!(recovered.render.draw_aircraft);
        assert_eq!(recovered.render.altitude_msl_ft, Some(500.0));
        assert_eq!(
            recovered.resolved.kinematics.unwrap().vertical_speed_fpm,
            None
        );
    }

    #[test]
    fn out_of_order_device_fix_cannot_move_the_airplane_backwards() {
        let current = sample_with_altitude("gps", 2_000, 100.0, None);
        let mut previous = sample_with_altitude("gps", 1_000, 99.0, None);
        previous.received_time_epoch_ms = 3_000;
        previous.position.as_mut().unwrap().lat = 42.0;
        let state = push_sample(&OwnshipState::default(), current.clone());
        let next = push_sample(&state, previous);
        assert_eq!(next.render.position, current.position);
        assert_eq!(next.controls.next_refresh_epoch_ms, Some(12_001));
    }

    #[test]
    fn source_registration_can_align_freshness_with_its_polling_policy() {
        let state = register_source(
            &OwnshipState::default(),
            OwnshipSourceRegistration {
                source_id: OwnshipSourceId("network".to_string()),
                source_kind: OwnshipSourceKind::LiveNetworkTrack,
                display_name: "Network".to_string(),
                selectable: true,
                auto_eligible: false,
                stale_after_ms: Some(120_000),
                power_state: None,
            },
        );

        assert_eq!(state.sources[0].stale_after_ms, 120_000);
    }

    #[test]
    fn connected_gps_uses_normal_launcher_text_tone() {
        let state = push_sample(
            &OwnshipState::default(),
            SituationSample {
                source_id: OwnshipSourceId("gps".to_string()),
                source_kind: OwnshipSourceKind::DeviceGps,
                event_time_epoch_ms: 1_000,
                received_time_epoch_ms: 1_000,
                position: Some(LatLon {
                    lat: 47.0,
                    lon: -122.0,
                }),
                horizontal_accuracy_m: None,
                vertical_accuracy_m: None,
                track_deg_true: Some(90.0),
                heading_deg_true: None,
                ground_speed_kt: Some(120.0),
                altitude_msl_ft: None,
                pressure_altitude_ft: None,
                vertical_speed_fpm: None,
            },
        );

        assert_eq!(state.controls.launcher_label, "GPS");
        assert_eq!(
            state.controls.launcher_text_tone,
            OwnshipLauncherTextTone::Normal
        );
    }

    #[test]
    fn searching_gps_stops_projecting_position_immediately() {
        let state = push_sample(
            &OwnshipState::default(),
            SituationSample {
                source_id: OwnshipSourceId("gps".to_string()),
                source_kind: OwnshipSourceKind::DeviceGps,
                event_time_epoch_ms: 1_000,
                received_time_epoch_ms: 1_000,
                position: Some(LatLon {
                    lat: 47.0,
                    lon: -122.0,
                }),
                horizontal_accuracy_m: None,
                vertical_accuracy_m: None,
                track_deg_true: Some(90.0),
                heading_deg_true: None,
                ground_speed_kt: Some(120.0),
                altitude_msl_ft: Some(1_000.0),
                pressure_altitude_ft: None,
                vertical_speed_fpm: None,
            },
        );
        let state = select_source(
            &state,
            OwnshipSelectionCommand::Source {
                source_id: OwnshipSourceId("gps".to_string()),
            },
        );
        assert_eq!(state.controls.launcher_label, "GPS");
        assert!(state.render.draw_aircraft);

        let state = update_source_status(
            &state,
            OwnshipSourceStatusUpdate {
                source_id: OwnshipSourceId("gps".to_string()),
                connection_state: SourceConnectionState::Searching,
                enabled: true,
                status_label: "Searching".to_string(),
            },
        );

        assert_eq!(state.controls.launcher_label, "No GPS");
        assert_eq!(
            state.controls.launcher_text_tone,
            OwnshipLauncherTextTone::Unavailable
        );
        assert_eq!(state.resolved.mode, OwnshipMode::None);
        assert!(!state.render.draw_aircraft);
        assert!(!state.render.draw_cdi);
    }

    #[test]
    fn manual_selection_does_not_fall_back() {
        let state = push_sample(
            &OwnshipState::default(),
            SituationSample {
                source_id: OwnshipSourceId("gps".to_string()),
                source_kind: OwnshipSourceKind::DeviceGps,
                event_time_epoch_ms: 1_000,
                received_time_epoch_ms: 1_000,
                position: Some(LatLon {
                    lat: 47.0,
                    lon: -122.0,
                }),
                horizontal_accuracy_m: None,
                vertical_accuracy_m: None,
                track_deg_true: Some(90.0),
                heading_deg_true: None,
                ground_speed_kt: Some(120.0),
                altitude_msl_ft: None,
                pressure_altitude_ft: None,
                vertical_speed_fpm: None,
            },
        );
        let state = push_sample(
            &state,
            SituationSample {
                source_id: OwnshipSourceId("sim".to_string()),
                source_kind: OwnshipSourceKind::FlightPlanSimulator,
                event_time_epoch_ms: 2_000,
                received_time_epoch_ms: 2_000,
                position: Some(LatLon {
                    lat: 48.0,
                    lon: -123.0,
                }),
                horizontal_accuracy_m: None,
                vertical_accuracy_m: None,
                track_deg_true: Some(180.0),
                heading_deg_true: Some(180.0),
                ground_speed_kt: Some(100.0),
                altitude_msl_ft: None,
                pressure_altitude_ft: None,
                vertical_speed_fpm: None,
            },
        );
        let state = set_policy(
            &state,
            OwnshipPolicy {
                selection: OwnshipSelectionPolicy::Manual {
                    source_id: OwnshipSourceId("gps".to_string()),
                },
                source_priority: Vec::new(),
                allow_auto_replay: false,
                allow_auto_simulated: false,
            },
        );
        let state = push_sample(
            &state,
            SituationSample {
                source_id: OwnshipSourceId("clock".to_string()),
                source_kind: OwnshipSourceKind::LiveNetworkTrack,
                event_time_epoch_ms: 1_000 + DEFAULT_STALE_AFTER_MS + 1,
                received_time_epoch_ms: 1_000 + DEFAULT_STALE_AFTER_MS + 1,
                position: None,
                horizontal_accuracy_m: None,
                vertical_accuracy_m: None,
                track_deg_true: None,
                heading_deg_true: None,
                ground_speed_kt: None,
                altitude_msl_ft: None,
                pressure_altitude_ft: None,
                vertical_speed_fpm: None,
            },
        );

        assert_eq!(state.resolved.mode, OwnshipMode::None);
    }

    #[test]
    fn manual_selection_can_use_selectable_non_auto_source() {
        let state = register_source(
            &OwnshipState::default(),
            OwnshipSourceRegistration {
                source_id: OwnshipSourceId("sim".to_string()),
                source_kind: OwnshipSourceKind::FlightPlanSimulator,
                display_name: "Sim".to_string(),
                selectable: true,
                auto_eligible: false,
                stale_after_ms: None,
                power_state: None,
            },
        );
        let state = push_sample(
            &state,
            SituationSample {
                source_id: OwnshipSourceId("sim".to_string()),
                source_kind: OwnshipSourceKind::FlightPlanSimulator,
                event_time_epoch_ms: 2_000,
                received_time_epoch_ms: 2_000,
                position: Some(LatLon {
                    lat: 48.676,
                    lon: -122.86,
                }),
                horizontal_accuracy_m: None,
                vertical_accuracy_m: None,
                track_deg_true: Some(315.0),
                heading_deg_true: Some(315.0),
                ground_speed_kt: Some(120.0),
                altitude_msl_ft: Some(1_000.0),
                pressure_altitude_ft: None,
                vertical_speed_fpm: None,
            },
        );
        let state = select_source(
            &state,
            OwnshipSelectionCommand::Source {
                source_id: OwnshipSourceId("sim".to_string()),
            },
        );

        assert_eq!(
            state.resolved.active_source_id,
            Some(OwnshipSourceId("sim".to_string()))
        );
        assert_eq!(state.resolved.mode, OwnshipMode::Simulated);
        assert_eq!(state.render.terrain_altitude_bucket_ft, Some(1_000.0));
    }

    #[test]
    fn situation_ring_candidates_are_core_owned() {
        let candidates = situation_ring_candidates();

        assert_eq!(candidates.first().unwrap().label, "500ft");
        assert_eq!(candidates.last().unwrap().label, "800nm");
        assert!(candidates
            .iter()
            .any(|candidate| candidate.label == "1.5nm"));
        assert!(candidates
            .windows(2)
            .all(|pair| pair[0].radius_nm < pair[1].radius_nm));
    }

    #[test]
    fn vertical_speed_prefers_native_sample_value() {
        let state = push_sample(
            &OwnshipState::default(),
            sample_with_altitude("gps", 1_000, 3_000.0, Some(450.0)),
        );
        let state = push_sample(
            &state,
            sample_with_altitude("gps", 7_000, 3_600.0, Some(500.0)),
        );

        assert_eq!(
            state
                .resolved
                .kinematics
                .as_ref()
                .and_then(|kinematics| kinematics.vertical_speed_fpm),
            Some(500.0)
        );
    }

    #[test]
    fn vertical_speed_is_derived_from_meter_quantized_altitude_history() {
        let mut state = OwnshipState::default();
        for second in 0..=20 {
            let altitude_ft = 3_000.0 + second as f64 * 500.0 / 60.0;
            let quantized_altitude_ft = (altitude_ft / FEET_PER_METER).round() * FEET_PER_METER;
            state = push_sample(
                &state,
                sample_with_altitude_and_accuracy(
                    "gps",
                    second * 1_000,
                    quantized_altitude_ft,
                    Some(3.0),
                    None,
                ),
            );
        }

        let vertical_speed_fpm = state
            .resolved
            .kinematics
            .as_ref()
            .and_then(|kinematics| kinematics.vertical_speed_fpm)
            .unwrap();
        assert!((vertical_speed_fpm - 500.0).abs() < 15.0);
    }

    #[test]
    fn vertical_speed_rejects_trace_shaped_low_confidence_altitude_excursion() {
        let mut state = OwnshipState::default();
        for second in 0..=20 {
            let is_bad_fix = second == 14;
            state = push_sample(
                &state,
                sample_with_altitude_and_accuracy(
                    "gps",
                    second * 1_000,
                    if is_bad_fix { 111.8 } else { 51.0 } * FEET_PER_METER,
                    Some(if is_bad_fix { 20.0 } else { 1.0 }),
                    None,
                ),
            );
        }

        let vertical_speed_fpm = state
            .resolved
            .kinematics
            .as_ref()
            .and_then(|kinematics| kinematics.vertical_speed_fpm)
            .unwrap();
        assert!(vertical_speed_fpm.abs() < 5.0);
    }

    #[test]
    fn vertical_speed_waits_for_enough_altitude_history() {
        let state = push_sample(
            &OwnshipState::default(),
            sample_with_altitude("gps", 1_000, 3_000.0, None),
        );
        let state = push_sample(&state, sample_with_altitude("gps", 2_000, 3_010.0, None));

        assert_eq!(
            state
                .resolved
                .kinematics
                .as_ref()
                .and_then(|kinematics| kinematics.vertical_speed_fpm),
            None
        );
    }

    fn sample_with_altitude(
        source_id: &str,
        event_time_epoch_ms: i64,
        altitude_msl_ft: f64,
        vertical_speed_fpm: Option<f64>,
    ) -> SituationSample {
        sample_with_altitude_and_accuracy(
            source_id,
            event_time_epoch_ms,
            altitude_msl_ft,
            None,
            vertical_speed_fpm,
        )
    }

    fn sample_with_altitude_and_accuracy(
        source_id: &str,
        event_time_epoch_ms: i64,
        altitude_msl_ft: f64,
        vertical_accuracy_m: Option<f64>,
        vertical_speed_fpm: Option<f64>,
    ) -> SituationSample {
        SituationSample {
            source_id: OwnshipSourceId(source_id.to_string()),
            source_kind: OwnshipSourceKind::DeviceGps,
            event_time_epoch_ms,
            received_time_epoch_ms: event_time_epoch_ms,
            position: Some(LatLon {
                lat: 47.0,
                lon: -122.0,
            }),
            horizontal_accuracy_m: None,
            vertical_accuracy_m,
            track_deg_true: Some(90.0),
            heading_deg_true: None,
            ground_speed_kt: Some(120.0),
            altitude_msl_ft: Some(altitude_msl_ft),
            pressure_altitude_ft: None,
            vertical_speed_fpm,
        }
    }
}
