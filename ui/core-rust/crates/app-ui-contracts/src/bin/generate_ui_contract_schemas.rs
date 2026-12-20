// SPDX-FileCopyrightText: 2026 Aerobag contributors
//
// SPDX-License-Identifier: AGPL-3.0-or-later

use std::{env, fs, path::PathBuf};

use app_ui_contracts::{cloud, home, nav_query, nexrad, session, work, UI_WIRE_CONTRACT_VERSION};
use schemars::{schema_for, JsonSchema};
use serde_json::{json, Map, Value};

struct ContractSchema {
    filename: &'static str,
    id: &'static str,
    description: &'static str,
    export_order: &'static [&'static str],
    tagged_unions: &'static [(&'static str, &'static str)],
    schema: fn() -> Value,
}

fn schema<T: JsonSchema>() -> Value {
    serde_json::to_value(schema_for!(T)).expect("serialize generated JSON schema")
}

fn cloud_schema() -> Value {
    let mut root = schema::<cloud::UiCloudPageState>();
    add_definition::<cloud::CloudProviderKind>(&mut root, "CloudProviderKind");
    add_definition::<cloud::CloudUiFieldValue>(&mut root, "CloudUiFieldValue");
    add_definition::<cloud::CloudHttpMethod>(&mut root, "CloudHttpMethod");
    add_definition::<cloud::CloudHttpHeader>(&mut root, "CloudHttpHeader");
    add_definition::<cloud::CloudHttpRequest>(&mut root, "CloudHttpRequest");
    add_definition::<cloud::CloudHttpResponse>(&mut root, "CloudHttpResponse");
    add_definition::<cloud::CloudEventStreamPlan>(&mut root, "CloudEventStreamPlan");
    add_definition::<cloud::CloudEventStreamEventKind>(&mut root, "CloudEventStreamEventKind");
    add_definition::<cloud::CloudEventStreamEvent>(&mut root, "CloudEventStreamEvent");
    root
}

fn session_schema() -> Value {
    let mut root = schema::<session::UiSessionPageContracts>();
    add_definition::<app_ui_contracts::receiver::ReceiverHostEvent>(&mut root, "ReceiverHostEvent");
    add_definition::<app_ui_contracts::receiver::ReceiverHostOutput>(
        &mut root,
        "ReceiverHostOutput",
    );
    add_definition::<session::UiGlideRing>(&mut root, "UiGlideRing");
    add_definition::<session::UiAirwayRouteDragPhase>(&mut root, "UiAirwayRouteDragPhase");
    add_definition::<session::UiInvalidation>(&mut root, "UiInvalidation");
    definition_mut(
        root.as_object_mut()
            .expect("session schema root must be an object"),
        "UiInvalidation",
    )
    .insert("x-export-values".to_string(), Value::Bool(true));
    add_definition::<session::FlightEstimateKind>(&mut root, "FlightEstimateKind");
    add_definition::<session::FlightPlanControlId>(&mut root, "FlightPlanControlId");
    add_definition::<session::FlightPlanSlot>(&mut root, "FlightPlanSlot");
    add_definition::<session::FlightPlanControlUiView>(&mut root, "FlightPlanControlUiView");
    add_definition::<session::FlightDataColumn>(&mut root, "FlightDataColumn");
    add_definition::<session::FlightDataBannerModel>(&mut root, "FlightDataBannerModel");
    add_definition::<session::MapInspectionCommand>(&mut root, "MapInspectionCommand");
    add_definition::<session::FlightDataCommand>(&mut root, "FlightDataCommand");
    add_definition::<session::NativePositionInput>(&mut root, "NativePositionInput");
    add_definition::<session::GeographicLineAnnotation>(&mut root, "GeographicLineAnnotation");
    add_definition::<session::MapLayerId>(&mut root, "MapLayerId");
    add_definition::<session::DebugFlagId>(&mut root, "DebugFlagId");
    root
}

fn session_work_schema() -> Value {
    let mut root = schema::<work::UiSessionWorkCompletionDecision>();
    add_definition::<work::UiSessionWorkKind>(&mut root, "UiSessionWorkKind");
    add_definition::<work::UiSessionWorkRequest>(&mut root, "UiSessionWorkRequest");
    add_definition::<work::UiSessionWorkRequestDecision>(&mut root, "UiSessionWorkRequestDecision");
    add_definition::<work::UiSessionWorkResultAction>(&mut root, "UiSessionWorkResultAction");
    root
}

fn add_definition<T: JsonSchema>(root: &mut Value, name: &str) {
    let mut generated = schema::<T>();
    let generated_object = generated
        .as_object_mut()
        .expect("generated definition must be an object");
    generated_object.remove("$schema");
    let nested = generated_object
        .remove("$defs")
        .and_then(|value| value.as_object().cloned())
        .unwrap_or_default();

    let definitions = root
        .as_object_mut()
        .expect("schema root must be an object")
        .entry("$defs")
        .or_insert_with(|| json!({}))
        .as_object_mut()
        .expect("$defs must be an object");
    for (nested_name, nested_schema) in nested {
        definitions.entry(nested_name).or_insert(nested_schema);
    }
    definitions.entry(name.to_string()).or_insert(generated);
}

fn main() {
    let output_dir = output_dir();
    fs::create_dir_all(&output_dir).expect("create schema output directory");

    let contracts = [
        ContractSchema {
            filename: "home-page-wire.schema.json",
            id: "org.aerobag.ui-wire.home-page",
            description: "Core-owned Home-page navigation contract.",
            export_order: &["UiHomeDestination", "UiHomePageButton", "UiHomePageState"],
            tagged_unions: &[],
            schema: schema::<home::UiHomePageState>,
        },
        ContractSchema {
            filename: "nav-query-wire.schema.json",
            id: "org.aerobag.ui-wire.nav-query",
            description: "Core-owned waypoint suggestion presentation contract.",
            export_order: &[
                "WaypointSuggestionPosition",
                "WaypointSuggestionNavRef",
                "NavSymbolFeature",
                "WaypointIdentifierSuggestion",
            ],
            tagged_unions: &[("WaypointSuggestionNavRef", "kind")],
            schema: schema::<nav_query::WaypointIdentifierSuggestion>,
        },
        ContractSchema {
            filename: "nexrad-overlay-wire.schema.json",
            id: "org.aerobag.ui-wire.nexrad-overlay",
            description: "Core-owned wire contract for NEXRAD overlay queries emitted by app-core.",
            export_order: &[
                "NexradOverlayStatus",
                "NexradOverlayAnimationPhase",
                "NexradOverlayAnimation",
                "NexradOverlayScreenPoint",
                "NexradOverlayTileCorners",
                "NexradOverlayTile",
                "NexradOverlayStats",
                "NexradOverlayCacheResource",
                "NexradOverlayCachePlan",
                "NexradOverlayQueryResult",
            ],
            tagged_unions: &[("NexradOverlayStatus", "state")],
            schema: schema::<nexrad::NexradOverlayQueryResult>,
        },
        ContractSchema {
            filename: "cloud-wire.schema.json",
            id: "org.aerobag.ui-wire.cloud",
            description: "Core-owned Cloud UI and provider-effect wire contract.",
            export_order: &[
                "CloudProviderKind",
                "CloudUiActionId",
                "CloudUiFieldId",
                "CloudUiFieldValue",
                "UiQrCode",
                "CloudPlatformEffect",
                "UiCloudPanelState",
                "UiCloudAction",
                "UiCloudPanelControl",
                "UiCloudTimeFact",
                "UiCloudPanel",
                "UiCloudPageState",
                "CloudHttpMethod",
                "CloudHttpHeader",
                "CloudHttpRequest",
                "CloudHttpResponse",
                "CloudEventStreamPlan",
                "CloudEventStreamEventKind",
                "CloudEventStreamEvent",
            ],
            tagged_unions: &[
                ("CloudPlatformEffect", "kind"),
                ("UiCloudPanelControl", "kind"),
                ("CloudHttpResponse", "result"),
            ],
            schema: cloud_schema,
        },
        ContractSchema {
            filename: "session-page-wire.schema.json",
            id: "org.aerobag.ui-wire.session-page",
            description:
                "Core-owned session page, platform capability, and settings-action wire contract.",
            export_order: &[
                "UiInvalidation",
                "UiNavigationPageId",
                "UiNavigationPageOption",
                "UiNavigationPageState",
                "FlightPlanControlId",
                "FlightPlanSlot",
                "FlightPlanControlUiView",
                "UiAirwayPickerButton",
                "UiAirwayPickerSection",
                "UiAirwayPicker",
                "UiAirwayRouteDragPhase",
                "UiAirwayRoutePosition",
                "UiAirwayRouteLeg",
                "UiAirwayRouteJunction",
                "UiAirwayRouteCrossing",
                "UiAirwayRouteControl",
                "UiAirwayRouteVia",
                "UiAirwayRoute",
                "UiAirwayRouting",
                "FlightDataCellTone",
                "FlightEstimateKind",
                "FlightDataCellAction",
                "FlightDataCell",
                "FlightDataColumn",
                "FlightDataBannerModel",
                "FlightDataEditor",
                "FlightDataActionLayout",
                "FlightDataCommand",
                "DeviceGnssFix",
                "NativePositionInput",
                "FlightDataEditorAction",
                "FlightDataInputCorrection",
                "FlightPlanWeatherBadgeUiView",
                "FlightDataAttention",
                "GeographicLineAnnotation",
                "GeographicAnnotationPoint",
                "UiStatusSeverity",
                "UiStatusActionStyle",
                "UiStatusAction",
                "UiDataStatusBox",
                "UiDataStatusState",
                "UiSurfaceStatusControlId",
                "UiSurfaceStatusControl",
                "UiSurfaceStatusState",
                "UiStatusPlatformEffect",
                "UiStatusActionDecision",
                "UiDataStatusPageFact",
                "UiDataStatusPageRow",
                "UiDataStatusPageState",
                "UiTourPage",
                "UiTourSurface",
                "UiTourPlacement",
                "UiTourPresentation",
                "UiTourViewport",
                "UiTourMapPoint",
                "UiTourShortcut",
                "UiGuidedTour",
                "UiTourAction",
                "UiTourCommand",
                "UiChartPageState",
                "UiMapLayerToggleState",
                "UiMapLayerOption",
                "UiMapLayerState",
                "UiGlidePoint",
                "UiGlideRing",
                "MapLayerId",
                "UiMapInteractionMode",
                "UiMapInteraction",
                "MapInspectionCommand",
                "DebugFlagId",
                "UiDebugState",
                "UiSettingsSliderStop",
                "UiSettingsGridItem",
                "UiAircraftSymbol",
                "UiAircraftLibraryAction",
                "UiAircraftLibraryEntry",
                "UiAircraftLibraryEditor",
                "UiSettingsSyncIndicator",
                "UiAircraftLibraryState",
                "UiSettingsPageRow",
                "UiSettingsPageSection",
                "UiSettingsPageBlock",
                "UiReceiverAction",
                "UiReceiverPanel",
                "UiReceiverChooser",
                "UiReceiverDiagnostics",
                "UiReceiverActivity",
                "UiReceiverActivityStrip",
                "UiReceiverActivityRect",
                "UiReceiverActivityLegend",
                "ReceiverDevice",
                "ReceiverInventoryResult",
                "ReceiverIoFailure",
                "ReceiverHostEvent",
                "ReceiverHostEffect",
                "ReceiverHostOutput",
                "UiSettingsRowKind",
                "UiSettingsPageState",
                "UiServiceNoticeAction",
                "UiServiceNoticeLink",
                "UiServiceNoticeTone",
                "UiServiceNotice",
                "UiServiceNotificationsState",
                "UiDisplayPolicy",
                "UiDisclaimerState",
                "UiSettingsAction",
                "UiPlaybackPanelState",
                "UiNavDbIdentity",
                "PlatformDisplayPolicyCapability",
                "PlatformOfflinePackagesCapability",
                "PlatformCloudCapability",
                "LiveFeedAcquisitionPolicy",
                "PlatformLiveFeedsCapability",
                "ClientBuildInfo",
                "PlatformCapabilities",
            ],
            tagged_unions: &[
                ("UiStatusPlatformEffect", "kind"),
                ("FlightDataCommand", "kind"),
                ("NativePositionInput", "kind"),
                ("UiSettingsPageBlock", "kind"),
                ("ReceiverHostEvent", "kind"),
                ("ReceiverInventoryResult", "kind"),
                ("ReceiverHostEffect", "kind"),
            ],
            schema: session_schema,
        },
        ContractSchema {
            filename: "session-update-wire.schema.json",
            id: "org.aerobag.ui-wire.session-update",
            description: "Core-owned revisioned partial session update contract.",
            export_order: &[
                "UiSessionProjectionAssignment",
                "UiSessionProjectionPatch",
                "UiSessionUpdate",
            ],
            tagged_unions: &[],
            schema: schema::<session::UiSessionUpdate>,
        },
        ContractSchema {
            filename: "session-work-wire.schema.json",
            id: "org.aerobag.ui-wire.session-work",
            description: "Core-owned UI session work scheduling wire contract.",
            export_order: &[
                "UiSessionWorkKind",
                "UiSessionWorkRequest",
                "UiSessionWorkRequestDecision",
                "UiSessionWorkResultAction",
                "UiSessionWorkCompletionDecision",
            ],
            tagged_unions: &[
                ("UiSessionWorkRequestDecision", "kind"),
                ("UiSessionWorkResultAction", "kind"),
            ],
            schema: session_work_schema,
        },
    ];

    for contract in contracts {
        let mut generated = (contract.schema)();
        let object = generated
            .as_object_mut()
            .expect("schemars root must be an object");
        object.insert("$id".to_string(), json!(contract.id));
        object.insert(
            "x-contract-version".to_string(),
            json!(UI_WIRE_CONTRACT_VERSION),
        );
        object.insert("description".to_string(), json!(contract.description));
        object.insert("x-export-order".to_string(), json!(contract.export_order));
        for (name, discriminator) in contract.tagged_unions {
            definition_mut(object, name).insert(
                "x-discriminator".to_string(),
                Value::String((*discriminator).to_string()),
            );
        }
        let mut bytes = serde_json::to_vec_pretty(&generated).expect("encode JSON schema");
        bytes.push(b'\n');
        fs::write(output_dir.join(contract.filename), bytes).expect("write JSON schema");
    }
}

fn definition_mut<'a>(root: &'a mut Map<String, Value>, name: &str) -> &'a mut Map<String, Value> {
    root.get_mut("$defs")
        .and_then(Value::as_object_mut)
        .and_then(|definitions| definitions.get_mut(name))
        .and_then(Value::as_object_mut)
        .unwrap_or_else(|| panic!("generated schema is missing $defs/{name}"))
}

fn output_dir() -> PathBuf {
    let mut args = env::args().skip(1);
    while let Some(argument) = args.next() {
        if argument == "--out-dir" {
            return PathBuf::from(args.next().expect("--out-dir requires a path"));
        }
        panic!("unknown argument {argument}");
    }
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("schemas")
}
