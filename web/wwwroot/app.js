import { bindFlightPoster } from "./render/shell/flight_poster.js";
import { landingGrade, landingBest, paintLandingCue } from "./render/onboarding/landing_lesson.js";
import { buildReportPayload, createReportHistory, frameTimeStats, REPORT_JSON_BYTES } from "./render/feedback/report_payload.js";
import { captureReportFrame } from "./render/feedback/report_capture.js";
import { createReportTransport } from "./render/feedback/report_transport.js";
import { createReportUi } from "./render/feedback/report_ui.js";
import { highAlphaRecoveryPresentation } from "./render/hud/high_alpha_recovery.js?v=__RELEASE_BUILD__";
import { attemptDurationSeconds } from "./render/shell/attempt_duration.js?v=__RELEASE_BUILD__";
import { beginMissionCloudEntry } from "./render/shell/mission_cloud_entry.js?v=__RELEASE_BUILD__";
import { mountReadyMenuBackdrop } from "./render/shell/ready_menu_backdrop.js?v=__RELEASE_BUILD__";
import { applyFrontDoor, syncFrontDoor } from "./render/shell/front_door.js?v=__RELEASE_BUILD__";
import { createPilotLogbook, snapshotAttemptResult } from "./render/progression/pilot_logbook.js";
import { attemptElapsedSeconds, attemptStartSeconds } from "./render/progression/attempt_clock.js";
import { paintMissionStrip } from "./render/shell/mission_strip.js";
import { isF22Sortie } from "./render/debrief/f22_sortie_result.js";
import {
  createF22ResultKeyHandler, f22ResultInstrument, paintF22ResultInstrument,
} from "./render/debrief/f22_result_instrument.js";
import {
  createDirectorPersistence,
  rampMissionActive as directorRampMissionActive,
  routeRestoresDirector,
} from "./render/progression/difficulty_ramp_persist.js";
import { practiceExercise, practiceResult } from "./render/onboarding/practice.js";
import { installDisposedPageRestore } from "./render/onboarding/disposed_page_restore.js";
import { createPilotNotebook } from "./render/onboarding/pilot_notebook.js";
import * as THREE from "./vendor/three.module.js";
import { createHud } from "./hud.js?v=__RELEASE_BUILD__";
import {
  boundingSphereDiameterFromSize,
  disposeSceneResources,
  estimateProjectedPixelHeight,
  maximumAxisScale,
} from "./render/assets/index.js?v=__RELEASE_BUILD__";
import { createThreeR160AssetRegistry } from "./render/assets/three_r160_loader.js?v=__RELEASE_BUILD__";
import { applyCarrierRootPose } from "./render/carrier/carrier_motion.js";
import {
  advanceForwardGimbal,
  advancePadlockGimbal,
  PADLOCK_LIMITS,
  padlockVisualRollCorrectionRad,
} from "./render/camera/padlock_controller.js";
import {
  advanceLowSpeedLens,
  lowSpeedLensTarget,
  neutralLowSpeedLens,
} from "./render/camera/low_speed_lens.js";
import {
  combatHandoffPresentation,
  sortieResultCopy,
  visualMergeDebriefPresentation,
} from "./render/debrief/sortie_result.js?v=__RELEASE_BUILD__";
import { sortieGradeBoard } from "./render/shell/sortie_grade.js?v=__RELEASE_BUILD__";
import {
  applyTopGunAnime1986,
  topGunAnime1986ThemeActive,
} from "./render/top-gun/theme.js";
import { createAim9Presentation } from "./render/top-gun/aim9_presentation.js";
import {
  firstRunValleyMissionAuthority,
  foxTwoLaunchEligible,
  MISSION_AUTHORITY_KIND,
  productionMissionAuthority,
  resolveInitialProgramSelection,
  sameMissionAuthority,
  shouldRestageFirstRunValley,
  topGunOwnsFoxTwoInput as missionAuthorityOwnsFoxTwoInput,
  topGunMissionAuthority,
} from "./render/top-gun/mission_authority.js";
import {
  firstRunValleyPending,
  markFirstRunValleySeen,
  shouldAutoStartFirstRunValley,
  touchFireAriaLabel,
  touchFireVisibleLabel,
} from "./render/onboarding/first_run_valley.js?v=__RELEASE_BUILD__";
import {
  dialogTabDestination,
  renderedDialogControl,
} from "./render/onboarding/modal_focus.js?v=__RELEASE_BUILD__";
import { rapierEconomyPresentation } from "./render/debrief/points_ledger.js";
import { createDamageSmokeTrail } from "./render/effects/damage_smoke_trail.js";
import { createTacticalCloudField } from "./render/environment/tactical_clouds.js";
import {
  createFirstRunValleyPresentation,
  FIRST_RUN_VALLEY_MESH_RECESS_M,
} from "./render/environment/first_run_valley.js";
import {
  terrainLaunchMissionIdentity,
  terrainLaunchMissionSelector,
  terrainLaunchOwnerMatches,
} from "./render/environment/terrain_launch_owner.js";
import { resolveTerrainPresentationRoute } from "./render/environment/terrain_presentation_route.js";
import { loadKoreaTerrain } from "./render/environment/korea_terrain.js";
import {
  attachSoftWorldGroundHaze,
  UKRAINE_SOFT_WORLD_FOG_HEX,
  UKRAINE_SOFT_WORLD_FOG_HIGH_HEX,
} from "./render/environment/soft_world_atmosphere.js";
import { createWinterPrecipitation } from "./render/environment/winter_precipitation.js";
import { createGuidancePath } from "./render/scene/guidance_path.js";
import {
  PresentationEventStreams,
  presentationVector,
  terminalVisualEvents,
} from "./render/events/presentation_event_stream.js";
import {
  applyEscortFormationPose,
  createCockpitHeadPresentation,
  createDistantAircraftImpostor,
  createF22CanopyGlass,
  createPeriodGunsight,
  isF22CanopyGlassAirframe,
  updateF22CanopyGlass,
} from "./render/presentation/index.js";
import {
  advanceIncidentReplay,
  IncidentReplayController,
  incidentReplayLabels,
} from "./render/replay/incident_replay.js";
import {
  buildInfoUrl,
  CANONICAL_PRODUCTION_ORIGIN,
  createReleaseIdentity,
  normalizeBuildInfo,
  runningBuildInfoUrl,
} from "./render/release/release_identity.js?v=__RELEASE_BUILD__";
import { experienceAccess } from "./render/release/quarantine_gate.js?v=__RELEASE_BUILD__";
import {
  createPilotActionController,
  projectTestFlightState,
  testFlightConsoleRelevant,
  TEST_FLIGHT_ACTIONS,
} from "./render/systems/test_flight_console.js";
import {
  airfieldPadlockEligible,
  airfieldPadlockPosition,
  carrierPadlockSupersededByCombat,
  contextualPadlockTarget,
  circuitsPadlockTargets,
  padlockTargetValid,
} from "./render/hud/carrier_sa.js";
import { recoveryNavigationPresentation } from "./render/hud/limits_panel.js?v=__RELEASE_BUILD__";
import { clearBottomFor } from "./render/hud/occupied_area.js";
import {
  meshNavPresentation,
  parseMeshPlaceCatalog,
  parseMeshTour,
  parseRecoveryGates,
} from "./render/nav/mesh_nav_presentation.js";
import {
  selectCarrierSortieNavigationPresentation,
} from "./render/nav/carrier_sortie_route_presentation.js?v=__RELEASE_BUILD__";
import {
  syncCarrierSortieTouchRtbControl,
} from "./render/nav/carrier_sortie_touch_control.js?v=__RELEASE_BUILD__";
import { createMeshNavMap } from "./render/nav/mesh_nav_map.js";
import {
  bindNavNdChrome,
  carrierRecoveryLesson,
  formatWholeLb,
  procedureLabelFromState,
  TopGunRtbDisclosureLatch,
  topGunNavDecision,
} from "./render/nav/mesh_nd_chrome.js";
import {
  applyLookDelta,
  trackpadLookDelta,
} from "./render/input/look_gesture.js";
import { createCasevacCourseScenery } from "./render/casevac/casevac_course_scenery.js";
import {
  casevacDebriefModel,
  createCasevacMissionPresentation,
} from "./render/casevac/casevac_mission_presentation.js";
import { createCasevacCollisionScenery } from "./render/casevac/casevac_collision_scenery.js";
import { createCasevacRouteBriefing } from "./render/casevac/casevac_route_briefing.js";
import { createCasevacRouteLandmarks } from "./render/casevac/casevac_route_landmarks.js";
import { createAncaPanelPresentation } from "./render/anca/anca_panel.js";
import {
  gamepadLookDelta,
  standardGamepadState,
} from "./render/input/dual_stick_input.js";
import {installToyFight} from "./render/split/toy_fight_view.js";
import { padAtRest, buttonDown } from "./render/pad/flight_menu.js";
import {installShellMenuPad} from "./render/input/shell_menu_pad.js";
import { mobileControlProfile } from "./render/input/mobile_control_profile.js";
import {
  syncPlayerGunTargetSelection,
  wingmanPadlockPromotedToPrimary,
} from "./render/input/player_gun_target.js";
import { mobileThrottleRockerState } from "./render/input/mobile_throttle_rocker.js";
import {
  dragThrottleLever,
  militaryStopFraction,
  pickUpThrottleLever,
  publishedThrottleLever,
  throttleLeverKnobOffset,
  throttleLeverReadout,
} from "./render/input/mobile_throttle_lever.js";
import {
  mobileRollCommand,
  shouldTransmitAnalogAxis,
  smoothTilt,
  StableTiltCalibration,
  TiltSensorWatchdog,
} from "./render/input/mobile_tilt_input.js";
import {
  mobileVirtualStickState,
  normalisePublishedThrottleLever,
} from "./render/input/mobile_virtual_stick.js";
import { relativeThrottleUiHoldRatePerSecond } from "./render/input/throttle_rate_schedule.js";
import {
  GlobalRoomClient,
  resolveGlobalRoomUrl,
} from "./render/presence/global_room_client.js";
import { applyStableWorldOrigin } from "./render/presence/world_origin_authority.js";
import "./arena-config.js";
import {
  ArenaClient,
  resolveArenaUrl,
} from "./render/arena/arena_client.js";
import {
  presenceStatusPresentation,
  presenceTelemetryContext,
  projectRemoteContact,
  remoteContactVisible,
  snapshotForTerrainFrame,
  shouldResetRemoteInterpolation,
} from "./render/presence/presence_presentation.js";
import { RemoteAssetResolutionPolicy } from "./render/presence/remote_asset_policy.js";
import { gTolerancePresentation } from "./render/physiology/g_tolerance_presentation.js";
import { rapierBriefingText } from "./render/mission/rapier_guidance.js";
import { createHotSnapshotSource } from "./render/state/hot_snapshot.js";
import {
  CAMPAIGN_NODES,
  applyRapierSortieCredits,
  campaignNode,
  experienceById,
  experienceComingSoon,
  experienceLaunchable,
  loadCampaignProfile,
  nextCampaignNode,
  recommendedCampaignNode,
  saveCampaignProfile,
} from "./render/progression/campaign_progression.js";
import { FOREGROUND_FRAME_CONTRACT } from "./render/telemetry/frame_contract.js";
import { createFramePerfAggregator } from "./render/telemetry/frame_perf.js";
import {
  AdaptiveAiWorkBudget,
  AI_COMPUTE_LEVEL,
} from "./render/telemetry/ai_frame_pressure.js?v=__RELEASE_BUILD__";
import {
  FRAME_GOVERNOR_ACTION,
  formatFrameGovernorStatus,
  FrameGovernorPolicy,
} from "./render/telemetry/frame_governor.js";
import { MeasuredTimeCompressionBudget } from "./render/telemetry/time_compression.js";
import {
  buildTelemetryBatch,
  retainTelemetryRowsUnderBackpressure,
} from "./render/telemetry/telemetry_batch.js?v=__RELEASE_BUILD__";
import {
  createTelemetryOutbox,
  drainTelemetryOutbox,
} from "./render/telemetry/telemetry_outbox.js?v=__RELEASE_BUILD__";
import { createShellHealthBeacon, readLocalShellIncidents } from "./render/telemetry/shell_health.js?v=__RELEASE_BUILD__";
import { detectEmbeddedBrowser } from "./render/shell/inapp_browser.js?v=__RELEASE_BUILD__";
import { applyShellTheme } from "./render/shell/shell_theme.js?v=__RELEASE_BUILD__";
import { standaloneNavigationHref } from "./render/shell/standalone_navigation.js?v=__RELEASE_BUILD__";
import {
  createBootWatchdog,
  resourceProgressCounter,
} from "./render/shell/boot_watchdog.js?v=__RELEASE_BUILD__";
import { bootFallbackModel, mountBootFallback, dismissStalledBootFallback } from "./render/shell/boot_fallback.js?v=__RELEASE_BUILD__";
import {
  CONTROL_BINDINGS,
  controlCodeLabel,
  keyboardMapForSettings,
  loadPlayerSettings,
  rebindControl,
  resetControlBindings,
  savePlayerSettings,
} from "./render/settings/player_settings.js?v=__RELEASE_BUILD__";
import {
  TOY_PALETTE,
  downedToyPose,
  presentText,
} from "./render/toy/toy_pass.js?v=__RELEASE_BUILD__";
import {keyCap} from "./render/input/key_hints.js?v=__RELEASE_BUILD__";
import {
  appendBindingKey,
  renderControlLegend,
  renderKeyColumn,
  renderKeyHintRow,
  renderPlayerKeyHint,
} from "./render/input/key_label_ui.js?v=__RELEASE_BUILD__";
import {
  AUTHORITY_TICK_HZ,
  DEFAULT_TELEMETRY_TICK_STRIDE,
  TELEMETRY_SAMPLE_SCHEDULE,
  TELEMETRY_SAMPLE_TARGET_HZ,
  TelemetrySampleScheduler,
} from "./render/telemetry/sample_scheduler.js";
import {
  DEFAULT_KEYFRAME_INTERVAL_SAMPLES,
  ensureTelemetryChunkHeader,
  ensureTelemetryChunkKeyframe,
  releaseTelemetryMaterializedStates,
  TelemetryStateEncoder,
  TELEMETRY_STATE_ENCODING,
} from "./render/telemetry/state_delta.js";
import {
  AdaptiveResolutionController,
  createVisualRuntime,
  normalizeVisualProfile,
} from "./render/visual/index.js";
import {
  createKoreaEffectsFactory,
  createKoreaEnvironmentFactory,
} from "./render/visual/korea_pack_adapters.js";
import { AsyncTransitionQueue } from "./render/visual/async_transition_queue.js";
import {
  configureSceneBuilders,
  createAwacs,
  createBanditDestruction,
  createCarrier,
  createCarrierRuntimePresentation,
  createConventionalRunwayPresentation,
  createDecisionSupportSea,
  createDecisionSupportSky,
  createDrone,
  createF14,
  createF22,
  createGlider,
  createGunEffects,
  createHiddenPresentation,
  createLitEnvironment,
  createOneWayAttackDrone,
  createRapier,
  createRapierDispersedStrip,
  createRapierGunDrone,
  createTransport,
  createWingtipVortexPair,
  updateConventionalRunwayPresentation,
} from "./render/scene/scene_builders.js?v=__RELEASE_BUILD__";
import { createHighAltitudeBalloon } from "./render/scene/high_altitude_balloon.js?v=__RELEASE_BUILD__";
import { createSu27 } from "./render/scene/su27_surrogate.js?v=__RELEASE_BUILD__";
import {
  cueInterfaceSound,
  setFlightAudioEnabled,
  suspendFlightAudio,
  updateFlightAudio,
} from "./render/audio/flight_audio.js?v=__RELEASE_BUILD__";
import {
  primeCasevacAudio,
  setCasevacAudioEnabled,
  updateCasevacAudio,
} from "./render/audio/casevac_audio.js";

const DEG = Math.PI / 180;
const MAX_GIMBAL_YAW = PADLOCK_LIMITS.yawRad;
const MAX_GIMBAL_PITCH = PADLOCK_LIMITS.pitchRad;
const TRACKPAD_LOOK_RELEASE_MS = 110;
const MAX_TRACERS = 48;
const SUN_DIRECTION = new THREE.Vector3(0.50, 0.28, -0.82).normalize();
const CLEAR_AIR_VISIBILITY_M = 100_000;
const CASEVAC_PICKUP_SITE_ID = "location.ukraine.casevac-pickup-a.v1";
const CASEVAC_RECEIVER_SITE_ID = "location.ukraine.casevac-handoff-a.v1";
const CASEVAC_SCENERY_SEED = 13;
const CASEVAC_QUIET_SEEN_STORAGE = "guns-only.casevac-quiet-seen.v1";

// Production visuals must carry decision-relevant truth. The generated Korea environment and
// cockpit remain useful authoring fixtures in their labs, but neither is allowed into the flying
// view until it represents authoritative state and passes an in-mission visual review. Pack weapon
// and damage effects remain enabled because each one is evidence of a real simulation event.
const PRODUCTION_PACK_ENVIRONMENT_ENABLED = false;
// Tactical clouds are authoritative weather. Production uses the bounded impostor path; the richer
// ray-marched path stays available for an explicit, frame-governed high-end mode.
const PRODUCTION_SIMULATED_CLOUDS_ENABLED = true;
const PRODUCTION_ESCORT_PRESENTATION_ENABLED = false;
const PRODUCTION_NONCOMBAT_WORLD_BOGEYS_VISIBLE = false;
const PRODUCTION_KOREA_TERRAIN_ENABLED = true;
// Keep production on the pack-owned, validated terrain product. A peninsula atlas must not become
// browser-reachable until its source lock, pack manifest, licence closure, and custom-host delivery
// have passed the same release gate as the rest of the pack.
const DEVELOPMENT_KOREA_ATLAS_MANIFEST_URL = null;
const UKRAINE_2030S_TERRAIN_ID = "terrain.ukraine.rapier-range.atlas.v1";
const UKRAINE_TRAINING_TERRAIN_MANIFEST_URL = new URL(
  "./content/packs/ukraine-modern/environment/terrain-atlas/rapier-range.atlas.manifest.json",
  import.meta.url,
).href;
const UKRAINE_SONIACHNE_MISSION_FEATURE_PACK_ID =
  "mission-feature-pack.ukraine-modern.soniachne-clinic-a.v1";
const UKRAINE_SONIACHNE_MISSION_FEATURE_PACK_URL = new URL(
  "./content/packs/ukraine-modern/environment/hero-cells/"
    + "soniachne-clinic-a.feature-pack.json",
  import.meta.url,
).href;
const UKRAINE_RAPIER_STRIP_MISSION_FEATURE_PACK_ID =
  "mission-feature-pack.ukraine-modern.rapier-eastern-strip.v1";
const UKRAINE_RAPIER_STRIP_MISSION_FEATURE_PACK_URL = new URL(
  "./content/packs/ukraine-modern/environment/hero-cells/"
    + "rapier-eastern-strip.feature-pack.json",
  import.meta.url,
).href;
const SHA256_HEX_PATTERN = /^[0-9a-f]{64}$/;

function normalizedContractText(value) {
  return typeof value === "string" ? value.trim() : "";
}

function normalizedSha256(value) {
  return normalizedContractText(value).toLowerCase();
}

function missionFeaturePackCacheIdentity(state = null) {
  const featurePackId = normalizedContractText(state?.mission_feature_pack_id);
  const sha256 = normalizedSha256(state?.mission_feature_pack_sha256);
  return `mission-feature:${encodeURIComponent(featurePackId || "none")}`
    + `@${sha256 || "none"}`;
}

function missionFeaturePackRequest(state = null) {
  const featurePackId = normalizedContractText(state?.mission_feature_pack_id);
  const sha256 = normalizedSha256(state?.mission_feature_pack_sha256);
  const ukraineTheatre = state?.terrain_profile_id === UKRAINE_2030S_TERRAIN_ID;
  let url = "";
  if (featurePackId === UKRAINE_SONIACHNE_MISSION_FEATURE_PACK_ID) {
    url = UKRAINE_SONIACHNE_MISSION_FEATURE_PACK_URL;
  } else if (featurePackId === UKRAINE_RAPIER_STRIP_MISSION_FEATURE_PACK_ID) {
    url = UKRAINE_RAPIER_STRIP_MISSION_FEATURE_PACK_URL;
  }
  return Object.freeze({
    featurePackId,
    sha256,
    required: state?.mission_feature_pack_required === true,
    supported: ukraineTheatre && url.length > 0,
    url,
  });
}

async function sha256Hex(bytes) {
  if (!globalThis.crypto?.subtle) {
    throw new Error("SHA-256 verification is unavailable in this browser.");
  }
  const digest = await globalThis.crypto.subtle.digest("SHA-256", bytes);
  return [...new Uint8Array(digest)]
    .map((value) => value.toString(16).padStart(2, "0"))
    .join("");
}

function validateMissionFeaturePack(pack, request) {
  if (!pack || typeof pack !== "object" || Array.isArray(pack)) {
    throw new TypeError("Mission feature pack must be a JSON object.");
  }
  if (pack.schemaVersion !== "1.0.0") {
    throw new TypeError(`Unsupported mission feature schema ${pack.schemaVersion}.`);
  }
  if (pack.featurePackId !== request.featurePackId) {
    throw new TypeError(`Mission feature pack identity mismatch: ${pack.featurePackId}.`);
  }
  if (typeof pack.packVersion !== "string" || !pack.packVersion.trim()) {
    throw new TypeError("Mission feature pack version is required.");
  }
  if (pack.theatre?.terrainId !== UKRAINE_2030S_TERRAIN_ID) {
    throw new TypeError(`Mission feature pack terrain mismatch: ${pack.theatre?.terrainId}.`);
  }
  const anchor = pack.coordinateFrame?.anchorSourceM;
  if (!pack.coordinateFrame || typeof pack.coordinateFrame !== "object"
      || !anchor || typeof anchor !== "object" || Array.isArray(anchor)
      || !Number.isFinite(anchor.eastM)
      || !Number.isFinite(anchor.upM)
      || !Number.isFinite(anchor.northM)) {
    throw new TypeError("Mission feature pack coordinate frame is invalid.");
  }
  const presentationOnly = pack.authority?.mode === "presentation_only"
    && pack.authority?.targetableByDefault === false
    && pack.authority?.collisionAuthority === "none"
    && pack.authority?.damageAuthority === "none"
    && pack.authority?.navigationAuthority === "none"
    && pack.authority?.landingZoneAuthority === "none";
  if (!presentationOnly
      || !pack.renderBudgets || typeof pack.renderBudgets !== "object"
      || !Array.isArray(pack.features)
      || pack.features.length === 0
      || pack.features.some((feature) =>
        feature?.presentationOnly !== true || feature?.targetable !== false)
      || !Array.isArray(pack.landingZones)
      || !Array.isArray(pack.ambientExclusionZones)) {
    throw new TypeError("Mission feature pack presentation authority or collections are invalid.");
  }
  return pack;
}

async function loadMissionFeaturePack(request, fetchImpl) {
  if (!request.featurePackId) {
    if (request.required) throw new Error("Required mission feature pack ID is missing.");
    return null;
  }
  if (!request.supported) {
    if (request.required) {
      throw new Error(`Required mission feature pack is unsupported: ${request.featurePackId}.`);
    }
    return null;
  }
  if (!SHA256_HEX_PATTERN.test(request.sha256)) {
    if (request.required) {
      throw new Error(`Required mission feature pack SHA-256 is invalid: ${request.sha256}.`);
    }
    return null;
  }
  try {
    const versionedUrl = new URL(request.url);
    versionedUrl.searchParams.set("sha256", request.sha256);
    const response = await fetchImpl(versionedUrl.href, {
      cache: "no-cache",
      headers: { Accept: "application/json" },
    });
    if (!response.ok) {
      throw new Error(`Mission feature pack request failed: ${response.status} ${versionedUrl}`);
    }
    const bytes = await response.arrayBuffer();
    const actualSha256 = await sha256Hex(bytes);
    if (actualSha256 !== request.sha256) {
      throw new Error("Mission feature pack SHA-256 does not match the mission snapshot.");
    }
    let pack;
    try {
      pack = JSON.parse(new TextDecoder().decode(bytes));
    } catch (error) {
      throw new TypeError(`Mission feature pack JSON is invalid: ${error.message}`);
    }
    return validateMissionFeaturePack(pack, request);
  } catch (error) {
    if (request.required) throw error;
    console.warn("Optional mission feature pack unavailable; continuing without it.", error);
    return null;
  }
}

const sceneCanvas = document.querySelector("#scene");
const hudCanvas = document.querySelector("#hud");
const bootScreen = document.querySelector("#boot");
const fatalScreen = document.querySelector("#fatal");
const fatalMessage = document.querySelector("#fatal-message");
const multiplayerStatus = document.querySelector("#multiplayer-status");
const pauseButton = document.querySelector("#pause-button");
const flightAnnouncer = document.querySelector("#flight-announcer");
const pilotPhysiology = document.querySelector("#pilot-physiology");
const pilotPhysiologyCue = document.querySelector("#pilot-physiology-cue");
const viewStatus = document.querySelector("#view-status");
const touchGcasPaddle = document.querySelector("#touch-gcas-paddle");
const touchControls = document.querySelector("#touch-controls");
const touchPadlockButton = touchControls?.querySelector('[data-pulse-key="KeyV"]') ?? null;
const touchThrottleControls = document.querySelector("#touch-throttle-controls");
const touchThrottleRocker = touchControls?.querySelector('[data-mobile-action="throttle-rocker"]') ?? null;
const touchThrottleRockerKnob = document.querySelector("#touch-throttle-rocker-knob");
const touchThrottleRockerLabel = touchThrottleRockerKnob?.querySelector(".throttle-rocker-label")
  ?? null;
const touchThrottleHelp = document.querySelector("#touch-throttle-help");
const touchThrottleLever = touchControls?.querySelector('[data-mobile-action="throttle-lever"]')
  ?? null;
const touchThrottleLeverValue = document.querySelector("#touch-throttle-lever-value");
const touchWaveOffButton = document.querySelector("#touch-wave-off");
const touchContextControls = document.querySelector("#touch-context-controls");
const touchGearButton = document.querySelector("#touch-gear");
const touchFlapUpButton = document.querySelector("#touch-flap-up");
const touchFlapDownButton = document.querySelector("#touch-flap-down");
const touchLimitOverride = document.querySelector("#touch-limit-override");
const touchWingSweepForward = document.querySelector("#touch-wing-sweep-forward");
const touchWingSweepAft = document.querySelector("#touch-wing-sweep-aft");
const touchWingSweepAuto = document.querySelector("#touch-wing-sweep-auto");
const touchTargetCycleButton = touchControls?.querySelector('[data-mobile-action="target-cycle"]')
  ?? null;
const touchTargetLabel = document.querySelector("#touch-target-label");
const touchPadlockState = document.querySelector("#touch-padlock-state");
const touchTargetNumber = document.querySelector("#touch-target-number");
const touchFireButton = document.querySelector("#touch-fire");
const touchCarrierRtbButton = document.querySelector("#touch-carrier-rtb");
const portraitChips = document.querySelector("#portrait-chips");
const fallbackStick = touchControls?.querySelector('[data-mobile-action="virtual-stick"]') ?? null;
const fallbackStickKnob = document.querySelector("#fallback-stick-knob");
const fallbackStickLabel = fallbackStick?.querySelector(".fallback-stick-label") ?? null;
const fallbackStickHelp = document.querySelector("#fallback-stick-help");
const targetStick = touchControls?.querySelector('[data-mobile-action="target-stick"]') ?? null;
const targetStickKnob = document.querySelector("#target-stick-knob");
const targetStickLabel = targetStick?.querySelector(".fallback-stick-label") ?? null;
const targetStickHelp = document.querySelector("#target-stick-help");
const tiltPrompt = document.querySelector("#tilt-prompt");
const tiltStatus = document.querySelector("#tilt-status");
const readyScreen = document.querySelector("#ready-screen");
const readyMissionStrip = document.querySelector("#ready-mission-strip");
const sortieGrade = document.querySelector("#sortie-grade");
const sortieGradeKills = document.querySelector("#sortie-grade-kills");
const sortieGradeAccuracy = document.querySelector("#sortie-grade-accuracy");
const sortieGradeG = document.querySelector("#sortie-grade-g");
const sortieGradeTime = document.querySelector("#sortie-grade-time");
const readyKicker = document.querySelector("#ready-kicker");
const readyTitle = document.querySelector("#ready-title");
const readyBrief = document.querySelector("#ready-brief");
const readySortie = document.querySelector("#ready-sortie");
const readyConfig = document.querySelector("#ready-config");
const readySortieLabel = document.querySelector("#ready-sortie-label");
const readyConfigLabel = document.querySelector("#ready-config-label");
const readyControls = document.querySelector("#ready-controls");
const readyCorrection = document.querySelector("#ready-correction");
const f22ResultRoot = document.querySelector("#f22-result");
// Session-clock reading at the current attempt's Begin (attempt_clock.js). Kept after the
// logbook entry closes so the result instrument can still show this attempt's duration.
let attemptStartSimSeconds = null;
// Combat-result boundary latch: the player entity it was shown for, and when the kernel first
// reported the finite fight complete (see observeCombatResultBoundary).
let combatResultShownFor = null;
let combatCompleteSeenAt = null;
const readyPractice = document.querySelector("#ready-practice");
const readyDeckConfig = document.querySelector("#ready-deck-config");
const readyDeckButtons = [...document.querySelectorAll("[data-deck-configuration]")];
const readyTopGunPicker = document.querySelector('[data-program-node="top-gun"]');
const readyCircuitsPreflight = document.querySelector("#ready-circuits-preflight");
const readyCircuitsLegs = document.querySelector("#ready-circuits-legs");
const readyCircuitsCue = document.querySelector("#ready-circuits-cue");
const readyCircuitsModes = document.querySelector("#ready-circuits-modes");
const readyCircuitsConfigBody = document.querySelector("#ready-circuits-config-body");
const readyMenuTitle = document.querySelector("#ready-menu-title");
const readyMenuHelp = document.querySelector("#ready-menu-help");
const readySelector = document.querySelector("#ready-selector");
const readyProgramButtons = [...document.querySelectorAll("[data-program-node]")];
const readyProgramStatuses = [...document.querySelectorAll("[data-program-status]")];
const readyDomainButtons = [...document.querySelectorAll("[data-domain-filter]")];
const readyProgramProgress = document.querySelector("#ready-program-progress");
const readyStart = document.querySelector("#ready-start");
const readyStartLabel = readyStart.querySelector(".shell-action-label");
const readyStartKey = readyStart.querySelector(".shell-action-key");
const readyReplay = document.querySelector("#ready-replay");
const readyHandoff = document.querySelector("#ready-handoff");
const readyIntroReplay = document.querySelector("#ready-intro-replay");
const readySettings = document.querySelector("#ready-settings");
const readyRestart = document.querySelector("#ready-restart");
const readyReturn = document.querySelector("#ready-return");
const readyHint = document.querySelector("#ready-hint");
const readyRouteNotice = document.querySelector("#ready-route-notice");
const readyBuild = document.querySelector("#ready-build");
const readyBuildReload = document.querySelector("#ready-build-reload");
const readyCasevacRouteBriefing = createCasevacRouteBriefing(document, {
  mount: readyBrief?.parentElement ?? document.body,
  after: readyBrief,
});
const incidentReplayOverlay = document.querySelector("#incident-replay-overlay");
const incidentReplayTitle = incidentReplayOverlay?.querySelector(".replay-title") ?? null;
const incidentReplayTime = document.querySelector("#incident-replay-time");
const incidentReplayMetrics = document.querySelector("#incident-replay-metrics");
const incidentReplayEvent = document.querySelector("#incident-replay-event");
const incidentReplayOutcome = document.querySelector("#incident-replay-outcome");
const incidentReplayGrade = document.querySelector("#incident-replay-grade");
const incidentReplayCause = document.querySelector("#incident-replay-cause");
const incidentReplayCorrection = document.querySelector("#incident-replay-correction");
const incidentReplayProgress = document.querySelector("#incident-replay-progress");
const incidentReplayDecision = document.querySelector("#incident-replay-decision");
const incidentReplaySkip = document.querySelector("#incident-replay-skip");
const incidentReplayScrubber = document.querySelector("#incident-replay-scrubber");
const incidentReplayPlay = document.querySelector("#incident-replay-play");
const incidentReplayEventJump = document.querySelector("#incident-replay-event-jump");
const incidentReplayRate = document.querySelector("#incident-replay-rate");
const incidentReplayCamera = document.querySelector("#incident-replay-camera");
const settingsScreen = document.querySelector("#settings-screen");
const settingsClose = document.querySelector("#settings-close");
const settingsAudio = document.querySelector("#setting-audio");
const settingsMusic = document.querySelector("#setting-music");
const settingsInterfaceSounds = document.querySelector("#setting-interface-sounds");
const settingsRadioVoice = document.querySelector("#setting-radio-voice");
const settingsRadioCaptions = document.querySelector("#setting-radio-captions");
const settingsAutoGcas = document.querySelector("#setting-autogcas");
const settingsTouchRudderStick = document.querySelector("#setting-touch-rudder-stick");
const settingsHighContrast = document.querySelector("#setting-high-contrast");
const settingsReducedMotion = document.querySelector("#setting-reduced-motion");
const settingsLargeText = document.querySelector("#setting-large-text");
const settingsToyMode = document.querySelector("#setting-toy-mode");
const settingsTelemetrySharing = document.querySelector("#setting-telemetry-sharing");
const settingsTiltSensitivity = document.querySelector("#setting-tilt-sensitivity");
const settingsTiltSensitivityValue = document.querySelector("#setting-tilt-sensitivity-value");
const settingsKeyboardBindings = document.querySelector("#settings-keyboard-bindings");
const settingsBindings = document.querySelector("#settings-bindings");
const settingsResetBindings = document.querySelector("#settings-reset-bindings");
const rapierRadio = document.querySelector("#rapier-radio");
const rapierRadioText = document.querySelector("#rapier-radio-text");
const navConsole = document.querySelector("#nav-console");
const navMeshMapCanvas = document.querySelector("#nav-mesh-map");
const navUi = navConsole ? bindNavNdChrome(document) : null;

let meshNavMap = null;
let meshNdFollow = true;
let meshNdTourArm = false;
let topGunPostKillChoiceVisible = false;
const topGunRtbDisclosureLatch = new TopGunRtbDisclosureLatch();
function ensureMeshNavMap(bridgeRef) {
  if (meshNavMap || !navMeshMapCanvas) return meshNavMap;
  meshNavMap = createMeshNavMap(navMeshMapCanvas, {
    onSelectPlace(placeId) {
      if (meshNdTourArm && bridgeRef?.MeshTourAppendPlace) {
        bridgeRef.MeshTourAppendPlace(placeId);
        return;
      }
      bridgeRef?.SetMeshActivePlace?.(placeId);
    },
    onFreeFix(eastM, northM) {
      if (meshNdTourArm && bridgeRef?.MeshTourAppendFreeFix) {
        bridgeRef.MeshTourAppendFreeFix(eastM, northM, null);
        return;
      }
      bridgeRef?.SetMeshFreeFix?.(eastM, northM, null);
    },
    onDragDest(eastM, northM) {
      bridgeRef?.SetMeshFreeFix?.(eastM, northM, null);
    },
    getFollowMode() {
      return meshNdFollow;
    },
  });
  return meshNavMap;
}

function bindMeshNdToolbar(bridgeRef) {
  if (!navUi) return;
  const setFollow = (follow) => {
    meshNdFollow = follow;
    if (navUi.follow) navUi.follow.dataset.active = follow ? "true" : "false";
    if (navUi.free) navUi.free.dataset.active = follow ? "false" : "true";
    meshNavMap?.setFollowMode?.(follow);
  };
  navUi.follow?.addEventListener("click", () => setFollow(true));
  navUi.free?.addEventListener("click", () => setFollow(false));
  navUi.tourAdd?.addEventListener("click", () => {
    meshNdTourArm = !meshNdTourArm;
    if (navUi.tourAdd) navUi.tourAdd.dataset.active = meshNdTourArm ? "true" : "false";
  });
  navUi.clearDest?.addEventListener("click", () => {
    bridgeRef?.ClearMeshTour?.();
    bridgeRef?.ClearMeshActiveDest?.();
    meshNdTourArm = false;
    if (navUi.tourAdd) navUi.tourAdd.dataset.active = "false";
  });
  const procButtons = [
    [navUi.procNone, 0],
    [navUi.procOverhead, 1],
    [navUi.procDownwind, 2],
    [navUi.procStraight, 3],
  ];
  for (const [button, kind] of procButtons) {
    button?.addEventListener("click", () => {
      bridgeRef?.SetRecoveryProcedure?.(kind);
    });
  }
  setFollow(true);
}

let lastRapierRadioSequence = 0;

function radioValue(state, field) {
  return state?.[`radio_${field}`] ?? state?.[`rapier_radio_${field}`];
}

function updateMissionRadio(state) {
  if (!rapierRadio) return;
  if (!state) {
    rapierRadio.hidden = true;
    lastRapierRadioSequence = 0;
    return;
  }

  const sequence = Math.max(0, Math.floor(Number(radioValue(state, "sequence")) || 0));
  if (sequence === 0 && lastRapierRadioSequence > 0) lastRapierRadioSequence = 0;
  const rawText = radioValue(state, "text");
  const rawSpeaker = radioValue(state, "speaker");
  const text = typeof rawText === "string" ? rawText.trim() : "";
  const speaker = typeof rawSpeaker === "string" ? rawSpeaker.trim() : "";
  const priority = Math.max(0, Math.min(2,
    Math.floor(Number(radioValue(state, "priority")) || 0)));

  if (sequence > 0 && sequence !== lastRapierRadioSequence && text) {
    lastRapierRadioSequence = sequence;
    if (rapierRadioText)
      rapierRadioText.textContent = presentText(
        `${speaker || "R/T"}: ${text}`,
        playerSettings.toyMode !== false,
      );
  }

  const active = radioValue(state, "active") === true;
  const captionsEnabled = playerSettings?.radioCaptions === true;
  rapierRadio.hidden = !captionsEnabled || !active || !text;
  rapierRadio.setAttribute("aria-hidden", captionsEnabled ? "false" : "true");
  rapierRadio.dataset.active = active ? "true" : "false";
  rapierRadio.dataset.priority = String(priority);
}

/// Mesh ND: map-first solution strip. Legacy TF rows removed.
function updateNavConsole(state) {
  if (!navConsole || !navUi) return;
  const mesh = meshNavPresentation(state);
  const home = recoveryNavigationPresentation(state);
  const selected = selectCarrierSortieNavigationPresentation(
    state,
    { mesh, home },
  );
  const route = selected?.source === "route" ? selected.presentation : null;
  const selectedMesh = selected?.source === "mesh" ? selected.presentation : null;
  const decision = topGunNavDecision(state);
  const recoveryLesson = carrierRecoveryLesson(state);
  const relevant = selected !== null || decision !== null || recoveryLesson !== null;
  const openForAcceptedTopGunRtb = topGunRtbDisclosureLatch.update(state, {
    disclosureRelevant: relevant,
  });
  navConsole.hidden = !relevant;
  if (!relevant) {
    if (navConsole.open) navConsole.open = false;
    syncNavConsoleDisclosure();
    return;
  }
  const set = (node, textValue, condition) => {
    if (!node) return;
    node.textContent = textValue;
    node.dataset.state = condition;
  };
  if (navUi.decision) navUi.decision.hidden = decision === null;
  if (navUi.recoveryLesson) navUi.recoveryLesson.hidden = recoveryLesson === null;
  if (openForAcceptedTopGunRtb) {
    navConsole.open = true;
    syncNavConsoleDisclosure();
  }
  if (recoveryLesson) {
    navUi.recoveryStep.textContent = recoveryLesson.step;
    navUi.recoveryTitle.textContent = recoveryLesson.title;
    navUi.recoveryTargets.textContent = recoveryLesson.targets;
    navUi.recoveryAction.textContent = recoveryLesson.action;
  }
  if (decision) {
    navUi.decision.dataset.mode = decision.mode;
    navUi.decisionKicker.textContent = decision.kicker;
    navUi.decisionTitle.textContent = decision.title;
    navUi.decisionDetail.textContent = decision.detail;
    navUi.rtbAction.textContent = decision.action;
    navUi.rtbAction.disabled = pauseReasons.size > 0;
    const postKillChoice = decision.mode === "post-kill";
    if (postKillChoice && !topGunPostKillChoiceVisible) {
      navConsole.open = true;
      syncNavConsoleDisclosure();
    }
    topGunPostKillChoiceVisible = postKillChoice;
  } else {
    topGunPostKillChoiceVisible = false;
  }
  const num = (key) => {
    const value = state?.[key];
    if (value === null || value === undefined || value === "") return null;
    const number = Number(value);
    return Number.isFinite(number) ? number : null;
  };
  // Every readout below tests its value against null and formats anything else. A non-finite
  // number is not null, so NaN survives that test and reaches the formatter, which is how the
  // reserve margin shipped as the literal text "ABOVE NaN LB"; undefined survives it too and
  // throws on .toFixed, taking every readout after it down with it. `??` does not help, because
  // it only substitutes on null and undefined and passes NaN straight through. Normalize once,
  // where presentation values are chosen, rather than hardening eight separate call sites.
  const finite = (value) =>
    (typeof value === "number" && Number.isFinite(value) ? value : null);

  const patternOnly = state?.rapier_pattern_only === true;
  const legRaw = typeof state?.rapier_circuit_leg === "string" ? state.rapier_circuit_leg : "";
  const legLabel = legRaw ? legRaw.replaceAll("_", " ") : "";
  const recoveryName = typeof state?.recovery_display_name === "string"
    && state.recovery_display_name.trim()
    ? state.recovery_display_name.trim().toUpperCase()
    : state?.rapier_mission_available === true
      ? "DISPERSED STRIP · HOME" : "RECOVERY POINT · HOME";
  const destinationName = recoveryLesson
    ? `CASE I · ${recoveryLesson.shortLabel}`
    : route
    ? (route.phaseLabel === route.fixLabel
      ? route.fixLabel : `${route.phaseLabel} · ${route.fixLabel}`)
    : selectedMesh
    ? selectedMesh.displayName.toUpperCase()
    : (patternOnly && legLabel ? `CIRCUITS · ${legLabel}` : recoveryName);
  set(navUi.destination, destinationName, "nominal");

  const bearingDeg = route?.bearingDeg ?? selectedMesh?.bearingDeg ?? home.bearingDeg;
  const rangeNm = route?.rangeNm ?? selectedMesh?.rangeNm ?? home.rangeNm;
  const turnDeg = route?.turnDeg ?? selectedMesh?.turnDeg ?? home.turnDeg;
  // No browser-side ETA is inferred for an authored carrier fix. Home/Mesh travel state belongs
  // to those sources and must not leak an ARRIVED/AWAY label under route-owned geometry.
  const etaMinutes = route ? null : selectedMesh?.etaMinutes ?? home.etaMinutes;
  const travelState = route ? null : selectedMesh?.travelState ?? home.travelState;
  // Route geometry owns where to fly. Home Plate still owns reserve arithmetic: a stale Mesh
  // destination must not replace the fuel truth underneath an active finite carrier-day route.
  const fuelSource = route ? home : (selectedMesh ?? home);
  const fuelNeedLb = fuelSource.fuelToDestLb ?? fuelSource.fuelToHomeLb;
  const fuelArrivalLb = fuelSource.fuelOnArrivalDestLb ?? fuelSource.fuelOnArrivalLb;
  const reserveTargetLb = fuelSource.reserveTargetLb;
  const reserveMarginLb = fuelSource.reserveMarginViaDestLb ?? fuelSource.reserveMarginLb;
  const nmPerMin = fuelSource.nmPerMin;
  const lbPerMin = fuelSource.lbPerMin;
  const lbPerNm = fuelSource.lbPerNm;
  // The selection expressions above are pinned as source text by
  // render/nav/tests/carrier_sortie_runtime_wiring.test.mjs, which guards the route/Mesh/Home
  // fuel-truth precedence. Leave them exact and normalize for display here instead: the readouts
  // below compare against null, and a non-finite value is not null, which is how the reserve
  // margin reached the screen as the literal text "ABOVE NaN LB". `??` does not help either, as
  // it substitutes only on null and undefined and passes NaN straight through.
  const fuelNeedShown = finite(fuelNeedLb);
  const fuelArrivalShown = finite(fuelArrivalLb);
  const reserveTargetShown = finite(reserveTargetLb);
  const reserveMarginShown = finite(reserveMarginLb);
  const nmPerMinShown = finite(nmPerMin);
  const lbPerMinShown = finite(lbPerMin);
  const lbPerNmShown = finite(lbPerNm);

  set(navUi.bearing, bearingDeg !== null
    ? `${String(Math.round((bearingDeg % 360 + 360) % 360)).padStart(3, "0")}°`
    : "—",
  bearingDeg !== null ? "nominal" : "unknown");
  set(navUi.range, rangeNm !== null
    ? `${rangeNm < 10 ? rangeNm.toFixed(1) : Math.round(rangeNm)} NM`
    : "—",
  rangeNm !== null ? "nominal" : "unknown");

  let etaText = "—";
  let progressState = "unknown";
  if (travelState === "arrived") {
    etaText = "ARRIVED";
    progressState = "nominal";
  } else if (travelState === "outbound") {
    etaText = "AWAY";
    progressState = "caution";
  } else if (travelState === "abeam") {
    etaText = "ABEAM";
    progressState = "caution";
  } else if (travelState === "inbound" && etaMinutes !== null) {
    etaText = `${Math.max(0, Math.round(etaMinutes))} MIN`;
    progressState = "nominal";
  }
  set(navUi.eta, etaText, progressState);
  set(navUi.turn, turnDeg !== null
    ? (Math.abs(turnDeg) < 3 ? "STEADY"
      : `${turnDeg < 0 ? "LEFT" : "RIGHT"} ${Math.round(Math.abs(turnDeg))}°`)
    : "—",
  turnDeg !== null ? "nominal" : "unknown");

  const fuelLb = num("fuel_lb");
  set(navUi.fuelHave, formatWholeLb(fuelLb), fuelLb !== null ? "nominal" : "unknown");
  set(navUi.fuelNeed, formatWholeLb(fuelNeedShown),
    fuelNeedShown !== null ? "nominal" : "unknown");
  set(navUi.fuelArrival, formatWholeLb(fuelArrivalShown),
    fuelArrivalShown !== null
      ? fuelArrivalShown < 0 ? "warning" : "nominal"
      : "unknown");
  const reserveCautionThreshold = reserveTargetShown !== null
    ? reserveTargetShown * 0.10 : 0;
  set(navUi.fuelMargin,
    reserveMarginShown === null
      ? "—"
      : reserveMarginShown < 0
        ? `BELOW ${Math.round(-reserveMarginShown)} LB`
        : `ABOVE ${Math.round(reserveMarginShown)} LB`,
    reserveMarginShown === null ? "unknown"
      : reserveMarginShown < 0 ? "warning"
        : reserveMarginShown < reserveCautionThreshold ? "caution" : "nominal");

  set(navUi.nmPerMin, nmPerMinShown !== null
    ? `${nmPerMinShown.toFixed(1)}` : "—",
  nmPerMinShown !== null ? "nominal" : "unknown");
  set(navUi.lbPerMin, lbPerMinShown !== null
    ? `${Math.round(lbPerMinShown)}` : "—",
  lbPerMinShown !== null ? "nominal" : "unknown");
  set(navUi.lbPerNm, lbPerNmShown !== null
    ? `${lbPerNmShown.toFixed(2)}` : "—",
  lbPerNmShown !== null ? "nominal" : "unknown");

  const procLabel = procedureLabelFromState(state);
  set(navUi.procedure, procLabel, procLabel === "NONE" ? "unknown" : "nominal");
  const homeKnown = home.recoveryPointKnown || state?.mesh_home_place_id;
  for (const [button, kind] of [
    [navUi.procNone, 0],
    [navUi.procOverhead, 1],
    [navUi.procDownwind, 2],
    [navUi.procStraight, 3],
  ]) {
    if (!button) continue;
    button.disabled = !homeKnown && kind !== 0;
    const activeKind = Number(state?.recovery_procedure_kind) || 0;
    button.dataset.active = activeKind === kind ? "true" : "false";
  }

  const map = ensureMeshNavMap(typeof bridge !== "undefined" ? bridge : null);
  if (map) {
    const headingRad = num("heading") ?? ((num("hdg_deg") ?? 0) * Math.PI / 180);
    map.draw({
      ownshipEastM: num("px") ?? 0,
      ownshipNorthM: num("pz") ?? 0,
      headingRad,
      places: parseMeshPlaceCatalog(state),
      activePlaceId: route ? null : selectedMesh?.placeId ?? null,
      activeEastM: route?.target.eastM ?? num("mesh_active_east_m"),
      activeNorthM: route?.target.northM ?? num("mesh_active_north_m"),
      transitMode: selectedMesh?.transitMode
        ?? (typeof state?.mesh_transit_mode === "string" ? state.mesh_transit_mode : "mission_gated"),
      follow: meshNdFollow,
      tourStops: parseMeshTour(state),
      procedureGates: recoveryLesson && Array.isArray(state?.approach_gates)
        ? state.approach_gates.filter((gate) => Number.isFinite(Number(gate?.east_m))
          && Number.isFinite(Number(gate?.north_m))).map((gate) => ({
            eastM: Number(gate.east_m),
            northM: Number(gate.north_m),
            active: gate.active === true,
          }))
        : parseRecoveryGates(state),
    });
  }

  navConsole.dataset.relevance = "navigation";
}

function requestCombatHandoffFromNav() {
  const decision = topGunNavDecision(latestState);
  if (!bridge || !knockItOffControl || !decision || pauseReasons.size > 0) return false;
  const code = playerSettings.bindings.knockItOff || knockItOffControl.defaultCode;
  const typedRequest = typeof bridge.RequestReturnToBase === "function";
  const accepted = typedRequest
    ? bridge.RequestReturnToBase() === true
    : pressMappedKey(code, "nav-rtb", knockItOffControl.gkey);
  if (!accepted) {
    if (viewStatus) viewStatus.textContent = "Call It A Day unavailable in this phase";
    recorder.event("combat-handoff", "rejected", {
      source: "navigation-button",
      code,
      typed_request: typedRequest,
    });
    return false;
  }
  if (!typedRequest) releaseMappedKey(code, "nav-rtb");
  if (navUi?.rtbAction) navUi.rtbAction.disabled = true;
  if (viewStatus) viewStatus.textContent = decision.action.includes("CARRIER")
    ? decision.mode === "post-kill"
      ? "RTB selected · carrier approach loading"
      : "RTB selected · relief inbound · carrier approach loading"
    : decision.mode === "return"
      ? "RTB selected · runway corridor loading"
      : "RTB selected · relief inbound · runway corridor loading";
  recorder.event("combat-handoff", "requested", {
    source: "navigation-button",
    typed_request: typedRequest,
  });
  sceneCanvas.focus({ preventScroll: true });
  return true;
}

navUi?.rtbAction?.addEventListener("click", requestCombatHandoffFromNav);


function bindCircuitsSystemsActions() {
  for (const button of document.querySelectorAll("[data-circuits-action]")) {
    button.addEventListener("click", () => {
      const action = button.getAttribute("data-circuits-action");
      if (action === "toggleClean" && typeof bridge?.SetCircuitsCleanMode === "function") {
        const next = latestState?.rapier_circuits_clean !== true;
        bridge.SetCircuitsCleanMode(next);
        if (viewStatus) viewStatus.textContent = next
          ? "Circuits clean mode on · no random faults"
          : "Circuits attrition armed";
      } else if (action === "induceFault" && typeof bridge?.InduceCircuitsUtilityFault === "function") {
        bridge.InduceCircuitsUtilityFault();
      }
    });
  }
}

const CONSOLE_LAYOUT_STORAGE = "guns-only.console-layout.v1";
const CIRCUITS_PREFLIGHT_STORAGE = "guns-only.circuits-preflight-open.v1";

function circuitsPreflightOpenPreference() {
  try {
    const stored = globalThis.localStorage?.getItem(CIRCUITS_PREFLIGHT_STORAGE);
    if (stored === null || stored === undefined) return true; // first Circuits visit: open
    return stored === "1";
  } catch {
    return true;
  }
}

function saveCircuitsPreflightOpenPreference(open) {
  try {
    globalThis.localStorage?.setItem(CIRCUITS_PREFLIGHT_STORAGE, open ? "1" : "0");
  } catch {
    // Ignore quota / private-mode failures; disclosure still works for the session.
  }
}

let circuitsPreflightRenderedFor = "";

function renderCircuitsPreflight(brief) {
  if (!readyCircuitsPreflight) return;
  const legs = brief?.preflightLegs;
  const modes = brief?.preflightModes;
  const show = selectedProgramNodeId === "rapier-circuits"
    && Array.isArray(legs) && legs.length > 0
    && Array.isArray(modes) && modes.length > 0;
  readyCircuitsPreflight.hidden = !show;
  if (!show) {
    circuitsPreflightRenderedFor = "";
    return;
  }
  if (circuitsPreflightRenderedFor === selectedProgramNodeId) return;

  if (readyCircuitsLegs) {
    readyCircuitsLegs.replaceChildren(...legs.map((leg) => {
      const item = document.createElement("li");
      item.textContent = leg.label;
      item.title = `${leg.intent} · ${leg.cue}`;
      return item;
    }));
  }
  if (readyCircuitsCue) {
    readyCircuitsCue.textContent = brief.preflightCue
      || "2,500 FT · 250 KT · BREAK 60° · BASE 45° · 3 NM FINAL · GEAR/FLAPS DOWNWIND";
  }
  if (readyCircuitsModes) {
    readyCircuitsModes.replaceChildren(...modes.map((mode) => {
      const chip = document.createElement("div");
      chip.className = "ready-circuits-mode";
      chip.setAttribute("role", "listitem");
      const label = document.createElement("strong");
      label.textContent = mode.label;
      const detail = document.createElement("span");
      detail.textContent = mode.detail;
      chip.append(label, detail);
      return chip;
    }));
  }
  if (readyCircuitsConfigBody) {
    readyCircuitsConfigBody.replaceChildren(...legs.map((leg) => {
      const row = document.createElement("tr");
      const name = document.createElement("th");
      name.scope = "row";
      name.textContent = leg.label;
      const cue = document.createElement("td");
      cue.textContent = `${leg.intent} · ${leg.cue}`;
      row.append(name, cue);
      return row;
    }));
  }
  readyCircuitsPreflight.open = circuitsPreflightOpenPreference();
  circuitsPreflightRenderedFor = selectedProgramNodeId;
}
function loadConsoleLayout() {
  try {
    return JSON.parse(localStorage.getItem(CONSOLE_LAYOUT_STORAGE) || "{}") || {};
  } catch {
    return {};
  }
}
function saveConsoleLayout(layout) {
  try {
    localStorage.setItem(CONSOLE_LAYOUT_STORAGE, JSON.stringify(layout));
  } catch {
    /* ignore quota */
  }
}
function enableDraggableConsole(panel) {
  if (!panel) return;
  const summary = panel.querySelector(":scope > summary");
  if (!summary) return;
  const layout = loadConsoleLayout();
  const saved = layout[panel.id];
  if (saved && Number.isFinite(saved.left) && Number.isFinite(saved.top)) {
    panel.style.left = `${saved.left}px`;
    panel.style.top = `${saved.top}px`;
    panel.style.right = "auto";
  }
  let drag = null;
  summary.addEventListener("pointerdown", (event) => {
    if (event.button !== 0) return;
    // Ignore clicks on the collapse affordance region near the right edge.
    const rect = summary.getBoundingClientRect();
    if (event.clientX > rect.right - 48) return;
    drag = {
      pointerId: event.pointerId,
      startX: event.clientX,
      startY: event.clientY,
      origLeft: panel.getBoundingClientRect().left,
      origTop: panel.getBoundingClientRect().top,
      moved: false,
    };
    summary.setPointerCapture(event.pointerId);
  });
  summary.addEventListener("pointermove", (event) => {
    if (!drag || event.pointerId !== drag.pointerId) return;
    const dx = event.clientX - drag.startX;
    const dy = event.clientY - drag.startY;
    if (!drag.moved && Math.hypot(dx, dy) < 4) return;
    drag.moved = true;
    event.preventDefault();
    const left = Math.min(window.innerWidth - 80, Math.max(8, drag.origLeft + dx));
    const top = Math.min(window.innerHeight - 48, Math.max(8, drag.origTop + dy));
    panel.style.left = `${left}px`;
    panel.style.top = `${top}px`;
    panel.style.right = "auto";
  });
  const endDrag = (event) => {
    if (!drag || event.pointerId !== drag.pointerId) return;
    if (drag.moved) {
      event.preventDefault();
      const next = loadConsoleLayout();
      next[panel.id] = {
        left: panel.getBoundingClientRect().left,
        top: panel.getBoundingClientRect().top,
      };
      saveConsoleLayout(next);
    }
    drag = null;
  };
  summary.addEventListener("pointerup", endDrag);
  summary.addEventListener("pointercancel", endDrag);
  summary.addEventListener("click", (event) => {
    // After a drag, suppress the details toggle once.
    if (summary.dataset.dragSuppressClick === "1") {
      event.preventDefault();
      delete summary.dataset.dragSuppressClick;
    }
  });
  summary.addEventListener("pointerup", (event) => {
    if (event.pointerId === undefined) return;
  }, true);
}

const testFlightConsole = document.querySelector("#test-flight-console");
function syncNavConsoleDisclosure() {
  const summary = navConsole?.querySelector("summary");
  summary?.setAttribute("aria-expanded", String(navConsole?.open === true));
  if (navConsole?.open && testFlightConsole?.open) {
    testFlightConsole.open = false;
    testFlightConsole.querySelector("summary")
      ?.setAttribute("aria-expanded", "false");
  }
}
navConsole?.addEventListener("toggle", syncNavConsoleDisclosure);
syncNavConsoleDisclosure();
enableDraggableConsole(navConsole);
enableDraggableConsole(testFlightConsole);
bindCircuitsSystemsActions();
const testFlightUi = testFlightConsole ? Object.freeze({
  engineRpm: document.querySelector("#tf-engine-rpm"),
  engineRunning: document.querySelector("#tf-engine-running"),
  primaryBus: document.querySelector("#tf-primary-bus"),
  hydraulicPressure: document.querySelector("#tf-hydraulic-pressure"),
  inletRecovery: document.querySelector("#tf-inlet-recovery"),
  gearHandle: document.querySelector("#tf-gear-handle"),
  gearNose: document.querySelector("#tf-gear-nose"),
  gearLeft: document.querySelector("#tf-gear-left"),
  gearRight: document.querySelector("#tf-gear-right"),
  flapLabel: document.querySelector("#tf-flap-label"),
  flapLever: document.querySelector("#tf-flap-lever"),
  flapLeft: document.querySelector("#tf-flap-left"),
  flapRight: document.querySelector("#tf-flap-right"),
  warningLine: document.querySelector("#tf-warning-line"),
  procedureLine: document.querySelector("#tf-procedure-line"),
  procedureScore: document.querySelector("#tf-procedure-score"),
  buttons: [...testFlightConsole.querySelectorAll("[data-test-action]")],
}) : null;

const coarsePointer = window.matchMedia?.("(pointer: coarse)").matches === true;
const touchCapable = navigator.maxTouchPoints > 0 || "ontouchstart" in window;
const smallViewport = Math.min(
  window.screen?.width || window.innerWidth,
  window.screen?.height || window.innerHeight,
) <= 900 || Math.min(window.innerWidth, window.innerHeight) <= 600;
// Local-only responsive QA seam. Browser automation cannot change pointer capabilities in the
// in-app browser, so an explicit localhost query can exercise the real touch layout without
// weakening production's coarse-pointer eligibility contract.
const localTouchPreview = ["localhost", "127.0.0.1"].includes(location.hostname)
  && new URL(location.href).searchParams.get("input") === "touch";
// Governor shed-rung QA (localhost-only, like the touch seam above): ?governorLevel=N
// forces N rungs once the sortie is ACTIVE so radius/fog/shadow states can be screenshot.
const governorQaLevel = ["localhost", "127.0.0.1"].includes(location.hostname)
  ? Number(new URL(location.href).searchParams.get("governorLevel"))
  : NaN;
let governorQaApplied = false;
let previousRunPausedForAudio = false;
const mobileControls = localTouchPreview || coarsePointer || (touchCapable && smallViewport);
document.documentElement.classList.toggle("touch-mode", mobileControls);
document.documentElement.classList.toggle("touch-primary", mobileControls);

let paintedReadyControls = null;

function paintReadyControls(text) {
  if (!readyControls) return;
  const key = `${mobileControls ? "m" : "d"}:${text ?? ""}`;
  if (paintedReadyControls === key) return;
  paintedReadyControls = key;
  if (!text) {
    readyControls.replaceChildren();
    return;
  }
  if (mobileControls) {
    readyControls.textContent = text;
    return;
  }
  renderControlLegend(readyControls, text);
}

// These painters run from renderPauseUi on every frame. Rebuilding the keycap nodes each call
// kept the console's DOM in perpetual churn, which the published smoke saw as a button that is
// never "stable" (Build 436 CI). Repaint only when the text or state actually changes.
let paintedReadyHint = null;
let paintedReadyStartKey = null;

function paintReadyHint(text) {
  if (!readyHint) return;
  const raw = String(text ?? "").trim();
  const key = `${mobileControls ? "m" : "d"}:${raw}`;
  if (paintedReadyHint === key) return;
  paintedReadyHint = key;
  if (!mobileControls && /\[[^\]]+\]/.test(raw)) {
    renderKeyHintRow(readyHint, raw);
    readyHint.setAttribute("aria-label", raw.replace(/\[([^\]]+)\]/g, "$1").trim());
    return;
  }
  readyHint.removeAttribute?.("aria-label");
  renderPlayerKeyHint(readyHint, raw, {touch: mobileControls});
}

function paintReadyStartKey(show) {
  if (!readyStartKey) return;
  const visible = show === true && !mobileControls;
  if (paintedReadyStartKey === visible) return;
  paintedReadyStartKey = visible;
  readyStartKey.replaceChildren();
  readyStartKey.hidden = !visible;
  if (visible) readyStartKey.append(keyCap("return"));
}

// Touch phone = the assisted contract around the two-stick primary controls: throttle holds corner
// velocity until the pilot takes the lever, qualified gun solutions may fire automatically, and a
// centred stick holds the path. ONE contract per sortie, latched at launch from the DEVICE, never
// from orientation (feel audit 2026-10-13: rotating a phone used to swap who owned power, fire and
// pitch mid-sortie). Orientation now changes layout only; `.portrait-assist` + the portrait media
// query is what hides the throttle stick in portrait. Tilt remains roll trim only.
const portraitMedia = window.matchMedia?.("(orientation: portrait)");
// Assisted flight requires a genuinely coarse touch pointer. mobileControls alone also admits
// small desktop windows (tall narrow window == "portrait"), which put the autopilot on a
// keyboard pilot — reported from the desktop within minutes.
const assistedEligible = localTouchPreview || (coarsePointer && touchCapable);
function syncAssistedFlight() {
  const assisted = assistedEligible;
  document.documentElement.classList.toggle("portrait-assist", assisted);
  bridge?.SetAssistedFlight?.(assisted);
}
// iOS Safari/CriOS has no element-fullscreen API: standalone (Add to Home Screen) is the only
// way to shed the browser chrome. Say so once, on the ready screen, only where it applies.
const isIosBrowserTab = /iPhone|iPad/.test(navigator.userAgent)
  && window.matchMedia?.("(display-mode: standalone)").matches !== true
  && navigator.standalone !== true;
// The install hint used to be appended to #ready-menu-help, which is `hidden` and, since the
// pictorial menu, inside a display:none header -- so it was authored but never seen. It is now a
// real, tappable element on the menu, revealed by a class and dismissed for good on tap.
if (isIosBrowserTab && mobileControls) {
  document.documentElement.classList.add("ios-browser-tab");
  try {
    if (localStorage.getItem("guns-install-hint-dismissed") === "1") {
      document.documentElement.classList.add("install-hint-dismissed");
    }
  } catch { /* private mode: just show it */ }
  const installHint = document.getElementById("ready-install-hint");
  if (installHint) {
    installHint.hidden = false;
    installHint.addEventListener("click", () => {
      document.documentElement.classList.add("install-hint-dismissed");
      try { localStorage.setItem("guns-install-hint-dismissed", "1"); } catch { /* ignore */ }
    });
  }
}

// Laptop-first doctrine: phones are a separate game we are not building, so below phone width
// the shell recommends a laptop or desktop instead of gating anything. Visibility is owned by
// CSS (a plain phone-width media query, independent of touch capability) so this runs
// unconditionally; the JS here only owns the one-time dismissal, same idiom as the install hint.
try {
  if (localStorage.getItem("guns-laptop-hint-dismissed") === "1") {
    document.documentElement.classList.add("laptop-hint-dismissed");
  }
} catch { /* private mode: just show it */ }
document.getElementById("ready-laptop-hint")?.addEventListener("click", () => {
  document.documentElement.classList.add("laptop-hint-dismissed");
  try { localStorage.setItem("guns-laptop-hint-dismissed", "1"); } catch { /* ignore */ }
});

// Keep the phone controls in two shallow, thumb-sized edge groups. The page owns the base visual
// treatment; this mobile-only override owns the live control geometry so the HUD can reserve a
// matching clear strip without changing the desktop layout.
if (mobileControls) {
  settingsKeyboardBindings?.removeAttribute("open");
  const mobileLayout = document.createElement("style");
  mobileLayout.id = "mobile-flight-layout";
  mobileLayout.textContent = `
    .touch-mode .touch-left,
    .touch-mode .touch-right {
      bottom: calc(env(safe-area-inset-bottom, 0px) + 8px);
      gap: 5px;
      transform: none;
    }

    .touch-mode .touch-left {
      left: calc(env(safe-area-inset-left, 0px) + 8px);
    }

    .touch-mode .touch-right {
      right: calc(env(safe-area-inset-right, 0px) + 8px);
    }

    .touch-mode .touch-control {
      min-width: 46px;
      min-height: 44px;
      padding: 5px 7px;
      font-size: 9px;
      letter-spacing: .045em;
    }

    .touch-mode .touch-wave {
      min-width: 58px;
      height: 48px;
    }

    .touch-mode .touch-context {
      display: grid;
      grid-template-columns: repeat(3, 50px);
      gap: 4px;
    }

    .touch-mode .touch-utility {
      min-width: 50px;
      min-height: 44px;
      padding: 4px 5px;
      font-size: 7.5px;
    }

    .touch-mode .touch-actions {
      gap: 6px;
    }

    .touch-mode .touch-fire {
      width: 60px;
      min-width: 60px;
      height: 60px;
      min-height: 60px;
      font-size: 11px;
    }

    .touch-mode #fallback-stick,
    .touch-mode #target-stick {
      bottom: calc(env(safe-area-inset-bottom, 0px) + 8px);
    }

    /* A phone fight is one view plus two sticks. Desktop diagnostics and network presence remain
       available elsewhere, but they do not get to occupy a third of a small display. */
    .touch-mode #test-flight-console,
    .touch-mode #nav-console,
    .touch-mode #multiplayer-status {
      display: none !important;
    }

    .touch-mode.touch-primary .touch-left {
      left: calc(env(safe-area-inset-left, 0px) + 136px);
    }

    .touch-mode.touch-primary .touch-right {
      right: calc(env(safe-area-inset-right, 0px) + 136px);
    }

    @media (orientation: portrait) {
      .touch-mode.touch-primary .touch-right {
        right: calc(env(safe-area-inset-right, 0px) + 12px);
        bottom: calc(env(safe-area-inset-bottom, 0px) + min(36vw, 156px) + 20px);
      }
    }

    .touch-mode.run-frozen .touch-left,
    .touch-mode.run-frozen .touch-right,
    .touch-mode.run-frozen #fallback-stick,
    .touch-mode.run-frozen #target-stick,
    .touch-mode.run-paused .touch-left,
    .touch-mode.run-paused .touch-right,
    .touch-mode.run-paused #fallback-stick,
    .touch-mode.run-paused #target-stick,
    .touch-mode.run-paused #tilt-status,
    .touch-mode.run-frozen #tilt-status,
    .touch-mode.run-frozen #tilt-prompt,
    .touch-mode.run-frozen #rotate-hint {
      display: none;
      pointer-events: none;
    }
  `;
  document.head.append(mobileLayout);
}

// Centralised, deliberately conservative quality knobs. The shader work stays identical across
// tiers; mobile saves fill-rate and vertex cost while desktop keeps the silhouette and deck edges
// crisp. These are evaluated once and never branch inside the render loop.
const reportedDeviceMemoryGiB = Number(navigator.deviceMemory);
const reportedLogicalCores = Number(navigator.hardwareConcurrency);
const detectedDeviceMemoryGiB = Number.isFinite(reportedDeviceMemoryGiB)
    && reportedDeviceMemoryGiB > 0
  ? reportedDeviceMemoryGiB : null;
const detectedLogicalCores = Number.isFinite(reportedLogicalCores) && reportedLogicalCores > 0
  ? reportedLogicalCores : null;
const constrainedVisualDevice = (detectedDeviceMemoryGiB !== null
    && detectedDeviceMemoryGiB <= 4)
  || (detectedLogicalCores !== null && detectedLogicalCores <= 4);
// Safari does not publish deviceMemory. Missing data is not evidence that a phone can safely pay
// the balanced tier's clouds, particles, scenery and streaming concurrency. Touch gets that tier
// only when both explicit signals show real headroom; native CSS-pixel density still protects
// readability on the conservative mobile tier.
const touchBalancedVisualDevice = detectedDeviceMemoryGiB !== null
  && detectedDeviceMemoryGiB >= 8
  && detectedLogicalCores !== null
  && detectedLogicalCores >= 8;
const detectedVisualTier = mobileControls
  ? touchBalancedVisualDevice ? "balanced" : "mobile"
  : constrainedVisualDevice ? "balanced" : "desktop";
const VISUAL_QUALITY = Object.freeze({
  tier: detectedVisualTier,
  pixelRatioCap: detectedVisualTier === "mobile"
    ? 1.4 : detectedVisualTier === "balanced" ? 1.6 : 2,
  oceanRadialSegments: detectedVisualTier === "mobile"
    ? 112 : detectedVisualTier === "balanced" ? 132 : 145,
  oceanAngularSegments: detectedVisualTier === "mobile"
    ? 144 : detectedVisualTier === "balanced" ? 168 : 192,
  shadowMapSize: detectedVisualTier === "mobile"
    ? 512 : detectedVisualTier === "balanced" ? 1024 : 2048,
  carrierSprayCount: detectedVisualTier === "mobile"
    ? 28 : detectedVisualTier === "balanced" ? 36 : 44,
  firstRunValleyNorthSegments: detectedVisualTier === "mobile" ? 448 : 512,
  firstRunValleyLateralSegments: detectedVisualTier === "mobile" ? 144 : 160,
  firstRunValleyMeshRecessM: detectedVisualTier === "mobile"
    ? 6 : FIRST_RUN_VALLEY_MESH_RECESS_M,
});

// On touch layouts the primary action is visually ahead of the long briefing. Move that same
// control in the accessibility tree as well, so keyboard and switch traversal follows what the
// pilot sees instead of visiting hidden detail first.
if (mobileControls && readyTitle && readyStart) readyTitle.after(readyStart);

// Modern public-data missions intentionally have no downloadable content pack, but pixel cost
// does not disappear with the pack. Give the direct renderer the same bounded, tier-normalized
// 60 fps resolution controller as VisualRuntime without borrowing Korea's atmosphere, post stack,
// or asset bindings.
const DIRECT_ADAPTIVE_RESOLUTION_CONFIG = normalizeVisualProfile({
  profileId: "visual.direct-flight.performance.v1",
  qualityTiers: [{
    id: VISUAL_QUALITY.tier,
    order: 0,
    settings: { pixelRatioCap: VISUAL_QUALITY.pixelRatioCap },
  }],
}, { tierId: VISUAL_QUALITY.tier }).adaptiveResolution;

configureSceneBuilders({
  visualQuality: VISUAL_QUALITY,
  mobileControls,
  maxTracers: MAX_TRACERS,
  fogDensityForVisibility,
  clearAirVisibilityM: CLEAR_AIR_VISIBILITY_M,
});

let playerSettings = loadPlayerSettings();
const touchGkeyByDefaultCode = new Map(CONTROL_BINDINGS.map(
  ({ defaultCode, gkey }) => [defaultCode, gkey],
));
for (const action of Object.values(TEST_FLIGHT_ACTIONS))
  touchGkeyByDefaultCode.set(action.code, action.gkey);
touchGkeyByDefaultCode.set("KeyN", 10);
const keyMap = new Map();
const knockItOffControl = CONTROL_BINDINGS.find(
  ({ action }) => action === "knockItOff",
);
// These are true, continuous flight-surface demands. They are safe to reassert idempotently:
// unlike guns, configuration selectors, limiter release, or throttle detents, a repeated DOWN
// cannot manufacture another cockpit action. Keeping the list in action-space also preserves the
// contract when the pilot remaps the physical keys.
const REASSERTABLE_KEYBOARD_AXIS_ACTIONS = new Set([
  "pull", "push", "rollLeft", "rollRight", "rudderLeft", "rudderRight",
]);
const reassertableKeyboardAxisGkeys = new Set(CONTROL_BINDINGS
  .filter(({ action }) => REASSERTABLE_KEYBOARD_AXIS_ACTIONS.has(action))
  .map(({ gkey }) => gkey));
// G-LOC is deliberately different from an ordinary dropped edge: recovery requires a physical
// release and a fresh press. Codes enter this set on the authoritative interlock edge and leave it
// only on a later non-repeat key-down after useful function has returned.
const keyboardAxesAwaitingFreshPress = new Set();
const KEYBOARD_AXIS_HEARTBEAT_MS = 50;
let nextKeyboardAxisHeartbeatMs = 0;
function rebuildKeyboardMap() {
  keyMap.clear();
  for (const [code, gkey] of keyboardMapForSettings(playerSettings)) keyMap.set(code, gkey);
  keyMap.set("KeyR", 11);
  const remappableGkeys = new Set(CONTROL_BINDINGS.map(({ gkey }) => gkey));
  for (const action of Object.values(TEST_FLIGHT_ACTIONS)) {
    if (!remappableGkeys.has(action.gkey)) keyMap.set(action.code, action.gkey);
  }
}
rebuildKeyboardMap();

const heldKeys = new Set();
const activeGkeys = new Map();
let flightTestSyncSequence = 0;

// --- Telemetry recorder ----------------------------------------------------------------------
// Tuning feel by guesswork is a waste of time; this captures every input event and a 20 Hz state
// trace from a real playthrough, then POSTs immutable batches to /telemetry (same origin, so the dev
// server writes them to disk for analysis). A failed POST must never disturb the simulation.
// The release module owns the human build. The entrypoint query remains an independent cache key,
// so a mixed shell/app can be detected instead of silently reporting whichever integer happened
// to be embedded in stale HTML. Production metadata adds commit/deployment discrimination when
// Vercel provides it, while local development remains fully offline.
const rawEntrypointBuild = new URL(import.meta.url).searchParams.get("v");
const ENTRYPOINT_BUILD = !rawEntrypointBuild || rawEntrypointBuild.startsWith("__RELEASE_")
  ? "dev"
  : rawEntrypointBuild;
let buildIdentity = createReleaseIdentity({ entrypointBuild: ENTRYPOINT_BUILD });
// One-shot latch so the menu auto-reload to a newer build fires once, never in a loop.
let autoReloadArmed = false;
const BUILD = buildIdentity.telemetryBuild;
const shellHealth = createShellHealthBeacon({
  build: BUILD,
  revision: buildIdentity.telemetry?.revision ?? null,
});

// --- Boot shell: in-app browsers, stalls, and the way out ------------------------------------
// Every organic mobile arrival shell-health has recorded came through a social app's webview, and
// each one died there: Threads sessions stuck at `script_load`, an Android tablet that could not
// create a WebGL context at all, an Instagram session on Build 264 that never reached
// `bridge_ready`. None of them saw a single word about it. This is the machinery that changes
// that: classify the browser once, watch the boot for a stall that is a stall rather than a slow
// phone, and put a real screen with a real escape route in front of anyone who is stranded.
const embeddedBrowser = detectEmbeddedBrowser({
  userAgent: navigator.userAgent,
  maxTouchPoints: navigator.maxTouchPoints,
});
let bootFallbackShown = false;

function showBootFallback(reason, detail = "") {
  // A real failure supersedes an earlier timeout suspicion.
  if (bootFallbackShown && (reason === "stalled"
      || document.querySelector("#shell-fallback")?.dataset.reason !== "stalled")) return false;
  const model = bootFallbackModel({
    reason,
    detection: embeddedBrowser,
    url: location.href,
    detail,
  });
  if (!mountBootFallback(document, model)) return false;
  bootFallbackShown = true;
  bootScreen?.classList.add("ready");
  try {
    shellHealth.note("fallback_shown", {
      fallback_reason: reason,
      in_app_app: embeddedBrowser.app,
      milestone: bootWatchdog.milestone,
    });
  } catch {
    // Telemetry must never be able to suppress the screen a stuck player needs.
  }
  return true;
}

const bootWatchdog = createBootWatchdog({
  progress: resourceProgressCounter(),
  // A backgrounded webview stops its timers; counting that as a stall would accuse every player
  // who glanced at a notification mid-load.
  isHidden: () => document.visibilityState === "hidden",
  onState: (snapshot) => {
    if (snapshot.state === "slow") {
      // Slow is not broken. Say what is happening, keep the boot running, show no escape hatch.
      if (bootScreen) bootScreen.dataset.progress = "slow";
      shellHealth.note("boot_slow", {
        milestone: snapshot.milestone,
        active_ms: snapshot.active_ms,
      });
      return;
    }
    if (snapshot.state === "stalled") {
      shellHealth.note("boot_stalled", {
        milestone: snapshot.milestone,
        active_ms: snapshot.active_ms,
        since_progress_ms: snapshot.since_progress_ms,
        in_app_app: embeddedBrowser.app,
      });
      showBootFallback("stalled");
      return;
    }
    if (snapshot.state === "ready") {
      if (bootScreen) delete bootScreen.dataset.progress;
      if (dismissStalledBootFallback(document, readyStart)) bootFallbackShown = false;
    }
  },
});
// A plain interval, deliberately: requestAnimationFrame is throttled or suspended in exactly the
// webviews this watchdog exists to catch, so a rAF-driven watchdog would sleep through the stall.
const bootWatchdogTimer = setInterval(() => {
  const snapshot = bootWatchdog.tick();
  if (snapshot.state === "ready") clearInterval(bootWatchdogTimer);
}, 1_000);

/** Single entry point for boot progress: the beacon and the watchdog must never disagree. */
function markShellMilestone(milestone) {
  shellHealth.mark(milestone);
  bootWatchdog.mark(milestone);
  if (milestone === "ready" || milestone === "active") clearInterval(bootWatchdogTimer);
}

markShellMilestone("script_load");

// Did the escape route actually get used? Without this the fallback screen is unfalsifiable: we
// would know we showed it and nothing about whether it rescued anybody.
document.querySelector("#shell-fallback-open")?.addEventListener("click", () => {
  shellHealth.note("fallback_escape", {
    in_app_app: embeddedBrowser.app,
    os: embeddedBrowser.os,
  }, { immediate: true });
});
const BUILD_IDENTITY_REVALIDATE_MS = 60_000;
let runningBuildInfo = null;
let lastKnownBuildInfo = null;
let buildIdentityLookup = null;
let buildIdentityLastCheckedAt = Number.NEGATIVE_INFINITY;
let buildIdentityLookupAttempted = false;
let buildIdentityLookupSucceeded = false;
const TELEMETRY_TICK_STRIDE = DEFAULT_TELEMETRY_TICK_STRIDE;
// Preserve the 20 Hz reconstruction trace, but amortize Function and Blob-object overhead into
// 30-second immutable chunks. The bounded buffer still holds more than a full interval.
const TELEMETRY_FLUSH_INTERVAL_MS = 30_000;
const TELEMETRY_MAX_BACKOFF_MS = 5 * 60_000;
// ~5 minutes of 20 Hz state. At 1,500 rows (~75 s) a Starlink outage dropped exactly that window
// of the owner's 2026-10-14 sortie (t = 38-114 s). Rows average ~3.4 KB, so this is ~20 MB.
const TELEMETRY_BUFFER_LIMIT = 6_000;
const TELEMETRY_SCHEMA_VERSION = "2.0.0";
const TELEMETRY_SHARING_STORAGE_KEY = "guns-only.telemetry-sharing.v1";
const TELEMETRY_SESSION_STARTED_AT = Date.now();
// State/context/event rows use performance.now(), so their epoch origin must be
// performance.timeOrigin. Using the later Date.now() session stamp here shifted every decoded row
// by however long the app spent booting before this module initialized.
const TELEMETRY_TIME_ORIGIN_EPOCH_MS = Number.isFinite(performance.timeOrigin)
  ? Math.round(performance.timeOrigin)
  : Math.round(Date.now() - performance.now());

function loadTelemetrySharingPreference(storage = globalThis.localStorage) {
  try {
    // Network sharing is deliberately opt-in. Persist both states so turning it off is an
    // explicit durable choice rather than an absence that a future default could reinterpret.
    return storage?.getItem?.(TELEMETRY_SHARING_STORAGE_KEY) === "enabled";
  } catch {
    return false;
  }
}

function saveTelemetrySharingPreference(enabled, storage = globalThis.localStorage) {
  const next = enabled === true;
  try {
    storage?.setItem?.(TELEMETRY_SHARING_STORAGE_KEY, next ? "enabled" : "disabled");
  } catch { /* Locked-down browsing keeps the safer session-only default. */ }
  return next;
}

let telemetrySharingEnabled = loadTelemetrySharingPreference();
const reportHistory = createReportHistory();
const reportFrameTimes = [];

function newTelemetryBatchId() {
  const unique = globalThis.crypto?.randomUUID?.()
    ?? `${Date.now()}-${Math.floor(Math.random() * 1e12)}`;
  return `batch-${unique}`.replace(/[^A-Za-z0-9._-]/g, "-").slice(0, 128);
}

// Closed-loop frame governor. The pilot's requirement is "rock solid 60fps", and their explicit
// trade: "I'd rather fight up in the clouds with zero scenery if that's what it takes."
//
// Fixed quality tiers are chosen once at load from deviceMemory, which cannot know what a
// particular fight costs — and a 1v2 costs materially more than a duel, because each additional
// lookahead pilot adds a synchronous decision burst on the main thread. So this watches actual
// delivered frames and sheds work until the budget is met, worst-looking-thing-last:
//
//   1–3  view distance  bounds synchronous terrain streaming and closes the haze with it
//   4    shadows/scenery removes the remaining fill and instance cost at high altitude
//
// The fictional Ukraine low-level programme is the deliberate exception to step 3: its fields,
// shelterbelts, wires, roads and settlement silhouettes are mission-essential orientation cues.
// That bounded instanced layer stays while shadows still go.
//
// Recovery is deliberately asymmetric: one bad one-second window sheds one rung, while eight
// consecutive clean windows restore only one. That lets a launch/loading transient recover during
// a long sortie without turning the picture into an oscillating quality switch.
const FRAME_GOVERNOR_WINDOW_MS = 1000;
// One missed display interval, not a 50 ms stall. The original threshold was 50 ms, which is why
// production tapes reported ~0 long frames while p95 sat at 33 ms: the pilot was feeling 30 fps
// and the counter was blind to it.
// How much simulated time one rendered frame may ever catch up. This is a SPIRAL BRAKE, not a
// performance tuning knob.
//
// The kernel runs 120 Hz fixed ticks, so a 60 fps frame owes it 2 ticks. The old cap was 0.25 s —
// THIRTY ticks in a single frame, each one stepping the player, every bandit's lookahead, and the
// terrain queries underneath them. That turns any one-off hitch into a self-sustaining stall: the
// long frame runs a huge catch-up, the catch-up makes the next frame long, and it feeds itself
// until the scene happens to get cheaper. A Build 114 tape shows exactly that signature — windows
// where the MEDIAN frame sat at 166 ms and 283 ms for five seconds straight (6 fps and 3.6 fps),
// with geometries, programs and scene objects all flat, so nothing was being built or compiled. It
// was the loop eating itself.
//
// Four ticks recovers one missed 60 Hz interval without crossing the formation's five-tick planner
// lane separation. The former ten-tick cap could execute both enemies' expensive lookahead lanes
// in one request immediately after a hitch, manufacturing the next hitch. Past four ticks the
// simulation deliberately loses wall-clock time rather than chase it. Brief slow motion is safer
// than surrendering both control authority and frame delivery to a catch-up spiral.
const SIM_CATCHUP_CAP_SECONDS = 4 / 120;
const timeCompressionBudget = new MeasuredTimeCompressionBudget();
const adaptiveAiWorkBudget = new AdaptiveAiWorkBudget();
let previousSimPhaseMilliseconds = 0;
let previousViewPhaseMilliseconds = 0;
let previousExecutedTicks = 2;
let latestFrameContractPass = null;

// A 22 ms threshold only detects 45 fps after the pilot can already feel it. Keep a little browser
// scheduling tolerance over 16.67 ms, but treat sustained 17–22 ms delivery as a missed contract.
const FRAME_GOVERNOR_LATE_FRAME_MS = FOREGROUND_FRAME_CONTRACT.budgetFrameMs;
const FRAME_GOVERNOR_TRIP_FRACTION =
  FOREGROUND_FRAME_CONTRACT.maximumBudgetMissFraction;
const FRAME_GOVERNOR_RECOVER_FRACTION = 0.01;
const FRAME_GOVERNOR_RECOVER_CLEAN_WINDOWS = 8;
const FRAME_GOVERNOR_SEVERE_FRAME_MS = 28;
const FRAME_GOVERNOR_SEVERE_FRAME_COUNT = 3;

// Streaming radii to fall back through, in metres. Terrain chunk builds are the dominant cost —
// one LOD0 chunk is ~9.5 ms of synchronous main-thread work, 57% of a 60 fps budget — so the only
// lever that reliably buys frames is having fewer chunks in flight. Ukraine Shared dogfight starts
// at 48 km; the ladder must step below that immediately rather than lingering on an unreachable
// first rung.
const FRAME_GOVERNOR_RADII_M = [32_000, 20_000, 12_000];
// Terrain starts lazy at a local radius so Ready waits only for the aircraft's neighborhood.
// Once that cell is resident, the mission contract expands streaming to its normal flight radius
// in the background (32 km for the hero cell, 112 km for Rapier's regional corridor).
const TERRAIN_INITIAL_WARMUP_RADIUS_M = 12_000;
/// How far inside the streamed world edge the haze must close. Fog reaches 2% transmission at the
/// visibility figure, so matching visibility exactly to the radius still leaves the boundary
/// faintly drawn; 0.72 puts the last of the terrain behind effectively opaque air (Ukraine also
/// thins mid-field haze in-shader, so scene fog needs a tighter close than Korea).
const WORLD_EDGE_VISIBILITY_FRACTION = 0.60;

function terrainFramePressureContext(view, nowMs, frameDeltaMs) {
  try {
    const diagnostics = view?.terrainPresentation?.diagnostics?.();
    if (!diagnostics) return {};
    const finishedAtMs = Number(diagnostics.lastBuildFinishedAtMs);
    const buildAgeMs = nowMs - finishedAtMs;
    // Terrain finalization owns a sibling RAF callback. Its cost therefore lands just before or
    // just after the flight callback rather than inside FlightView.update(). Carry the most recent
    // bounded build duration across that callback boundary, but only for the interval it could
    // actually have contributed to.
    const recentBuildWindowMs = Math.min(
      120,
      Math.max(24, (Number(frameDeltaMs) || 0) + 8),
    );
    const recentBuildMs = Number.isFinite(finishedAtMs)
      && buildAgeMs >= 0
      && buildAgeMs <= recentBuildWindowMs
      ? Number(diagnostics.lastBuildDurationMs) || 0
      : 0;
    return {
      buildMs: recentBuildMs,
      activeLoads: (Number(diagnostics.activeLoads) || 0)
        + (Number(diagnostics.activePageLoads) || 0),
      queuedLoads: (Number(diagnostics.queuedLoads) || 0)
        + (Number(diagnostics.queuedPageLoads) || 0),
      queuedBuilds: Number(diagnostics.queuedBuilds) || 0,
    };
  } catch {
    return {};
  }
}

const frameGovernorPolicy = new FrameGovernorPolicy({
  windowMs: FRAME_GOVERNOR_WINDOW_MS,
  lateFrameMs: FRAME_GOVERNOR_LATE_FRAME_MS,
  tripFraction: FRAME_GOVERNOR_TRIP_FRACTION,
  recoverFraction: FRAME_GOVERNOR_RECOVER_FRACTION,
  recoverCleanWindows: FRAME_GOVERNOR_RECOVER_CLEAN_WINDOWS,
  severeFrameMs: FRAME_GOVERNOR_SEVERE_FRAME_MS,
  severeFrameCount: FRAME_GOVERNOR_SEVERE_FRAME_COUNT,
  // Radii rungs, then shadows/scenery, then two ambient-budget rungs.
  maxLevel: FRAME_GOVERNOR_RADII_M.length + 3,
});

const frameGovernor = {
  terrainLevel: 0,
  viewLevel: 0,
  get level() { return frameGovernorPolicy.level; },

  observe(deltaMs, nowMs, view, pressureContext = {}) {
    if (!Number.isFinite(deltaMs) || !view) return;
    const transition = frameGovernorPolicy.observe(deltaMs, nowMs, pressureContext);
    if (!transition) return;
    if (transition.action === FRAME_GOVERNOR_ACTION.REDUCE_TERRAIN_WORK) {
      this.shedTerrain(view, transition);
    } else if (transition.action === FRAME_GOVERNOR_ACTION.REDUCE_VIEW_QUALITY) {
      this.shedView(view, transition);
    } else if (transition.action === FRAME_GOVERNOR_ACTION.RESTORE_TERRAIN_WORK) {
      this.recoverTerrain(view, transition);
    } else if (transition.action === FRAME_GOVERNOR_ACTION.RESTORE_VIEW_QUALITY) {
      this.recoverView(view, transition);
    } else if (transition.direction === "hold") {
      this.hold(transition);
    } else if (transition.direction === "shed") {
      // Local QA and older callers retain the established terrain-first ladder.
      this.shed(view, transition);
    } else if (transition.direction === "recover") {
      this.recover(view, transition);
    }
  },

  idle(nowMs) {
    // Ready, pause and replay frames include loading/UI work that says nothing about sortie
    // performance. Keep the earned level, but discard partial recovery credit on resume.
    frameGovernorPolicy.idle(nowMs);
  },

  resolutionController(view) {
    return view.visualRuntime?.initialized
      ? view.visualRuntime.adaptiveResolution
      : view.directAdaptiveResolution;
  },

  shedTerrain(view, transition) {
    const nextLevel = Math.min(
      FRAME_GOVERNOR_RADII_M.length + 3,
      this.terrainLevel + 1,
    );
    if (nextLevel === this.terrainLevel) return;
    this.terrainLevel = nextLevel;
    this.shed(view, { ...transition, level: nextLevel, policyLevel: transition.level });
  },

  recoverTerrain(view, transition) {
    if (this.terrainLevel <= 0) return;
    const previousLevel = this.terrainLevel;
    this.terrainLevel -= 1;
    this.recover(view, {
      ...transition,
      previousLevel,
      level: this.terrainLevel,
      policyLevel: transition.level,
    });
  },

  shedView(view, transition) {
    this.viewLevel += 1;
    const status = this.resolutionController(view)?.nudgeDown?.("causal-view-pressure") ?? null;
    const scale = Number(status?.scale);
    announceGovernor(Number.isFinite(scale)
      ? `Renderer pressure · 3D scale ${Math.round(scale * 100)}%`
      : "Renderer pressure · adaptive quality active", { freshContract: false });
    recorder.event("perf", "FrameGovernor", {
      level: transition.level,
      view_level: this.viewLevel,
      direction: "shed",
      pressure_class: transition.pressureClass,
      action: transition.action,
      late_fraction: transition.lateFraction,
      resolution_scale_x100: Number.isFinite(scale) ? scale * 100 : null,
    });
  },

  recoverView(view, transition) {
    this.viewLevel = Math.max(0, this.viewLevel - 1);
    const status = this.resolutionController(view)?.nudgeUp?.("causal-view-recovery") ?? null;
    const scale = Number(status?.scale);
    announceGovernor(Number.isFinite(scale)
      ? `3D scale ${Math.round(scale * 100)}% restored`
      : "Renderer quality partially restored");
    recorder.event("perf", "FrameGovernor", {
      level: transition.level,
      view_level: this.viewLevel,
      direction: "recover",
      pressure_class: transition.pressureClass,
      action: transition.action,
      late_fraction: transition.lateFraction,
      resolution_scale_x100: Number.isFinite(scale) ? scale * 100 : null,
    });
  },

  hold(transition) {
    const simulationPressure =
      transition.action === FRAME_GOVERNOR_ACTION.REDUCE_SIMULATION_WORK;
    announceGovernor(simulationPressure
      ? "Simulation pressure · visual quality retained"
      : "Frame-time spike under measurement · visual quality retained",
    { freshContract: false });
    recorder.event("perf", "FrameGovernor", {
      level: transition.level,
      direction: "hold",
      pressure_class: transition.pressureClass,
      action: transition.action,
      late_fraction: transition.lateFraction,
      visual_quality_retained: true,
    });
  },

  // Terrain-owned pressure alone may use this ladder. Simulation and unattributed stalls never
  // enter it, and renderer-owned pressure has its own adaptive-resolution lane above.
  shed(view, transition) {
    const level = transition.level;
    this.terrainLevel = Math.max(this.terrainLevel, level);
    try {
      if (level <= FRAME_GOVERNOR_RADII_M.length) {
        const requestedRadiusM = FRAME_GOVERNOR_RADII_M[level - 1];
        const currentRadiusM = Number(view.terrainPresentation?.streamingRadiusM);
        const radiusM = Number.isFinite(currentRadiusM)
          ? Math.min(currentRadiusM, requestedRadiusM)
          : requestedRadiusM;
        const changed = view.terrainPresentation?.setStreamingRadiusM?.(radiusM);
        announceGovernor(`View distance ${Math.round(radiusM / 1000)} km`,
          { freshContract: false });
        if (changed === false && level < FRAME_GOVERNOR_RADII_M.length) return;
      } else if (level === FRAME_GOVERNOR_RADII_M.length + 1) {
        const shadowCasters = [];
        view.scene?.traverse?.((object) => {
          if (object.castShadow === true) {
            shadowCasters.push(object);
            object.castShadow = false;
          }
        });
        view.frameGovernorShadowState = {
          enabled: view.renderer.shadowMap.enabled,
          casters: shadowCasters,
        };
        view.renderer.shadowMap.enabled = false;
        const lowLevelSceneryRequired = view.terrainMicroRequired === true;
        if (!lowLevelSceneryRequired) {
          view.terrainGovernorSuppressesAmbientScenery = true;
          void view.terrainPresentation?.disableAmbientScenery?.();
        }
        announceGovernor(lowLevelSceneryRequired
          ? "Shadows off · low-level scenery retained"
          : "Shadows and scenery off", { freshContract: false });
      } else {
        // Authored mission packs remain separate scene roots. These final rungs reduce only
        // secondary procedural detail while retaining settlement, road, pole and landmark cues.
        const ambientLevel = level - (FRAME_GOVERNOR_RADII_M.length + 1);
        view.terrainPresentation?.setAmbientSceneryBudgetLevel?.(ambientLevel);
        announceGovernor(ambientLevel === 1
          ? "Ambient detail reduced · mission landmarks retained"
          : "Navigation scenery mode · mission landmarks retained",
        { freshContract: false });
      }
    } catch (error) {
      console.warn("Frame governor could not shed load.", error);
    }
    recorder.event("perf", "FrameGovernor", {
      level,
      policy_level: transition.policyLevel ?? transition.level,
      terrain_level: this.terrainLevel,
      direction: "shed",
      pressure_class: transition.pressureClass ?? "legacy",
      action: transition.action ?? FRAME_GOVERNOR_ACTION.REDUCE_TERRAIN_WORK,
      late_fraction: transition.lateFraction,
    });
  },

  recover(view, transition) {
    const { previousLevel, level } = transition;
    this.terrainLevel = level;
    try {
      if (previousLevel > FRAME_GOVERNOR_RADII_M.length + 1) {
        const ambientLevel = Math.max(
          0, level - (FRAME_GOVERNOR_RADII_M.length + 1));
        view.terrainPresentation?.setAmbientSceneryBudgetLevel?.(ambientLevel);
        announceGovernor(ambientLevel > 0
          ? "Ambient detail partially restored"
          : "Ambient scenery detail restored");
      } else if (previousLevel > FRAME_GOVERNOR_RADII_M.length) {
        const shadowState = view.frameGovernorShadowState;
        if (shadowState) {
          view.renderer.shadowMap.enabled = shadowState.enabled;
          for (const object of shadowState.casters) {
            if (object) object.castShadow = true;
          }
          view.frameGovernorShadowState = null;
        }
        const sceneryWasSuppressed =
          view.terrainGovernorSuppressesAmbientScenery === true;
        view.terrainGovernorSuppressesAmbientScenery = false;
        if (sceneryWasSuppressed) {
          void view.terrainPresentation?.enableAmbientScenery?.();
        }
        announceGovernor("Shadows and scenery restored");
      } else {
        const radiusM = level > 0
          ? FRAME_GOVERNOR_RADII_M[level - 1]
          : view.terrainNominalStreamingRadiusM;
        if (Number.isFinite(radiusM)) {
          view.terrainPresentation?.setStreamingRadiusM?.(radiusM);
          announceGovernor(`View distance ${Math.round(radiusM / 1000)} km restored`);
        }
      }
    } catch (error) {
      console.warn("Frame governor could not restore quality.", error);
    }
    recorder.event("perf", "FrameGovernor", {
      level,
      policy_level: transition.policyLevel ?? transition.level,
      terrain_level: this.terrainLevel,
      direction: "recover",
      pressure_class: transition.pressureClass ?? "legacy",
      action: transition.action ?? FRAME_GOVERNOR_ACTION.RESTORE_TERRAIN_WORK,
      late_fraction: transition.lateFraction,
    });
  },

  reset(view = null) {
    const terrainKey = view?.terrainPresentationKey;
    const requestedKey = view?.terrainPresentationRequestedKey;
    const qualityKey = `${selectedBeat}:${terrainKey ?? ""}`;
    if (terrainKey && (!requestedKey || requestedKey === terrainKey)
      && this.qualityView === view && this.qualityKey === qualityKey) {
      // Respawning in the same scene must not resize render targets or rebuild scenery.
      // Discard menu/loading samples; normal clean-window recovery still restores quality.
      frameGovernorPolicy.idle(performance.now());
      latestFrameContractPass = null;
      return;
    }
    this.qualityView = view;
    this.qualityKey = qualityKey;
    // A different scene starts from its authored quality policy.
    frameGovernorPolicy.reset(performance.now());
    this.terrainLevel = 0;
    this.viewLevel = 0;
    latestFrameContractPass = null;
    if (!view) return;
    const resolutionController = this.resolutionController(view);
    resolutionController?.reset?.(
      resolutionController.maxScale,
      "frame-governor-reset",
    );
    const shadowState = view.frameGovernorShadowState;
    if (shadowState) {
      view.renderer.shadowMap.enabled = shadowState.enabled;
      for (const object of shadowState.casters) {
        if (object) object.castShadow = true;
      }
      view.frameGovernorShadowState = null;
    }
    const sceneryWasSuppressed = view.terrainGovernorSuppressesAmbientScenery === true;
    view.terrainGovernorSuppressesAmbientScenery = false;
    if (Number.isFinite(view.terrainNominalStreamingRadiusM)) {
      view.terrainPresentation?.setStreamingRadiusM?.(
        view.terrainNominalStreamingRadiusM);
    }
    if (sceneryWasSuppressed || view.terrainMicroRequired === true) {
      void view.terrainPresentation?.enableAmbientScenery?.();
    }
    view.terrainPresentation?.setAmbientSceneryBudgetLevel?.(0);
  },
};

function announceGovernor(message, { freshContract = true } = {}) {
  if (!freshContract) latestFrameContractPass = null;
  if (viewStatus) {
    viewStatus.textContent = formatFrameGovernorStatus(message, {
      contractPass: freshContract ? latestFrameContractPass : null,
    });
  }
}

function applyAiComputeLevel(level) {
  const bridgeTick = Number(bridge?.SetAiComputeLevel?.(level));
  if (Number.isFinite(bridgeTick) && bridgeTick >= 0)
    return Math.floor(bridgeTick);
  const projectedTick = Number(latestState?.tick);
  return Number.isFinite(projectedTick) && projectedTick >= 0
    ? Math.floor(projectedTick)
    : 0;
}

function resetAdaptiveAiBudget({ recordInitial = false } = {}) {
  // Keep the compute level learned on this browser session across sorties. A low-spec machine
  // should not have to reproduce two bad frames after every respawn; eight seconds of measured
  // headroom will still earn fidelity back one level at a time.
  const retainedLevel = adaptiveAiWorkBudget.snapshot().computeLevel
    ?? AI_COMPUTE_LEVEL.FULL;
  const state = adaptiveAiWorkBudget.reset(retainedLevel);
  previousSimPhaseMilliseconds = 0;
  previousViewPhaseMilliseconds = 0;
  previousExecutedTicks = 2;
  const effectiveAuthorityTick =
    applyAiComputeLevel(state.computeLevel);
  if (recordInitial) {
    recorder.event("perf", "AiComputeLevel", {
      level: state.computeLevel,
      cause: "sortie-initial",
      initial: true,
      effective_authority_tick: effectiveAuthorityTick,
    });
  }
}

// The fight director's pacing estimate, persisted across page loads.
//
// The gauntlet cold-started at the 2.4 G Novice warm-up every time the page was reloaded, so a
// pilot who had fought their way up to walking over Aces was handed an opponent physically capped
// at 2.4 G — against the 8-12 G they pull — on every fresh session. A short sortie meant the
// warm-up was the ONLY opponent they ever met, which is why successive difficulty builds kept
// feeling like nothing had changed: they were improving fights that were rarely reached.
//
// The payload is opaque to this layer and self-validating on the far side: anything malformed is
// rejected wholesale and the sortie opens cold, so a corrupt value can never half-apply.
function rampMissionActive(state) {
  const source = state === undefined ? latestState : state;
  return directorRampMissionActive({
    programId: selectedProgramNodeId,
    missionId: source?.mission_id ?? "",
  });
}

const directorPersistence = createDirectorPersistence({
  storage: globalThis.localStorage,
  exportState: () => bridge?.ExportDirectorState?.() ?? "",
  armState: (blob) => bridge?.ArmDirectorStateForNextStage?.(blob),
  missionActive: (state) => rampMissionActive(state),
});

function persistDirectorObservation(state) {
  directorPersistence.persistObservation(state);
}

function saveDirectorState() {
  directorPersistence.save();
}

function armDirectorRestore() {
  directorPersistence.restore();
}

function restoreDirectorState() {
  armDirectorRestore();
}

// Renderer/scene counters for the 0.2 Hz perf row. Frame deltas say a stall HAPPENED; these say
// what was accumulating when it did. `geometries`/`textures` are the leak detector — they are
// live GPU resource counts, so a monotone rise across a sortie is a leak rather than load.
// Load-context fields (governor, stream radius, scenery, fight pressure) localise *why* the
// picture was expensive without an on-screen HUD — agent post-flight tapes only.
// Sampled once per closed 5 s window, never per frame; `activeView` is null before the first
// sortie stages, which is why every read is optional.
function sampleSceneCounters() {
  const info = activeView?.renderer?.info;
  if (!info) return null;
  let sceneObjects = 0;
  activeView.scene?.traverse?.(() => { sceneObjects += 1; });
  const terrain = activeView.terrainPresentation?.diagnostics?.();
  const visual = activeView.visualRuntime?.diagnostics?.();
  const resolution = visual?.resolution ?? activeView.directAdaptiveResolution?.status?.();
  const pixelRatio = Number(activeView.renderer?.getPixelRatio?.());
  const renderWidth = Number(activeView.renderer?.domElement?.width);
  const renderHeight = Number(activeView.renderer?.domElement?.height);
  const streamRadius = Number(
    activeView.terrainPresentation?.streamingRadiusM
      ?? activeView.terrainNominalStreamingRadiusM,
  );
  const radarAltFt = Number(latestState?.radar_alt_ft ?? latestState?.alt_ft);
  const engagement = Number(latestState?.engagement_number);
  const catapultProgress = Number(latestState?.catapult_progress);
  return {
    draw_calls: info.render?.calls ?? 0,
    triangles: info.render?.triangles ?? 0,
    geometries: info.memory?.geometries ?? 0,
    textures: info.memory?.textures ?? 0,
    programs: info.programs?.length ?? 0,
    scene_objects: sceneObjects,
    governor_level: frameGovernor.level,
    governor_terminal: frameGovernor.level >= frameGovernorPolicy.maxLevel ? 1 : 0,
    ai_compute_level: adaptiveAiWorkBudget.snapshot().computeLevel,
    stream_radius_m: Number.isFinite(streamRadius) ? streamRadius : 0,
    scenery_suppressed: activeView.terrainGovernorSuppressesAmbientScenery === true ? 1 : 0,
    micro_required: activeView.terrainMicroRequired === true ? 1 : 0,
    radar_alt_ft: Number.isFinite(radarAltFt) ? radarAltFt : 0,
    engagement: Number.isFinite(engagement) ? engagement : 0,
    bandit_alive: latestState?.bandit_alive === true ? 1 : 0,
    catapult_active: latestState?.catapult_active === true ? 1 : 0,
    catapult_progress_pct: Number.isFinite(catapultProgress) ? catapultProgress * 100 : 0,
    rapier_launch_active: latestState?.rapier_mission_available === true
      && latestState?.catapult_active === true ? 1 : 0,
    pixel_ratio_x100: Number.isFinite(pixelRatio) ? pixelRatio * 100 : 0,
    render_pixels: Number.isFinite(renderWidth) && Number.isFinite(renderHeight)
      ? renderWidth * renderHeight : 0,
    viewport_width_px: Number(activeView._surfaceWidth) || 0,
    viewport_height_px: Number(activeView._surfaceHeight) || 0,
    resolution_scale_pct: Number.isFinite(Number(resolution?.scale))
      ? Number(resolution.scale) * 100 : 0,
    resolution_ema_ms_x100: Number.isFinite(Number(resolution?.emaFrameMs))
      ? Number(resolution.emaFrameMs) * 100 : 0,
    terrain_resident_pages: Number(terrain?.residentPages) || 0,
    terrain_resident_chunks: Number(terrain?.residentChunks) || 0,
    terrain_visible_scenery_chunks: Number(terrain?.visibleSceneryChunks) || 0,
    terrain_active_loads: Number(terrain?.activePageLoads ?? terrain?.activeLoads) || 0,
    terrain_queued_loads: Number(terrain?.queuedPageLoads ?? terrain?.queuedLoads) || 0,
    terrain_queued_builds: Number(terrain?.queuedBuilds) || 0,
    terrain_network_bytes: Number(terrain?.networkBytes ?? terrain?.transfer?.networkBytes) || 0,
    terrain_errors: Number(terrain?.errors) || 0,
  };
}

const recorder = {
  enabled: telemetrySharingEnabled,
  session: `web-${TELEMETRY_SESSION_STARTED_AT}-${Math.floor(Math.random() * 1e6)}`,
  build: BUILD,
  buildIdentity: buildIdentity.telemetry,
  buf: [],
  lastSampleKey: null,
  lastPost: performance.now(),
  samples: 0,
  flushes: 0,
  errors: 0,
  droppedRows: 0,
  lastError: null,
  lastPayloadBytes: 0,
  _headerSent: false,
  _sending: null,
  _fetchAbortController: null,
  _pendingBatch: null,
  _pendingBatchId: null,
  _outbox: createTelemetryOutbox(),
  // Bumped on every opt-out; a replay that began under an older consent can never resume.
  _consentGeneration: 0,
  _outboxDrainAbort: null,
  _retryDelay: TELEMETRY_FLUSH_INTERVAL_MS,
  _nextPost: performance.now() + TELEMETRY_FLUSH_INTERVAL_MS,
  _lastContext: new Map(),
  _stateEncoder: new TelemetryStateEncoder(),
  _sampleScheduler: new TelemetrySampleScheduler({ strideTicks: TELEMETRY_TICK_STRIDE }),
  _framePerf: createFramePerfAggregator({ sampleScene: () => sampleSceneCounters() }),
  _framePerfEligible: false,
  _sortieSequence: 0,
  _sortie: null,
  _lastSessionPhase: null,
  setEnabled(nextEnabled) {
    const next = nextEnabled === true;
    if (next === this.enabled) return false;
    this.enabled = next;
    if (!next) {
      // Opt-out applies immediately to everything not already acknowledged by the server. Abort
      // an in-flight request where the platform still can, then destroy both queued and immutable
      // pending batches so a later opt-in cannot upload an earlier opted-out flight.
      this._fetchAbortController?.abort();
      this._fetchAbortController = null;
      this.buf = [];
      this._pendingBatch = null;
      this._pendingBatchId = null;
      this._consentGeneration++;
      this._outboxDrainAbort?.abort();
      this._outboxDrainAbort = null;
      void this._outbox.clear();
      this._sortie = null;
      this._headerSent = false;
      this._lastContext.clear();
      this._sampleScheduler.reset();
      this._stateEncoder.forceKeyframe();
      this._framePerfEligible = false;
      this._nextPost = Number.POSITIVE_INFINITY;
      return true;
    }
    this._headerSent = false;
    this._lastContext.clear();
    this._sampleScheduler.reset();
    this._stateEncoder.forceKeyframe();
    this._nextPost = performance.now() + TELEMETRY_FLUSH_INTERVAL_MS;
    this.context("telemetry_sharing", { enabled: true, source: "pilot_opt_in" });
    return true;
  },
  chunkHeader(batchId = null) {
    const header = {
      k: "hdr",
      schema_version: TELEMETRY_SCHEMA_VERSION,
      build: this.build,
      session: this.session,
      ua: navigator.userAgent,
      t0: TELEMETRY_TIME_ORIGIN_EPOCH_MS,
      clock_basis: "performance_time_origin_plus_monotonic_ms",
      state_encoding: TELEMETRY_STATE_ENCODING,
      keyframe_interval_samples: DEFAULT_KEYFRAME_INTERVAL_SAMPLES,
      authority_tick_hz: AUTHORITY_TICK_HZ,
      state_sample_target_hz: TELEMETRY_SAMPLE_TARGET_HZ,
      state_sample_stride_ticks: TELEMETRY_TICK_STRIDE,
      state_sample_schedule: TELEMETRY_SAMPLE_SCHEDULE,
      build_identity: this.buildIdentity,
    };
    if (batchId) header.batch_id = batchId;
    return header;
  },
  enqueue(row) {
    if (!this.enabled) return;
    this.buf.push(row);
    if (this.buf.length > TELEMETRY_BUFFER_LIMIT) {
      const overflow = this.buf.length - TELEMETRY_BUFFER_LIMIT;
      this.buf = ensureTelemetryChunkKeyframe(
        retainTelemetryRowsUnderBackpressure(this.buf, TELEMETRY_BUFFER_LIMIT),
      );
      this.droppedRows += overflow;
    }
  },
  ensureHeader() {
    if (!this.enabled) return;
    if (this._headerSent) return;
    this.enqueue(this.chunkHeader());
    this._headerSent = true;
  },
  startSortie({ mission, deckConfiguration } = {}) {
    if (!this.enabled) return null;
    try {
      if (this._sortie) this.endSortie("superseded");
      this._sortieSequence += 1;
      const id = `sortie-${TELEMETRY_SESSION_STARTED_AT}-${this._sortieSequence}`;
      this._sortie = Object.freeze({
        id,
        sequence: this._sortieSequence,
        mission: Math.round(Number(mission) || 0),
        deck_configuration: String(deckConfiguration || "NONE"),
        started_at: Date.now(),
      });
      this._lastSessionPhase = null;
      this._sampleScheduler.reset();
      this._stateEncoder.forceKeyframe();
      this.context("sortie", { ...this._sortie, phase: "ACTIVE" });
      this.event("lifecycle", "sortie_started", {
        mission: this._sortie.mission,
        deck_configuration: this._sortie.deck_configuration,
      });
      return id;
    } catch (e) {
      this.errors++;
      this.lastError = String(e);
      return null;
    }
  },
  endSortie(reason = "ended", state = null) {
    if (!this.enabled) return;
    try {
      if (!this._sortie) return;
      const sortie = this._sortie;
      this.event("lifecycle", "sortie_ended", {
        reason,
        mission: sortie.mission,
        session_phase: state?.session_phase ?? null,
        sortie_outcome: state?.sortie_outcome ?? null,
        recovery: state?.recovery ?? null,
      });
      this.context("sortie", { ...sortie, phase: "ENDED", reason });
      this._sortie = null;
    } catch (e) { this.errors++; this.lastError = String(e); }
  },
  // One "perf" row per 5 s window of requestAnimationFrame deltas: the 20 Hz state stream is
  // sim-tick-scheduled and cannot see render stalls. Healthy perf rows yield to state under
  // backpressure. The latest failed foreground contract is retained as an explicit diagnostic
  // anchor, because losing the evidence of a terminal-quality miss would defeat the recorder.
  /// Attribute a block of main-thread milliseconds to a named phase of the render loop. Guarded
  /// like everything else here: instrumentation must never be able to cost a frame or kill one.
  observeFramePhase(name, milliseconds) {
    if (!this._framePerfEligible) return;
    try { this._framePerf.observePhase(name, milliseconds); }
    catch (e) { this.errors++; this.lastError = String(e); }
  },
  observeTimeCompression(plan) {
    if (!this._framePerfEligible) return;
    try { this._framePerf.observeTimeCompression(plan); }
    catch (e) { this.errors++; this.lastError = String(e); }
  },
  observeFrameDelta(deltaMs, activeForeground) {
    try {
      if (activeForeground !== true) {
        this._framePerf.reset();
        this._framePerfEligible = false;
        latestFrameContractPass = null;
        return;
      }
      if (!this._framePerfEligible) {
        // The delta that woke ACTIVE flight spans an ineligible Ready/pause/background frame.
        // Start clean here; the next RAF delta is the first one wholly owned by foreground flight.
        this._framePerf.reset();
        this._framePerfEligible = true;
        return;
      }
      const summary = this._framePerf.observe(deltaMs, performance.now());
      if (!summary) return;
      // Read-only browser QA seam: phase ownership of a reported hitch can be inspected without
      // making the recorder or kernel mutable from the page.
      document.documentElement.dataset.framePerf = JSON.stringify(summary);
      latestFrameContractPass = summary.contract_pass;
      reportHistory.add({
        k: "perf", t: Math.round(performance.now()), sortie: this._sortie?.id ?? null,
        active_foreground: 1, quality_tier: VISUAL_QUALITY.tier, ...summary,
      });
      if (!this.enabled) return;
      if (this.buf.length >= TELEMETRY_BUFFER_LIMIT && summary.contract_pass === 1) return;
      this.ensureHeader();
      this.enqueue({
        k: "perf",
        t: Math.round(performance.now()),
        sortie: this._sortie?.id ?? null,
        active_foreground: 1,
        quality_tier: VISUAL_QUALITY.tier,
        ...summary,
      });
    } catch (e) { this.errors++; this.lastError = String(e); }
  },
  // Every method is fully guarded: telemetry must NEVER be able to crash the flight loop (an
  // earlier version did — an oversized keepalive-fetch body throws, and it killed the sim).
  event(type, code, detail = {}) {
    // Local rolling evidence is kept even when automatic network sharing is off.
    try { reportHistory.add({ k: "in", t: Math.round(performance.now()),
      sortie: this._sortie?.id ?? null, type, code, held: [...heldKeys], ...detail }); } catch {}
    if (!this.enabled) return;
    try {
      this.ensureHeader();
      this.enqueue({
        k: "in",
        t: Math.round(performance.now()),
        sortie: this._sortie?.id ?? null,
        type,
        code,
        held: [...heldKeys],
        ...detail,
      });
    }
    catch (e) { this.errors++; this.lastError = String(e); }
  },
  context(type, value) {
    try { reportHistory.add({ k: "ctx", t: Math.round(performance.now()), type, value }); } catch {}
    if (!this.enabled) return;
    try {
      const key = JSON.stringify(value);
      if (this._lastContext.get(type) === key) return;
      this._lastContext.set(type, key);
      this.ensureHeader();
      this.enqueue({
        k: "ctx",
        t: Math.round(performance.now()),
        sortie: this._sortie?.id ?? null,
        type,
        value,
      });
      if (performance.now() >= this._nextPost) this.flush();
    } catch (e) { this.errors++; this.lastError = String(e); }
  },
  sample(state) {
    if (!this.enabled) return;
    try {
      this.samples++;
      // The renderer can run far faster than the authority. Record an initial state and then one
      // diagnostic sample per six elapsed fixed ticks (20 Hz). Elapsed scheduling is essential:
      // render loops that observe ticks 1, 7, 13... never hit a modulo-zero boundary. Protection,
      // lifecycle, terminal, and authoritative-event edges bypass the cadence even at a same-tick
      // presentation update.
      if (!state) return;
      const sampleDecision = this._sampleScheduler.observe(state);
      const tick = sampleDecision.tick;
      const lifecycleChanged = sampleDecision.lifecycleChanged;
      const protectionChanged = sampleDecision.protectionChanged;
      const terminalChanged = sampleDecision.terminalChanged;
      const finishedEdge = state?.finished === true && sampleDecision.finishedEdge;
      this._lastSessionPhase = String(state?.session_phase || "UNKNOWN").toUpperCase();
      this.lastSampleKey = tick === null ? `time:${state?.t}` : `tick:${tick}`;
      if (!sampleDecision.record) return;
      // The header always precedes state or multiplayer context, so downloaded chunks retain an
      // unambiguous build/session identity even when the room connects before the first sim tick.
      this.ensureHeader();
      if (lifecycleChanged) this._stateEncoder.forceKeyframe();
      if (protectionChanged || terminalChanged || sampleDecision.recentEventChanged
        || sampleDecision.tickReset) this._stateEncoder.forceKeyframe();
      const telemetryState = this._sortie
        ? { ...state, telemetry_sortie_id: this._sortie.id }
        : state;
      const row = this._stateEncoder.encode({
        state: telemetryState,
        time: Math.round(performance.now()),
        build: this.build,
        held: heldKeys,
      });
      row.authority_tick_delta = sampleDecision.authorityTickDelta;
      row.sample_reason = sampleDecision.reasons.join("+");
      this.enqueue(row);
      if (finishedEdge) {
        this.event("lifecycle", "sortie_finished", {
          mission: this._sortie?.mission ?? null,
          sortie_outcome: state?.sortie_outcome ?? null,
          recovery: state?.recovery ?? null,
          touchdown_grade: state?.touchdown_grade ?? null,
          touchdown_primary_correction: state?.touchdown_primary_correction ?? null,
        });
        this.endSortie("finished", state);
        this.flush({ force: true });
        return;
      }
      if (performance.now() >= this._nextPost) this.flush();
    } catch (e) { this.errors++; this.lastError = String(e); }
  },
  /// Page is going away: write what has not been acknowledged to the durable outbox. The pending
  /// body keeps its id; the unsent buffer becomes one more immutable batch. Both re-send next load.
  persistForUnload() {
    if (!this.enabled) return;
    try {
      if (this._pendingBatch?.payload && this._pendingBatchId)
        void this._outbox.put(this._pendingBatchId, this._pendingBatch.payload);
      // Persist the WHOLE retained queue: one batch holds at most 1,500 rows / 2 MiB, and a
      // backed-up 6,000-row buffer must not leave its newest (RTB) tail volatile. Every chunk
      // starts with its own header and keyframe, exactly as flush() builds them.
      while (this.buf.length) {
        this.buf = ensureTelemetryChunkKeyframe(this.buf);
        const batchId = newTelemetryBatchId();
        this.buf = ensureTelemetryChunkHeader(this.buf, this.chunkHeader(batchId));
        const batch = buildTelemetryBatch({ session: this.session, batchId, rows: this.buf });
        if (!batch.payload) break;
        void this._outbox.put(batchId, batch.payload);
        if (!this._pendingBatch) {
          // flush() below will try this exact body now; if it lands, its success path deletes it.
          this._pendingBatch = batch;
          this._pendingBatchId = batchId;
        }
        this.buf = batch.remainingRows;
      }
    } catch (e) { this.errors++; this.lastError = String(e); }
  },
  flush({ force = false } = {}) {
    if (!this.enabled) return;
    try {
      const now = performance.now();
      if ((!this.buf.length && !this._pendingBatch)
        || this._sending || (!force && now < this._nextPost)) return;
      let batch = this._pendingBatch;
      if (!batch) {
        // Defensive recovery guard: no retained queue may be serialized with a leading delta,
        // even after an outage/truncation path added in a future recorder revision.
        this.buf = ensureTelemetryChunkKeyframe(this.buf);
        const batchId = newTelemetryBatchId();
        this.buf = ensureTelemetryChunkHeader(this.buf, this.chunkHeader(batchId));
        batch = buildTelemetryBatch({
          session: this.session,
          batchId,
          rows: this.buf,
        });
        // A byte/row capacity split can fall between periodic keyframes. Promote the first retained
        // state while its non-enumerable materialized snapshot is still available in memory.
        this.buf = ensureTelemetryChunkKeyframe(batch.remainingRows);
        releaseTelemetryMaterializedStates(batch.rows);
        this.droppedRows += batch.droppedRows;
        if (!batch.payload) {
          this._nextPost = performance.now() + TELEMETRY_FLUSH_INTERVAL_MS;
          return;
        }
        this._pendingBatch = batch;
        this._pendingBatchId = batchId;
        // Samples collected while this immutable upload is in flight form the next chunk. Start
        // that chunk with a full state so every ordinary 30-second Blob is independently useful.
        this._stateEncoder.forceKeyframe();
      }
      this.lastPost = now;
      this.lastPayloadBytes = batch.requestBytes;
      this._nextPost = Number.POSITIVE_INFINITY;
      this.flushes++;
      // NO keepalive: its 64 KB body cap is what threw before. A single in-flight request owns this
      // exact batch ID and body across retries; samples collected while it runs remain buffered for
      // the next immutable chunk. The server's deterministic Blob path makes an acknowledged retry
      // idempotent even if the first response was lost after storage succeeded.
      let drainAfterSuccess = false;
      const sendingBatchId = this._pendingBatchId;
      const fetchAbortController = new AbortController();
      this._fetchAbortController = fetchAbortController;
      this._sending = Promise.resolve().then(() => fetch("/telemetry", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: batch.payload,
        signal: fetchAbortController.signal,
      }))
        .then((response) => {
          if (fetchAbortController.signal.aborted || !this.enabled) return;
          if (!response.ok) {
            const error = new Error(`HTTP ${response.status}`);
            error.status = response.status;
            throw error;
          }
          this._pendingBatch = null;
          this._pendingBatchId = null;
          void this._outbox.remove(sendingBatchId);
          this._retryDelay = TELEMETRY_FLUSH_INTERVAL_MS;
          drainAfterSuccess = this.buf.length > 0;
          this._nextPost = performance.now()
            + (drainAfterSuccess ? 0 : TELEMETRY_FLUSH_INTERVAL_MS);
        })
        .catch((e) => {
          if (fetchAbortController.signal.aborted) return;
          this.errors++;
          this.lastError = "fetch:" + String(e);
          if (e?.status === 400 || e?.status === 413 || e?.status === 422) {
            // A receiver rejection is permanent for this exact idempotent body. Drop only that
            // bounded batch and continue with newer trace data instead of retrying poison forever.
            this.droppedRows += batch.rows.length;
            this._pendingBatch = null;
            this._pendingBatchId = null;
            void this._outbox.remove(sendingBatchId);
            drainAfterSuccess = this.buf.length > 0;
            this._nextPost = performance.now()
              + (drainAfterSuccess ? 0 : TELEMETRY_FLUSH_INTERVAL_MS);
            return;
          }
          // Transport/storage failures retain the exact pending body and back off. Newer rows stay
          // independently bounded, so a prolonged outage cannot grow browser memory without limit.
          // The body also goes to the durable outbox, so closing the tab no longer loses it.
          void this._outbox.put(sendingBatchId, batch.payload);
          this._retryDelay = Math.min(TELEMETRY_MAX_BACKOFF_MS, this._retryDelay * 2);
          this._nextPost = performance.now() + this._retryDelay;
        })
        .finally(() => {
          if (this._fetchAbortController === fetchAbortController)
            this._fetchAbortController = null;
          this._sending = null;
          if (drainAfterSuccess && this.buf.length > 0) {
            queueMicrotask(() => this.flush({ force: true }));
          }
        });
    } catch (e) { this.errors++; this.lastError = String(e); }
  },
};

// Re-send batches a previous load saved during an outage or at tab close (oldest first). Delayed so
// it never competes with boot, and re-checked against the live opt-in at send time.
setTimeout(() => {
  if (!recorder.enabled) return;
  const generation = recorder._consentGeneration;
  const abort = new AbortController();
  recorder._outboxDrainAbort = abort;
  const consentCurrent = () => recorder.enabled && recorder._consentGeneration === generation
    && !abort.signal.aborted;
  void drainTelemetryOutbox(recorder._outbox, async (payload) => {
    if (!consentCurrent()) throw new Error("telemetry consent changed");
    const response = await fetch("/telemetry", {
      method: "POST", headers: { "Content-Type": "application/json" }, body: payload,
      signal: abort.signal,
    });
    if (!consentCurrent()) throw new Error("telemetry consent changed");
    return response.status;
  }).finally(() => {
    if (recorder._outboxDrainAbort === abort) recorder._outboxDrainAbort = null;
  });
}, 8_000);
globalThis.__rec = recorder;   // inspectable: __rec.samples / .flushes / .errors / .lastError

function renderTelemetrySharingPreference() {
  if (settingsTelemetrySharing) settingsTelemetrySharing.checked = telemetrySharingEnabled;
  document.documentElement.dataset.telemetrySharing = telemetrySharingEnabled ? "on" : "off";
}

function commitTelemetrySharingPreference(nextEnabled) {
  telemetrySharingEnabled = saveTelemetrySharingPreference(nextEnabled);
  recorder.setEnabled(telemetrySharingEnabled);
  renderTelemetrySharingPreference();
  if (flightAnnouncer) {
    flightAnnouncer.textContent = telemetrySharingEnabled
      ? "Detailed flight diagnostic sharing on"
      : "Flight diagnostic sharing off; unsent diagnostics discarded";
  }
}

renderTelemetrySharingPreference();

function renderBuildIdentity() {
  if (readySettings) readySettings.title = buildIdentity.label;
  if (readyBuild?.parentElement) readyBuild.parentElement.hidden = !buildIdentity.stale;
  if (!readyBuild) return;
  readyBuild.textContent = buildIdentity.label;
  readyBuild.dataset.state = buildIdentity.state;
  readyBuild.title = buildIdentity.stale
    ? "This tab is not running the current production release. Reload before flying."
    : `Application ${buildIdentity.telemetryBuild}`;
  if (readyBuildReload) readyBuildReload.hidden = !buildIdentity.stale;
}

function buildIdentityBlocksSortie() {
  return buildIdentity.stale === true;
}

function applyBuildIdentity(nextIdentity) {
  const changed = JSON.stringify(buildIdentity.telemetry)
    !== JSON.stringify(nextIdentity.telemetry);
  buildIdentity = nextIdentity;
  globalThis.__gunsBuild = buildIdentity;
  recorder.build = buildIdentity.telemetryBuild;
  recorder.buildIdentity = buildIdentity.telemetry;
  // If deployment metadata arrives after the first sample, the next stored state is a keyframe
  // carrying the resolved identity rather than an ambiguous continuation of the provisional one.
  if (changed) {
    recorder._stateEncoder.forceKeyframe();
    recorder.context("build_identity", buildIdentity.telemetry);
  }
  renderBuildIdentity();
  renderPauseUi();
  queueMicrotask(tryAutoLaunch);
}

function resolvedBuildIdentity() {
  return createReleaseIdentity({
    entrypointBuild: ENTRYPOINT_BUILD,
    running: runningBuildInfo,
    current: lastKnownBuildInfo,
    lookup: buildIdentityLookupSucceeded
      ? "complete" : buildIdentityLookupAttempted ? "unverified" : "checking",
  });
}

async function fetchBuildInfo(url, signal) {
  const response = await fetch(url, {
    cache: "no-store",
    headers: { Accept: "application/json" },
    signal,
  });
  if (!response.ok) throw new Error(`build-info HTTP ${response.status}`);
  const info = normalizeBuildInfo(await response.json());
  if (!info) throw new Error("invalid build-info response");
  return info;
}

function resolveBuildIdentity({ force = false } = {}) {
  const now = Date.now();
  if (buildIdentityLookup) return buildIdentityLookup;
  if (!force && now - buildIdentityLastCheckedAt < BUILD_IDENTITY_REVALIDATE_MS) {
    return Promise.resolve(buildIdentity);
  }
  buildIdentityLastCheckedAt = now;
  buildIdentityLookupAttempted = true;

  buildIdentityLookup = (async () => {
    const currentUrl = buildInfoUrl(window.location);
    if (!currentUrl) {
      buildIdentityLookupSucceeded = true;
      applyBuildIdentity(resolvedBuildIdentity());
      return buildIdentity;
    }

    const controller = new AbortController();
    const timeout = setTimeout(() => controller.abort(), 3_000);
    try {
      const runningUrl = runningBuildInfoUrl(window.location);
      // A direct Vercel deployment has two identities: its immutable same-origin code and the
      // canonical production alias. Capture the former once before comparing the latter. On the
      // canonical alias both URLs are the same, so the one response below establishes both.
      if (!runningBuildInfo && runningUrl && runningUrl !== currentUrl) {
        try {
          runningBuildInfo = await fetchBuildInfo(runningUrl, controller.signal);
        } catch {
          // Continue to the canonical lookup. An unavailable old endpoint should not manufacture
          // a stale decision, while a different entrypoint build remains independently detectable.
        }
      }
      const current = await fetchBuildInfo(currentUrl, controller.signal);
      // The first matching production response identifies the deployment this app started on.
      // Later lookups are comparisons against that immutable baseline, including BFCache restores.
      if (!runningBuildInfo
        && runningUrl === currentUrl
        && ENTRYPOINT_BUILD === current.build && current.build === buildIdentity.releaseBuild) {
        runningBuildInfo = current;
      }
      lastKnownBuildInfo = current;
      // A preview whose same-origin metadata failed must not borrow the canonical deployment's
      // revision and deployment id. Its production comparison is still useful, but its own
      // provenance remains explicitly unverified until the same-origin endpoint succeeds.
      buildIdentityLookupSucceeded = runningUrl === currentUrl || Boolean(runningBuildInfo);
      applyBuildIdentity(resolvedBuildIdentity());
    } catch {
      // A transient metadata failure must not erase a previously verified stale/current decision.
      applyBuildIdentity(resolvedBuildIdentity());
    } finally {
      clearTimeout(timeout);
    }
    return buildIdentity;
  })().finally(() => {
    buildIdentityLookup = null;
  });
  return buildIdentityLookup;
}

async function reloadCurrentBuild() {
  // Ask for an update without deleting the release that still works on this device.
  try {
    const registrations = await navigator.serviceWorker?.getRegistrations?.() ?? [];
    for (const registration of registrations) void registration.update().catch(() => {});
  } catch { /* navigation still has the saved fallback */ }

  const destination = new URL(
    window.location.pathname || "/",
    CANONICAL_PRODUCTION_ORIGIN,
  );
  destination.searchParams.delete("mission");
  // Audio QA is a shared-machine safety boundary, not ordinary navigation state. Preserve only
  // the explicit silent clamp across an automatic stale-build reload; never carry arbitrary
  // query parameters into the canonical production URL.
  if (new URLSearchParams(window.location.search).get("audioQa") === "silent") {
    destination.searchParams.set("audioQa", "silent");
  }
  if (selectedProgramNodeId) {
    destination.searchParams.set("program", selectedProgramNodeId);
  }
  destination.searchParams.set(
    "build",
    buildIdentity.currentBuild || buildIdentity.releaseBuild,
  );
  destination.searchParams.set("_reload", String(Date.now()));
  window.location.replace(destination.href);
}

// Ordinary fetch has no guaranteed unload delivery, but forcing the current tail as soon as the
// page becomes hidden gives it the best available head start without reintroducing keepalive's
// 64 KB cap. The single-flight guard makes duplicate lifecycle events harmless.
window.addEventListener("pagehide", () => {
  saveDirectorState();
  if (arenaClient?.activeMatch) {
    void arenaClient.completeFromState(latestState || {}, { earlyAbandon: true });
  }
  finishLogbookAttempt(latestState, true);
  recorder.endSortie("pagehide", latestState);
  recorder.persistForUnload();
  recorder.flush({ force: true });
});
window.addEventListener("beforeunload", () => {
  recorder.endSortie("beforeunload", latestState);
  recorder.persistForUnload();
  recorder.flush({ force: true });
});
document.addEventListener("visibilitychange", () => {
  if (document.hidden) saveDirectorState();
  if (document.hidden) recorder.flush({ force: true });
  else if (!document.hidden) void resolveBuildIdentity();
});
installDisposedPageRestore();
window.addEventListener("focus", () => void resolveBuildIdentity());

let bridge = null;
let snapshotSource = null;
const keyOwners = new Map();
let directFlightOwner = null;
let directRollCommand = 0;
let directPitchCommand = 0;
let pollContinuousInput = () => {};
let padlock = false;
let padlockTarget = "bandit";
let padlockEntityId = "";
let padlockPhase = "OFF";
let padlockTrackEstablished = false;
/// KILL CAM. Shooting an aircraft down used to drop the padlock on the same frame the rounds
/// landed — the camera snapped forward and the pilot never saw the result of their own gunnery,
/// which is the single most satisfying thing in the sortie. The lock is now HELD on the aircraft
/// that just died, and when the fight moves on it JUMPS to whoever is left rather than dumping the
/// pilot into the forward view to go and find them again.
///
/// The kernel already had the window: ContinuousCombatConfig.ReplacementDelaySeconds is the pause
/// between a kill and the next opponent, and promotion of a surviving wingman happens at the end of
/// it. This is a client-side timer rather than a new wire field because it is a CAMERA decision,
/// not simulation truth — the fight does not care where the pilot is looking.
const PADLOCK_KILL_CAM_MS = 3_500;
/// ...but the beat is CUT SHORT the moment the survivor starts converting on the player. "I don't
/// wanna linger if he's about to start shooting me" — a kill cam that keeps the pilot's eyes on a
/// falling wreck while the other one closes to guns is a camera that gets them killed. The floor
/// exists so the SPLASH still registers rather than flickering past.
const PADLOCK_KILL_CAM_MINIMUM_MS = 900;
/// What counts as "about to start shooting": inside a mile and a half with his nose inside a
/// quarter-turn of the player. This is deliberately WIDER than the bandit's actual firing gate
/// (120-900 m, 3-5 degrees of nose error) because the camera has to leave BEFORE the shot, not
/// react to it.
const PADLOCK_KILL_CAM_THREAT_RANGE_M = 1_800;
const PADLOCK_KILL_CAM_THREAT_COS = Math.cos(25 * DEG);
let padlockKillCamUntilMs = 0;
/// The engagement the current lock belongs to. A promoted wingman is the SAME fight and the camera
/// should follow it; a replacement wave is a new tally and must be acquired deliberately.
let padlockEngagement = null;
// Tab owns this selection even while the camera is forward. Padlock is only a view of the selected
// contact; it never owns the gun target.
let selectedCombatTarget = "bandit";
let appliedPlayerGunTargetPadlockRollAssist = null;
let appliedPlayerGunTargetSlot = null;
let dragging = false;
let activePointer = null;
let lastPointerX = 0;
let lastPointerY = 0;
let trackpadLookActive = false;
let gamepadLookActive = false;
let trackpadLookReleaseTimer = 0;
let gimbalReturnFast = false;
let sensorYaw = 0;
let sensorPitch = 0;
let resetMobileInput = () => {};
let syncTouchThrottleLever = () => {};
let releaseHiddenMobileControls = () => {};

function setDirectFlightAxes(source, roll, pitch) {
  if (!bridge || !source) return false;
  // A finger already on the phone must win immediately; the connected controller resumes as
  // soon as that touch releases. Gamepad sources are namespaced so telemetry can distinguish the
  // mapping without weakening this ownership rule.
  if (source.startsWith("gamepad")
    && directFlightOwner && directFlightOwner !== source) return false;
  const nextRoll = clamp(Number(roll) || 0, -1, 1);
  const nextPitch = clamp(Number(pitch) || 0, -1, 1);
  directFlightOwner = source;
  if (typeof bridge.SetAnalogRollControl === "function"
    && shouldTransmitAnalogAxis(nextRoll, directRollCommand)) {
    bridge.SetAnalogRollControl(nextRoll);
    directRollCommand = nextRoll;
  }
  if (typeof bridge.SetAnalogPitchControl === "function"
    && shouldTransmitAnalogAxis(nextPitch, directPitchCommand)) {
    bridge.SetAnalogPitchControl(nextPitch);
    directPitchCommand = nextPitch;
  }
  return typeof bridge.SetAnalogRollControl === "function";
}

function releaseDirectFlightAxes(source) {
  if (directFlightOwner !== source) return;
  bridge?.SetAnalogRollControl?.(0);
  bridge?.SetAnalogPitchControl?.(0);
  directRollCommand = 0;
  directPitchCommand = 0;
  directFlightOwner = null;
}
let setMobileFrozen = () => {};
let activeView = null;
let latestState = null;
let guidedLanding = false;
let selectedPracticeExercise = null;
let pilotNotebook = null;
let logbookStorage;
try { logbookStorage = window.localStorage; } catch { /* memory-only logbook */ }
const pilotLogbook = createPilotLogbook({ storage: logbookStorage });
const practiceCue = document.querySelector("#practice-cue");
function finishLogbookAttempt(state = latestState, abandoned = false, { combatResult = false } = {}) {
  if (!pilotLogbook.pending) return null;
  const result = sortieResultCopy(state);
  const visualMerge = result?.f22Sortie ? null : visualMergeDebriefPresentation(state);
  // The F-22 result advises only from observed evidence; an early exit records no lesson.
  const correction = result?.safetyCorrection
    || practiceResult(state)?.correction
    || visualMerge?.correction
    || result?.correction
    || (result?.f22Sortie ? "" : "Review the final exchange before your next attempt.");
  return pilotLogbook.finish(snapshotAttemptResult(state, {
    abandoned, correction, combatResult,
    startSimSeconds: pilotLogbook.pendingStartSimSeconds,
  }));
}
let campaignProfile = loadCampaignProfile();
const requestedProgramId = new URLSearchParams(window.location.search).get("program");
// Mission-hosted entries use campaignNode. Production-visible standalone routes (Cobra Canyon)
// also answer `program=` so the Ready card can highlight them; quarantined standalones such as
// Indoor keep owning only their dedicated route and stay out of this shell selection path.
function shellProgramEntry(programId) {
  const node = campaignNode(programId);
  if (node) return node;
  const experience = experienceById(programId);
  // `experience?.mission == null` is true when experience is missing, so the next conjunct must
  // also use optional chaining (or an explicit null check) or a bare Ready boot throws.
  if (experience
    && experience.mission == null
    && experience.visible
    && (experienceLaunchable(experience.id) || experienceComingSoon(experience.id))) {
    return experience;
  }
  return null;
}
const requestedProgramNode = shellProgramEntry(requestedProgramId);
const requestedExperience = requestedProgramNode
  ? experienceById(requestedProgramNode.id) : null;
const requestedExperienceAccess = requestedExperience
  ? experienceAccess(requestedExperience.id, window.location) : null;
const defaultProgramNode = recommendedCampaignNode(campaignProfile);
const initialProgramSelection = resolveInitialProgramSelection({
  requestedProgramNode,
  requestedExperience,
  requestedAccess: requestedExperienceAccess,
  defaultProgramNode,
});
const initialProgramNode = initialProgramSelection.selectedProgramNode;
// The picker lists only some production modes (owner, 2026-10-22: F-22, Cobra and RC). A deep link
// to an unlisted production mode (?program=top-gun) shows that one option, so the selection sits
// visibly in the rail instead of as an invisible pressed button. Previews stay hidden.
if (initialProgramNode && experienceLaunchable(initialProgramNode.id)) {
  readyProgramButtons.find((button) => button.dataset.programNode === initialProgramNode.id)
    ?.closest(".sortie-option")?.removeAttribute("hidden");
}
// A recognised preview/quarantined deep link remains represented in the Ready UI instead of
// silently dismissing its release blocker. It is never the selected mission authority: the shell
// keeps the recommended production mission selected/staged behind the disabled Ready action.
let blockedProgramExperience = initialProgramSelection.blockedExperience;
let selectedProgramNodeId = initialProgramNode.id;
// The recommended front door remains the mission-7 infinite gauntlet, while an allowed explicit
// programme deep link must launch the card it highlights rather than staging a different mission.
// Standalone selections keep the last shell beat staged behind Ready until Fly navigates away.
let selectedBeat = Number.isInteger(initialProgramNode.mission)
  ? initialProgramNode.mission
  : defaultProgramNode.mission;
const TOP_GUN_PROGRAM_ID = "top-gun";
const TOP_GUN_SEAT = Object.freeze({ F14A: 0 });
const selectedTopGunSeat = TOP_GUN_SEAT.F14A;
let selectedDeckConfiguration = 1;
// Null means no bridge authority has been staged in this page lifetime yet. Once staged, this is
// the only browser-side identity consulted for restart/restage decisions.
let stagedMissionAuthority = null;
let stagedArenaLane = selectedProgramNodeId === "multiplayer"
  && blockedProgramExperience === null;
let resetFrameClock = () => {};
let bridgePauseApplied = null;
let testFlightActionController = null;
let multiplayer = null;
let arenaClient = null;
let arenaMatchPromise = null;
let arenaCompletionPromise = null;
let arenaMatchGeneration = 0;
let arenaMatchState = "idle";

function isMultiplayerLane() {
  return selectedProgramNodeId === "multiplayer" && blockedProgramExperience === null;
}

function arenaStatusText() {
  switch (arenaMatchState) {
    case "matching": return "Finding opponent…";
    case "ready": return "Opponent ready";
    case "completing": return "Recording result…";
    case "unavailable": return "Matchmaking unavailable";
    default: return "Opponent required";
  }
}

function arenaMatchReady() {
  return !isMultiplayerLane()
    || (arenaMatchState === "ready"
      && Boolean(arenaClient?.activeMatch)
      && !arenaCompletionPromise);
}

function setArenaMatchState(state) {
  arenaMatchState = state;
  if (multiplayerStatus && isMultiplayerLane()) {
    multiplayerStatus.dataset.arenaState = state;
    multiplayerStatus.textContent = arenaStatusText();
    multiplayerStatus.hidden = false;
  }
  renderPauseUi();
}

function syncArenaClientForLane() {
  if (!isMultiplayerLane()) {
    const previousClient = arenaClient;
    const previousCompletion = arenaCompletionPromise;
    arenaMatchGeneration += 1;
    arenaClient = null;
    arenaMatchPromise = null;
    arenaCompletionPromise = null;
    arenaMatchState = "idle";
    if (previousClient?.activeMatch && !previousCompletion) {
      // Leaving the lane abandons an open match quietly.
      void previousClient.completeFromState(latestState || {}, { earlyAbandon: true })
        .catch((error) => console.warn("multiplayer abandon failed", error));
    }
    bridge?.ClearArenaHandicap?.();
    return;
  }
  if (!arenaClient) {
    arenaMatchGeneration += 1;
    arenaClient = new ArenaClient({
      baseUrl: resolveArenaUrl({ forceSameOrigin: true }),
    });
    arenaMatchState = "idle";
  }
}

async function ensureArenaMatch(activeBridge) {
  const client = arenaClient;
  const generation = arenaMatchGeneration;
  if (!client || !activeBridge || !isMultiplayerLane()) return null;
  if (arenaCompletionPromise) {
    await arenaCompletionPromise;
    if (client !== arenaClient || generation !== arenaMatchGeneration || !isMultiplayerLane()) {
      return null;
    }
  }
  if (client.activeMatch) {
    if (!client.applyHandicapToBridge(activeBridge)) {
      activeBridge.ClearArenaHandicap?.();
      client.activeMatch = null;
      setArenaMatchState("unavailable");
      return null;
    }
    setArenaMatchState("ready");
    return client.activeMatch;
  }
  if (!arenaMatchPromise) {
    setArenaMatchState("matching");
    const pending = client.requestMatch()
      .then(async (match) => {
        if (client !== arenaClient || generation !== arenaMatchGeneration || !isMultiplayerLane()) {
          if (client.activeMatch) {
            try {
              await client.completeFromState(latestState || {}, { earlyAbandon: true });
            } catch (error) {
              console.warn("stale multiplayer match abandon failed", error);
            }
          }
          return null;
        }
        if (!match || !client.applyHandicapToBridge(activeBridge)) {
          throw new Error("arena handicap could not be applied");
        }
        setArenaMatchState("ready");
        return match;
      })
      .catch(async (error) => {
        console.warn("multiplayer matchmaker unavailable", error);
        if (client === arenaClient && generation === arenaMatchGeneration) {
          activeBridge.ClearArenaHandicap?.();
          setArenaMatchState("unavailable");
        }
        if (client.activeMatch) {
          try {
            await client.completeFromState(latestState || {}, { earlyAbandon: true });
          } catch (abandonError) {
            console.warn("failed multiplayer match abandon failed", abandonError);
          } finally {
            client.activeMatch = null;
          }
        }
        return null;
      })
      .finally(() => {
        if (arenaMatchPromise === pending) arenaMatchPromise = null;
      });
    arenaMatchPromise = pending;
  }
  return arenaMatchPromise;
}

function observeArenaMatch(state) {
  if (!arenaClient?.activeMatch || arenaCompletionPromise || !state) return;
  const terminal = arenaClient.observe(state);
  if (!terminal) return;
  const client = arenaClient;
  const generation = arenaMatchGeneration;
  setArenaMatchState("completing");
  const pending = client.completeFromState(terminal.state)
    .then(() => {
      if (client === arenaClient && generation === arenaMatchGeneration) {
        bridge?.ClearArenaHandicap?.();
        setArenaMatchState("idle");
      }
    })
    .catch((error) => {
      console.warn("multiplayer complete failed", error);
      client.activeMatch = null;
      if (client === arenaClient && generation === arenaMatchGeneration) {
        bridge?.ClearArenaHandicap?.();
        setArenaMatchState("unavailable");
      }
    })
    .finally(() => {
      if (arenaCompletionPromise === pending) arenaCompletionPromise = null;
    });
  arenaCompletionPromise = pending;
}

let incidentReplay = null;
let appliedMultiplayerWorldOrigin = "";
const pauseReasons = new Set(["ready"]);
const reportButton = document.querySelector("#ready-report");

function paintShellKeyHints() {
  const pauseDesktop = pauseButton?.querySelector(".pause-desktop");
  if (pauseDesktop) renderKeyHintRow(pauseDesktop, "[esc] · PAUSE");
  if (incidentReplaySkip) renderKeyHintRow(incidentReplaySkip, "Debrief · [esc]");
  const reportKey = reportButton?.querySelector(".shell-action-key");
  if (reportKey) {
    reportKey.replaceChildren(keyCap("F8"));
    reportKey.hidden = mobileControls;
  }
  if (reportButton) {
    reportButton.title = "Report";
    reportButton.setAttribute("aria-label", "Report (F8)");
  }
}
paintShellKeyHints();

const reportTransport = createReportTransport({
  capabilityKey: `guns-only.feedback-enabled.${BUILD}.${ENTRYPOINT_BUILD}`,
  onEnabled(enabled) {
    reportButton.disabled = !enabled;
    reportButton.title = enabled ? "Report (F8)" : "Reports unavailable on this deployment";
  },
});
const reportUi = createReportUi({
  dialog: document.querySelector("#feedback-report"), trigger: reportButton,
  transport: reportTransport, setPaused: value => setPauseReason("report", value),
  canCapture: () => Boolean(bridge && activeView && latestState),
});
void reportTransport.check().then(() => reportTransport.drain({ force: true }));
const reportRetryTimer = setInterval(() => {
  void reportTransport.check().then(() => reportTransport.drain());
}, 30_000);
window.addEventListener("online", () => {
  void reportTransport.check().then(() => reportTransport.drain({ force: true }));
});
window.addEventListener("pagehide", () => clearInterval(reportRetryTimer), { once: true });

function snapshotFeedbackReport(now, presentedState) {
  now = performance.now();
  // No await between view.update (scene render + HUD draw) and this copy. WebGL's default
  // discard-on-present context is safe because the bytes leave it inside the same RAF callback.
  const screenshot = captureReportFrame(sceneCanvas, hudCanvas, {
    hudOpacity: Number(hudCanvas.style.opacity || 1),
  });
  // Guard the async encoder even if a synchronous metadata read below fails.
  void screenshot.catch(() => {});
  const state = JSON.parse(bridge.GetState());
  const camera = activeView.camera;
  let gpu = null;
  try {
    const gl = activeView.renderer.getContext();
    const extension = gl.getExtension("WEBGL_debug_renderer_info");
    gpu = extension ? gl.getParameter(extension.UNMASKED_RENDERER_WEBGL) : null;
  } catch { /* Privacy-restricted browsers can withhold the renderer string. */ }
  const report = buildReportPayload({
    id: crypto.randomUUID(), created: new Date().toISOString(), now: Math.round(now),
    build: buildIdentity.telemetryBuild, revision: buildIdentity.telemetry?.revision ?? null,
    url: location.href, program: selectedProgramNodeId,
    mission: state.mission_definition_id ?? selectedBeat, beat: selectedBeat,
    state, held: heldKeys, timeOrigin: TELEMETRY_TIME_ORIGIN_EPOCH_MS,
    rows: reportHistory.snapshot(Math.round(now)), warnings: globalThis.__gunsReportConsole?.() ?? [],
    settings: { ...playerSettings, telemetrySharing: telemetrySharingEnabled,
      selectedDeckConfiguration, consoleLayout: loadConsoleLayout() },
    device: { ua: navigator.userAgent, platform: navigator.platform, dpr: devicePixelRatio,
      viewport: { width: innerWidth, height: innerHeight }, gpu,
      inputMode: Array.from(navigator.getGamepads?.() ?? []).some(pad => pad?.connected)
        ? "gamepad" : document.documentElement.classList.contains("touch-mode") ? "touch" : "keyboard",
      gamepad: Array.from(navigator.getGamepads?.() ?? []).some(pad => pad?.connected) },
    perf: { frameTimes: frameTimeStats(reportFrameTimes), ...sampleSceneCounters(),
      recentWindow: JSON.parse(document.documentElement.dataset.framePerf || "null") },
    camera: { position: camera.position.toArray(), quaternion: camera.quaternion.toArray(),
      rotation: camera.rotation.toArray(), fov: camera.fov, near: camera.near, far: camera.far },
    presentation: { replay: incidentReplay?.active === true, state: presentedState,
      pauseReasons: [...pauseReasons], readyMode: readyScreen.dataset.mode },
    maxBytes: REPORT_JSON_BYTES - 8192,
  });
  return { report, screenshot };
}

// Every platform sees the same aircraft front door, except the one-shot first-run valley on-ramp.
// The on-ramp is staged behind its own Ready card: no aircraft clock moves until the pilot chooses
// Enter valley. `autoLaunchPending` is armed only after that gesture needs asynchronous terrain
// warmup. Automated and human visits share the same entry rule. Catalogue
// clicks dismiss the on-ramp for the rest of the page lifetime.
let autoLaunchPending = false;
let firstRunAutostartPending = false;
let firstRunValleyDismissed = false;
// A Fly pressed while the runtime is still booting. The cover returns until the first frame,
// which then performs the launch the player already asked for.
let bootLaunchPending = false;
let terrainLaunchWarmupPromise = null;
let terrainLaunchWarmupOwner = null;
let terrainLaunchWarmupGeneration = 0;
let terrainLaunchWarmupFailedKey = null;
let terrainLaunchWarmupAttempt = 0;
let terrainLaunchWarmupRetryAtMs = 0;
let terrainLaunchWarmupRetryTimer = 0;
let terrainLaunchWarmupStatus = "";
let settingsReturnFocus = null;
let bindingCaptureAction = null;
let lastAccessibilityAnnouncement = "";

function renderSettingsBindings() {
  if (!settingsBindings) return;
  const rowsPerColumn = Math.ceil(CONTROL_BINDINGS.length / 2);
  const nodes = Array.from({ length: rowsPerColumn }, (_, index) => {
    const row = document.createElement("tr");
    row.className = "settings-binding";
    for (const definition of [CONTROL_BINDINGS[index], CONTROL_BINDINGS[index + rowsPerColumn]]) {
      if (!definition) continue;
      const label = document.createElement("th");
      label.scope = "row";
      label.textContent = definition.label;
      const cell = document.createElement("td");
      const button = document.createElement("button");
      button.type = "button";
      button.dataset.bindAction = definition.action;
      button.dataset.capturing = String(bindingCaptureAction === definition.action);
      const bindingLabel = controlCodeLabel(playerSettings.bindings[definition.action]);
      button.replaceChildren();
      if (bindingCaptureAction === definition.action) {
        button.textContent = "Press key";
      } else {
        renderKeyColumn(button, bindingLabel);
      }
      button.setAttribute("aria-label", `${definition.label}: ${bindingLabel}`);
      button.title = `Rebind ${definition.label}`;
      cell.append(button);
      row.append(label, cell);
    }
    return row;
  });
  const reportRow = document.createElement("tr");
  reportRow.className = "settings-binding";
  const reportLabel = document.createElement("th");
  reportLabel.scope = "row";
  reportLabel.textContent = "Report";
  const reportCell = document.createElement("td");
  appendBindingKey(reportCell, "F8");
  reportRow.append(reportLabel, reportCell);
  settingsBindings.replaceChildren(...nodes, reportRow);
}

function paintToyChrome() {
  const on = playerSettings.toyMode !== false;
  const brand = document.querySelector(".ready-menu-brand");
  if (brand) {
    if (!brand.dataset.realistic) brand.dataset.realistic = brand.textContent;
    brand.textContent = presentText(brand.dataset.realistic, on);
  }
  const readyTitleNode = document.querySelector("#ready-title");
  if (readyTitleNode) {
    if (!readyTitleNode.dataset.realistic) readyTitleNode.dataset.realistic = readyTitleNode.textContent;
    const realistic = readyTitleNode.dataset.realistic;
    const current = readyTitleNode.textContent;
    if (current === realistic || current === presentText(realistic, true)) {
      readyTitleNode.textContent = presentText(realistic, on);
    }
  }
  if (!document.documentElement.dataset.realisticTitle) {
    document.documentElement.dataset.realisticTitle = document.title;
  }
  document.title = presentText(document.documentElement.dataset.realisticTitle, on);
}

function toyLine(text) {
  return presentText(text, playerSettings.toyMode !== false);
}

function applyPlayerSettings() {
  // See-through symbology: the pilot must be able to read the bandit THROUGH the HUD.
  if (hudCanvas) {
    hudCanvas.style.opacity = String(Math.max(
      playerSettings.hudBrightness,
      mobileControls ? 0.96 : 0,
    ));
  }
  if (activeView?.hud) activeView.hud.showLegendHint = !playerSettings.legendSeen;
  document.documentElement.classList.toggle("high-contrast", playerSettings.highContrast);
  document.documentElement.classList.toggle("forced-reduced-motion", playerSettings.reducedMotion);
  document.documentElement.classList.toggle("large-interface-text", playerSettings.largeText);
  setFlightAudioEnabled(playerSettings.audio);
  setCasevacAudioEnabled(playerSettings.audio);
  activeView?.hud.setAudioEnabled(playerSettings.audio);
  activeView?.hud.setToyMode?.(playerSettings.toyMode !== false);
  activeView?.hud.setControlBindings?.(playerSettings.bindings);
  document.documentElement.classList.toggle("toy-mode", playerSettings.toyMode !== false);
  paintToyChrome();
  if (settingsAudio) settingsAudio.checked = playerSettings.audio;
  if (settingsMusic) {
    settingsMusic.checked = playerSettings.music !== false;
    settingsMusic.disabled = !playerSettings.audio;
  }
  if (settingsInterfaceSounds) {
    settingsInterfaceSounds.checked = playerSettings.interfaceSounds !== false;
    settingsInterfaceSounds.disabled = !playerSettings.audio;
  }
  if (settingsRadioVoice) {
    settingsRadioVoice.checked = playerSettings.radioVoice !== false;
    settingsRadioVoice.disabled = !playerSettings.audio;
  }
  if (settingsRadioCaptions)
    settingsRadioCaptions.checked = playerSettings.radioCaptions === true;
  if (settingsAutoGcas) settingsAutoGcas.checked = playerSettings.autoGcas !== false;
  if (settingsTouchRudderStick)
    settingsTouchRudderStick.checked = playerSettings.touchRudderStick === true;
  activeView && bridge?.SetAutoGcasEnabled?.(playerSettings.autoGcas !== false);
  if (settingsHighContrast) settingsHighContrast.checked = playerSettings.highContrast;
  if (settingsReducedMotion) settingsReducedMotion.checked = playerSettings.reducedMotion;
  if (settingsLargeText) settingsLargeText.checked = playerSettings.largeText;
  if (settingsToyMode) settingsToyMode.checked = playerSettings.toyMode !== false;
  if (settingsTiltSensitivity) {
    settingsTiltSensitivity.value = String(playerSettings.tiltSensitivity);
    settingsTiltSensitivity.setAttribute("aria-valuetext", `${playerSettings.tiltSensitivity.toFixed(2)}×`);
  }
  if (settingsTiltSensitivityValue)
    settingsTiltSensitivityValue.textContent = `${playerSettings.tiltSensitivity.toFixed(2)}×`;
  renderSettingsBindings();
}

function commitPlayerSettings(next) {
  playerSettings = savePlayerSettings(next);
  rebuildKeyboardMap();
  applyPlayerSettings();
  recorder.context("player_settings", {
    audio: playerSettings.audio,
    music: playerSettings.music,
    interfaceSounds: playerSettings.interfaceSounds,
    radioVoice: playerSettings.radioVoice,
    radioCaptions: playerSettings.radioCaptions,
    highContrast: playerSettings.highContrast,
    reducedMotion: playerSettings.reducedMotion,
    largeText: playerSettings.largeText,
    toyMode: playerSettings.toyMode,
    tiltSensitivity: playerSettings.tiltSensitivity,
  });
}

function commitAudioPreferenceFromGesture(nextEnabled) {
  const audio = Boolean(nextEnabled);
  commitPlayerSettings({ ...playerSettings, audio });
  // AudioContext.resume() must remain in the checkbox/key event's user-activation stack. A render
  // frame may build the graph, but browsers will not let that non-gesture frame unlock it.
  if (audio) activeView?.hud.armAudio();
}

function settingsFocusables() {
  return [...settingsScreen.querySelectorAll(
    'button:not([disabled]), input:not([disabled]), select:not([disabled]), [tabindex]:not([tabindex="-1"])',
  )];
}

function openSettings() {
  if (!settingsScreen || settingsScreen.classList.contains("visible")) return;
  settingsReturnFocus = document.activeElement;
  bindingCaptureAction = null;
  applyPlayerSettings();
  setPauseReason("settings", true);
  readyScreen.inert = true;
  sceneCanvas.inert = true;
  settingsScreen.inert = false;
  settingsScreen.classList.add("visible");
  settingsScreen.setAttribute("aria-hidden", "false");
  settingsClose?.focus({ preventScroll: true });
}

function closeSettings() {
  if (!settingsScreen?.classList.contains("visible")) return false;
  bindingCaptureAction = null;
  settingsScreen.classList.remove("visible");
  settingsScreen.setAttribute("aria-hidden", "true");
  settingsScreen.inert = true;
  readyScreen.inert = false;
  setPauseReason("settings", false);
  const focusTarget = settingsReturnFocus?.isConnected ? settingsReturnFocus
    : readyScreen.classList.contains("visible") ? readyStart : sceneCanvas;
  focusTarget?.focus({ preventScroll: true });
  settingsReturnFocus = null;
  return true;
}

let lastHighAlphaRecoveryActive = false;
function announceFlightState(state) {
  const recovery = highAlphaRecoveryPresentation(state);
  if (recovery.active !== lastHighAlphaRecoveryActive) {
    lastHighAlphaRecoveryActive = recovery.active;
    sceneCanvas.setAttribute("aria-label", recovery.active
      ? `Air combat simulation view. ${recovery.label}` : "Air combat simulation view");
    sceneCanvas.title = recovery.active ? recovery.label : "";
    if (touchLimitOverride) {
      touchLimitOverride.setAttribute("aria-label", recovery.active
        ? recovery.label : "G-limiter and high-alpha override");
      touchLimitOverride.title = recovery.active ? recovery.label : "";
    }
  }
  if (!flightAnnouncer || !state) return;
  const urgentLso = ["WAVEOFF", "CORRECTING"].includes(String(state.lso_severity || ""))
    ? String(state.lso || "") : "";
  const announcement = isCasevacState(state) && state.finished === true
    ? `Medevac complete. ${readableCasevacToken(state.casevac_disposition, "incomplete")}.`
    : state.finished === true
    ? `Sortie complete. ${String(state.sortie_outcome || "complete").toLowerCase()}.`
    : urgentLso || String(state.transition_cue || "");
  if (!announcement || announcement === lastAccessibilityAnnouncement) return;
  lastAccessibilityAnnouncement = announcement;
  flightAnnouncer.textContent = toyLine(announcement);
}

settingsBindings?.addEventListener("click", (event) => {
  const button = event.target.closest("[data-bind-action]");
  if (!button) return;
  bindingCaptureAction = button.dataset.bindAction;
  renderSettingsBindings();
  settingsBindings.querySelector(`[data-bind-action="${bindingCaptureAction}"]`)
    ?.focus({ preventScroll: true });
});

settingsScreen?.addEventListener("keydown", (event) => {
  if (event.code !== "Tab" || !settingsScreen.classList.contains("visible")) return;
  const focusable = settingsFocusables();
  if (!focusable.length) return;
  const first = focusable[0];
  const last = focusable[focusable.length - 1];
  if (event.shiftKey && document.activeElement === first) {
    event.preventDefault();
    last.focus({ preventScroll: true });
  } else if (!event.shiftKey && document.activeElement === last) {
    event.preventDefault();
    first.focus({ preventScroll: true });
  }
});

window.addEventListener("keydown", (event) => {
  if (!bindingCaptureAction || !settingsScreen?.classList.contains("visible")) return;
  event.preventDefault();
  event.stopImmediatePropagation();
  if (event.code === "Escape") {
    bindingCaptureAction = null;
    renderSettingsBindings();
    return;
  }
  const rebound = rebindControl(playerSettings, bindingCaptureAction, event.code);
  if (!rebound) return;
  bindingCaptureAction = null;
  commitPlayerSettings(rebound);
}, { capture: true });

settingsClose?.addEventListener("click", closeSettings);
settingsAutoGcas?.addEventListener("change", () => commitPlayerSettings({
  ...playerSettings, autoGcas: settingsAutoGcas.checked,
}));
settingsTouchRudderStick?.addEventListener("change", () => commitPlayerSettings({
  ...playerSettings, touchRudderStick: settingsTouchRudderStick.checked,
}));
settingsAudio?.addEventListener("change", () => {
  commitAudioPreferenceFromGesture(settingsAudio.checked);
});
settingsMusic?.addEventListener("change", () => commitPlayerSettings({
  ...playerSettings, music: settingsMusic.checked,
}));
settingsInterfaceSounds?.addEventListener("change", () => commitPlayerSettings({
  ...playerSettings, interfaceSounds: settingsInterfaceSounds.checked,
}));
settingsTelemetrySharing?.addEventListener("change", () => {
  commitTelemetrySharingPreference(settingsTelemetrySharing.checked);
});
settingsRadioVoice?.addEventListener("change", () => commitPlayerSettings({
  ...playerSettings, radioVoice: settingsRadioVoice.checked,
}));
settingsRadioCaptions?.addEventListener("change", () => commitPlayerSettings({
  ...playerSettings, radioCaptions: settingsRadioCaptions.checked,
}));
settingsHighContrast?.addEventListener("change", () => commitPlayerSettings({
  ...playerSettings, highContrast: settingsHighContrast.checked,
}));
settingsReducedMotion?.addEventListener("change", () => commitPlayerSettings({
  ...playerSettings, reducedMotion: settingsReducedMotion.checked,
}));
settingsLargeText?.addEventListener("change", () => commitPlayerSettings({
  ...playerSettings, largeText: settingsLargeText.checked,
}));
settingsToyMode?.addEventListener("change", () => commitPlayerSettings({
  ...playerSettings, toyMode: settingsToyMode.checked,
}));
settingsTiltSensitivity?.addEventListener("input", () => commitPlayerSettings({
  ...playerSettings, tiltSensitivity: Number(settingsTiltSensitivity.value),
}));
settingsResetBindings?.addEventListener("click", () => commitPlayerSettings(
  resetControlBindings(playerSettings),
));

function cueSettingsInterface(kind) {
  if (playerSettings.audio === false || playerSettings.interfaceSounds === false) return;
  cueInterfaceSound(kind);
}
for (const surface of [settingsScreen, readyScreen]) {
  surface?.addEventListener("click", (event) => {
    if (event.target instanceof Element && event.target.closest("button, a, label"))
      cueSettingsInterface("click");
  });
  surface?.addEventListener("pointerover", (event) => {
    const control = event.target instanceof Element
      ? event.target.closest("button, a")
      : null;
    if (!control || control.dataset.feelHover === "1") return;
    control.dataset.feelHover = "1";
    cueSettingsInterface("hover");
  });
  surface?.addEventListener("pointerout", (event) => {
    const control = event.target instanceof Element
      ? event.target.closest("button, a")
      : null;
    if (control) delete control.dataset.feelHover;
  });
}
applyPlayerSettings();

readyBuildReload?.addEventListener("click", reloadCurrentBuild);
globalThis.__gunsBuild = buildIdentity;
renderBuildIdentity();
recorder.context("build_identity", buildIdentity.telemetry);
queueMicrotask(() => void resolveBuildIdentity());

function applyMultiplayerWorldOrigin(status, { authorityRestaged = false } = {}) {
  const result = applyStableWorldOrigin({
    status,
    setWorldOrigin: bridge?.SetWorldOrigin
      ? (eastM, northM) => bridge.SetWorldOrigin(eastM, northM)
      : null,
    // StartBeat/StartTopGun replaces the terrain authority even when the room welcome is
    // unchanged. Force that stable origin through the newly staged contract once more.
    appliedKey: authorityRestaged ? "" : appliedMultiplayerWorldOrigin,
  });
  appliedMultiplayerWorldOrigin = result.appliedKey;
  return result.applied;
}

function renderMultiplayerStatus(status) {
  if (!status) return;
  if (!multiplayerStatus) return;
  const presentation = presenceStatusPresentation(status);
  multiplayerStatus.dataset.phase = status.phase;
  multiplayerStatus.dataset.playerId = status.playerId || "";
  multiplayerStatus.dataset.worldEpoch = status.worldEpoch || "";
  multiplayerStatus.dataset.worldOrigin = Array.isArray(status.spawnOrigin)
    ? status.spawnOrigin.join(",") : "";
  multiplayerStatus.dataset.callsign = presentation.callsign;
  multiplayerStatus.dataset.bogeys = String(presentation.bogeys);
  // Rated Multiplayer lane owns this strip ("Opponent ready"). Presence still records telemetry
  // but must not overwrite or hide that cue with room-connect chrome.
  if (isMultiplayerLane()) {
    multiplayerStatus.dataset.arenaState = arenaMatchState;
    multiplayerStatus.textContent = arenaStatusText();
    multiplayerStatus.title = "Rated arena matchmaking";
    multiplayerStatus.hidden = false;
    multiplayerStatus.setAttribute("aria-live", "polite");
  } else {
    multiplayerStatus.textContent = presentation.text;
    multiplayerStatus.title = presentation.title;
    // Initial connection is useful context; repeated reconnect/offline status is not a flight cue.
    multiplayerStatus.hidden = presentation.phase !== "connecting";
    multiplayerStatus.setAttribute("aria-live", multiplayerStatus.hidden ? "off" : "polite");
  }
  recorder.context("multiplayer", presenceTelemetryContext(status));
}

function renderPilotPhysiology(state) {
  syncMobileControlProfile(state);
  if (!pilotPhysiology) return;
  const presentation = gTolerancePresentation(state);
  // The physiology remains authoritative, but a replay chase/deck camera is not looking through
  // the pilot's eyes. Do not paint first-person retinal occlusion over a third-person replay.
  const externalCamera = activeView?.externalCameraActive === true;
  const presentationVisible = presentation.active && !externalCamera;
  pilotPhysiology.hidden = !presentationVisible;
  pilotPhysiology.setAttribute("aria-hidden", String(!presentationVisible));
  pilotPhysiology.dataset.state = presentation.stage;
  pilotPhysiology.style.setProperty(
    "--pilot-vignette-opacity",
    presentation.vignetteOpacity.toFixed(4),
  );
  pilotPhysiology.style.setProperty(
    "--pilot-blackout-opacity",
    presentation.blackoutOpacity.toFixed(4),
  );
  pilotPhysiology.style.setProperty(
    "--pilot-redout-opacity",
    presentation.redoutOpacity.toFixed(4),
  );
  if (pilotPhysiologyCue) {
    pilotPhysiologyCue.hidden = presentation.cue === null || externalCamera;
    pilotPhysiologyCue.textContent = presentation.cue?.text ?? "";
    pilotPhysiologyCue.dataset.level = presentation.cue?.level ?? "";
  }
}

function syncMobileControlProfile(state) {
  if (!mobileControls || !touchControls) return;
  const profile = mobileControlProfile(state);
  syncCarrierSortieTouchRtbControl(touchCarrierRtbButton, state);
  const casevac = isCasevacState(state);
  const casevacActive = casevac && state?.session_phase === "ACTIVE";
  const touchFireLabel = touchFireVisibleLabel(state);
  const firstRunMissileTracking = touchFireLabel === "FOX 2"
    && state?.aim9_in_flight === true;
  // The fighter layout (FIRE + throttle lever under the left thumb) applies to every gun-fighter
  // sortie. Carrier recovery and CASEVAC keep their own left-hand controls.
  const fighterLayout = !casevac && state?.carrier !== true
    && state?.maintenance_scenario !== true;
  document.documentElement.classList.toggle("touch-fighter", fighterLayout);
  document.documentElement.classList.toggle("touch-rudder-stick",
    fighterLayout && playerSettings.touchRudderStick === true);
  if (fighterLayout) syncTouchThrottleLever(state);
  if (touchThrottleControls) {
    touchThrottleControls.hidden = casevac
      ? !casevacActive
      : !profile.throttle;
  }
  if (touchThrottleRockerLabel) {
    touchThrottleRockerLabel.textContent = casevac ? "VERT" : "PWR";
  }
  if (touchThrottleHelp) {
    touchThrottleHelp.textContent = casevac
      ? "Drag toward plus to climb or minus to descend. Release commands level flight."
      : "Drag toward plus to increase power or minus to decrease power. Release stops changing power; the selected power remains set.";
  }
  if (touchWaveOffButton) {
    touchWaveOffButton.hidden = casevac ? !casevacActive : !profile.waveOff;
    touchWaveOffButton.dataset.holdKey = casevac ? "KeyN" : "KeyW";
    touchWaveOffButton.innerHTML = casevac ? "ABORT<br>N" : "WAVE<br>OFF";
    touchWaveOffButton.setAttribute(
      "aria-label",
      casevac ? "Request controlled abort before loading" : "Firewall throttle and wave off",
    );
  }
  if (portraitChips) portraitChips.hidden = casevac;
  if (fallbackStick) {
    fallbackStick.setAttribute(
      "aria-label",
      casevac ? "Horizontal movement control" : "Left stick: throttle and yaw",
    );
  }
  if (fallbackStickLabel) fallbackStickLabel.textContent = casevac ? "MOVE" : "THR / YAW";
  if (fallbackStickHelp) {
    fallbackStickHelp.textContent = casevac
      ? "Drag up to move forward, down to reverse, or left and right to translate. The control centres when released."
      : "Drag up to increase power or down to decrease it; release holds the selected power. Drag left or right for yaw, which centres when released.";
  }
  if (targetStick) {
    targetStick.setAttribute(
      "aria-label",
      casevac ? "Yaw control" : "Right stick: pitch and roll",
    );
  }
  if (targetStickLabel) targetStickLabel.textContent = casevac ? "YAW" : "STICK";
  if (targetStickHelp) {
    targetStickHelp.textContent = casevac
      ? "Drag left or right to yaw. The control centres when released."
      : touchFireLabel !== "FIRE"
        ? "Right thumb: drag left or right to roll, down to pull, or up to push. The stick centres when released. Fire launches missiles until empty, then guns."
        : "Right thumb: drag left or right to roll, down to pull, or up to push. The stick centres when released. Use the separate Fire button to fire guns.";
  }
  if (touchGearButton) touchGearButton.hidden = casevac || !profile.gear;
  if (touchFlapUpButton) touchFlapUpButton.hidden = casevac || !profile.flaps;
  if (touchFlapDownButton) touchFlapDownButton.hidden = casevac || !profile.flaps;
  if (touchPadlockButton) touchPadlockButton.hidden = casevac || !profile.padlock;
  if (touchTargetCycleButton) {
    touchTargetCycleButton.hidden = casevac || !profile.padlock;
  }
  if (touchLimitOverride) touchLimitOverride.hidden = casevac || !profile.limitOverride;
  const f14WingSweep = !casevac && state?.top_gun_seat === "F-14A";
  if (touchWingSweepForward) touchWingSweepForward.hidden = !f14WingSweep;
  if (touchWingSweepAft) touchWingSweepAft.hidden = !f14WingSweep;
  if (touchWingSweepAuto) touchWingSweepAuto.hidden = !f14WingSweep;
  if (touchFireButton) {
    touchFireButton.hidden = casevac || !profile.fire;
    touchFireButton.disabled = firstRunMissileTracking;
    touchFireButton.setAttribute(
      "aria-label",
      firstRunMissileTracking ? "Missile tracking; wait for clear" : touchFireAriaLabel(state),
    );
    touchFireButton.textContent = touchFireVisibleLabel(state);
    if (firstRunMissileTracking) touchFireButton.textContent = "TRACK";
  }
  if (touchGcasPaddle) {
    touchGcasPaddle.hidden = !profile.gcasOverride;
    if (casevac) touchGcasPaddle.hidden = true;
  }
  if (touchContextControls) {
    touchContextControls.hidden = casevac
      || (!profile.gear && !profile.flaps && !f14WingSweep);
  }
  syncPadlockUi();
  syncTouchPadlockState();
  releaseHiddenMobileControls();
  syncOccupiedArea();
}

// OCCUPIED-AREA CONTRACT. The DOM touch controls publish the rectangles they really occupy; the
// canvas HUD (tapes, objective plate) and the practice row place themselves clear of them. Only
// re-measured when something that changes geometry changes, so a healthy frame does no layout.
let occupiedAreaSignature = "";
const OCCUPIED_CONTROL_SELECTOR = [
  "#touch-controls .touch-control",
  "#fallback-stick",
  "#target-stick",
].join(", ");

function visibleRect(element) {
  if (!element || element.closest?.("[hidden]")) return null;
  const style = getComputedStyle(element);
  if (style.display === "none" || style.visibility === "hidden") return null;
  const box = element.getBoundingClientRect();
  if (box.width < 1 || box.height < 1) return null;
  return { left: box.left, top: box.top, right: box.right, bottom: box.bottom };
}

function syncOccupiedArea() {
  if (!touchControls) return;
  const controls = [...touchControls.querySelectorAll(OCCUPIED_CONTROL_SELECTOR)];
  const signature = [
    innerWidth, innerHeight, document.documentElement.className,
    controls.map((element) => (element.closest("[hidden]") ? 0 : 1)).join(""),
    practiceCue?.hidden ? "" : practiceCue?.textContent ?? "",
  ].join("|");
  if (signature === occupiedAreaSignature) return;
  occupiedAreaSignature = signature;
  const rects = [];
  for (const element of controls) {
    const rect = visibleRect(element);
    if (rect) rects.push({ id: element.id || element.dataset.pulseKey || "control", ...rect });
  }
  if (practiceCue && !practiceCue.hidden && mobileControls) {
    const width = practiceCue.offsetWidth;
    const left = (innerWidth - width) / 2;
    const bottom = clearBottomFor(rects, left, left + width, innerHeight - 12);
    practiceCue.style.bottom = `${Math.max(8, Math.round(innerHeight - bottom))}px`;
    const cue = visibleRect(practiceCue);
    if (cue) rects.push({ id: "practice-cue", ...cue });
  }
  activeView?.hud?.setOccupiedRects?.(rects);
  globalThis.__gunsOccupiedArea = rects;
}

// The phone's padlock state lives in its own control, not in a canvas plate over the flight
// data: the pressed PADLOCK button reads ACQ / TRK / LOOK on its second line.
function syncTouchPadlockState() {
  if (!touchPadlockState) return;
  const text = !padlock ? "—"
    : manualLookActive() ? "LOOK"
      : padlockPhase === "TRACK" ? "TRK" : "ACQ";
  if (touchPadlockState.textContent !== text) touchPadlockState.textContent = text;
  if (touchPadlockButton) {
    const title = !padlock ? "Padlock · off"
      : text === "LOOK" ? "Padlock · manual look; release look to reacquire"
        : text === "TRK" ? "Padlock · tracking" : "Padlock · acquiring";
    if (touchPadlockButton.title !== title) touchPadlockButton.title = title;
  }
}

const MISSION_BRIEFS = Object.freeze({
  1: {
    activity: "dogfight",
    kicker: "BFM drill · mission 01",
    title: "Perch Attack",
    sortie: "Offensive conversion",
    configuration: "F-86F-30 · guns hot · high-six perch",
    card: "Start high at the bandit's six and convert the perch into a gun solution.",
    brief: "Convert altitude and position into a controlled gun solution. Stay in plane, manage closure, and do not trade the perch for an overshoot.",
    controls: "Arrows fly · W/S power · F guns · V padlock · Tab target\nSpace releases the G limiter · H opens controls",
  },
  2: {
    activity: "dogfight",
    kicker: "BFM drill · mission 02",
    title: "Break Defense",
    sortie: "Defensive reaction",
    configuration: "F-86F-30 · guns hot · bandit high six",
    card: "A bandit begins at your high six. Survive, then reverse the fight.",
    brief: "Survive the opening break, preserve energy, and reverse the geometry when the attacker spends too much nose authority.",
    controls: "Arrows fly · W/S power · F guns · V padlock · Tab target\nSpace releases the G limiter · H opens controls",
  },
  3: {
    activity: "gunnery",
    kicker: "BFM drill · mission 03",
    title: "Saddle + Shot",
    sortie: "Gunnery setup",
    configuration: "F-86F-30 · guns hot · tracking start",
    card: "Track a weaving target and fire only from a stable gun solution.",
    brief: "Settle behind the target, control angle-off and closure, then fire only when the lead solution stabilises inside the gun envelope.",
    controls: "Arrows fly · W/S power · F guns · V padlock · Tab target\nFire only after the lead solution settles",
  },
  4: {
    activity: "gunnery",
    kicker: "Intercept · mission 04",
    title: "Balloon Strike",
    sortie: "Engine-less diving pass",
    configuration: "Engine-less glider · 50 rounds · one pass",
    card: "Trade a finite altitude budget for one engine-less attack on an AWACS.",
    brief: "You are already in the terminal geometry with no engine. Dispose of excess altitude in a controlled dive, protect enough IAS for one gun solution, and do not plan a second attack.",
    controls: "Arrows fly · F guns · V padlock · Tab target\nNo engine: altitude is the complete energy budget",
  },
  5: {
    activity: "carrier",
    kicker: "Carrier conversion · programme 04",
    title: "F-35C Carrier Conversion",
    sortie: "One recovery attempt · trap or bolter",
    configuration: "F-35C public-data carrier surrogate · recovery only · angled deck",
    card: "Convert to the carrier after three Raptor qualifications, then fly one scored pass.",
    brief: "Power controls glideslope. Hold lineup inside the angled landing area and fly it onto the deck \u2014 no flare. A trap or bolter ends the attempt.",
    controls: "W/S power · arrows fly · V padlocks the boat\nFly the on-speed AOA cue · power for glideslope · no flare",
  },
  6: {
    activity: "carrier",
    kicker: "Maintenance test flight · mission 06",
    title: "Degraded Recovery",
    sortie: "Utility-hydraulic failure · emergency gear · RTB",
    card: "Diagnose a failed normal gear extension and recover aboard safely.",
    brief: "Diagnose the failed normal extension from indications and elapsed time. Emergency-extend below the limit, verify every downlock, then recover aboard.",
    controls: "G normal gear · E emergency release · I inspect downlocks\nW/S power · arrows fly · V padlocks the boat",
  },
  7: {
    activity: "dogfight",
    kicker: "2030s Ukraine theatre · mission 07",
    title: "F-22A vs Su-27S",
    sortie: "Waves · score · land for bonus",
    configuration: "F-22 public-data surrogate · 480 rounds across all fights · Joker 6,000 LB · Bingo 4,000 LB · Auto-GCAS armed",
    card: "Waves get harder. Land for a bonus.",
    brief: "Waves get harder through W5 and raise your score multiplier. Landing full stop is optional and adds a +150 bonus; Space flies again.",
    controls: "Arrows fly · W/S power · F guns · V padlock · Tab target\nO calls it a day and starts RTB · G gear · Esc → Call It A Day button · Space G limiter · K Auto-GCAS paddle",
  },
  8: {
    activity: "defence",
    kicker: "2030s Ukraine · Soniachne detail cell · mission 08",
    title: "Low-Level Drone Intercept",
    sortie: "Fictional Soniachne sector · four sequential raiders · guns only",
    configuration: "F-22 public-data surrogate · 480 rounds · low-level VMC · Auto-GCAS armed · one authoritative target at a time",
    card: "Intercept four low-flying fictional raiders over a stylized Ukrainian rural training sector.",
    brief: "Four sequential airborne raiders over true-scale Ukrainian lowland: one target is authoritative at a time, and the next enters only after the current raider is killed or leaks. Fly cutoff geometry, use the terrain, take the first valid gun solution and protect your ammunition.",
    controls: "Arrows fly · W/S power · F guns · V padlock · Tab target\n480 rounds for four raiders · hold K only during an active Auto-GCAS fly-up",
  },
  13: {
    activity: "medevac",
    kicker: "2030s Ukraine · Soniachne low-level cell · mission 13",
    title: "Medevac",
    sortie: "One orchard pickup · one clinic handoff · no opponent",
    configuration: "Fictional automated vertical-lift air ambulance · one opaque casualty capsule · VMC · 32–42 m orchard clearance band",
    card: "Fly the low route, make two stable contacts, and deliver the capsule to the clinic.",
    brief: "Follow the marked ingress-direct route to the orchard and hold 32–42 m AGL near its 28 m windbreak, then settle inside the marked contact area while the capsule is secured. Fly it to the clinic and hold through handoff; away from the orchard the assessed masking band remains 12–42 m AGL. At either pad, enter within 6 m at no more than 0.45 m/s lateral speed and 0.25 m/s vertical speed, keep absolute pitch and bank at or below 5°, then remain stable for 2 seconds.",
    controls: "Arrows command horizontal motion · W/S vertical · A/D yaw\nN requests a controlled abort before loading · contact: R 6 m · H ≤0.45 · |V| ≤0.25 m/s · |pitch/bank| ≤5° · stable 2 s",
  },
});

const CAMPAIGN_BRIEFS = Object.freeze({
  "korea-panther": Object.freeze({
    kicker: "Korea 1951 · VF-51 · USS Essex",
    title: "Panther off Essex",
    sortie: "F9F-2 · catshot to trap · straight deck",
    configuration: "F9F-2 Panther · 4×20 mm · approach 114 kt measured · J42 spool 4.5 s · axial deck, barrier, no bolter",
    brief: "You are spotted on the bow catapult with the engine already at full power, because a centrifugal J42 will not make it in the stroke otherwise. Off the deck, out, and back. There is no angled deck here: if you are not aboard by the ramp there is a barrier, so the wave-off is a decision you take early or not at all.",
    controls: "Arrows fly · W/S power · O returns to ship when the route calls RTB\nSpace G limiter · H controls",
  }),
  "first-merge": Object.freeze({
    kicker: "2030s Ukraine · F-22A · waves",
    title: "Guns Only",
    sortie: "Waves · score · land for bonus",
    configuration: "F-22 public-data surrogate · 480 rounds · Joker 6,000 LB · Bingo 4,000 LB · Auto-GCAS armed",
    brief: "Waves get harder through W5 and raise your score multiplier. Landing full stop is optional and adds a +150 bonus; Space flies again.",
    controls: "Arrows fly · W/S power · F guns · V padlock · Tab target\nWaves · score · land for bonus · [H] controls · [R] restarts · [space] again",
  }),
  "okanagan-fireboss": Object.freeze({
    kicker: "Civilian · British Columbia · AT-802F Fire Boss",
    title: "Okanagan Fire Boss",
    sortie: "Water circuits · solo initial attack · large-force extension",
    configuration: "Kelowna departure · Okanagan Lake scoop lane · 3,104 L hopper · fuel-protected RTB",
    brief: "Kelowna to the lake. Water Circuits dumps on a marked target. Initial Attack is the west-side column you can see from join. Large Force makes you hold until Air Attack sends you into Division Alpha.",
    controls: "Arrows fly · W/S power · E scoops · hold Space to drop · Esc pauses",
  }),
  "multiplayer": Object.freeze({
    kicker: "1v1 · guns only",
    title: "Multiplayer",
    sortie: "F-22A · one opponent · guns only",
    configuration: "F-22 public-data surrogate · 480 rounds · Auto-GCAS armed",
    brief: "You drop straight into a one-versus-one guns fight. An opponent is already up. Fly again stays in this lane.",
    controls: "Arrows fly · W/S power · F guns · V padlock · Tab target\nSpace G limiter · H controls",
  }),
  "low-level-drone": Object.freeze({
    ...MISSION_BRIEFS[8],
    kicker: "2030s Ukraine · fictional Soniachne detail cell",
    title: "Low-Level Drone Intercept",
    sortie: "F-22A defensive intercept · four staged low-flying raiders · guns only",
    configuration: "F-22 public-data surrogate · 480 rounds · true-scale lowland terrain · Auto-GCAS armed",
  }),
  "medevac": Object.freeze({
    ...MISSION_BRIEFS[13],
    kicker: "2030s Ukraine · fictional Soniachne low-level cell",
    title: "Medevac",
    sortie: "Automated air ambulance · orchard pickup · clinic handoff",
    configuration: "Fictional reduced-order vertical-lift surrogate · one opaque capsule · no opponent",
  }),
  "endurance-merge": Object.freeze({
    ...MISSION_BRIEFS[7],
    kicker: "Raptor programme · qualification 03",
    title: "Endurance Merge",
    sortie: "Successive visual merges · persistent fuel, ammunition, and damage",
    brief: "Two splashes earn carrier conversion. Each replacement Su-27 enters through a fresh neutral merge while fuel, ammunition, damage, and your kill count persist. Burst discipline and G management now matter across the whole sortie, not just one fight.",
    controls: "Arrows fly · W/S power · F guns · V padlock · Tab target\nO calls it a day and starts RTB · Esc → Call It A Day button · splash two to qualify",
  }),
  "rapier-circuits": Object.freeze({
    kicker: "2030s Ukraine · overhead circuit practice",
    title: "Rapier Circuits",
    sortie: "Ski-jump · overhead pattern · touch-and-go · trap",
    configuration: "Attritable Rapier brick · full fuel · hook down · no contact",
    brief: "Military overhead · 2,500 ft AGL · 250 KT initial/downwind · break ~60° (max 75°) · base ~45° (max 60°) · 3 NM finals · gear down and symmetric elevon droop on downwind · fly the boxes · trap the wire. P = DEMO; touch stick = DIRECT; P off = MONITOR. No Mach dash.",
    controls: "P DEMO ↔ MONITOR · stick takeover = DIRECT · arrows/W/S · T time · V threshold · Tab traffic\nFly the boxes · trap the wire",
    preflightCue: "2,500 FT · 250 KT · BREAK 60° · BASE 45° · 3 NM FINAL · GEAR/ELEVONS DOWNWIND",
    preflightLegs: Object.freeze([
      Object.freeze({ id: "DEPART", label: "DEPART", intent: "Ski-jump → climb → join INITIAL", cue: "Pattern alt 2,500 ft AGL · clean" }),
      Object.freeze({ id: "INITIAL", label: "INITIAL", intent: "Runway heading, midfield", cue: "~250 KT · gear/elevons up · hook down" }),
      Object.freeze({ id: "BREAK", label: "BREAK", intent: "~180° to downwind", cue: "Prefer 60° bank · max 75°" }),
      Object.freeze({ id: "DOWNWIND", label: "DOWNWIND", intent: "Opposite parallel, abeam", cue: "~1.4 NM offset · ~250 KT · gear/elevons DOWN" }),
      Object.freeze({ id: "BASE", label: "BASE", intent: "Continuous turn to 3 NM final", cue: "Prefer 45° bank · max 60° · ~200 KT" }),
      Object.freeze({ id: "SHORT_FINAL", label: "SHORT FINAL", intent: "3 NM final · T&G or continue", cue: "~170 KT · configured" }),
      Object.freeze({ id: "WIRE_FINAL", label: "WIRE", intent: "Accept trap; aerobrake → wire", cue: "~165 KT · four boxes" }),
    ]),
    preflightModes: Object.freeze([
      Object.freeze({ id: "DEMO", label: "DEMO (P)", detail: "Auto on · watch the boxes" }),
      Object.freeze({ id: "DIRECT", label: "DIRECT", detail: "Touch stick · FD/boxes stay" }),
      Object.freeze({ id: "MONITOR", label: "MONITOR", detail: "P off · you own it" }),
    ]),
  }),
  "rapier-intercept": Object.freeze({
    kicker: "Eastern corridor · Rapier operations",
    title: "Rapier Intercept",
    sortie: "Three balloon mines · lethal drone payloads · finite internal gun · gated midpoint arrestor recovery",
    configuration: "Fictional TBCC Rapier · canonical full fuel · finite internal gun · no auxiliary drones",
    brief: "Launch onto the visible high-speed intercept path and kill all three payload balloons at 45,000 ft before their lethal drones deploy. Once the minefield is clear, follow the amber recovery corridor home and trap at the midpoint arrestor.",
    controls: "P optional mission demo · F internal gun · arrows/W/S pilot takeover\nInside detection range the MINE ARM clock is live: clear all three, then fly the amber RTB path · Esc pauses",
  }),
  "cobra-lab": Object.freeze({
    kicker: "Cobra Canyon · Hold the Bridge",
    title: "Hold the Bridge",
    sortie: "AH-1G · River Gorge conquest · ticket result · Camp Ember recovery",
    configuration: "AH-1G flight-foundation authority · four capture points · fortified gun pits · finite M134 · Camp Ember rearm and stable recovery",
    brief: "Four points hold the valley and you start with one. Each hostile point is locked by a fortified gun pit that friendly ground fire cannot break — destroy it, clear the remaining troops, then cover the friendly lift while it captures. Holding more points than the enemy bleeds their tickets to zero and decides the battle. Then return to Camp Ember and settle on the pad to close the sortie. Press M for the map.",
    controls: "W/S collective · arrows cyclic · A/D yaw · Tab / B target · F / A gunner · M tactical map · Camp Ember pad to rearm and recover",
  }),
  "area-51": Object.freeze({
    kicker: "Off duty · base housing",
    title: "RC Odyssey",
    sortie: "Explore · race · battle",
    configuration: "1:10 toy buggy · rigid-body four-wheel physics · kid mode on (B toggles Big Kid)",
    brief: "Start at the neighbourhood skatepark, explore the base, and join nearby races.",
    controls: "W/S drive · A/D steer · Space jump · Q fire · F boost · Z brake · R recover · B kid · Esc pause",
  }),
  "weekend-ride": Object.freeze({
    kicker: "Off duty · 10,000 ft runway",
    title: "Weekend Ride",
    sortie: "YZF-R1 · painted circuit · open lapping session",
    configuration: "Yamaha YZF-R1 · helmet view · sequential gearbox · no combat",
    brief: "Fighter pilots ride on weekends. The Rapier strip becomes a painted circuit for an open liter-bike session—split authority for throttle, brake, steer, and rider weight. Keep lapping or end the ride from pause when you are ready to review the session.",
    controls: "W/S throttle/brake · A/D steer · arrows rider weight · Q/E gears · C auto/manual clutch · R reset · Esc pauses / End Ride",
  }),
  "top-gun": Object.freeze({
    kicker: "1986 · training range",
    title: "Top Gun",
    sortie: "Two MiG-28s · guns and Sidewinders · Case I trap",
     configuration: "F-14A · M61 + AIM-9 · anime-1986 presentation · production programme",
     brief: "Two Ace merges against MiG-28 aggressors, then the boat. Guns and heaters, then the taught Case I pattern: initial, break, downwind, approach turn and groove. Knock it off early if you need the trap before the second jet.",
     controls: "Arrows fly · W/S power · F guns · R fox-two · V padlock · Tab target\nG gear · U hook · [ ] flaps — gear up on deck is a crash; hook or flaps short is a bolter",
  }),
  "ace-duel": Object.freeze({
    kicker: "Raptor programme · final exam",
    title: "Ace Duel",
    sortie: "F-22A vs Su-27S ace · lone guns-only duel · first pass safe",
    configuration: "F-22 public-data surrogate · 480 rounds · Joker 6,000 LB · Bingo 4,000 LB · Auto-GCAS armed",
    brief: "The final exam: one merge, one bandit, the best pilot the ladder can field. It reads the fight a manoeuvre ahead and will take it vertical. Out-fly it.",
    controls: "Arrows fly · W/S power · F guns · V padlock · Tab target\nSplash the ace to complete the programme · Space releases the G limiter",
  }),
});

function isTopGunProgram(programId = selectedProgramNodeId) {
  return programId === TOP_GUN_PROGRAM_ID;
}

function topGunSeatLabel() {
  return "F-14A";
}

function topGunSeatAircraftArt() {
  return "f14";
}

function isTopGunBeatStaged(state = latestState) {
  return String(state?.mission_definition_id || "").includes("top-gun")
    || state?.presentation_theme === "top-gun-anime-1986";
}

function selectedProductionMissionAuthority() {
  return productionMissionAuthority(selectedBeat, selectedDeckConfiguration);
}

function firstRunValleyQueryContext() {
  const searchParams = new URL(window.location.href).searchParams;
  return {
    firstRunPending: firstRunValleyPending(window.localStorage),
    programQuery: searchParams.get("program"),
    menuQuery: searchParams.get("menu"),
    firstRunQuery: searchParams.get("firstRun"),
  };
}

function shouldStageFirstRunValley() {
  const query = firstRunValleyQueryContext();
  return !firstRunValleyDismissed
    && typeof bridge?.StartFirstRunValley === "function"
    && query.firstRunQuery === "1"
    && shouldAutoStartFirstRunValley(query);
}

function dismissFirstRunValleyAutostart() {
  firstRunValleyDismissed = true;
  firstRunAutostartPending = false;
}

function clearFirstRunValleyReplayQuery() {
  const url = new URL(window.location.href);
  if (!url.searchParams.has("firstRun")) return;
  url.searchParams.delete("firstRun");
  window.history.replaceState(window.history.state, "", url);
}

function tryLaunchFoxTwo() {
  if (!foxTwoLaunchEligible({
    bridgeAvailable: typeof bridge?.LaunchFoxTwo === "function",
    snapshotIsTopGun: isTopGunBeatStaged(latestState),
    pauseCount: pauseReasons.size,
    snapshotFrozen: latestState?.frozen === true,
    replayActive: incidentReplay?.active === true,
    sessionPhase: latestState?.session_phase,
  })) return false;
  return bridge.LaunchFoxTwo() === true;
}

function topGunOwnsFoxTwoInput() {
  return missionAuthorityOwnsFoxTwoInput({
    selectedProgramId: selectedProgramNodeId,
    topGunProgramId: TOP_GUN_PROGRAM_ID,
    stagedAuthority: stagedMissionAuthority,
  });
}

function updateTopGunPickerArt() {
  if (!readyTopGunPicker) return;
  readyTopGunPicker.dataset.aircraft = topGunSeatAircraftArt();
}

function stageTopGunOnBridge() {
  if (!bridge?.StartTopGun || !isTopGunProgram()
    || !experienceAccess(TOP_GUN_PROGRAM_ID, window.location).allowed) return false;
  const desiredAuthority = topGunMissionAuthority(selectedTopGunSeat);
  const sameSeat = sameMissionAuthority(stagedMissionAuthority, desiredAuthority)
    && isTopGunBeatStaged();
  const restarted = sameSeat && bridge.RestartSortie?.(0);
  if (!restarted) {
    const practice = new URLSearchParams(window.location.search)
      .get("configurationPractice") === "1";
    bridge.SetTopGunConfigurationPractice?.(practice);
    bridge.StartTopGun(selectedTopGunSeat);
  }
  stagedMissionAuthority = desiredAuthority;
  return true;
}

// Codes whose bridge DOWN edge used the source-aware direct throttle path. Their matching UP edge
// must use the same path so the simulation grammar never classifies a rocker hold as a keyboard
// tap or double-tap arm (which once consumed a prior legitimate keyboard throttle tap).
const directThrottleHeld = new Map(); // code -> increase (true = throttle up)

function pressMappedKey(code, source, gkeyOverride = undefined,
  directThrottleIncrease = undefined) {
  const gkey = gkeyOverride ?? keyMap.get(code);
  if (!bridge || gkey === undefined || pauseReasons.size > 0) return false;
  // CASEVAC has no weapon or opponent camera authority. Keep these browser edges from crossing the
  // bridge at all; the kernel also interlocks them, but the presentation must not emit combat
  // telemetry/audio/UI for keys which have no role in this sortie.
  if (isCasevacState() && (gkey === 8 || gkey === 9)) return false;
  let owners = keyOwners.get(code);
  if (!owners) {
    owners = new Set();
    keyOwners.set(code, owners);
  }
  if (owners.has(source)) return true;
  owners.add(source);
  if (owners.size > 1) return true;
  heldKeys.add(code);
  activeGkeys.set(code, gkey);
  if (directThrottleIncrease !== undefined
    && typeof bridge.FeedDirectThrottle === "function") {
    bridge.FeedDirectThrottle(directThrottleIncrease, true);
    directThrottleHeld.set(code, directThrottleIncrease);
  } else {
    bridge.FeedKey(gkey, true);
  }
  recorder.event("down", code, { source });
  return true;
}

function reassertMappedKeyboardAxis(code) {
  if (!bridge || pauseReasons.size > 0) return false;
  const gkey = activeGkeys.get(code) ?? keyMap.get(code);
  if (!reassertableKeyboardAxisGkeys.has(gkey)
    || keyboardAxesAwaitingFreshPress.has(code)) return false;

  // A repeat after a transient keyboard-rollover release is fresh evidence that the physical key
  // is still down. Restore browser ownership if that edge was lost; otherwise refresh only the
  // authoritative side. KeyGrammar.Feed is idempotent for an already-held key.
  if (!keyOwners.get(code)?.has("keyboard"))
    return pressMappedKey(code, "keyboard");

  heldKeys.add(code);
  activeGkeys.set(code, gkey);
  bridge.FeedKey(gkey, true);
  return true;
}

function reassertHeldKeyboardAxes(nowMs) {
  if (!bridge || pauseReasons.size > 0 || nowMs < nextKeyboardAxisHeartbeatMs) return;
  nextKeyboardAxisHeartbeatMs = nowMs + KEYBOARD_AXIS_HEARTBEAT_MS;
  for (const [code, owners] of keyOwners) {
    if (owners.has("keyboard")) reassertMappedKeyboardAxis(code);
  }
}

function observePilotControlInterlock(state) {
  if (state?.pilot_control_interlocked !== true) return;
  for (const [code, owners] of keyOwners) {
    const gkey = activeGkeys.get(code) ?? keyMap.get(code);
    if (owners.has("keyboard") && reassertableKeyboardAxisGkeys.has(gkey))
      keyboardAxesAwaitingFreshPress.add(code);
  }
}

function releaseMappedKey(code, source) {
  const owners = keyOwners.get(code);
  if (!owners?.delete(source)) return false;
  if (owners.size) return false;
  keyOwners.delete(code);
  heldKeys.delete(code);
  const gkey = activeGkeys.get(code) ?? keyMap.get(code);
  const directIncrease = directThrottleHeld.get(code);
  directThrottleHeld.delete(code);
  if (bridge && directIncrease !== undefined
    && typeof bridge.FeedDirectThrottle === "function") {
    bridge.FeedDirectThrottle(directIncrease, false);
  } else if (bridge && gkey !== undefined) bridge.FeedKey(gkey, false);
  activeGkeys.delete(code);
  recorder.event("up", code, { source });
  return true;
}

function releaseAllMappedKeys(reason = "system-neutralise") {
  // System neutralisation is a real control transition. Record each release after removing it from
  // heldKeys so event-only telemetry can reconstruct blur/pause/visibility boundaries faithfully.
  for (const code of [...heldKeys]) {
    const owners = [...(keyOwners.get(code) ?? [])];
    const gkey = activeGkeys.get(code) ?? keyMap.get(code);
    const directIncrease = directThrottleHeld.get(code);
    directThrottleHeld.delete(code);
    if (bridge && directIncrease !== undefined
      && typeof bridge.FeedDirectThrottle === "function") {
      bridge.FeedDirectThrottle(directIncrease, false);
    } else if (bridge && gkey !== undefined) bridge.FeedKey(gkey, false);
    heldKeys.delete(code);
    activeGkeys.delete(code);
    recorder.event("up", code, {
      source: "system",
      reason,
      neutralised: true,
      owners,
    });
  }
  keyOwners.clear();
}

function isGkeyHeld(gkey) {
  return [...activeGkeys.values()].includes(gkey);
}

function emitFlightTestSyncMarker(view) {
  flightTestSyncSequence += 1;
  const markerId = `MARK-${String(flightTestSyncSequence).padStart(3, "0")}`;
  const nowSeconds = performance.now() / 1000;
  view.hud.showFlightTestSyncMarker(markerId, nowSeconds);
  recorder.event("flight-test-sync", markerId, {
    sample_key: recorder.lastSampleKey ?? null,
    wall_epoch_ms: Date.now(),
  });
  if (flightAnnouncer) flightAnnouncer.textContent = `Flight test sync ${markerId}`;
  return markerId;
}

function setTestFlightValue(node, text, state = null) {
  if (!node) return;
  if (node.textContent !== text) node.textContent = text;
  if (state !== null && node.dataset.state !== state) node.dataset.state = state;
}

function renderTestFlightConsole(state) {
  if (!testFlightUi) return;
  if (isCasevacState(state)) {
    updateNavConsole(null);
    if (testFlightConsole) {
      testFlightConsole.hidden = true;
      testFlightConsole.open = false;
    }
    testFlightActionController?.releaseAll();
    return;
  }
  const projected = projectTestFlightState(state);
  // The legacy test-flight console describes fixed-wing propulsion, electrical, hydraulic and
  // gear state. CASEVAC publishes its own bounded power/contact facts and must not inherit that
  // incompatible systems panel.
  const airborneSortie = state.ready !== true && state.paused !== true && state.finished !== true;
  updateMissionRadio(state?.ready !== true && state?.paused !== true ? state : null);
  updateNavConsole(airborneSortie ? state : null);
  // The action console is exception-driven flight chrome. Routine engine/configuration truth
  // remains available in the snapshot and diagnostic views, but the in-flight tab only appears
  // when it can change a live decision.
  const relevant = airborneSortie && testFlightConsoleRelevant(projected);
  if (testFlightConsole) {
    const wasHidden = testFlightConsole.hidden;
    testFlightConsole.hidden = !relevant;
    testFlightConsole.dataset.relevance = projected.maintenance.active
      ? "maintenance"
      : projected.warnings.length ? "abnormal" : relevant ? "transition" : "none";
    if (!relevant && !wasHidden) {
      testFlightConsole.open = false;
      testFlightActionController?.releaseAll();
    }
  }
  if (!airborneSortie) return;

  setTestFlightValue(testFlightUi.engineRpm, projected.engine.rpmText, projected.engine.state);
  setTestFlightValue(testFlightUi.engineRunning,
    projected.engine.runningText, projected.engine.state);
  setTestFlightValue(testFlightUi.primaryBus,
    projected.electrical.primaryBusText, projected.electrical.state);
  setTestFlightValue(testFlightUi.hydraulicPressure,
    projected.hydraulic.pressureText, projected.hydraulic.state);
  setTestFlightValue(testFlightUi.inletRecovery,
    projected.inlet.recoveryText, projected.inlet.state);
  setTestFlightValue(testFlightUi.gearHandle, projected.gear.handleText);
  setTestFlightValue(testFlightUi.gearNose,
    projected.gear.nose.text, projected.gear.nose.state);
  setTestFlightValue(testFlightUi.gearLeft,
    projected.gear.left.text, projected.gear.left.state);
  setTestFlightValue(testFlightUi.gearRight,
    projected.gear.right.text, projected.gear.right.state);
  setTestFlightValue(testFlightUi.flapLabel, `${projected.flaps.label} lever`);
  setTestFlightValue(testFlightUi.flapLever, projected.flaps.leverText,
    projected.flaps.overspeed ? "warning" : "nominal");
  const flapState = projected.flaps.overspeed || projected.flaps.split ? "warning" : "nominal";
  setTestFlightValue(testFlightUi.flapLeft, projected.flaps.leftText, flapState);
  setTestFlightValue(testFlightUi.flapRight, projected.flaps.rightText, flapState);
  setTestFlightValue(testFlightUi.warningLine,
    projected.warningText, projected.warningLevel);
  setTestFlightValue(testFlightUi.procedureLine, projected.maintenance.instructionText,
    projected.maintenance.complete ? "nominal" : projected.maintenance.active ? "caution" : "inactive");
  setTestFlightValue(testFlightUi.procedureScore, projected.maintenance.scoreText,
    projected.maintenance.recovered ? "nominal" : "caution");

  const disabled = !bridge || pauseReasons.size > 0;
  if (disabled && testFlightActionController?.activeOwnerCount) {
    testFlightActionController.releaseAll();
  }
  for (const button of testFlightUi.buttons) {
    const maintenanceOnly = button.dataset.maintenanceOnly === "true";
    button.disabled = disabled || (maintenanceOnly && !projected.maintenance.active);
  }
}

function installTestFlightConsole() {
  if (!testFlightConsole || !testFlightUi) return;
  const buttonsByAction = new Map(testFlightUi.buttons
    .map((button) => [button.dataset.testAction, button]));
  const suppressClickUntil = new WeakMap();
  let assistiveSequence = 0;

  testFlightActionController = createPilotActionController({
    press: (code, owner) => pressMappedKey(code, `test-flight:${owner}`),
    release: (code, owner) => releaseMappedKey(code, `test-flight:${owner}`),
    onChange: ({ actionId, active }) => {
      const button = buttonsByAction.get(actionId);
      if (!button) return;
      button.dataset.active = String(active);
      button.setAttribute("aria-pressed", String(active));
    },
  });

  function pointerOwner(event) {
    return `pointer:${event.pointerId}`;
  }

  function finishPointer(event) {
    testFlightActionController.releaseOwner(pointerOwner(event));
  }

  for (const button of testFlightUi.buttons) {
    const actionId = button.dataset.testAction;
    button.dataset.active = "false";
    button.setAttribute("aria-pressed", "false");

    button.addEventListener("pointerdown", (event) => {
      if (event.pointerType === "mouse" && event.button !== 0) return;
      event.preventDefault();
      event.stopPropagation();
      suppressClickUntil.set(button, performance.now() + 1200);
      const owner = pointerOwner(event);
      if (!testFlightActionController.begin(actionId, owner)) return;
      try { button.setPointerCapture(event.pointerId); } catch { /* pointer already ended */ }
    }, { passive: false });
    button.addEventListener("pointerup", finishPointer);
    button.addEventListener("pointercancel", finishPointer);
    button.addEventListener("lostpointercapture", finishPointer);

    button.addEventListener("keydown", (event) => {
      if (event.code !== "Space" && event.code !== "Enter" && event.code !== "NumpadEnter") return;
      event.preventDefault();
      event.stopPropagation();
      if (event.repeat) return;
      suppressClickUntil.set(button, performance.now() + 1200);
      testFlightActionController.begin(actionId, `keyboard:${actionId}:${event.code}`);
    }, { passive: false });
    button.addEventListener("keyup", (event) => {
      if (event.code !== "Space" && event.code !== "Enter" && event.code !== "NumpadEnter") return;
      event.preventDefault();
      event.stopPropagation();
      testFlightActionController.releaseOwner(`keyboard:${actionId}:${event.code}`);
    }, { passive: false });
    button.addEventListener("blur", () => {
      testFlightActionController.releaseOwner(`keyboard:${actionId}:Space`);
      testFlightActionController.releaseOwner(`keyboard:${actionId}:Enter`);
      testFlightActionController.releaseOwner(`keyboard:${actionId}:NumpadEnter`);
    });

    // Assistive technology may synthesize click without pointer or key events. Give that path a
    // safe down/up pulse; real pointer and keyboard clicks are suppressed because their lifecycle
    // was already handled above.
    button.addEventListener("click", (event) => {
      event.preventDefault();
      event.stopPropagation();
      if ((suppressClickUntil.get(button) || 0) >= performance.now()) return;
      const owner = `assistive:${++assistiveSequence}`;
      if (testFlightActionController.begin(actionId, owner)) {
        queueMicrotask(() => testFlightActionController?.releaseOwner(owner));
      }
    });
    button.addEventListener("contextmenu", (event) => event.preventDefault());
  }

  const releaseConsoleActions = () => testFlightActionController?.releaseAll();
  const consoleSummary = testFlightConsole.querySelector("summary");
  const syncConsoleDisclosure = () => {
    consoleSummary?.setAttribute("aria-expanded", String(testFlightConsole.open));
    if (!testFlightConsole.open) releaseConsoleActions();
    // Limits teaching: Systems and Nav are diagnostic — never both open.
    if (testFlightConsole.open && navConsole?.open) {
      navConsole.open = false;
      syncNavConsoleDisclosure();
    }
  };
  consoleSummary?.addEventListener("click", (event) => {
    event.preventDefault();
    // Some engines apply the native <details> toggle before click listeners run. The mirrored
    // accessibility state records the pre-activation intent, so it is the stable source here.
    testFlightConsole.open = consoleSummary.getAttribute("aria-expanded") !== "true";
    syncConsoleDisclosure();
  });
  window.addEventListener("pointerup", finishPointer);
  window.addEventListener("pointercancel", finishPointer);
  window.addEventListener("blur", releaseConsoleActions);
  window.addEventListener("pagehide", releaseConsoleActions);
  document.addEventListener("visibilitychange", () => {
    if (document.hidden) releaseConsoleActions();
  });
  testFlightConsole.addEventListener("toggle", syncConsoleDisclosure);

  // Preserve scarce phone screen area until the pilot explicitly opens test instrumentation.
  if (mobileControls || window.innerWidth <= 620 || window.innerHeight <= 430) {
    testFlightConsole.open = false;
  }
  syncConsoleDisclosure();
}

function clearFlightInput(reason = "presentation-reset") {
  resetMobileInput();
  releaseAllMappedKeys(reason);
  dragging = false;
  activePointer = null;
  trackpadLookActive = false;
  if (trackpadLookReleaseTimer) window.clearTimeout(trackpadLookReleaseTimer);
  trackpadLookReleaseTimer = 0;
  gimbalReturnFast = true;
  sceneCanvas.classList.remove("dragging");
}

function manualLookActive() {
  return dragging || trackpadLookActive || gamepadLookActive;
}

// Padlock selection remains a presentation decision, but the resulting low-authority hold is a
// fixed-tick simulation control law. The bridge captures the kernel's authoritative selected gun
// target, so both formation slots use identical geometry without browser-derived actuator input.
function syncPlayerGunTargetPadlockRollAssist() {
  const selected = padlock
    && (padlockTarget === "bandit" || padlockTarget === "wingman")
    && padlockTrackEstablished && !manualLookActive();
  const selectedSlot = Number.isInteger(appliedPlayerGunTargetSlot)
    ? appliedPlayerGunTargetSlot
    : Number(latestState?.selected_player_gun_target_slot) || 0;
  const semanticSelection = selected ? `slot:${selectedSlot}` : "off";
  const applySelection = bridge?.SetPlayerGunTargetPadlockRollAssist
    ?? bridge?.SetBanditPadlockRollAssist;
  if (typeof applySelection !== "function"
      || semanticSelection === appliedPlayerGunTargetPadlockRollAssist) return;
  applySelection(selected);
  appliedPlayerGunTargetPadlockRollAssist = semanticSelection;
}

// The camera can look at carriers and circuit traffic, but the gun may only solve against combat
// contacts. Tab's persistent selection is reconciled with kernel truth every frame; padlock/view
// state is intentionally not part of this operation.
function syncPlayerGunTarget() {
  if (!opponentPresentationAllowed()) {
    appliedPlayerGunTargetSlot = null;
    return false;
  }
  const result = syncPlayerGunTargetSelection({
    bridge,
    state: latestState,
    selectedTarget: selectedCombatTarget,
    appliedSlot: appliedPlayerGunTargetSlot,
  });
  appliedPlayerGunTargetSlot = result.appliedSlot;
  if (result.desiredSlot === 1) selectedCombatTarget = "wingman";
  else if (result.desiredSlot === 0) selectedCombatTarget = "bandit";
  return result.accepted;
}

function padlockLabel(target = padlockTarget) {
  if (latestState?.rapier_pattern_only === true) {
    if (target === "carrier") return "THRESHOLD";
    if (target === "wingman") return "TRAFFIC 2";
    if (target === "traffic2") return "TRAFFIC 3";
    if (target === "traffic3") return "TRAFFIC 4";
    return "THRESHOLD";
  }
  return target === "carrier" ? "BOAT"
    : target === "airfield" ? "FIELD"
    : target === "wingman" ? "TARGET 2" : "TARGET 1";
}

/// True when the wave has a second aircraft to look at. Padlock cycles through the contacts that
/// actually exist, so a 1v1 keeps its plain on/off toggle.
function wingmanPadlockAvailable(state = latestState) {
  return state?.w1_present === 1 && state?.w1_alive === 1;
}

function syncPadlockUi(announcement = null) {
  const selectedNumber = selectedCombatTarget === "wingman" ? 2 : 1;
  const otherNumber = selectedNumber === 1 ? 2 : 1;
  const patternOnly = latestState?.rapier_pattern_only === true;
  const circuitTargets = patternOnly ? circuitsPadlockTargets(latestState) : [];
  const anotherContactAvailable = patternOnly
    ? circuitTargets.length > 1
    : wingmanPadlockAvailable();
  if (touchTargetCycleButton) {
    touchTargetCycleButton.dataset.selected = patternOnly
      ? padlock ? padlockLabel() : "traffic"
      : String(selectedNumber);
    touchTargetCycleButton.disabled = !anotherContactAvailable;
    touchTargetCycleButton.setAttribute("aria-disabled", String(!anotherContactAvailable));
    touchTargetCycleButton.setAttribute(
      "aria-label",
      patternOnly ? (
        anotherContactAvailable
          ? "Cycle circuit traffic"
          : "No other circuit traffic"
      ) : (
        anotherContactAvailable
          ? `Target ${selectedNumber} selected; select Target ${otherNumber}`
          : `Target ${selectedNumber} selected; no other contact`
      ),
    );
  }
  if (touchTargetLabel) touchTargetLabel.textContent = patternOnly ? "TRAFFIC" : "TARGET";
  if (touchTargetNumber) {
    touchTargetNumber.textContent = patternOnly ? "NEXT" : String(selectedNumber);
  }
  if (touchPadlockButton) {
    touchPadlockButton.classList.toggle("active", padlock);
    touchPadlockButton.setAttribute("aria-pressed", String(padlock));
    touchPadlockButton.setAttribute(
      "aria-label",
      padlock ? `Release ${padlockLabel().toLowerCase()} padlock` : "Padlock target or nearby carrier",
    );
  }
  if (announcement && viewStatus) viewStatus.textContent = announcement;
}

function releasePadlock(reason = "manual", { announce = true, record = true } = {}) {
  if (!padlock) return false;
  const releasedTarget = padlockTarget;
  const releasedEntityId = padlockEntityId;
  padlock = false;
  padlockTarget = "bandit";
  padlockEntityId = "";
  padlockKillCamUntilMs = 0;
  padlockEngagement = null;
  padlockPhase = "RETURN";
  padlockTrackEstablished = false;
  gimbalReturnFast = true;
  syncPlayerGunTarget();
  syncPlayerGunTargetPadlockRollAssist();
  const selectedNumber = selectedCombatTarget === "wingman" ? 2 : 1;
  const message = reason === "manual"
    ? `Padlock off · TARGET ${selectedNumber} still selected`
    : reason === "combat task"
      ? "Boat padlock off · V for bandit"
    : `Padlock lost · ${reason}`;
  syncPadlockUi(announce ? message : null);
  if (record) recorder.event("view", "Padlock", {
    selected: false,
    target: releasedTarget,
    entity_id: releasedEntityId,
    reason,
  });
  return true;
}

function resetMissionPresentation() {
  cancelTerrainLaunchWarmup();
  frameGovernor.reset(activeView);
  resetAdaptiveAiBudget();
  terrainLaunchWarmupFailedKey = null;
  terrainLaunchWarmupAttempt = 0;
  terrainLaunchWarmupRetryAtMs = 0;
  terrainLaunchWarmupStatus = "";
  clearFlightInput("mission-reset");
  incidentReplay?.stop();
  renderIncidentReplay(null);
  if (padlock) releasePadlock("mission reset", { announce: false, record: false });
  else syncPadlockUi();
  sensorYaw = 0;
  sensorPitch = 0;
  padlockPhase = "OFF";
  padlockTrackEstablished = false;
  selectedCombatTarget = "bandit";
  appliedPlayerGunTargetPadlockRollAssist = null;
  syncPlayerGunTargetPadlockRollAssist();
  appliedPlayerGunTargetSlot = null;
  syncPlayerGunTarget();
  syncPadlockUi();
  gimbalReturnFast = false;
  activeView?.cancelCloudBreakEntry();
  activeView?.resetCasevacPresentation();
  activeView?.hud.setLegendVisible?.(false);
}

/// Point the padlock at `target` without passing through the forward view. Used both by V when it
/// first acquires and by Tab when it swaps contacts mid-fight.
function acquirePadlock(target, reason) {
  padlock = true;
  padlockTarget = target;
  if (target === "bandit" || target === "wingman") selectedCombatTarget = target;
  padlockEntityId = target === "carrier" ? "carrier"
    : target === "airfield" ? "airfield"
    : target === "traffic2" ? "traffic2"
    : target === "traffic3" ? "traffic3"
    : target === "wingman"
      ? `${projectedId(latestState?.bandit_entity_id)}.wingman`
      : projectedId(latestState?.bandit_entity_id);
  padlockPhase = manualLookActive() ? "SLEW" : "ACQUIRE";
  padlockTrackEstablished = false;
  gimbalReturnFast = false;
  padlockKillCamUntilMs = 0;
  padlockEngagement = Number(latestState?.engagement_number);
  syncPlayerGunTarget();
  syncPlayerGunTargetPadlockRollAssist();
  syncPadlockUi(`${padlockLabel()} padlock on`);
  recorder.event("view", "Padlock", {
    selected: true,
    target: padlockTarget,
    entity_id: padlockEntityId,
    reason,
  });
}

/// The contact to jump to when the padlocked one dies: whichever of the pair is still fighting.
function survivingPadlockTarget(state) {
  if (padlockTarget !== "wingman" && wingmanPadlockAvailable(state)) return "wingman";
  if (padlockTarget !== "bandit" && padlockTargetValid(state, "bandit")) return "bandit";
  return null;
}

/// Is `target` converting on the player right now? Pure geometry off the hot frame — position and
/// the body forward axis, both in the kernel's east/up/north frame, which is why nothing here
/// negates Z the way the renderer does.
function contactThreateningPlayer(state, target) {
  const prefix = target === "wingman" ? "w1" : "b";
  const toPlayerX = Number(state.px) - Number(state[`${prefix}x`]);
  const toPlayerY = Number(state.py) - Number(state[`${prefix}y`]);
  const toPlayerZ = Number(state.pz) - Number(state[`${prefix}z`]);
  const rangeM = Math.hypot(toPlayerX, toPlayerY, toPlayerZ);
  if (!Number.isFinite(rangeM) || rangeM <= 0
    || rangeM > PADLOCK_KILL_CAM_THREAT_RANGE_M) return false;
  const noseAlignment = (
    Number(state[`${prefix}fx`]) * toPlayerX
    + Number(state[`${prefix}fy`]) * toPlayerY
    + Number(state[`${prefix}fz`]) * toPlayerZ
  ) / rangeM;
  return Number.isFinite(noseAlignment) && noseAlignment >= PADLOCK_KILL_CAM_THREAT_COS;
}

/// The contact V should acquire from cold: whatever the situation makes obvious, except that a
/// just-shot leader still occupying the primary slot hands off to the survivor.
function defaultPadlockTarget() {
  const target = contextualPadlockTarget(latestState);
  // The pilot shot the leader down and pressed V expecting to look at the survivor — "he should
  // still be there", and he is. The primary slot holds the DEAD leader until promotion fires a
  // couple of seconds later, and a dead aircraft is not padlock-eligible, so acquisition used to
  // silently fail in exactly the moment the pilot most wants to find the other one.
  if (target === "bandit" && !padlockTargetValid(latestState, "bandit")
      && wingmanPadlockAvailable()) {
    return "wingman";
  }
  if (target === "bandit" && selectedCombatTarget === "wingman"
      && wingmanPadlockAvailable()) {
    return "wingman";
  }
  return target;
}

/// TAB — select the other combat contact. The selection persists in forward view. If padlock is
/// already up, the camera follows the newly selected aircraft without passing through boresight.
function cyclePadlockTarget() {
  if (!opponentPresentationAllowed()) return;
  if (latestState?.rapier_pattern_only === true) {
    if (!padlock) {
      acquirePadlock(defaultPadlockTarget(), "cycle");
      return;
    }
    const order = circuitsPadlockTargets(latestState);
    if (order.length < 2) {
      syncPadlockUi(`${padlockLabel()} padlock · no other traffic`);
      return;
    }
    const index = Math.max(0, order.indexOf(padlockTarget));
    acquirePadlock(order[(index + 1) % order.length], "cycle");
    return;
  }
  if (!wingmanPadlockAvailable()) {
    // Nothing to cycle to. Say so rather than silently doing nothing to a pressed key.
    const selectedNumber = selectedCombatTarget === "wingman" ? 2 : 1;
    syncPadlockUi(`TARGET ${selectedNumber} selected · no other contact`);
    return;
  }
  const nextTarget = selectedCombatTarget === "bandit" ? "wingman" : "bandit";
  if (!padlockTargetValid(latestState, nextTarget)) {
    const selectedNumber = selectedCombatTarget === "wingman" ? 2 : 1;
    syncPadlockUi(`TARGET ${selectedNumber} selected · no other contact`);
    return;
  }
  selectedCombatTarget = nextTarget;
  syncPlayerGunTarget();
  const selectedNumber = selectedCombatTarget === "wingman" ? 2 : 1;
  if (padlock) {
    acquirePadlock(selectedCombatTarget, "cycle");
  } else {
    syncPlayerGunTargetPadlockRollAssist();
    syncPadlockUi(`TARGET ${selectedNumber} selected · V padlock`);
    recorder.event("target", "Player gun target", {
      selected: true,
      target: selectedCombatTarget,
      slot: selectedNumber - 1,
      reason: "cycle",
    });
  }
}

/// V — padlock on or off. It keeps the contact Tab last selected, so V is a view toggle and
/// nothing else.
function togglePadlock() {
  // Home is a padlock target even when no opponent is published (owner 2026-10-14).
  if (!opponentPresentationAllowed() && !airfieldPadlockEligible(latestState)) return;
  if (padlock) {
    releasePadlock("manual");
    return;
  }
  padlock = true;
  padlockTarget = defaultPadlockTarget();
  padlockEntityId = padlockTarget === "carrier" ? "carrier"
    : padlockTarget === "airfield" ? "airfield"
    : padlockTarget === "traffic2" ? "traffic2"
    : padlockTarget === "traffic3" ? "traffic3"
    : padlockTarget === "wingman"
      ? `${projectedId(latestState?.bandit_entity_id)}.wingman`
      : projectedId(latestState?.bandit_entity_id);
  padlockPhase = manualLookActive() ? "SLEW" : "ACQUIRE";
  padlockTrackEstablished = false;
  gimbalReturnFast = false;
  syncPlayerGunTarget();
  syncPlayerGunTargetPadlockRollAssist();
  syncPadlockUi(`${padlockLabel()} padlock on`);
  recorder.event("view", "Padlock", {
    selected: true,
    target: padlockTarget,
    entity_id: padlockEntityId,
    reason: "manual",
  });
}

function missionBrief() {
  const brief = CAMPAIGN_BRIEFS[selectedProgramNodeId]
    || MISSION_BRIEFS[selectedBeat] || CAMPAIGN_BRIEFS["first-merge"];
  if (brief !== CAMPAIGN_BRIEFS["rapier-intercept"]) return brief;
  const state = latestState ?? {};
  return Object.freeze({
    ...brief,
    brief: rapierBriefingText(brief.brief, state),
    sortie: rapierBriefingText(brief.sortie, state),
    configuration: rapierBriefingText(brief.configuration, state),
  });
}

function healthPercent(value) {
  const health = Number(value);
  return Math.round(clamp(Number.isFinite(health) ? health : 1, 0, 1) * 100);
}

function signedReplayTime(seconds) {
  const value = Number(seconds) || 0;
  return `${value >= 0 ? "+" : "−"}${Math.abs(value).toFixed(1)} s`;
}

function renderIncidentReplay(frame) {
  const clip = incidentReplay?.clip;
  const active = Boolean(frame && clip);
  document.documentElement.classList.toggle("incident-replay", active);
  incidentReplayOverlay?.classList.toggle("visible", active);
  incidentReplayOverlay?.setAttribute("aria-hidden", String(!active));
  if (!active) return;

  const analysis = clip.analysis;
  const playbackRate = incidentReplay.playbackRate;
  if (incidentReplayTitle) incidentReplayTitle.textContent = `REPLAY · ${incidentReplay.camera}`;
  incidentReplayTime.textContent = `${signedReplayTime(frame.t)} · ${playbackRate.toFixed(2).replace(/\.00$/, "").replace(/0$/, "")}×${incidentReplay.paused ? " · PAUSED" : ""}`;
  incidentReplayMetrics.textContent = [
    `${Math.round(frame.kias)} KIAS`,
    `G/S ${Math.round(frame.gsKts)} KT`,
    `SINK ${Math.round(frame.sinkFpm)} FPM`,
    `AOA ${frame.aoaDeg.toFixed(1)}°`,
    `PWR ${Math.round(frame.throttleCommand * 100)}% / ENG ${Math.round(frame.enginePower * 100)}%`,
    `γ ${frame.gammaDeg.toFixed(1)}° · ${frame.nz.toFixed(1)} G`,
    `CLOSURE ${Math.round(frame.closureKts)} KT`,
    `X ${frame.deckCrossM.toFixed(1)} M · H ${frame.deckHeightM.toFixed(1)} M`,
    `CTRL ${frame.gDemand.toFixed(1)} G · BANK ${frame.bankTargetDeg.toFixed(0)}° · RUD ${frame.rudder.toFixed(1)}`,
    `GEAR N/L/R ${Math.round(frame.gearNose * 100)}/${Math.round(frame.gearLeft * 100)}/${Math.round(frame.gearRight * 100)}% · ${incidentReplayLabels.gearIndication(frame.gearNoseIndication)}/${incidentReplayLabels.gearIndication(frame.gearLeftIndication)}/${incidentReplayLabels.gearIndication(frame.gearRightIndication)}`,
    `FLAP L/R ${frame.flapLeftDeg.toFixed(0)}°/${frame.flapRightDeg.toFixed(0)}° ${incidentReplayLabels.flapLever(frame.flapLever)}`,
    `HOOK ${incidentReplayLabels.hook(frame.hook)}${frame.wire > 0 ? ` · WIRE ${Math.round(frame.wire)}` : ""}`,
    frame.arrestFailureReason > 0
      ? `ARREST ${incidentReplayLabels.arrestmentFailure(frame.arrestFailureReason)} · ${frame.arrestAbsorbedEnergyMj.toFixed(2)}/${frame.arrestInitialEnergyMj.toFixed(2)} MJ · REM ${frame.arrestRemainingEnergyMj.toFixed(2)} MJ · LOAD ${frame.arrestPeakLoadKn.toFixed(0)}/${frame.arrestMaxLineLoadKn.toFixed(0)} KN`
      : null,
  ].filter(Boolean).join("  ·  ");
  const eventSurface = frame.eventSurface || frame.surface;
  const carrierSolid = incidentReplayLabels.carrierSolid(frame.carrierSolid);
  incidentReplayEvent.textContent = frame.eventSequence > 0
    ? `${incidentReplayLabels.event(frame.eventType)} · ${incidentReplayLabels.surface(eventSurface)}${carrierSolid !== "NONE" ? ` · LAST CARRIER CONTACT ${carrierSolid}` : ""} · ${incidentReplayLabels.terminal(frame.terminal)}`
    : "RECORDED APPROACH · NO TERMINAL EVENT YET";
  const touchdown = analysis.touchdownAssessment;
  const grade = touchdown.grade === "NONE" ? "NO TOUCHDOWN GRADE" : touchdown.grade;
  const deviations = touchdown.deviations.length > 0
    ? touchdown.deviations.join(" | ") : "NO RECORDED DEVIATIONS";
  const passGrade = String(latestState?.carrier_pass_grade || "NONE").replaceAll("_", " ");
  const passPhases = String(latestState?.carrier_pass_phase_summary || "").replaceAll("_", " ");
  const passCorrection = String(latestState?.carrier_pass_primary_correction || "NONE")
    .replaceAll("_", " ");
  const waveOff = latestState?.carrier_pass_waveoff_required === true
    ? latestState?.carrier_pass_waveoff_complied === true
      ? "WAVE-OFF COMPLIED" : "WAVE-OFF NOT COMPLIED"
    : null;
  incidentReplayOutcome.textContent = `PHYSICAL OUTCOME · ${analysis.physicalOutcome}`;
  incidentReplayGrade.textContent = [
    `FULL-PASS GRADE · ${passGrade}`,
    waveOff,
    passPhases || null,
    passCorrection !== "NONE" ? `FULL-PASS PRIMARY · ${passCorrection}` : null,
    `TOUCHDOWN ASSESSMENT · ${grade} · ${deviations} · PRIMARY ${touchdown.primaryCorrection}`,
    `${touchdown.profile} v${touchdown.version}`,
  ].filter(Boolean).join("  ·  ");
  incidentReplayCause.textContent = `CAUSAL CHAIN · ${analysis.causalChain.slice(0, 2).join(" → ")}`;
  incidentReplayCorrection.textContent = `MARKED DECISION · ${analysis.correction}`;
  const progress = clamp((frame.t - clip.startTime) / Math.max(clip.duration, 1e-9), 0, 1);
  const decision = clamp((analysis.decisionTime - clip.startTime)
    / Math.max(clip.duration, 1e-9), 0, 1);
  incidentReplayProgress.style.width = `${progress * 100}%`;
  incidentReplayDecision.style.left = `${decision * 100}%`;
  incidentReplayDecision.dataset.reached = String(frame.t >= analysis.decisionTime);
  if (incidentReplayScrubber) incidentReplayScrubber.value = String(Math.round(progress * 1000));
  if (incidentReplayPlay) incidentReplayPlay.textContent = incidentReplay.paused ? "Play" : "Pause";
  if (incidentReplayRate) incidentReplayRate.value = String(playbackRate);
  if (incidentReplayCamera) incidentReplayCamera.value = incidentReplay.camera;
}

function renderCampaignProgress() {
  // Release state, not qualification progress, owns launchability. Hidden preview fixtures stay
  // represented for focused development, but a copied URL cannot promote one into production.
  if (readyProgramProgress) readyProgramProgress.textContent = "";
  syncFrontDoor(document, window.location);
  for (const button of readyProgramButtons) {
    const nodeId = button.dataset.programNode;
    const selected = nodeId === selectedProgramNodeId;
    const experience = experienceById(nodeId);
    const access = experienceAccess(nodeId, window.location);
    button.disabled = !access.allowed;
    button.setAttribute("aria-pressed", String(selected));
    button.closest(".sortie-option")?.setAttribute("data-selected", String(selected));
    button.closest(".sortie-option")?.setAttribute(
      "data-program-state",
      !access.allowed
        ? (experience?.releaseState ?? "unavailable")
        : access.preview
          ? "preview"
          : experienceComingSoon(nodeId)
            ? "coming-soon"
            : "available",
    );
    if (selected) {
      button.setAttribute("aria-current", "step");
      readyScreen.dataset.hero = button.dataset.aircraft || "f22";
      const challenge = document.querySelector("#ready-landing");
      const cobra = nodeId === "cobra-lab";
      if (challenge.dataset.vehicle !== readyScreen.dataset.hero) {
        challenge.dataset.vehicle = readyScreen.dataset.hero;
        challenge.querySelector("span").textContent = cobra ? "Hover & land" : "Landing challenge";
        challenge.querySelector("small").textContent = cobra ? "AH-1G" : "F-22A";
        challenge.title = cobra ? "Camp Ember · Precision challenge" : "F-22A · Assisted final approach";
      }
    } else button.removeAttribute("aria-current");
  }
  for (const status of readyProgramStatuses) {
    const nodeId = status.dataset.programStatus;
    status.textContent = experienceLaunchable(nodeId)
      ? "" : experienceById(nodeId)?.releaseState ?? "unavailable";
  }
  if (readyDeckConfig) readyDeckConfig.hidden = true;
  const selectedDomain = readyProgramButtons.find((button) => button.dataset.programNode === selectedProgramNodeId)
    ?.closest(".sortie-option")?.dataset.domain ?? "military";
  readyScreen.dataset.domain = selectedDomain;
  for (const button of readyDomainButtons) {
    button.setAttribute("aria-pressed", String(button.dataset.domainFilter === selectedDomain));
  }
  updateTopGunPickerArt();
  renderCircuitsPreflight(missionBrief());
  for (const button of readyDeckButtons) {
    button.setAttribute("aria-pressed", String(
      Number(button.dataset.deckConfiguration) === selectedDeckConfiguration,
    ));
  }
}

function readyScreenFocusables() {
  return [...readyScreen.querySelectorAll(
    'button:not([disabled]), input:not([disabled]), a[href], [tabindex]:not([tabindex="-1"])',
  )].filter((element) => renderedDialogControl(element));
}

const READY_MODAL_FLIGHT_CHROME = [
  "#scene",
  "#hud",
  "#view-status",
  "#multiplayer-status",
  "#pause-button",
  "#flight-announcer",
  "#rapier-radio",
  "#pilot-physiology",
  "#incident-replay-overlay",
  "#test-flight-console",
  "#nav-console",
  "#touch-controls",
  "#boot",
  "[data-anca-panel]",
].join(", ");
const readyModalChromeRestore = new Map();

function syncReadyModalOwnership(owned) {
  if (owned) {
    for (const element of document.querySelectorAll(READY_MODAL_FLIGHT_CHROME)) {
      if (!readyModalChromeRestore.has(element)) {
        readyModalChromeRestore.set(element, Object.freeze({
          inert: element.inert,
          ariaHidden: element.getAttribute("aria-hidden"),
        }));
      }
      element.inert = true;
      element.setAttribute("aria-hidden", "true");
    }
    return;
  }
  for (const [element, previous] of readyModalChromeRestore) {
    if (!element.isConnected) continue;
    element.inert = previous.inert;
    if (previous.ariaHidden === null) element.removeAttribute("aria-hidden");
    else element.setAttribute("aria-hidden", previous.ariaHidden);
  }
  readyModalChromeRestore.clear();
}

function centerReadyMissionChoice(selectedMission) {
  const option = selectedMission?.closest(".sortie-option");
  const rail = option?.closest(".ready-mission-groups");
  if (!option || !rail) return;

  // scrollIntoView() walks every scrollable ancestor. WebKit includes overflow-x:hidden ancestors
  // in that walk, so centring a deep-linked poster also shifted the whole Ready card sideways on
  // iPhone and left Fly/settings controls off-screen. Own the one axis we actually mean:
  // the compact aircraft rail. Keep the outer dialog at its only valid horizontal position too,
  // which repairs a browser-restored offset from an older page before focus moves into the card.
  const maximum = Math.max(0, rail.scrollWidth - rail.clientWidth);
  const optionRect = option.getBoundingClientRect();
  const railRect = rail.getBoundingClientRect();
  const centred = rail.scrollLeft
    + optionRect.left + optionRect.width / 2
    - railRect.left - railRect.width / 2;
  rail.scrollLeft = Math.max(0, Math.min(maximum, centred));
  const card = readyScreen.querySelector(".ready-card");
  if (card) card.scrollLeft = 0;
}

function focusReadyScreen() {
  if (readyScreen.inert || !readyScreen.classList.contains("visible")) return;
  const selectedMission = readyScreen.querySelector(
    `[data-program-node="${selectedProgramNodeId}"]`,
  );
  centerReadyMissionChoice(selectedMission);
  // Keep Enter-to-fly honest: when the primary action is available it owns initial focus. During
  // release verification or quarantine, focus a usable explanation/recovery action rather than a
  // disabled aircraft card.
  // The F-22 result instrument hides the generic Fly button; its Again owns focus there.
  const f22Again = readyScreen.dataset.f22Result
    ? f22ResultRoot?.querySelector("#f22-again") : null;
  if (f22Again) {
    f22Again.focus({ preventScroll: true });
    return;
  }
  const target = !readyStart.disabled
    ? readyStart
    : readyRouteNotice?.querySelector("a[href]") ?? selectedMission;
  target?.focus({ preventScroll: true });
}

function carrierQualificationDebriefFacts(state) {
  const recovery = String(state?.recovery || "").toUpperCase();
  const recoveryToken = recovery.replaceAll("_", "").replaceAll(" ", "");
  const touchdownGrade = String(state?.touchdown_grade || "UNASSESSED")
    .replaceAll("_", " ")
    .replaceAll("HARDSINKRATE", "HARD SINK RATE");
  const touchdownCorrection = String(state?.touchdown_primary_correction || "NONE")
    .replaceAll("_", " ");
  const passGrade = String(state?.carrier_pass_grade || "UNASSESSED")
    .replaceAll("_", " ");
  const passCorrection = String(state?.carrier_pass_primary_correction || "NONE")
    .replaceAll("_", " ");
  const phases = String(state?.carrier_pass_phase_summary || "")
    .replaceAll("_", " ");
  const waveOff = state?.carrier_pass_waveoff_required === true
    ? state?.carrier_pass_waveoff_complied === true
      ? "wave-off complied" : "wave-off not complied"
    : "";
  const wire = Math.max(0, Math.round(Number(state?.wire) || 0));
  let touchdown;
  if (recoveryToken === "BARRIERENGAGEMENT") {
    touchdown = [touchdownGrade === "NONE" ? "not assessed" : touchdownGrade,
      "missed wires · retained in barrier"].join(" · ");
  } else if (recovery === "TRAP" || String(state?.arrest_phase || "").toUpperCase() === "STOPPED") {
    touchdown = [touchdownGrade === "NONE" ? "not assessed" : touchdownGrade,
      wire > 0 ? `wire ${wire}` : "wire caught"].join(" · ");
  } else if (state?.bolter === true || recovery === "BOLTER") {
    touchdown = [touchdownGrade === "NONE" ? "not assessed" : touchdownGrade,
      "no wire"].join(" · ");
  } else touchdown = touchdownGrade === "NONE" ? "not assessed" : touchdownGrade;
  return Object.freeze({
    passGrade: passGrade === "NONE" ? "NOT ASSESSED" : passGrade,
    phases,
    waveOff,
    passCorrection: passCorrection === "NONE" ? "none recorded" : passCorrection,
    touchdown,
    touchdownCorrection: touchdownCorrection === "NONE"
      ? "none recorded" : touchdownCorrection,
  });
}

function carrierQualificationPhysicalOutcome(state) {
  const recovery = String(state?.recovery || "").toUpperCase().replaceAll("_", "");
  const surface = String(state?.player_impact_surface || "").toUpperCase();
  if (recovery.replaceAll(" ", "") === "BARRIERENGAGEMENT") return "Barrier engagement";
  if (state?.bolter === true || recovery === "BOLTER") return "Bolter";
  if (recovery === "TRAP" || String(state?.arrest_phase || "").toUpperCase() === "STOPPED")
    return "Recovered";
  if (recovery === "INTHEWATER" || surface === "WATER") return "In the water";
  if (recovery === "RAMPSTRIKE") return "Ramp strike";
  if (surface === "CARRIER_STRUCTURE") return "Carrier structure impact";
  if (surface === "FLIGHT_DECK") return "Flight deck impact";
  if (surface === "SIMULATION_BOUNDARY") return "Simulation boundary";
  return "Attempt complete";
}

function isCarrierQualificationState(state) {
  return state?.carrier === true
    && [
      "mission.carrier-qualification.v1",
      "mission.korea.panther-sortie.v1",
      "mission.modern.f35c.carrier-conversion.public-data-surrogate.v1",
      "mission.top-gun.acm.f14a-vs-mig28.v1",
    ].includes(String(state?.mission_definition_id || "").toLowerCase());
}

function renderTopGunPresentationTheme(state = latestState) {
  const readyVisible = pauseReasons.has("ready");
  applyTopGunAnime1986(document.documentElement, topGunAnime1986ThemeActive({
    programNodeId: selectedProgramNodeId,
    presentationTheme: state?.presentation_theme,
    readyVisible,
  }));
}

function paintSortieGrade(state) {
  if (!sortieGrade) return;
  if (!state) {
    sortieGrade.hidden = true;
    return;
  }
  const board = sortieGradeBoard(state);
  sortieGrade.hidden = false;
  if (sortieGradeKills) sortieGradeKills.textContent = board.kills;
  if (sortieGradeAccuracy) sortieGradeAccuracy.textContent = board.accuracy;
  if (sortieGradeG) sortieGradeG.textContent = board.g;
  if (sortieGradeTime) sortieGradeTime.textContent = board.time;
}

function renderF22ResultInstrument(state, { finished, combatResult }) {
  // The arena lane keeps its own matchmaking-aware Fly control and card.
  const phase = combatResult ? "combat"
    : finished && !selectedPracticeExercise && !isMultiplayerLane() && isF22Sortie(state)
      ? "final" : null;
  if (!phase) {
    if (readyScreen.dataset.f22Result) delete readyScreen.dataset.f22Result;
    paintF22ResultInstrument(f22ResultRoot, null);
    return;
  }
  readyScreen.dataset.f22Result = phase;
  const result = phase === "final" ? sortieResultCopy(state) : null;
  const practiceExercise = phase === "final" ? readyPractice?.dataset.exercise || "" : "";
  paintF22ResultInstrument(f22ResultRoot, f22ResultInstrument(state, {
    phase,
    durationSeconds: attemptElapsedSeconds(state, attemptStartSimSeconds),
    correction: result?.safetyCorrection || result?.correction || "",
    practiceExercise,
    practiceLabel: practiceExercise ? readyPractice?.textContent || "Practice" : "",
    runKey: `${attemptStartSimSeconds ?? ""}:${state?.player_entity_id ?? ""}:${state?.sortie_seed ?? ""}`,
  }));
}

// Combat-result boundary. Once the kernel reports the finite F-22 fight complete with the pilot
// still flying (and its RTB latched), hold the splash in view briefly, then pause on the result.
// Recover resumes the SAME aircraft into the existing recovery; Again starts a new sortie.
const COMBAT_RESULT_HOLD_SECONDS = 2.0;
function observeCombatResultBoundary(state) {
  if (!state || selectedPracticeExercise || isMultiplayerLane() || !isF22Sortie(state)
      || state.session_phase !== "ACTIVE" || state.player_terminal_state !== "FLYING"
      || state.combat_complete !== true
      || state.player_rtb_active !== true) {
    if (state?.combat_complete !== true) combatCompleteSeenAt = null;
    return;
  }
  const key = String(state.player_entity_id || "");
  if (combatResultShownFor === key) return;
  const now = Number(state.simulation_time_s);
  if (!Number.isFinite(now)) return;
  if (combatCompleteSeenAt === null) combatCompleteSeenAt = now;
  if (now - combatCompleteSeenAt < COMBAT_RESULT_HOLD_SECONDS) return;
  combatResultShownFor = key;
  recorder.event("lifecycle", "combat_result", {
    engagements_won: Number(state.engagements_won) || 0,
    kills: Number(state.kill_count) || 0,
  });
}

function recoverFromCombatResult() {
  if (!pauseReasons.has("combat-result")
      || latestState?.player_terminal_state !== "FLYING") return false;
  recorder.event("lifecycle", "combat_result_recover", {});
  setPauseReason("combat-result", false);
  sceneCanvas.focus({ preventScroll: true });
  return true;
}

function againFromCombatResult() {
  if (!pauseReasons.has("combat-result")) return false;
  // Combat is recorded complete and recovery unattempted; it never claims a landing.
  finishLogbookAttempt(latestState, false, { combatResult: true });
  recorder.event("lifecycle", "combat_result_again", {});
  pauseReasons.delete("combat-result");
  if (!isMultiplayerLane()) {
    const nextNode = nextCampaignNode(campaignProfile, selectedProgramNodeId);
    if (nextNode) selectCampaignNode(nextNode.id, { focus: false });
  }
  return restartMissionNow();
}

function renderPauseUi(state = latestState) {
  const ready = pauseReasons.has("ready");
  const finished = pauseReasons.has("finished");
  const help = pauseReasons.has("help");
  const calibrating = pauseReasons.has("calibration");
  const terrainLoading = pauseReasons.has("terrain");
  const background = pauseReasons.has("background");
  const sessionPaused = pauseReasons.has("session");
  const settingsPaused = pauseReasons.has("settings");
  // The finite F-22 fight is over and the aircraft is still flying: an honest combat result
  // with Again / Recover before any recovery is required (loop audit #2).
  const combatResult = pauseReasons.has("combat-result");
  const richCasevacDebrief = finished && isCasevacState(state);
  // Mission authority owns the card identity. Settings, help, blur/background and a redundant
  // session hold may cover or inert this surface, but none of them may make staged valley
  // authority masquerade as the normal six-aircraft programme underneath.
  const firstRunReady = firstRunAutostartPending && ready && !finished;
  const showScreen = !help && !calibrating && !pauseReasons.has("notebook")
    && (ready || finished || combatResult || background || sessionPaused || settingsPaused);
  const brief = missionBrief();
  const handoff = combatHandoffPresentation(state);
  const endSortieAvailable = sessionPaused
    && pauseReasons.size === 1
    && state?.can_end_sortie === true;
  const handoffActionAvailable = sessionPaused
    && pauseReasons.size === 1
    && (handoff.available || endSortieAvailable);
  observeCasevacQuietCompletion(state);
  const wasScreenVisible = readyScreen.classList.contains("visible");
  const startWasDisabled = readyStart.disabled;

  const practiceReady = ready && !!selectedPracticeExercise;
  if (readyControls) readyControls.hidden = false;
  if (readyCorrection) readyCorrection.hidden = true;
  readyScreen.dataset.mode = (firstRunReady || practiceReady)
    ? "intro" : ready ? "program" : (finished || combatResult) ? "debrief" : "pause";
  document.querySelector("#ready-landing").disabled = !bridge || buildIdentityBlocksSortie();
  readyScreen.dataset.landing = String(selectedPracticeExercise === "shortfinal" && (practiceReady || finished));
  paintMissionStrip(readyMissionStrip, state, {
    // Keep session values prepared; data-mode owns whether the strip is displayed.
    mode: selectedPracticeExercise ? practiceExercise(selectedPracticeExercise)?.title : brief.title,
    startSeconds: attemptStartSimSeconds,
  });
  paintSortieGrade(finished && !selectedPracticeExercise ? state : null);
  readyScreen.dataset.richDebrief = String(richCasevacDebrief);
  const casevacReady = ready && selectedBeat === 13;
  readyScreen.dataset.casevacReady = String(casevacReady);
  const routeBlocked = ready && blockedProgramExperience !== null;
  readyScreen.dataset.routeBlocked = String(routeBlocked);
  if (readyRouteNotice) {
    readyRouteNotice.hidden = !routeBlocked;
    if (!routeBlocked && readyRouteNotice.dataset.noticeKey) {
      readyRouteNotice.replaceChildren();
      delete readyRouteNotice.dataset.noticeKey;
    } else if (routeBlocked) {
      const stateLabel = String(blockedProgramExperience.releaseState || "unavailable")
        .replaceAll("_", " ");
      const detailText = blockedProgramExperience.blocker
        || "This experience is not available in the production build.";
      const noticeKey = [blockedProgramExperience.id, stateLabel, detailText,
        window.location.href].join("|");
      // renderPauseUi runs every presented frame. Preserve the live region and its focused link
      // while the blocked route is unchanged instead of replacing interactive DOM at 60 Hz.
      if (readyRouteNotice.dataset.noticeKey !== noticeKey) {
        readyRouteNotice.dataset.noticeKey = noticeKey;
        readyRouteNotice.replaceChildren();
        const title = document.createElement("strong");
        title.textContent = `${blockedProgramExperience.title} is ${stateLabel}`;
        const detail = document.createElement("span");
        detail.textContent = detailText;
        const previewUrl = new URL(window.location.href);
        previewUrl.searchParams.set("preview", "1");
        const previewLink = document.createElement("a");
        previewLink.href = previewUrl;
        previewLink.textContent = "Open experimental preview";
        readyRouteNotice.append(title, detail, previewLink);
      }
    }
  }
  if (readySelector) readySelector.hidden = !ready || firstRunReady || practiceReady;
  if (readyDeckConfig && !ready) readyDeckConfig.hidden = true;
  if (readyCircuitsPreflight && !ready) readyCircuitsPreflight.hidden = true;
  if (ready) renderCampaignProgress();
  readyCasevacRouteBriefing.update({
    visible: casevacReady,
    routes: state?.casevac_routes,
  });
  if (readyMenuTitle) {
    readyMenuTitle.textContent = selectedPracticeExercise && finished ? "Practice result" : practiceReady ? "Practice one skill" : firstRunReady
      ? "Your first sortie" : ready
        ? "Pick an aircraft" : finished ? "Sortie debrief"
        : combatResult ? "Combat result" : "Flight paused";
  }
  if (readyMenuHelp) {
    readyMenuHelp.textContent = (practiceReady ? "One objective, then review and repeat." : firstRunReady
      ? "A short guided intercept before the full combat programme."
      : ready ? "Pick the aircraft you want to fly."
      : finished
        ? "Review the result, or go again."
        : "The deterministic flight clock is stopped and all controls are neutralised.");
  }

  const runPaused = pauseReasons.size > 0;
  document.documentElement.classList.toggle("run-paused", runPaused);
  // A paused flight clock with a running engine note is a bug you can hear. suspendFlightAudio has
  // existed the whole time and nothing ever called it, so the engine kept singing through every
  // pause, every ready screen and every debrief. It cuts the master before asking the browser to
  // suspend, so a rejected suspend cannot leave a ghost voice behind; the next armAudio on resume
  // brings it back.
  if (runPaused !== previousRunPausedForAudio) {
    previousRunPausedForAudio = runPaused;
    if (runPaused) suspendFlightAudio("run-paused");
    else activeView?.hud?.armAudio?.();
  }
  // aria-modal is a promise about the whole accessibility tree, not only the canvas. Keep every
  // flight status region and action console out of screen-reader and keyboard order while Ready,
  // pause, settings or debrief owns the surface, then restore each element's authored state.
  syncReadyModalOwnership(showScreen);
  if (!showScreen && wasScreenVisible && readyScreen.contains(document.activeElement)) {
    const focusOwner = calibrating
      ? tiltPrompt?.querySelector("button:not([disabled])")
      : sceneCanvas;
    focusOwner?.focus({ preventScroll: true });
  }
  readyScreen.classList.toggle("visible", showScreen);
  // The richer four-axis CASEVAC debrief is rendered above this generic finished card. Keep the
  // card as the visual backdrop, but expose only the topmost dialog to focus and assistive tech.
  readyScreen.inert = richCasevacDebrief || settingsPaused || !!pilotNotebook?.open;
  readyScreen.setAttribute(
    "aria-hidden",
    String(!showScreen || richCasevacDebrief || settingsPaused),
  );
  if (readySettings) readySettings.hidden = !showScreen;
  if (readyPractice) {
    const exerciseId = guidedLanding && (practiceReady || finished) ? "shortfinal"
      : finished && !selectedPracticeExercise
      ? sortieResultCopy(state)?.practiceExercise : "";
    readyPractice.dataset.exercise = exerciseId || "";
    readyPractice.querySelector(".shell-action-label").textContent = exerciseId === "shortfinal" ? "Fly manual"
      : exerciseId === "recovery" ? "Practise landing"
      : exerciseId === "gunnery" ? "Practise guns"
      : exerciseId === "valley" ? "Practise valley" : "Practice";
  }
  if (readyIntroReplay) {
    readyIntroReplay.hidden = !!selectedPracticeExercise || !(firstRunReady
      || (ready && selectedProgramNodeId === "first-merge"));
    readyIntroReplay.querySelector(".shell-action-label").textContent = firstRunReady
      ? "Choose another mission" : "Replay valley intro";
  }
  if (readyRestart) {
    readyRestart.hidden = finished && !!selectedPracticeExercise;
    // The primary finished action may advance the programme before it launches. This utility
    // repeats the sortie which just ended, so giving both controls the old "Fly again" label hid
    // a real navigation decision from the pilot.
    readyRestart.querySelector(".shell-action-label").textContent = readyScreen.dataset.mode === "pause"
      ? "Restart" : selectedPracticeExercise ? "Restart practice" : finished ? "Repeat sortie" : "Restart sortie";
  }
  if (readyReturn) {
    readyReturn.hidden = firstRunReady;
    readyReturn.querySelector(".shell-action-label").textContent = "Aircraft";
  }
  if (readyHandoff) {
    // Pause always exposes RTB; authority controls whether it can be used.
    readyHandoff.disabled = !handoffActionAvailable;
    readyHandoff.querySelector(".shell-action-label").textContent = endSortieAvailable ? "End" : "RTB";
    readyHandoff.title = endSortieAvailable
      ? "End sortie without landing"
      : "Call it a day and return to base";
  }

  if ((practiceReady || finished) && selectedPracticeExercise) {
    const exercise = practiceExercise(selectedPracticeExercise);
    const result = practiceResult(state);
    readyReplay.hidden = true;
    readyKicker.textContent = toyLine(`F-22 practice · ${exercise.limit}`);
    readyTitle.textContent = toyLine(finished ? result?.title || "Exercise ended" : exercise.title);
    readyBrief.textContent = toyLine(finished ? result?.brief || exercise.brief : exercise.brief);
    if (readySortieLabel) readySortieLabel.textContent = "Objective";
    if (readyConfigLabel) readyConfigLabel.textContent = finished ? "Evidence" : "Aircraft";
    readySortie.textContent = exercise.title;
    readyConfig.textContent = finished
      ? `${Math.round(attemptDurationSeconds(state) || 0)} seconds · ${Number(state?.sortie_hits) || 0} hits · ${Number(state?.sortie_rounds_fired) || 0} rounds`
      : "F-22A public-data surrogate · full flight and landing physics";
    const key = (action) => controlCodeLabel(playerSettings.bindings[action]);
    const practiceControls = mobileControls
      ? toyLine("Left stick power/yaw · right stick pitch/roll · GUNS fires · Pause opens controls")
      : `${key("pull")}/${key("push")} pitch · ${key("rollLeft")}/${key("rollRight")} roll · ${key("powerUp")}/${key("powerDown")} power · ${key("fire")} fire · ${key("gearToggle")} gear · H controls · Esc pause`;
    // The control legend is hidden on touch; the result correction is not a legend, so it has
    // its own always-visible row (loop audit #5).
    paintReadyControls(finished ? "" : toyLine(`${exercise.cue}\n${practiceControls}`));
    if (readyControls) readyControls.hidden = finished;
    if (readyCorrection && finished) {
      readyCorrection.textContent = toyLine(sortieResultCopy(state)?.safetyCorrection
        || result?.correction || exercise.correction);
      readyCorrection.hidden = !readyCorrection.textContent;
    }
    readyStartLabel.textContent = finished ? "Repeat practice" : "Start practice";
    paintReadyHint("Practice results are saved locally and do not count as a full sortie.");
    if (selectedPracticeExercise === "shortfinal" && !guidedLanding) {
      readyKicker.textContent = "F-22A   /   Manual landing";
      readyBrief.textContent = finished ? result.brief
        : "Keep the flight path on the runway aim point. Round out just above the runway, then hold idle to brake.";
      readySortieLabel.textContent = "Approach";
      readySortie.textContent = "2 NM   ·   3°   ·   Gear down";
      readyConfigLabel.textContent = finished ? "Run" : "Power";
      readyConfig.textContent = finished ? Math.round(state.practice_elapsed_s) + " s"
        : key("powerUp") + " / " + key("powerDown") + "   ·   RT / LT";
    }
    if (guidedLanding) {
      const result = landingGrade(state);
      const best = landingBest(finished ? result.score : null);
      readyKicker.textContent = "F-22A   /   Assisted landing" + (best ? "   ·   Best " + best : "");
      readyTitle.textContent = !finished ? "Landing challenge" : result.stopped
        ? "Full stop" + (result.score == null ? "" : "   ·   " + result.score + "/100") : "Incomplete landing";
      readyBrief.textContent = finished ? result.tip
        : "The instructor holds the approach and brakes after touchdown. Pull back once when FLARE appears.";
      readySortieLabel.textContent = finished ? "Touchdown" : "Approach";
      readySortie.textContent = finished ? result.facts || "No contact recorded" : "2 NM   ·   3°   ·   Gear down";
      readyConfigLabel.textContent = finished ? "Run" : "Flare";
      readyConfig.textContent = finished ? Math.round(state.practice_elapsed_s) + " s" : flareInput();
      readyStartLabel.textContent = finished ? "Try again" : "Start approach";
      if (readyControls) readyControls.hidden = true;
      if (readyCorrection) readyCorrection.hidden = true;
    }
    paintReadyStartKey(false);
  } else if (finished) {
    const result = sortieResultCopy(state);
    const casevac = isCasevacState(state);
    const casevacFacts = casevac ? casevacFinishedFacts(state) : null;
    const visualMergeEvidence = visualMergeDebriefPresentation(state);
    const carrierQualification = isCarrierQualificationState(state);
    const carrierFacts = carrierQualification
      ? carrierQualificationDebriefFacts(state) : null;
    const carrierHandoff = carrierQualification && result.handoff === true;
    // Top Gun already owns two explicit result axes: combat custody and physical carrier pass.
    // Do not let the generic visual-merge card relabel those axes as Outcome/Evidence or append a
    // third coaching paragraph after the combined carrier debrief.
    const visualMerge = carrierHandoff || result.f22Sortie ? null : visualMergeEvidence;
    const resultFacts = Array.isArray(result.facts)
      ? result.facts.filter((fact) => typeof fact === "string" && fact.trim())
      : [];
    const appendResultFacts = (...facts) => [...facts, ...resultFacts]
      .filter(Boolean).join(" · ");
    const singleCorrection = result.safetyCorrection
      || visualMerge?.correction
      || result.correction
      || "Review the final exchange.";
    const ledgerIsEconomicMission = state?.rapier_economy_active === true;
    const ledgerNet = Math.trunc(
      Number(state?.rapier_economy_sortie_net_credits) || 0,
    );
    const ledgerApplyKey = String(
      state?.rapier_economy_application_key || "",
    ).trim().toLowerCase();
    const ledgerHasStableKey = /^[a-f0-9]{64}$/.test(ledgerApplyKey);
    const ledgerAlreadyApplied = ledgerHasStableKey
      && campaignProfile.appliedRapierSortieKeys.includes(ledgerApplyKey);
    const ledgerBalanceBefore = ledgerAlreadyApplied
      ? Math.trunc(Number(campaignProfile.rapierBalanceCredits) || 0) - ledgerNet
      : Math.trunc(Number(campaignProfile.rapierBalanceCredits) || 0);
    const ledger = rapierEconomyPresentation(state, ledgerBalanceBefore);
    if (ledger && ledgerIsEconomicMission
      && ledgerHasStableKey && !ledgerAlreadyApplied) {
      const applied = applyRapierSortieCredits(
        campaignProfile,
        ledgerApplyKey,
        ledgerNet,
      );
      if (applied.applied) {
        campaignProfile = saveCampaignProfile(applied.profile);
      }
    }
    readyKicker.textContent = toyLine(casevac ? result.kicker : ledger?.kicker || result.kicker);
    readyTitle.textContent = toyLine(result.title);
    readyBrief.textContent = toyLine(ledger
      ? `${result.brief} ${ledger.clearanceText}.`
      : result.brief);
    if (readySortieLabel) {
      // Preserve the established carrier-debrief assignment contract, then apply the orthogonal
      // CASEVAC vocabulary. CASEVAC never inherits a combat-shaped generic "Sortie" label.
      readySortieLabel.textContent = carrierHandoff
        ? "Carrier recovery" : result.handoff
          ? "Recovery" : carrierQualification ? "Physical outcome" : "Sortie";
      if (casevac) readySortieLabel.textContent = "Disposition";
      if (visualMerge) readySortieLabel.textContent = "Outcome";
    }
    if (readyConfigLabel) {
      readyConfigLabel.textContent = carrierHandoff
        ? "Combat + full pass" : result.handoff
          ? "Combat custody" : carrierQualification
          ? "Full-pass assessment" : ledger ? "Allocation" : "Result";
      if (casevac) readyConfigLabel.textContent = "Independent assessment";
      if (visualMerge) readyConfigLabel.textContent = "Evidence";
    }
    readySortie.textContent = casevac
      ? `${brief.title} · ${casevacFacts.disposition}`
      : carrierQualification
        ? `${carrierQualificationPhysicalOutcome(state)}${Number(state?.wire) > 0 ? ` · wire ${Math.round(Number(state.wire))}` : ""}`
        : result.handoff
          ? `${brief.title} · ${String(result.handoffPhase || "handoff").replaceAll("_", " ").toLowerCase()}`
          : `${brief.title} · ${String(state?.sortie_outcome || "complete").toLowerCase()}`;
    readyConfig.textContent = carrierHandoff
      ? appendResultFacts(
        carrierFacts.passGrade,
        carrierFacts.waveOff,
      )
      : result.handoff
      ? resultFacts.join(" · ")
      : state?.maintenance_scenario === true
      ? resultFacts.join(" · ")
      : casevac
        ? casevacFacts.axes
      : state?.drone_raid_evaluation === true
        ? resultFacts.join(" · ")
        : visualMerge
          ? appendResultFacts(visualMerge.evidence)
          : carrierQualification
            ? appendResultFacts(carrierFacts.passGrade, carrierFacts.waveOff,
              carrierFacts.phases)
            : ledger
            ? appendResultFacts(ledger.netText, ledger.balanceText, ledger.clearanceText)
              : resultFacts.length > 0
                ? resultFacts.join(" · ")
                : `Airframe ${healthPercent(state?.player_health)}% · opponent ${healthPercent(state?.opponent_health)}%`;
    readyReplay.hidden = casevac || !incidentReplay?.clip;
    readyReplay.querySelector(".shell-action-label").textContent = "Replay";
    // No qualification, so the debrief offers the only two things that make sense: go again, or
    // pick the other aircraft.
    readyStartLabel.textContent = "Fly again";
    paintReadyControls(carrierHandoff
      ? `${result.reserveMarginLb === null
        ? "Recovery reserve result unavailable"
        : `${result.reserveMarginLb < 0 ? "Below" : "Above"} protected reserve by ${Math.round(Math.abs(result.reserveMarginLb))} LB`}
Full-pass primary · ${carrierFacts.passCorrection}
Touchdown assessment · ${carrierFacts.touchdown}
Touchdown primary · ${carrierFacts.touchdownCorrection}`
      : result.handoff
      ? singleCorrection
      : casevac
        ? `${casevacFacts.axes}\nPrimary correction · ${casevacFacts.correction}`
        : visualMerge
          ? singleCorrection
        : carrierQualification
          ? `Full-pass primary · ${carrierFacts.passCorrection}\nTouchdown assessment · ${carrierFacts.touchdown}\nTouchdown primary · ${carrierFacts.touchdownCorrection}`
          : ledger
            ? `${ledger.lines.map((line) => `${line.label} · ${line.creditsText}`).join("\n") || "No lines"}\n${ledger.clearanceText}`
            : singleCorrection);
    paintReadyHint(background
      ? "Return to the game to restage"
      : ledger?.clearance === "GROUNDED"
        ? (mobileControls ? "Tap Fly again" : "[return] fly again")
        : "");
    paintReadyStartKey(false);
  } else if (firstRunReady) {
    const fireBinding = controlCodeLabel(playerSettings.bindings.fire);
    const rtbBinding = controlCodeLabel(playerSettings.bindings.knockItOff);
    if (readySortieLabel) readySortieLabel.textContent = "Finish";
    if (readyConfigLabel) readyConfigLabel.textContent = "Fire";
    readyReplay.hidden = true;
    readyKicker.textContent = "Kestrel Gorge · F-22A";
    readyTitle.textContent = "Fly the valley";
    readyBrief.textContent = toyLine("Follow the valley north. Weapons unlock at the exit: launch your two missiles, then track the aircraft ahead and hit it with the gun.");
    readySortie.textContent = "Return to the runway, land and stop.";
    readyConfig.textContent = toyLine(mobileControls
      ? "FOX 2 launches two missiles, one at a time, then becomes GUNS."
      : `${fireBinding} launches two missiles, one at a time, then fires guns.`);
    paintReadyControls(mobileControls
      ? "LEFT STICK throttle/yaw · RIGHT STICK pitch/roll"
      : `ARROWS fly · W/S power · ${rtbBinding} return to base · H controls`);
    readyStartLabel.textContent = "Fly the valley";
    paintReadyHint(background
      ? "Return to the game"
      : mobileControls ? "Tap Fly the valley" : "[return] fly");
    paintReadyStartKey(!background && !mobileControls);
  } else if (ready) {
    if (readySortieLabel) readySortieLabel.textContent = "Sortie";
    if (readyConfigLabel) readyConfigLabel.textContent = "Configuration";
    readyReplay.hidden = true;
    readyKicker.textContent = toyLine(brief.kicker);
    readyTitle.textContent = toyLine(brief.title);
    readyBrief.textContent = toyLine(brief.brief);
    readySortie.textContent = brief.sortie;
    readyConfig.textContent = toyLine(isTopGunProgram()
      ? `${topGunSeatLabel()} · M61 + AIM-9 · anime-1986 presentation`
      : selectedBeat === 5
      ? "F-35C reduced-order public-data surrogate · recovery only · angled deck"
      : selectedBeat === 6
        ? "Maintenance profile · axial deck"
        : brief.configuration || "Guns hot · air start");
    if (readyControls) {
      const keyboardControls = brief.controls
        || "Arrows fly · W/S power · F guns · V padlock · Tab target\nH opens controls · R restarts";
      const casevacReady = selectedBeat === 13 || isCasevacState(state);
      paintReadyControls(toyLine(mobileControls
        ? casevacReady
          ? "LEFT STICK forward/reverse/translate · RIGHT STICK yaw · VERT climb/descend · ABORT requests return\nMedevac has no target, padlock, or gun controls"
          : "LEFT STICK throttle/yaw · RIGHT STICK pitch/roll · TARGET changes contact · PADLOCK tracks · FIRE shoots\nController: LS fly · RS look · A guns · RT/LT throttle · B padlock"
        : casevacReady
          ? keyboardControls
          : `${keyboardControls}\nController: LS fly · RS look · A guns · RT/LT throttle · B padlock`));
    }
    const exploreBase = selectedProgramNodeId === "area-51";
    readyStartLabel.textContent = exploreBase ? "Explore" : `Fly ${brief.title}`;
    paintReadyHint(background
      ? "Return to the game"
      : exploreBase ? (mobileControls ? "Tap Explore" : "[return] explore")
        : mobileControls ? "Tap Fly" : "[return] fly");
    paintReadyStartKey(!background && !mobileControls && showScreen && ready);
  } else {
    // A pause screen has one job: get you back in the aeroplane. Everything that once sat here --
    // a kicker, a sentence about the deterministic clock, a two-cell sortie/status table, a
    // keyboard legend, and a hint repeating the button directly above it -- was text the pilot
    // already knew, in front of the sky they were looking at. The buttons say it all.
    readyReplay.hidden = true;
    readyKicker.textContent = "";
    readyTitle.textContent = "";
    readyBrief.textContent = "";
    readySortie.textContent = "";
    readyConfig.textContent = "";
    if (readySortieLabel) readySortieLabel.textContent = "";
    if (readyConfigLabel) readyConfigLabel.textContent = "";
    paintReadyControls("");
    readyStartLabel.textContent = "Resume";
    paintReadyHint("");
    paintReadyStartKey(false);
  }

  renderBuildIdentity();
  // Force a fresh build check the moment the MENU appears, so a deploy that landed while the pilot
  // was flying is noticed as soon as they are back at a safe point rather than up to a minute
  // later on the revalidate timer.
  if (showScreen && ready && !wasScreenVisible) void resolveBuildIdentity({ force: true });
  if (buildIdentity.stale) {
    // A newer build is live. At the menu it is safe to take it AUTOMATICALLY -- no sortie is in
    // progress -- instead of hoping the pilot notices a hint and taps reload. reloadCurrentBuild
    // drops the service worker and its caches and hard-navigates, so this actually gets the new
    // code (a plain reload keeps serving the cache-pinned shell). Guarded to fire once; the fresh
    // page is not stale so it cannot loop. NEVER mid-flight or paused -- that would bin the sortie.
    if (ready && !autoReloadArmed && !reportUi.active) {
      autoReloadArmed = true;
      paintReadyHint("Updating to the latest build…");
      setTimeout(() => {
        if (reportUi.active) { autoReloadArmed = false; return; }
        void reloadCurrentBuild();
      }, 1200);
    } else {
      paintReadyHint("Older or mixed build detected · reload the current release");
    }
  } else if (terrainLoading && ready) {
    paintReadyHint(terrainLaunchWarmupStatus
      || "Loading nearby terrain and low-level scenery…");
  }

  // Ready cannot be dismissed while another safety interlock is still active. The relevant
  // prompt (controls or tilt calibration) owns the screen until its own reason clears.
  const blockers = [...pauseReasons].filter((reason) =>
    reason !== "ready" && reason !== "finished"
      && reason !== "background" && reason !== "session");
  const comingSoon = ready && experienceComingSoon(selectedProgramNodeId);
  const arenaAwaitingMatch = (ready || finished)
    && isMultiplayerLane() && !arenaMatchReady();
  const arenaRequestBusy = arenaMatchState === "matching"
    || arenaMatchState === "completing";
  readyStart.disabled = buildIdentityBlocksSortie()
    || routeBlocked || comingSoon || blockers.length > 0
    || ((ready || finished) && background)
    || (arenaAwaitingMatch && arenaRequestBusy);
  if (routeBlocked) readyStartLabel.textContent = "Unavailable in this build";
  else if (comingSoon) readyStartLabel.textContent = "Coming soon";
  else if (arenaAwaitingMatch) {
    readyStartLabel.textContent = arenaMatchState === "unavailable"
      ? "Retry matchmaking"
      : arenaMatchState === "completing"
        ? "Recording result…"
        : arenaMatchState === "matching"
          ? "Finding opponent…"
          : finished ? "Find opponent & fly again" : "Find opponent & fly";
  }

  renderF22ResultInstrument(state, { finished, combatResult });

  if (showScreen && !settingsPaused && !reportUi.active && !wasScreenVisible) queueMicrotask(focusReadyScreen);
  else if (showScreen && !settingsPaused && !reportUi.active && startWasDisabled && !readyStart.disabled)
    queueMicrotask(focusReadyScreen);
  else if (showScreen && !settingsPaused && !reportUi.active && !readyScreen.contains(document.activeElement))
    queueMicrotask(focusReadyScreen);
  renderTopGunPresentationTheme(state);
}

function applyBridgePause() {
  const shouldPause = pauseReasons.size > 0;
  if (!bridge || bridgePauseApplied === shouldPause) return;
  bridge.SetPaused(shouldPause);
  bridgePauseApplied = shouldPause;
}

function setPauseReason(reason, active) {
  const wasPaused = pauseReasons.size > 0;
  if (active) pauseReasons.add(reason);
  else pauseReasons.delete(reason);
  const paused = pauseReasons.size > 0;
  if (active) clearFlightInput(`pause:${reason}`);
  applyBridgePause();
  renderPauseUi();
  if (wasPaused && !paused) resetFrameClock();
  queueMicrotask(tryAutoLaunch);
}

function refreshStagedMissionSnapshot() {
  if (!bridge || !snapshotSource) return latestState;
  // StartBeat/RestartSortie mutate authority synchronously, but the browser reads the persistent
  // hot buffer. Refill it at that same lifecycle edge, then consume its cold-version change now,
  // so Ready UI and launch warmup can never observe the mission staged immediately before it.
  bridge.RefreshHotFrame();
  latestState = snapshotSource.frame(performance.now());
  return latestState;
}

function enterReady({
  resetBridge = true,
  focus = true,
  forceFirstRunValley = false,
} = {}) {
  const preserveCalibration = pauseReasons.has("calibration");
  const preserveBackground = pauseReasons.has("background");
  if (resetBridge) { finishLogbookAttempt(latestState, true); recorder.endSortie("restaged", latestState); }
  resetMissionPresentation();
  pauseReasons.clear();
  pauseReasons.add("ready");
  if (preserveCalibration) pauseReasons.add("calibration");
  if (preserveBackground) pauseReasons.add("background");
  if (resetBridge && bridge) {
    if ([5, 6].includes(selectedBeat)
      && bridge.GetDeckConfiguration() !== selectedDeckConfiguration) {
      bridge.SetDeckConfiguration(selectedDeckConfiguration);
    }
    const topGunAllowed = isTopGunProgram()
      && experienceAccess(TOP_GUN_PROGRAM_ID, window.location).allowed;
    if (selectedPracticeExercise) {
      const exercise = practiceExercise(selectedPracticeExercise);
      if (!bridge.StartPractice(exercise.code)) throw new Error("Practice staging failed");
      if (guidedLanding && !bridge.EnableLandingLesson()) throw new Error("Landing lesson unavailable");
      stagedMissionAuthority = Object.freeze({ kind: MISSION_AUTHORITY_KIND.PRACTICE, exercise: exercise.id });
      firstRunAutostartPending = false;
      autoLaunchPending = false;
    } else if (topGunAllowed && stageTopGunOnBridge()) {
      recorder.event("lifecycle", "sortie_staged", {
        program: TOP_GUN_PROGRAM_ID,
        top_gun_seat: topGunSeatLabel(selectedTopGunSeat),
      });
    } else if (forceFirstRunValley || shouldStageFirstRunValley()) {
      if (routeRestoresDirector({ valley: true })) armDirectorRestore();
      bridge.StartFirstRunValley();
      stagedMissionAuthority = firstRunValleyMissionAuthority();
      firstRunAutostartPending = true;
      autoLaunchPending = false;
      recorder.event("lifecycle", "sortie_staged", {
        program: selectedProgramNodeId,
        first_run_valley: true,
      });
    } else {
      firstRunAutostartPending = false;
      // Respawning into the SAME gauntlet keeps the fight director's pacing memory: a pilot who
      // fought their way up to Ace and died must not be sent back to the Novice warm-up. StartBeat
      // resets that memory (correct when picking a mission), so prefer RestartSortie when the staged
      // mission is unchanged and fall back only when it actually differs.
      const desiredAuthority = selectedProductionMissionAuthority();
      const sameSortie = sameMissionAuthority(stagedMissionAuthority, desiredAuthority)
        && bridge.RestartSortie?.(selectedBeat);
      if (!sameSortie) {
        // StartBeat resets the director, then applies an armed blob before the opening spawn.
        // Only the F-22 ramp reads that blob. Other beats keep their authored opening.
        if (routeRestoresDirector({ programId: selectedProgramNodeId })) armDirectorRestore();
        bridge.StartBeat(selectedBeat);
      }
      stagedMissionAuthority = desiredAuthority;
      recorder.event("lifecycle", "sortie_staged", {
        mission: selectedBeat,
        deck_configuration: selectedDeckConfiguration === 1 ? "ANGLED" : "AXIAL",
      });
    }
    applyMultiplayerWorldOrigin(multiplayer?.diagnostics?.(), {
      authorityRestaged: true,
    });
    refreshStagedMissionSnapshot();
    syncArenaClientForLane();
    if (arenaClient) void ensureArenaMatch(bridge);
    stagedArenaLane = isMultiplayerLane();
  }
  if ([5, 6].includes(selectedBeat)) activeView?.clearRemotePlayers();
  bridgePauseApplied = true; // StartBeat is an authoritative transition to Ready.
  renderPauseUi();
  resetFrameClock();
  if (focus) queueMicrotask(focusReadyScreen);
  return latestState;
}

function selectCampaignNode(nodeId, { focus = true } = {}) {
  guidedLanding = false;
  selectedPracticeExercise = null;
  const standalone = experienceById(nodeId);
  if (standalone?.id === TOP_GUN_PROGRAM_ID) {
    if (!experienceAccess(standalone.id, window.location).allowed) return false;
    dismissFirstRunValleyAutostart();
    const previous = selectedProgramNodeId;
    blockedProgramExperience = null;
    selectedProgramNodeId = standalone.id;
    syncArenaClientForLane();
    const missionUrl = new URL(window.location.href);
    missionUrl.searchParams.delete("mission");
    missionUrl.searchParams.set("program", selectedProgramNodeId);
    window.history.replaceState(window.history.state, "", missionUrl);
    recorder.event("ui", "program_node_previewed", {
      node: selectedProgramNodeId,
      mission: null,
      top_gun_seat: topGunSeatLabel(selectedTopGunSeat),
      previous_node: previous,
    });
    autoLaunchPending = false;
    const authorityChanged = !sameMissionAuthority(
      stagedMissionAuthority,
      topGunMissionAuthority(selectedTopGunSeat),
    )
      || !isTopGunBeatStaged();
    if (bridge && pauseReasons.has("ready") && authorityChanged) {
      enterReady({ resetBridge: true, focus: false });
    } else {
      renderPauseUi();
    }
    if (focus) queueMicrotask(focusReadyScreen);
    return true;
  }
  if (standalone?.mission == null) {
    if (!standalone || !experienceAccess(standalone.id, window.location).allowed) return false;
    dismissFirstRunValleyAutostart();
    const previous = selectedProgramNodeId;
    blockedProgramExperience = null;
    selectedProgramNodeId = standalone.id;
    syncArenaClientForLane();
    const missionUrl = new URL(window.location.href);
    missionUrl.searchParams.delete("mission");
    missionUrl.searchParams.set("program", selectedProgramNodeId);
    window.history.replaceState(window.history.state, "", missionUrl);
    recorder.event("ui", "program_node_previewed", {
      node: selectedProgramNodeId,
      mission: null,
      route: standalone.route,
      previous_node: previous,
    });
    autoLaunchPending = false;
    // A dedicated route still navigates on Fly, but it may not leave Top Gun authority resident
    // behind its Ready card. Re-stage the last production shell beat before showing the route.
    if (bridge && pauseReasons.has("ready")
      && stagedMissionAuthority?.kind === MISSION_AUTHORITY_KIND.TOP_GUN) {
      enterReady({ resetBridge: true, focus: false });
    } else {
      renderPauseUi();
    }
    if (focus) queueMicrotask(focusReadyScreen);
    return true;
  }
  const node = campaignNode(nodeId);
  if (!node || !experienceAccess(node.id, window.location).allowed) return false;
  dismissFirstRunValleyAutostart();
  const previous = selectedProgramNodeId;
  blockedProgramExperience = null;
  selectedProgramNodeId = node.id;
  syncArenaClientForLane();
  selectedBeat = node.mission;
  selectedDeckConfiguration = selectedBeat === 5 ? 1 : selectedDeckConfiguration;
  const missionUrl = new URL(window.location.href);
  missionUrl.searchParams.delete("mission");
  missionUrl.searchParams.set("program", selectedProgramNodeId);
  window.history.replaceState(window.history.state, "", missionUrl);
  recorder.event("ui", "program_node_previewed", {
    node: selectedProgramNodeId,
    mission: selectedBeat,
    previous_node: previous,
  });
  // A catalogue click is an explicit choice, never consent to depart. Stage that choice while the
  // Ready interlock remains held so its authored route, terrain and vehicle facts are already the
  // ones on screen before the commander presses Fly.
  autoLaunchPending = false;
  const authorityChanged = stagedArenaLane !== isMultiplayerLane()
    || !sameMissionAuthority(
      stagedMissionAuthority,
      selectedProductionMissionAuthority(),
    );
  if (bridge && pauseReasons.has("ready") && authorityChanged) {
    enterReady({ resetBridge: true, focus: false });
  } else {
    if (bridge && isMultiplayerLane()) void ensureArenaMatch(bridge);
    renderPauseUi();
  }
  if (focus) queueMicrotask(focusReadyScreen);
  return true;
}

function launchMission(index = selectedBeat) {
  if (blockedProgramExperience
    || !experienceAccess(selectedProgramNodeId, window.location).allowed) return false;
  if (selectedPracticeExercise) {
    const staged = !pauseReasons.has("ready") || stagedMissionAuthority?.kind !== MISSION_AUTHORITY_KIND.PRACTICE
      ? enterReady({ resetBridge: true, focus: false }) : refreshStagedMissionSnapshot();
    if (prepareMissionTerrain(index, staged)) { autoLaunchPending = true; return false; }
    return beginFlight();
  }
  const standalone = experienceById(selectedProgramNodeId);
  if (experienceComingSoon(selectedProgramNodeId)) return false;
  if (!arenaMatchReady()) {
    if (!arenaMatchPromise && !arenaCompletionPromise && bridge) {
      void ensureArenaMatch(bridge).then((match) => {
        if (match && isMultiplayerLane()
          && (pauseReasons.has("ready") || pauseReasons.has("finished"))) {
          launchMission(selectedBeat);
        }
      });
    }
    return false;
  }
  if (standalone?.mission == null && standalone.route) {
    window.location.assign(standaloneNavigationHref(standalone.route, window.location));
    return true;
  }
  if (isTopGunProgram()) {
    const authorityChanged = !sameMissionAuthority(
      stagedMissionAuthority,
      topGunMissionAuthority(selectedTopGunSeat),
    );
    let stagedState;
    if (!pauseReasons.has("ready") || authorityChanged || !isTopGunBeatStaged()) {
      stagedState = enterReady({ resetBridge: true, focus: false });
    } else {
      stagedState = refreshStagedMissionSnapshot();
    }
    if (prepareMissionTerrain(TOP_GUN_PROGRAM_ID, stagedState)) {
      autoLaunchPending = true;
      return false;
    }
    return beginFlight();
  }
  if (stagedMissionAuthority?.kind === MISSION_AUTHORITY_KIND.FIRST_RUN_VALLEY
      || firstRunAutostartPending) {
    let firstRunState;
    if (!pauseReasons.has("ready")
        || stagedMissionAuthority?.kind !== MISSION_AUTHORITY_KIND.FIRST_RUN_VALLEY) {
      firstRunState = enterReady({ resetBridge: true, focus: false });
    } else {
      firstRunState = refreshStagedMissionSnapshot();
    }
    if (prepareMissionTerrain(index, firstRunState)) {
      autoLaunchPending = true;
      return false;
    }
    return beginFlight();
  }
  if (Number(index) !== selectedBeat) return false;
  const authorityChanged = !sameMissionAuthority(
    stagedMissionAuthority,
    selectedProductionMissionAuthority(),
  );
  let stagedState;
  if (!pauseReasons.has("ready") || authorityChanged) {
    stagedState = enterReady({ resetBridge: true, focus: false });
  } else {
    // Even the already-selected path refreshes synchronously: launch may be invoked before the
    // next animation frame after a host-side lifecycle edge.
    stagedState = refreshStagedMissionSnapshot();
  }
  if (prepareMissionTerrain(index, stagedState)) {
    autoLaunchPending = true;
    return false;
  }
  return beginFlight();
}

function restartMission() {
  enterReady();
}

// Called only from real pilot gestures (Ready click, fly-again, Enter). Keep audio priming outside
// launchMission so a delayed terrain retry cannot pretend it still owns the original activation.
function primeSelectedMissionAudio() {
  activeView?.hud.armAudio();
  if (selectedBeat === 13) primeCasevacAudio();
}

function restartMissionNow() {
  enterReady();
  return launchMission(selectedBeat);
}

function repeatSelectedSortieNow() {
  const forceFirstRunValley = shouldRestageFirstRunValley({
    repeatRequested: true,
    stagedAuthority: stagedMissionAuthority,
  });
  enterReady({ forceFirstRunValley });
  return launchMission(selectedBeat);
}

function returnToCatalogue() {
  guidedLanding = false;
  selectedPracticeExercise = null;
  dismissFirstRunValleyAutostart();
  enterReady();
  return true;
}

function tryAutoLaunch() {
  if (blockedProgramExperience
    || !experienceAccess(selectedProgramNodeId, window.location).allowed
    || !arenaMatchReady()
    || !autoLaunchPending || !bridge || !pauseReasons.has("ready")
    || buildIdentityBlocksSortie()) return false;
  const blockers = [...pauseReasons].filter((reason) => reason !== "ready");
  if (blockers.length) return false;
  autoLaunchPending = false;
  return launchMission(selectedBeat);
}

function terrainWarmupKey(state) {
  if (state?.terrain_present !== true || !state?.terrain_profile_id) return null;
  const eastM = Number(state.terrain_placement_east_m) || 0;
  const northM = Number(state.terrain_placement_north_m) || 0;
  return [
    state.terrain_profile_id,
    eastM.toFixed(1),
    northM.toFixed(1),
    state.terrain_micro_required === true ? "micro" : "macro",
    normalizedContractText(state.mission_feature_pack_id) || "no-feature-pack",
    normalizedSha256(state.mission_feature_pack_sha256) || "no-feature-pack-sha256",
  ].join(":");
}

function selectedTerrainMissionSelector() {
  return isTopGunProgram() ? TOP_GUN_PROGRAM_ID : selectedBeat;
}

function terrainWarmupDeadlineMs(attempt, requiredFeaturePack) {
  // A single 15 s wall-clock budget confused "slow" with "broken" on mobile and in CI. Each
  // retry gets a larger bounded window, while a genuinely hung request still has an owner and a
  // cancellation path. Required low-level packs start with more room because they include the
  // verified feature-pack fetch, scenery instances, and shader compilation.
  const baseMs = requiredFeaturePack ? (mobileControls ? 45_000 : 30_000) : 20_000;
  return Math.min(90_000, Math.round(baseMs * (1.5 ** Math.max(0, attempt - 1))));
}

function terrainWarmupRetryDelayMs(attempt) {
  // FlightView retains a failed fetch for 15 s, so retrying sooner only rediscovers that backoff.
  // Exponential delay prevents a real outage from becoming a tight request loop.
  return Math.min(60_000, 15_000 * (2 ** Math.max(0, attempt - 1)));
}

function cancelTerrainLaunchWarmup() {
  const owner = terrainLaunchWarmupOwner;
  const hadRetry = terrainLaunchWarmupRetryTimer !== 0;
  if (terrainLaunchWarmupRetryTimer) {
    window.clearTimeout(terrainLaunchWarmupRetryTimer);
    terrainLaunchWarmupRetryTimer = 0;
  }
  terrainLaunchWarmupRetryAtMs = 0;
  terrainLaunchWarmupStatus = "";
  if (!owner) {
    pauseReasons.delete("terrain");
    return hadRetry;
  }
  terrainLaunchWarmupGeneration += 1;
  terrainLaunchWarmupOwner = null;
  terrainLaunchWarmupPromise = null;
  autoLaunchPending = false;
  if (owner.deadlineTimer) window.clearTimeout(owner.deadlineTimer);
  owner.cancel?.();
  owner.view?.cancelTerrainPresentationRequest?.(
    owner.terrainKey,
    { markFailed: false },
  );
  pauseReasons.delete("terrain");
  return true;
}

function terrainDiagnosticsCoverStagedAircraft(terrain, state) {
  if (terrain?.terrainId !== state?.terrain_profile_id) return false;
  const expectedEastM = Number(state?.terrain_placement_east_m) || 0;
  const expectedNorthM = Number(state?.terrain_placement_north_m) || 0;
  if (Number.isFinite(Number(terrain?.placementEastM))
      && Math.abs(Number(terrain.placementEastM) - expectedEastM) > 0.5) return false;
  if (Number.isFinite(Number(terrain?.placementNorthM))
      && Math.abs(Number(terrain.placementNorthM) - expectedNorthM) > 0.5) return false;
  const residentChunks = Number.isFinite(Number(terrain?.localResidentChunks))
    ? Number(terrain.localResidentChunks) : Number(terrain?.residentChunks);
  if (residentChunks <= 0) return false;
  if (state?.mission_feature_pack_required === true) {
    const featurePackRequest = missionFeaturePackRequest(state);
    if (!featurePackRequest.supported
        || !SHA256_HEX_PATTERN.test(featurePackRequest.sha256)
        || terrain?.missionFeaturePackId !== featurePackRequest.featurePackId
        || normalizedSha256(terrain?.missionFeaturePackSha256) !== featurePackRequest.sha256) {
      return false;
    }
  }
  if (state?.terrain_micro_required !== true) return true;
  const sceneryChunks = Number.isFinite(Number(terrain?.localSceneryChunks))
    ? Number(terrain.localSceneryChunks) : Number(terrain?.sceneryChunks);
  return terrain?.sceneryEra === state?.terrain_scenery_profile
    && terrain?.ambientSceneryEnabled !== false
    && sceneryChunks > 0;
}

function missionTerrainReady(state) {
  if (state?.terrain_present !== true) return true;
  const terrain = activeView?.presentationDiagnostics?.().terrain;
  return terrainDiagnosticsCoverStagedAircraft(terrain, state);
}

async function warmTerrainAroundReadyAircraft(terrain, state, view) {
  if (!terrain) return false;
  await terrain.ready;
  // The paused render loop positions the camera from the staged aircraft and requests its near
  // LODs. Give it two frames to enqueue that work, then wait for both geometry and instanced
  // scenery to settle before releasing the deterministic flight clock.
  await new Promise((resolve) =>
    requestAnimationFrame(() => requestAnimationFrame(resolve)));
  await terrain.whenIdle?.();
  // Compile the now-resident terrain, scenery and required mission pack while Ready still owns
  // the pause. Shader/link and driver allocation stalls must not become the first controllable
  // frames of a 60 fps sortie.
  if (typeof view?.renderer?.compileAsync === "function") {
    await view.renderer.compileAsync(view.scene, view.camera);
  } else {
    view?.renderer?.compile?.(view.scene, view.camera);
  }
  await new Promise((resolve) =>
    requestAnimationFrame(() => requestAnimationFrame(resolve)));
  const diagnostics = terrain.diagnostics?.();
  if (!terrainDiagnosticsCoverStagedAircraft(diagnostics, state)) return false;
  view?.applyTerrainFlightPolicy?.();
  return true;
}

function prepareMissionTerrain(index, stagedState) {
  const terrainKey = stagedState?.terrain_present === true
    ? `${stagedState?.terrain_profile_id}|${missionFeaturePackCacheIdentity(stagedState)}`
    : null;
  const warmupKey = terrainWarmupKey(stagedState);
  const missionSelector = terrainLaunchMissionSelector(index);
  const missionIdentity = terrainLaunchMissionIdentity(index, stagedState);
  const requiredFeaturePack = stagedState?.mission_feature_pack_required === true;
  activeView?.configureTerrainMission?.(stagedState);
  if (!terrainKey || missionTerrainReady(stagedState)) {
    if (terrainLaunchWarmupRetryTimer) {
      window.clearTimeout(terrainLaunchWarmupRetryTimer);
      terrainLaunchWarmupRetryTimer = 0;
    }
    terrainLaunchWarmupFailedKey = null;
    terrainLaunchWarmupAttempt = 0;
    terrainLaunchWarmupRetryAtMs = 0;
    terrainLaunchWarmupStatus = "";
    activeView?.applyTerrainFlightPolicy?.();
    return false;
  }
  if (terrainLaunchWarmupFailedKey === warmupKey) {
    if (!requiredFeaturePack) return false;
    const retryRemainingMs = terrainLaunchWarmupRetryAtMs - performance.now();
    if (retryRemainingMs <= 0) {
      terrainLaunchWarmupFailedKey = null;
      terrainLaunchWarmupRetryAtMs = 0;
    } else {
      terrainLaunchWarmupStatus =
        "Required scenery unavailable · automatic retry scheduled";
      setPauseReason("terrain", true);
      if (viewStatus) viewStatus.textContent = terrainLaunchWarmupStatus;
      return true;
    }
  }
  if (terrainLaunchWarmupFailedKey && terrainLaunchWarmupFailedKey !== warmupKey) {
    terrainLaunchWarmupFailedKey = null;
    terrainLaunchWarmupAttempt = 0;
    terrainLaunchWarmupRetryAtMs = 0;
  }
  if (terrainLaunchWarmupPromise) return true;
  if (!activeView || !stagedState) return false;

  terrainLaunchWarmupAttempt += 1;
  const attempt = terrainLaunchWarmupAttempt;
  const deadlineMs = terrainWarmupDeadlineMs(attempt, requiredFeaturePack);
  terrainLaunchWarmupStatus = attempt === 1
    ? "Loading nearby terrain and low-level scenery…"
    : `Retrying terrain and scenery · attempt ${attempt}`;
  setPauseReason("terrain", true);
  if (viewStatus) viewStatus.textContent = terrainLaunchWarmupStatus;

  const warmupView = activeView;
  const owner = {
    generation: ++terrainLaunchWarmupGeneration,
    missionSelector,
    missionIdentity,
    terrainKey,
    warmupKey,
    view: warmupView,
    cancel: null,
    deadlineTimer: 0,
  };
  terrainLaunchWarmupOwner = owner;
  const work = Promise.resolve(warmupView.ensureTerrainPresentation(stagedState))
    .then((terrain) => warmTerrainAroundReadyAircraft(terrain, stagedState, warmupView))
    .catch((error) => {
      // A silent false here interlocks the sortie with no forensic trail — the one wedge
      // class we could not diagnose in the field (2026-07-29). Failures must speak.
      console.error("terrain launch warmup failed", error);
      return false;
    });
  const deadline = new Promise((resolve) => {
    owner.deadlineTimer = window.setTimeout(() => {
      warmupView.cancelTerrainPresentationRequest(terrainKey);
      resolve(false);
    }, deadlineMs);
  });
  const cancelled = new Promise((resolve) => {
    owner.cancel = () => resolve(false);
  });
  let warmupReady = false;
  let retryDelayMs = 0;
  const promise = Promise.race([work, deadline, cancelled]).then((ready) => {
    warmupReady = ready;
    if (terrainLaunchWarmupOwner !== owner) return false;
    if (!ready) {
      terrainLaunchWarmupFailedKey = warmupKey;
      retryDelayMs = requiredFeaturePack ? terrainWarmupRetryDelayMs(attempt) : 0;
      terrainLaunchWarmupRetryAtMs = retryDelayMs > 0
        ? performance.now() + retryDelayMs : 0;
      terrainLaunchWarmupStatus = requiredFeaturePack
        ? "Required scenery unavailable · automatic retry scheduled"
        : "Detailed terrain unavailable · presentation fallback active";
      if (viewStatus) viewStatus.textContent = terrainLaunchWarmupStatus;
    } else {
      terrainLaunchWarmupFailedKey = null;
      terrainLaunchWarmupAttempt = 0;
      terrainLaunchWarmupRetryAtMs = 0;
      terrainLaunchWarmupStatus = "";
    }
    return ready;
  }).finally(() => {
    if (owner.deadlineTimer) window.clearTimeout(owner.deadlineTimer);
    if (terrainLaunchWarmupOwner !== owner) return;
    const ownsCurrentMission = terrainLaunchOwnerMatches(
      owner,
      selectedTerrainMissionSelector(),
      latestState,
    );
    terrainLaunchWarmupOwner = null;
    terrainLaunchWarmupPromise = null;
    if (ownsCurrentMission) {
      setPauseReason("terrain", requiredFeaturePack && !warmupReady);
      if (requiredFeaturePack && !warmupReady && retryDelayMs > 0) {
        if (terrainLaunchWarmupRetryTimer)
          window.clearTimeout(terrainLaunchWarmupRetryTimer);
        terrainLaunchWarmupRetryTimer = window.setTimeout(() => {
          terrainLaunchWarmupRetryTimer = 0;
          const stillOwnsMission = terrainLaunchOwnerMatches(
            owner,
            selectedTerrainMissionSelector(),
            latestState,
          ) && pauseReasons.has("ready");
          if (!stillOwnsMission) {
            terrainLaunchWarmupStatus = "";
            terrainLaunchWarmupRetryAtMs = 0;
            terrainLaunchWarmupFailedKey = null;
            autoLaunchPending = false;
            pauseReasons.delete("terrain");
            applyBridgePause();
            renderPauseUi();
            return;
          }
          terrainLaunchWarmupFailedKey = null;
          terrainLaunchWarmupRetryAtMs = 0;
          terrainLaunchWarmupStatus = `Retrying terrain and scenery · attempt ${attempt + 1}`;
          pauseReasons.delete("terrain");
          applyBridgePause();
          renderPauseUi();
          queueMicrotask(tryAutoLaunch);
        }, retryDelayMs);
      }
    } else {
      terrainLaunchWarmupStatus = "";
      terrainLaunchWarmupRetryAtMs = 0;
      pauseReasons.delete("terrain");
      autoLaunchPending = false;
      applyBridgePause();
      renderPauseUi();
    }
  });
  owner.promise = promise;
  terrainLaunchWarmupPromise = promise;
  return true;
}

function toggleSessionPause() {
  if (settingsScreen?.classList.contains("visible")) return closeSettings();
  if (incidentReplay?.active) return false;
  if (selectedPracticeExercise && !pauseReasons.has("notebook")
    && (pauseReasons.has("ready") || pauseReasons.has("finished"))) return returnToCatalogue();
  if (pauseReasons.has("ready") || pauseReasons.has("finished")
    || pauseReasons.has("combat-result")) return false;
  if (pauseReasons.has("session")) {
    setPauseReason("session", false);
    return true;
  }
  if (pauseReasons.has("help")) {
    activeView?.hud.setLegendVisible(false);
    setPauseReason("help", false);
    return true;
  }
  setPauseReason("session", true);
  return true;
}

function requestCombatHandoffFromPause() {
  const handoff = combatHandoffPresentation(latestState);
  const endSortie = latestState?.can_end_sortie === true;
  if (!bridge || !knockItOffControl || (!handoff.available && !endSortie)
    || !pauseReasons.has("session") || pauseReasons.size !== 1) return false;

  if (endSortie) {
    setPauseReason("session", false);
    const accepted = typeof bridge.EndSortie === "function"
      && bridge.EndSortie() === true;
    if (!accepted) {
      setPauseReason("session", true);
      if (viewStatus) viewStatus.textContent = "End sortie unavailable in this phase";
      recorder.event("sortie-end", "rejected", { source: "pause-menu" });
      return false;
    }
    recorder.event("sortie-end", "accepted", { source: "pause-menu" });
    sceneCanvas.focus({ preventScroll: true });
    return true;
  }

  // This is a deliberate phase-change command, not a background action against a paused kernel.
  // Resume first so the authoritative lifecycle can accept it, then prefer the typed bridge seam:
  // the UI must know whether ceasefire/RTB actually latched instead of inferring success from a
  // void key pulse. Older hosts retain the bounded remappable-key fallback.
  setPauseReason("session", false);
  const code = playerSettings.bindings.knockItOff
    || knockItOffControl.defaultCode;
  const typedRequest = typeof bridge.RequestReturnToBase === "function";
  const accepted = typedRequest
    ? bridge.RequestReturnToBase() === true
    : pressMappedKey(code, "pause-handoff", knockItOffControl.gkey);
  if (!accepted) {
    setPauseReason("session", true);
    if (viewStatus) viewStatus.textContent = "Call It A Day unavailable in this phase";
    recorder.event("combat-handoff", "rejected", {
      source: "pause-menu",
      code,
      typed_request: typedRequest,
    });
    return false;
  }
  if (!typedRequest) releaseMappedKey(code, "pause-handoff");
  if (viewStatus) viewStatus.textContent = "Knock it off · weapons safe · fly the home corridor";
  recorder.event("combat-handoff", "requested", {
    source: "pause-menu",
    code,
    typed_request: typedRequest,
  });
  sceneCanvas.focus({ preventScroll: true });
  return true;
}

function selectDeckConfiguration(value) {
  if (![5, 6].includes(selectedBeat) || !pauseReasons.has("ready")) return false;
  selectedDeckConfiguration = Number(value) === 1 ? 1 : 0;
  recorder.event("ui", "deck_configuration_previewed", {
    mission: selectedBeat,
    deck_configuration: selectedDeckConfiguration === 1 ? "ANGLED" : "AXIAL",
  });
  renderPauseUi();
  return true;
}

function toggleDeckAndReady() {
  selectDeckConfiguration(selectedDeckConfiguration === 1 ? 0 : 1);
}

function requestMobileFullscreenFromGesture() {
  if (!mobileControls || document.fullscreenElement
      || typeof document.documentElement.requestFullscreen !== "function") return false;
  try {
    const request = document.documentElement.requestFullscreen({ navigationUI: "hide" });
    request?.catch?.(() => {});
    return true;
  } catch {
    return false;
  }
}

function beginFlight() {
  if (blockedProgramExperience
    || !experienceAccess(selectedProgramNodeId, window.location).allowed
    || buildIdentityBlocksSortie() || !bridge || !pauseReasons.has("ready")) return false;
  const blockers = [...pauseReasons].filter((reason) => reason !== "ready");
  if (blockers.length) return false;
  clearFlightInput();
  recorder.startSortie({
    mission: selectedBeat,
    deckConfiguration: selectedDeckConfiguration === 1 ? "ANGLED" : "AXIAL",
  });
  // Touch pilots get the widened gunnery assist; tilt input cannot hold a funnel.
  bridge.SetTouchControlModality?.(mobileControls);
  bridge.SetAutoGcasEnabled?.(playerSettings.autoGcas !== false);
  syncAssistedFlight();
  // Fullscreen where the platform allows it (Android Chrome). iOS has no element fullscreen;
  // the Add-to-Home-Screen standalone app is the fullscreen path there (see ready-screen hint).
  // The ready button requests synchronously while its user activation is live. This fallback
  // covers missions with no asynchronous terrain warmup and hosts which preserve activation.
  requestMobileFullscreenFromGesture();
  bridge.Begin();
  attemptStartSimSeconds = attemptStartSeconds(latestState);
  combatResultShownFor = null;
  combatCompleteSeenAt = null;
  pilotLogbook.begin({ activity: guidedLanding ? "Landing challenge" : practiceExercise(selectedPracticeExercise)?.title || missionBrief().title,
    exercise: selectedPracticeExercise || "", startSimSeconds: attemptStartSimSeconds });
  // Discard Ready/warmup samples. Same-scene respawns retain learned quality; a new scene
  // starts from its mission-authored terrain radius and shadow/scenery policy.
  frameGovernor.reset(activeView);
  resetAdaptiveAiBudget({ recordInitial: true });
  beginMissionCloudEntry(activeView, latestState);
  pauseReasons.delete("ready");
  bridgePauseApplied = false;
  renderPauseUi();
  resetFrameClock();
  sceneCanvas.focus({ preventScroll: true });
  if (firstRunAutostartPending
      || stagedMissionAuthority?.kind === MISSION_AUTHORITY_KIND.FIRST_RUN_VALLEY) {
    markFirstRunValleySeen(window.localStorage);
    firstRunAutostartPending = false;
  }
  return true;
}

function activateReadyAction() {
  if (pauseReasons.has("combat-result")
    && !pauseReasons.has("settings") && !pauseReasons.has("notebook")) return againFromCombatResult();
  if (buildIdentityBlocksSortie()) return false;
  if (!bridge) {
    // Dedicated routes (Saucer Springs) need no simulator runtime: leave the page now.
    const standalone = experienceById(selectedProgramNodeId);
    if (!selectedPracticeExercise && standalone?.mission == null && standalone?.route
      && pauseReasons.has("ready")) return launchMission(selectedBeat);
    bootLaunchPending = true;
    bootScreen?.classList.remove("picker-live");
    return false;
  }
  if (pauseReasons.has("finished")) {
    if (selectedPracticeExercise) return restartMissionNow();
    if (!isMultiplayerLane()) {
      const nextNode = nextCampaignNode(campaignProfile, selectedProgramNodeId);
      if (nextNode) selectCampaignNode(nextNode.id, { focus: false });
    }
    return restartMissionNow();
  }
  if (pauseReasons.has("ready")) return launchMission(selectedBeat);
  if (pauseReasons.has("session")) {
    setPauseReason("session", false);
    return true;
  }
  if (pauseReasons.has("background")) {
    setPauseReason("background", false);
    return true;
  }
  return false;
}

function reconcileBridgeLifecycle(state) {
  // Finished is durable simulation state, not a timer or renderer inference. It owns an explicit
  // interlock until the pilot stages a fresh Ready sortie.
  if (state?.finished === true) {
    if (!pauseReasons.has("finished")) {
      pauseReasons.delete("session");
      setPauseReason("finished", true);
    }
    return;
  }

  // Restart can also originate inside the bridge (for example a future outcome action). Always
  // reflect that authoritative Ready phase instead of leaving the player at an invisible freeze.
  if (state?.ready === true) {
    if (!pauseReasons.has("ready")) enterReady({ resetBridge: false });
    return;
  }

  // Local pause reasons already drove this bridge into Paused. A Paused state with no such reason
  // came from the authoritative session itself, so surface a resumable hold instead of accepting
  // controls against a clock which is silently stopped.
  if (state?.paused === true && pauseReasons.size === 0) {
    setPauseReason("session", true);
  } else if (state?.paused === false && pauseReasons.has("session")) {
    setPauseReason("session", false);
  }
}

readyStart.addEventListener("click", () => {
  primeSelectedMissionAudio();
  // Do this before terrain warmup or any awaited module work consumes the browser's one-shot
  // activation. Android otherwise rejects fullscreen after the game finally reaches beginFlight.
  requestMobileFullscreenFromGesture();
  activateReadyAction();
  renderLaunchState();
});

// Owns <html data-launch> (see the "Launch honesty" CSS in index.html): "booting" until the first
// frame, "starting" from a Fly press until flight, absent otherwise. Without it the picker shows
// an enabled Fly button that answers nothing for the whole boot and terrain warmup.
function renderLaunchState() {
  const root = document.documentElement;
  const booting = !bootScreen?.classList.contains("ready");
  const starting = bootLaunchPending
    || (autoLaunchPending && pauseReasons.has("ready"))
    || (booting && bootLaunchPending);
  const next = starting ? "starting" : booting ? "booting" : "";
  if ((root.dataset.launch ?? "") === next) return;
  if (next) root.dataset.launch = next;
  else delete root.dataset.launch;
}

readySelector?.addEventListener("click", (event) => {
  const domain = event.target.closest("[data-domain-filter]")?.dataset.domainFilter;
  if (domain) {
    readyScreen.dataset.domain = domain;
    for (const button of readyDomainButtons) {
      button.setAttribute("aria-pressed", String(button.dataset.domainFilter === domain));
    }
    const first = readyProgramButtons.find((button) =>
      !button.disabled && button.closest(".sortie-option")?.dataset.domain === domain);
    if (first) selectCampaignNode(first.dataset.programNode);
    return;
  }
  const select = event.target.closest("[data-program-node]");
  if (select) selectCampaignNode(select.dataset.programNode);
});

readyDeckConfig?.addEventListener("click", (event) => {
  const button = event.target.closest("[data-deck-configuration]");
  if (button) selectDeckConfiguration(Number(button.dataset.deckConfiguration));
});

readyCircuitsPreflight?.addEventListener("toggle", () => {
  if (readyCircuitsPreflight.hidden) return;
  saveCircuitsPreflightOpenPreference(readyCircuitsPreflight.open);
});

document.addEventListener("keydown", (event) => {
  if (event.code !== "Tab"
      || !readyScreen.classList.contains("visible")
      || readyScreen.inert
      || readyScreen.getAttribute("aria-hidden") === "true") return;
  const focusable = readyScreenFocusables();
  if (!focusable.length) return;
  const destination = dialogTabDestination({
    focusables: focusable,
    activeElement: document.activeElement,
    shiftKey: event.shiftKey,
  });
  if (!destination) return;
  event.preventDefault();
  destination.focus({ preventScroll: true });
}, true);

readyReplay?.addEventListener("click", () => {
  if (!incidentReplay?.start(performance.now())) return;
  clearFlightInput();
  pauseReasons.delete("finished");
  applyBridgePause();
  renderPauseUi();
  resetFrameClock();
});

bindFlightPoster(readyScreen.querySelector(".flight-art canvas"), readyScreen);
document.querySelector("#ready-landing")?.addEventListener("click", () => {
  if (selectedProgramNodeId !== "cobra-lab") return stagePracticeExercise("landing");
  if (!experienceAccess(selectedProgramNodeId, window.location).allowed) return;
  const target = new URL(experienceById(selectedProgramNodeId).route, window.location.href);
  target.searchParams.set("flight", "free");
  target.searchParams.set("view", "chase");
  window.location.assign(standaloneNavigationHref(target, window.location));
});

function flareInput() {
  return mobileControls ? "Right stick back" : controlCodeLabel(playerSettings.bindings.pull) + " / LS back";
}

function stagePracticeExercise(id) {
  const guided = id === "landing";
  if (guided) id = "shortfinal";
  if (!practiceExercise(id)) return;
  dismissFirstRunValleyAutostart();
  selectCampaignNode("first-merge", { focus: false });
  selectedPracticeExercise = id;
  guidedLanding = guided;
  enterReady({ resetBridge: true });
}

pilotNotebook = createPilotNotebook({
  logbook: pilotLogbook,
  onOpen() { clearFlightInput(); setPauseReason("notebook", true); },
  onClose() { setPauseReason("notebook", false); },
  onPractice: stagePracticeExercise,
});
readyPractice?.addEventListener("click", () => {
  const exercise = readyPractice.dataset.exercise;
  if (exercise) stagePracticeExercise(exercise);
  else pilotNotebook.show("practice");
});
document.querySelector("#ready-logbook")?.addEventListener("click", () => pilotNotebook.show());
readySettings?.addEventListener("click", openSettings);
readyIntroReplay?.addEventListener("click", () => {
  if (firstRunAutostartPending) {
    dismissFirstRunValleyAutostart();
    autoLaunchPending = false;
    clearFirstRunValleyReplayQuery();
    enterReady({ resetBridge: true });
    return;
  }
  if (!pauseReasons.has("ready") || selectedProgramNodeId !== "first-merge") return;
  firstRunValleyDismissed = false;
  const replayUrl = new URL(window.location.href);
  replayUrl.searchParams.set("program", "first-merge");
  replayUrl.searchParams.set("firstRun", "1");
  replayUrl.searchParams.delete("menu");
  window.history.replaceState(window.history.state, "", replayUrl);
  enterReady({ resetBridge: true });
  // The query is an explicit boot seam, not sticky campaign state. Once authority is staged,
  // remove it so Fly again naturally hands the pilot into the full Guns Only programme.
  clearFirstRunValleyReplayQuery();
});
readyHandoff?.addEventListener("click", requestCombatHandoffFromPause);
f22ResultRoot?.querySelector("#f22-again")?.addEventListener("click", () => {
  primeSelectedMissionAudio();
  requestMobileFullscreenFromGesture();
  if (pauseReasons.has("combat-result")) againFromCombatResult();
  else readyStart.click();
});
f22ResultRoot?.querySelector("#f22-recover")?.addEventListener("click", recoverFromCombatResult);
f22ResultRoot?.querySelector("#f22-practice")?.addEventListener("click", () => readyPractice?.click());
f22ResultRoot?.querySelector("#f22-logbook")?.addEventListener("click", () => pilotNotebook.show());
f22ResultRoot?.querySelector("#f22-aircraft")?.addEventListener("click", () => {
  if (pauseReasons.has("combat-result")) finishLogbookAttempt(latestState, false, { combatResult: true });
  returnToCatalogue();
});
f22ResultRoot?.querySelector("#f22-settings")?.addEventListener("click", openSettings);
f22ResultRoot?.querySelector("#f22-opponent-info")?.addEventListener("click", (event) => {
  const detail = f22ResultRoot.querySelector("#f22-opponent-detail");
  if (!detail) return;
  detail.hidden = !detail.hidden;
  event.currentTarget.setAttribute("aria-expanded", String(!detail.hidden));
});
readyRestart?.addEventListener("click", repeatSelectedSortieNow);
readyReturn?.addEventListener("click", returnToCatalogue);
pauseButton?.addEventListener("click", toggleSessionPause);

function skipIncidentReplay() {
  if (!incidentReplay?.active) return false;
  incidentReplay.stop();
  renderIncidentReplay(null);
  return true;
}

incidentReplaySkip?.addEventListener("click", skipIncidentReplay);
incidentReplayPlay?.addEventListener("click", () => {
  incidentReplay?.togglePaused(performance.now());
});
incidentReplayEventJump?.addEventListener("click", () => {
  incidentReplay?.jumpToNextEvent(performance.now());
});
incidentReplayScrubber?.addEventListener("input", () => {
  incidentReplay?.seekFraction(Number(incidentReplayScrubber.value) / 1000,
    performance.now());
});
incidentReplayRate?.addEventListener("change", () => {
  incidentReplay?.setPlaybackRate(Number(incidentReplayRate.value), performance.now());
});
incidentReplayCamera?.addEventListener("change", () => {
  incidentReplay?.setCamera(incidentReplayCamera.value);
});

function setBootStatus(phase) {
  globalThis.__gunsSetBootProgress?.(phase);
}

// Polled on a timer, not requestAnimationFrame. rAF does not run in a hidden or heavily throttled
// tab, and social-app webviews throttle aggressively — so an rAF-driven wait cannot even reach its
// own timeout there. It just stops, which is precisely the "logged script_load and nothing else"
// shape in the Threads and Instagram sessions. A timer keeps the deadline enforceable.
function waitForGlobal(getter, timeoutMs = 15000) {
  const started = performance.now();
  return new Promise((resolve, reject) => {
    function poll() {
      const value = getter();
      if (value) {
        resolve(value);
      } else if (performance.now() - started > timeoutMs) {
        reject(new Error("The .NET WebAssembly loader did not become available."));
      } else {
        setTimeout(poll, 40);
      }
    }
    poll();
  });
}

function showFatal(error) {
  console.error(error);
  let classified = null;
  try {
    classified = shellHealth?.fatal?.(error) ?? null;
  } catch {
    // Shell health must never block the fatal UI.
  }
  bootWatchdog?.stop?.();
  bootScreen.classList.add("ready");

  // "Error creating WebGL context." is a true sentence and a useless one to somebody who tapped a
  // link inside Instagram. A refused GPU is not a crash to report, it is a browser to leave — so
  // that class, and anything at all that happens inside a webview, gets the human screen with the
  // escape route. Other failures use the same compact card with detail behind its info control.
  const reason = classified?.reason ?? "unknown";
  const humanReason = reason === "webgl" ? "webgl"
    : reason === "module" || reason === "bridge" ? reason
      : "unknown";
  if (reason === "webgl" || embeddedBrowser.embedded) {
    const detail = error instanceof Error ? error.message : String(error);
    if (showBootFallback(humanReason, detail)) return;
  }

  const detail = `${error instanceof Error ? `${error.message}\n\n${error.stack ?? ""}` : String(error)}\n${location.href}`;
  fatalMessage.title = detail;
  fatalMessage.setAttribute("aria-label", `Technical detail: ${detail}`);
  fatalScreen.classList.add("visible");
}

function clamp(value, min, max) {
  return Math.max(min, Math.min(max, value));
}

function expStep(rate, dt) {
  return 1 - Math.exp(-rate * dt);
}

function smoothstep(edge0, edge1, value) {
  const x = clamp((value - edge0) / (edge1 - edge0), 0, 1);
  return x * x * (3 - 2 * x);
}

// FogExp2 reaches two per cent transmission at the reported meteorological visibility. Keeping
// this conversion at the renderer boundary makes visibility a projection of weather truth rather
// than an art preset.
function fogDensityForVisibility(visibilityM) {
  const physicalVisibility = clamp(Number(visibilityM) || CLEAR_AIR_VISIBILITY_M, 150, 200_000);
  return Math.sqrt(-Math.log(0.02)) / physicalVisibility;
}

function gameViewport() {
  // Measure the CANVAS, not the visual viewport. #scene is position:fixed; inset:0, so its CSS
  // box is the LAYOUT viewport, while visualViewport.height on iOS Safari excludes the collapsing
  // toolbars and is therefore smaller. Feeding the renderer the smaller number while CSS stretches
  // the element to the larger one lets the drawn region and the element disagree, which is the
  // black band along the bottom of the screen on a phone -- terrain stops, the controls carry on
  // into the dark, and no amount of resize plumbing helps because the two sides are measuring
  // different boxes.
  //
  // Taking the element's own client box makes CSS the single source of truth: the buffer cannot
  // be a different size from the thing it is painted into.
  // ...but NOT by measuring #scene, which is what this did and which was circular: #scene is
  // sized by width: var(--game-width), and --game-width is set from this function's result. Once
  // the first measurement landed, scene.clientWidth returned that same number forever and the game
  // viewport could never change again. Rotating a phone to landscape left the renderer, the camera
  // aspect and the adaptive-resolution controller all still believing in a 390x664 portrait
  // surface while the DOM controls laid out across 844x390 -- the screen split down the middle,
  // scene on one side, stale frame on the other.
  //
  // documentElement.clientWidth/Height IS the layout viewport: it is precisely what
  // `position: fixed; inset: 0` resolves against, it excludes scrollbars, and it is NOT the visual
  // viewport -- so it keeps the property that mattered in the black-bar fix (iOS collapsing
  // toolbars must not shrink the drawn region) without depending on the element it sizes.
  const layout = document.documentElement;
  const width = layout?.clientWidth || window.innerWidth || window.visualViewport?.width;
  const height = layout?.clientHeight || window.innerHeight || window.visualViewport?.height;
  return {
    width: Math.max(1, Math.round(width)),
    height: Math.max(1, Math.round(height)),
  };
}

function gameSafeInsets() {
  const style = getComputedStyle(document.documentElement);
  const inset = (name) => Math.max(0, Number.parseFloat(style.getPropertyValue(name)) || 0);
  return {
    top: inset("--safe-top"),
    right: inset("--safe-right"),
    bottom: inset("--safe-bottom"),
    left: inset("--safe-left"),
  };
}

function carrierPresentationScale(state) {
  const deckLength = Number.isFinite(state.deck_len) ? Math.max(100, state.deck_len) : 250;
  const deckWidth = Number.isFinite(state.deck_w) ? Math.max(18, state.deck_w) : 30;
  return { scaleX: deckWidth / 30, scaleZ: deckLength / 250 };
}

function updateCarrierWaterPresentation(presentation, state, nowSeconds, fogColor, fogDensity,
  seaLocalY = 0) {
  const { scaleX, scaleZ } = carrierPresentationScale(state);
  for (let i = 0; i < presentation.wakes.length; i++) {
    presentation.wakes[i].scale.set(scaleX, 1, scaleZ);
    presentation.wakes[i].position.y = seaLocalY + 0.18;
    presentation.wakeUniforms[i].uTime.value = nowSeconds;
    presentation.wakeUniforms[i].uFogColor.value.copy(fogColor);
    presentation.wakeUniforms[i].uFogDensity.value = fogDensity;
  }
  presentation.spray.scale.set(scaleX, 1, scaleZ);
  presentation.spray.position.y = seaLocalY;
  presentation.sprayUniforms.uTime.value = nowSeconds;
  presentation.sprayUniforms.uFogColor.value.copy(fogColor);
  presentation.sprayUniforms.uFogDensity.value = fogDensity;
}

function updateRecoveryWireHighlight(presentation, state) {
  const caughtWire = state.arrest_phase === "ARRESTED" || state.arrest_phase === "STOPPED"
    ? Math.max(0, Math.min(4, Number(state.wire) || 0)) : 0;
  if (caughtWire === presentation.highlightedWire) return;
  presentation.highlightedWire = caughtWire;
  for (let i = 0; i < presentation.wires.length; i++) {
    const caught = i + 1 === caughtWire;
    presentation.wires[i].material.color.setHex(caught ? 0xffd060 : 0xc9b47a);
    presentation.wires[i].material.emissive.setHex(caught ? 0x5a2b00 : 0x000000);
  }
}

function updateCarrierRecoveryOverlay(
  presentation,
  state,
  scaleGroup = true,
  fixedLongitudinalSpacing = false,
) {
  const deckScale = carrierPresentationScale(state);
  // Ship recovery markings scale with the authored 250 x 30 m compatibility deck. A fixed
  // arresting strip still needs the projected runway width, but scaling its live fallback by
  // 1,200 / 250 longitudinally would turn the physical 5.2 m wire spacing into 24.96 m.
  const scaleX = deckScale.scaleX;
  const scaleZ = fixedLongitudinalSpacing ? 1 : deckScale.scaleZ;
  if (scaleGroup) presentation.group.scale.set(scaleX, 1, scaleZ);

  // Resolve the kernel touchdown point into the established carrier-local frame. This keeps the
  // painted wire zone coincident with tx/tz even when heading or deck dimensions vary.
  if (Number.isFinite(state.tx) && Number.isFinite(state.tz)) {
    const heading = Number.isFinite(state.cheading) ? state.cheading : 0;
    const dx = state.tx - state.cx;
    const dz = state.cz - state.tz; // sim Z was negated for the render world
    const c = Math.cos(heading);
    const s = Math.sin(heading);
    presentation.landingArea.position.x = (c * dx + s * dz) / scaleX;
    presentation.landingArea.position.z = (-s * dx + c * dz) / scaleZ;
    const landingHeading = Number.isFinite(state.landing_heading) ? state.landing_heading : heading;
    presentation.landingArea.rotation.y = -(landingHeading - heading);
  }

  const axial = state.deck_config !== "ANGLED";
  presentation.barrier.visible = axial;
  if (presentation.ols) {
    const along = Number(state.deck_along);
    const height = Number(state.deck_height);
    const deckLength = Number.isFinite(state.deck_len) ? state.deck_len : 250;
    const range = Number.isFinite(along) ? Math.max(0, -deckLength * 0.2 - along) : 0;
    const error = Number.isFinite(height) ? range * 0.06116 - height : 0;
    const tolerance = Math.max(1.5, range * 0.004);
    // Positive error means low, so the meatball moves below the green datum row.
    presentation.ols.ball.position.y = clamp(-error / tolerance, -1.35, 1.35) * 0.56;
    presentation.ols.group.visible = range < 6500 || state.approach === true;
    presentation.ols.waveOff.visible = state.wave_off === true
      || state.lso_severity === "WAVEOFF";
    presentation.ols.ball.visible = !presentation.ols.waveOff.visible;
  }
  updateRecoveryWireHighlight(presentation, state);
}

function updateCarrierVisual(carrier, state, nowSeconds, fogColor, fogDensity, worldY = carrier.position.y) {
  const { scaleX, scaleZ } = carrierPresentationScale(state);
  const deckAltitude = Number.isFinite(state.deck_alt) ? Math.max(8, state.deck_alt) : 20;
  carrier.userData.structure.scale.set(scaleX, 1, scaleZ);
  carrier.userData.hull.scale.y = deckAltitude / 20;
  updateCarrierWaterPresentation(carrier.userData, state, nowSeconds, fogColor, fogDensity, -worldY);
  updateCarrierRecoveryOverlay(carrier.userData.recoveryPresentation, state, false);
}

const AUTHORED_CARRIER_RECOVERY_NODES = /^(?:LANDING_CENTRE_(?:LINE|DASHES)|RECOVERY_THRESHOLD_BAR|ARRESTING_WIRE_[1-4]|BARRIER_|LSO_DATUM_LIGHTS)/;

function hideAuthoredCarrierRecoveryNodes(carrier) {
  if (!carrier || carrier.userData.runtimeRecoveryNodesHidden === true) return;
  carrier.traverse((object) => {
    if (AUTHORED_CARRIER_RECOVERY_NODES.test(object.name)) object.visible = false;
  });
  carrier.userData.runtimeRecoveryNodesHidden = true;
}

function updateCarrierRuntimePresentation(runtime, carrier, state, nowSeconds, fogColor, fogDensity) {
  const recoveryPlatform = state.recovery_platform === true || state.carrier === true;
  const maritime = state.carrier === true;
  const fixedStrip = state.platform_kind === "FIXED_ARRESTING_STRIP";
  if (!recoveryPlatform) {
    runtime.recovery.group.visible = false;
    runtime.water.group.visible = false;
    return;
  }

  // The water rig is scene-owned and persists across compatibility/GLB swaps. It shares only XZ
  // position and heading, so simulated deck pitch and heave can never tip or lift the ocean foam.
  runtime.water.group.visible = maritime;
  if (maritime) {
    applyCarrierRootPose(THREE, runtime.water.group, state, {
      seaLevel: true,
      scratch: runtime.poseScratch,
    });
    updateCarrierWaterPresentation(runtime.water, state, nowSeconds, fogColor, fogDensity);
  }

  // The procedural fixed strip owns a metre-authored recovery zone. Reuse those exact wires for
  // live caught-wire highlighting and suppress the scene-level carrier overlay, avoiding duplicate
  // paint and preserving the simulation's 5.2 m spacing. During an asset swap (or for an authored
  // strip without exposed wire nodes), retain one physical-scale fallback instead.
  if (fixedStrip) {
    const fixedStripRecovery = carrier?.userData?.fixedStripRecoveryPresentation;
    const launchFx = carrier?.userData?.launchFx;
    if (launchFx && typeof launchFx.update === "function") {
      // Real seconds, not frames: the hardcoded 1/60 ran the FX timebase at whatever the
      // display refresh happened to be. Clamp survives tab-away clock jumps.
      const lastNow = carrier.userData.launchFxLastNowSeconds;
      const launchFxDt = Number.isFinite(lastNow)
        ? Math.min(Math.max(nowSeconds - lastNow, 0), 0.1)
        : 1 / 60;
      carrier.userData.launchFxLastNowSeconds = nowSeconds;
      launchFx.update(state, launchFxDt);
    }
    if (fixedStripRecovery) {
      runtime.recovery.group.visible = false;
      updateRecoveryWireHighlight(fixedStripRecovery, state);
      return;
    }
    runtime.recovery.group.visible = true;
    hideAuthoredCarrierRecoveryNodes(carrier);
    applyCarrierRootPose(THREE, runtime.recovery.group, state, {
      followPitch: true,
      scratch: runtime.poseScratch,
    });
    updateCarrierRecoveryOverlay(runtime.recovery, state, true, true);
    return;
  }

  // Procedural compatibility carriers already own this exact recovery layer. Authored GLBs retain
  // their hull/island and trade only their fixed wire/centreline nodes for the live kernel overlay.
  const embeddedRecovery = carrier?.userData?.landingArea && carrier?.userData?.barrier;
  for (const wake of carrier?.userData?.wakes ?? []) wake.visible = false;
  if (carrier?.userData?.spray) carrier.userData.spray.visible = false;
  runtime.recovery.group.visible = !embeddedRecovery;
  if (embeddedRecovery) return;

  hideAuthoredCarrierRecoveryNodes(carrier);
  applyCarrierRootPose(THREE, runtime.recovery.group, state, {
    followPitch: true,
    scratch: runtime.poseScratch,
  });
  updateCarrierRecoveryOverlay(runtime.recovery, state);
}

function updateTracerChannel(channel, rounds, authoredLengthMetres = null) {
  const count = Math.min(Array.isArray(rounds) ? rounds.length : 0, MAX_TRACERS);
  for (let i = 0; i < count; i++) {
    const round = rounds[i];
    const offset = i * 6;
    const x = Number(round?.[0]) || 0;
    const y = Number(round?.[1]) || 0;
    const z = -(Number(round?.[2]) || 0);
    const vx = Number(round?.[3]) || 0;
    const vy = Number(round?.[4]) || 0;
    const vz = -(Number(round?.[5]) || 0);
    const speed = Math.max(1, Math.hypot(vx, vy, vz));
    // Round positions remain simulation truth. Once a pack is active, only the rendered streak
    // length comes from its effect profile; no duplicate presentation tracer integrates its own
    // trajectory beside the authoritative projectile.
    const streak = Number.isFinite(authoredLengthMetres)
      ? Math.max(0.1, authoredLengthMetres)
      : clamp(speed * 0.014, 9, 20);
    channel.positions[offset] = x - vx / speed * streak;
    channel.positions[offset + 1] = y - vy / speed * streak;
    channel.positions[offset + 2] = z - vz / speed * streak;
    channel.positions[offset + 3] = x;
    channel.positions[offset + 4] = y;
    channel.positions[offset + 5] = z;
    const headOffset = i * 3;
    channel.headPositions[headOffset] = x;
    channel.headPositions[headOffset + 1] = y;
    channel.headPositions[headOffset + 2] = z;
  }
  channel.tracers.geometry.setDrawRange(0, count * 2);
  channel.tracers.geometry.attributes.position.needsUpdate = count > 0;
  channel.tracers.visible = count > 0;
  channel.glow.visible = count > 0;
  channel.heads.geometry.setDrawRange(0, count);
  channel.heads.geometry.attributes.position.needsUpdate = count > 0;
  channel.heads.visible = count > 0;
}

function updateMuzzleChannel(channel, active, origin, forward, quaternion, roundsFired,
  flashOffset, coneOffset, intensity) {
  // The pilot eye sits just aft of the muzzle. The flash sphere and the long cone cross
  // the near plane and paint an unlit white mass over the lower first-person view.
  // Tracers carry the gun. These volumes stay off.
  channel.flash.visible = false;
  channel.cone.visible = false;
  channel.flash.position.copy(origin).addScaledVector(forward, flashOffset);
  channel.flash.quaternion.copy(quaternion);
  channel.cone.position.copy(origin).addScaledVector(forward, coneOffset);
  channel.cone.quaternion.copy(quaternion);
  channel.light.position.copy(channel.flash.position);
  if (active) {
    const pulse = 0.82 + 0.18 * Math.sin(roundsFired * 2.17);
    channel.flash.scale.setScalar(0.35 * pulse);
    channel.cone.scale.set(0.9 * pulse, 0.9 * pulse, 1.45 * pulse);
    channel.flash.material.opacity = 0;
    channel.cone.material.opacity = 0;
    channel.light.intensity = 0;
  } else {
    channel.flash.material.opacity = 0;
    channel.cone.material.opacity = 0;
    channel.light.intensity = 0;
  }
}

// Browser MSAA already preserves the geometric edges the pilot uses. A direct path avoids adding
// bloom or other full-frame treatment whose only justification would be that the graphics stack
// supports it. Event effects still render normally through the same scene.
function createDecisionSupportPostStack({ renderer, scene, camera, config }) {
  let activeScene = scene;
  let activeCamera = camera;
  return {
    render() { renderer.render(activeScene, activeCamera); },
    setSize() {},
    configure() {},
    setSceneCamera(nextScene, nextCamera) {
      activeScene = nextScene;
      activeCamera = nextCamera;
    },
    diagnostics() {
      return Object.freeze({
        mode: "direct",
        reason: "production-decision-support",
        toneMapping: config.renderer?.toneMapping ?? "aces_filmic",
      });
    },
    dispose() {},
  };
}

// Production presentation boundary. The simulation projects stable presentation IDs; this manager
// resolves them through the staged content pack and owns every registry instance it attaches. The
// current procedural meshes remain first-class compatibility fallbacks, so a missing/unbuilt pack
// can never turn a playable mission into a blank scene.
const STAGED_PACK_URLS = Object.freeze({
  "korea-1950s": "./content/packs/korea-1950s/pack.json",
});
const DEFAULT_PLAYER_PRESENTATION_ID = "presentation.vehicle.player.v1";
const DEFAULT_TARGET_PRESENTATION_ID = "presentation.vehicle.bandit.v1";
const DEFAULT_COCKPIT_PRESENTATION_ID = "presentation.cockpit.player.v1";
const DEFAULT_CARRIER_PRESENTATION_ID = "presentation.platform.carrier.v1";
const DEFAULT_ESCORT_PRESENTATION_ID = "presentation.platform.escort.v1";
const RAPIER_GUN_DRONE_PRESENTATION_ID =
  "presentation.vehicle.rapier-gun-drone.prototype.v1";

// The current cockpit GLB is an authoring/reference asset, not an acceptable production view: its
// opaque slabs and oversized canopy structure obscure the exact airdata and energy cues this sim
// is trying to teach. Keep it available in Asset Lab, but ship the information-efficient SA view
// until a cockpit presentation passes an actual in-mission visual review.
const PRODUCTION_AUTHORED_COCKPIT_ENABLED = false;

const COMPATIBILITY_PRESENTATION_FACTORIES = new Map([
  ["presentation.vehicle.bandit.v1", createDrone],
  ["presentation.vehicle.awacs-target.v1", createAwacs],
  ["presentation.vehicle.transport-target.prototype.v1", createTransport],
  ["presentation.vehicle.player.v1", createDrone],
  ["presentation.vehicle.glider-strike.v1", createGlider],
  // The F-22 is never seen from its own first-person seat, so it keeps the abstract body. The
  // Su-27S opponent is a code-authored, dimensionally correct silhouette (21.9 m, 14.7 m span);
  // it is presentation only: hit and aim geometry remain the simulation's.
  ["presentation.vehicle.f22a.public-data-surrogate.v1", createF22],
  ["presentation.vehicle.su27s.public-data-surrogate.v1", createSu27],
  ["presentation.vehicle.f14a.public-data-surrogate.v1", createF14],
  ["presentation.vehicle.one-way-attack-drone.prototype.v1", createOneWayAttackDrone],
  ["presentation.vehicle.rapier-gun-drone.prototype.v1", createRapierGunDrone],
  ["presentation.vehicle.rapier.public-data-surrogate.v1", createRapier],
  ["presentation.vehicle.high-altitude-weather-balloon.target.v1", createHighAltitudeBalloon],
  [DEFAULT_COCKPIT_PRESENTATION_ID, createHiddenPresentation],
  ["presentation.platform.carrier.v1", createCarrier],
  ["presentation.platform.rapier-dispersed-strip.v1", createRapierDispersedStrip],
  [DEFAULT_ESCORT_PRESENTATION_ID, createHiddenPresentation],
]);
// Procedural-only presentations never resolve through a content pack (no Korea descriptor fetches).
const ABSTRACT_ONLY_PRESENTATION_IDS = new Set([
  "presentation.vehicle.f22a.public-data-surrogate.v1",
  "presentation.vehicle.su27s.public-data-surrogate.v1",
]);

function projectedId(value, fallback = "") {
  return typeof value === "string" && value.trim() ? value.trim() : fallback;
}

function isCasevacState(state = latestState) {
  return state?.casevac_mission === true
    || (state == null && selectedBeat === 13);
}

function opponentPresentationAllowed(state = latestState) {
  return !isCasevacState(state) && state?.opponent_present !== false;
}

function casevacToken(value) {
  if (typeof value !== "string") return "";
  return value.trim()
    .replace(/([a-z0-9])([A-Z])/g, "$1_$2")
    .replace(/[^a-zA-Z0-9]+/g, "_")
    .replace(/^_+|_+$/g, "")
    .toUpperCase();
}

function optionalFinite(value) {
  if (value === null || value === undefined
    || (typeof value === "string" && value.trim() === "")) return null;
  const number = Number(value);
  return Number.isFinite(number) ? number : null;
}

function projectedFinite(state, ...fields) {
  for (const field of fields) {
    const value = optionalFinite(state?.[field]);
    if (value !== null) return value;
  }
  return null;
}

function casevacResolvedAnchors(state) {
  const pickup = {
    x: projectedFinite(state, "casevac_pickup_x", "casevac_pickup_east_m"),
    y: projectedFinite(state, "casevac_pickup_y", "casevac_pickup_surface_m"),
    z: projectedFinite(state, "casevac_pickup_z", "casevac_pickup_north_m"),
  };
  const receiver = {
    x: projectedFinite(state, "casevac_receiver_x", "casevac_receiver_east_m"),
    y: projectedFinite(state, "casevac_receiver_y", "casevac_receiver_surface_m"),
    z: projectedFinite(state, "casevac_receiver_z", "casevac_receiver_north_m"),
  };
  if ([...Object.values(pickup), ...Object.values(receiver)]
    .some((value) => value === null)) return null;
  // Simulation +Z is north; the production renderer mirrors it exactly once.
  return Object.freeze({
    pickup: Object.freeze({ x: pickup.x, y: pickup.y, z: -pickup.z }),
    receiver: Object.freeze({ x: receiver.x, y: receiver.y, z: -receiver.z }),
  });
}

function casevacMissionPresentationKey(state, anchors = null) {
  const scenario = projectedId(
    state?.casevac_scenario_id,
    projectedId(state?.mission_definition_id, "casevac"),
  );
  const epoch = Number.isSafeInteger(Number(state?.casevac_mission_epoch_sequence))
    ? Number(state.casevac_mission_epoch_sequence)
    : "unversioned";
  const geometry = anchors
    ? [
      anchors.pickup.x, anchors.pickup.y, anchors.pickup.z,
      anchors.receiver.x, anchors.receiver.y, anchors.receiver.z,
    ].map((value) => value.toFixed(3)).join(":")
    : "geometry-unavailable";
  return `${scenario}:${epoch}:${geometry}`;
}

function casevacEventStreamId(state) {
  const projected = projectedId(state?.casevac_event_stream_id);
  if (projected) return projected;
  const scenario = projectedId(
    state?.casevac_scenario_id,
    projectedId(state?.mission_definition_id, "casevac"),
  );
  const epoch = Number.isSafeInteger(Number(state?.casevac_mission_epoch_sequence))
    ? Number(state.casevac_mission_epoch_sequence)
    : "unversioned";
  return `${scenario}:${epoch}`;
}

function loadCasevacQuietSeen() {
  try {
    return globalThis.localStorage?.getItem(CASEVAC_QUIET_SEEN_STORAGE) === "1";
  } catch {
    return false;
  }
}

let casevacQuietSeen = loadCasevacQuietSeen();

function observeCasevacQuietCompletion(state) {
  if (casevacQuietSeen || !isCasevacState(state)) return;
  const complete = casevacToken(state?.casevac_phase) === "COMPLETE"
    || state?.finished === true;
  const transferred = casevacToken(state?.casevac_disposition) === "TRANSFERRED"
    || casevacToken(state?.casevac_custody) === "AT_RECEIVER";
  if (!complete || !transferred) return;
  casevacQuietSeen = true;
  try {
    globalThis.localStorage?.setItem(CASEVAC_QUIET_SEEN_STORAGE, "1");
  } catch {
    // Storage is optional. The full interval remains viewed for this page.
  }
}

function casevacObserverEvents(state) {
  if (!Array.isArray(state?.casevac_recent_events)) return [];
  return state.casevac_recent_events.flatMap((event) => {
    const schemaVersion = Number(event?.schemaVersion ?? event?.schema_version);
    const sequence = Number(event?.sequence);
    const kind = casevacToken(event?.kind);
    if (schemaVersion !== 1 || !Number.isSafeInteger(sequence) || !kind) return [];
    // Deliberately drop all payload/free-form copy. The CASEVAC presentation module owns the
    // fixed observer-safe line for each recognized semantic event.
    return [{ schemaVersion, sequence, kind }];
  });
}

function casevacMissionStripProjection(state) {
  return {
    visible: state?.casevac_strip_visible === true
      || (state?.casevac_strip_visible !== false
        && state?.ready !== true
        && state?.finished !== true),
    phase: casevacToken(state?.casevac_phase),
    targetSiteId: projectedId(state?.casevac_target_site_id),
    rangeM: projectedFinite(state, "casevac_target_range_m"),
    etaSeconds: projectedFinite(state, "casevac_target_eta_s"),
    callAgeSeconds: projectedFinite(state, "casevac_call_age_s"),
    requestedHandoffAgeSeconds: projectedFinite(
      state,
      "casevac_requested_handoff_age_s",
    ),
    requestedWindowState: casevacToken(state?.casevac_requested_window_state),
    occupancy: casevacToken(state?.casevac_occupancy),
    gateState: casevacToken(state?.casevac_gate_state),
    dwellKind: casevacToken(state?.casevac_dwell_kind),
    dwellProgress01: projectedFinite(state, "casevac_dwell_progress_01"),
  };
}

function casevacCapsuleVisualState(state) {
  const custody = casevacToken(state?.casevac_custody);
  return ["AT_PICKUP", "IN_AIRCRAFT", "AT_RECEIVER"].includes(custody)
    ? custody
    : null;
}

function selectedCasevacAxis(source, fields) {
  const result = {};
  for (const field of fields) {
    if (field === "status") {
      result.status = casevacToken(source?.status);
      continue;
    }
    const value = optionalFinite(source?.[field]);
    if (value !== null) result[field] = value;
  }
  return result;
}

function casevacDebriefEvidence(state) {
  const source = state?.casevac_debrief && typeof state.casevac_debrief === "object"
    ? state.casevac_debrief
    : {};
  const axes = source.axes && typeof source.axes === "object" ? source.axes : {};
  const correction = source.correction && typeof source.correction === "object"
    ? source.correction
    : {};
  return {
    visible: source.visible === true
      || (source.visible !== false && state?.finished === true),
    disposition: casevacToken(source.disposition ?? state?.casevac_disposition),
    handoffCallAgeSeconds: optionalFinite(source.handoffCallAgeSeconds) !== null
      ? optionalFinite(source.handoffCallAgeSeconds)
      : projectedFinite(state, "casevac_handoff_call_age_s"),
    requestedHandoffAgeSeconds:
      optionalFinite(source.requestedHandoffAgeSeconds) !== null
        ? optionalFinite(source.requestedHandoffAgeSeconds)
        : projectedFinite(state, "casevac_requested_handoff_age_s"),
    axes: {
      safe: selectedCasevacAxis(axes.safe, [
        "status",
        "minimumClearanceM",
        "obstacleContacts",
        "protectionInterventions",
      ]),
      controlled: selectedCasevacAxis(axes.controlled, [
        "status",
        "pickupApproaches",
        "handoffApproaches",
        "approachDiscontinuations",
        "loadingInterruptions",
        "handoffInterruptions",
      ]),
      masked: selectedCasevacAxis(axes.masked, [
        "status",
        "safeBandPercent",
        "exposedSeconds",
      ]),
      timely: selectedCasevacAxis(axes.timely, [
        "status",
        "callToPickupSeconds",
        "pickupToHandoffSeconds",
        "totalCallToHandoffSeconds",
      ]),
    },
    correction: {
      kind: casevacToken(correction.kind),
      atCallAgeSeconds: optionalFinite(correction.atCallAgeSeconds) !== null
        ? optionalFinite(correction.atCallAgeSeconds)
        : undefined,
      intervalSeconds: optionalFinite(correction.intervalSeconds) !== null
        ? optionalFinite(correction.intervalSeconds)
        : undefined,
      count: optionalFinite(correction.count) ?? undefined,
      marginPercent: optionalFinite(correction.marginPercent) ?? undefined,
      site: casevacToken(correction.site) || undefined,
    },
  };
}

function readableCasevacToken(value, fallback = "not assessed") {
  const token = casevacToken(value);
  if (!token) return fallback;
  return token.toLowerCase().replaceAll("_", " ")
    .replace(/\b\w/g, (letter) => letter.toUpperCase());
}

function casevacFinishedFacts(state) {
  const axes = [
    ["Safe", state?.casevac_assessment_safe],
    ["Controlled", state?.casevac_assessment_controlled],
    ["Masked", state?.casevac_assessment_masked],
    ["Timely", state?.casevac_assessment_timely],
  ].map(([label, value]) => `${label} ${readableCasevacToken(value)}`).join(" · ");
  const correction = typeof state?.casevac_primary_correction === "string"
    && state.casevac_primary_correction.trim()
    ? state.casevac_primary_correction.trim()
    : "No primary correction was published.";
  return Object.freeze({
    disposition: readableCasevacToken(state?.casevac_disposition, "Incomplete"),
    axes,
    correction,
  });
}

function createCasevacFlightFactsPresentation(documentLike, mount = documentLike.body) {
  const root = documentLike.createElement("aside");
  root.setAttribute("data-casevac-flight-facts", "");
  root.setAttribute("aria-label", "Medevac flight guidance");
  root.innerHTML = `
    <style>
      [data-casevac-flight-facts] {
        position: fixed;
        z-index: 9;
        left: max(16px, env(safe-area-inset-left));
        bottom: max(18px, env(safe-area-inset-bottom));
        width: min(390px, calc(100vw - 32px));
        box-sizing: border-box;
        padding: 10px 12px 9px;
        border: 1px solid rgba(191, 233, 228, .22);
        border-left: 3px solid #e3bc72;
        background: linear-gradient(90deg, rgba(6, 15, 18, .9), rgba(6, 15, 18, .7));
        color: #bfe9e4;
        font: 700 10px/1.25 ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
        letter-spacing: .055em;
        text-shadow: 0 1px 4px #000;
        pointer-events: none;
        backdrop-filter: blur(4px);
      }
      [data-casevac-flight-facts] * { box-sizing: border-box; }
      .cvf-steer {
        display: block;
        margin-bottom: 8px;
        color: #f0fbf8;
        font-size: 17px;
        letter-spacing: .1em;
      }
      .cvf-primary {
        display: grid;
        grid-template-columns: repeat(4, minmax(max-content, 1fr));
        gap: 8px;
      }
      .cvf-label {
        color: rgba(191, 233, 228, .58);
        font-size: 7px;
        letter-spacing: .16em;
      }
      .cvf-value {
        display: block;
        margin-top: 2px;
        color: #eefaf7;
        font-variant-numeric: tabular-nums;
        white-space: nowrap;
      }
      .cvf-value[data-state="EXPOSED"],
      .cvf-value[data-state="OUTSIDE"],
      .cvf-value[data-state="LOW"] { color: #e3bc72; }
      .cvf-band,
      .cvf-terminal {
        display: block;
        margin-top: 8px;
        padding-top: 7px;
        border-top: 1px solid rgba(191, 233, 228, .13);
        color: rgba(230, 247, 243, .78);
        font-size: 8px;
        letter-spacing: .09em;
      }
      .cvf-terminal { color: #f2d59c; }
      .cvf-terminal[hidden] { display: none; }
      @media (max-width: 760px) {
        [data-casevac-flight-facts] {
          top: auto;
          right: max(10px, env(safe-area-inset-right));
          left: max(10px, env(safe-area-inset-left));
          bottom: max(86px, calc(env(safe-area-inset-bottom) + 72px));
          width: auto;
        }
      }
      @media (max-width: 760px) and (orientation: portrait) {
        .touch-mode.tilt-fallback [data-casevac-flight-facts] {
          /* Clear the portrait movement stick, whose size is min(36vw, 156px) plus its
             safe-area bottom inset — the fixed 136px reservation predates the larger stick. */
          bottom: max(162px, calc(env(safe-area-inset-bottom) + min(36vw, 156px) + 22px));
        }
      }
    </style>
    <output class="cvf-steer" data-cvf="steering">PICKUP · —</output>
    <div class="cvf-primary">
      <div><span class="cvf-label">AGL</span><output class="cvf-value" data-cvf="height">—</output></div>
      <div><span class="cvf-label">SPEED</span><output class="cvf-value" data-cvf="groundspeed">—</output></div>
      <div><span class="cvf-label">POWER</span><output class="cvf-value" data-cvf="power">—</output></div>
      <div><span class="cvf-label">RESERVE</span><output class="cvf-value" data-cvf="reserve">—</output></div>
    </div>
    <output class="cvf-band" data-cvf="route">MASKING · —</output>
    <output class="cvf-terminal" data-cvf="terminal" hidden>LANDING GATE · —</output>
  `;
  const fields = Object.fromEntries(
    [...root.querySelectorAll("[data-cvf]")]
      .map((node) => [node.dataset.cvf, node]),
  );
  mount.appendChild(root);
  let disposed = false;

  const shown = (value, digits = 1) =>
    value === null ? "—" : value.toFixed(digits);
  const update = (state) => {
    if (disposed) return;
    const phase = casevacToken(state?.casevac_phase);
    const quiet = state?.casevac_quiet === true
      || state?.casevac_quiet_active === true
      || phase === "QUIET";
    root.hidden = state?.ready === true || state?.finished === true || quiet;
    const destination = ["OUTBOUND", "DROPOFF_APPROACH", "HANDOFF"]
      .includes(phase)
      ? "CLINIC"
      : phase === "ABORT_RETURN" ? "EXIT" : "PICKUP";
    const bearing = projectedFinite(state, "casevac_target_relative_bearing_deg");
    if (bearing === null) {
      fields.steering.textContent = `${destination} · —`;
    } else {
      const rounded = Math.round(bearing);
      fields.steering.textContent = rounded === 0
        ? `↑ ${destination} · 000°`
        : rounded < 0
          ? `← ${destination} · ${String(Math.abs(rounded)).padStart(3, "0")}°`
          : `${destination} · ${String(rounded).padStart(3, "0")}° →`;
    }

    const masking = casevacToken(state?.casevac_masking_state);
    const maskingAssessed = masking === "MASKED" || masking === "EXPOSED";
    const safeBand = maskingAssessed
      ? state?.casevac_within_safe_masking_band === true
        ? "SAFE BAND"
        : "OUTSIDE BAND"
      : "BAND NOT ASSESSED";
    const safeMinM = projectedFinite(state, "casevac_safe_band_min_agl_m");
    const safeMaxM = projectedFinite(state, "casevac_safe_band_max_agl_m");
    fields.route.textContent = `${readableCasevacToken(masking).toUpperCase()} · ${safeBand} · ${shown(safeMinM, 0)}–${shown(safeMaxM, 0)} M`;
    fields.route.dataset.state = masking === "EXPOSED"
      ? "EXPOSED"
      : safeBand === "OUTSIDE BAND" ? "OUTSIDE" : masking;

    const aglM = projectedFinite(state, "casevac_agl_m");
    fields.height.textContent = aglM === null
      ? "—"
      : `${shown(aglM, 0)} M`;

    const powerMargin = projectedFinite(
      state,
      "casevac_power_margin_fraction",
      "casevac_power_margin_01",
    );
    fields.power.textContent = powerMargin === null
      ? "—"
      : `${(powerMargin * 100).toFixed(0)}%`;
    fields.power.dataset.state = casevacToken(state?.casevac_power_margin_state);

    const destinationReserveKwh = projectedFinite(
      state,
      "casevac_destination_reserve_kwh",
    );
    const destinationReserveMin = projectedFinite(
      state,
      "casevac_destination_reserve_min",
    );
    fields.reserve.textContent = destinationReserveMin === null
      ? "—"
      : `${shown(destinationReserveMin, 1)} MIN`;
    fields.reserve.dataset.state = destinationReserveKwh !== null
      && destinationReserveKwh < 0
      ? "LOW"
      : "";

    const lateral = projectedFinite(state, "casevac_lateral_speed_mps");
    fields.groundspeed.textContent = lateral === null
      ? "—"
      : `${shown(lateral, 1)} M/S`;
    const vertical = projectedFinite(state, "casevac_vertical_speed_mps");
    const radius = projectedFinite(state, "casevac_lz_enter_radius_m");
    const lateralLimit = projectedFinite(
      state,
      "casevac_lz_max_lateral_speed_mps",
    );
    const verticalLimit = projectedFinite(
      state,
      "casevac_lz_max_abs_vertical_speed_mps",
    );
    const terminal = [
      "PICKUP_APPROACH",
      "LOADING",
      "DROPOFF_APPROACH",
      "HANDOFF",
    ].includes(phase);
    fields.terminal.hidden = !terminal;
    fields.terminal.textContent = `LANDING · V ${shown(vertical, 2)} · R ${shown(radius, 0)} M · MAX ${shown(lateralLimit, 2)} / ${shown(verticalLimit, 2)} M/S`;
  };
  return Object.freeze({
    element: root,
    update,
    dispose() {
      if (disposed) return;
      disposed = true;
      root.remove();
    },
  });
}

function aircraftAlive(state, terminalField, fallback) {
  const terminal = state?.[terminalField];
  if (typeof terminal === "string" && terminal.length > 0) return terminal === "FLYING";
  return fallback;
}

function assetErrorText(error) {
  if (!error) return null;
  const code = error.code ? `[${error.code}] ` : "";
  return `${code}${error.message ?? String(error)}`;
}

class PresentationAssetManager {
  constructor(renderer, scene, camera) {
    this.renderer = renderer;
    this.scene = scene;
    this.camera = camera;
    this.activePack = null;
    this.activePackKey = "";
    this.requestedPackKey = "";
    this.loadedPacks = new Map();
    this.dynamicSlots = new Set();
    this.packEpoch = 0;
    this.lastError = null;
    this.lastState = null;
    this.requested = {
      snapshotSchemaVersion: "",
      packId: "",
      packVersion: "",
      packUri: "",
      presentationProfileId: "",
      visualProfileId: "",
      assetProfileId: "",
      assetManifestId: "",
      playerEntityId: "",
      playerPresentationId: "",
      cockpitPresentationId: "",
      banditEntityId: "",
      banditPresentationId: DEFAULT_TARGET_PRESENTATION_ID,
      supportPresentationId: "",
      carrierEntityId: "",
      carrierPresentationId: DEFAULT_CARRIER_PRESENTATION_ID,
      escortEntityId: "",
      escortPresentationId: DEFAULT_ESCORT_PRESENTATION_ID,
    };

    this.cockpitSlot = this.createSlot("cockpit", DEFAULT_COCKPIT_PRESENTATION_ID,
      createHiddenPresentation);
    this.playerExteriorSlot = this.createSlot("player-exterior", DEFAULT_PLAYER_PRESENTATION_ID,
      createDrone);
    this.targetSlot = this.createSlot("target", DEFAULT_TARGET_PRESENTATION_ID, createDrone);
    // The second aircraft of a formation wave. Same presentation as the primary — it is the same
    // kind of jet — but its own slot so both can be drawn at once.
    this.wingmanSlot = this.createSlot("wingman", DEFAULT_TARGET_PRESENTATION_ID, createDrone);
    this.wingman2Slot = this.createSlot("wingman-2", DEFAULT_TARGET_PRESENTATION_ID, createDrone);
    this.wingman3Slot = this.createSlot("wingman-3", DEFAULT_TARGET_PRESENTATION_ID, createDrone);
    this.rapierGunDroneSlot = this.createSlot("rapier-gun-drone",
      RAPIER_GUN_DRONE_PRESENTATION_ID, createRapierGunDrone);
    this.carrierSlot = this.createSlot("carrier", DEFAULT_CARRIER_PRESENTATION_ID, createCarrier);
    this.escortSlot = this.createSlot("escort", DEFAULT_ESCORT_PRESENTATION_ID,
      createHiddenPresentation);
    this.cockpitSlot.root.visible = false;
    this.playerExteriorSlot.root.visible = false;
    this.targetSlot.root.visible = false;
    this.wingmanSlot.root.visible = false;
    this.wingman2Slot.root.visible = false;
    this.wingman3Slot.root.visible = false;
    this.rapierGunDroneSlot.root.visible = false;
    this.carrierSlot.root.visible = false;
    this.escortSlot.root.visible = false;

    this.runtime = null;
    try {
      this.runtime = createThreeR160AssetRegistry({
        renderer,
        baseUrl: document.baseURI,
        fallbackFactories: new Map([
          ["procedural://fighter/current", (context) => createDrone(context)],
          ["procedural://cockpit/current", () => createHiddenPresentation()],
          ["procedural://carrier/current", (context) => createCarrier(context)],
          ["procedural://platform/escort/current", () => createHiddenPresentation()],
        ]),
        registryOptions: { logger: console },
      });
    } catch (error) {
      this.lastError = assetErrorText(error);
      console.warn("Graphics asset runtime unavailable; procedural presentation remains active.", error);
    }
  }

  createSlot(name, presentationId, fallbackFactory, parent = this.scene) {
    const root = new THREE.Group();
    root.name = `Presentation_${name}`;
    parent.add(root);
    const slot = {
      name,
      root,
      entityId: "",
      presentationId,
      fallbackFactory,
      object: null,
      instance: null,
      activeKey: "",
      pendingKey: "",
      failedKey: "",
      epoch: 0,
      error: null,
      semanticAnchorNodes: new Map(),
      boundingSphereDiameterMetres: null,
      lodWorldScale: new THREE.Vector3(1, 1, 1),
    };
    this.showCompatibility(slot);
    return slot;
  }

  createDynamicSlot(name, presentationId, entityId, fallbackFactory, parent = this.scene) {
    const remoteAssetPolicy = new RemoteAssetResolutionPolicy(presentationId, entityId);
    const slot = this.createSlot(name, remoteAssetPolicy.presentationId, fallbackFactory, parent);
    slot.dynamic = true;
    slot.remoteAssetPolicy = remoteAssetPolicy;
    slot.root.visible = true;
    this.dynamicSlots.add(slot);
    this.setPresentation(slot, remoteAssetPolicy.presentationId, remoteAssetPolicy.entityId);
    return slot;
  }

  updateDynamicSlot(slot, presentationId, entityId, projectedPixelHeight) {
    if (!this.dynamicSlots.has(slot)) return false;
    // Entity identity is continuity/diagnostic truth, not an asset-cache key. A remote peer may
    // legitimately begin another sortie (and is not trusted enough to make that an allocation
    // primitive), so only a presentation change replaces the visual instance.
    const policyUpdate = slot.remoteAssetPolicy.update(presentationId, entityId);
    if (policyUpdate.presentationChanged) {
      this.setPresentation(slot, policyUpdate.presentationId, policyUpdate.entityId);
    } else {
      slot.entityId = policyUpdate.entityId;
    }
    slot.projectedPixelHeight = Number.isFinite(projectedPixelHeight)
      ? Math.max(0, projectedPixelHeight)
      : Number.POSITIVE_INFINITY;
    // A newly received contact has no camera range until its first presentation update. Keep the
    // cheap procedural fallback for that one frame instead of treating an unknown range as
    // Infinity and needlessly requesting the hero LOD.
    if (!Number.isFinite(projectedPixelHeight)) return true;
    this.resolveSlot(slot, { preload: true });
    return true;
  }

  async releaseDynamicSlot(slot) {
    if (!this.dynamicSlots.delete(slot)) return;
    slot.epoch += 1;
    slot.root.removeFromParent();
    const instance = slot.instance;
    const object = slot.object;
    slot.instance = null;
    slot.object = null;
    if (instance) await Promise.resolve(instance.release()).catch(() => undefined);
    else if (object) disposeSceneResources(object);
  }

  compatibilityFactory(slot) {
    return COMPATIBILITY_PRESENTATION_FACTORIES.get(slot.presentationId) ?? slot.fallbackFactory;
  }

  qualitySettings() {
    const tiers = this.activePack?.profile?.qualityTiers;
    return Array.isArray(tiers)
      ? tiers.find((tier) => tier?.id === VISUAL_QUALITY.tier)?.settings ?? {}
      : {};
  }

  prepareObject(object) {
    const settings = this.qualitySettings();
    const anisotropy = Math.min(
      Math.max(1, Number(settings.anisotropy) || 1),
      Math.max(1, Number(this.renderer.capabilities?.getMaxAnisotropy?.()) || 1),
    );
    object.traverse?.((child) => {
      if (!child.isMesh) return;
      const materials = Array.isArray(child.material) ? child.material : [child.material];
      const transparent = materials.some((material) => material
        && (material.transparent === true || Number(material.opacity) < 0.999));
      for (const material of materials) {
        if (!material) continue;
        for (const property of [
          "map", "normalMap", "roughnessMap", "metalnessMap", "aoMap", "emissiveMap",
          "alphaMap",
        ]) {
          const texture = material[property];
          if (texture?.isTexture && texture.anisotropy !== anisotropy) {
            texture.anisotropy = anisotropy;
            texture.needsUpdate = true;
          }
        }
      }
      child.castShadow = child.userData?.noShadow !== true && !transparent;
      child.receiveShadow = true;
    });
    return object;
  }

  releaseDetached(instance, object) {
    try {
      if (instance) {
        void Promise.resolve(instance.release()).catch((error) => {
          console.warn("Graphics asset instance release failed.", error);
        });
      } else if (object) {
        disposeSceneResources(object);
      }
    } catch (error) {
      console.warn("Graphics asset cleanup failed.", error);
    }
  }

  swap(slot, object, metadata) {
    const previousInstance = slot.instance;
    const previousObject = slot.object;
    slot.root.clear();
    slot.object = this.prepareObject(object);
    const localBounds = new THREE.Box3().setFromObject(slot.object);
    const localSize = new THREE.Vector3();
    localBounds.getSize(localSize);
    const localDiameter = localBounds.isEmpty()
      ? 0
      : boundingSphereDiameterFromSize(localSize);
    slot.boundingSphereDiameterMetres = Number.isFinite(localDiameter) && localDiameter > 0
      ? localDiameter
      : null;
    slot.semanticAnchorNodes = new Map(
      (Array.isArray(metadata.descriptor?.anchors) ? metadata.descriptor.anchors : [])
        .filter((anchor) => typeof anchor?.id === "string" && typeof anchor?.node === "string")
        .map((anchor) => [anchor.id, anchor.node]),
    );
    slot.instance = metadata.instance ?? null;
    slot.activeKey = metadata.key;
    slot.pendingKey = "";
    slot.failedKey = "";
    slot.error = null;
    slot.root.add(slot.object);
    // Runtime platform updates pose the stable slot root, while compatibility factories attach
    // their authored interaction hooks to the object placed inside it. Mirror the fixed-strip
    // recovery hook onto the stable root so live wire highlighting reaches the exact procedural
    // 5.2 m meshes instead of falling back to a second overlay.
    if (slot.object.userData?.fixedStripRecoveryPresentation) {
      slot.root.userData.fixedStripRecoveryPresentation =
        slot.object.userData.fixedStripRecoveryPresentation;
    } else {
      delete slot.root.userData.fixedStripRecoveryPresentation;
    }
    if (slot.object.userData?.launchFx) {
      slot.root.userData.launchFx = slot.object.userData.launchFx;
    } else {
      delete slot.root.userData.launchFx;
    }
    if (previousObject !== slot.object) this.releaseDetached(previousInstance, previousObject);
  }

  showCompatibility(slot) {
    const identity = "shared-presentation";
    const key = `compatibility:${slot.presentationId}:${identity}`;
    if (slot.activeKey === key && slot.object) return;
    const factory = this.compatibilityFactory(slot);
    try {
      this.swap(slot, factory(), { key, instance: null });
    } catch (error) {
      slot.error = assetErrorText(error);
      this.lastError = slot.error;
      console.warn(`Compatibility visual failed for ${slot.presentationId}.`, error);
    }
  }

  setPresentation(slot, presentationId, entityId) {
    if (slot.presentationId === presentationId) {
      // A target promotion changes authority identity, not the aircraft geometry. Preserve the
      // slot's already-built model, shaders and pending load until its presentation changes.
      slot.entityId = entityId;
      return;
    }
    slot.presentationId = presentationId;
    slot.entityId = entityId;
    slot.epoch += 1;
    slot.pendingKey = "";
    slot.failedKey = "";
    this.showCompatibility(slot);
  }

  packRequest(state) {
    const packId = projectedId(state.pack_id, projectedId(state.content_pack_id));
    const packVersion = projectedId(state.pack_version);
    const explicitUri = projectedId(state.content_pack_uri);
    const relativeUri = explicitUri || STAGED_PACK_URLS[packId] || "";
    let packUri = relativeUri ? new URL(relativeUri, document.baseURI).href : "";
    if (packUri && packVersion) {
      const packUrl = new URL(packUri);
      if (packUrl.origin === window.location.origin) {
        packUrl.searchParams.set("packVersion", packVersion);
        packUri = packUrl.href;
      }
    }
    const snapshotSchemaVersion = projectedId(state.snapshot_schema_version);
    const presentationProfileId = projectedId(state.presentation_profile_id);
    const visualProfileId = projectedId(state.visual_profile_id);
    const assetProfileId = projectedId(state.asset_profile_id);
    const assetManifestId = projectedId(state.asset_manifest_id);
    return {
      snapshotSchemaVersion,
      packId,
      packVersion,
      packUri,
      presentationProfileId,
      visualProfileId,
      assetProfileId,
      assetManifestId,
      key: packUri ? [
        snapshotSchemaVersion,
        packId,
        packVersion,
        presentationProfileId,
        visualProfileId,
        assetProfileId,
        assetManifestId,
        packUri,
      ].join("|") : "",
    };
  }

  invalidatePackInstances() {
    for (const slot of [
      this.cockpitSlot,
      this.playerExteriorSlot,
      this.targetSlot,
      this.wingmanSlot,
      this.wingman2Slot,
      this.wingman3Slot,
      this.rapierGunDroneSlot,
      this.carrierSlot,
      this.escortSlot,
      ...this.dynamicSlots,
    ]) {
      slot.epoch += 1;
      slot.pendingKey = "";
      slot.failedKey = "";
      slot.remoteAssetPolicy?.resetDescriptorFailure();
      this.showCompatibility(slot);
    }
  }

  requestPack(state) {
    const request = this.packRequest(state);
    this.requested.snapshotSchemaVersion = request.snapshotSchemaVersion;
    this.requested.packId = request.packId;
    this.requested.packVersion = request.packVersion;
    this.requested.packUri = request.packUri;
    this.requested.presentationProfileId = request.presentationProfileId;
    this.requested.visualProfileId = request.visualProfileId;
    this.requested.assetProfileId = request.assetProfileId;
    this.requested.assetManifestId = request.assetManifestId;
    if (request.key === this.requestedPackKey) return;

    this.requestedPackKey = request.key;
    this.activePack = null;
    this.activePackKey = "";
    this.invalidatePackInstances();
    const epoch = ++this.packEpoch;
    if (!request.key || !this.runtime) return;

    const cached = this.loadedPacks.get(request.key);
    if (cached) {
      this.activatePack(cached, request, epoch);
      return;
    }

    void this.runtime.registry.loadPack(request.packUri, {
      activate: false,
      profileId: request.presentationProfileId || undefined,
    })
      .then((pack) => {
        if (epoch !== this.packEpoch) return;
        this.loadedPacks.set(request.key, pack);
        this.activatePack(pack, request, epoch);
      })
      .catch((error) => {
        if (epoch !== this.packEpoch) return;
        this.lastError = assetErrorText(error);
        console.warn(`Content pack ${request.packId || request.packUri} could not be loaded; using procedural presentation.`, error);
      });
  }

  activatePack(pack, request, epoch) {
    if (epoch !== this.packEpoch || request.key !== this.requestedPackKey) return;
    const identities = [
      ["snapshot schema", request.snapshotSchemaVersion, pack.compatibility?.snapshotSchemaVersion],
      ["pack", request.packId, pack.id],
      ["pack version", request.packVersion, pack.packVersion],
      ["presentation profile", request.presentationProfileId, pack.profile?.presentationProfileId],
      ["visual profile", request.visualProfileId, pack.profile?.id],
      ["asset profile", request.assetProfileId, pack.profile?.assetProfile?.id],
      ["asset manifest", request.assetManifestId, pack.manifest?.id],
    ];
    for (const [label, expected, actual] of identities) {
      if (expected && actual !== expected) {
        this.lastError = `Loaded ${label} ${actual ?? "(none)"} does not match projected ${label} ${expected}.`;
        return;
      }
    }
    this.runtime.registry.activatePack(pack);
    this.activePack = pack;
    this.activePackKey = request.key;
    this.lastError = null;
    this.resolveVisibleSlots();
  }

  projectedPixels(slot, descriptor) {
    if (slot.dynamic && Number.isFinite(slot.projectedPixelHeight)) {
      return slot.projectedPixelHeight;
    }
    const state = this.lastState;
    if (!state) return Number.POSITIVE_INFINITY;
    let distance = Number.POSITIVE_INFINITY;
    const extensionBounds = descriptor?.extensions?.boundsMetres;
    const declaredDiameter = Array.isArray(extensionBounds)
      && extensionBounds.length >= 3
      && extensionBounds.slice(0, 3).every((value) => Number.isFinite(Number(value)) && Number(value) >= 0)
      ? boundingSphereDiameterFromSize(extensionBounds)
      : null;
    let localDiameter = Number(slot.boundingSphereDiameterMetres ?? declaredDiameter);
    if (!Number.isFinite(localDiameter) || localDiameter <= 0) {
      localDiameter = slot.name === "carrier" ? 255 : 16;
    }
    slot.root.updateWorldMatrix(true, false);
    const rootWorldScale = slot.root.getWorldScale(slot.lodWorldScale);
    const worldDiameter = localDiameter * maximumAxisScale(rootWorldScale);
    if (slot.name === "target") {
      distance = Number(state.range_m);
    } else if (slot.name === "carrier" && [state.px, state.py, state.pz, state.cx, state.cy, state.cz]
      .every(Number.isFinite)) {
      distance = Math.hypot(state.cx - state.px, state.cy - state.py, state.cz - state.pz);
    }
    if (!Number.isFinite(distance) || distance < 0) return Number.POSITIVE_INFINITY;
    return estimateProjectedPixelHeight({
      worldHeight: worldDiameter,
      distance,
      verticalFovRadians: THREE.MathUtils.degToRad(this.camera.fov),
      viewportHeight: Math.max(1, this.renderer.domElement.clientHeight || window.innerHeight),
    });
  }

  lodSelectionPixels(projectedPixelHeight) {
    if (!Number.isFinite(projectedPixelHeight)) return projectedPixelHeight;
    const bias = Number(this.qualitySettings().lodBias) || 0;
    return projectedPixelHeight * (2 ** -bias);
  }

  resolveSlot(slot, { preload = false } = {}) {
    if (ABSTRACT_ONLY_PRESENTATION_IDS.has(slot.presentationId)) return;
    if (!this.activePack || !this.runtime || (!slot.root.visible && !preload)) return;
    const registry = this.runtime.registry;
    const descriptorScope = {
      packId: this.activePack.id,
      profileId: this.activePack.profile.id,
    };
    const descriptorFailureKey = [
      "descriptor",
      descriptorScope.packId,
      descriptorScope.profileId,
      slot.presentationId,
    ].join(":");
    if (slot.remoteAssetPolicy
      ? !slot.remoteAssetPolicy.shouldAttemptDescriptor(descriptorScope)
      : slot.failedKey === descriptorFailureKey) return;
    let descriptor;
    try {
      descriptor = registry.getAssetDescriptor(slot.presentationId, { pack: this.activePack });
    } catch (error) {
      const message = assetErrorText(error);
      this.showCompatibility(slot);
      // Unknown/unbound presentation IDs remain on their compatibility visual without throwing
      // again every render frame. Pack invalidation or a presentation change clears failedKey.
      slot.remoteAssetPolicy?.rememberDescriptorFailure(descriptorScope);
      slot.failedKey = descriptorFailureKey;
      slot.error = message;
      this.lastError = message;
      return;
    }

    const projectedPixelHeight = this.projectedPixels(slot, descriptor);
    const lodPixelHeight = this.lodSelectionPixels(projectedPixelHeight);
    let lod = null;
    if (descriptor.kind === "gltf") {
      try {
        lod = registry.selectLod(slot.presentationId, lodPixelHeight, {
          pack: this.activePack,
          currentLod: slot.instance?.lod ?? null,
        });
      } catch (error) {
        const message = assetErrorText(error);
        this.showCompatibility(slot);
        slot.error = message;
        this.lastError = message;
        return;
      }
    }
    const assetIdentity = lod?.uri ?? descriptor.fallback ?? descriptor.id;
    const instanceIdentity = slot.name; // One retained visual per stable presentation slot.
    const key = slot.remoteAssetPolicy
      ? slot.remoteAssetPolicy.registryInstanceKey(descriptorScope, assetIdentity)
      : `registry:${this.activePack.id}:${this.activePack.profile.id}:${slot.presentationId}:${instanceIdentity}:${assetIdentity}`;
    if (slot.activeKey === key) {
      if (slot.pendingKey && slot.pendingKey !== key) {
        slot.epoch += 1;
        slot.pendingKey = "";
      }
      return;
    }
    if (slot.pendingKey === key || slot.failedKey === key) return;
    const epoch = ++slot.epoch;
    slot.pendingKey = key;
    slot.error = null;
    void registry.instantiate(slot.presentationId, {
      pack: this.activePack,
      projectedPixelHeight: lodPixelHeight,
      currentLod: lod,
    }).then((instance) => {
      if (epoch !== slot.epoch || this.activePackKey !== this.requestedPackKey) {
        return Promise.resolve(instance.release());
      }
      this.swap(slot, instance.scene, { key, instance, descriptor });
      return undefined;
    }).catch((error) => {
      if (epoch !== slot.epoch) return;
      const message = assetErrorText(error);
      console.warn(`Asset resolution failed for ${slot.presentationId}; compatibility visual retained.`, error);
      this.showCompatibility(slot);
      slot.pendingKey = "";
      slot.failedKey = key;
      slot.error = message;
      this.lastError = message;
    });
  }

  resolveVisibleSlots() {
    // The exterior is hidden in the cockpit, but must be ready before the first incident replay.
    // Loading it here prevents a replay from beginning on the compatibility mesh and swapping
    // models halfway through the recorded lesson.
    this.resolveSlot(this.playerExteriorSlot, { preload: true });
    this.resolveSlot(this.cockpitSlot);
    this.resolveSlot(this.targetSlot);
    if (this.wingmanSlot.root.visible) this.resolveSlot(this.wingmanSlot);
    if (this.wingman2Slot.root.visible) this.resolveSlot(this.wingman2Slot);
    if (this.wingman3Slot.root.visible) this.resolveSlot(this.wingman3Slot);
    if (this.rapierGunDroneSlot.root.visible) this.resolveSlot(this.rapierGunDroneSlot);
    this.resolveSlot(this.carrierSlot);
    this.resolveSlot(this.escortSlot);
    for (const slot of this.dynamicSlots) {
      if (Number.isFinite(slot.projectedPixelHeight)) this.resolveSlot(slot, { preload: true });
    }
  }

  semanticAnchor(slot, semanticId) {
    if (!slot?.object) return null;
    const nodeName = slot.semanticAnchorNodes?.get(semanticId);
    return typeof nodeName === "string" && nodeName.length > 0
      ? slot.object.getObjectByName(nodeName)
      : null;
  }

  sync(state, { liveChase = false } = {}) {
    this.lastState = state;
    this.requested.playerEntityId = projectedId(state.player_entity_id);
    this.requested.playerPresentationId = projectedId(state.player_presentation_id);
    this.requested.cockpitPresentationId = projectedId(state.cockpit_presentation_id);
    this.requested.banditEntityId = projectedId(state.bandit_entity_id);
    this.requested.banditPresentationId = projectedId(
      state.bandit_presentation_id,
      DEFAULT_TARGET_PRESENTATION_ID,
    );
    this.requested.supportPresentationId = projectedId(state.support_presentation_id);
    this.requested.carrierEntityId = projectedId(state.carrier_entity_id);
    this.requested.carrierPresentationId = projectedId(
      state.carrier_presentation_id,
      DEFAULT_CARRIER_PRESENTATION_ID,
    );
    this.requested.escortEntityId = state.carrier === true
      ? `${this.requested.carrierEntityId || "entity.carrier"}.escort.1`
      : "";
    this.requested.escortPresentationId = DEFAULT_ESCORT_PRESENTATION_ID;
    this.setPresentation(
      this.cockpitSlot,
      this.requested.cockpitPresentationId || DEFAULT_COCKPIT_PRESENTATION_ID,
      this.requested.playerEntityId,
    );
    this.setPresentation(
      this.playerExteriorSlot,
      this.requested.playerPresentationId || DEFAULT_PLAYER_PRESENTATION_ID,
      this.requested.playerEntityId,
    );
    this.setPresentation(
      this.targetSlot,
      this.requested.banditPresentationId,
      this.requested.banditEntityId,
    );
    this.setPresentation(
      this.wingmanSlot,
      this.requested.banditPresentationId,
      `${this.requested.banditEntityId}.wingman.1`,
    );
    this.setPresentation(
      this.wingman2Slot,
      this.requested.banditPresentationId,
      `${this.requested.banditEntityId}.wingman.2`,
    );
    this.setPresentation(
      this.wingman3Slot,
      this.requested.banditPresentationId,
      `${this.requested.banditEntityId}.wingman.3`,
    );
    this.setPresentation(
      this.rapierGunDroneSlot,
      RAPIER_GUN_DRONE_PRESENTATION_ID,
      `${this.requested.playerEntityId || "entity.player"}.gun-drone.1`,
    );
    this.setPresentation(
      this.carrierSlot,
      this.requested.carrierPresentationId,
      this.requested.carrierEntityId,
    );
    this.setPresentation(
      this.escortSlot,
      this.requested.escortPresentationId,
      this.requested.escortEntityId,
    );
    const replayExternal = state.replay_external === true;
    const externalView = replayExternal || liveChase === true;
    this.cockpitSlot.root.visible = PRODUCTION_AUTHORED_COCKPIT_ENABLED
      && !externalView
      && this.requested.cockpitPresentationId !== "";
    this.playerExteriorSlot.root.visible = (replayExternal
      && String(state.replay_camera || "CHASE") !== "COCKPIT")
      || liveChase === true;
    this.targetSlot.root.visible = opponentPresentationAllowed(state)
      && state.opponent_body_present !== false;
    // Admission gate for asset resolution, not merely a draw toggle: a 1v1 wave must not pay for
    // a second aircraft's assets at all.
    const opponentAssetsAllowed = opponentPresentationAllowed(state);
    this.wingmanSlot.root.visible = opponentAssetsAllowed && state.w1_present === 1;
    this.wingman2Slot.root.visible = opponentAssetsAllowed && state.w2_present === 1;
    this.wingman3Slot.root.visible = opponentAssetsAllowed && state.w3_present === 1;
    this.rapierGunDroneSlot.root.visible = !isCasevacState(state)
      && state.rd1_present === 1;
    this.carrierSlot.root.visible = state.recovery_platform === true;
    // A hidden decorative escort must not even enter asset resolution: visibility here is the
    // resolver's admission gate, not merely a later draw toggle in FlightView.update().
    this.escortSlot.root.visible = PRODUCTION_ESCORT_PRESENTATION_ENABLED
      && state.carrier === true;
    this.requestPack(state);
    this.resolveVisibleSlots();
  }

  slotDiagnostics(slot) {
    const instance = slot.instance;
    return Object.freeze({
      entityId: slot.entityId || null,
      presentationId: slot.presentationId,
      assetId: instance?.assetId ?? null,
      source: instance ? "registry" : "compatibility",
      fallback: instance?.fallback ?? true,
      fallbackKey: instance?.fallbackKey ?? (slot.object ? `compatibility:${slot.presentationId}` : null),
      lod: instance?.lod?.id ?? null,
      boundingSphereDiameterMetres: slot.boundingSphereDiameterMetres,
      pending: slot.pendingKey !== "",
      error: slot.error,
    });
  }

  diagnostics() {
    const cache = this.runtime?.registry.cacheStats() ?? null;
    return Object.freeze({
      requested: Object.freeze({ ...this.requested }),
      loadedPackId: this.activePack?.id ?? null,
      loadedPackVersion: this.activePack?.packVersion ?? null,
      loadedPresentationProfileId: this.activePack?.profile?.presentationProfileId ?? null,
      loadedProfileId: this.activePack?.profile?.id ?? null,
      loadedAssetProfileId: this.activePack?.profile?.assetProfile?.id ?? null,
      loadedManifestId: this.activePack?.manifest?.id ?? null,
      player: Object.freeze({
        entityId: this.requested.playerEntityId || null,
        presentationId: this.requested.playerPresentationId || null,
        cockpit: this.slotDiagnostics(this.cockpitSlot),
        exterior: this.slotDiagnostics(this.playerExteriorSlot),
      }),
      target: this.slotDiagnostics(this.targetSlot),
      carrier: this.slotDiagnostics(this.carrierSlot),
      escort: this.slotDiagnostics(this.escortSlot),
      supportPresentationId: this.requested.supportPresentationId || null,
      cache: cache ? Object.freeze({ ...cache }) : null,
      error: this.lastError,
    });
  }

  async dispose() {
    this.packEpoch += 1;
    for (const slot of [
      this.cockpitSlot,
      this.playerExteriorSlot,
      this.targetSlot,
      this.wingmanSlot,
      this.wingman2Slot,
      this.wingman3Slot,
      this.rapierGunDroneSlot,
      this.carrierSlot,
      this.escortSlot,
      ...this.dynamicSlots,
    ]) {
      slot.epoch += 1;
      slot.root.removeFromParent();
      const instance = slot.instance;
      const object = slot.object;
      slot.instance = null;
      slot.object = null;
      if (instance) await Promise.resolve(instance.release()).catch(() => undefined);
      else if (object) disposeSceneResources(object);
    }
    this.dynamicSlots.clear();
    const runtime = this.runtime;
    this.runtime = null;
    if (runtime) await runtime.dispose();
  }
}

function createRemoteCallsignSprite(callsign, hostile = false) {
  const canvas = document.createElement("canvas");
  canvas.width = 256;
  canvas.height = 48;
  const context = canvas.getContext("2d");
  context.clearRect(0, 0, canvas.width, canvas.height);
  context.fillStyle = "rgba(2, 12, 18, .72)";
  context.fillRect(0, 4, canvas.width, 40);
  context.strokeStyle = hostile ? "rgba(255, 92, 72, .82)" : "rgba(77, 255, 136, .68)";
  context.lineWidth = 2;
  context.strokeRect(1, 5, canvas.width - 2, 38);
  context.fillStyle = hostile ? "#ffe1db" : "#d9ffe5";
  context.font = "700 23px ui-monospace, SFMono-Regular, Menlo, monospace";
  context.textAlign = "center";
  context.textBaseline = "middle";
  context.fillText(callsign, canvas.width / 2, canvas.height / 2 + 1, canvas.width - 14);
  const texture = new THREE.CanvasTexture(canvas);
  texture.colorSpace = THREE.SRGBColorSpace;
  const material = new THREE.SpriteMaterial({
    map: texture,
    transparent: true,
    depthWrite: false,
    depthTest: true,
    opacity: 0.86,
  });
  const sprite = new THREE.Sprite(material);
  sprite.position.set(0, 8.5, 0);
  sprite.scale.set(22, 4.125, 1);
  sprite.userData.disposeRemoteLabel = () => {
    texture.dispose();
    material.dispose();
  };
  return sprite;
}

class RemoteAircraftManager {
  constructor(scene, presentationAssets, renderer, camera) {
    this.scene = scene;
    this.presentationAssets = presentationAssets;
    this.renderer = renderer;
    this.camera = camera;
    this.aircraft = new Map();
    this.forward = new THREE.Vector3();
    this.up = new THREE.Vector3();
    this.right = new THREE.Vector3();
    this.zAxis = new THREE.Vector3();
    this.matrix = new THREE.Matrix4();
  }

  create(contact, kind) {
    const contactId = kind === "bogey" ? contact.bogeyId : contact.playerId;
    const projection = projectRemoteContact(contact);
    const root = new THREE.Group();
    root.name = `${kind === "bogey" ? "WorldBogey" : "RemoteAircraft"}_${contactId}`;
    const label = createRemoteCallsignSprite(contact.callsign, kind === "bogey");
    root.add(label);
    this.scene.add(root);
    const slot = this.presentationAssets.createDynamicSlot(
      `remote-${kind}-${contactId}`,
      projection.presentationId,
      projection.entityId ?? contactId,
      () => createDrone(kind === "player" ? { parameters: { livery: "navy-blue" } } : undefined),
      root,
    );
    const distantContact = createDistantAircraftImpostor(THREE, {
      coreColor: kind === "bogey" ? 0x170706 : 0x06140b,
      edgeColor: kind === "bogey" ? 0xff5c48 : 0x4dff88,
    });
    this.scene.add(distantContact.object3d);
    const entry = {
      root,
      slot,
      label,
      distantContact,
      contactId,
      kind,
      callsign: contact.callsign,
      sequence: -1,
      targetPosition: new THREE.Vector3(),
      targetQuaternion: new THREE.Quaternion(),
      initialised: false,
      alive: true,
      bodyPresent: true,
      terminalState: "FLYING",
      impactSurface: "NONE",
      phase: "ACTIVE",
      missionId: "mission.unknown",
      presentationId: projection.presentationId,
      entityId: null,
      streamId: null,
      continuityKey: null,
    };
    this.aircraft.set(contactId, entry);
    return entry;
  }

  setTarget(entry, contact) {
    const projection = projectRemoteContact(contact);
    const resetInterpolation = shouldResetRemoteInterpolation(entry.continuityKey, projection);
    entry.targetPosition.set(contact.position[0], contact.position[1], -contact.position[2]);
    this.forward.set(contact.forward[0], contact.forward[1], -contact.forward[2]).normalize();
    this.up.set(contact.up[0], contact.up[1], -contact.up[2]).normalize();
    this.zAxis.copy(this.forward).negate();
    this.right.copy(this.up).cross(this.zAxis).normalize();
    this.matrix.makeBasis(this.right, this.up, this.zAxis);
    entry.targetQuaternion.setFromRotationMatrix(this.matrix).normalize();
    entry.sequence = contact.sequence;
    entry.alive = projection.alive;
    entry.bodyPresent = projection.bodyPresent;
    entry.terminalState = projection.terminalState;
    entry.impactSurface = projection.impactSurface;
    entry.phase = projection.phase;
    entry.missionId = projection.missionId;
    entry.presentationId = projection.presentationId;
    entry.entityId = projection.entityId;
    entry.streamId = projection.streamId;
    entry.continuityKey = projection.continuityKey;
    entry.root.visible = remoteContactVisible(projection);
    this.presentationAssets.updateDynamicSlot(
      entry.slot,
      projection.presentationId,
      projection.entityId ?? entry.contactId,
      entry.slot.projectedPixelHeight,
    );
    if (!entry.initialised || resetInterpolation) {
      entry.root.position.copy(entry.targetPosition);
      entry.root.quaternion.copy(entry.targetQuaternion);
      entry.initialised = true;
      entry.distantContact.reset();
    }
  }

  releaseEntry(entry) {
    entry.root.removeFromParent();
    entry.label.userData.disposeRemoteLabel?.();
    entry.distantContact.dispose();
    return this.presentationAssets.releaseDynamicSlot(entry.slot);
  }

  sync(snapshot, ownPlayerId) {
    const seen = new Set();
    const contacts = [
      ...(snapshot?.players ?? [])
        .filter((player) => player?.playerId !== ownPlayerId)
        .map((contact) => ({ contact, kind: "player", id: contact.playerId })),
      ...(PRODUCTION_NONCOMBAT_WORLD_BOGEYS_VISIBLE ? snapshot?.bogeys ?? [] : [])
        .map((contact) => ({ contact, kind: "bogey", id: contact.bogeyId })),
    ];
    for (const { contact, kind, id } of contacts) {
      if (!contact || !id) continue;
      seen.add(id);
      const entry = this.aircraft.get(id) ?? this.create(contact, kind);
      const continuity = projectRemoteContact(contact).continuityKey;
      if (continuity !== entry.continuityKey || contact.sequence > entry.sequence)
        this.setTarget(entry, contact);
    }
    for (const [playerId, entry] of this.aircraft) {
      if (seen.has(playerId)) continue;
      this.aircraft.delete(playerId);
      void this.releaseEntry(entry);
    }
  }

  update(dt, cameraPosition, { historicalReplay = false } = {}) {
    const blend = 1 - Math.exp(-Math.max(0, dt) * 12);
    for (const entry of this.aircraft.values()) {
      entry.root.visible = remoteContactVisible(entry, { historicalReplay });
      if (!entry.initialised || !entry.bodyPresent) {
        entry.slot.root.visible = false;
        entry.label.visible = false;
        entry.distantContact.reset();
        continue;
      }
      // Keep following current room truth while hidden during replay. When the review ends, live
      // contacts reappear at their current smoothed pose instead of where replay began.
      entry.root.position.lerp(entry.targetPosition, blend);
      entry.root.quaternion.slerp(entry.targetQuaternion, blend);
      const distance = entry.root.position.distanceTo(cameraPosition);
      const diameter = entry.slot.boundingSphereDiameterMetres ?? 12;
      const projectedPixelHeight = estimateProjectedPixelHeight({
        worldHeight: diameter,
        distance,
        verticalFovRadians: THREE.MathUtils.degToRad(this.camera.fov),
        viewportHeight: Math.max(1, this.renderer.domElement.clientHeight || window.innerHeight),
      });
      this.presentationAssets.updateDynamicSlot(
        entry.slot,
        entry.presentationId,
        entry.entityId ?? entry.contactId,
        projectedPixelHeight,
      );
      entry.slot.root.scale.setScalar(1);
      entry.slot.root.updateWorldMatrix(true, false);
      if (!entry.root.visible) {
        entry.slot.root.visible = false;
        entry.label.visible = false;
        entry.distantContact.reset();
        continue;
      }
      const contactPresentation = entry.distantContact.update({
        camera: this.camera,
        renderer: this.renderer,
        target: entry.slot.root,
        targetDiameterMetres: diameter,
        projectedPixels: projectedPixelHeight,
        visible: entry.alive,
        deltaSeconds: dt,
      });
      entry.slot.root.visible = !entry.alive || contactPresentation.modelVisible;
      entry.label.visible = entry.root.visible;
    }
  }

  diagnostics() {
    return Object.freeze({
      rendered: this.aircraft.size,
      pilots: Object.freeze([...this.aircraft.entries()].map(([playerId, entry]) => Object.freeze({
        playerId,
        kind: entry.kind,
        callsign: entry.callsign,
        sequence: entry.sequence,
        alive: entry.alive,
        bodyPresent: entry.bodyPresent,
        terminalState: entry.terminalState,
        impactSurface: entry.impactSurface,
        phase: entry.phase,
        missionId: entry.missionId,
        presentationId: entry.presentationId,
        entityId: entry.entityId,
        streamId: entry.streamId,
        visual: this.presentationAssets.slotDiagnostics(entry.slot),
        distantContact: Object.freeze({ ...entry.distantContact.state }),
      }))),
    });
  }

  async dispose() {
    const releases = [...this.aircraft.values()].map((entry) => this.releaseEntry(entry));
    this.aircraft.clear();
    await Promise.allSettled(releases);
  }
}

class FlightView {
  constructor() {
    this.renderer = new THREE.WebGLRenderer({
      canvas: sceneCanvas,
      antialias: true,
      powerPreference: "high-performance",
      // Rapier/Ukraine need this. With near=0.06 and far=680 km a 24-bit linear depth buffer's
      // world-space LSB is ~400 m at 20 km slant and ~2.5 km at 50 km — larger than the 78 m
      // horizon apron height — so apron/terrain/sea depth-tie into the shattered flicker on tape.
      // Log depth costs early-Z; the high-altitude presentation cost of turning it off is worse.
      logarithmicDepthBuffer: true,
    });
    this.renderer.outputColorSpace = THREE.SRGBColorSpace;
    this.renderer.toneMapping = THREE.ACESFilmicToneMapping;
    this.renderer.toneMappingExposure = 1.02;
    this.renderer.setClearColor(0x020611, 1);
    this.renderer.shadowMap.enabled = true;
    this.renderer.shadowMap.type = THREE.PCFSoftShadowMap;
    // QA seam, same idiom as weekend-ride's __gunsOnlyWeekendRenderInfo: a perf audit has to be
    // able to read draw calls and the live shadow state back out of the running renderer. Without
    // it, "the shadow pass added no draw calls" is indistinguishable from "the shadow pass is not
    // running", which is exactly the question render-architecture stage 1 has to answer.
    globalThis.__gunsRenderInfo = () => Object.freeze({
      calls: this.renderer.info.render.calls,
      triangles: this.renderer.info.render.triangles,
      shadowMapEnabled: this.renderer.shadowMap.enabled,
      sunCastsShadow: this.sun?.castShadow === true,
      shadowMapSize: this.sun?.shadow?.mapSize?.x ?? 0,
      shadowExtentM: this.shadowExtent ?? null,
      shadowCasters: this.shadowCasterCount(),
    });

    // The authored eye point sits inside a 1.5 m-wide cockpit, so the near plane must stay inside
    // the canopy rails and instrument coaming. Logarithmic depth keeps the ocean/apron horizon
    // stable across that clip range.
    this.camera = new THREE.PerspectiveCamera(66, 1, 0.06, 680000);
    this.camera.rotation.order = "YXZ";

    this.scene = new THREE.Scene();
    this.scene.add(this.camera);
    this.casevacScenery = null;
    this.casevacCollisionScenery = null;
    this.casevacRouteLandmarks = null;
    this.casevacMissionUi = null;
    this.casevacFlightFacts = null;
    this.ancaPanel = createAncaPanelPresentation(document);
    this.casevacPresentationKey = "";
    this.lowSpeedLens = neutralLowSpeedLens();
    this.environmentTarget = createLitEnvironment(this.renderer);
    this.scene.environment = this.environmentTarget.texture;
    this.fogLow = new THREE.Color(0x6f8790);
    this.fogHigh = new THREE.Color(0x263d55);
    this.fogColor = this.fogLow.clone();
    this.scene.fog = new THREE.FogExp2(
      this.fogColor,
      fogDensityForVisibility(CLEAR_AIR_VISIBILITY_M),
    );
    this.sky = createDecisionSupportSky();
    this.sea = createDecisionSupportSea();
    this.tacticalClouds = PRODUCTION_SIMULATED_CLOUDS_ENABLED
      ? createTacticalCloudField(THREE, {
        qualityTier: VISUAL_QUALITY.tier,
        sunDirection: SUN_DIRECTION,
        // Keep authoritative weather visible in production without paying the full-resolution
        // overlapping ray-march cost. The volumetric path remains available to an explicit
        // high-end quality mode once it is backed by a production frame-time governor.
        volumetric: false,
      })
      : {
        group: new THREE.Group(),
        update: () => 0,
        configureFromState: () => false,
        beginCloudBreak: () => Object.freeze({ active: false, phase: "disabled" }),
        updateCloudBreak: () => Object.freeze({ active: false, phase: "disabled" }),
        cancelCloudBreak: () => Object.freeze({ active: false, phase: "disabled" }),
        cloudBreakDiagnostics: () => Object.freeze({ active: false, phase: "disabled" }),
        dispose() {},
    };
    this.tacticalClouds.group.name = "AUTHORITATIVE_WEATHER_CLOUDS";
    this.tacticalClouds.group.visible = PRODUCTION_SIMULATED_CLOUDS_ENABLED;
    this.winterPrecipitation = createWinterPrecipitation(THREE, {
      qualityTier: VISUAL_QUALITY.tier,
      name: "AUTHORITATIVE_WINTER_PRECIPITATION",
    });
    // The golden path: where the good approaches live, drawn into the world. A remote pilot has
    // lost peripheral vision, depth perception and seat-of-the-pants, and is judging a landing
    // through a narrow screen -- so the assistance is not a crutch, it replaces cues the airframe
    // removed by being uninhabited.
    this.guidancePath = createGuidancePath(THREE);
    this.firstRunValley = createFirstRunValleyPresentation(THREE, {
      // One terrain draw; the river and road share its geometry/material. The mobile grid remains
      // conservatively recessed inside analytic collision but avoids spending desktop vertex cost
      // on a small, fill-rate-bound screen.
      northSegments: VISUAL_QUALITY.firstRunValleyNorthSegments,
      lateralSegments: VISUAL_QUALITY.firstRunValleyLateralSegments,
      meshRecessM: VISUAL_QUALITY.firstRunValleyMeshRecessM,
    });
    this.scene.add(
      this.sky.mesh,
      this.sea.mesh,
      this.tacticalClouds.group,
      this.winterPrecipitation.points,
      this.firstRunValley.object3d,
      this.guidancePath.object3d,
    );
    this.cloudFogColor = new THREE.Color(0xb8c6c8);
    this.cloudBreakActive = false;
    this.cloudBreakPresentation = this.tacticalClouds.cloudBreakDiagnostics();

    this.ambient = new THREE.HemisphereLight(0xb5cad0, 0x102229, 0.78);
    this.scene.add(this.ambient);
    this.sun = new THREE.DirectionalLight(0xffe2b4, 2.65);
    this.sunTarget = new THREE.Object3D();
    this.scene.add(this.sun, this.sunTarget);
    this.sun.target = this.sunTarget;
    this.sun.shadow.mapSize.set(VISUAL_QUALITY.shadowMapSize, VISUAL_QUALITY.shadowMapSize);
    this.sun.shadow.camera.left = -175;
    this.sun.shadow.camera.right = 175;
    this.sun.shadow.camera.top = 175;
    this.sun.shadow.camera.bottom = -175;
    this.sun.shadow.camera.near = 10;
    this.sun.shadow.camera.far = 3600;
    this.sun.shadow.camera.updateProjectionMatrix();
    this.sun.shadow.bias = -0.00018;
    this.sun.shadow.normalBias = 0.16;

    this.presentationAssets = new PresentationAssetManager(this.renderer, this.scene, this.camera);
    this.cockpitHead = createCockpitHeadPresentation(THREE);
    this.f22CanopyGlass = createF22CanopyGlass(THREE);
    this.periodGunsight = createPeriodGunsight(THREE);
    this.banditContact = createDistantAircraftImpostor(THREE);
    this.scene.add(this.periodGunsight.object3d, this.banditContact.object3d);
    this.scene.add(this.f22CanopyGlass.group);
    this.visualRuntime = null;
    this.directAdaptiveResolution = new AdaptiveResolutionController({
      ...DIRECT_ADAPTIVE_RESOLUTION_CONFIG,
      pixelRatioCap: VISUAL_QUALITY.pixelRatioCap,
      minimumPixelRatio: mobileControls ? 1 : 0.5,
      mode: "combat",
      onChange: (pixelRatio) => this.applyDirectRenderPixelRatio(pixelRatio),
    });
    this.visualRuntimeRequestedKey = "";
    this.visualRuntimeEpoch = 0;
    this.visualRuntimeError = null;
    this.visualRuntimeTransitions = new AsyncTransitionQueue();
    this.packEnvironmentAdapter = null;
    this.packEffectsAdapter = null;
    this.disposed = false;
    this.remoteAircraft = new RemoteAircraftManager(
      this.scene,
      this.presentationAssets,
      this.renderer,
      this.camera,
    );
    this.carrierRuntime = createCarrierRuntimePresentation();
    this.conventionalRunway = createConventionalRunwayPresentation();
    this.scene.add(
      this.carrierRuntime.recovery.group,
      this.carrierRuntime.water.group,
      this.conventionalRunway.group,
    );
    this.banditDestruction = createBanditDestruction();
    this.gunEffects = createGunEffects();
    this.aim9Presentation = createAim9Presentation(THREE);
    this.playerDamageSmoke = createDamageSmokeTrail(THREE, {
      name: "PLAYER_DAMAGE_SMOKE",
      capacity: VISUAL_QUALITY.tier === "mobile" ? 32 : 56,
      pixelRatio: Math.min(window.devicePixelRatio || 1, VISUAL_QUALITY.pixelRatioCap),
    });
    this.banditDamageSmoke = createDamageSmokeTrail(THREE, {
      name: "BANDIT_DAMAGE_SMOKE",
      capacity: VISUAL_QUALITY.tier === "mobile" ? 32 : 56,
      pixelRatio: Math.min(window.devicePixelRatio || 1, VISUAL_QUALITY.pixelRatioCap),
    });
    this.playerVortices = createWingtipVortexPair(6.75, 1.35);
    this.banditVortices = createWingtipVortexPair(7.35, 1.85);
    this.scene.add(
      this.banditDestruction,
      this.gunEffects,
      this.aim9Presentation.group,
      this.playerDamageSmoke.points,
      this.banditDamageSmoke.points,
      this.playerVortices.group,
      this.banditVortices.group,
    );

    this.playerPosition = new THREE.Vector3();
    this.playerForward = new THREE.Vector3(0, 0, -1);
    this.playerUp = new THREE.Vector3(0, 1, 0);
    this.playerRight = new THREE.Vector3(1, 0, 0);
    this.playerMuzzleLeftPosition = new THREE.Vector3();
    this.playerMuzzleRightPosition = new THREE.Vector3();
    this.opponentMuzzleLeftPosition = new THREE.Vector3();
    this.opponentMuzzleRightPosition = new THREE.Vector3();
    this.playerQuaternion = new THREE.Quaternion();
    this.externalCameraActive = false;
    this.liveChaseCamera = false;
    this.casevacActive = false;
    this.replayExternalActive = false;
    this.chaseCameraUp = new THREE.Vector3(0, 1, 0);
    this.banditPosition = new THREE.Vector3();
    this.carrierPosition = new THREE.Vector3();
    this.carrierPadlockPosition = new THREE.Vector3();
    this.airfieldPadlockPosition = new THREE.Vector3();
    this.playerDamagePosition = new THREE.Vector3();
    this.banditDamagePosition = new THREE.Vector3();
    this.effectNormal = new THREE.Vector3(0, 1, 0);
    this.leadPipper = new THREE.Vector3();
    this.banditQuaternion = new THREE.Quaternion();
    this.wingmanPosition = new THREE.Vector3();
    this.wingmanQuaternion = new THREE.Quaternion();
    this.wingman2Position = new THREE.Vector3();
    this.wingman2Quaternion = new THREE.Quaternion();
    this.wingman3Position = new THREE.Vector3();
    this.wingman3Quaternion = new THREE.Quaternion();
    this.rapierGunDronePosition = new THREE.Vector3();
    this.rapierGunDroneQuaternion = new THREE.Quaternion();
    this.playerFrame = this.createAttitudeFrame();
    this.banditFrame = this.createAttitudeFrame();
    this.wingmanFrame = this.createAttitudeFrame();
    this.wingman2Frame = this.createAttitudeFrame();
    this.wingman3Frame = this.createAttitudeFrame();
    this.rapierGunDroneFrame = this.createAttitudeFrame();
    this.banditEntityId = "";
    this.playerEntityId = "";
    this.banditWasAlive = true;
    this.banditSplashTime = -1;
    this.banditDestructionForcedUntil = -1;
    this.lastRoundsFired = 0;
    this.lastOpponentRoundsFired = 0;
    this.lastHitCount = 0;
    this.muzzleFlashUntil = -1;
    this.opponentMuzzleFlashUntil = -1;
    this.hitSparkTime = -1;
    this.lastCombatEventSequence = 0;
    this.combatEventStreams = new PresentationEventStreams();
    this.combatPresentationSuppressed = false;
    this.combatEventPosition = new THREE.Vector3();
    this.combatEventVelocity = new THREE.Vector3();
    this.aimPoint = new THREE.Vector3();   // published forward recovery cue, distinct from wire three
    this.approachDirectorPoint = new THREE.Vector3();
    this.approachCueDirection = new THREE.Vector3();
    this.deckFlightPathPoint = new THREE.Vector3();
    this.deckRelativeVelocity = new THREE.Vector3();
    this.localTarget = new THREE.Vector3();
    this.localYawQuaternion = new THREE.Quaternion();
    this.localPitchQuaternion = new THREE.Quaternion();
    this.localGimbalQuaternion = new THREE.Quaternion();
    this.inversePlayerQuaternion = new THREE.Quaternion();
    this.padlockVisualWorldUpCamera = new THREE.Vector3();
    this.padlockVisualInverseCameraQuaternion = new THREE.Quaternion();
    this.padlockVisualRollQuaternion = new THREE.Quaternion();
    this.xAxis = new THREE.Vector3(1, 0, 0);
    this.yAxis = new THREE.Vector3(0, 1, 0);
    this.zAxis = new THREE.Vector3(0, 0, 1);
    this.shadowTargetPosition = new THREE.Vector3();
    this.shadowRight = new THREE.Vector3();
    this.shadowUp = new THREE.Vector3();

    this.hud = createHud(hudCanvas);
    this.hudFrame = {
      state: null,
      camera: this.camera,
      playerPosition: this.playerPosition,
      playerForward: this.playerForward,
      playerUp: this.playerUp,
      playerRight: this.playerRight,
      banditPosition: this.banditPosition,
      banditForward: this.banditFrame.forward,
      // The second aircraft of a formation wave. The HUD needs its own symbology: a pilot who
      // cannot see where the other one is cannot fight two of them.
      wingmanPosition: this.wingmanPosition,
      // Refreshed every frame below. This is only the initial value: the constructor runs before
      // any snapshot exists, and a boolean captured here would stay false forever — which is
      // exactly what hid the wingman's bracket and stopped V falling through to it.
      wingmanPresent: false,
      leadPipper: this.leadPipper,
      aimPoint: null,
      directorPoint: null,
      flightPathPoint: null,
      sensorYaw: 0,
      sensorPitch: 0,
      lookYaw: 0,
      lookPitch: 0,
      padlock: false,
      padlockTarget: "bandit",
      padlockTargetPosition: this.banditPosition,
      padlockTargetEntityId: "",
      padlockPhase: "OFF",
      manualLookActive: false,
      periodGunsightVisible: false,
      triggerHeld: false,
      dt: 0,
      now: 0,
    };
    this.terrainPresentation = null;
    this.terrainPresentationError = null;
    this.terrainPresentationPromise = null;
    this.terrainPresentationKey = null;
    this.terrainPresentationRequestedKey = null;
    this.terrainSceneryEraPromise = null;
    this.terrainPresentationFailureKey = null;
    this.terrainPresentationRetryAtMs = 0;
    this.terrainPresentationRequestEpoch = 0;
    this.terrainPresentationAbortController = null;
    this.terrainMicroRequired = false;
    this.terrainNominalStreamingRadiusM = 64_000;
    this.terrainGovernorSuppressesAmbientScenery = false;
    this.frameGovernorShadowState = null;
    this.resize();
  }

  beginCloudBreakEntry() {
    this.cloudBreakPresentation = this.tacticalClouds.beginCloudBreak();
    this.cloudBreakActive = this.cloudBreakPresentation.active;
    this.tacticalClouds.group.visible = this.cloudBreakActive
      || PRODUCTION_SIMULATED_CLOUDS_ENABLED;
  }

  cancelCloudBreakEntry() {
    if (!this.cloudBreakActive) return;
    this.cloudBreakPresentation = this.tacticalClouds.cancelCloudBreak();
    this.cloudBreakActive = false;
  }

  configureTerrainMission(state = null) {
    this.terrainMicroRequired = state?.terrain_micro_required === true;
    const radiusM = Number(state?.terrain_streaming_radius_m);
    if (Number.isFinite(radiusM) && radiusM >= TERRAIN_INITIAL_WARMUP_RADIUS_M) {
      this.terrainNominalStreamingRadiusM = radiusM;
    }
  }

  applyTerrainFlightPolicy() {
    if (!this.terrainPresentation
        || !Number.isFinite(this.terrainNominalStreamingRadiusM)) return false;
    const retainedLevel = frameGovernor.qualityView === this
      && frameGovernor.qualityKey === `${selectedBeat}:${this.terrainPresentationKey}`
      ? frameGovernor.terrainLevel : 0;
    const radiusM = retainedLevel > 0
      ? Math.min(this.terrainNominalStreamingRadiusM,
        FRAME_GOVERNOR_RADII_M[Math.min(retainedLevel, FRAME_GOVERNOR_RADII_M.length) - 1])
      : this.terrainNominalStreamingRadiusM;
    return this.terrainPresentation.setStreamingRadiusM?.(radiusM) ?? false;
  }

  ensureTerrainPresentation(state = null) {
    this.configureTerrainMission(state);
    const terrainPackId = this.presentationAssets.requested.packId
      || this.presentationAssets.activePack?.id || "korea-1950s";
    const terrainRoute = resolveTerrainPresentationRoute({
      state,
      ukraineTerrainId: UKRAINE_2030S_TERRAIN_ID,
      terrainPackId,
      selectedBeat,
    });
    const { ukraineTheatre, sceneryEra } = terrainRoute;
    // ADR-0003 soft world: warm dusty atmosphere for the Ukraine theatre without flipping the
    // Korea pack-environment kill switch. Decision-support sky stays the production path.
    if (this.sky?.uniforms?.uSoftWorld) {
      this.sky.uniforms.uSoftWorld.value = ukraineTheatre ? 1 : 0;
    }
    if (this.sky?.uniforms?.uSunDirection) {
      this.sky.uniforms.uSunDirection.value.copy(SUN_DIRECTION);
    }
    if (ukraineTheatre) {
      const winterSurface = (Number(state?.snow_depth_m) || 0) > 0.005
        || (Number(state?.glaze_ice_thickness_m) || 0) > 0.0001;
      const firstRunCanyon = state?.first_run_valley_available === true
        && String(state?.mission_definition_id || "")
          === "mission.modern.visual-merge.first-run-valley.v1";
      if (firstRunCanyon && !winterSurface) {
        // Grand Canyon needs warm rock against cool distance plus enough key/fill separation for
        // its stepped walls to read. The generic Ukraine grade is intentionally flatter and
        // brighter for open-country combat, where these red strata otherwise collapse to tan.
        this.fogLow.set(0x9b6548);
        this.fogHigh.set(0x667984);
        this.cloudFogColor.set(0x9a8879);
        this.ambient.color.set(0xd7b08a);
        this.ambient.groundColor.set(0x21120f);
        this.ambient.intensity = 0.58;
        this.sun.color.set(0xffc477);
        this.sun.intensity = 3.15;
        this.renderer.toneMappingExposure = 0.96;
      } else if (isCasevacState(state) && !winterSurface) {
        // CASEVAC needs depth and site contrast at 10–40 m AGL. The generic Ukraine grade was
        // tuned for high-speed aircraft and flattened the entire landing area into pale olive.
        this.fogLow.set(0x6f7054);
        this.fogHigh.set(0x3f5666);
        this.cloudFogColor.set(0x71818a);
        this.ambient.color.set(0xb8c8b6);
        this.ambient.groundColor.set(0x192119);
        this.ambient.intensity = 0.6;
        this.sun.color.set(0xffcc82);
        this.sun.intensity = 3.25;
        this.renderer.toneMappingExposure = 1.01;
      } else if (winterSurface) {
        this.fogLow.set(0xcbd3cf);
        this.fogHigh.set(0x7f9093);
        this.cloudFogColor.set(0xd7deda);
        this.ambient.color.set(0xc5d0d2);
        this.ambient.groundColor.set(0x2a3230);
        this.ambient.intensity = 0.82;
        this.sun.color.set(0xf2ebe0);
        this.sun.intensity = 2.45;
        this.renderer.toneMappingExposure = 1.04;
      } else {
        this.fogLow.set(UKRAINE_SOFT_WORLD_FOG_HEX);
        // Pale desaturated cool at altitude — reads as atmospheric distance, not sea.
        this.fogHigh.set(UKRAINE_SOFT_WORLD_FOG_HIGH_HEX);
        this.cloudFogColor.set(UKRAINE_SOFT_WORLD_FOG_HEX);
        // Warm key against cool fill gives sculptural separation between lit and shadow.
        this.ambient.color.set(0xcfe0f0);
        this.ambient.groundColor.set(0x46503a);
        this.ambient.intensity = 0.88;
        this.sun.color.set(0xffefd0);
        this.sun.intensity = 2.95;
        this.renderer.toneMappingExposure = 1.05;
      }
      if (this.sea?.mesh) this.sea.mesh.visible = false;
    } else {
      this.fogLow.set(0x6f8790);
      this.fogHigh.set(0x263d55);
      this.cloudFogColor.set(0xb8c6c8);
      this.ambient.color.set(0xb5cad0);
      this.ambient.groundColor.set(0x102229);
      this.ambient.intensity = 0.78;
      this.sun.color.set(0xffe2b4);
      this.sun.intensity = 2.65;
      this.renderer.toneMappingExposure = 1.02;
      if (this.sea?.mesh) this.sea.mesh.visible = true;
    }
    const terrainKey = `${terrainRoute.terrainId}|${missionFeaturePackCacheIdentity(state)}`;
    const manifestUrl = ukraineTheatre
      ? UKRAINE_TRAINING_TERRAIN_MANIFEST_URL
      : DEVELOPMENT_KOREA_ATLAS_MANIFEST_URL;
    const featurePackRequest = missionFeaturePackRequest(state);
    if (!PRODUCTION_KOREA_TERRAIN_ENABLED || this.disposed) {
      return Promise.resolve(this.terrainPresentation);
    }
    if (this.terrainPresentationFailureKey
      && this.terrainPresentationFailureKey !== terrainKey) {
      this.terrainPresentationFailureKey = null;
      this.terrainPresentationRetryAtMs = 0;
    }
    if (this.terrainPresentationFailureKey === terrainKey
      && performance.now() < this.terrainPresentationRetryAtMs) {
      return Promise.resolve(null);
    }
    if (this.terrainPresentation && this.terrainPresentationKey !== terrainKey) {
      this.terrainPresentationRequestEpoch += 1;
      this.terrainPresentationAbortController?.abort();
      this.terrainPresentationAbortController = null;
      this.terrainPresentation.dispose();
      this.terrainPresentation = null;
      this.terrainPresentationPromise = null;
      this.terrainPresentationKey = null;
      this.terrainSceneryEraPromise = null;
    }
    if (this.terrainPresentation) {
      const terrainDiagnostics = this.terrainPresentation.diagnostics();
      const casevacTerrain = isCasevacState(state);
      const needsAmbientScenery = !casevacTerrain
        && state?.terrain_micro_required === true
        && this.terrainGovernorSuppressesAmbientScenery !== true
        && terrainDiagnostics.ambientSceneryEnabled === false;
      const needsCasevacScenerySuppression = casevacTerrain
        && terrainDiagnostics.ambientSceneryEnabled === true;
      if ((terrainDiagnostics.sceneryEra !== sceneryEra
          || needsAmbientScenery
          || needsCasevacScenerySuppression)
        && !this.terrainSceneryEraPromise) {
        const presentation = this.terrainPresentation;
        this.terrainSceneryEraPromise = Promise.resolve(
          terrainDiagnostics.sceneryEra !== sceneryEra
            ? presentation.setSceneryEra(sceneryEra)
            : needsCasevacScenerySuppression
              ? presentation.disableAmbientScenery?.()
              : presentation.enableAmbientScenery?.(),
        ).catch((error) => {
          if (!this.disposed) {
            this.terrainPresentationError = String(error?.message ?? error);
            console.warn("Korea scenery era could not be changed.", error);
          }
          return null;
        });
        void this.terrainSceneryEraPromise.finally(() => {
          this.terrainSceneryEraPromise = null;
        });
      }
      return this.terrainSceneryEraPromise?.then(() => this.terrainPresentation)
        ?? Promise.resolve(this.terrainPresentation);
    }
    if (this.terrainPresentationPromise) {
      if (this.terrainPresentationRequestedKey === terrainKey) {
        return this.terrainPresentationPromise;
      }
      return this.terrainPresentationPromise.then(() => this.ensureTerrainPresentation(state));
    }
    this.terrainPresentationError = null;
    this.terrainPresentationRequestedKey = terrainKey;
    const requestEpoch = ++this.terrainPresentationRequestEpoch;
    const abortController = new AbortController();
    this.terrainPresentationAbortController = abortController;
    const fetchWithAbort = (input, init = {}) => fetch(input, {
      ...init,
      signal: abortController.signal,
    });
    const request = loadMissionFeaturePack(featurePackRequest, fetchWithAbort)
      .then((missionFeaturePack) => loadKoreaTerrain(THREE, {
        manifestUrl,
        qualityTier: VISUAL_QUALITY.tier,
        maximumConcurrentLoads: VISUAL_QUALITY.tier === "mobile" ? 3 : 6,
        lazyChunks: true,
        chunkLoadRadiusM: TERRAIN_INITIAL_WARMUP_RADIUS_M,
        chunkEvictRadiusM: TERRAIN_INITIAL_WARMUP_RADIUS_M + 16_000,
        sceneryEra,
        sunDirection: SUN_DIRECTION,
        ...(missionFeaturePack ? {
          missionFeaturePack,
          missionFeaturePackSha256: featurePackRequest.sha256,
        } : {}),
        fetch: fetchWithAbort,
      })).then((terrain) => {
        if (this.disposed || requestEpoch !== this.terrainPresentationRequestEpoch) {
          terrain.dispose();
          return null;
        }
        this.terrainPresentation = terrain;
        this.terrainPresentationKey = terrainKey;
        this.terrainPresentationFailureKey = null;
        this.terrainPresentationRetryAtMs = 0;
        this.scene.add(terrain.group);
        // One atmosphere, not two: the sky dome's below-horizon hemisphere now shares the terrain's
        // own haze uniforms, so past the streamed disc sky and buried ground are the same colour
        // and the chunk-height silhouette stops reading as a staircase from altitude.
        this.softWorldGroundHazeAttached = attachSoftWorldGroundHaze(
          this.sky?.uniforms, terrain.material?.uniforms);
        return terrain;
      }).catch((error) => {
        if (!this.disposed && requestEpoch === this.terrainPresentationRequestEpoch) {
          this.terrainPresentationError = String(error?.message ?? error);
          this.terrainPresentationFailureKey = terrainKey;
          this.terrainPresentationRetryAtMs = performance.now() + 15_000;
          const description = featurePackRequest.required
            ? "Required mission terrain/scenery unavailable; sortie remains interlocked."
            : "Korea terrain unavailable; ocean presentation retained.";
          console.warn(description, error);
        }
        return null;
      });
    this.terrainPresentationPromise = request;
    void request.finally(() => {
      if (this.terrainPresentationPromise === request) this.terrainPresentationPromise = null;
    });
    return request;
  }

  cancelTerrainPresentationRequest(
    terrainKey,
    { markFailed = true } = {},
  ) {
    // A requested theatre can be chained behind the previous theatre's still-pending load. The
    // warmup deadline belongs to the requested theatre, but it must cancel whichever fetch is
    // actually blocking that request rather than requiring both keys to match.
    const hasInFlightRequest = this.terrainPresentationPromise !== null;
    const ownsPresentation = this.terrainPresentationKey === terrainKey;
    if ((!hasInFlightRequest && !ownsPresentation) || this.disposed) return false;
    this.terrainPresentationRequestEpoch += 1;
    this.terrainPresentationAbortController?.abort();
    this.terrainPresentationAbortController = null;
    if (this.terrainPresentationKey === terrainKey) {
      this.terrainPresentation?.dispose();
      this.terrainPresentation = null;
      this.terrainPresentationKey = null;
    }
    this.terrainPresentationPromise = null;
    this.terrainPresentationRequestedKey = null;
    if (markFailed) {
      this.terrainPresentationFailureKey = terrainKey;
      this.terrainPresentationRetryAtMs = performance.now() + 15_000;
      this.terrainPresentationError = "Terrain warmup timed out.";
    } else {
      this.terrainPresentationFailureKey = null;
      this.terrainPresentationRetryAtMs = 0;
      this.terrainPresentationError = null;
    }
    return true;
  }

  applyRendererSurfacePixelRatio(pixelRatio) {
    if (this.disposed) return;
    const width = this._surfaceWidth ?? gameViewport().width;
    const height = this._surfaceHeight ?? gameViewport().height;
    this._surfacePixelRatio = pixelRatio;
    this.renderer.setPixelRatio(pixelRatio);
    this.renderer.setSize(width, height, false);
    const carrierVisual = this.presentationAssets.carrierSlot.object;
    if (carrierVisual?.userData.sprayUniforms) {
      carrierVisual.userData.sprayUniforms.uPixelRatio.value = pixelRatio;
    }
    this.carrierRuntime.water.sprayUniforms.uPixelRatio.value = pixelRatio;
  }

  applyDirectRenderPixelRatio(pixelRatio) {
    if (this.visualRuntime?.initialized) return;
    this.applyRendererSurfacePixelRatio(pixelRatio);
  }

  resize() {
    const { width, height } = gameViewport();
    const devicePixelRatio = window.devicePixelRatio || 1;
    const hudPixelRatio = Math.min(devicePixelRatio, VISUAL_QUALITY.pixelRatioCap);
    const safeInsets = gameSafeInsets();
    document.documentElement.style.setProperty("--game-width", `${width}px`);
    document.documentElement.style.setProperty("--game-height", `${height}px`);
    // The HUD remains at the tier cap: adaptive resolution owns the 3D surface only, so text and
    // sight symbology do not soften when the scene sheds pixels to hold 60.
    this.hud.resize(width, height, hudPixelRatio, safeInsets);
    const surfaceChanged = this._surfaceWidth !== width
      || this._surfaceHeight !== height;
    if (!surfaceChanged) return;
    this._surfaceWidth = width;
    this._surfaceHeight = height;
    this.camera.aspect = width / Math.max(height, 1);
    this.camera.updateProjectionMatrix();
    if (this.visualRuntime?.initialized) {
      this.visualRuntime.resize(width, height, devicePixelRatio);
    } else {
      this.directAdaptiveResolution.setViewport(width, height, devicePixelRatio);
    }
  }

  queueVisualRuntimeTransition(operation) {
    const task = this.visualRuntimeTransitions.enqueue(operation);
    void task.catch((error) => {
      if (!this.disposed) console.warn("Pack visual runtime transition failed.", error);
    });
    return task;
  }

  ensureVisualRuntime() {
    const pack = this.presentationAssets.activePack;
    const key = this.presentationAssets.activePackKey;
    if (!pack?.profile || !key) {
      if (!this.visualRuntimeRequestedKey && !this.visualRuntime) return;
      this.visualRuntimeRequestedKey = "";
      const epoch = ++this.visualRuntimeEpoch;
      this.visualRuntimeError = null;
      void this.queueVisualRuntimeTransition(async () => {
        if (epoch !== this.visualRuntimeEpoch || this.disposed) return;
        const previous = this.visualRuntime;
        this.visualRuntime = null;
        await Promise.resolve(previous?.dispose()).catch((error) => {
          console.warn("Pack visual runtime cleanup failed.", error);
        });
        if (!this.disposed) {
          const { width, height } = gameViewport();
          this.directAdaptiveResolution.setViewport(
            width,
            height,
            window.devicePixelRatio || 1,
          );
        }
      });
      return;
    }
    if (key === this.visualRuntimeRequestedKey) return;

    this.visualRuntimeRequestedKey = key;
    const epoch = ++this.visualRuntimeEpoch;
    this.visualRuntimeError = null;
    const profileUrl = new URL("visual-profile.json", this.presentationAssets.requested.packUri).href;
    const isKoreaPack = pack.id === "korea-1950s";
    const environmentFactory = PRODUCTION_PACK_ENVIRONMENT_ENABLED && isKoreaPack
      ? createKoreaEnvironmentFactory(THREE, {
        profileUrl,
        packVersion: pack.packVersion,
        sunDirection: SUN_DIRECTION,
        onActivated: (adapter) => {
          if (epoch !== this.visualRuntimeEpoch || key !== this.presentationAssets.activePackKey
            || this.disposed) return;
          this.packEnvironmentAdapter = adapter;
          this.sky.mesh.visible = false;
          this.sea.mesh.visible = false;
          this.tacticalClouds.group.visible = false;
        },
        onDeactivated: (adapter) => {
          if (this.packEnvironmentAdapter !== adapter) return;
          this.packEnvironmentAdapter = null;
          if (!this.disposed) {
            this.sky.mesh.visible = true;
            this.sea.mesh.visible = true;
            this.tacticalClouds.group.visible = PRODUCTION_SIMULATED_CLOUDS_ENABLED;
            this.scene.fog = new THREE.FogExp2(
              this.fogColor,
              fogDensityForVisibility(CLEAR_AIR_VISIBILITY_M),
            );
          }
        },
      })
      : undefined;
    const effectsFactory = isKoreaPack
      ? createKoreaEffectsFactory(THREE, {
        profileUrl,
        packVersion: pack.packVersion,
        onActivated: (adapter) => {
          if (epoch !== this.visualRuntimeEpoch || key !== this.presentationAssets.activePackKey
            || this.disposed) return;
          this.packEffectsAdapter = adapter;
          this.applyPackGunStyle(adapter);
        },
        onDeactivated: (adapter) => {
          if (this.packEffectsAdapter !== adapter) return;
          this.packEffectsAdapter = null;
          this.applyPackGunStyle();
        },
      })
      : undefined;

    void this.queueVisualRuntimeTransition(async () => {
      if (epoch !== this.visualRuntimeEpoch || key !== this.presentationAssets.activePackKey
        || this.disposed) return;
      const previous = this.visualRuntime;
      this.visualRuntime = null;
      await Promise.resolve(previous?.dispose())
        .catch((error) => console.warn("Previous visual runtime cleanup failed.", error));
      if (epoch !== this.visualRuntimeEpoch || key !== this.presentationAssets.activePackKey
        || this.disposed) return;

      let runtime;
      try {
        runtime = await createVisualRuntime({
          renderer: this.renderer,
          scene: this.scene,
          camera: this.camera,
          profile: pack.profile,
          profileUrl,
          tierId: VISUAL_QUALITY.tier,
          mode: "combat",
          lights: { ambient: this.ambient, sun: this.sun },
          environmentFactory,
          effectsFactory,
          manageFog: Boolean(environmentFactory),
          postStackFactory: createDecisionSupportPostStack,
          manageRendererSize: false,
          minimumPixelRatio: mobileControls ? 1 : 0.5,
          // RENDER-ARCHITECTURE STAGE 1 — the shadow deadlock, broken.
          //
          // `combat` was excluded here because the terrain consumed no shadow map, so the pass
          // had no visible receiver and was pure waste. That was TRUE and is no longer: terrain
          // chunks and procedural scenery now both cast and receive (korea_terrain.js build(),
          // korea_scenery.js applyKoreaSceneryShadowPolicy), which is the whole visible world at
          // low level. The three parts had to land together — receivers, this list, and the
          // extent below — because any one of them alone leaves the deadlock standing.
          //
          // Mobile stays out. That tier already runs a 512 map and the least detail; it renders
          // honestly without shadows rather than dropping frames for them
          // ([[minimum-viable-hardware-project]]).
          shadowModes: detectedVisualTier === "mobile"
            ? ["carrier"] : ["carrier", "combat", "replay"],
          // COMBAT EXTENT: 44 m -> 1,200 m. 44 m is a COCKPIT radius, sized when the only
          // receiver was deck and rail geometry a few metres from the camera; over terrain it
          // holds nothing at all, because at 500 kt the aircraft crosses it in a sixth of a
          // second and the ridge that shadows a valley is a kilometre away, not forty metres.
          //
          // 1,200 m is chosen from the terrain, not from taste. Korea's house sun sits at
          // elevation 0.28 (16.3 degrees), so cot = 3.42 and a 300 m ridge — ordinary relief in
          // the Iron Triangle, where the theatre tops out at 1,517 m — lays a 1,025 m shadow.
          // A cascade shorter than that contains the receiving valley but CLIPS the ridge that
          // casts into it, which produces no shadow rather than a short one. At the tiered map
          // sizes that is 2,400/2048 = 1.17 m per texel on desktop and 2.34 m on balanced —
          // coarse for an airframe's own shadow, correct for terrain relief, which is what this
          // stage is for. The design doc's alternative (a 2-cascade CSM at ~250 m / ~2,500 m) is
          // the right end state and is deliberately not stage 1: one cascade is one pass.
          shadowHalfExtents: { combat: 1_200, carrier: 190, replay: 160 },
          onResolutionChange: (pixelRatio) => {
            this.applyRendererSurfacePixelRatio(pixelRatio);
          },
          onDiagnostic: (diagnostic) => console.debug("Visual runtime", diagnostic),
        });
      } catch (error) {
        if (epoch !== this.visualRuntimeEpoch || this.disposed) return;
        this.visualRuntimeError = String(error?.message ?? error);
        if (!this.packEnvironmentAdapter) {
          this.scene.fog = new THREE.FogExp2(this.fogColor, 0.000055);
        }
        console.warn("Pack visual runtime unavailable; direct renderer retained.", error);
        return;
      }
      if (epoch !== this.visualRuntimeEpoch || key !== this.presentationAssets.activePackKey
        || this.disposed) {
        await runtime.dispose();
        return;
      }
      this.visualRuntime = runtime;
      this.banditContact.setColors(
        pack.profile.readability?.targetSilhouetteColor ?? 0xd7e7ec,
        0xd6c59b,
      );
      const { width, height } = gameViewport();
      runtime.resize(width, height, window.devicePixelRatio || 1);
    });
  }

  createAttitudeFrame() {
    return {
      forward: new THREE.Vector3(),
      up: new THREE.Vector3(),
      right: new THREE.Vector3(),
      zAxis: new THREE.Vector3(),
      matrix: new THREE.Matrix4(),
      quaternion: new THREE.Quaternion(),
    };
  }

  frameFromState(state, prefix, frame) {
    frame.forward.set(state[`${prefix}fx`], state[`${prefix}fy`], -state[`${prefix}fz`]).normalize();
    frame.up.set(state[`${prefix}lx`], state[`${prefix}ly`], -state[`${prefix}lz`]).normalize();

    // Sim X/Y/Z is east/up/north (left-handed physical space). Flipping Z gives three.js
    // coordinates. Build the full attitude from the kernel's forward/lift frame: using a
    // world-up lookAt here reverses roll and becomes singular at a loop apex.
    frame.zAxis.copy(frame.forward).negate();
    frame.right.copy(frame.up).cross(frame.zAxis).normalize();
    frame.matrix.makeBasis(frame.right, frame.up, frame.zAxis);
    frame.quaternion.setFromRotationMatrix(frame.matrix).normalize();
    return frame;
  }

  /** QA seam helper: how many objects in the live scene would submit to the shadow pass. */
  shadowCasterCount() {
    let casters = 0;
    this.scene?.traverse?.((object) => {
      if (object.castShadow === true && object.visible !== false) casters++;
    });
    return casters;
  }

  updateSunAndShadows(mode, target) {
    // Must agree with the shadowHalfExtents handed to createVisualRuntime above: both this path
    // and VisualRuntime's stabiliser write the same light, so a disagreement means the extent
    // changes depending on which ran last in the frame.
    const extent = mode === "carrier" ? 190 : mode === "replay" ? 160 : 1_200;
    const texelSize = extent * 2 / Math.max(1, VISUAL_QUALITY.shadowMapSize);

    // Snap the tracked volume in the sun's light-space plane. This keeps fine cockpit rails and
    // deck markings from crawling as the world translates under a fixed-resolution shadow map.
    this.shadowRight.crossVectors(SUN_DIRECTION, this.yAxis).normalize();
    this.shadowUp.crossVectors(this.shadowRight, SUN_DIRECTION).normalize();
    this.shadowTargetPosition.copy(target);
    const lightX = this.shadowTargetPosition.dot(this.shadowRight);
    const lightY = this.shadowTargetPosition.dot(this.shadowUp);
    this.shadowTargetPosition
      .addScaledVector(this.shadowRight, Math.round(lightX / texelSize) * texelSize - lightX)
      .addScaledVector(this.shadowUp, Math.round(lightY / texelSize) * texelSize - lightY);

    if (this.shadowExtent !== extent) {
      this.shadowExtent = extent;
      this.sun.shadow.camera.left = -extent;
      this.sun.shadow.camera.right = extent;
      this.sun.shadow.camera.top = extent;
      this.sun.shadow.camera.bottom = -extent;
      this.sun.shadow.camera.updateProjectionMatrix();
    }
    // Match VisualRuntime's shadowModes. Terrain and scenery are receivers as of
    // render-architecture stage 1, so combat is in — except on mobile, which keeps the old
    // carrier-only budget.
    this.sun.castShadow = VISUAL_QUALITY.tier === "mobile"
      ? mode === "carrier"
      : mode === "carrier" || mode === "replay" || mode === "combat";
    this.sunTarget.position.copy(this.shadowTargetPosition);
    // The light has to stand off far enough to see over the relief it is shadowing THROUGH.
    // 1,600 m was sized for a 44 m cockpit cascade; a 1,200 m terrain cascade over a theatre
    // whose peaks reach 1,517 m needs the light outside the terrain, hence 2.5x the extent.
    const standoffM = Math.max(1_600, extent * 2.5);
    this.sun.position.copy(this.shadowTargetPosition).addScaledVector(SUN_DIRECTION, standoffM);
    if (this.sun.shadow.camera.far < standoffM * 2) {
      this.sun.shadow.camera.far = standoffM * 2;
      this.sun.shadow.camera.updateProjectionMatrix();
    }
    this.sunTarget.updateMatrixWorld();
  }

  updateGimbal(dt) {
    if (manualLookActive()) {
      padlockPhase = padlock ? "SLEW" : "FREE";
      padlockTrackEstablished = false;
      syncPlayerGunTargetPadlockRollAssist();
      return;
    }

    if (padlock) {
      const trackedPosition = padlockTarget === "carrier"
        ? this.carrierPadlockPosition
        : padlockTarget === "airfield" ? this.airfieldPadlockPosition
        : padlockTarget === "traffic2" ? this.wingman2Position
        : padlockTarget === "traffic3" ? this.wingman3Position
        : padlockTarget === "wingman" ? this.wingmanPosition
        : this.banditPosition;
      this.localTarget.copy(trackedPosition).sub(this.playerPosition).normalize();
      this.inversePlayerQuaternion.copy(this.playerQuaternion).invert();
      this.localTarget.applyQuaternion(this.inversePlayerQuaternion);
      const next = advancePadlockGimbal({
        localTarget: this.localTarget,
        yawRad: sensorYaw,
        pitchRad: sensorPitch,
        deltaSeconds: dt,
        aspect: this.camera.aspect,
        verticalFovRad: this.camera.fov * DEG,
        returning: gimbalReturnFast,
      });
      sensorYaw = next.yawRad;
      sensorPitch = next.pitchRad;
      if (next.shoulderHandoff) this.shoulderHandoffAtS = this.lastFrameNowSeconds ?? 0;
      if (next.trackingErrorRad < 0.6 * DEG) gimbalReturnFast = false;
      padlockPhase = next.trackingErrorRad < 1.5 * DEG
        ? "TRACK"
        : gimbalReturnFast ? "RETURN" : "ACQUIRE";
      if (padlockPhase === "TRACK") padlockTrackEstablished = true;
      syncPlayerGunTargetPadlockRollAssist();
    } else {
      const next = advanceForwardGimbal({
        yawRad: sensorYaw,
        pitchRad: sensorPitch,
        deltaSeconds: dt,
      });
      sensorYaw = next.yawRad;
      sensorPitch = next.pitchRad;
      if (next.trackingErrorRad < 0.25 * DEG) {
        gimbalReturnFast = false;
        padlockPhase = "OFF";
      } else {
        padlockPhase = "RETURN";
      }
      padlockTrackEstablished = false;
      syncPlayerGunTargetPadlockRollAssist();
    }
  }

  packEffectsActive() {
    return this.packEffectsAdapter !== null
      && this.visualRuntime?.adapters?.effects === this.packEffectsAdapter;
  }

  packEnvironmentActive() {
    return this.packEnvironmentAdapter !== null
      && this.visualRuntime?.adapters?.environment === this.packEnvironmentAdapter;
  }

  emitPackEffect(eventId, payload) {
    return this.packEffectsActive()
      && this.visualRuntime.dispatchEffect(eventId, payload) === true;
  }

  applyPackGunStyle(adapter = null) {
    const tracer = adapter?.effects?.profile?.events?.["event.weapon.gun-fire.v1"]?.tracer;
    const data = this.gunEffects.userData;
    const channels = [data.outgoingTracers, data.incomingTracers];
    if (tracer) {
      for (const channel of channels) {
        channel.tracers.material.color.set(tracer.color);
        channel.glow.material.color.set(tracer.coreColor ?? tracer.color);
        channel.heads.material.color.set(tracer.coreColor ?? tracer.color);
      }
      return;
    }
    data.outgoingTracers.tracers.material.color.set(0xffd36a);
    data.outgoingTracers.glow.material.color.set(0xff731d);
    data.outgoingTracers.heads.material.color.set(0xfff0b0);
    data.incomingTracers.tracers.material.color.set(0xff8b68);
    data.incomingTracers.glow.material.color.set(0xff2d1d);
    data.incomingTracers.heads.material.color.set(0xffe2c4);
  }

  updateBanditDestruction(alive, nowSeconds, forceSplash = false, eventPosition = null) {
    const effect = this.banditDestruction;
    if (playerSettings.toyMode !== false) {
      effect.visible = false;
      if (effect.userData?.debris) effect.userData.debris.visible = false;
      for (const puff of effect.userData?.smoke ?? []) puff.visible = false;
      if (effect.userData?.flash) effect.userData.flash.intensity = 0;
      this.banditWasAlive = alive;
      return;
    }
    if (this.packEffectsActive()) {
      // Authored one-shots belong to ordered simulation events. Health/alive edges are retained
      // only for legacy fallback state and must not create a second, causally unseeded explosion.
      this.banditWasAlive = alive;
      effect.visible = false;
      return;
    }
    const data = effect.userData;
    const fogDensity = Number(this.scene.fog?.density) || 0;
    for (const material of [data.outer.material, data.inner.material,
      ...data.smoke.map((puff) => puff.material)]) {
      material.uniforms.uFogColor.value.copy(this.fogColor);
      material.uniforms.uFogDensity.value = fogDensity;
    }
    if (forceSplash) {
      this.banditSplashTime = nowSeconds;
      this.banditDestructionForcedUntil = nowSeconds + 6.2;
      this.banditWasAlive = true;
      effect.position.copy(eventPosition ?? this.banditPosition);
      effect.visible = true;
    }

    const forced = nowSeconds < this.banditDestructionForcedUntil;
    if (alive && !forced) {
      this.banditWasAlive = true;
      this.banditSplashTime = -1;
      this.banditDestructionForcedUntil = -1;
      effect.visible = false;
      return;
    }

    if (!forced && (this.banditWasAlive || this.banditSplashTime < 0)) {
      this.banditSplashTime = nowSeconds;
      effect.position.copy(this.banditPosition);
      effect.visible = true;
    }
    if (forced && !forceSplash) this.banditWasAlive = alive;
    else if (!forced) this.banditWasAlive = false;

    const age = nowSeconds - this.banditSplashTime;
    if (age >= 6.2) {
      this.banditDestructionForcedUntil = -1;
      effect.visible = false;
      return;
    }

    effect.visible = true;
    const burst = clamp(age / 0.36, 0, 1);
    data.outer.scale.setScalar(1.2 + burst * 5.0);
    data.inner.scale.setScalar(0.7 + burst * 2.7);
    data.outer.material.uniforms.uAlpha.value = Math.max(0, 0.78 * (1 - age / 0.62));
    data.inner.material.uniforms.uAlpha.value = Math.max(0, 0.9 * (1 - age / 0.38));
    data.outer.material.uniforms.uAge.value = age;
    data.inner.material.uniforms.uAge.value = age;
    data.flash.intensity = Math.max(0, 24 * (1 - age / 0.18));

    // A factual aircraft loss needs a brief flash and persistent smoke, not an arcade score ring.
    data.shockwave.visible = false;

    const debrisActive = age < 2.4;
    data.debris.visible = debrisActive;
    if (debrisActive) {
      const debrisPositions = data.debrisPositions;
      const debrisDirections = data.debrisDirections;
      for (let i = 0; i < debrisDirections.length; i += 3) {
        const speed = 15 + (i / 3 % 7) * 1.7;
        debrisPositions[i] = debrisDirections[i] * age * speed;
        debrisPositions[i + 1] = debrisDirections[i + 1] * age * speed - 4.9 * age * age;
        debrisPositions[i + 2] = debrisDirections[i + 2] * age * speed;
      }
      data.debris.geometry.attributes.position.needsUpdate = true;
      data.debris.material.opacity = Math.max(0, 0.62 * (1 - age / 2.4));
    } else {
      data.debris.material.opacity = 0;
    }

    for (let i = 0; i < data.smoke.length; i++) {
      const puff = data.smoke[i];
      const puffAge = age - puff.userData.delay;
      if (puffAge <= 0) {
        puff.visible = false;
        continue;
      }
      puff.visible = true;
      puff.position.copy(puff.userData.direction).multiplyScalar(puffAge * (3.2 + i * 0.32));
      puff.position.y += puffAge * 3.0;
      puff.scale.setScalar(1.8 + puffAge * (2.4 + i * 0.09));
      puff.material.uniforms.uAge.value = puffAge;
      puff.material.uniforms.uAlpha.value = Math.max(
        0, Math.min(0.46, puffAge * 1.2) * (1 - age / 6.2),
      );
    }
  }

  muzzleWorldPosition(slot, semanticId, fallbackPosition, forward, right,
    fallbackForwardOffset, fallbackLateralOffset, out) {
    const anchor = this.presentationAssets.semanticAnchor(slot, semanticId);
    if (anchor) {
      anchor.getWorldPosition(out);
      return out;
    }
    return out.copy(fallbackPosition)
      .addScaledVector(forward, fallbackForwardOffset)
      .addScaledVector(right, fallbackLateralOffset);
  }

  updateGunEffects(state, nowSeconds) {
    const data = this.gunEffects.userData;
    const packEffectsActive = this.packEffectsActive();
    const authoredTracerLength = packEffectsActive
      ? this.packEffectsAdapter.effects.profile.events?.["event.weapon.gun-fire.v1"]
        ?.tracer?.lengthMetres
      : null;
    updateTracerChannel(data.outgoingTracers, state.tracers, authoredTracerLength);
    updateTracerChannel(data.incomingTracers, state.opponent_tracers, authoredTracerLength);

    const roundsFired = Number(state.rounds_fired) || 0;
    if (roundsFired < this.lastRoundsFired) this.lastRoundsFired = roundsFired;
    const playerFired = roundsFired > this.lastRoundsFired;
    if (playerFired) this.muzzleFlashUntil = nowSeconds + 0.048;
    this.lastRoundsFired = roundsFired;
    const playerWeaponSlot = this.presentationAssets.cockpitSlot.root.visible
      ? this.presentationAssets.cockpitSlot
      : this.presentationAssets.playerExteriorSlot;
    this.muzzleWorldPosition(
      playerWeaponSlot, "muzzle.left", this.playerPosition, this.playerForward, this.playerRight,
      6.25, -0.42, this.playerMuzzleLeftPosition,
    );
    this.muzzleWorldPosition(
      playerWeaponSlot, "muzzle.right", this.playerPosition, this.playerForward, this.playerRight,
      6.25, 0.42, this.playerMuzzleRightPosition,
    );
    if (playerFired && packEffectsActive) {
      this.emitPackEffect("event.weapon.gun-fire.v1", {
        position: this.playerMuzzleLeftPosition,
        direction: this.playerForward,
        tracer: false,
      });
      this.emitPackEffect("event.weapon.gun-fire.v1", {
        position: this.playerMuzzleRightPosition,
        direction: this.playerForward,
        tracer: false,
      });
    }
    updateMuzzleChannel(
      data.playerMuzzle,
      !packEffectsActive && nowSeconds < this.muzzleFlashUntil,
      this.playerMuzzleLeftPosition,
      this.playerForward,
      this.playerQuaternion,
      roundsFired,
      0.12,
      0.85,
      22,
    );
    updateMuzzleChannel(
      data.playerMuzzleRight,
      !packEffectsActive && nowSeconds < this.muzzleFlashUntil,
      this.playerMuzzleRightPosition,
      this.playerForward,
      this.playerQuaternion,
      roundsFired + 1,
      0.12,
      0.85,
      22,
    );

    const opponentRoundsFired = Number(state.opponent_rounds_fired) || 0;
    if (opponentRoundsFired < this.lastOpponentRoundsFired) {
      this.lastOpponentRoundsFired = opponentRoundsFired;
    }
    const opponentFired = opponentRoundsFired > this.lastOpponentRoundsFired;
    if (opponentFired) {
      this.opponentMuzzleFlashUntil = nowSeconds + 0.048;
    }
    this.lastOpponentRoundsFired = opponentRoundsFired;
    this.muzzleWorldPosition(
      this.presentationAssets.targetSlot,
      "muzzle.left",
      this.banditPosition,
      this.banditFrame.forward,
      this.banditFrame.right,
      3.9,
      -0.4,
      this.opponentMuzzleLeftPosition,
    );
    this.muzzleWorldPosition(
      this.presentationAssets.targetSlot,
      "muzzle.right",
      this.banditPosition,
      this.banditFrame.forward,
      this.banditFrame.right,
      3.9,
      0.4,
      this.opponentMuzzleRightPosition,
    );
    if (opponentFired && packEffectsActive) {
      this.emitPackEffect("event.weapon.gun-fire.v1", {
        position: this.opponentMuzzleLeftPosition,
        direction: this.banditFrame.forward,
        tracer: false,
      });
      this.emitPackEffect("event.weapon.gun-fire.v1", {
        position: this.opponentMuzzleRightPosition,
        direction: this.banditFrame.forward,
        tracer: false,
      });
    }
    updateMuzzleChannel(
      data.opponentMuzzle,
      !packEffectsActive && nowSeconds < this.opponentMuzzleFlashUntil,
      this.opponentMuzzleLeftPosition,
      this.banditFrame.forward,
      this.banditQuaternion,
      opponentRoundsFired,
      0.12,
      0.8,
      16,
    );
    updateMuzzleChannel(
      data.opponentMuzzleRight,
      !packEffectsActive && nowSeconds < this.opponentMuzzleFlashUntil,
      this.opponentMuzzleRightPosition,
      this.banditFrame.forward,
      this.banditQuaternion,
      opponentRoundsFired + 1,
      0.12,
      0.8,
      16,
    );

    const hits = Number(state.hits) || 0;
    if (hits < this.lastHitCount) this.lastHitCount = hits;
    // v1.1 uses ordered events so a splash inside a multi-tick Advance cannot erase the edge.
    // Retain the cumulative counter only as compatibility for an older snapshot.
    if (!Array.isArray(state.recent_events) && hits > this.lastHitCount) {
      this.hitSparkTime = nowSeconds;
    }
    this.lastHitCount = hits;
    const sparkAge = nowSeconds - this.hitSparkTime;
    const sparksActive = !packEffectsActive && sparkAge >= 0 && sparkAge < 0.42;
    data.sparks.visible = sparksActive;
    if (sparksActive) {
      const sparkPositions = data.sparkPositions;
      const directions = data.sparkDirections;
      for (let i = 0; i < directions.length; i += 3) {
        const velocity = 24 + (i / 3) * 1.5;
        sparkPositions[i] = this.banditPosition.x + directions[i] * sparkAge * velocity;
        sparkPositions[i + 1] = this.banditPosition.y + directions[i + 1] * sparkAge * velocity
          - 4.9 * sparkAge * sparkAge;
        sparkPositions[i + 2] = this.banditPosition.z + directions[i + 2] * sparkAge * velocity;
      }
      data.sparks.geometry.attributes.position.needsUpdate = true;
      data.sparks.material.opacity = 1 - sparkAge / 0.42;
      data.hitLight.position.copy(this.banditPosition);
      data.hitLight.intensity = 24 * (1 - sparkAge / 0.42);
    } else {
      data.sparks.material.opacity = 0;
      data.hitLight.intensity = 0;
    }
  }

  updateDamageSmoke(state, nowSeconds, fogDensity) {
    const banditHealth = Number(state.bandit_health ?? state.opponent_health);
    const playerHealth = Number(state.player_health);
    const banditAlive = aircraftAlive(state, "opponent_terminal_state",
      state.bandit_alive !== false && state.opponent_alive !== false);
    const playerAlive = aircraftAlive(state, "player_terminal_state", state.player_alive !== false);
    const damageAnchor = this.presentationAssets.semanticAnchor(
      this.presentationAssets.targetSlot,
      "damage.center",
    );
    if (damageAnchor) damageAnchor.getWorldPosition(this.banditDamagePosition);
    else this.banditDamagePosition.copy(this.banditPosition);

    const toyMode = playerSettings.toyMode !== false;
    if (!toyMode && banditAlive && Number.isFinite(banditHealth) && banditHealth < 0.999) {
      this.banditDamageSmoke.emit(this.banditDamagePosition, nowSeconds);
    }
    if (!toyMode && playerAlive && Number.isFinite(playerHealth) && playerHealth < 0.999) {
      this.playerDamagePosition.copy(this.playerPosition).addScaledVector(this.playerForward, -3.8);
      this.playerDamageSmoke.emit(this.playerDamagePosition, nowSeconds);
    }
    if (toyMode) {
      this.banditDamageSmoke.clear();
      this.playerDamageSmoke.clear();
    }
    const pixelRatio = this.renderer.getPixelRatio();
    this.banditDamageSmoke.update(nowSeconds, this.fogColor, fogDensity, pixelRatio);
    this.playerDamageSmoke.update(nowSeconds, this.fogColor, fogDensity, pixelRatio);
  }

  consumeCombatEvents(state, nowSeconds) {
    const consumption = this.combatEventStreams.consume(
      state.event_stream_id,
      state.recent_events,
    );
    if (consumption.streamChanged) {
      this.packEffectsAdapter?.clear?.();
      this.playerDamageSmoke.clear();
      this.banditDamageSmoke.clear();
      this.hitSparkTime = -1;
      this.muzzleFlashUntil = -1;
      this.opponentMuzzleFlashUntil = -1;
      this.lastRoundsFired = Number(state.rounds_fired) || 0;
      this.lastOpponentRoundsFired = Number(state.opponent_rounds_fired) || 0;
      this.lastHitCount = Number(state.hits) || 0;
      this.banditSplashTime = -1;
      this.banditDestructionForcedUntil = -1;
      this.banditDestruction.visible = false;
    }
    this.lastCombatEventSequence = consumption.cursor;

    for (const event of consumption.events) {
      this.hud.noteCombatEvent?.(event, nowSeconds);
      const recordedPosition = presentationVector(event.position);
      const position = recordedPosition
        ? this.combatEventPosition.set(...recordedPosition)
        : event.target === "PLAYER" ? this.playerPosition : this.banditPosition;
      if (event.type === "HIT" && event.target === "OPPONENT") {
        this.hitSparkTime = nowSeconds;
        this.effectNormal.copy(this.banditPosition).sub(this.playerPosition).normalize();
        this.emitPackEffect("event.weapon.gun-impact.v1", {
          position,
          normal: this.effectNormal,
          seed: event.sequence,
        });
      } else if (event.type === "HIT" && event.target === "PLAYER") {
        this.effectNormal.copy(this.playerPosition).sub(this.banditPosition).normalize();
        this.emitPackEffect("event.weapon.gun-impact.v1", {
          position,
          normal: this.effectNormal,
          seed: event.sequence,
        });
      }
    }

    for (const event of terminalVisualEvents(consumption.events)) {
      const recordedPosition = presentationVector(event.position);
      const recordedVelocity = presentationVector(event.velocity);
      const position = recordedPosition
        ? this.combatEventPosition.set(...recordedPosition)
        : event.target === "PLAYER" ? this.playerPosition : this.banditPosition;
      const velocity = recordedVelocity
        ? this.combatEventVelocity.set(...recordedVelocity)
        : undefined;
      if (this.packEffectsActive()) {
        this.emitPackEffect("event.vehicle.destroyed.v1", {
          position,
          velocity,
          seed: event.sequence,
        });
        if (event.target === "OPPONENT") this.banditWasAlive = false;
      } else if (event.target === "OPPONENT") {
        // A replacement may already own banditPosition when an older detached wreck reaches the
        // surface. Anchor the fallback burst to the event's immutable physics pose, not the live
        // target slot, so an old impact cannot make the current opponent appear to explode.
        this.updateBanditDestruction(true, nowSeconds, true, position);
      }
    }
  }

  resetCasevacPresentation() {
    this.casevacScenery?.dispose();
    this.casevacScenery = null;
    this.casevacCollisionScenery?.dispose();
    this.casevacCollisionScenery = null;
    this.casevacRouteLandmarks?.dispose();
    this.casevacRouteLandmarks = null;
    this.casevacMissionUi?.dispose();
    this.casevacMissionUi = null;
    this.casevacFlightFacts?.dispose();
    this.casevacFlightFacts = null;
    this.casevacPresentationKey = "";
    hudCanvas.style.visibility = "";
  }

  syncCasevacPresentation(state) {
    if (!isCasevacState(state)) {
      if (this.casevacPresentationKey
          || this.casevacScenery
          || this.casevacCollisionScenery
          || this.casevacRouteLandmarks
          || this.casevacMissionUi
          || this.casevacFlightFacts) {
        this.resetCasevacPresentation();
      }
      return false;
    }

    const anchors = casevacResolvedAnchors(state);
    const presentationKey = casevacMissionPresentationKey(state, anchors);
    if (presentationKey !== this.casevacPresentationKey) {
      this.resetCasevacPresentation();
      this.casevacPresentationKey = presentationKey;
      if (anchors) {
        this.casevacScenery = createCasevacCourseScenery(THREE, {
          qualityTier: VISUAL_QUALITY.tier,
          seed: CASEVAC_SCENERY_SEED,
          anchors,
          capsuleCustody: casevacCapsuleVisualState(state),
        });
        this.scene.add(this.casevacScenery.group);
      }
      if (Array.isArray(state?.casevac_collision_obstacles)) {
        this.casevacCollisionScenery = createCasevacCollisionScenery(
          THREE,
          state.casevac_collision_obstacles,
        );
        this.scene.add(this.casevacCollisionScenery.group);
      }
      if (anchors && Array.isArray(state?.casevac_routes)) {
        this.casevacRouteLandmarks = createCasevacRouteLandmarks(
          THREE,
          state.casevac_routes,
        );
        this.scene.add(this.casevacRouteLandmarks.group);
      }
      this.casevacMissionUi = createCasevacMissionPresentation(document, {
        mount: document.body,
        maxMessages: 2,
        onQuietSkip: () => {
          // The view may request; only an explicitly exposed bridge method can advance authority.
          if (casevacQuietSeen) bridge?.RequestCasevacQuietSkip?.();
        },
        onFlyAgain: () => {
          primeSelectedMissionAudio();
          restartMissionNow();
        },
      });
      this.casevacFlightFacts = createCasevacFlightFactsPresentation(document);
      if (viewStatus) viewStatus.textContent = "Medevac · commander guidance active";
    }

    // The legacy canvas is combat/recovery symbology. The dedicated DOM strip carries every
    // projected CASEVAC navigation, clock, gate and occupancy fact without phantom gun cues.
    hudCanvas.style.visibility = "hidden";

    const phase = casevacToken(state?.casevac_phase);
    const activeSiteId = projectedId(state?.casevac_target_site_id);
    const activeCourseSite = [CASEVAC_PICKUP_SITE_ID, CASEVAC_RECEIVER_SITE_ID]
      .includes(activeSiteId)
      ? activeSiteId
      : ["OUTBOUND", "DROPOFF_APPROACH", "HANDOFF", "QUIET", "COMPLETE"]
          .includes(phase)
        ? CASEVAC_RECEIVER_SITE_ID
        : CASEVAC_PICKUP_SITE_ID;
    // Abort is available only before pickup custody transfers. The authoritative target becomes
    // the distinct safe-exit volume, but the authored visual escape path belongs to the pickup
    // site; keep that bounded cue visible while navigation facts continue to point at safe exit.
    const showEscapeCue = state?.casevac_show_escape_cue === true;
    const activeCourseCueSite = showEscapeCue
      ? CASEVAC_PICKUP_SITE_ID
      : activeCourseSite;
    const precipitation01 = projectedFinite(state, "casevac_precipitation_01");
    const rotorWashIntensity = projectedFinite(
      state,
      "casevac_rotor_wash_intensity_01",
    );
    const rotorWashRadius = projectedFinite(state, "casevac_rotor_wash_radius_m");
    const vehicleX = projectedFinite(state, "px");
    const vehicleY = projectedFinite(state, "py");
    const vehicleZ = projectedFinite(state, "pz");
    const rotorWash = rotorWashIntensity !== null
      && rotorWashRadius !== null
      && vehicleX !== null
      && vehicleY !== null
      && vehicleZ !== null
      ? {
        position: { x: vehicleX, y: vehicleY, z: -vehicleZ },
        radiusM: rotorWashRadius,
        intensity01: rotorWashIntensity,
        surfaceContact: state?.casevac_surface_contact === true,
      }
      : { intensity01: 0, radiusM: 1 };
    this.casevacScenery?.update({
      elapsedSeconds: projectedFinite(state, "t") ?? 0,
      windX: projectedFinite(state, "casevac_wind_x_mps") ?? 0,
      windZ: -(projectedFinite(state, "casevac_wind_z_mps") ?? 0),
      precipitation01: precipitation01 ?? 0,
      rotorWash,
      activeSiteId: activeCourseCueSite,
      showApproachCue: ["PICKUP_APPROACH", "DROPOFF_APPROACH"].includes(phase),
      showEscapeCue,
      capsuleCustody: casevacCapsuleVisualState(state),
    });

    const debrief = state?.finished === true
      ? casevacDebriefModel(casevacDebriefEvidence(state))
      : null;
    this.casevacMissionUi?.update({
      streamId: casevacEventStreamId(state),
      strip: casevacMissionStripProjection(state),
      events: casevacObserverEvents(state),
      quiet: {
        active: state?.casevac_quiet === true
          || state?.casevac_quiet_active === true,
        skippable: casevacQuietSeen,
      },
      debrief,
    });
    this.casevacFlightFacts?.update(state);
    return true;
  }

  update(state, dt, nowSeconds, renderFrameMs = dt * 1000) {
    this.configureTerrainMission(state);
    const casevac = isCasevacState(state);
    const opponentPresent = opponentPresentationAllowed(state);
    // The sortie chooser owns Ready. Defer the manifest and all height ranges until gameplay has
    // actually begun, then retain the single shared presentation across pause/replay/restage.
    // Only fetch the multi-megabyte visual terrain when the sim actually has a terrain surface.
    // Constrained builds can explicitly omit terrain truth and retain the sea-level fallback.
    if (state?.ready !== true && state?.terrain_present === true) {
      void this.ensureTerrainPresentation(state);
    }
    const terrainDiagnostics = this.terrainPresentation?.diagnostics?.();
    const radarAltitudeFt = Number(state?.radar_alt_ft);
    if (casevac) {
      // The generic low-altitude scatter is tuned for fast aircraft. At a 1 m hover it turns into
      // repeated luminous spikes through the pad, so CASEVAC uses its bounded authored sites and
      // projected route/collision dressing instead.
      if (terrainDiagnostics?.ambientSceneryEnabled === true)
        void this.terrainPresentation.disableAmbientScenery?.();
    } else if (state?.terrain_micro_required !== true
        && Number.isFinite(radarAltitudeFt)) {
      if (radarAltitudeFt >= 12_000 && terrainDiagnostics?.ambientSceneryEnabled === true) {
        void this.terrainPresentation.disableAmbientScenery?.();
      } else if (radarAltitudeFt <= 6_000
        && this.terrainGovernorSuppressesAmbientScenery !== true
        && terrainDiagnostics?.ambientSceneryEnabled === false) {
        void this.terrainPresentation.enableAmbientScenery?.();
      }
    }
    const nextBanditEntityId = opponentPresent
      ? projectedId(state.bandit_entity_id)
      : "";
    // Padlock is bound to a specific visual tally. It may not silently transfer to a replacement
    // drone/bandit, survive loss of consciousness, or keep tracking stale/replay geometry.
    if (!opponentPresent && padlock && padlockTarget !== "airfield") {
      releasePadlock("no opponent", { announce: false });
    } else if (padlock && state.pilot_conscious === false) {
      releasePadlock("pilot incapacitated");
    } else if (padlock && padlockTarget === "carrier"
        && carrierPadlockSupersededByCombat(state)) {
      releasePadlock("combat task");
    } else if (wingmanPadlockPromotedToPrimary({
      padlock,
      padlockTarget,
      padlockEntityId,
      padlockEngagement,
      state,
    }) && padlockTargetValid(state, "bandit")) {
      // Promotion changes formation slots, not the identity of the aircraft in the pilot's tally.
      // Rebind immediately rather than showing a second, false kill cam at stale w1 coordinates.
      acquirePadlock("bandit", "promotion");
      syncPadlockUi("TARGET 1 selected · same aircraft promoted");
    } else if (padlock && padlockTarget === "bandit" && padlockEntityId
        && nextBanditEntityId !== padlockEntityId) {
      // The primary slot changed under the lock. A promoted wingman is the SAME engagement still
      // running, and making the pilot re-find it by hand is exactly the complaint; a replacement
      // WAVE is a new tally and must still be acquired deliberately, which is the contract that
      // stops a lock silently transferring to an aircraft the pilot never saw arrive.
      if (Number(state.engagement_number) === padlockEngagement
        && padlockTargetValid(state, "bandit")) {
        acquirePadlock("bandit", "auto-jump");
        syncPadlockUi("TARGET 1 selected · wingman engaged");
      } else {
        releasePadlock("target changed");
      }
    } else if (padlock && padlockTarget === "airfield"
        && !padlockTargetValid(state, "airfield")) {
      // Home cannot be "killed": no splash hold, just return to the forward view.
      releasePadlock("recovery ended", { announce: false });
    } else if (padlock && !padlockTargetValid(state, padlockTarget)) {
      // KILL CAM: the lock survives the death of the thing it was locked to, for a beat.
      const nowMs = nowSeconds * 1000;
      if (!padlockKillCamUntilMs) padlockKillCamUntilMs = nowMs + PADLOCK_KILL_CAM_MS;
      const survivor = survivingPadlockTarget(state);
      const heldMs = PADLOCK_KILL_CAM_MS - (padlockKillCamUntilMs - nowMs);
      const cutShort = heldMs >= PADLOCK_KILL_CAM_MINIMUM_MS
        && survivor !== null && contactThreateningPlayer(state, survivor);
      if (nowMs < padlockKillCamUntilMs && !cutShort) {
        padlockPhase = "SPLASH";
      } else if (survivor) {
        acquirePadlock(survivor, cutShort ? "threat" : "auto-jump");
        if (cutShort) syncPadlockUi(`${padlockLabel()} padlock · THREAT`);
      } else {
        releasePadlock("target unavailable");
      }
    } else if (padlock) {
      padlockKillCamUntilMs = 0;
    }
    const playerFrame = this.frameFromState(state, "p", this.playerFrame);
    const banditFrame = opponentPresent
      ? this.frameFromState(state, "b", this.banditFrame)
      : null;
    const nextPlayerEntityId = projectedId(state.player_entity_id);
    if (this.banditEntityId && nextBanditEntityId !== this.banditEntityId) {
      this.banditDamageSmoke.clear();
      this.banditContact.reset();
    }
    if (this.playerEntityId && nextPlayerEntityId !== this.playerEntityId) {
      this.playerDamageSmoke.clear();
      this.cockpitHead.reset(state);
    }
    this.banditEntityId = nextBanditEntityId;
    this.playerEntityId = nextPlayerEntityId;

    this.playerPosition.set(state.px, state.py, -state.pz);
    // Recovery guidance is a shared flight-system presentation. This used to update only inside
    // the CASEVAC branch, so every fixed-wing mission constructed a golden path that never
    // received a frame. Keep the one authority-fed instance live for all missions; it selects
    // detailed recovery gates first and the bounded RTB breadcrumb chain otherwise.
    this.guidancePath?.update(state);
    // A far/coarse resident chunk does not make the cockpit's gorge resident. Wait for local
    // coverage before switching away from the bounded fallback or admitting scale scenery.
    const firstRunTerrainReady = Number(terrainDiagnostics?.localResidentChunks) >= 4;
    this.firstRunValley?.update(
      state,
      this.terrainPresentation?.material ?? null,
      firstRunTerrainReady,
    );
    this.playerForward.copy(playerFrame.forward);
    this.playerUp.copy(playerFrame.up);
    this.playerRight.copy(playerFrame.right);
    this.playerQuaternion.copy(playerFrame.quaternion);
    if (opponentPresent) {
      this.banditPosition.set(state.bx, state.by, -state.bz);
      this.banditQuaternion.copy(banditFrame.quaternion);
    } else {
      this.banditPosition.set(0, 0, 0);
      this.banditQuaternion.identity();
    }
    if (state.recovery_platform === true && Number.isFinite(state.cx)
        && Number.isFinite(state.cy) && Number.isFinite(state.cz)) {
      this.carrierPosition.set(state.cx, state.cy, -state.cz);
      if (Number.isFinite(state.tx) && Number.isFinite(state.ty) && Number.isFinite(state.tz)) {
        this.carrierPadlockPosition.set(state.tx, state.ty, -state.tz);
      } else {
        this.carrierPadlockPosition.copy(this.carrierPosition);
      }
    }
    const airfield = airfieldPadlockPosition(state);
    if (airfield) this.airfieldPadlockPosition.set(airfield.x, airfield.y, -airfield.z);
    if (state.w1_present === 1) {
      this.wingmanPosition.set(state.w1x, state.w1y, -state.w1z);
      // The hot-frame wingman fields deliberately follow the same ${prefix}fx/${prefix}lx naming
      // as the player and primary, so the existing attitude helper reads them unchanged.
      this.wingmanQuaternion.copy(
        this.frameFromState(state, "w1", this.wingmanFrame).quaternion);
    }
    if (state.w2_present === 1) {
      this.wingman2Position.set(state.w2x, state.w2y, -state.w2z);
      this.wingman2Quaternion.copy(
        this.frameFromState(state, "w2", this.wingman2Frame).quaternion);
    }
    if (state.w3_present === 1) {
      this.wingman3Position.set(state.w3x, state.w3y, -state.w3z);
      this.wingman3Quaternion.copy(
        this.frameFromState(state, "w3", this.wingman3Frame).quaternion);
    }
    if (state.rd1_present === 1) {
      this.rapierGunDronePosition.set(state.rd1x, state.rd1y, -state.rd1z);
      this.rapierGunDroneQuaternion.copy(
        this.frameFromState(state, "rd1", this.rapierGunDroneFrame).quaternion);
    }
    if (state.lead_valid === true && Number.isFinite(state.lead_x)
      && Number.isFinite(state.lead_y) && Number.isFinite(state.lead_z)) {
      this.leadPipper.set(state.lead_x, state.lead_y, -state.lead_z);
    }
    this.aim9Presentation.update(state);
    if (opponentPresent) {
      this.combatPresentationSuppressed = false;
      this.gunEffects.visible = true;
      this.consumeCombatEvents(state, nowSeconds);
    } else if (!this.combatPresentationSuppressed) {
      this.combatPresentationSuppressed = true;
      this.packEffectsAdapter?.clear?.();
      this.playerDamageSmoke.clear();
      this.banditDamageSmoke.clear();
      this.banditContact.reset();
      this.banditDestruction.visible = false;
      this.gunEffects.visible = false;
      this.muzzleFlashUntil = -1;
      this.opponentMuzzleFlashUntil = -1;
      this.hitSparkTime = -1;
    }

    const replayExternal = state.replay_external === true;
    const replayCamera = String(state.replay_camera || "CHASE");
    const liveChase = !replayExternal
      && !isCasevacState(state)
      && state.auto_gcas_active !== true
      && this.liveChaseCamera === true;
    this.replayExternalActive = replayExternal;
    this.casevacActive = isCasevacState(state);
    this.externalCameraActive = (replayExternal && replayCamera !== "COCKPIT") || liveChase;
    this.presentationAssets.sync(state, { liveChase });
    this.presentationAssets.playerExteriorSlot.object?.userData
      ?.setWingSweepDegrees?.(state.wing_sweep_deg);
    this.presentationAssets.targetSlot.object?.userData
      ?.setWingSweepDegrees?.(state.opponent_wing_sweep_deg);
    const casevacPresentationActive = this.syncCasevacPresentation(state);
    if (casevacPresentationActive) {
      this.ancaPanel?.update(null);
    } else {
      this.ancaPanel?.update(state);
    }
    this.ensureVisualRuntime();
    const cockpitRoot = this.presentationAssets.cockpitSlot.root;
    const playerExteriorRoot = this.presentationAssets.playerExteriorSlot.root;
    if (casevacPresentationActive) {
      // A default fighter compatibility asset is a false vehicle claim in this mission. The
      // CASEVAC view therefore stays unobstructed rather than substituting a decorative frame.
      cockpitRoot.visible = false;
      playerExteriorRoot.visible = false;
    }
    cockpitRoot.position.copy(this.playerPosition);
    cockpitRoot.quaternion.copy(this.playerQuaternion);
    cockpitRoot.scale.setScalar(1);
    cockpitRoot.updateMatrixWorld(true);
    playerExteriorRoot.position.copy(this.playerPosition);
    playerExteriorRoot.quaternion.copy(this.playerQuaternion);
    playerExteriorRoot.scale.setScalar(1);
    playerExteriorRoot.updateMatrixWorld(true);

    const gunsightAnchor = cockpitRoot.visible
      ? this.presentationAssets.semanticAnchor(
        this.presentationAssets.cockpitSlot,
        "gunsight.origin",
      )
      : null;
    if (gunsightAnchor !== this.periodGunsight.anchor) {
      if (gunsightAnchor) this.periodGunsight.attach(gunsightAnchor);
      else this.periodGunsight.detach();
    }

    if (replayExternal) {
      // Recorded aircraft and carrier motion own the scene. The camera is presentation-only and
      // tracks only recorded frames. Camera choice cannot feed back into physics or replay time.
      if (replayCamera === "COCKPIT") {
        this.camera.position.copy(this.playerPosition)
          .addScaledVector(this.playerUp, 0.6)
          .addScaledVector(this.playerForward, 4.0);
        this.camera.quaternion.copy(this.playerQuaternion);
      } else if (replayCamera === "DECK") {
        const heading = Number(state.cheading) || 0;
        this.camera.position.copy(this.carrierPosition);
        this.camera.position.x -= Math.sin(heading) * 82;
        this.camera.position.y += 23;
        this.camera.position.z += Math.cos(heading) * 82;
        this.localTarget.copy(this.playerPosition).addScaledVector(this.playerUp, 2);
        this.camera.up.set(0, 1, 0);
        this.camera.lookAt(this.localTarget);
      } else {
        this.camera.position.copy(this.playerPosition)
          .addScaledVector(this.playerForward, -28)
          .addScaledVector(this.playerUp, 10)
          .addScaledVector(this.playerRight, 16);
        this.localTarget.copy(this.playerPosition)
          .addScaledVector(this.playerForward, 5)
          .addScaledVector(this.playerUp, 1.5);
        this.camera.up.set(0, 1, 0);
        this.camera.lookAt(this.localTarget);
      }
    } else if (liveChase) {
      this.camera.position.copy(this.playerPosition)
        .addScaledVector(this.playerForward, -22)
        .addScaledVector(this.playerUp, 5.6);
      this.localTarget.copy(this.playerPosition)
        .addScaledVector(this.playerForward, 12)
        .addScaledVector(this.playerUp, 1.2);
      this.chaseCameraUp.set(0, 1, 0).lerp(this.playerUp, 0.35).normalize();
      this.camera.up.copy(this.chaseCameraUp);
      this.camera.lookAt(this.localTarget);
    } else {
      this.updateGimbal(dt);
      const cockpitCamera = cockpitRoot.visible
        ? this.presentationAssets.semanticAnchor(
          this.presentationAssets.cockpitSlot,
          "camera.cockpit",
        )
        : null;
      if (cockpitCamera) {
        cockpitCamera.getWorldPosition(this.camera.position);
      } else {
        // Pack-neutral compatibility eye point. Authored cockpits own their precise camera
        // placement through the camera.cockpit semantic anchor above.
        this.camera.position.copy(this.playerPosition)
          .addScaledVector(this.playerUp, casevac ? 1.15 : 0.6)
          .addScaledVector(this.playerForward, casevac ? 1.25 : 4.0);
      }
      // Positive sensor yaw means look right. In three.js local +Y rotation turns -Z left,
      // hence the deliberate negative sign here.
      const casevacForwardView = casevac && !manualLookActive();
      this.localYawQuaternion.setFromAxisAngle(
        this.yAxis,
        casevacForwardView ? 0 : -sensorYaw,
      );
      this.localPitchQuaternion.setFromAxisAngle(
        this.xAxis,
        casevacForwardView ? -7 * DEG : sensorPitch,
      );
      this.localGimbalQuaternion.copy(this.localYawQuaternion).multiply(this.localPitchQuaternion);
      this.camera.quaternion.copy(this.playerQuaternion).multiply(this.localGimbalQuaternion);
      const combatPadlockRollComfortActive = padlock
        && !manualLookActive()
        && isF22CanopyGlassAirframe(state)
        && state.rapier_pattern_only !== true
        && (padlockTarget === "bandit" || padlockTarget === "wingman");
      if (combatPadlockRollComfortActive) {
        this.padlockVisualInverseCameraQuaternion.copy(this.camera.quaternion).invert();
        this.padlockVisualWorldUpCamera.set(0, 1, 0)
          .applyQuaternion(this.padlockVisualInverseCameraQuaternion);
        const visualRollCorrectionRad = padlockVisualRollCorrectionRad(
          this.padlockVisualWorldUpCamera,
        );
        if (visualRollCorrectionRad !== 0) {
          this.padlockVisualRollQuaternion.setFromAxisAngle(
            this.zAxis,
            visualRollCorrectionRad,
          );
          this.camera.quaternion.multiply(this.padlockVisualRollQuaternion);
        }
      }
    }
    const lowSpeedLensTargetState = casevac
      ? lowSpeedLensTarget(projectedFinite(state, "casevac_lateral_speed_mps"))
      : neutralLowSpeedLens();
    this.lowSpeedLens = advanceLowSpeedLens(
      this.lowSpeedLens,
      lowSpeedLensTargetState,
      dt,
    );
    if (Math.abs(this.camera.fov - this.lowSpeedLens.fovDeg) > 0.001) {
      this.camera.fov = this.lowSpeedLens.fovDeg;
      this.camera.updateProjectionMatrix();
    }
    // Padlock is an orientation aid, not a cinematic camera. Applying buffet/head-lag after the
    // target solve makes the contact and every view-relative cue wander by a degree or two.
    if (casevac || replayExternal || liveChase || padlock) this.cockpitHead.reset(state);
    else this.cockpitHead.update(this.camera, state, dt);
    this.camera.updateMatrixWorld(true);
    // Live frames carry no replay_camera; they are the cockpit view, so the default must
    // be COCKPIT — defaulting to CHASE made this gate constant-false and the canopy glass
    // never rendered anywhere.
    const f22CanopyVisible = isF22CanopyGlassAirframe(state)
      && state.replay_external !== true
      && String(state.replay_camera || "COCKPIT") !== "CHASE";
    updateF22CanopyGlass(this.f22CanopyGlass, {
      position: this.camera.position,
      quaternion: this.playerQuaternion,
      lookQuaternion: this.camera.quaternion,
      visible: f22CanopyVisible && !liveChase,
      frameVisible: f22CanopyVisible && !liveChase
        && !this.hud.usesMobileTacticalProfile()
        && playerSettings.canopyFrame !== false,
    });
    const gunsightPresentation = this.periodGunsight.update(this.camera, state, dt);
    if (casevac) this.periodGunsight.object3d.visible = false;
    if (this.cloudBreakActive) {
      this.cloudBreakPresentation = this.tacticalClouds.updateCloudBreak({
        camera: this.camera,
        nowSeconds,
        terrainStats: this.terrainPresentation?.diagnostics() ?? null,
        trueAirspeedKts: state.true_airspeed_kts,
      });
      this.cloudBreakActive = this.cloudBreakPresentation.active;
    }
    const cloudBreak = this.cloudBreakPresentation;

    const cameraAltitude = Math.max(0, this.camera.position.y);
    let fogDensity;
    if (this.packEnvironmentActive()) {
      // The pack owns the sky, ocean, cloud layers, and linear scene fog. Keep a small equivalent
      // density only for legacy custom shaders that still consume an exponential scalar.
      this.fogColor.copy(this.scene.fog?.color ?? this.fogLow);
      fogDensity = 1 / Math.max(1, Number(this.scene.fog?.far) || 56000);
    } else {
      const atmosphereMix = smoothstep(1800, 14000, cameraAltitude);
      // Visibility is weather truth, but it may never exceed the distance at which the world
      // actually stops. Streamed radius and fog are ONE knob: a 12 km world under 100 km
      // visibility draws terrain that ends at a dead-straight chunk boundary in clear air. The
      // pilot filed that as "still getting some z buffer issues I think" — it is not a depth
      // artefact, it is the edge of the map with no haze over it, and the frame governor created
      // it in Build 114 by shedding view distance without closing the visibility behind it.
      // The VISUAL edge follows visibleWorldRadiusM: fog stays open past the streamed disc
      // only when chunks already reach the Ukraine theatre apron. Otherwise fog closes on the
      // streamed radius so a 48 km Shared/dogfight disc (or a governor shed) is not drawn as a
      // square in clear air with empty sky out to the ±131 km apron.
      const worldRadiusM = Number(this.terrainPresentation?.visibleWorldRadiusM
        ?? this.terrainPresentation?.streamingRadiusM);
      const projectedVisibilityM = casevac
        ? Number(state.casevac_visibility_m)
        : Number(state.visibility_m);
      const reportedVisibilityM = clamp(
        Math.min(
          projectedVisibilityM || CLEAR_AIR_VISIBILITY_M,
          Number.isFinite(worldRadiusM) && worldRadiusM > 0
            // Fog reaches 2% transmission at the reported visibility, so closing it slightly
            // INSIDE the geometric edge is what actually hides the boundary rather than tinting it.
            ? worldRadiusM * WORLD_EDGE_VISIBILITY_FRACTION
            : Number.POSITIVE_INFINITY,
        ),
        150,
        200_000,
      );
      const baseFogDensity = fogDensityForVisibility(reportedVisibilityM);
      this.fogColor.copy(this.fogLow).lerp(this.fogHigh, atmosphereMix);
      if (playerSettings.toyMode !== false) {
        this.toySkyColor ??= new THREE.Color(TOY_PALETTE.sky);
        this.fogColor.lerp(this.toySkyColor, 0.55);
      }
      // Layer/cell definitions describe the weather around the aircraft; local cloud fraction
      // only says whether the eye point is presently in condensate. Never hide nearby clouds just
      // because the pilot is flying through one of the holes between them.
      const cloudTruthActive = PRODUCTION_SIMULATED_CLOUDS_ENABLED
        && ((Array.isArray(state.weather_layers) && state.weather_layers.length > 0)
          || (Array.isArray(state.weather_cells) && state.weather_cells.length > 0));
      this.tacticalClouds.group.visible = cloudTruthActive || cloudBreak.active;
      if (this.tacticalClouds.cloudMesh) {
        this.tacticalClouds.cloudMesh.visible = cloudTruthActive;
        this.tacticalClouds.shadowMesh.visible = cloudTruthActive;
      }
      if (cloudTruthActive) {
        this.tacticalClouds.configureFromState(state);
        this.tacticalClouds.update(
          this.camera.position,
          Number(state.t) || 0,
          this.fogColor,
          baseFogDensity,
          SUN_DIRECTION,
        );
      }
      // Visibility is the authoritative minimum across cloud and falling precipitation from
      // WASM. The renderer changes scattering colour, but must not add invented extinction.
      const localCloudFraction = clamp(Number(state.cloud_fraction_01) || 0, 0, 1);
      const localExtinction = Math.max(0, Number(state.cloud_extinction_per_m) || 0);
      fogDensity = Math.max(baseFogDensity, cloudBreak.fogDensity || 0);
      let cloudColorMix = 0;
      if (localCloudFraction > 0.001 || localExtinction > 0) {
        cloudColorMix = clamp(localCloudFraction * 1.18 + localExtinction * 18, 0, 0.88);
      }
      cloudColorMix = Math.max(cloudColorMix, (cloudBreak.opacity || 0) * 0.94);
      if (cloudColorMix > 0) this.fogColor.lerp(this.cloudFogColor, cloudColorMix);
      this.scene.fog.color.copy(this.fogColor);
      this.scene.fog.density = fogDensity;
    }

    const precipitationConfiguration =
      this.winterPrecipitation.configureFromSnapshot(state);
    if (precipitationConfiguration?.active) {
      this.winterPrecipitation.update({
        cameraPosition: this.camera.position,
        simulationTimeSeconds: Number(state.t) || 0,
        viewportHeight:
          this.renderer.domElement.clientHeight || this.renderer.domElement.height || 720,
        pixelRatio: this.renderer.getPixelRatio(),
      });
    }

    // The bridge owns the one terrain-frame transform used by both physics and presentation.
    // Shared-world sorties apply the inverse room origin; authored hero/coastal/Rapier cells use
    // their mission contract's fixed source anchor and remain excluded from remote presentation.
    const terrainPlacementEastM = Number(state.terrain_placement_east_m);
    const terrainPlacementNorthM = Number(state.terrain_placement_north_m);
    const terrainWindX = Number(
      casevac ? state.casevac_wind_x_mps : state.wind_x_mps,
    ) || 0;
    // Simulation +Z is north while the renderer mirrors Z.
    const terrainWindZ = -(Number(
      casevac ? state.casevac_wind_z_mps : state.wind_z_mps,
    ) || 0);
    const snowDepthM = Math.max(0, Number(state.snow_depth_m) || 0);
    const snowWaterEquivalentM =
      Math.max(0, Number(state.snow_water_equivalent_m) || 0);
    const terrainSnowCover01 = clamp(
      Math.max(snowDepthM / 0.08, snowWaterEquivalentM / 0.015),
      0,
      1,
    );
    const terrainSnowWetness01 = clamp(
      Number(state.snow_liquid_water_fraction_01) || 0,
      0,
      1,
    );
    const terrainGlazeIce01 = clamp(
      (Number(state.glaze_ice_thickness_m) || 0) / 0.002,
      0,
      1,
    );
    this.terrainPresentation?.update({
      cameraPosition: this.camera.position,
      cameraAglM: Number(state.radar_alt_ft) * 0.3048,
      deltaSeconds: dt,
      elapsedSeconds: nowSeconds,
      windX: terrainWindX,
      windZ: terrainWindZ,
      fogColor: this.fogColor,
      fogDensity,
      sunDirection: SUN_DIRECTION,
      snowCover01: terrainSnowCover01,
      snowWetness01: terrainSnowWetness01,
      glazeIce01: terrainGlazeIce01,
      placementEastM: Number.isFinite(terrainPlacementEastM) ? terrainPlacementEastM : 0,
      placementNorthM: Number.isFinite(terrainPlacementNorthM) ? terrainPlacementNorthM : 0,
    });

    updateConventionalRunwayPresentation(
      this.conventionalRunway, state, this.terrainPresentation?.material?.uniforms ?? null);
    const isCarrier = state.carrier === true;
    const isRecoveryPlatform = state.recovery_platform === true;
    const banditAlive = opponentPresent && aircraftAlive(state, "opponent_terminal_state",
      state.bandit_alive !== false && state.fight !== "Splash");
    const banditBodyPresent = opponentPresent
      && state.opponent_body_present !== false
      && state.rapier_pattern_only !== true;
    const targetRoot = this.presentationAssets.targetSlot.root;
    const carrierRoot = this.presentationAssets.carrierSlot.root;
    const escortRoot = this.presentationAssets.escortSlot.root;
    targetRoot.visible = banditBodyPresent;
    carrierRoot.visible = isRecoveryPlatform;
    escortRoot.visible = isCarrier && PRODUCTION_ESCORT_PRESENTATION_ENABLED;
    if (isRecoveryPlatform) {
      // Sim frame X=east, Y=up, Z=north; render flips Z. Deck-centre origin at deck height.
      // The hull follows the moving deck's bow-up pitch; water effects use a separate level root.
      applyCarrierRootPose(THREE, carrierRoot, state, {
        followPitch: true,
        scratch: this.carrierRuntime.poseScratch,
      });
      // Presentation formation is derived only from the projected carrier frame. The model origin
      // sits five metres above its waterline socket; formation truth remains outside the renderer.
      if (isCarrier) {
        applyEscortFormationPose(THREE, escortRoot, state, {
          station: "starboard-quarter",
          alongMetres: -760,
          crossMetres: 460,
          waterlineY: 5,
        });
      }
      const carrierVisual = this.presentationAssets.carrierSlot.object;
      if (isCarrier && carrierVisual?.userData.structure) {
        updateCarrierVisual(
          carrierVisual,
          state,
          nowSeconds,
          this.fogColor,
          fogDensity,
          carrierRoot.position.y,
        );
      }
      if (Number.isFinite(state.ax)) this.aimPoint.set(state.ax, state.ay, -state.az);
      else if (Number.isFinite(state.tx)) this.aimPoint.set(state.tx, state.ty, -state.tz);
      this.approachCueDirection.copy(this.aimPoint).sub(this.playerPosition);
      const cueHorizontal = Math.hypot(
        this.approachCueDirection.x,
        this.approachCueDirection.z,
      );
      const directorOffset = Number(state.approach_director_pitch_deg) * DEG;
      if (cueHorizontal > 1e-6 && Number.isFinite(directorOffset)) {
        const directorPitch = Math.atan2(this.approachCueDirection.y, cueHorizontal)
          + directorOffset;
        const directorHorizontal = Math.cos(directorPitch);
        this.approachDirectorPoint.set(
          this.approachCueDirection.x / cueHorizontal * directorHorizontal,
          Math.sin(directorPitch),
          this.approachCueDirection.z / cueHorizontal * directorHorizontal,
        ).multiplyScalar(10000).add(this.playerPosition);
      }
      this.deckRelativeVelocity.set(state.deck_vx, state.deck_vy, -state.deck_vz);
      if (this.deckRelativeVelocity.lengthSq() > 1e-6) {
        this.deckFlightPathPoint.copy(this.playerPosition)
          .addScaledVector(this.deckRelativeVelocity.normalize(), 10000);
      }
    }
    // Fail-silent: flight_audio disables itself permanently on any error rather than
    // letting an audio problem reach the flight kernel. Mute follows player settings
    // and pause — the view loop still ticks while paused (dt=0), so audio must gate here.
    updateFlightAudio(state, {
      muted: casevac
        || !playerSettings.audio
        || pauseReasons.size > 0
        || state?.paused === true,
      triggerHeld: !casevac && isGkeyHeld(8),
      radioVoiceEnabled: playerSettings.radioVoice !== false,
      music: playerSettings.music !== false,
      interfaceSounds: playerSettings.interfaceSounds !== false,
      scene: readyScreen?.classList.contains("visible") ? "title" : "flight",
      toyMode: playerSettings.toyMode !== false,
      nowSeconds,
    });
    updateCasevacAudio(state, {
      muted: !casevac
        || !playerSettings.audio
        || pauseReasons.size > 0
        || state?.paused === true,
    });
    updateCarrierRuntimePresentation(
      this.carrierRuntime,
      this.presentationAssets.carrierSlot.object,
      state,
      nowSeconds,
      this.fogColor,
      fogDensity,
    );
    // Deliberately do not dispatch event.platform.wake.v1 here. The pack's one-shot showcase wake
    // has no moving-anchor contract; production keeps the continuously attached, sea-level shader
    // wake driven by authoritative carrier pose until that contract can preserve ship motion.

    if (opponentPresent) {
      targetRoot.position.copy(this.banditPosition);
      targetRoot.quaternion.copy(this.banditQuaternion);
      if (playerSettings.toyMode !== false && !banditAlive) {
        if (this.toyDownedAt == null) this.toyDownedAt = nowSeconds;
        const pose = downedToyPose(nowSeconds - this.toyDownedAt);
        targetRoot.position.y += pose.y;
        targetRoot.rotateX(pose.pitch);
        targetRoot.rotateZ(pose.roll);
        targetRoot.rotateY(pose.yaw);
      } else {
        this.toyDownedAt = null;
      }
    } else {
      this.toyDownedAt = null;
    }
    const wingmanRoot = this.presentationAssets.wingmanSlot.root;
    const wingmanPresent = opponentPresent
      && state.w1_present === 1
      && state.w1_alive === 1;
    wingmanRoot.visible = wingmanPresent;
    if (wingmanPresent) {
      wingmanRoot.position.copy(this.wingmanPosition);
      wingmanRoot.quaternion.copy(this.wingmanQuaternion);
      wingmanRoot.scale.setScalar(1);
      wingmanRoot.updateMatrixWorld(true);
    }
    const wingman2Root = this.presentationAssets.wingman2Slot.root;
    const wingman2Present = opponentPresent
      && state.w2_present === 1
      && state.w2_alive === 1;
    wingman2Root.visible = wingman2Present;
    if (wingman2Present) {
      wingman2Root.position.copy(this.wingman2Position);
      wingman2Root.quaternion.copy(this.wingman2Quaternion);
      wingman2Root.scale.setScalar(1);
      wingman2Root.updateMatrixWorld(true);
    }
    const wingman3Root = this.presentationAssets.wingman3Slot.root;
    const wingman3Present = opponentPresent
      && state.w3_present === 1
      && state.w3_alive === 1;
    wingman3Root.visible = wingman3Present;
    if (wingman3Present) {
      wingman3Root.position.copy(this.wingman3Position);
      wingman3Root.quaternion.copy(this.wingman3Quaternion);
      wingman3Root.scale.setScalar(1);
      wingman3Root.updateMatrixWorld(true);
    }
    const rapierGunDroneRoot = this.presentationAssets.rapierGunDroneSlot.root;
    const rapierGunDronePresent = state.rd1_present === 1 && state.rd1_alive === 1;
    rapierGunDroneRoot.visible = rapierGunDronePresent;
    if (rapierGunDronePresent) {
      rapierGunDroneRoot.position.copy(this.rapierGunDronePosition);
      rapierGunDroneRoot.quaternion.copy(this.rapierGunDroneQuaternion);
      rapierGunDroneRoot.scale.setScalar(1);
      rapierGunDroneRoot.updateMatrixWorld(true);
    }
    // Keep authored geometry at physical scale. A separate depth-tested contact owns the exact
    // 8–14 px readability floor and fades with hysteresis at the mesh hand-off.
    if (opponentPresent) {
      targetRoot.scale.setScalar(1);
      targetRoot.updateMatrixWorld(true);
      const contact = this.banditContact.update({
        camera: this.camera,
        renderer: this.renderer,
        target: targetRoot,
        targetDiameterMetres:
          this.presentationAssets.targetSlot.boundingSphereDiameterMetres ?? 12,
        visible: banditBodyPresent && banditAlive,
        deltaSeconds: dt,
      });
      targetRoot.visible = banditBodyPresent && (!banditAlive || contact.modelVisible);
      const targetVisual = this.presentationAssets.targetSlot.object;
      if (targetVisual?.userData.rotodome) {
        targetVisual.userData.rotodome.rotation.y = nowSeconds * 0.42;
      }
    } else {
      targetRoot.visible = false;
    }
    if (opponentPresent) {
      this.updateBanditDestruction(banditAlive, nowSeconds);
      this.updateGunEffects(state, nowSeconds);
      this.updateDamageSmoke(state, nowSeconds, fogDensity);
    }
    this.playerVortices.update({
      visible: this.externalCameraActive && state.player_alive !== false
        && state.runway_weight_on_wheels !== true && !this.casevacActive,
      position: this.playerPosition,
      quaternion: this.playerQuaternion,
      gLoad: Number(state.g_actual),
      dt,
    });
    this.banditVortices.update({
      visible: opponentPresent && banditBodyPresent && banditAlive && targetRoot.visible,
      position: this.banditPosition,
      quaternion: this.banditQuaternion,
      forward: this.banditFrame.forward,
      speedMps: Number(state.opponent_speed_mps ?? state.speed_mps) || 180,
      dt,
    });
    this.remoteAircraft.update(dt, this.camera.position, { historicalReplay: replayExternal });

    this.sky.mesh.position.copy(this.camera.position);
    this.sky.uniforms.uAltitude.value = cameraAltitude;
    if (!this.packEnvironmentAdapter) {
      const terrainId = this.terrainPresentation?.diagnostics?.().terrainId;
      // Far field over Ukraine (and any land theatre) is the horizon apron, not ocean. The
      // decision-support sea only fills the frame when there is no terrain presentation at all.
      this.sea.mesh.visible = !terrainId;
    }
    this.sea.mesh.position.set(this.camera.position.x, 0, this.camera.position.z);
    this.sea.uniforms.uAltitude.value = cameraAltitude;
    this.sea.uniforms.uFogColor.value.copy(this.fogColor);
    this.sea.uniforms.uFogDensity.value = fogDensity;
    this.sea.uniforms.uTime.value = nowSeconds;
    const windTargetX = terrainWindX;
    const windTargetZ = terrainWindZ;
    const windBlend = expStep(0.55, dt); // weather/turbulence changes must not rotate the sea frame-to-frame
    this.sea.uniforms.uWind.value.x += (windTargetX - this.sea.uniforms.uWind.value.x) * windBlend;
    this.sea.uniforms.uWind.value.y += (windTargetZ - this.sea.uniforms.uWind.value.y) * windBlend;
    this.sea.uniforms.uWindSpeed.value = this.sea.uniforms.uWind.value.length();

    const recoveryShadowRelevant = isRecoveryPlatform
      && (state.catapult_active === true
        || this.camera.position.distanceToSquared(carrierRoot.position) <= 2_500 ** 2);
    const shadowMode = replayExternal ? "replay" : recoveryShadowRelevant ? "carrier" : "combat";
    const shadowFocus = recoveryShadowRelevant ? carrierRoot.position : this.playerPosition;
    const activeForeground = state?.session_phase === "ACTIVE"
      && !replayExternal
      && dt > 0
      && document.visibilityState === "visible";
    const measuredFrameMs = Number.isFinite(Number(renderFrameMs)) && Number(renderFrameMs) > 0
      ? Number(renderFrameMs) : dt * 1000;
    if (this.visualRuntime?.initialized) {
      // Establish the authored sun direction first; the shared runtime then owns shadow-map
      // bounds, texel snapping, adaptive resolution, post-processing and the final color transform.
      this.sunTarget.position.copy(shadowFocus);
      this.sun.position.copy(shadowFocus).addScaledVector(SUN_DIRECTION, 1600);
      this.visualRuntime.update({
        deltaSeconds: dt,
        elapsedSeconds: nowSeconds,
        frameTimeMs: measuredFrameMs,
        activeForeground,
        // Production resolution is an actuator of the phase-causal governor. Feeding raw RAF
        // time into the legacy EMA here would still punish pixels for simulation/terrain stalls.
        adaptiveResolutionSampling: false,
        mode: shadowMode,
        shadowFocus,
      });
      this.visualRuntime.render(dt);
    } else {
      this.directAdaptiveResolution.setMode(shadowMode);
      // The outer causal governor owns nudgeDown/nudgeUp for this production path too.
      this.updateSunAndShadows(shadowMode, shadowFocus);
      this.renderer.render(this.scene, this.camera);
    }
    const hudFrame = this.hudFrame;
    hudFrame.state = state;
    hudFrame.aimPoint = isRecoveryPlatform ? this.aimPoint : null;
    hudFrame.directorPoint = isRecoveryPlatform ? this.approachDirectorPoint : null;
    hudFrame.flightPathPoint = isRecoveryPlatform ? this.deckFlightPathPoint : null;
    hudFrame.sensorYaw = sensorYaw;
    hudFrame.sensorPitch = sensorPitch;
    // The HUD frame carries the same current eye-line offsets that orient the render camera.
    // Forward symbology can therefore remain airframe-referenced during drag/two-finger look and
    // throughout the smooth return to boresight. Padlock retains its existing sensor contract.
    hudFrame.lookYaw = padlock ? 0 : sensorYaw;
    hudFrame.lookPitch = padlock ? 0 : sensorPitch;
    hudFrame.padlock = !casevac && padlock;
    hudFrame.padlockTarget = padlockTarget;
    hudFrame.padlockTargetPosition = padlockTarget === "carrier"
      ? this.carrierPadlockPosition
      : padlockTarget === "airfield" ? this.airfieldPadlockPosition
      : padlockTarget === "traffic2" ? this.wingman2Position
      : padlockTarget === "traffic3" ? this.wingman3Position
      : padlockTarget === "wingman" ? this.wingmanPosition
      : this.banditPosition;
    hudFrame.padlockTargetEntityId = padlockEntityId;
    hudFrame.wingmanPresent = state.w1_present === 1 && state.w1_alive === 1;
    hudFrame.padlockPhase = padlockPhase;
    hudFrame.manualLookActive = manualLookActive();
    hudFrame.periodGunsightVisible = gunsightPresentation.visible;
    hudFrame.triggerHeld = !casevac && isGkeyHeld(8);
    hudFrame.dt = dt;
    hudFrame.now = nowSeconds;
    this.lastFrameNowSeconds = nowSeconds;
    hudFrame.shoulderHandoffLatched = this.shoulderHandoffAtS !== undefined
      && nowSeconds - this.shoulderHandoffAtS < 0.35;
    this.hud.draw(hudFrame);
  }

  presentationDiagnostics() {
    let pickupEscapeCueVisible = false;
    let visibleEscapeCueCount = 0;
    this.casevacScenery?.group.traverse((object) => {
      if (object.userData.casevac?.kind !== "escape-cue"
          || object.visible !== true) return;
      visibleEscapeCueCount += 1;
      if (object.userData.casevac.siteId === CASEVAC_PICKUP_SITE_ID)
        pickupEscapeCueVisible = true;
    });
    return Object.freeze({
      ...this.presentationAssets.diagnostics(),
      visualRuntime: this.visualRuntime?.diagnostics() ?? null,
      directResolution: this.visualRuntime?.initialized
        ? null : this.directAdaptiveResolution.status(),
      visualRuntimeError: this.visualRuntimeError,
      terrain: this.terrainPresentation?.diagnostics() ?? null,
      terrainError: this.terrainPresentationError,
      firstRunValley: this.firstRunValley?.diagnostics() ?? null,
      cloudBreak: this.tacticalClouds.cloudBreakDiagnostics(),
      winterPrecipitation: this.winterPrecipitation.diagnostics(),
      multiplayer: this.remoteAircraft.diagnostics(),
      casevac: Object.freeze({
        active: Boolean(this.casevacScenery),
        pickupEscapeCueVisible,
        visibleEscapeCueCount,
      }),
    });
  }

  syncRemotePlayers(snapshot, ownPlayerId, localState) {
    this.remoteAircraft.sync(snapshotForTerrainFrame(snapshot, localState), ownPlayerId);
    return this.remoteAircraft.aircraft.size;
  }

  clearRemotePlayers() {
    this.remoteAircraft.sync({ players: [], bogeys: [] }, null);
  }

  async dispose() {
    if (this.disposed) return;
    this.disposed = true;
    this.resetCasevacPresentation();
    this.visualRuntimeEpoch += 1;
    this.terrainPresentationRequestEpoch += 1;
    this.terrainPresentationAbortController?.abort();
    this.terrainPresentationAbortController = null;
    this.terrainPresentation?.dispose();
    this.terrainPresentation = null;
    this.terrainPresentationKey = null;
    this.terrainPresentationRequestedKey = null;
    this.terrainPresentationFailureKey = null;
    this.terrainPresentationRetryAtMs = 0;
    await this.terrainPresentationPromise?.catch(() => undefined);
    await this.terrainSceneryEraPromise?.catch(() => undefined);
    await this.visualRuntimeTransitions.idle();
    const visualRuntime = this.visualRuntime;
    this.visualRuntime = null;
    if (visualRuntime) await visualRuntime.dispose().catch(() => undefined);
    this.periodGunsight.dispose();
    this.f22CanopyGlass.group.removeFromParent();
    this.f22CanopyGlass.dispose();
    this.banditContact.dispose();
    this.guidancePath?.dispose();
    this.firstRunValley?.dispose();
    await this.remoteAircraft.dispose();
    this.tacticalClouds.dispose();
    this.winterPrecipitation.dispose();
    this.playerDamageSmoke.dispose();
    this.banditDamageSmoke.dispose();
    this.playerVortices.group.removeFromParent();
    this.playerVortices.dispose();
    this.banditVortices.group.removeFromParent();
    this.banditVortices.dispose();
    this.carrierRuntime.recovery.group.removeFromParent();
    this.carrierRuntime.water.group.removeFromParent();
    this.conventionalRunway.group.removeFromParent();
    disposeSceneResources(this.carrierRuntime.recovery.group);
    disposeSceneResources(this.carrierRuntime.water.group);
    disposeSceneResources(this.conventionalRunway.group);
    this.sky.mesh.removeFromParent();
    this.sea.mesh.removeFromParent();
    this.banditDestruction.removeFromParent();
    this.gunEffects.removeFromParent();
    this.aim9Presentation.dispose();
    disposeSceneResources(this.sky.mesh);
    disposeSceneResources(this.sea.mesh);
    disposeSceneResources(this.banditDestruction);
    disposeSceneResources(this.gunEffects);
    await this.presentationAssets.dispose();
    if (this.scene.environment === this.environmentTarget.texture) this.scene.environment = null;
    this.environmentTarget.dispose();
    this.renderer.dispose();
  }

  toggleLiveChaseCamera() {
    if (this.casevacActive || this.replayExternalActive) return false;
    this.liveChaseCamera = !this.liveChaseCamera;
    this.playerVortices?.clear?.();
    if (viewStatus) {
      viewStatus.textContent = this.liveChaseCamera
        ? "Chase camera · F2 / R3"
        : "Cockpit camera · F2 / R3";
    }
    return true;
  }
}

function installGamepadInput(view) {
  if (typeof navigator.getGamepads !== "function") return;

  const source = "gamepad:standard";
  const held = new Map();
  let previous = {};
  let connectedIndex = null;
  let gamepadYawActive = false;
  let waitForNeutral = true;
  let flyingWithPad = false;
  let padHelp = false;
  let padCycle = false;

  function setHeld(code, active, gkey, directThrottleIncrease = undefined) {
    if (held.get(code) === active) return;
    held.set(code, active);
    if (active) {
      pressMappedKey(code, source, gkey, directThrottleIncrease);
      if (gkey === 8) view.hud.armAudio();
    } else {
      releaseMappedKey(code, source);
    }
  }

  function releaseGamepad() {
    for (const [code, active] of held) {
      if (active) releaseMappedKey(code, source);
    }
    held.clear();
    if (gamepadYawActive) {
      bridge?.SetAnalogYawControl?.(0);
      gamepadYawActive = false;
    }
    releaseDirectFlightAxes(source);
    gamepadLookActive = false;
    previous = {};
  }

  function disconnectPilotPad() {
    releaseGamepad();
    waitForNeutral = true;
    if (flyingWithPad && !pauseReasons.size && latestState?.session_phase === "ACTIVE")
      setPauseReason("session", true);
    flyingWithPad = false;
  }

  pollContinuousInput = (dt) => {
    const raw = [...(navigator.getGamepads?.() ?? [])]
      .find((candidate) => candidate?.connected !== false
        && candidate?.mapping === "standard");
    const gearHandleDown = String(latestState?.gear_handle || "").toUpperCase() === "DOWN"
      || Number(latestState?.gear_nose) > 0.1;
    const landingExpo = gearHandleDown
      || latestState?.overhead_next_gate_needs_gear === true
      || (latestState?.overhead_course_active === true && latestState?.overhead_next_gate_id === "FINAL");
    const state = standardGamepadState(raw, previous, { expo: landingExpo ? 0.55 : 0.35 });
    if (!state.connected) {
      if (connectedIndex !== null) {
        recorder.event("mobile_control", "gamepad_disconnected", {
          profile: "dual_stick",
          index: connectedIndex,
        });
        connectedIndex = null;
        disconnectPilotPad();
      }
      return;
    }
    if (connectedIndex !== state.index) {
      disconnectPilotPad();
      connectedIndex = state.index;
      waitForNeutral = true;
      recorder.event("mobile_control", "gamepad_connected", {
        profile: "dual_stick",
        mapping: "standard",
        index: state.index,
      });
    }

    const help = buttonDown(raw, 8);
    const cycle = buttonDown(raw, 10);
    const newHelp = help && !padHelp;
    const newCycle = cycle && !padCycle;
    padHelp = help;
    padCycle = cycle;
    const inactive = document.hidden || !document.hasFocus() || document.querySelector("dialog[open]");
    if (!inactive && newHelp && (pauseReasons.has("help")
        || (!waitForNeutral && pauseReasons.size === 0))) {
      setPauseReason("help", view.hud.toggleLegend());
      waitForNeutral = true;
    }
    if (inactive || pauseReasons.size > 0 || readyScreen.classList.contains("visible")) {
      waitForNeutral = true;
      releaseGamepad();
      return;
    }
    if (waitForNeutral) {
      if (padAtRest(raw)) waitForNeutral = false;
      releaseGamepad();
      return;
    }

    if (!padAtRest(raw)) flyingWithPad = true;
    if (newCycle) cyclePadlockTarget();
    setDirectFlightAxes(source, state.roll, state.pitch);
    if (state.yaw !== 0 || gamepadYawActive) {
      bridge?.SetAnalogYawControl?.(state.yaw);
      gamepadYawActive = state.yaw !== 0;
    }
    const weightOnWheels = latestState?.runway_weight_on_wheels === true;
    // Fleet flight layout (owner, 6 Nov 2026) + landing extension:
    // A guns, B padlock, X limit override, Y wheel brakes (WoW), LB/RB rudder, RT/LT throttle,
    // D-pad Up RTB / Down Gear / Left Flaps Up / Right Flaps Down, R3 Chase Cam.
    setHeld("Gamepad:A", state.fire, 8);
    setHeld("Gamepad:Limiter", state.limitOverride, 12);
    setHeld("Gamepad:LT", state.throttleDown || (state.brakeHeld && weightOnWheels && !state.throttleUp), 7, false);
    setHeld("Gamepad:RT", state.throttleUp, 6, true);
    setHeld("Gamepad:Gear", state.gear, 13);
    setHeld("Gamepad:FlapsUp", state.flapsUp, 14);
    setHeld("Gamepad:FlapsDown", state.flapsDown, 15);
    if (state.rtbPressed
        && latestState?.session_phase === "ACTIVE"
        && latestState?.player_rtb_active !== true
        && !isCasevacState()
        && typeof bridge?.RequestReturnToBase === "function") {
      bridge.RequestReturnToBase();
    }
    if (state.cameraTogglePressed && typeof view?.toggleLiveChaseCamera === "function") {
      view.toggleLiveChaseCamera();
    }
    if (state.padlockPressed) {
      togglePadlock();
      recorder.event("mobile_control", "gamepad_padlock", {
        profile: "dual_stick",
      });
    }

    gamepadLookActive = Math.abs(state.lookX) + Math.abs(state.lookY) > 0.001;
    if (gamepadLookActive) {
      ({ yawRad: sensorYaw, pitchRad: sensorPitch } = applyLookDelta(
        { yawRad: sensorYaw, pitchRad: sensorPitch },
        gamepadLookDelta(state, dt),
        { yawRad: MAX_GIMBAL_YAW, pitchRad: MAX_GIMBAL_PITCH },
      ));
      padlockTrackEstablished = false;
      syncPlayerGunTargetPadlockRollAssist();
      gimbalReturnFast = false;
    } else if (previous.lookActive) {
      gimbalReturnFast = true;
    }
    previous = {
      padlock: state.padlock,
      rtb: state.rtb,
      gear: state.gear,
      flapsUp: state.flapsUp,
      flapsDown: state.flapsDown,
      cameraToggle: state.cameraToggle,
      lookActive: gamepadLookActive,
    };
  };

  window.addEventListener("gamepaddisconnected", event => {
    if (event.gamepad.index === connectedIndex) disconnectPilotPad();
  });
  window.addEventListener("pagehide", releaseGamepad);
}

function installMobileInput(view) {
  if (!mobileControls || !touchControls) return;

  view.hud.setTouchMode?.(true);
  const TILT_DEADZONE = 5;
  const TILT_RELEASE = 3;
  const PITCH_GAIN = 1.15;
  const ROLL_GAIN = 1;
  const TILT_TRIM_AUTHORITY = 0.15;
  const activeControls = new Map();
  const tiltKeys = { pitch: null, roll: null };
  const tiltTitle = tiltPrompt?.querySelector("strong");
  const tiltCopy = tiltPrompt?.querySelector("p");
  const orientationSupported = typeof globalThis.DeviceOrientationEvent !== "undefined";
  let tiltState = "off";
  let orientationListening = false;
  let calibration = null;
  let calibrationAngle = null;
  let latestOrientation = null;
  let filteredPitch = 0;
  let filteredRoll = 0;
  let lastOrientationSampleMs = null;
  let primaryRollCommand = 0;
  let primaryPitchCommand = 0;
  let tiltRollTrim = 0;
  let throttleRockerPointerId = null;
  let throttleRockerControl = null;
  const virtualStickKeyboardCodes = new Set();
  const casevacStickAxes = { pitch: null, roll: null, yaw: null };
  let virtualStickPointerId = null;
  // Throttle-as-a-rate state. The lever is integrated here rather than read back from the kernel
  // so a dropped frame cannot ratchet the setting, and so the first touch of the sortie inherits
  // whatever power the beat started at instead of snapping to the thumb. Hold rate follows
  // throttle_rate_schedule.js (mirrors sim/ThrottleInputSchedule.cs): fine on finals at low
  // lever, coarse in the fight / go-around band.
  const THROTTLE_STICK_DEADZONE = 0.12;
  let throttleRate = 0;
  let throttleLever = null;
  let throttleIntegratorFrame = 0;
  let throttleIntegratorLastMs = 0;
  let targetStickPointerId = null;
  let targetStickX = 0;
  let targetStickY = 0;
  let flightGesture = null;
  let targetGesture = null;
  let suspended = false;
  let frozen = false;
  let frozenRestartSent = false;
  const tiltCalibration = new StableTiltCalibration();
  const tiltWatchdog = new TiltSensorWatchdog({
    onStale: handleOrientationStale,
    onFallback: () => {
      if (!suspended && !frozen && !document.hidden
          && (tiltState === "waiting" || tiltState === "enabled")) {
        useThumbStick("TILT SIGNAL LOST · STICK");
      }
    },
  });

  function status(message) {
    if (!tiltStatus) return;
    const full = String(message || "TILT TRIM OFF");
    const compact = /REQUEST/i.test(full) ? "TILT…"
      : /CENTRING|HOLD LEVEL/i.test(full) ? "TILT SET"
        : /CENTRED|RECENTRED/i.test(full) ? "TILT ON"
          : /LOST/i.test(full) ? "TILT LOST"
            : /DENIED/i.test(full) ? "TILT NO"
              : /UNAVAILABLE/i.test(full) ? "NO TILT"
                : /STICK/i.test(full) ? "STICK"
                  : /OFF/i.test(full) ? "TILT OFF"
                    : "TILT";
    tiltStatus.textContent = compact;
    tiltStatus.title = full;
    tiltStatus.hidden = /^TILT TRIM OFF$/i.test(full);
    tiltStatus.dataset.state = tiltStatus.hidden ? "off"
      : /CENTRED|RECENTRED/i.test(full) ? "enabled"
        : /REQUEST|CENTRING|HOLD LEVEL/i.test(full) ? "waiting"
          : /LOST|DENIED|UNAVAILABLE/i.test(full) ? "fault" : "available";
    tiltStatus.setAttribute("aria-label",
      `Optional tilt trim · ${full}`);
  }

  function controlContext() {
    const narrowEdge = Math.min(window.innerWidth, window.innerHeight);
    return {
      profile: "dual_stick",
      orientation: portraitMedia?.matches ? "portrait" : "landscape",
      viewport: narrowEdge <= 420 ? "compact" : narrowEdge <= 700 ? "phone" : "tablet",
      assisted: document.documentElement.classList.contains("portrait-assist"),
      tilt_supported: orientationSupported,
      tilt_authority: TILT_TRIM_AUTHORITY,
      standalone: window.matchMedia?.("(display-mode: standalone)").matches === true
        || navigator.standalone === true,
    };
  }

  function emitControlContext() {
    recorder.context("mobile_control", controlContext());
  }

  function syncMobileHudProfile() {
    view.hud.setPresentationProfile?.(
      portraitMedia?.matches ? "portrait_dual_stick" : "touch_dual_stick",
    );
  }

  function screenAngle() {
    const raw = window.screen?.orientation?.angle ?? window.orientation ?? 0;
    return ((Number(raw) || 0) % 360 + 360) % 360;
  }

  function orientationAxes(event) {
    if (event.beta == null || event.gamma == null) return null;
    const beta = Number(event.beta);
    const gamma = Number(event.gamma);
    if (!Number.isFinite(beta) || !Number.isFinite(gamma)) return null;
    const angle = screenAngle();
    if (angle === 90) return { roll: beta, pitch: -gamma, angle };
    if (angle === 270) return { roll: -beta, pitch: gamma, angle };
    if (angle === 180) return { roll: -gamma, pitch: -beta, angle };
    return { roll: gamma, pitch: beta, angle };
  }

  function angleDelta(value, centre) {
    return ((value - centre + 540) % 360) - 180;
  }

  function releaseTiltAxes() {
    for (const axis of ["pitch", "roll"]) {
      const code = tiltKeys[axis];
      if (code) releaseMappedKey(code, `tilt:${axis}`);
      tiltKeys[axis] = null;
    }
    tiltRollTrim = 0;
    applyFlightStick();
  }

  function updateTiltAxis(axis, value, negativeCode, positiveCode) {
    const source = `tilt:${axis}`;
    const active = tiltKeys[axis];
    if (active) {
      const keep = active === negativeCode ? value < -TILT_RELEASE : value > TILT_RELEASE;
      if (keep) return;
      releaseMappedKey(active, source);
      tiltKeys[axis] = null;
    }
    const next = value <= -TILT_DEADZONE ? negativeCode : value >= TILT_DEADZONE ? positiveCode : null;
    if (next && pressMappedKey(next, source)) tiltKeys[axis] = next;
  }

  function setAnalogRollCommand(value) {
    primaryRollCommand = clamp(Number(value) || 0, -1, 1);
    return applyFlightStick();
  }

  function forceAnalogRollNeutral() {
    primaryRollCommand = 0;
    return applyFlightStick();
  }

  function updateAnalogRoll(value) {
    tiltRollTrim = mobileRollCommand(value) * TILT_TRIM_AUTHORITY;
    return applyFlightStick();
  }

  function setAnalogPitchCommand(value) {
    primaryPitchCommand = clamp(Number(value) || 0, -1, 1);
    return applyFlightStick();
  }

  function applyFlightStick() {
    // CASEVAC uses the fixed-wing analog roll channel as lateral translation. Tilt trim is a
    // fighter-only convenience, so never let a held yaw stick turn device lean into helicopter
    // drift; CASEVAC movement is owned explicitly by the left-stick key grammar below.
    if (isCasevacState(latestState)) {
      releaseDirectFlightAxes("touch");
      return false;
    }
    // Gated on the RIGHT stick now, because that is the one that flies. Gating on the left stick
    // meant roll and pitch were released the moment the thumb came off the throttle.
    if (targetStickPointerId === null) {
      releaseDirectFlightAxes("touch");
      return false;
    }
    return setDirectFlightAxes("touch",
      clamp(primaryRollCommand + tiltRollTrim, -1, 1),
      primaryPitchCommand);
  }

  function releaseThrottleRockerCommand(control) {
    if (!control) return;
    // WAVE OFF can co-own Touch:KeyW. Only the owner that sends the final key-up may discard the
    // pending tap; otherwise releasing the rocker would change the still-held wave-off command.
    const wasDirect = directThrottleHeld.has(control.code);
    const released = releaseMappedKey(control.code, control.source);
    // The source-aware direct hold never leaves a deferred tap behind; only a legacy keyboard-
    // grammar edge (older bridge, or a co-owned wave-off press) still needs release suppression.
    if (released && !wasDirect
      && typeof bridge?.SuppressPendingThrottleTap === "function") {
      bridge.SuppressPendingThrottleTap(control.physicalCode === "KeyW");
    }
  }

  function setThrottleRockerCode(physicalCode, source) {
    const active = throttleRockerControl;
    if (active?.physicalCode === physicalCode && active.source === source) return true;
    releaseThrottleRockerCommand(active);
    throttleRockerControl = null;
    if (!physicalCode) return true;
    const code = `Touch:${physicalCode}`;
    const gkey = touchGkeyByDefaultCode.get(physicalCode);
    if (!pressMappedKey(code, source, gkey, physicalCode === "KeyW")) return false;
    throttleRockerControl = { code, physicalCode, source };
    return true;
  }

  function renderThrottleRocker(power = 0, physicalCode = null) {
    if (!touchThrottleRocker) return;
    const height = touchThrottleRocker.clientHeight;
    const knobHeight = touchThrottleRockerKnob?.offsetHeight ?? 0;
    const travel = Math.max(0, (height - knobHeight) / 2 - 5);
    const direction = physicalCode === "KeyW" ? "up"
      : physicalCode === "KeyS" ? "down" : "neutral";
    touchThrottleRocker.style.setProperty("--throttle-y",
      `${-clamp(Number(power) || 0, -1, 1) * travel}px`);
    touchThrottleRocker.dataset.active = String(
      throttleRockerPointerId !== null || throttleRockerControl !== null,
    );
    touchThrottleRocker.dataset.direction = direction;
    const casevac = isCasevacState();
    touchThrottleRocker.setAttribute("aria-label", casevac
      ? direction === "up"
        ? "Vertical rocker — climb"
        : direction === "down" ? "Vertical rocker — descend" : "Vertical rocker"
      : direction === "up"
        ? "Throttle rocker — increasing power"
        : direction === "down" ? "Throttle rocker — decreasing power" : "Throttle rocker");
  }

  function releaseThrottleRocker() {
    const pointerId = throttleRockerPointerId;
    throttleRockerPointerId = null;
    const active = throttleRockerControl;
    throttleRockerControl = null;
    releaseThrottleRockerCommand(active);
    renderThrottleRocker();
    if (pointerId !== null && touchThrottleRocker?.hasPointerCapture?.(pointerId)) {
      try { touchThrottleRocker.releasePointerCapture(pointerId); } catch { /* already released */ }
    }
  }

  function updateThrottleRockerPointer(event) {
    if (!touchThrottleRocker || event.pointerId !== throttleRockerPointerId) return;
    const state = mobileThrottleRockerState(event, touchThrottleRocker.getBoundingClientRect(), {
      code: throttleRockerControl?.physicalCode ?? null,
    });
    const source = `touch:throttle-rocker:pointer:${event.pointerId}`;
    if (!setThrottleRockerCode(state.code, source)) {
      releaseThrottleRocker();
      return;
    }
    renderThrottleRocker(state.power, state.code);
  }

  function beginThrottleRocker(event) {
    if (!touchThrottleRocker || touchThrottleRocker.closest?.("[hidden]")
      || frozen || suspended || document.hidden || pauseReasons.size > 0) return;
    if (event.pointerType === "mouse" && event.button !== 0) return;
    if (throttleRockerPointerId !== null) return;
    event.preventDefault();
    event.stopPropagation();
    releaseThrottleRocker();
    throttleRockerPointerId = event.pointerId;
    touchThrottleRocker.focus({ preventScroll: true });
    try { touchThrottleRocker.setPointerCapture(event.pointerId); } catch { /* pointer may be gone */ }
    updateThrottleRockerPointer(event);
  }

  function moveThrottleRocker(event) {
    if (event.pointerId !== throttleRockerPointerId) return;
    if (touchThrottleRocker?.closest?.("[hidden]")
      || frozen || suspended || document.hidden || pauseReasons.size > 0) {
      releaseThrottleRocker();
      return;
    }
    event.preventDefault();
    event.stopPropagation();
    updateThrottleRockerPointer(event);
  }

  function endThrottleRocker(event) {
    if (event.pointerId !== throttleRockerPointerId) return;
    event.preventDefault();
    event.stopPropagation();
    releaseThrottleRocker();
  }

  function throttleRockerKeyboardEvent(event, pressed) {
    const physicalCode = event.code === "ArrowUp" ? "KeyW"
      : event.code === "ArrowDown" ? "KeyS" : null;
    if (!physicalCode) return;
    event.preventDefault();
    event.stopPropagation();
    const keyboardSource = "touch:throttle-rocker:keyboard";
    if (!pressed) {
      if (throttleRockerControl?.source === keyboardSource
        && throttleRockerControl.physicalCode === physicalCode) releaseThrottleRocker();
      return;
    }
    if (throttleRockerPointerId !== null || touchThrottleRocker?.closest?.("[hidden]")
      || frozen || suspended || document.hidden || pauseReasons.size > 0) return;
    if (!setThrottleRockerCode(physicalCode, keyboardSource)) return;
    renderThrottleRocker(physicalCode === "KeyW" ? 0.78 : -0.78, physicalCode);
  }

  // THE FIGHTER THROTTLE LEVER. Persistent and absolute: it is drawn where the aircraft's power
  // is set, a touch picks up that value (no jump on contact, and a tap that never drags sends
  // nothing, so it cannot stand the portrait auto-throttle down by accident), the drag moves it
  // relative to where the thumb landed, and release leaves it set.
  let throttleLeverPointerId = null;
  let throttleLeverAnchor = null;
  let throttleLeverValue = null;

  function throttleLeverTravel() {
    if (!touchThrottleLever) return 0;
    const knob = touchThrottleLever.querySelector("#touch-throttle-lever-knob");
    return Math.max(0, touchThrottleLever.clientHeight - (knob?.offsetHeight ?? 24) - 10);
  }

  function renderThrottleLever(lever, state = latestState) {
    if (!touchThrottleLever) return;
    const travel = throttleLeverTravel();
    const value = Number.isFinite(lever) ? lever : 0;
    const stop = state?.max_thrust_fraction;
    const mil = militaryStopFraction(stop);
    const readout = throttleLeverReadout(value, stop);
    touchThrottleLever.style.setProperty("--lever-knob",
      `${throttleLeverKnobOffset(value, travel).toFixed(1)}px`);
    touchThrottleLever.style.setProperty("--lever-mil",
      mil === null ? "-100px" : `${throttleLeverKnobOffset(mil, travel).toFixed(1)}px`);
    touchThrottleLever.dataset.zone = readout.text === "AB" ? "ab" : "dry";
    touchThrottleLever.dataset.active = String(throttleLeverPointerId !== null);
    if (touchThrottleLeverValue && touchThrottleLeverValue.textContent !== readout.text) {
      touchThrottleLeverValue.textContent = readout.text;
    }
    const percent = String(Math.round(value * 100));
    if (touchThrottleLever.getAttribute("aria-valuenow") !== percent) {
      touchThrottleLever.setAttribute("aria-valuenow", percent);
      touchThrottleLever.setAttribute("aria-valuetext", readout.spoken);
    }
  }

  function commandThrottleLever(lever) {
    throttleLeverValue = lever;
    // A left-stick nudge must not later resume from a stale browser-side seed.
    throttleLever = null;
    if (typeof bridge?.SetAnalogThrottleControl === "function") {
      bridge.SetAnalogThrottleControl(lever);
    }
    renderThrottleLever(lever);
  }

  syncTouchThrottleLever = (state) => {
    if (!touchThrottleLever || throttleLeverPointerId !== null) return;
    const published = publishedThrottleLever(state);
    if (published === null) return;
    throttleLeverValue = published;
    renderThrottleLever(published, state);
  };

  function releaseThrottleLever() {
    const pointerId = throttleLeverPointerId;
    throttleLeverPointerId = null;
    throttleLeverAnchor = null;
    renderThrottleLever(throttleLeverValue ?? publishedThrottleLever(latestState) ?? 0);
    if (pointerId !== null && touchThrottleLever?.hasPointerCapture?.(pointerId)) {
      try { touchThrottleLever.releasePointerCapture(pointerId); } catch { /* already released */ }
    }
  }

  function beginThrottleLever(event) {
    if (!touchThrottleLever || touchThrottleLever.closest?.("[hidden]")
      || frozen || suspended || document.hidden || pauseReasons.size > 0) return;
    if (event.pointerType === "mouse" && event.button !== 0) return;
    if (throttleLeverPointerId !== null) return;
    event.preventDefault();
    event.stopPropagation();
    throttleLeverPointerId = event.pointerId;
    throttleLeverAnchor = pickUpThrottleLever(event.clientY,
      throttleLeverValue ?? publishedThrottleLever(latestState) ?? 0);
    try { touchThrottleLever.setPointerCapture(event.pointerId); } catch { /* pointer may be gone */ }
    renderThrottleLever(throttleLeverAnchor.startLever);
  }

  function moveThrottleLever(event) {
    if (event.pointerId !== throttleLeverPointerId || !throttleLeverAnchor) return;
    if (frozen || suspended || document.hidden || pauseReasons.size > 0) {
      releaseThrottleLever();
      return;
    }
    event.preventDefault();
    event.stopPropagation();
    const next = dragThrottleLever(throttleLeverAnchor, event.clientY, throttleLeverTravel());
    if (!next) return;
    if (next.moved && !throttleLeverAnchor.moved) {
      throttleLeverAnchor = Object.freeze({ ...throttleLeverAnchor, moved: true });
    }
    if (next.moved) commandThrottleLever(next.lever);
  }

  function endThrottleLever(event) {
    if (event.pointerId !== throttleLeverPointerId) return;
    event.preventDefault();
    event.stopPropagation();
    releaseThrottleLever();
  }

  function throttleLeverKeyboardEvent(event) {
    const step = event.code === "ArrowUp" ? 0.05 : event.code === "ArrowDown" ? -0.05
      : event.code === "Home" ? -1 : event.code === "End" ? 1 : 0;
    if (!step) return;
    event.preventDefault();
    event.stopPropagation();
    if (throttleLeverPointerId !== null || frozen || suspended
      || document.hidden || pauseReasons.size > 0) return;
    const current = throttleLeverValue ?? publishedThrottleLever(latestState) ?? 0;
    commandThrottleLever(clamp(current + step, 0, 1));
  }

  function renderVirtualStick(x = 0, y = 0) {
    if (!fallbackStick) return;
    const active = Math.abs(x) > 0.01 || Math.abs(y) > 0.01;
    const diameter = Math.min(fallbackStick.clientWidth, fallbackStick.clientHeight);
    const knobDiameter = Math.max(fallbackStickKnob?.offsetWidth ?? 0,
      fallbackStickKnob?.offsetHeight ?? 0);
    const travel = Math.max(0, (diameter - knobDiameter) / 2 - 4);
    fallbackStick.style.setProperty("--stick-x", `${x * travel}px`);
    fallbackStick.style.setProperty("--stick-y", `${y * travel}px`);
    fallbackStick.dataset.active = String(active);
  }

  function setCasevacStickAxis(axis, physicalCode) {
    const active = casevacStickAxes[axis];
    if (active?.physicalCode === physicalCode) return;
    if (active) releaseMappedKey(active.code, active.source);
    casevacStickAxes[axis] = null;
    if (!physicalCode) return;
    const source = `touch:casevac-stick:${axis}`;
    const code = `Touch:Casevac:${physicalCode}`;
    const gkey = touchGkeyByDefaultCode.get(physicalCode);
    if (pressMappedKey(code, source, gkey)) {
      casevacStickAxes[axis] = { code, physicalCode, source };
    }
  }

  function releaseCasevacStickAxes(...axes) {
    for (const axis of axes) setCasevacStickAxis(axis, null);
  }

  function startThrottleIntegrator() {
    if (throttleIntegratorFrame) return;
    throttleIntegratorLastMs = performance.now();
    const step = (nowMs) => {
      throttleIntegratorFrame = 0;
      const keyboardThrottleActive = virtualStickKeyboardCodes.has("ArrowUp")
        || virtualStickKeyboardCodes.has("ArrowDown");
      if (virtualStickPointerId === null && !keyboardThrottleActive) return;
      const deltaSeconds = Math.min(0.1, Math.max(0, (nowMs - throttleIntegratorLastMs) / 1000));
      throttleIntegratorLastMs = nowMs;
      if (throttleLever === null) {
        // Start from where the aeroplane already is, so the first nudge is a nudge and not a jump.
        throttleLever = normalisePublishedThrottleLever(
          latestState?.throttle,
          latestState?.max_thrust_fraction,
        );
      }
      const uiHoldRate = relativeThrottleUiHoldRatePerSecond(
        latestState?.indicated_airspeed_kts,
        latestState?.throttle,
        latestState?.max_thrust_fraction,
      );
      throttleLever = clamp(
        throttleLever + throttleRate * uiHoldRate * deltaSeconds, 0, 1);
      if (typeof bridge?.SetAnalogThrottleControl === "function") {
        bridge.SetAnalogThrottleControl(throttleLever);
      }
      throttleIntegratorFrame = requestAnimationFrame(step);
    };
    throttleIntegratorFrame = requestAnimationFrame(step);
  }

  function stopThrottleIntegrator() {
    if (!throttleIntegratorFrame) return;
    cancelAnimationFrame(throttleIntegratorFrame);
    throttleIntegratorFrame = 0;
  }

  function releaseVirtualStick() {
    const pointerId = virtualStickPointerId;
    virtualStickPointerId = null;
    virtualStickKeyboardCodes.clear();
    releaseCasevacStickAxes("roll", "pitch");
    // Let go and the power stays where you put it, exactly like a real quadrant. Yaw is the
    // opposite -- it is an aerodynamic control, so it must centre with the thumb. This path must
    // not neutralise roll or pitch: the other thumb may still own those axes on the right stick.
    throttleRate = 0;
    // This is only a browser-side integration seed. Invalidate it whenever this source releases so
    // a rocker, keyboard, or gamepad power change cannot be overwritten by a stale next touch.
    // The authoritative bridge lever itself remains exactly where the pilot left it.
    throttleLever = null;
    stopThrottleIntegrator();
    if (typeof bridge?.SetAnalogYawControl === "function") bridge.SetAnalogYawControl(0);
    renderVirtualStick();
    if (pointerId !== null && fallbackStick?.hasPointerCapture?.(pointerId)) {
      try { fallbackStick.releasePointerCapture(pointerId); } catch { /* already released */ }
    }
  }

  function updateVirtualStickPointer(event) {
    if (!fallbackStick || event.pointerId !== virtualStickPointerId) return;
    const casevac = isCasevacState(latestState);
    const state = mobileVirtualStickState(
      event,
      fallbackStick.getBoundingClientRect(),
      casevac ? {
        rollCode: casevacStickAxes.roll?.physicalCode ?? null,
        pitchCode: casevacStickAxes.pitch?.physicalCode ?? null,
      } : {},
    );
    if (casevac) {
      throttleRate = 0;
      throttleLever = null;
      stopThrottleIntegrator();
      bridge?.SetAnalogYawControl?.(0);
      setCasevacStickAxis("roll", state.rollCode);
      setCasevacStickAxis("pitch", state.pitchCode);
      if (flightGesture) {
        flightGesture.samples += 1;
        flightGesture.maxHorizontal = Math.max(
          flightGesture.maxHorizontal, Math.abs(state.x));
        flightGesture.maxForward = Math.max(
          flightGesture.maxForward, Math.abs(state.y));
        const authority = Math.hypot(state.x, state.y);
        if (authority < 0.01) flightGesture.neutralSamples += 1;
        if (authority >= 0.95) flightGesture.saturatedSamples += 1;
      }
      renderVirtualStick(state.x, state.y);
      return;
    }
    releaseCasevacStickAxes("roll", "pitch");
    // THE LEFT STICK IS THROTTLE AND YAW. Throttle is a continuous axis and deserves a thumb;
    // yaw is nearly useless for gun tracking on an FBW fighter but costs nothing here, because
    // this stick's horizontal axis is otherwise idle -- and it earns its place twice, on crosswind
    // recovery and low-speed pointing.
    //
    // Throttle is a RATE, not a position. It was a position: the lever was set to
    // (state.y + 1) / 2, so the thumb's location on a SELF-CENTRING stick was the power setting.
    // That is unflyable on the Raptor. Touching the stick at all -- to make a yaw input, or just
    // to find it -- reads y = 0 and slams the throttle to 50% out of full afterburner in the
    // middle of a merge; and because a released stick sends no further events, the lever then
    // stays wherever the thumb happened to leave it. A stick that springs back to centre cannot
    // express an absolute setting: centre has to mean "leave it alone", which is a rate of zero.
    // Pointer Y grows downward. Negate it so pushing the thumb up increases power and pulling it
    // down decreases power, matching both the visible lever convention and the accessible help.
    throttleRate = Math.abs(state.y) < THROTTLE_STICK_DEADZONE
      ? 0 : -clamp(state.y, -1, 1);
    startThrottleIntegrator();
    if (typeof bridge?.SetAnalogYawControl === "function") {
      bridge.SetAnalogYawControl(clamp(state.x, -1, 1));
    }
    if (flightGesture) {
      flightGesture.samples += 1;
      flightGesture.maxYaw = Math.max(flightGesture.maxYaw, Math.abs(state.x));
      flightGesture.maxThrottleRate = Math.max(
        flightGesture.maxThrottleRate, Math.abs(throttleRate));
      flightGesture.maxTrim = Math.max(flightGesture.maxTrim, Math.abs(tiltRollTrim));
      const authority = Math.hypot(state.x, state.y);
      if (authority < 0.01) flightGesture.neutralSamples += 1;
      if (authority >= 0.95) flightGesture.saturatedSamples += 1;
    }
    renderVirtualStick(state.x, state.y);
  }

  function syncVirtualStickKeyboard() {
    const x = (virtualStickKeyboardCodes.has("ArrowRight") ? 0.72 : 0)
      - (virtualStickKeyboardCodes.has("ArrowLeft") ? 0.72 : 0);
    const y = (virtualStickKeyboardCodes.has("ArrowDown") ? 0.72 : 0)
      - (virtualStickKeyboardCodes.has("ArrowUp") ? 0.72 : 0);
    if (isCasevacState(latestState)) {
      throttleRate = 0;
      throttleLever = null;
      stopThrottleIntegrator();
      bridge?.SetAnalogYawControl?.(0);
      setCasevacStickAxis("roll", x < 0 ? "ArrowLeft" : x > 0 ? "ArrowRight" : null);
      setCasevacStickAxis("pitch", y < 0 ? "ArrowUp" : y > 0 ? "ArrowDown" : null);
      renderVirtualStick(x, y);
      return;
    }
    releaseCasevacStickAxes("roll", "pitch");
    throttleRate = -y;
    if (throttleRate !== 0) startThrottleIntegrator();
    else if (virtualStickPointerId === null) {
      stopThrottleIntegrator();
      // Arrow-key operation shares the same browser-side rate integrator as pointer touch. Once
      // vertical authority is released, discard its seed even while a horizontal yaw arrow stays
      // held; W/S, the rocker, or a gamepad may change authoritative power before the next nudge.
      throttleLever = null;
    }
    bridge?.SetAnalogYawControl?.(x);
    renderVirtualStick(x, y);
  }

  function renderTargetStick(x = 0, y = 0) {
    if (!targetStick) return;
    const active = targetStickPointerId !== null;
    const diameter = Math.min(targetStick.clientWidth, targetStick.clientHeight);
    const knobDiameter = Math.max(targetStickKnob?.offsetWidth ?? 0,
      targetStickKnob?.offsetHeight ?? 0);
    const travel = Math.max(0, (diameter - knobDiameter) / 2 - 4);
    targetStick.style.setProperty("--stick-x", `${x * travel}px`);
    targetStick.style.setProperty("--stick-y", `${y * travel}px`);
    targetStick.dataset.active = String(active);
  }

  function updateTargetStickPointer(event) {
    if (!targetStick || event.pointerId !== targetStickPointerId) return;
    const casevac = isCasevacState(latestState);
    const previousYawCode = casevacStickAxes.yaw?.physicalCode === "KeyA"
      ? "ArrowLeft" : casevacStickAxes.yaw?.physicalCode === "KeyD" ? "ArrowRight" : null;
    const state = mobileVirtualStickState(
      event,
      targetStick.getBoundingClientRect(),
      casevac ? { rollCode: previousYawCode } : {},
    );
    if (casevac) {
      targetStickX = state.x;
      targetStickY = 0;
      primaryRollCommand = 0;
      primaryPitchCommand = 0;
      releaseDirectFlightAxes("touch");
      setCasevacStickAxis("yaw", state.rollCode === "ArrowLeft"
        ? "KeyA" : state.rollCode === "ArrowRight" ? "KeyD" : null);
      if (targetGesture) {
        targetGesture.samples += 1;
        targetGesture.maxDeflection = Math.max(
          targetGesture.maxDeflection, Math.abs(targetStickX));
      }
      renderTargetStick(targetStickX, 0);
      return;
    }
    releaseCasevacStickAxes("yaw");
    // THE RIGHT STICK FLIES THE AEROPLANE. Roll on x, pitch on y, under the dominant thumb, which
    // is where the primary axis belongs and where every console flight sim puts it. It used to be
    // a look stick, and a look stick is not worth an axis: what a gunfight needs is a bearing to
    // the enemy, and that is a cue, not a control.
    targetStickX = state.x;
    targetStickY = state.y;
    if (targetGesture) {
      targetGesture.samples += 1;
      targetGesture.maxDeflection = Math.max(targetGesture.maxDeflection,
        Math.hypot(targetStickX, targetStickY));
    }
    setAnalogRollCommand(state.x);
    setAnalogPitchCommand(state.y);
    renderTargetStick(targetStickX, targetStickY);
  }

  function releaseTargetStick() {
    const pointerId = targetStickPointerId;
    targetStickPointerId = null;
    targetStickX = 0;
    targetStickY = 0;
    // THIS STICK FLIES NOW, so releasing it must centre the flight axes. It used to be a look
    // stick, so releasing it only had to stop the camera; the neutralising path lived on the left
    // stick, which no longer carries roll or pitch. Without this the last commanded roll stayed
    // latched after the thumb came off and the aircraft kept rolling -- exactly the "hands-off and
    // it keeps going" failure the smoke test catches.
    primaryRollCommand = 0;
    primaryPitchCommand = 0;
    releaseCasevacStickAxes("yaw");
    releaseDirectFlightAxes("touch");
    renderTargetStick();
    if (pointerId !== null && targetStick?.hasPointerCapture?.(pointerId)) {
      try { targetStick.releasePointerCapture(pointerId); } catch { /* already released */ }
    }
  }

  function beginTargetStick(event) {
    if (!targetStick || frozen || suspended || document.hidden || pauseReasons.size > 0) return;
    if (event.pointerType === "mouse" && event.button !== 0) return;
    if (targetStickPointerId !== null) return;
    event.preventDefault();
    event.stopPropagation();
    releaseTargetStick();
    targetStickPointerId = event.pointerId;
    targetGesture = {
      startedAt: performance.now(),
      samples: 0,
      maxDeflection: 0,
    };
    view.hud.armAudio();
    targetStick.focus({ preventScroll: true });
    try { targetStick.setPointerCapture(event.pointerId); } catch { /* pointer may be gone */ }
    updateTargetStickPointer(event);
    recorder.event("mobile_control", "right_stick_started", {
      profile: "dual_stick",
      axes: isCasevacState(latestState) ? "yaw" : "pitch-roll",
      fire: isCasevacState(latestState) ? "unavailable" : "dedicated-button",
    });
  }

  function moveTargetStick(event) {
    if (event.pointerId !== targetStickPointerId) return;
    if (frozen || suspended || document.hidden || pauseReasons.size > 0) {
      releaseTargetStick();
      return;
    }
    event.preventDefault();
    event.stopPropagation();
    updateTargetStickPointer(event);
  }

  function endTargetStick(event) {
    if (event.pointerId !== targetStickPointerId) return;
    event.preventDefault();
    event.stopPropagation();
    const gesture = targetGesture;
    targetGesture = null;
    releaseTargetStick();
    recorder.event("mobile_control", event.type === "pointercancel"
      ? "right_stick_cancelled" : "right_stick_completed", {
      profile: "dual_stick",
      duration_ms: gesture ? Math.round(performance.now() - gesture.startedAt) : 0,
      samples: gesture?.samples ?? 0,
      max_deflection: Number((gesture?.maxDeflection ?? 0).toFixed(3)),
    });
  }

  function beginVirtualStick(event) {
    if (!fallbackStick || frozen || suspended
      || document.hidden || pauseReasons.size > 0) return;
    if (event.pointerType === "mouse" && event.button !== 0) return;
    if (virtualStickPointerId !== null && event.pointerId !== virtualStickPointerId) return;
    event.preventDefault();
    event.stopPropagation();
    releaseVirtualStick();
    virtualStickPointerId = event.pointerId;
    flightGesture = {
      startedAt: performance.now(),
      casevac: isCasevacState(latestState),
      samples: 0,
      neutralSamples: 0,
      saturatedSamples: 0,
      maxYaw: 0,
      maxThrottleRate: 0,
      maxHorizontal: 0,
      maxForward: 0,
      maxTrim: 0,
    };
    fallbackStick.focus({ preventScroll: true });
    try { fallbackStick.setPointerCapture(event.pointerId); } catch { /* pointer may be gone */ }
    updateVirtualStickPointer(event);
  }

  function moveVirtualStick(event) {
    if (event.pointerId !== virtualStickPointerId) return;
    if (frozen || suspended
      || document.hidden || pauseReasons.size > 0) {
      releaseVirtualStick();
      return;
    }
    event.preventDefault();
    event.stopPropagation();
    updateVirtualStickPointer(event);
  }

  function endVirtualStick(event) {
    if (event.pointerId !== virtualStickPointerId) return;
    event.preventDefault();
    event.stopPropagation();
    const gesture = flightGesture;
    flightGesture = null;
    releaseVirtualStick();
    if (gesture) {
      const samples = Math.max(1, gesture.samples);
      recorder.event("mobile_control", "gesture_summary", {
        profile: "dual_stick",
        hand: "left",
        duration_ms: Math.round(performance.now() - gesture.startedAt),
        role: gesture.casevac ? "horizontal-movement" : "throttle-yaw",
        samples: gesture.samples,
        max_yaw: gesture.casevac ? null : Number(gesture.maxYaw.toFixed(3)),
        max_throttle_rate: gesture.casevac
          ? null : Number(gesture.maxThrottleRate.toFixed(3)),
        max_translate: gesture.casevac
          ? Number(gesture.maxHorizontal.toFixed(3)) : null,
        max_forward: gesture.casevac ? Number(gesture.maxForward.toFixed(3)) : null,
        max_tilt_trim: Number(gesture.maxTrim.toFixed(3)),
        neutral_share: Number((gesture.neutralSamples / samples).toFixed(3)),
        saturation_share: Number((gesture.saturatedSamples / samples).toFixed(3)),
        cancelled: event.type === "pointercancel",
      });
    }
  }

  function virtualStickKeyboardEvent(event, pressed) {
    if (!["ArrowLeft", "ArrowRight", "ArrowUp", "ArrowDown"].includes(event.code)) return;
    event.preventDefault();
    event.stopPropagation();
    if (pressed) {
      if (virtualStickPointerId !== null || frozen || suspended
        || document.hidden || pauseReasons.size > 0) return;
      virtualStickKeyboardCodes.add(event.code);
    } else {
      virtualStickKeyboardCodes.delete(event.code);
    }
    // Pointer ownership is authoritative until that thumb lifts; a stray key-up from an attached
    // keyboard must not zero a live throttle/yaw gesture.
    if (virtualStickPointerId !== null) return;
    syncVirtualStickKeyboard();
  }

  function captureCentre(sample, message = "TILT CENTRED", timestampMs = performance.now()) {
    tiltWatchdog.recovered();
    calibration = { roll: sample.roll, pitch: sample.pitch };
    calibrationAngle = sample.angle;
    tiltCalibration.reset();
    filteredPitch = 0;
    filteredRoll = 0;
    lastOrientationSampleMs = timestampMs;
    releaseTiltAxes();
    document.documentElement.classList.remove("tilt-pending");
    tiltStatus?.setAttribute("aria-label", "Recenter optional tilt trim");
    status(message);
    recorder.event("mobile_control", "tilt_trim_centred", {
      profile: "dual_stick",
      authority: TILT_TRIM_AUTHORITY,
    });
    setPauseReason("calibration", false);
  }

  function awaitFreshCentre(message = "TILT TRIM CENTRING…") {
    tiltWatchdog.beginRecovery();
    setPauseReason("calibration", false);
    tiltState = "waiting";
    calibration = null;
    calibrationAngle = null;
    tiltCalibration.reset();
    filteredPitch = 0;
    filteredRoll = 0;
    lastOrientationSampleMs = null;
    releaseTiltAxes();
    document.documentElement.classList.remove("tilt-pending");
    status(message);
  }

  function handleOrientationStale() {
    if (suspended || frozen || document.hidden
        || (tiltState !== "waiting" && tiltState !== "enabled")) return;
    useThumbStick("TILT TRIM LOST · TOUCH ACTIVE");
  }

  function stopOrientationListener() {
    tiltWatchdog.stop();
    if (orientationListening) {
      window.removeEventListener("deviceorientation", handleOrientation);
      orientationListening = false;
    }
  }

  function useThumbStick(message) {
    stopOrientationListener();
    releaseTiltAxes();
    tiltState = "fallback";
    document.documentElement.classList.remove("tilt-pending", "tilt-enabled");
    document.documentElement.classList.add("tilt-fallback");
    tiltStatus?.setAttribute("aria-label", "Enable optional tilt trim");
    status(message || "TILT TRIM OFF");
    recorder.event("mobile_control", "tilt_trim_off", {
      profile: "dual_stick",
      reason: String(message || "pilot_choice").slice(0, 80),
    });
    setPauseReason("calibration", false);
  }

  function handleOrientation(event) {
    if (suspended || frozen || document.hidden
        || (tiltState !== "waiting" && tiltState !== "enabled")) return;
    const sample = orientationAxes(event);
    if (!sample) return;
    const timestampMs = performance.now();
    latestOrientation = sample;
    tiltWatchdog.sample();

    if (tiltState === "waiting" || !calibration || calibrationAngle !== sample.angle) {
      if (tiltState !== "waiting") awaitFreshCentre("SCREEN ROTATED · HOLD LEVEL");
      const centre = tiltCalibration.add(sample, timestampMs);
      if (!centre) return;
      tiltState = "enabled";
      captureCentre(centre, calibrationAngle === null ? "TILT CENTRED" : "TILT RECENTRED",
        timestampMs);
      document.documentElement.classList.remove("tilt-pending", "tilt-fallback");
      document.documentElement.classList.add("tilt-enabled");
      return;
    }

    // Keep liveness monitoring active behind pause/settings overlays without restoring actuator
    // input until the flight clock is released again.
    if (pauseReasons.size > 0) {
      lastOrientationSampleMs = timestampMs;
      releaseTiltAxes();
      return;
    }

    const sensitivity = playerSettings.tiltSensitivity;
    const pitch = clamp(angleDelta(sample.pitch, calibration.pitch)
      * PITCH_GAIN * sensitivity, -30, 30);
    const roll = clamp(angleDelta(sample.roll, calibration.roll)
      * ROLL_GAIN * sensitivity, -30, 30);
    const deltaSeconds = lastOrientationSampleMs === null
      ? 0 : Math.max(0, timestampMs - lastOrientationSampleMs) / 1000;
    lastOrientationSampleMs = timestampMs;
    filteredPitch = smoothTilt(filteredPitch, pitch, deltaSeconds);
    filteredRoll = smoothTilt(filteredRoll, roll, deltaSeconds);
    // Tilt is deliberately a small additive roll trim. The right thumb always owns primary
    // flight, and fore/aft phone wobble can never become a pitch command.
    updateTiltAxis("pitch", 0, "ArrowUp", "ArrowDown");
    if (!updateAnalogRoll(filteredRoll)) {
      updateTiltAxis("roll", filteredRoll * TILT_TRIM_AUTHORITY,
        "ArrowLeft", "ArrowRight");
    }
  }

  function startOrientationListener() {
    setPauseReason("calibration", false);
    if (!orientationListening) {
      window.addEventListener("deviceorientation", handleOrientation, { passive: true });
      orientationListening = true;
    }
    tiltState = "waiting";
    calibration = null;
    calibrationAngle = null;
    tiltCalibration.reset();
    lastOrientationSampleMs = null;
    status("TILT TRIM CENTRING…");
    tiltWatchdog.beginRecovery();
  }

  async function enableTilt() {
    if (tiltState === "requesting" || tiltState === "waiting") return;
    if (tiltState === "enabled" && latestOrientation) {
      awaitFreshCentre();
      return;
    }
    if (!orientationSupported) {
      useThumbStick("TILT UNAVAILABLE · STICK");
      return;
    }

    tiltState = "requesting";
    status("REQUESTING TRIM…");
    recorder.event("mobile_control", "tilt_permission_requested", {
      profile: "dual_stick",
    });
    try {
      const requestPermission = globalThis.DeviceOrientationEvent?.requestPermission;
      if (typeof requestPermission === "function") {
        const permission = await requestPermission.call(globalThis.DeviceOrientationEvent);
        if (permission !== "granted") {
          recorder.event("mobile_control", "tilt_permission_denied", {
            profile: "dual_stick",
          });
          useThumbStick("TILT DENIED · STICK");
          return;
        }
      }
      startOrientationListener();
    } catch (error) {
      console.warn("Tilt permission unavailable", error);
      useThumbStick("TILT DENIED · STICK");
    }
  }

  function recenterTilt() {
    if (tiltState === "enabled" && latestOrientation) {
      captureCentre(latestOrientation, "TILT TRIM CENTRED");
      return;
    }
    if (!orientationSupported) {
      useThumbStick("TILT UNAVAILABLE · STICK");
      return;
    }
    void enableTilt();
  }

  function setControlActive(button) {
    const active = [...activeControls.values()].some((control) => control.button === button);
    button.classList.toggle("active", active);
    button.setAttribute("aria-pressed", String(active));
  }

  function endControl(event) {
    const control = activeControls.get(event.pointerId);
    if (!control) return;
    releaseMappedKey(control.code, control.source);
    activeControls.delete(event.pointerId);
    setControlActive(control.button);
  }

  releaseHiddenMobileControls = () => {
    for (const [pointerId, control] of [...activeControls]) {
      if (!control.button.closest?.("[hidden]")) continue;
      releaseMappedKey(control.code, control.source);
      activeControls.delete(pointerId);
      setControlActive(control.button);
    }
    if ((throttleRockerPointerId !== null || throttleRockerControl)
      && touchThrottleRocker?.closest?.("[hidden]")) releaseThrottleRocker();
    if (throttleLeverPointerId !== null
      && touchThrottleLever?.closest?.("[hidden]")) releaseThrottleLever();
  };

  function restartFrozenRun(event) {
    if (!frozen || frozenRestartSent) return;
    frozenRestartSent = true;
    event.preventDefault();
    event.stopImmediatePropagation();
    resetMobileInput();
    const source = "touch:frozen-restart";
    if (!pressMappedKey("KeyR", source)) {
      frozenRestartSent = false;
      return;
    }
    releaseMappedKey("KeyR", source);
  }

  // Capture before either canvas-look or a control can claim the pointer. Once an outcome freezes
  // the run, the entire dimmed HUD is one restart target, including the visible result banner.
  window.addEventListener("pointerdown", restartFrozenRun, { capture: true, passive: false });

  touchControls.querySelectorAll("[data-hold-key]").forEach((button, index) => {
    button.addEventListener("pointerdown", (event) => {
      if (event.pointerType === "mouse" && event.button !== 0) return;
      event.preventDefault();
      event.stopPropagation();
      endControl(event);
      const physicalCode = button.dataset.holdKey;
      const code = `Touch:${physicalCode}`;
      const gkey = touchGkeyByDefaultCode.get(physicalCode);
      const source = `touch:${index}:${event.pointerId}`;
      if (!pressMappedKey(code, source, gkey)) return;
      if (physicalCode === "KeyF") view.hud.armAudio();
      activeControls.set(event.pointerId, { button, code, source });
      setControlActive(button);
      try { button.setPointerCapture(event.pointerId); } catch { /* pointer may already be gone */ }
    }, { passive: false });
    button.addEventListener("pointerup", endControl);
    button.addEventListener("pointercancel", endControl);
    button.addEventListener("lostpointercapture", endControl);
  });

  let pulseSequence = 0;
  // POINTERDOWN, NOT CLICK. A click is SYNTHESISED by the browser after a complete tap, and the
  // virtual sticks preventDefault their pointer stream — which suppresses click synthesis for the
  // whole gesture on iOS. So while the pilot was holding the stick, tapping these produced touch
  // events and no click ever arrived: "when I'm pulling, it doesn't let me tap the view controls".
  // The hold buttons (FIRE, LIMIT OVR) were already on pointerdown and worked throughout, which is
  // exactly why the broken controls were the pulse ones. Pointer events are delivered per pointerId
  // regardless of what other touches are active.
  touchControls.querySelectorAll("[data-pulse-key]").forEach((button) => {
    // Swallow the synthesised click so a mouse press cannot fire the action twice.
    button.addEventListener("click", (event) => {
      event.preventDefault();
      event.stopPropagation();
    });
    button.addEventListener("pointerdown", (event) => {
      if (event.pointerType === "mouse" && event.button !== 0) return;
      event.preventDefault();
      event.stopPropagation();
      const physicalCode = button.dataset.pulseKey;
      const code = `Touch:${physicalCode}`;
      const gkey = touchGkeyByDefaultCode.get(physicalCode);
      const source = `touch:pulse:${++pulseSequence}`;
      if (!pressMappedKey(code, source, gkey)) return;
      if (physicalCode === "KeyV") togglePadlock();
      releaseMappedKey(code, source);
      // Padlock is a selected view mode. Its pressed state is owned by syncPadlockUi for the full
      // lock lifetime; momentarily flashing it like GEAR made touch users think the lock had ended.
      if (physicalCode === "KeyV") return;
      button.classList.add("active");
      button.setAttribute("aria-pressed", "true");
      window.setTimeout(() => {
        button.classList.remove("active");
        button.setAttribute("aria-pressed", "false");
      }, 140);
    }, { passive: false });
  });

  // Same reason as the pulse buttons above: this is a view control the pilot needs mid-pull.
  touchTargetCycleButton?.addEventListener("click", (event) => {
    event.preventDefault();
    event.stopPropagation();
  });
  touchTargetCycleButton?.addEventListener("pointerdown", (event) => {
    if (event.pointerType === "mouse" && event.button !== 0) return;
    event.preventDefault();
    event.stopPropagation();
    if (touchTargetCycleButton.disabled || touchTargetCycleButton.closest?.("[hidden]")
        || frozen || suspended || document.hidden || pauseReasons.size > 0) return;
    cyclePadlockTarget();
    touchTargetCycleButton.classList.add("active");
    window.setTimeout(() => touchTargetCycleButton.classList.remove("active"), 140);
  }, { passive: false });

  touchThrottleRocker?.addEventListener("pointerdown", beginThrottleRocker, { passive: false });
  touchThrottleRocker?.addEventListener("pointermove", moveThrottleRocker, { passive: false });
  touchThrottleRocker?.addEventListener("pointerup", endThrottleRocker, { passive: false });
  touchThrottleRocker?.addEventListener("pointercancel", endThrottleRocker, { passive: false });
  touchThrottleRocker?.addEventListener("lostpointercapture", endThrottleRocker,
    { passive: false });
  touchThrottleRocker?.addEventListener("keydown",
    (event) => throttleRockerKeyboardEvent(event, true));
  touchThrottleRocker?.addEventListener("keyup",
    (event) => throttleRockerKeyboardEvent(event, false));
  touchThrottleRocker?.addEventListener("blur", () => {
    if (throttleRockerControl?.source === "touch:throttle-rocker:keyboard") {
      releaseThrottleRocker();
    }
  });
  touchThrottleRocker?.addEventListener("click", (event) => {
    event.preventDefault();
    event.stopPropagation();
  });

  touchThrottleLever?.addEventListener("pointerdown", beginThrottleLever, { passive: false });
  touchThrottleLever?.addEventListener("pointermove", moveThrottleLever, { passive: false });
  touchThrottleLever?.addEventListener("pointerup", endThrottleLever, { passive: false });
  touchThrottleLever?.addEventListener("pointercancel", endThrottleLever, { passive: false });
  touchThrottleLever?.addEventListener("lostpointercapture", endThrottleLever,
    { passive: false });
  touchThrottleLever?.addEventListener("keydown", throttleLeverKeyboardEvent);

  fallbackStick?.addEventListener("pointerdown", beginVirtualStick, { passive: false });
  fallbackStick?.addEventListener("pointermove", moveVirtualStick, { passive: false });
  fallbackStick?.addEventListener("pointerup", endVirtualStick, { passive: false });
  fallbackStick?.addEventListener("pointercancel", endVirtualStick, { passive: false });
  fallbackStick?.addEventListener("lostpointercapture", endVirtualStick, { passive: false });
  fallbackStick?.addEventListener("keydown", (event) => virtualStickKeyboardEvent(event, true));
  fallbackStick?.addEventListener("keyup", (event) => virtualStickKeyboardEvent(event, false));
  fallbackStick?.addEventListener("blur", () => {
    if (virtualStickPointerId === null && virtualStickKeyboardCodes.size > 0) {
      releaseVirtualStick();
    }
  });
  fallbackStick?.addEventListener("click", (event) => {
    event.preventDefault();
    event.stopPropagation();
  });
  targetStick?.addEventListener("pointerdown", beginTargetStick, { passive: false });
  targetStick?.addEventListener("pointermove", moveTargetStick, { passive: false });
  targetStick?.addEventListener("pointerup", endTargetStick, { passive: false });
  targetStick?.addEventListener("pointercancel", endTargetStick, { passive: false });
  targetStick?.addEventListener("lostpointercapture", endTargetStick, { passive: false });
  targetStick?.addEventListener("click", (event) => {
    event.preventDefault();
    event.stopPropagation();
  });

  touchControls.querySelector('[data-mobile-action="enable-tilt"]')?.addEventListener("click", enableTilt);
  touchControls.querySelector('[data-mobile-action="buttons-only"]')?.addEventListener("click", () => {
    useThumbStick("THUMB STICK");
  });
  touchControls.querySelector('[data-mobile-action="recenter"]')?.addEventListener("click", recenterTilt);
  touchControls.querySelectorAll("[data-assist-nudge]").forEach((button) => {
    button.addEventListener("click", () => {
      bridge?.NudgeAssistedSpeed?.(Number(button.dataset.assistNudge) || 0);
    });
  });
  touchControls.addEventListener("contextmenu", (event) => event.preventDefault());
  window.addEventListener("pointerup", endControl);
  window.addEventListener("pointercancel", endControl);
  window.addEventListener("pointerup", endThrottleRocker);
  window.addEventListener("pointercancel", endThrottleRocker);
  window.addEventListener("pointerup", endThrottleLever);
  window.addEventListener("pointercancel", endThrottleLever);
  window.addEventListener("pointerup", endVirtualStick);
  window.addEventListener("pointercancel", endVirtualStick);
  window.addEventListener("pointerup", endTargetStick);
  window.addEventListener("pointercancel", endTargetStick);

  const preventGesture = (event) => {
    if (event.target.closest?.(
      "#ready-screen, #settings-screen, #incident-replay-overlay, #test-flight-console",
    )) return;
    event.preventDefault();
  };
  document.addEventListener("touchmove", preventGesture, { passive: false });
  document.addEventListener("gesturestart", preventGesture, { passive: false });
  document.addEventListener("gesturechange", preventGesture, { passive: false });
  document.addEventListener("gestureend", preventGesture, { passive: false });
  document.addEventListener("dblclick", preventGesture, { passive: false });

  function orientationChanged() {
    releaseThrottleRocker();
    releaseThrottleLever();
    releaseVirtualStick();
    releaseTargetStick();
    if (tiltState === "enabled" || tiltState === "waiting") awaitFreshCentre();
    syncMobileHudProfile();
    emitControlContext();
  }

  window.addEventListener("orientationchange", orientationChanged, { passive: true });
  window.screen?.orientation?.addEventListener?.("change", orientationChanged);
  window.addEventListener("blur", () => {
    suspended = true;
    tiltWatchdog.stop();
    releaseThrottleRocker();
    releaseThrottleLever();
    releaseVirtualStick();
    releaseTargetStick();
    releaseTiltAxes();
  });
  window.addEventListener("pagehide", () => {
    tiltWatchdog.stop();
    releaseThrottleRocker();
    releaseThrottleLever();
    releaseVirtualStick();
    releaseTargetStick();
    releaseTiltAxes();
  });
  window.addEventListener("focus", () => {
    suspended = false;
    if (tiltState === "enabled" || tiltState === "waiting") awaitFreshCentre();
  });
  document.addEventListener("visibilitychange", () => {
    suspended = document.hidden;
    if (suspended) {
      tiltWatchdog.stop();
      resetMobileInput();
      releaseAllMappedKeys("visibility-hidden");
    } else if (tiltState === "enabled" || tiltState === "waiting") {
      awaitFreshCentre();
    }
  });

  resetMobileInput = () => {
    const buttons = new Set();
    for (const control of activeControls.values()) releaseMappedKey(control.code, control.source);
    for (const control of activeControls.values()) buttons.add(control.button);
    activeControls.clear();
    for (const button of buttons) setControlActive(button);
    releaseThrottleRocker();
    releaseThrottleLever();
    flightGesture = null;
    targetGesture = null;
    releaseVirtualStick();
    releaseTargetStick();
    releaseTiltAxes();
    filteredPitch = 0;
    filteredRoll = 0;
    lastOrientationSampleMs = null;
  };

  setMobileFrozen = (nextFrozen) => {
    const next = nextFrozen === true;
    if (next === frozen) return;
    frozen = next;
    frozenRestartSent = false;
    document.documentElement.classList.toggle("run-frozen", frozen);
    if (frozen) {
      tiltWatchdog.stop();
      resetMobileInput();
    } else if (tiltState === "enabled" || tiltState === "waiting") {
      awaitFreshCentre();
    }
  };

  useThumbStick(orientationSupported
    ? "TILT TRIM OFF" : "TILT UNAVAILABLE · TOUCH ACTIVE");
  syncMobileHudProfile();
  emitControlContext();
  recorder.event("mobile_control", "touch_ready", controlContext());

  globalThis.__gunsMobile = {
    active: true,
    get tiltState() { return tiltState; },
    get calibration() { return calibration ? { ...calibration } : null; },
    // Retained for browser QA compatibility: the right flight stick can never own the gun now.
    get targetFireHeld() { return false; },
    recenter: recenterTilt,
  };
}

function nativeInteractiveOwnsKey(event) {
  const target = event.target;
  if (target.closest?.("input, select, textarea")) return true;
  if (!target.closest?.("button, a[href], [role=button]")) return false;
  return [
    "Enter", "NumpadEnter", "Space",
    "ArrowDown", "ArrowUp", "ArrowLeft", "ArrowRight", "Home", "End",
  ].includes(event.code);
}

function activeFlightAxisOwnsKey(event) {
  // Text editing remains sacred even if a future in-flight console contains an input. Ordinary
  // buttons, however, must not swallow a remapped flight axis merely because a click left focus on
  // PAUSE, audio, or another piece of flight chrome. Paused/ready/settings overlays still retain
  // the complete native keyboard contract through pauseReasons.
  if (pauseReasons.size > 0
    || event.target.closest?.("input, select, textarea")) return false;
  return reassertableKeyboardAxisGkeys.has(keyMap.get(event.code));
}

function isF22ResultScreenActive() {
  return Boolean(readyScreen?.dataset.f22Result)
    && readyScreen.classList.contains("visible")
    && !readyScreen.inert
    && !pauseReasons.has("settings")
    && !pauseReasons.has("notebook")
    && !pauseReasons.has("help")
    && !pauseReasons.has("calibration");
}

const f22ResultKeyHandler = createF22ResultKeyHandler({
  isResultActive: isF22ResultScreenActive,
  onAgain() {
    primeSelectedMissionAudio();
    requestMobileFullscreenFromGesture();
    if (pauseReasons.has("combat-result")) againFromCombatResult();
    else readyStart.click();
  },
});

function installInput(view) {
  // Unlock the shared graph on the first real keyboard/pointer interaction, regardless of which
  // flight control the pilot uses. armFlightAudio verifies browser user activation, so synthetic
  // automation and delayed terrain work stay allocation-safe without spending a resume attempt.
  const armAudioFromGesture = () => view.hud.armAudio();
  window.addEventListener("pointerdown", armAudioFromGesture, {
    capture: true,
    passive: true,
  });
  window.addEventListener("keydown", armAudioFromGesture, {
    capture: true,
    passive: true,
  });

  window.addEventListener("keydown", (event) => {
    if (f22ResultKeyHandler.keydown(event)) return;
    // Native controls own Enter, Space and arrow-key semantics while focused. This prevents the
    // dialog's mission buttons from leaking into flight shortcuts or launching the previous card.
    // During live flight, a mapped flight axis takes priority over stale button focus.
    const flightAxisOwnsKey = activeFlightAxisOwnsKey(event);
    if (nativeInteractiveOwnsKey(event) && !flightAxisOwnsKey) return;
    if (keyMap.has(event.code)
      || ["BracketLeft", "BracketRight", "F1", "F2", "Enter", "NumpadEnter", "Escape",
        "KeyT", "KeyP", "Backquote"].includes(event.code)) {
      event.preventDefault();
    }
    if (!bridge) return;

    // Native repeat is a liveness signal for continuous flight axes, not another semantic press.
    // Reasserting it closes both halves of the failure: a brief rollover/key-chord release can
    // rebuild browser ownership, and a simulation-side neutralisation cannot leave the physical
    // hold silently desynchronised. Momentary, weapon, throttle, configuration, and protection
    // actions remain strictly edge-triggered.
    if (event.repeat) {
      if (flightAxisOwnsKey && latestState?.pilot_control_interlocked === true)
        keyboardAxesAwaitingFreshPress.add(event.code);
      reassertMappedKeyboardAxis(event.code);
      return;
    }

    // G-LOC rejects inputs until the pilot has useful function again. Do not let the browser retain
    // a press the simulation correctly refused, and do not let subsequent OS repeat impersonate a
    // fresh post-recovery motor action.
    if (flightAxisOwnsKey && latestState?.pilot_control_interlocked === true) {
      keyboardAxesAwaitingFreshPress.add(event.code);
      return;
    }
    if (flightAxisOwnsKey) keyboardAxesAwaitingFreshPress.delete(event.code);

    if (event.code === "Escape") {
      if (closeSettings()) return;
      if (skipIncidentReplay()) return;
      if (toggleSessionPause()) return;
    }

    if (event.code === "Enter" || event.code === "NumpadEnter") {
      primeSelectedMissionAudio();
      activateReadyAction();
      return;
    }

    if (event.code === "F1") {
      bridge.SetVariant(bridge.GetVariant() === 0 ? 1 : 0);
      return;
    }

    if (event.code === "F2") {
      view.toggleLiveChaseCamera();
      return;
    }

    if (event.code === "KeyT") {
      const enabled = bridge.ToggleTimeCompression();
      recorder.event("time-compression", enabled ? "enabled" : "disabled");
      return;
    }

    if (event.code === "KeyP") {
      if (isCasevacState()) return;
      const enabled = bridge.ToggleRapierAutomation();
      recorder.event("rapier-automation", enabled ? "enabled" : "disabled");
      return;
    }

    if (event.code === "Backquote") {
      if (latestState?.session_phase === "ACTIVE") emitFlightTestSyncMarker(view);
      return;
    }

    if (event.code === "KeyC") {
      toggleDeckAndReady();
      return;
    }

    if (event.code === "KeyN" && navConsole && !navConsole.hidden) {
      navConsole.open = !navConsole.open;
      syncNavConsoleDisclosure();
      recorder.event("nav-console", navConsole.open ? "open" : "closed");
      return;
    }

    if (event.code === "KeyH") {
      if (isCasevacState()) {
        if (viewStatus) {
          viewStatus.textContent =
            "Medevac · arrows move · W/S vertical · A/D yaw · N controlled abort";
        }
        return;
      }
      const visible = view.hud.toggleLegend();
      setPauseReason("help", visible);
      if (!playerSettings.legendSeen)
        commitPlayerSettings({ ...playerSettings, legendSeen: true });
      return;
    }

    if (event.code === "KeyM") {
      const enablingAudio = !playerSettings.audio;
      commitPlayerSettings({ ...playerSettings, audio: !playerSettings.audio });
      if (enablingAudio) view.hud.armAudio();
      return;
    }

    if (event.code === "KeyR") {
      // Whenever Top Gun owns the staged authority, R belongs exclusively to Fox Two. A rejected
      // launch (empty magazine, missile already live, Ready/pause/frozen edge, terminal state, or
      // invalid envelope) is still a consumed weapon command and must never fall through into an
      // unrelated sortie restart. Fly/Fly Again remains the explicit restart action.
      if (topGunOwnsFoxTwoInput()) {
        if (tryLaunchFoxTwo()) view.hud.armAudio?.();
        return;
      }
      repeatSelectedSortieNow();
      return;
    }

    // Tab cycles which contact the padlock holds. It is deliberately NOT a mapped game key: it
    // carries no held state and must never reach the kernel's key grammar. preventDefault is
    // essential — the browser default would walk focus out of the canvas mid-fight.
    if (event.code === "Tab") {
      // The ready and settings screens run their own Tab focus traps. Leave those alone: hijacking
      // Tab in a menu would make the menu unreachable by keyboard.
      if (readyScreen.classList.contains("visible")
        || settingsScreen?.classList.contains("visible")) return;
      event.preventDefault();
      cyclePadlockTarget();
      return;
    }

    // Preserve the existing test-flight N key everywhere else. During CASEVAC only, the physical
    // N key becomes the kernel's KnockItOff semantic command (10); the mission controller still
    // owns the pre-pickup eligibility decision and the active-key ledger preserves the same
    // overridden gkey for the matching key-up edge.
    const gkey = event.code === "KeyN" && isCasevacState()
      ? 10
      : keyMap.get(event.code);
    if (gkey === undefined) return;
    if (!pressMappedKey(event.code, "keyboard", gkey)) return;
    if (flightAxisOwnsKey) sceneCanvas.focus({ preventScroll: true });
    if (gkey === 9) togglePadlock();
    if (gkey === 8) view.hud.armAudio();
  }, { passive: false });

  window.addEventListener("keyup", (event) => {
    if (f22ResultKeyHandler.keyup(event)) return;
    // Release a flight key that this input layer owns even if focus moved to an interactive
    // element after key-down. Ownership belongs to the original edge, not the key-up target.
    if (keyOwners.get(event.code)?.has("keyboard")) {
      event.preventDefault();
      releaseMappedKey(event.code, "keyboard");
      return;
    }
    if (nativeInteractiveOwnsKey(event)) return;
    if (keyMap.has(event.code) || ["BracketLeft", "BracketRight"].includes(event.code)) {
      event.preventDefault();
    }
    if (!bridge) return;
    releaseMappedKey(event.code, "keyboard");
  }, { passive: false });

  window.addEventListener("blur", () => {
    f22ResultKeyHandler.reset();
    setPauseReason("background", true);
  });

  window.addEventListener("focus", () => {
    if (!document.hidden) setPauseReason("background", false);
  });
  document.addEventListener("visibilitychange", () => {
    setPauseReason("background", document.hidden || !document.hasFocus());
  });

  sceneCanvas.addEventListener("pointerdown", (event) => {
    if (event.button !== 0 && event.pointerType === "mouse") return;
    // Tapping the GUNS SAFE annunciation arms the gun instead of starting a look drag.
    const cueHit = hudCanvas?.__weaponsCueHit;
    if (!isCasevacState() && cueHit) {
      const hudRect = hudCanvas.getBoundingClientRect();
      const hx = event.clientX - hudRect.left;
      const hy = event.clientY - hudRect.top;
      if (hx >= cueHit.x && hx <= cueHit.x + cueHit.w
        && hy >= cueHit.y && hy <= cueHit.y + cueHit.h) {
        bridge?.ReleaseWeaponsHold?.();
        return;
      }
    }
    dragging = true;
    // Stand the fixed-tick augmentation down before the next RAF advances simulation. Waiting for
    // updateGimbal would permit one catch-up frame of assist after the pilot starts a manual look.
    padlockTrackEstablished = false;
    syncPlayerGunTargetPadlockRollAssist();
    activePointer = event.pointerId;
    lastPointerX = event.clientX;
    lastPointerY = event.clientY;
    gimbalReturnFast = false;
    sceneCanvas.classList.add("dragging");
    sceneCanvas.setPointerCapture(event.pointerId);
    sceneCanvas.focus({ preventScroll: true });
  });

  sceneCanvas.addEventListener("pointermove", (event) => {
    if (!dragging || event.pointerId !== activePointer) return;
    const dx = event.clientX - lastPointerX;
    const dy = event.clientY - lastPointerY;
    lastPointerX = event.clientX;
    lastPointerY = event.clientY;
    ({ yawRad: sensorYaw, pitchRad: sensorPitch } = applyLookDelta(
      { yawRad: sensorYaw, pitchRad: sensorPitch },
      { yawRad: dx * 0.0027, pitchRad: -dy * 0.00245 },
      { yawRad: MAX_GIMBAL_YAW, pitchRad: MAX_GIMBAL_PITCH },
    ));
  });

  function endDrag(event) {
    if (event.pointerId !== activePointer) return;
    dragging = false;
    activePointer = null;
    // Manual slew is temporary. Keep the selected padlock, then return quickly to its target;
    // without padlock selected, return to the forward view.
    gimbalReturnFast = true;
    sceneCanvas.classList.remove("dragging");
    if (sceneCanvas.hasPointerCapture(event.pointerId)) sceneCanvas.releasePointerCapture(event.pointerId);
  }

  sceneCanvas.addEventListener("pointerup", endDrag);
  sceneCanvas.addEventListener("pointercancel", endDrag);

  sceneCanvas.addEventListener("wheel", (event) => {
    if (event.ctrlKey || Math.abs(event.deltaX) + Math.abs(event.deltaY) < 0.01) return;
    event.preventDefault();
    const delta = trackpadLookDelta(event, window.innerHeight);
    ({ yawRad: sensorYaw, pitchRad: sensorPitch } = applyLookDelta(
      { yawRad: sensorYaw, pitchRad: sensorPitch },
      delta,
      { yawRad: MAX_GIMBAL_YAW, pitchRad: MAX_GIMBAL_PITCH },
    ));
    trackpadLookActive = true;
    padlockTrackEstablished = false;
    syncPlayerGunTargetPadlockRollAssist();
    gimbalReturnFast = false;
    if (trackpadLookReleaseTimer) window.clearTimeout(trackpadLookReleaseTimer);
    trackpadLookReleaseTimer = window.setTimeout(() => {
      trackpadLookReleaseTimer = 0;
      trackpadLookActive = false;
      // Do not cancel padlock: this is the precise moment the temporary head slew hands control
      // back to either the target tracker or the forward-view recenter.
      gimbalReturnFast = true;
    }, TRACKPAD_LOOK_RELEASE_MS);
  }, { passive: false });

  let resizeFrame = 0;
  function scheduleResize() {
    if (resizeFrame) return;
    resizeFrame = requestAnimationFrame(() => {
      resizeFrame = 0;
      view.resize();
    });
  }
  window.addEventListener("resize", scheduleResize, { passive: true });
  window.addEventListener("orientationchange", scheduleResize, { passive: true });
  window.visualViewport?.addEventListener("resize", scheduleResize, { passive: true });
  window.visualViewport?.addEventListener("scroll", scheduleResize, { passive: true });
  installGamepadInput(view);
  installMobileInput(view);
}

async function boot() {
  // A fresh navigation can still be controlled by the previous release's cache-first worker.
  // The inline index gate removes that worker/cache before Blazor asks for its unversioned boot
  // manifest. Direct release-mutated imports above are independently query-busted because ESM
  // linking necessarily happens before this top-level boot body can await the gate.
  await (globalThis.__gunsPrebootReady ?? Promise.resolve());
  setBootStatus("runtime");
  const blazor = await waitForGlobal(() => globalThis.Blazor);
  await blazor.start();

  setBootStatus("model");
  const runtimeAccessor = await waitForGlobal(() => globalThis.getDotnetRuntime);
  const { getAssemblyExports, getConfig } = await runtimeAccessor(0);
  await getConfig();
  const assemblyExports = await getAssemblyExports("GunsOnly.Web");
  bridge = assemblyExports.GunsOnly.Web.WebBridge;
  bindMeshNdToolbar(bridge);
  markShellMilestone("bridge_ready");
  // Per-frame state now rides the kernel's numeric hot buffer; the full JSON snapshot is
  // re-fetched only when its cold_version slot bumps (or on the source's fallback interval).
  // The MemoryView is fetched once; copyTo re-derives the WASM view per call, so a persistent
  // Float64Array copy stays valid across memory growth.
  const hotFrameView = bridge.GetHotFrame();
  const hotFrameCopy = new Float64Array(hotFrameView.length);
  snapshotSource = createHotSnapshotSource({
    layoutJson: bridge.GetHotLayout(),
    readHotFrame: () => {
      hotFrameView.copyTo(hotFrameCopy, 0);
      return hotFrameCopy;
    },
    fetchColdState: () => JSON.parse(bridge.GetState()),
    // A quiet/settled renderer may have its animation frames throttled by the browser. Keep the
    // correctness fallback on a wall-clock timer as well as on version edges so cold strings and
    // events cannot remain stale merely because terrain work stopped producing frames.
    backgroundFallback: true,
    // Full JSON is a correctness backstop, not a 4 Hz render input. At 250 ms the large snapshot
    // parse monopolised the main thread during Rapier's gallery launch and produced the recorded
    // 3–5 fps cadence even after the adaptive renderer had disabled shadows and scenery.
    fallbackMs: 5_000,
  });
  incidentReplay = new IncidentReplayController((clipId) => bridge.ConsumeIncidentReplay(clipId));
  // QA hook: browser automation confirms the JSON cold path actually went low-rate.
  Object.defineProperty(globalThis, "__gunsSnapshotBridge", {
    configurable: true,
    value: Object.freeze({ diagnostics: () => snapshotSource.diagnostics() }),
  });
  // Boot establishes production authority first, unless this is the one-shot first-run valley
  // on-ramp. A blocked Top Gun deep link never becomes selected, and even an acknowledged preview
  // crosses StartTopGun only after this harmless default exists behind the Ready interlock.
  if (shouldStageFirstRunValley()) {
    if (routeRestoresDirector({ valley: true })) armDirectorRestore();
    bridge.StartFirstRunValley();
    stagedMissionAuthority = firstRunValleyMissionAuthority();
    firstRunAutostartPending = true;
    autoLaunchPending = false;
  } else {
    if (routeRestoresDirector({ programId: selectedProgramNodeId })) armDirectorRestore();
    bridge.StartBeat(selectedBeat);
    stagedMissionAuthority = selectedProductionMissionAuthority();
    if (isTopGunProgram()
      && !blockedProgramExperience
      && experienceAccess(TOP_GUN_PROGRAM_ID, window.location).allowed) {
      stageTopGunOnBridge();
    }
  }
  refreshStagedMissionSnapshot();
  syncPlayerGunTarget();
  bridgePauseApplied = true;

  setBootStatus("scene");
  const view = new FlightView();
  activeView = view;
  markShellMilestone("webgl_ok");
  applyPlayerSettings();
  multiplayer = new GlobalRoomClient({
    url: resolveGlobalRoomUrl(),
    onSnapshot: (snapshot, ownPlayerId) => {
      const rendered = view.syncRemotePlayers(snapshot, ownPlayerId, latestState);
      if (multiplayerStatus) {
        multiplayerStatus.dataset.rendered = String(rendered);
        multiplayerStatus.dataset.snapshotTime = String(snapshot.serverTimeMs || 0);
        multiplayerStatus.dataset.bogeySequence = String(snapshot.bogeys?.[0]?.sequence ?? -1);
        multiplayerStatus.dataset.bogeyPosition = snapshot.bogeys?.[0]?.position?.join(",") || "";
      }
    },
    onStatus: (status) => {
      applyMultiplayerWorldOrigin(status);
      renderMultiplayerStatus(status);
    },
  });
  multiplayer.start();

  let previous = performance.now();
  resetFrameClock = () => { previous = performance.now(); };
  installInput(view);
  syncPadlockUi();
  installTestFlightConsole();
  syncArenaClientForLane();
  if (arenaClient) void ensureArenaMatch(bridge);
  renderPauseUi();
  let firstFrame = true;

  globalThis.__gunsLifecycle = {
    get reasons() { return [...pauseReasons]; },
    get selectedBeat() { return selectedBeat; },
    get stagedBeat() {
      return stagedMissionAuthority?.kind === MISSION_AUTHORITY_KIND.PRODUCTION
        ? stagedMissionAuthority.beat : null;
    },
    get selectedTopGunSeat() { return selectedTopGunSeat; },
    get stagedTopGunSeat() {
      return stagedMissionAuthority?.kind === MISSION_AUTHORITY_KIND.TOP_GUN
        ? stagedMissionAuthority.seat : null;
    },
    get stagedMissionAuthority() { return stagedMissionAuthority; },
    begin: launchMission,
    restart: restartMission,
  };
  Object.defineProperty(globalThis, "__gunsView", {
    configurable: true,
    value: Object.freeze({
      snapshot: () => Object.freeze({
        padlock,
        target: padlock ? padlockTarget : "forward",
        entityId: padlockEntityId,
        phase: padlockPhase,
        manualLook: manualLookActive(),
        yawDeg: sensorYaw / DEG,
        pitchDeg: sensorPitch / DEG,
      }),
    }),
  });
  const assetDiagnostics = {};
  Object.defineProperties(assetDiagnostics, {
    snapshot: {
      enumerable: true,
      get: () => view.presentationDiagnostics(),
    },
    diagnostics: {
      enumerable: true,
      value: () => view.presentationDiagnostics(),
    },
  });
  Object.defineProperty(globalThis, "__gunsAssets", {
    configurable: true,
    value: Object.freeze(assetDiagnostics),
  });
  Object.defineProperty(globalThis, "__gunsMultiplayer", {
    configurable: true,
    value: Object.freeze({
      diagnostics: () => multiplayer?.diagnostics() ?? null,
      get snapshot() { return multiplayer?.diagnostics() ?? null; },
    }),
  });
  window.addEventListener("pagehide", () => {
    try {
      shellHealth?.stop?.();
    } catch { /* ignore */ }
    multiplayer?.stop();
    snapshotSource?.dispose?.();
    void view.dispose();
  }, { once: true });

  function tick(now) {
    try {
      // Replay state has consumers near the start of the frame (performance policy) as well as
      // after the fresh snapshot is projected. Initialise it before either region so moving a
      // consumer upward cannot create a temporal-dead-zone crash that freezes every flight
      // control on the first live frame. The projection below refreshes this value for rendering.
      let replayActive = incidentReplay?.active === true;
      // Raw (unclamped) render-frame delta: perf telemetry must see the true stall length, not the
      // deliberately short simulation-advance cap used to prevent a catch-up spiral.
      const renderDeltaMs = now - previous;
      if (pauseReasons.size === 0 && document.visibilityState === "visible") {
        reportFrameTimes.push(renderDeltaMs);
        if (reportFrameTimes.length > 600) reportFrameTimes.shift();
      }
      // That delta closes the preceding rendered frame. Capture its already-measured owners before
      // the current callback overwrites them, otherwise a current simulation burst would be paired
      // with the wrong RAF interval and the causal governor would punish the wrong subsystem.
      const precedingFramePressureContext = {
        phaseMs: {
          sim: previousSimPhaseMilliseconds,
          view: previousViewPhaseMilliseconds,
        },
        terrain: terrainFramePressureContext(activeView, now, renderDeltaMs),
      };
      recorder.observeFrameDelta(renderDeltaMs,
        replayActive !== true
          && pauseReasons.size === 0
          && latestState?.session_phase === "ACTIVE"
          && document.visibilityState === "visible");
      const dt = clamp(renderDeltaMs / 1000, 0, SIM_CATCHUP_CAP_SECONDS);
      const aiBudgetDecision = adaptiveAiWorkBudget.observe({
        // RAF's delta closes the preceding rendered frame, so pair it with the sim phase measured
        // in that same preceding frame rather than the work this callback has not run yet.
        frameMs: renderDeltaMs,
        simMs: previousSimPhaseMilliseconds,
        executedTicks: previousExecutedTicks,
        active: incidentReplay?.active !== true
          && pauseReasons.size === 0
          && latestState?.session_phase === "ACTIVE",
      });
      if (aiBudgetDecision.changed) {
        const effectiveAuthorityTick =
          applyAiComputeLevel(aiBudgetDecision.computeLevel);
        recorder.event("perf", "AiComputeLevel", {
          level: aiBudgetDecision.computeLevel,
          cause: aiBudgetDecision.cause,
          normalized_sim_ms: aiBudgetDecision.normalizedSimMs,
          effective_authority_tick: effectiveAuthorityTick,
        });
      }
      const compressionPlan = timeCompressionBudget.plan(
        renderDeltaMs, SIM_CATCHUP_CAP_SECONDS,
      );
      previous = now;
      pollContinuousInput(dt);
      // Phase probes. A frame delta proves a stall happened; only these say where. Each is a pair
      // of performance.now() reads around a block that could plausibly own a hundred milliseconds.
      const phaseStart = performance.now();
      const tickBeforeAdvance = Number(latestState?.tick) || 0;
      let kernelSelectedCompressionFactor = 1;
      if (pauseReasons.size === 0 && !reportUi.pending) {
        // Refresh durable physical-axis intent immediately before the authoritative fixed ticks.
        // At 50 ms this is much faster than a player can perceive as a dropped max-performance
        // pull, while avoiding per-frame bridge traffic during a healthy hold.
        reassertHeldKeyboardAxes(now);
        kernelSelectedCompressionFactor = bridge.Advance(
          dt, compressionPlan.maximumFactor,
        );
      }
      else bridge.RefreshHotFrame();
      const afterSim = performance.now();
      const simPhaseMilliseconds = afterSim - phaseStart;
      recorder.observeFramePhase("sim", simPhaseMilliseconds);
      const state = snapshotSource.frame(now);
      const executedTicks = Math.max(0,
        (Number(state.tick) || 0) - tickBeforeAdvance);
      previousSimPhaseMilliseconds = simPhaseMilliseconds;
      previousExecutedTicks = executedTicks;
      timeCompressionBudget.observeSimPhase(simPhaseMilliseconds, executedTicks);
      recorder.observeTimeCompression({
        requestedTicks: kernelSelectedCompressionFactor > 1
          ? compressionPlan.requestedTicks : compressionPlan.baseTicks,
        executedTicks,
        costDroppedTicks: kernelSelectedCompressionFactor > 1
          ? compressionPlan.droppedTicks : 0,
        factor: Math.max(kernelSelectedCompressionFactor,
          Number(state.time_compression_factor) || 1),
      });
      recorder.observeFramePhase("snap", performance.now() - afterSim);
      latestState = state;
      persistDirectorObservation(state);
      if (state.session_phase === "FINISHED") finishLogbookAttempt(state);
      observeCombatResultBoundary(state);
      if (practiceCue) {
        const exercise = practiceExercise(state.practice_exercise);
        practiceCue.hidden = !exercise || pauseReasons.size > 0 || state.session_phase !== "ACTIVE";
        if (!guidedLanding && practiceCue.dataset.flare) delete practiceCue.dataset.flare;
        if (guidedLanding && exercise) {
          if (!practiceCue.hidden) paintLandingCue(practiceCue, state, flareInput());
        } else if (exercise) {
          // One compact row: the exercise name. The full instruction stays in the practice brief
          // and in this row's accessible label; four lines of it used to sit on the FIRE button.
          const cue = `${exercise.title} · ${exercise.cue}`;
          if (practiceCue.textContent !== exercise.title) {
            practiceCue.textContent = exercise.title;
            practiceCue.setAttribute("aria-label", cue);
            practiceCue.title = cue;
          }
        }
      }
      observeArenaMatch(state);
      observePilotControlInterlock(state);
      // The kernel can retarget after a kill or promotion without a browser input edge. Reconcile
      // the cached request from the hot slot every frame; matching states do not cross the bridge.
      syncPlayerGunTarget();
      const replayPresentation = advanceIncidentReplay(incidentReplay, state, now);
      const replayFrame = replayPresentation.frame;
      replayActive = replayPresentation.active;
      if (!replayActive && pauseReasons.size === 0 && state.session_phase === "ACTIVE") {
        // Local-only governor QA seam (the ?input=touch precedent): each shed rung's pixels
        // can only be verified by forcing the rung — automation cannot make SwiftShader
        // slow in a controlled, reproducible way.
        if (!governorQaApplied && Number.isFinite(governorQaLevel) && activeView) {
          governorQaApplied = true;
          for (let qaLevel = 1; qaLevel <= governorQaLevel; qaLevel++) {
            frameGovernor.shed(activeView,
              { direction: "shed", level: qaLevel, previousLevel: qaLevel - 1 });
          }
        }
        frameGovernor.observe(
          renderDeltaMs,
          now,
          activeView,
          precedingFramePressureContext,
        );
      } else {
        frameGovernor.idle(now);
      }
      if (!replayActive) {
        reconcileBridgeLifecycle(state);
      }
      const beforeMultiplayer = performance.now();
      multiplayer?.publish(state);
      recorder.observeFramePhase("mp", performance.now() - beforeMultiplayer);
      // Debug/QA hook: lets browser automation inspect live control response, session lifecycle,
      // and state that a screenshot cannot establish. Keep this projection read-only; production
      // gameplay authority remains in SimulationSession.
      globalThis.__gunsState = state;
      globalThis.__gunsBridge = bridge;
      setMobileFrozen(state.frozen || replayActive);
      const beforeTelemetry = performance.now();
      // Record what the pilot was actually shown, not merely what authority intended. This is
      // deliberately one rendered frame behind the state sample (normally <17 ms): it makes a
      // missing RTB highway diagnosable as renderer suppression/zero drawn gates instead of
      // forcing us to infer pixels from approach flags after the fact.
      const guidanceHealth = activeView?.guidancePath?.object3d?.userData;
      const telemetryState = guidanceHealth
        ? {
          ...state,
          presentation_guidance_mode: guidanceHealth.mode ?? "NONE",
          presentation_guidance_drawn_gates:
            Number(guidanceHealth.drawnGateCount) || 0,
          presentation_guidance_join_gates:
            Number(guidanceHealth.joinGateCount) || 0,
          presentation_guidance_suppression:
            guidanceHealth.suppressionReason ?? "NONE",
        }
        : state;
      try { reportHistory.sample(telemetryState, Math.round(performance.now()), recorder.build, heldKeys); }
      catch { /* Local diagnostics cannot stop the flight loop. */ }
      recorder.sample(telemetryState);
      const afterTelemetry = performance.now();
      recorder.observeFramePhase("tele", afterTelemetry - beforeTelemetry);
      renderTestFlightConsole(state);
      announceFlightState(state);
      const presentedState = replayPresentation.presentedState;
      const beforeView = performance.now();
      recorder.observeFramePhase("dom", beforeView - afterTelemetry);
      view.update(
        presentedState,
        replayActive ? dt : pauseReasons.size > 0 ? 0 : dt,
        now / 1000,
        renderDeltaMs,
      );
      reportUi.capture(() => snapshotFeedbackReport(now, presentedState));
      const afterView = performance.now();
      const viewPhaseMilliseconds = afterView - beforeView;
      previousViewPhaseMilliseconds = viewPhaseMilliseconds;
      recorder.observeFramePhase("view", viewPhaseMilliseconds);
      renderPilotPhysiology(presentedState);
      renderIncidentReplay(replayFrame);
      renderPauseUi(state);
      renderLaunchState();
      recorder.observeFramePhase("ui", performance.now() - afterView);
      if (firstFrame) {
        firstFrame = false;
        try { sessionStorage.removeItem("guns-boot-retry"); } catch { /* Storage may be unavailable. */ }
        setBootStatus("ready");
        bootScreen.setAttribute("aria-busy", "false");
        bootScreen.classList.add("ready");
        markShellMilestone("ready");
      }
      if (bootLaunchPending) {
        bootLaunchPending = false;
        queueMicrotask(activateReadyAction);
      }
      if (state?.session_phase === "ACTIVE") markShellMilestone("active");
      if (state?.session_phase === "READY") markShellMilestone("ready");
      requestAnimationFrame(tick);
    } catch (error) {
      showFatal(error);
    }
  }

  requestAnimationFrame(tick);
}

// Read-only support hook: locally retained failures remain inspectable after a reload even
// if every upload failed. No gameplay records, URLs or book/user content are included.
globalThis.__gunsOfflineDiagnostics = async () => {
  const worker = navigator.serviceWorker?.controller;
  const incidents = await new Promise(resolve => {
    if (!worker) return resolve([]);
    const channel = new MessageChannel();
    const timer = setTimeout(() => { channel.port1.close(); resolve([]); }, 2_000);
    channel.port1.onmessage = event => {
      clearTimeout(timer); channel.port1.close(); resolve(event.data?.incidents ?? []);
    };
    worker.postMessage({ type: "offline-diagnostics" }, [channel.port2]);
  });
  return { shell: readLocalShellIncidents(), network: incidents };
};

async function primeOfflineRuntime(registration) {
  const worker = registration?.active ?? registration?.waiting ?? registration?.installing;
  if (!worker) return null;
  const urls = new Set([
    new URL("./", document.baseURI).href,
    new URL("index.html", document.baseURI).href,
    new URL("manifest.webmanifest", document.baseURI).href,
  ]);
  for (const entry of performance.getEntriesByType?.("resource") ?? []) {
    try {
      const url = new URL(entry.name);
      if (url.origin === location.origin) urls.add(url.href);
    } catch { /* a non-URL performance entry cannot be cached */ }
  }
  return new Promise((resolve) => {
    const channel = new MessageChannel();
    const timer = window.setTimeout(() => resolve(null), 20_000);
    channel.port1.onmessage = (event) => {
      window.clearTimeout(timer);
      resolve(event.data ?? null);
    };
    worker.postMessage({
      type: "prime-runtime",
      urls: [...urls],
    }, [channel.port2]);
  });
}

// Offline support for an installed copy. Registered AFTER boot so a worker problem can never
// prevent the game from starting; once active, it explicitly caches resources already consumed
// during this boot as well as intercepting every subsequent mission request.
if ("serviceWorker" in navigator) {
  const registerOfflineSupport = () => {
    navigator.serviceWorker.register("service-worker.js?v=__RELEASE_BUILD__")
      .then(async (registration) => {
        await navigator.serviceWorker.ready;
        // Ask for the worker script to be re-checked now, and again whenever the player returns to
        // the tab. Without this the browser only revalidates the worker on a navigation, so a
        // long-lived tab or an installed PWA can sit on a superseded release for as long as it
        // stays open — which is the shape of the client that booted Build 220 against a live 245.
        const checkForNewRelease = () => registration.update().catch(() => {});
        void checkForNewRelease();
        document.addEventListener("visibilitychange", () => {
          if (document.visibilityState === "visible") void checkForNewRelease();
        });
        const result = await primeOfflineRuntime(registration);
        recorder.context("offline_runtime", result
          ? {
            state: result.failed === 0 ? "ready" : "partial",
            cached: result.cached,
            requested: result.requested,
            build: result.build,
          }
          : { state: "unknown" });
      })
      .catch((error) => {
        recorder.context("offline_runtime", { state: "unavailable" });
        console.warn("Offline support unavailable.", error);
      });
  };
  // Dynamic module evaluation can finish after the document's load event. In that case a
  // load-only listener is never called, leaving the otherwise healthy app without offline support.
  if (document.readyState === "complete") registerOfflineSupport();
  else window.addEventListener("load", registerOfflineSupport, { once: true });
}

// The picker is static markup with module-level handlers, so it is usable before the simulator
// runtime arrives (about 20 MB). Lift the cover now unless this load flies straight into the
// first-run valley; the gauge stays visible until the first frame.
try {
  applyShellTheme(document.documentElement, window.location);
  mountReadyMenuBackdrop();
  applyFrontDoor(document.documentElement, window.location);
  if (!shouldAutoStartFirstRunValley(firstRunValleyQueryContext())) {
    bootScreen?.classList.add("picker-live");
    renderPauseUi();
  }
} catch { /* Storage may be unavailable; keep the cover. */ }
boot().catch(showFatal);

const toyFightUi = installToyFight({
  setPaused(on) {
    try { setPauseReason("toy-fight", on); }
    catch (error) { console.warn("toy fight pause", error); }
  },
  telemetry(fields) {
    recorder.context("split", fields);
    recorder.event("lifecycle", "toy_fight", fields);
  },
});

// The pad drives the shell menus too (picker, pause, debrief, settings), with
// Start as the Escape key and a second pad's Start opening the 2P toy fight.
installShellMenuPad({
  readyScreen,
  settingsScreen,
  toyFight: toyFightUi,
  pressEscape() {
    if (closeSettings()) return;
    if (skipIncidentReplay()) return;
    toggleSessionPause();
  },
});
