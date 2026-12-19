// SPDX-FileCopyrightText: 2026 Aerobag contributors
//
// SPDX-License-Identifier: AGPL-3.0-or-later

use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum UiInvalidation {
    NavData,
    SessionSnapshot,
    RasterTiles,
    MapOverlay,
    NexradOverlay,
    TerrainOverlay,
    FlightPlanRoute,
    DebugPanel,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum UiNavigationPageId {
    Map,
    Charts,
    FlightPlan,
    AltitudePlanner,
    DataStatus,
    Settings,
    Home,
    OfflinePackages,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct UiNavigationPageOption {
    pub id: UiNavigationPageId,
    pub label: String,
    pub launcher_label: String,
    pub chart_or_plate_return_target: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct UiNavigationPageState {
    pub options: Vec<UiNavigationPageOption>,
    pub max_history_depth: usize,
    pub default_chart_or_plate_return_target: UiNavigationPageId,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum FlightPlanControlId {
    OpenActivePlan,
    OpenStandbyPlan,
    ToggleOpenPlan,
    SwapPlans,
    CopyActiveToStandby,
    ClearStandby,
    ActivateNextLeg,
    Redo,
    RestoreDirectTo,
    StartNavigation,
    StopNavigation,
    ToggleSequencingSuspension,
    Undo,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum FlightPlanSlot {
    #[default]
    Active,
    Standby,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct FlightPlanControlUiView {
    pub id: FlightPlanControlId,
    pub symbol_id: String,
    pub label: String,
    pub enabled: bool,
    pub selected: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub disabled_reason: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum FlightDataCellTone {
    #[default]
    Planned,
    Passed,
    Active,
}

impl FlightDataCellTone {
    pub fn is_planned(&self) -> bool {
        matches!(self, Self::Planned)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum FlightEstimateKind {
    #[default]
    Basic,
    Modeled,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct FlightDataCellAction {
    pub action_id: String,
    pub accessibility_label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub symbol_id: Option<String>,
}

impl FlightEstimateKind {
    pub fn is_basic(&self) -> bool {
        matches!(self, Self::Basic)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct FlightDataCell {
    pub id: String,
    pub label: String,
    pub value: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub action: Option<FlightDataCellAction>,
    #[serde(default, skip_serializing_if = "FlightDataCellTone::is_planned")]
    pub tone: FlightDataCellTone,
    #[serde(default, skip_serializing_if = "FlightEstimateKind::is_basic")]
    pub estimate_kind: FlightEstimateKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attention: Option<FlightDataAttention>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct FlightDataAttention {
    pub message: String,
    pub highlighted: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct FlightDataColumn {
    pub id: String,
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub action_id: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct FlightDataBannerModel {
    pub cells: Vec<FlightDataCell>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub editor: Option<FlightDataEditor>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct FlightDataEditor {
    pub id: String,
    pub title: Option<String>,
    pub help_text: Option<String>,
    pub show_input: bool,
    /// Accessible input name, not another visible heading.
    pub label: String,
    pub unit: String,
    pub input: String,
    pub input_revision: u64,
    pub input_correction: Option<FlightDataInputCorrection>,
    pub error: Option<String>,
    pub notice: String,
    pub detail: Option<String>,
    pub warning: Option<String>,
    pub action_groups: Vec<Vec<FlightDataEditorAction>>,
    #[serde(default)]
    pub action_layout: FlightDataActionLayout,
    pub dismiss_action_id: String,
    pub close_label: String,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum FlightDataActionLayout {
    #[default]
    Rows,
    Columns,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct FlightDataInputCorrection {
    /// Apply only to this exact local edit buffer, never to newer typing.
    pub source: String,
    /// UTF-16 offsets, matching native and browser text selections.
    pub start: u32,
    pub end: u32,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct FlightPlanWeatherBadgeUiView {
    pub flight_category: String,
    pub ceiling_amount: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct FlightDataEditorAction {
    pub id: String,
    pub label: String,
    pub enabled: bool,
    pub selected: bool,
    pub secondary_label: Option<String>,
    pub symbol_feature: Option<crate::nav_query::NavSymbolFeature>,
    pub weather_badge: Option<FlightPlanWeatherBadgeUiView>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub disabled_reason: Option<String>,
}

/// A single position from the device GNSS provider. Elapsed times use the same
/// boot clock. The provider's UTC timestamp is evidence, not a freshness clock.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct DeviceGnssFix {
    pub source_id: String,
    pub fix_utc_epoch_ms: i64,
    pub fix_elapsed_ms: i64,
    pub callback_elapsed_ms: i64,
    pub latitude: f64,
    pub longitude: f64,
    pub horizontal_accuracy_m: f64,
    pub ellipsoid_altitude_m: Option<f64>,
    pub ellipsoid_accuracy_m: Option<f64>,
    pub msl_altitude_m: Option<f64>,
    pub msl_accuracy_m: Option<f64>,
    pub msl_from_geoid: bool,
    pub bearing_deg: Option<f64>,
    pub bearing_accuracy_deg: Option<f64>,
    pub speed_mps: Option<f64>,
    pub speed_accuracy_mps: Option<f64>,
    pub satellite_status_elapsed_ms: Option<i64>,
    pub satellites_used: Option<i32>,
    pub mock: bool,
}

/// The native host cannot label an arbitrary situation sample as device GPS.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum NativePositionInput {
    Gnss {
        fix: DeviceGnssFix,
        delivered_epoch_ms: i64,
        delivered_elapsed_ms: i64,
    },
    Simulation {
        source_id: String,
        epoch_ms: i64,
        latitude: f64,
        longitude: f64,
        track_deg_true: f64,
        ground_speed_kt: f64,
        altitude_msl_ft: f64,
    },
}

/// Device observations and UI inputs are interpreted by the same core-owned altimeter.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum FlightDataCommand {
    Observe {
        available: bool,
        pressure_hpa: Option<f64>,
        observed_epoch_ms: i64,
        received_epoch_ms: i64,
    },
    SetInput {
        editor_id: String,
        input: String,
    },
    EditorAction {
        editor_id: String,
        action_id: String,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct GeographicLineAnnotation {
    pub points: Vec<GeographicAnnotationPoint>,
    pub label_position: GeographicAnnotationPoint,
    /// Clockwise from true north; the map's shared transform supplies screen rotation.
    pub label_bearing_deg: f64,
    pub label: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct GeographicAnnotationPoint {
    pub lat: f64,
    pub lon: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum UiStatusSeverity {
    Ok,
    Info,
    Caution,
    Warning,
    Unavailable,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum UiStatusActionStyle {
    Normal,
    Hush,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct UiStatusAction {
    pub id: String,
    pub label: String,
    pub enabled: bool,
    pub style: UiStatusActionStyle,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct UiDataStatusBox {
    pub id: String,
    pub label: String,
    pub value: Option<String>,
    pub severity: UiStatusSeverity,
    pub drives_caution: bool,
    pub detail: String,
    pub actions: Vec<UiStatusAction>,
    pub hushed: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct UiDataStatusState {
    pub boxes: Vec<UiDataStatusBox>,
    pub launcher_count: Option<String>,
    pub launcher_severity: UiStatusSeverity,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum UiSurfaceStatusControlId {
    Global,
    ProcedureGeometry,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct UiSurfaceStatusControl {
    pub id: UiSurfaceStatusControlId,
    pub state: UiDataStatusState,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct UiSurfaceStatusState {
    pub controls: Vec<UiSurfaceStatusControl>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum UiStatusPlatformEffect {
    ReloadApplication,
    OpenDataStatus,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct UiStatusActionDecision {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub platform_effect: Option<UiStatusPlatformEffect>,
    pub perform_session_mutation: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct UiDataStatusPageFact {
    pub label: String,
    pub value: String,
    #[serde(default)]
    pub full_width: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub action_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub link_url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub relative_value: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct UiDataStatusPageRow {
    pub id: String,
    pub label: String,
    pub value: String,
    pub severity: UiStatusSeverity,
    pub detail: String,
    #[serde(default)]
    pub facts: Vec<UiDataStatusPageFact>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct UiDataStatusPageState {
    pub title: String,
    pub summary: String,
    pub rows: Vec<UiDataStatusPageRow>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct UiChartPageState {
    pub ordered_airport_ids: Vec<String>,
    pub recent_airport_ids: Vec<String>,
    #[serde(default)]
    pub plate_target_airport_id: Option<String>,
    pub selected_airport_id: String,
    #[serde(default)]
    pub selected_reference_family_id: Option<String>,
    pub selected_chart_id: String,
    #[serde(default)]
    pub suggested_chart_ids: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct UiMapLayerToggleState {
    pub visible: bool,
    pub enabled: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub disabled_reason: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct UiMapLayerOption {
    pub layer_id: MapLayerId,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct UiMapLayerState {
    pub options: Vec<UiMapLayerOption>,
    pub world_basemap: UiMapLayerToggleState,
    pub vectors: UiMapLayerToggleState,
    pub metars: UiMapLayerToggleState,
    pub nexrad: UiMapLayerToggleState,
    pub traffic: UiMapLayerToggleState,
    pub terrain_warning: UiMapLayerToggleState,
    pub glide_ring: UiMapLayerToggleState,
    pub offline_regions: UiMapLayerToggleState,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum MapLayerId {
    WorldBasemap,
    Vectors,
    Metars,
    Nexrad,
    Traffic,
    TerrainWarning,
    GlideRing,
    OfflineRegions,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct UiGlidePoint {
    pub lat: f64,
    pub lon: f64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct UiGlideRing {
    pub recheck_after_ms: u32,
    pub paths: Vec<Vec<UiGlidePoint>>,
    pub label_position: Option<UiGlidePoint>,
    pub wind_label: String,
    /// Wind flow toward this true bearing. Render relative to the live map bearing;
    /// keep the accompanying component and IAS text upright.
    pub wind_direction_deg_true: Option<f64>,
    pub speed_label: String,
    pub message: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum DebugFlagId {
    TileLabels,
    NexradTileLabels,
    FastTiles,
    OfflineSimulatedClockButtons,
    SequencingFinishLines,
    PlateFlightPlan,
    BadAutopilot,
    InternetAdsb,
    GpsCapture,
    DebugLogToDeveloperServer,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct UiDebugState {
    pub tile_labels: bool,
    #[serde(default)]
    pub nexrad_tile_labels: bool,
    pub fast_tiles: bool,
    pub offline_simulated_clock_buttons: bool,
    #[serde(default)]
    pub sequencing_finish_lines: bool,
    #[serde(default)]
    pub plate_flight_plan: bool,
    #[serde(default)]
    pub bad_autopilot: bool,
    #[serde(default)]
    pub internet_adsb: bool,
    #[serde(default)]
    pub gps_capture: bool,
    #[serde(default)]
    pub debug_log_to_developer_server: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct UiSettingsSliderStop {
    pub id: String,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct UiSettingsGridItem {
    pub cell: FlightDataCell,
    pub enabled: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct UiAircraftSymbol {
    pub path_data: String,
    pub rotation_degrees: i16,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct UiAircraftLibraryAction {
    pub action_id: String,
    pub label: String,
    pub enabled: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub disabled_reason: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct UiAircraftLibraryEntry {
    pub definition_hash: String,
    pub label: String,
    pub source_label: String,
    pub included: bool,
    pub symbol: UiAircraftSymbol,
    pub toggle_action: UiAircraftLibraryAction,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub edit_action: Option<UiAircraftLibraryAction>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct UiAircraftLibraryEditor {
    pub title: String,
    pub field_label: String,
    pub source_json: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub validation_error: Option<String>,
    pub save_action: UiAircraftLibraryAction,
    pub cancel_action: UiAircraftLibraryAction,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct UiAircraftLibraryState {
    pub title: String,
    pub summary: String,
    pub column_min_width_thumbs: f64,
    pub column_gap_thumbs: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sync_indicator: Option<UiSettingsSyncIndicator>,
    pub entries: Vec<UiAircraftLibraryEntry>,
    pub add_action: UiAircraftLibraryAction,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub editor: Option<UiAircraftLibraryEditor>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct UiSettingsSyncIndicator {
    pub symbol: String,
    pub help_text: String,
    pub tone: UiStatusSeverity,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum UiSettingsRowKind {
    GridChoices,
    Slider,
    Toggle,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct UiSettingsPageRow {
    pub kind: UiSettingsRowKind,
    pub id: String,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub help_text: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sync_indicator: Option<UiSettingsSyncIndicator>,
    #[serde(default)]
    pub indent_level: u8,
    pub value_id: String,
    pub stops: Vec<UiSettingsSliderStop>,
    #[serde(default)]
    pub items: Vec<UiSettingsGridItem>,
    pub action_id: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct UiSettingsPageSection {
    pub id: String,
    pub title: String,
    pub expanded: bool,
    pub toggle_action: UiSettingsAction,
    pub rows: Vec<UiSettingsPageRow>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct UiSettingsPageState {
    pub title: String,
    pub summary: String,
    pub blocks: Vec<UiSettingsPageBlock>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum UiSettingsPageBlock {
    Receiver {
        panel: crate::receiver::UiReceiverPanel,
    },
    Controls {
        rows: Vec<UiSettingsPageRow>,
    },
    AircraftLibrary {
        library: UiAircraftLibraryState,
    },
    Section {
        section: UiSettingsPageSection,
    },
}

impl UiSettingsPageState {
    /// The live grid is in the leading controls block; its incremental updates
    /// must not resend the aircraft definitions/editor or diagnostic controls.
    pub fn controls(&self) -> &[UiSettingsPageRow] {
        match self.blocks.first() {
            Some(UiSettingsPageBlock::Controls { rows }) => rows,
            _ => panic!("settings projection must begin with its controls block"),
        }
    }

    pub fn sections(&self) -> Vec<&UiSettingsPageSection> {
        self.blocks
            .iter()
            .filter_map(|block| match block {
                UiSettingsPageBlock::Section { section } => Some(section),
                _ => None,
            })
            .collect()
    }

    pub fn aircraft_library(&self) -> Option<&UiAircraftLibraryState> {
        self.blocks.iter().find_map(|block| match block {
            UiSettingsPageBlock::AircraftLibrary { library } => Some(library),
            _ => None,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct UiDisplayPolicy {
    pub keep_screen_on: bool,
    pub dim_after_ms: Option<u64>,
    pub dim_brightness: f32,
    pub allow_screen_off_after_ms: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct UiDisclaimerState {
    pub agreement_id: String,
    pub required: bool,
    pub html: String,
    pub text: String,
    pub accept_label: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct UiSettingsAction {
    pub action_id: String,
    pub value_id: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct UiPlaybackPanelState {
    pub visible: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct UiNavDbIdentity {
    pub package_id: String,
    pub filename: String,
    pub contract_id: Option<String>,
    pub cycle: Option<String>,
    pub cycle_version: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct PlatformDisplayPolicyCapability {}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct PlatformOfflinePackagesCapability {}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct PlatformCloudCapability {
    #[serde(default)]
    pub qr_scan: bool,
    #[serde(default)]
    pub aerobag_cloud_base_url: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum LiveFeedAcquisitionPolicy {
    JitPublicResources,
    DurableCompleteStates,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct PlatformLiveFeedsCapability {
    pub acquisition_policy: LiveFeedAcquisitionPolicy,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct ClientBuildInfo {
    pub platform: String,
    pub version: String,
    #[serde(default)]
    pub built_at_utc: Option<String>,
    #[serde(default)]
    pub commit: Option<String>,
    #[serde(default)]
    pub dirty: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct PlatformCapabilities {
    #[serde(default)]
    pub service_bulletin_urls: Vec<String>,
    #[serde(default)]
    pub display_policy: Option<PlatformDisplayPolicyCapability>,
    #[serde(default)]
    pub offline_packages: Option<PlatformOfflinePackagesCapability>,
    #[serde(default)]
    pub cloud: Option<PlatformCloudCapability>,
    #[serde(default)]
    pub live_feeds: Option<PlatformLiveFeedsCapability>,
    #[serde(default)]
    pub client_build: Option<ClientBuildInfo>,
    #[serde(default)]
    pub local_time_zone: Option<String>,
}

// Schema root used only to collect all session-page and platform-command DTOs.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct UiSessionPageContracts {
    pub guided_tour: crate::tour::UiGuidedTour,
    pub tour_command: crate::tour::UiTourCommand,
    pub service_notifications: UiServiceNotificationsState,
    pub airway_picker: UiAirwayPicker,
    pub airway_routing: UiAirwayRouting,
    pub navigation: UiNavigationPageState,
    pub chart: UiChartPageState,
    pub map_layers: UiMapLayerState,
    pub map_interaction: UiMapInteraction,
    pub status: UiDataStatusState,
    pub surface_status: UiSurfaceStatusState,
    pub status_action_decision: UiStatusActionDecision,
    pub status_page: UiDataStatusPageState,
    pub settings: UiSettingsPageState,
    pub display_policy: UiDisplayPolicy,
    pub disclaimer: UiDisclaimerState,
    pub debug: UiDebugState,
    pub playback_panel: UiPlaybackPanelState,
    pub nav_db: UiNavDbIdentity,
    pub capabilities: PlatformCapabilities,
    pub settings_action: UiSettingsAction,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct UiServiceNotificationsState {
    pub title: String,
    pub summary: String,
    pub expanded: bool,
    pub enter_action: UiServiceNoticeAction,
    pub toggle_action: UiServiceNoticeAction,
    pub source_status: Vec<String>,
    pub items: Vec<UiServiceNotice>,
    pub mark_all_read: Option<UiServiceNoticeAction>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct UiServiceNoticeAction {
    pub action_id: String,
    pub label: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum UiServiceNoticeTone {
    Info,
    Caution,
    Warning,
    History,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct UiServiceNotice {
    pub id: String,
    pub title: String,
    pub body: String,
    pub timing: String,
    pub state_label: String,
    pub severity: UiStatusSeverity,
    pub tone: UiServiceNoticeTone,
    pub unread: bool,
    pub archived: bool,
    pub expanded: bool,
    pub open_action: UiServiceNoticeAction,
    pub link: Option<UiServiceNoticeLink>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct UiServiceNoticeLink {
    pub label: String,
    pub url: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct UiAirwayRouting {
    pub edit_id: String,
    pub row_uid: String,
    pub title: String,
    pub map_open: bool,
    pub message: String,
    pub endpoints: Vec<UiAirwayPickerButton>,
    pub controls: Vec<UiAirwayRouteControl>,
    pub route: Option<UiAirwayRoute>,
    pub via_points: Vec<UiAirwayRouteVia>,
    pub dismiss_action_id: String,
    pub original_path: Vec<UiAirwayRoutePosition>,
    pub drag_target: Option<UiAirwayRoutePosition>,
    pub drag_label: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct UiAirwayRoutePosition {
    pub lat: f64,
    pub lon: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct UiAirwayRouteControl {
    pub button: UiAirwayPickerButton,
    pub selected: bool,
    pub symbol_id: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum UiAirwayRouteDragPhase {
    Preview,
    Commit,
    Cancel,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct UiAirwayRoute {
    pub summary: String,
    pub legs: Vec<UiAirwayRouteLeg>,
    pub junctions: Vec<UiAirwayRouteJunction>,
    pub crossings: Vec<UiAirwayRouteCrossing>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct UiAirwayRouteCrossing {
    pub label: String,
    pub position: UiAirwayRoutePosition,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct UiAirwayRouteJunction {
    pub node_id: u32,
    pub label: String,
    pub position: UiAirwayRoutePosition,
    pub symbol_feature: Option<crate::nav_query::NavSymbolFeature>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct UiAirwayRouteLeg {
    pub from: UiAirwayRoutePosition,
    pub to: UiAirwayRoutePosition,
    pub label: String,
    pub highest_mea: bool,
    pub direct: bool,
    pub via_insert_index: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct UiAirwayRouteVia {
    pub label: String,
    pub position: UiAirwayRoutePosition,
    pub remove_action: UiAirwayPickerButton,
    pub index: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct UiAirwayPicker {
    pub row_uid: String,
    pub title: String,
    pub sections: Vec<UiAirwayPickerSection>,
    pub footer: Vec<UiAirwayPickerButton>,
    pub dismiss_action_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct UiAirwayPickerSection {
    pub title: String,
    pub dense: bool,
    pub buttons: Vec<UiAirwayPickerButton>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct UiAirwayPickerButton {
    pub action_id: String,
    pub label: String,
    pub enabled: bool,
    pub disabled_reason: Option<String>,
    pub suggested: bool,
    pub test_id: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct UiSessionProjectionPatch {
    pub version: u64,
    pub assignments: Vec<UiSessionProjectionAssignment>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct UiSessionProjectionAssignment {
    pub path: Vec<String>,
    pub value: Value,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct UiSessionUpdate {
    pub ui_contract_version: u32,
    pub session_revision: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nav_data: Option<UiSessionProjectionPatch>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub application_shell: Option<UiSessionProjectionPatch>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub flight_plan: Option<UiSessionProjectionPatch>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ownship: Option<UiSessionProjectionPatch>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub flight_data: Option<UiSessionProjectionPatch>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub situation: Option<UiSessionProjectionPatch>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub charts: Option<UiSessionProjectionPatch>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub map: Option<UiSessionProjectionPatch>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<UiSessionProjectionPatch>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub settings: Option<UiSessionProjectionPatch>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cloud: Option<UiSessionProjectionPatch>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub packages: Option<UiSessionProjectionPatch>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub home: Option<UiSessionProjectionPatch>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub debug: Option<UiSessionProjectionPatch>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(usize)]
pub enum UiSessionUpdateGroup {
    NavData,
    ApplicationShell,
    FlightPlan,
    Ownship,
    FlightData,
    Situation,
    Charts,
    Map,
    Status,
    Settings,
    Cloud,
    Packages,
    Home,
    Debug,
}

impl UiSessionUpdateGroup {
    pub const COUNT: usize = 14;
}

impl UiSessionUpdate {
    pub fn projection_patches(
        &self,
    ) -> [(UiSessionUpdateGroup, Option<&UiSessionProjectionPatch>); UiSessionUpdateGroup::COUNT]
    {
        [
            (UiSessionUpdateGroup::NavData, self.nav_data.as_ref()),
            (
                UiSessionUpdateGroup::ApplicationShell,
                self.application_shell.as_ref(),
            ),
            (UiSessionUpdateGroup::FlightPlan, self.flight_plan.as_ref()),
            (UiSessionUpdateGroup::Ownship, self.ownship.as_ref()),
            (UiSessionUpdateGroup::FlightData, self.flight_data.as_ref()),
            (UiSessionUpdateGroup::Situation, self.situation.as_ref()),
            (UiSessionUpdateGroup::Charts, self.charts.as_ref()),
            (UiSessionUpdateGroup::Map, self.map.as_ref()),
            (UiSessionUpdateGroup::Status, self.status.as_ref()),
            (UiSessionUpdateGroup::Settings, self.settings.as_ref()),
            (UiSessionUpdateGroup::Cloud, self.cloud.as_ref()),
            (UiSessionUpdateGroup::Packages, self.packages.as_ref()),
            (UiSessionUpdateGroup::Home, self.home.as_ref()),
            (UiSessionUpdateGroup::Debug, self.debug.as_ref()),
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum UiMapInteractionMode {
    Explore,
    FindRoute,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct UiMapInteraction {
    pub mode: UiMapInteractionMode,
    pub inspect: bool,
    pub hover_weather: bool,
    pub edit_route: bool,
    /// Changes only when core dismisses an inspector, never on background redraws.
    pub inspector_dismissal_revision: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum MapInspectionCommand {
    Open,
    Activity,
    TouchStarted,
    TouchEnded,
    DetailOpened,
    // Platform reports an already hidden inspector; do not request another dismissal.
    Closed,
    // User requests dismissal; publish a dismissal revision to the platform.
    Dismiss,
    // Report only gestures starting on the map/backdrop, not inside the tray.
    MapGesture,
}
