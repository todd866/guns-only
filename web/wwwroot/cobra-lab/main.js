import { createChase } from "../render/cobra/chase.js?v=__RELEASE_BUILD__";
import { bindFlightPoster } from "../render/shell/flight_poster.js";
import { createFlightMenu, buttonDown } from "../render/pad/flight_menu.js";
import { faceIndex } from "../render/pad/flight_layout.js";
import { hoverReference, drawHoverReference, circuitGoal, padPoints, canFinish } from "../render/cobra/hover.js";
import { createBrowserPilotLogbook } from "../render/progression/pilot_logbook.js";
import { installDisposedPageRestore } from "../render/onboarding/disposed_page_restore.js";
const pilotLogbook = createBrowserPilotLogbook();
installDisposedPageRestore();
window.addEventListener("pagehide", () => pilotLogbook.finish({ outcome: "Left before completion" }));
import * as THREE from "../vendor/three.module.js";
import {
  loadCobraCanyonWorld,
  planCobraCanyonWorld,
  sampleCobraCanyonTerrain,
} from "../render/cobra/cobra_canyon_plan.js?v=__RELEASE_BUILD__";
import { createCobraCanyonPresentation } from "../render/cobra/cobra_canyon_presentation.js?v=__RELEASE_BUILD__";
import {
  disposeCobraCanyonSurfaceTextures,
  resolveCobraCanyonSurfaceTextures,
} from "../render/cobra/cobra_canyon_surface_textures.js?v=__RELEASE_BUILD__";
import { resolveCobraVietnamFoliageTextures } from "../render/cobra/cobra_canyon_foliage.js?v=__RELEASE_BUILD__";
import {
  COBRA_CANYON_TOUR_BASE_AGL_M,
  createCobraCanyonRouteSampler,
  sampleCobraCanyonTour,
} from "../render/cobra/cobra_canyon_tour.js?v=__RELEASE_BUILD__";
import { createCobraGroundWarPresentation } from "../render/cobra/cobra_ground_war.js?v=__RELEASE_BUILD__";
import {
  cobraGoldenPathState,
  createCobraGoldenPath,
} from "../render/cobra/cobra_golden_path.js?v=__RELEASE_BUILD__";
import { createHud } from "../hud.js?v=__RELEASE_BUILD__";
import {
  cobraHudState,
  createCobraHudFrame,
} from "../render/cobra/cobra_hud_adapter.js?v=__RELEASE_BUILD__";
import {
  cobraRotorcraftHudModel,
  drawCobraRotorcraftHud,
  formatAviationAgl,
  formatAviationRange,
} from "../render/cobra/cobra_rotorcraft_hud.js?v=__RELEASE_BUILD__";
import { cobraObjectiveCopy } from "../render/cobra/cobra_objective_copy.js?v=__RELEASE_BUILD__";
import {
  cobraObjectiveSiteId,
  cobraPrioritizedHostileTargetIds,
} from "../render/cobra/cobra_objective_site.js?v=__RELEASE_BUILD__";
import {
  cobraTacticalMapBounds,
  cobraTacticalMapModel,
} from "../render/cobra/cobra_tactical_map.js?v=__RELEASE_BUILD__";
import {
  COBRA_MAP_CAPTION_PX,
  drawCobraTacticalMap,
} from "../render/cobra/cobra_tactical_map_draw.js?v=__RELEASE_BUILD__";
import { bakeCobraTacticalRelief } from "../render/cobra/cobra_tactical_map_relief.js?v=__RELEASE_BUILD__";
import {
  emberActObjectiveOverlay,
  emberActRemainingM,
  emberPathGuidanceState,
} from "../render/cobra/cobra_ember_path.js?v=__RELEASE_BUILD__";
import { createGuidancePath } from "../render/scene/guidance_path.js?v=__RELEASE_BUILD__";
import {
  cueToySound,
  updateFlightAudio,
} from "../render/audio/flight_audio.js?v=__RELEASE_BUILD__";
import {
  FRIENDLY_SPLAT_CAPTION,
  TOY_PALETTE,
  presentCaption,
  presentText,
} from "../render/toy/toy_pass.js?v=__RELEASE_BUILD__";
import {
  cobraKeyboardControlIntent,
  resolveCobraControlProfile,
} from "../render/cobra/cobra_control_profile.js?v=__RELEASE_BUILD__";
import {
  advanceCobraPilotControls,
  cobraCyclicCommand,
  cobraGamepadCombatState,
  cobraGamepadControlAxes,
  createCobraGroundedPilotControlState,
  createCobraPilotControlState,
  releaseCobraPilotControls,
} from "../render/cobra/cobra_pilot_input.js?v=__RELEASE_BUILD__";
import {
  createCobraSortieReadyInterlock,
  hasDeliberateCobraCockpitInput,
} from "../render/cobra/cobra_sortie_ready.js?v=__RELEASE_BUILD__";
import {
  COBRA_TURNAROUND_ACTION_CODE,
  cobraTurnaroundActionHeld,
  cobraTurnaroundIsActive,
  cobraTurnaroundLocksFlightControls,
} from "../render/cobra/cobra_turnaround.js?v=__RELEASE_BUILD__";
import {
  createAh1gPresence,
  eyeWorldFromVehicle,
  updateAh1gPresence,
} from "../render/cobra/ah1g_presence.js?v=__RELEASE_BUILD__";
import {
  acquireAuthorityVisualLockTarget,
  advancePadlockLosGrace,
  lookOffsetFromAngles,
  nextHostileTargetId,
  resolveAuthorityLookAtPoint,
} from "../render/cobra/cobra_camera_bias.js?v=__RELEASE_BUILD__";
import {
  cobraMissionStatusCopy,
  cobraTerminalCauseCopy,
} from "../render/cobra/cobra_terminal_causes.js?v=__RELEASE_BUILD__";
import {
  cobraDebriefPresentation,
  cobraNextSortieCorrection,
  cobraObstacleStrikeDetail,
} from "../render/cobra/cobra_debrief.js?v=__RELEASE_BUILD__";
import { loadCobraVietnamPalmGeometry } from "../render/cobra/cobra_canyon_foliage_models.js?v=__RELEASE_BUILD__";
import {
  createParkedCobra,
  placeParkedCobra,
} from "../render/cobra/cobra_parked_airframe.js?v=__RELEASE_BUILD__";
import {
  cobraFormationRadio,
  cobraFormationLeadPose,
  createCobraFormationRadioPresenter,
  createCobraFormationLead,
} from "../render/cobra/cobra_formation_lead.js?v=__RELEASE_BUILD__";
import {
  applyTexelStabilizedDirectionalShadow,
} from "../render/visual/shadow_stabilizer.js?v=__RELEASE_BUILD__";
import { createCobraTelemetryChannel } from "../render/cobra/cobra_telemetry.js?v=__RELEASE_BUILD__";
import {
  MAIN_MENU_HREF,
  resolveEscapeAction,
} from "../render/cobra/cobra_mission_exit.js?v=__RELEASE_BUILD__";
import {
  advanceLowSpeedLens,
  lowSpeedLensTarget,
  neutralLowSpeedLens,
} from "../render/camera/low_speed_lens.js?v=__RELEASE_BUILD__";
import {
  createControlsOnboarding,
  detectTouchEnvironment,
  markFirstRunSeen,
} from "../render/onboarding/first_run_controls.js?v=__RELEASE_BUILD__";
import { COBRA_ONBOARDING_CONTENT } from "../render/onboarding/controls_content.js?v=__RELEASE_BUILD__";
import {
  loadPlayerSettings,
  savePlayerSettings,
} from "../render/settings/player_settings.js?v=__RELEASE_BUILD__";
import { standaloneNavigationHref } from "../render/shell/standalone_navigation.js?v=__RELEASE_BUILD__";

const ROUTE_NOTES = Object.freeze({
  "route.cobra-canyon.river-gorge.v1": Object.freeze({
    kind: "MASKED RIVER RUN",
    note: "Narrow · wire and bridge hazards · strongest terrain masking",
  }),
  "route.cobra-canyon.ridge-shadow.v1": Object.freeze({
    kind: "RIDGE SHADOW",
    note: "Saddle crossing · mast and guy-wire hazards · widest sight lines",
  }),
  "route.cobra-canyon.road-plantation.v1": Object.freeze({
    kind: "RED-EARTH TRANSIT",
    note: "Road following · plantation wires · quarry break at the north end",
  }),
});

const QUALITY_PIXEL_RATIOS = Object.freeze({ mobile: 1, balanced: 1.35, desktop: 1.75 });

/** localStorage access itself can throw in locked-down browsing; audio preference is non-fatal. */
function safeLocalStorage() {
  try {
    return globalThis.localStorage ?? null;
  } catch {
    return null;
  }
}

// CAST-SHADOW CASCADE, sized from this scene's geometry rather than copied from the F-22's.
//
// The sun sits at elevation asin(0.28) = 16.3 degrees (the shared house sun), so cot(16.3) = 3.42:
// every metre of height lays 3.42 m of shadow across level ground. That single number sets the
// extent, because a cascade that holds the RECEIVER but not the CASTER standing up-sun of it
// produces no shadow at all — the failure mode that makes a too-small extent look like a bug
// rather than a compromise.
//
//   caster                          height    shadow length
//   gorge wall / ridge              ~300 m    ~1,025 m
//   canopy stand (asset kit)          18 m       62 m
//   AH-1G at its 30 m cruise AGL      30 m      103 m
//
// The receiver ring worth paying for is the near ring the asset kit already draws
// (`nearRingMaximumAglM` 180 / 260 / 360 m in COBRA_CANYON_RENDER_BUDGETS). Add the up-sun ridge
// that shadows it and the desktop volume wants ~1.1 km of half-extent; balanced trims to 800 m
// and accepts that the far half of a ridge shadow falls outside the map, where the 8 km humid
// haze (fog density 2.3e-4) has already taken most of its contrast anyway.
//
// The design doc proposed 600 m. That holds the near ring but CLIPS the ridge that casts into it,
// which is the one shadow this canyon actually needs; the extra 500 m is bought at 2048 rather
// than by dropping texel density, so the map stays near a metre per texel:
//
//   desktop  2048 over 2,200 m  = 1.07 m/texel   (a 60 m canopy shadow is ~56 texels)
//   balanced 1024 over 1,600 m  = 1.56 m/texel
//   mobile   off — the world file already budgets `maxShadowCasters: 0` there, so the mobile
//            floor renders honestly without shadows instead of dropping frames for them.
const COBRA_SHADOW_TIERS = Object.freeze({
  mobile: Object.freeze({ mapSize: 0, halfExtentM: 0 }),
  balanced: Object.freeze({ mapSize: 1_024, halfExtentM: 800 }),
  desktop: Object.freeze({ mapSize: 2_048, halfExtentM: 1_100 }),
});
// Depth bias. `normalBias` is in world metres and must clear the depth slope of one shadow texel
// on the shallowest lit slope; 1.6 m is ~1.5 desktop texels, which is what stops the 105 m-spaced
// basin quads self-striping near the terminator without visibly detaching contact shadows (a
// canopy stand is 18 m tall, so 1.6 m of peter-panning is under a tenth of its own shadow).
const COBRA_SHADOW_NORMAL_BIAS_M = 1.6;
const COBRA_SHADOW_DEPTH_BIAS = -0.00045;
// Where the volume is centred: ahead of the camera along its own view direction, at ground level.
// Centring on the camera itself spends half the map behind the pilot.
const COBRA_SHADOW_LOOKAHEAD_FRACTION = 0.42;
const ROUTE_ENTRY_OFFSETS_M = Object.freeze({
  "route.cobra-canyon.river-gorge.v1": 5_800,
  "route.cobra-canyon.ridge-shadow.v1": 7_300,
  "route.cobra-canyon.road-plantation.v1": 6_250,
});
const FRAME_SAMPLE_COUNT = 180;
const ROUTE_END_LOOKAHEAD_M = 40;
const ROUTE_CAMERA_LOOKAHEAD_M = 180;
// Real-time contract: after deliberate input arms the sortie, the sim advances by real elapsed
// wall time every rendered frame. The only cap is the bridge's own MaximumFrameDeltaSeconds
// (0.1 s = 12 fixed 120 Hz ticks) — the same
// spiral-brake doctrine as the F-22 loop's SIM_CATCHUP_CAP_SECONDS: past the cap the mission
// deliberately loses wall-clock time rather than chase a stall with ever-longer catch-up frames.
// Low frame rate therefore NEVER means slow motion down to 10 fps; the slow-motion floor exists
// only for extreme (<10 fps) stalls. The old 50 ms JS clamp silently turned the owner's 12.5 fps
// production drive into 0.62x real time.
const SIM_MAX_FRAME_ADVANCE_SECONDS = 0.1;
// Full-state JSON (units, sites, events…) feeds the HUD and ground-war presentation — 30 Hz is
// indistinguishable there, and serializing + parsing it at render rate was pure main-thread
// waste. The camera and airframe presence read the 7-slot binary hot pose every frame instead
// (the Cobra-scale analogue of the F-22 SnapshotHotFrame).
const AUTHORITY_STATE_SAMPLE_INTERVAL_MS = 1_000 / 30;
// State rows are sampled at 10 Hz; the telemetry channel drains several byte-bounded requests per
// cadence because production rows include the complete ground-war evidence and are ~3 KiB each.
const TELEMETRY_ROW_INTERVAL_MS = 100;
const canvas = document.querySelector("#scene");
const viewport = document.querySelector(".viewport");

function setPlayCursorHidden(hidden) {
  const value = hidden ? "none" : "";
  document.body.style.cursor = value;
  if (canvas) canvas.style.cursor = value;
}
const routeSelect = document.querySelector("#route");
const qualitySelect = document.querySelector("#quality");
const speedInput = document.querySelector("#speed");
const heightInput = document.querySelector("#height");
const targetSelect = document.querySelector("#target");
const tourInput = document.querySelector("#tour");
const resetButton = document.querySelector("#reset");
const status = document.querySelector("#status");
const statusText = status.querySelector("span");
const speedValue = document.querySelector("#speed-value");
const heightValue = document.querySelector("#height-value");
const routeKind = document.querySelector("#route-kind");
const routeName = document.querySelector("#route-name");
const routeNote = document.querySelector("#route-note");
const routeProgress = document.querySelector("#route-progress");
const routeFeature = document.querySelector("#route-feature");
const frameMetric = document.querySelector("#frame");
const drawMetric = document.querySelector("#draws");
const instanceMetric = document.querySelector("#instances");
const setPieceMetric = document.querySelector("#set-pieces");
const hazardMetric = document.querySelector("#hazards");
const aglMetric = document.querySelector("#agl");
const powerMetric = document.querySelector("#power");
const gunnerMetric = document.querySelector("#gunner");
const controlMetric = document.querySelector("#control");
const ammoMetric = document.querySelector("#ammo");
const fobMetric = document.querySelector("#fob");
const killsMetric = document.querySelector("#kills");
// #balance-fill is now the points-held bar and #hold-fill the friendly ticket pool; the ids
// are kept because main.js and the lab wiring test both query them by name.
const balanceFill = document.querySelector("#balance-fill");
const balanceLabel = document.querySelector("#balance-label");
const holdFill = document.querySelector("#hold-fill");
const hostileTicketFill = document.querySelector("#hostile-ticket-fill");
const holdLabel = document.querySelector("#hold-label");
const objectiveLine = document.querySelector("#objective-line");
const objectiveDetail = document.querySelector("#objective-detail");
// Conquest chart. Two canvases, one draw function: the minimap is always on, the full map is
// the same picture at overlay size on M. Both are north-up.
const minimapCanvas = document.querySelector("#minimap");
const minimapCtx = minimapCanvas?.getContext("2d", { alpha: true }) ?? null;
const tacticalMapCanvas = document.querySelector("#tactical-map");
const tacticalMapCtx = tacticalMapCanvas?.getContext("2d", { alpha: true }) ?? null;
let tacticalMapOpen = false;
// Bounds are a MISSION constant, not a frame value: the sites do not move, and recomputing the
// enclosing square every frame would also let the chart's scale breathe as sites are added.
let tacticalMapBounds = null;
// Baked once per mission. The chart shipped as a dark box with four dots and the owner could
// not tell where to go from it — a map with no LAND on it cannot be matched against the valley,
// ridges and river actually visible out of the windscreen.
let tacticalMapBackdrop = null;
let tacticalMapRiver = null;
const debrief = document.querySelector("#debrief");
const debriefKicker = document.querySelector("#debrief-kicker");
const debriefTitle = document.querySelector("#debrief-title");
const debriefBody = document.querySelector("#debrief-body");
const debriefPoints = document.querySelector("#debrief-points");
const debriefKills = document.querySelector("#debrief-kills");
const debriefRounds = document.querySelector("#debrief-rounds");
const debriefFriendlyKills = document.querySelector("#debrief-friendly-kills");
const debriefRearms = document.querySelector("#debrief-rearms");
const debriefSwaps = document.querySelector("#debrief-swaps");
const debriefBattleTime = document.querySelector("#debrief-battle-time");
const debriefCorrection = document.querySelector("#debrief-correction");
const debriefRestart = document.querySelector("#debrief-restart");
const debriefExit = document.querySelector("#debrief-exit");
const missionBrief = document.querySelector("#mission-brief");
const missionBriefStart = document.querySelector("#mission-brief-start");
const missionBriefSound = document.querySelector("#mission-brief-sound");
const missionBriefExit = document.querySelector("#mission-brief-exit");
if (missionBriefExit) {
  missionBriefExit.href = standaloneNavigationHref(
    missionBriefExit.getAttribute("href"),
    window.location,
  );
}
const pauseMenu = document.querySelector("#pause-menu");
const pauseFinish = document.querySelector("#pause-finish");
const pauseResume = document.querySelector("#pause-resume");
const pauseSound = document.querySelector("#pause-sound");
const settingsToyMode = document.querySelector("#setting-toy-mode");
const pauseRestart = document.querySelector("#pause-restart");
const pauseExit = document.querySelector("#pause-exit");
const PLAY_MODE = document.body?.dataset?.shell !== "lab";
// Opt-in, silent visual acceptance mode. It keeps the production play shell and the complete
// mission/ground-war authority, but stages the existing explicit runtime spawn at Iron Bell so
// the proof camera grades a battle instead of a frozen Depart snapshot behind the flight brief.
const BATTLE_REVIEW_MODE = new URLSearchParams(window.location.search)
  .get("battleQa") === "1";
let battleProofHold = false;
const TOUCH_PRESENTATION = detectTouchEnvironment(window);
document.body.dataset.input = TOUCH_PRESENTATION ? "touch" : "desktop";
const missionBackground = [
  document.querySelector(".skip-link"),
  canvas,
  document.querySelector("#flight-pause"),
  document.querySelector("#hud-canvas"),
  minimapCanvas,
  tacticalMapCanvas,
  document.querySelector(".device-advisory--play"),
  document.querySelector(".legend"),
  document.querySelector("#play-chrome"),
].filter(Boolean);
const missionBackgroundInertState = new Map();
// The lab remains a continuously running visualisation. A real sortie waits at Ready so the
// flight brief cannot spend the pilot's survival window before they touch the cockpit.
const sortieReadiness = createCobraSortieReadyInterlock({
  ready: !PLAY_MODE || BATTLE_REVIEW_MODE,
});
let bridge = null;
let freeFlight = false;
let chaseView = new URLSearchParams(location.search).get("view") === "chase";
let chase = null;
function toggleChase() {
  if (freeFlight && !missionTerminal && !missionPaused && !missionBriefOpen) chaseView = !chaseView;
}
let flightPad = null;
let fineControl = false;
let missionTerminal = false;
let missionPaused = false;
// Production HTML paints the useful brief immediately while WASM and scenery load behind it.
// Start remains disabled until boot owns both authority and presentation.
let missionBriefOpen = PLAY_MODE && !BATTLE_REVIEW_MODE && missionBrief?.hidden === false;
let authorityState = null;
// Presentation remembers only the last published phase so it can put a newly started spare back
// behind the neutral Ready edge. Phase completion itself remains mission authority.
let lastTurnaroundPhase = null;
// Play opens at the physical full-down stop. The lab intentionally keeps its old neutral lever
// only until bridge authority supplies the route's authored command below.
let pilotControls = PLAY_MODE && !BATTLE_REVIEW_MODE
  ? createCobraGroundedPilotControlState()
  : createCobraPilotControlState(0.5);
let windowFocused = typeof document === "undefined" ? true : document.hasFocus();
const cobraControlProfile = resolveCobraControlProfile();
let groundWarPresentation = null;
let emberGuidancePath = null;
let goldenPath = null;
let formationLead = null;
let formationLeadPose = null;
let formationRadio = null;
let lastToyMedicCaption = "";
const formationRadioPresenter = createCobraFormationRadioPresenter();
let ah1gPresence = null;
let presenceDeltaSeconds = 0;
let hostileTargetIds = [];
let hostileTargetIndex = -1;
let lastTargetKey = null;
// Tab owns the persistent gunner mark; V owns an authority-LOS visual lock, preferring that mark
// and cycling to the next visible living hostile when the mark is masked.
let padlockActive = false;
let padlockMaskedSinceMs = null;
// No target is cued before the pilot's first input: a cold-boot auto-selection used to swing
// the camera toward a hostile before the player had touched anything.
let playerHasInteracted = false;
// Shared H-opened controls reference + contextual nudges (play shell only; created in boot).
let onboarding = null;

// Sim-derived lift teaching: authority truth, not a DOM guess. Grounded-idle means the ship is
// on or near the deck with the collective untouched.
function onboardingNudgeState() {
  if (!bridge || missionBriefOpen || missionTerminal || tourInput?.checked) return {};
  const clearanceM = authorityState?.route_guidance?.current_clearance_m;
  const servicing = cobraTurnaroundIsActive(authorityState?.turnaround);
  return {
    groundedIdle: Number.isFinite(clearanceM)
      && clearanceM <= 3
      && !servicing
      && !keys.has(cobraControlProfile.collective.pull.code),
  };
}
const telemetrySession = `web-cobra-${Date.now()}-${Math.random().toString(36).slice(2, 10)}`;
const telemetryChannel = createCobraTelemetryChannel({
  session: telemetrySession,
  build: new URL(import.meta.url).searchParams.get("v") ?? "dev",
  userAgent: navigator.userAgent,
});
let telemetryRowRecordedAtMs = -Infinity;
let authorityStateSampledAtMs = -Infinity;
// Per-frame binary vehicle pose (camera + presence read this at render rate). Slot order is the
// bridge contract — keep in lockstep with CobraWebBridge.FillHotPose:
// [0] x_m, [1] y_m, [2] z_m, [3] pitch_rad, [4] roll_rad, [5] yaw_rad, [6] main_rotor_rpm.
let vehiclePoseView = null;
const vehiclePoseScratch = new Float64Array(7);
const vehiclePose = {
  x_m: 0, y_m: 0, z_m: 0, pitch_rad: 0, roll_rad: 0, yaw_rad: 0, main_rotor_rpm: 0,
};

const renderer = new THREE.WebGLRenderer({
  canvas,
  antialias: true,
  alpha: false,
  powerPreference: "high-performance",
  precision: "highp",
});
renderer.outputColorSpace = THREE.SRGBColorSpace;
renderer.toneMapping = THREE.ACESFilmicToneMapping;
renderer.toneMappingExposure = COBRA_CANYON_VISUAL_PROFILE.toneMappingExposure;

// One combiner: the shared flight HUD paints first, then the authority-backed AH-1G flight /
// gunner strip paints into that same canvas. Build 302's literal jet-only layout hid Nr, torque,
// radar altitude, sink rate, ammo and the crew's fire state during the owner's entire Build 327
// sortie; those are flight instruments in a helicopter, not decorative lab chrome.
const hudCanvas = document.querySelector("#hud-canvas");
const hud = createHud(hudCanvas);
let playerSettings = loadPlayerSettings(safeLocalStorage());
hud.setAudioEnabled(playerSettings.audio);
hud.setToyMode(playerSettings.toyMode !== false);

const TOY_CHROME = [
  ".brand",
  "#mission-brief-title",
  "#debrief-friendly-label",
];

function toyLine(text) {
  return presentText(text, playerSettings.toyMode !== false);
}

function paintToyChrome() {
  const on = playerSettings.toyMode !== false;
  document.documentElement.classList.toggle("toy-mode", on);
  hud.setToyMode(on);
  if (settingsToyMode) settingsToyMode.checked = on;
  for (const selector of TOY_CHROME) {
    const node = document.querySelector(selector);
    if (!node) continue;
    if (!node.dataset.realistic) node.dataset.realistic = node.textContent;
    node.textContent = presentText(node.dataset.realistic, on);
  }
  if (!document.documentElement.dataset.realisticTitle) {
    document.documentElement.dataset.realisticTitle = document.title;
  }
  document.title = presentText(document.documentElement.dataset.realisticTitle, on);
  if (scene?.background?.set && scene.fog?.color?.set) {
    scene.background.set(on ? TOY_PALETTE.sky : sceneProfile.fog.color);
    scene.fog.color.set(on ? TOY_PALETTE.fog : sceneProfile.fog.color);
  }
}

function setCobraToyMode(enabled) {
  playerSettings = savePlayerSettings({
    ...playerSettings,
    toyMode: Boolean(enabled),
  }, safeLocalStorage());
  paintToyChrome();
  applyCanyonLight();
  return playerSettings.toyMode;
}
const hudPresentationCtx = hudCanvas.getContext("2d", { alpha: true });
const hudFrameKit = createCobraHudFrame(THREE);
const hudStateScratch = {};
const HUD_SAFE_INSETS = Object.freeze({ top: 10, right: 0, bottom: 0, left: 0 });
const hudViewport = { width: 1, height: 1, pixelRatio: 1 };
const projectionScratch = new THREE.Vector3();

const armAudioFromGesture = () => {
  if (hud.audioEnabled) hud.armAudio();
};
window.addEventListener("pointerdown", armAudioFromGesture, { capture: true, passive: true });
window.addEventListener("keydown", armAudioFromGesture, { capture: true });

function syncCobraSoundControls() {
  const label = playerSettings.audio ? "Sound on" : "Sound off";
  for (const button of [missionBriefSound, pauseSound]) {
    if (!button) continue;
    button.textContent = label;
    button.setAttribute("aria-pressed", String(playerSettings.audio));
  }
}

function setCobraAudioEnabled(enabled, { arm = false } = {}) {
  playerSettings = savePlayerSettings({
    ...playerSettings,
    audio: Boolean(enabled),
  }, safeLocalStorage());
  hud.setAudioEnabled(playerSettings.audio);
  syncCobraSoundControls();
  if (arm && playerSettings.audio) hud.armAudio();
  return playerSettings.audio;
}

syncCobraSoundControls();
settingsToyMode?.addEventListener("change", () => setCobraToyMode(settingsToyMode.checked));

// One-sun doctrine for the canyon scene: the sky shader, the scene light rig, the fog and the
// basin's baked hillshade all read COBRA_CANYON_VISUAL_PROFILE, so glow, prop shading, haze and
// terrain relief agree about the light. Import lives here to keep the whole scene-constants
// block contiguous (top-level imports are hoisted regardless of position).
import { COBRA_CANYON_VISUAL_PROFILE } from "../render/cobra/cobra_canyon_visual_profile.js?v=__RELEASE_BUILD__";

const sceneProfile = COBRA_CANYON_VISUAL_PROFILE;
const scene = new THREE.Scene();
scene.background = new THREE.Color(sceneProfile.fog.color);
scene.fog = new THREE.FogExp2(sceneProfile.fog.color, sceneProfile.fog.density);
paintToyChrome();

const DEFAULT_CAMERA_FOV_DEG = 58;
const COBRA_LOW_SPEED_LENS = Object.freeze({
  wideFovDeg: 70,
  cruiseFovDeg: DEFAULT_CAMERA_FOV_DEG,
  wideThroughSpeedMps: 2,
  cruiseSpeedMps: 26,
  responsePerSecond: 3.8,
});
const camera = new THREE.PerspectiveCamera(DEFAULT_CAMERA_FOV_DEG, 1, 0.5, 32_000);
camera.rotation.order = "YXZ";
let cobraLowSpeedLens = neutralLowSpeedLens(COBRA_LOW_SPEED_LENS);
const skyFill = new THREE.HemisphereLight(
  sceneProfile.lighting.hemisphereSkyColor,
  sceneProfile.lighting.hemisphereGroundColor,
  sceneProfile.lighting.hemisphereIntensity,
);
scene.add(skyFill);
const sunDirection = new THREE.Vector3(...sceneProfile.sunDirectionWorld);
const sun = new THREE.DirectionalLight(
  sceneProfile.lighting.sunColor,
  sceneProfile.lighting.sunIntensity,
);
sun.position.copy(sunDirection).multiplyScalar(sceneProfile.lighting.sunDistanceM);
scene.add(sun);
scene.add(sun.target);
// PCFSoft to match the production F-22 rig (app.js): one engine, one shadow filter. Whether the
// map is actually drawn is decided per tier by applyShadowQuality() below.
renderer.shadowMap.enabled = false;
renderer.shadowMap.type = THREE.PCFSoftShadowMap;
sun.shadow.bias = COBRA_SHADOW_DEPTH_BIAS;
sun.shadow.normalBias = COBRA_SHADOW_NORMAL_BIAS_M;
// The travel direction of the light, i.e. from sun toward ground. Handed to the stabiliser
// explicitly so the frame never has to be re-derived from a position we are about to overwrite.
const sunTravelDirection = sunDirection.clone().negate();
const shadowFocus = new THREE.Vector3();
const shadowForward = new THREE.Vector3();
let shadowTier = COBRA_SHADOW_TIERS.balanced;

/**
 * Tier gate. A tier with `mapSize: 0` turns the whole pass off at the renderer, so the shadow
 * chunks in the terrain shaders compile to `return 1.0` and the scene renders honestly without
 * shadows rather than dropping frames for them.
 */
function applyShadowQuality() {
  shadowTier = COBRA_SHADOW_TIERS[qualitySelect?.value] ?? COBRA_SHADOW_TIERS.balanced;
  const enabled = shadowTier.mapSize > 0;
  renderer.shadowMap.enabled = enabled;
  sun.castShadow = enabled;
  if (enabled && sun.shadow.mapSize.x !== shadowTier.mapSize) {
    sun.shadow.mapSize.set(shadowTier.mapSize, shadowTier.mapSize);
    sun.shadow.map?.dispose();
    sun.shadow.map = null;
  }
  renderer.shadowMap.needsUpdate = true;
}

/** Texel-snapped so the projection does not crawl as the helicopter translates under it. */
function updateShadowFrame() {
  if (!sun.castShadow) return;
  camera.getWorldDirection(shadowForward);
  shadowForward.y = 0;
  if (shadowForward.lengthSq() < 1e-6) shadowForward.set(0, 0, -1);
  shadowForward.normalize();
  shadowFocus.copy(camera.position)
    .addScaledVector(shadowForward, shadowTier.halfExtentM * COBRA_SHADOW_LOOKAHEAD_FRACTION);
  // World z is -north, matching groundAt()'s callers elsewhere in this file.
  shadowFocus.y = plan ? groundAt(shadowFocus.x, -shadowFocus.z) : 0;
  applyTexelStabilizedDirectionalShadow(sun, shadowFocus, {
    direction: sunTravelDirection,
    mapSize: shadowTier.mapSize,
    halfExtent: shadowTier.halfExtentM,
  });
}

const skyGeometry = new THREE.SphereGeometry(23_000, 32, 16);
// THE F-22'S SKY. This is createDecisionSupportSky's cool (Korea) branch at zero altitude —
// render/scene/scene_builders.js — reproduced here rather than imported, because that builder
// lives inside a 2,600-line module with a configureSceneBuilders() runtime handshake and an
// airframe/effects dependency chain this page must not pull in to draw a dome. The maths and the
// constants are the same, and the constants themselves live in the shared visual profile. The
// honest follow-up is extracting the sky into its own module both pages import.
const skyMaterial = new THREE.ShaderMaterial({
  side: THREE.BackSide,
  depthWrite: false,
  fog: false,
  uniforms: {
    zenithColor: { value: new THREE.Vector3(...sceneProfile.sky.zenithColor) },
    horizonColor: { value: new THREE.Vector3(...sceneProfile.sky.horizonColor) },
    skyCurveExponent: { value: sceneProfile.sky.skyCurveExponent },
    shoulderFalloff: { value: sceneProfile.sky.horizonShoulderFalloff },
    shoulderWeight: { value: sceneProfile.sky.horizonShoulderWeight },
    cloudColor: { value: new THREE.Vector3(...sceneProfile.sky.cloudColor) },
    cloudShelf: { value: new THREE.Vector2(...sceneProfile.sky.cloudShelf) },
    proceduralCloudsEnabled: { value: qualitySelect?.value === "mobile" ? 0 : 1 },
    sunDirection: { value: sunDirection.clone() },
    lateLight: { value: 0 },
    sceneSeconds: { value: 0 },
  },
  vertexShader: `
    varying vec3 vSkyDirection;
    void main() {
      vSkyDirection = normalize(position);
      gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0);
    }
  `,
  fragmentShader: `
    uniform vec3 zenithColor;
    uniform vec3 horizonColor;
    uniform float skyCurveExponent;
    uniform float shoulderFalloff;
    uniform float shoulderWeight;
    uniform vec3 cloudColor;
    uniform vec2 cloudShelf;
    uniform float proceduralCloudsEnabled;
    uniform vec3 sunDirection;
    uniform float lateLight;
    uniform float sceneSeconds;
    varying vec3 vSkyDirection;

    float cobraSkyHash(vec3 cell) {
      return fract(sin(dot(cell, vec3(127.1, 311.7, 74.7))) * 43758.5453);
    }
    float cobraSkyNoise(vec3 point) {
      vec3 cell = floor(point);
      vec3 local = fract(point);
      local = local * local * (3.0 - 2.0 * local);
      return mix(
        mix(
          mix(cobraSkyHash(cell + vec3(0.0, 0.0, 0.0)),
              cobraSkyHash(cell + vec3(1.0, 0.0, 0.0)), local.x),
          mix(cobraSkyHash(cell + vec3(0.0, 1.0, 0.0)),
              cobraSkyHash(cell + vec3(1.0, 1.0, 0.0)), local.x), local.y),
        mix(
          mix(cobraSkyHash(cell + vec3(0.0, 0.0, 1.0)),
              cobraSkyHash(cell + vec3(1.0, 0.0, 1.0)), local.x),
          mix(cobraSkyHash(cell + vec3(0.0, 1.0, 1.0)),
              cobraSkyHash(cell + vec3(1.0, 1.0, 1.0)), local.x), local.y),
        local.z);
    }
    void main() {
      vec3 direction = normalize(vSkyDirection);
      float aboveHorizon = max(direction.y, 0.0);
      float skyCurve = pow(aboveHorizon, skyCurveExponent);
      vec3 colour = mix(horizonColor, zenithColor, skyCurve);
      // Narrow non-luminous horizon shoulder: stays readable in unusual attitudes.
      float horizonShoulder = exp(-abs(direction.y) * shoulderFalloff);
      colour = mix(colour, horizonColor, horizonShoulder * shoulderWeight);

      float sunFacing = max(dot(direction, normalize(sunDirection)), 0.0);
      float sunsetGlow = lateLight * sunFacing * sunFacing;
      colour += vec3(0.64, 0.21, 0.045) * sunsetGlow * exp(-aboveHorizon * 4.2);
      float occlusion = 0.0;

      // Broken monsoon cumulus shelf. This is direction-space paint rather than a texture or
      // azimuth lookup: it cannot reveal a UV seam when the player rolls through the horizon,
      // and it costs no additional draw call. Broad and fine waves overlap into recognisable
      // cloud masses, while the vertical window keeps the zenith open and the terrain readable.
      // Keep the expensive hashes inside the coherent shelf band. Most mobile sky fragments now
      // execute no noise at all; the branch boundary is hidden by the same soft vertical window.
      if (proceduralCloudsEnabled > 0.5
          && direction.y > cloudShelf.x && direction.y < cloudShelf.y) {
        float shelfWindow = smoothstep(cloudShelf.x, cloudShelf.x + 0.035, direction.y)
          * (1.0 - smoothstep(cloudShelf.y - 0.10, cloudShelf.y, direction.y));
        vec3 cloudPoint = vec3(direction.x * 5.4, direction.y * 13.0, direction.z * 5.4);
        cloudPoint.xz += vec2(0.011, -0.003) * sceneSeconds;
        float broadCloud = cobraSkyNoise(cloudPoint);
        float cloudBreaks = cobraSkyNoise(cloudPoint * 2.15 + vec3(8.2, 2.7, -4.6));
        float cloudFray = cobraSkyNoise(cloudPoint * 4.65 + vec3(-3.4, 7.1, 12.8));
        float sculptedCloud = broadCloud * 0.58 + cloudBreaks * 0.28 + cloudFray * 0.14;
        // Wider threshold plus the fine octave breaks the old giant rounded rectangles into a
        // humid shelf with feathered edges, without adding a texture or another draw submission.
        float cloudMass = smoothstep(0.49, 0.69, sculptedCloud) * shelfWindow;
        float cloudTop = smoothstep(cloudShelf.x, cloudShelf.y, direction.y);
        vec3 paintedCloud = mix(cloudColor * 0.72, cloudColor * 1.12, cloudTop);
        float rim = 4.0 * cloudMass * (1.0 - cloudMass);
        paintedCloud += vec3(0.82, 0.36, 0.11) * rim * sunsetGlow;
        occlusion = cloudMass * lateLight;
        colour = mix(colour, paintedCloud, cloudMass * (0.64 + lateLight * 0.19));
      }

      // Sky geometry is depth tested against the ridges. No full-screen bloom pass.
      float transmission = 1.0 - 0.94 * occlusion;
      float sunHalo = smoothstep(0.96, 1.0, sunFacing);
      float sunDisc = smoothstep(0.999975, 0.999996, sunFacing);
      colour += vec3(1.0, 0.72, 0.42) * sunHalo * sunHalo * 0.042;
      colour += vec3(1.0, 0.86, 0.62) * sunDisc * 0.34 * transmission;
      if (lateLight > 0.0 && sunFacing > 0.85) {
        vec3 offset = direction - sunDirection;
        float streak = exp(-abs(offset.y) * 420.0 - dot(offset.xz, offset.xz) * 45.0);
        float glow = 0.004 / (0.004 + dot(offset, offset));
        colour += transmission * vec3(1.0, 0.52, 0.18)
          * (glow + 0.42 * streak + 2.0 * smoothstep(0.99990, 0.99996, sunFacing));
      }
      // Mirror the cool gradient under the limb so fogged ridges meet the dome.
      if (direction.y < 0.0) {
        float limb = -direction.y;
        float belowCurve = pow(limb, skyCurveExponent);
        colour = mix(horizonColor, zenithColor, belowCurve);
        float belowShoulder = exp(-limb * shoulderFalloff);
        colour = mix(colour, horizonColor, belowShoulder * shoulderWeight);
      }
      gl_FragColor = vec4(colour, 1.0);
      #include <tonemapping_fragment>
      #include <colorspace_fragment>
    }
  `,
});
const sky = new THREE.Mesh(skyGeometry, skyMaterial);
sky.name = "COBRA_CANYON_LAB_SKY";
sky.frustumCulled = false;
sky.renderOrder = -1_000;
scene.add(sky);

// Keep the same sun vector as the shadow camera. Bind on world replacement
// or a user change only. The render loop writes a single shared clock.
const lightButtons = document.querySelectorAll("[data-canyon-light]");
const riverClocks = new Set();
let apron = null;
let sunset = PLAY_MODE && !BATTLE_REVIEW_MODE;
function applyCanyonLight() {
  const { lighting, sky: dome, terrainPaint } = sceneProfile;
  const air = sunset ? 0xd99877 : sceneProfile.fog.color;
  sun.color.set(sunset ? 0xffb16d : lighting.sunColor);
  skyFill.color.set(sunset ? 0x97aecf : lighting.hemisphereSkyColor);
  scene.fog.color.set(sunset ? air : playerSettings.toyMode !== false ? TOY_PALETTE.fog : air);
  const u = skyMaterial.uniforms;
  u.lateLight.value = Number(sunset);
  u.zenithColor.value.fromArray(sunset ? [0.045,0.105,0.23] : dome.zenithColor);
  u.horizonColor.value.fromArray(sunset ? [0.69,0.32,0.185] : dome.horizonColor);
  u.cloudColor.value.fromArray(sunset ? [0.34,0.235,0.255] : dome.cloudColor);
  riverClocks.clear();
  apron = null;
  presentation?.group.traverse(node => {
    if (node.material?.userData?.apron) apron = node.material.userData.apron;
    const uniforms = node.material?.uniforms;
    if (!uniforms?.uSunDirection || !uniforms.uFogColor) return;
    uniforms.uFogColor.value.set(air);
    uniforms.uSunKey?.value.fromArray(sunset ? [1.38,0.77,0.43] : terrainPaint.sunKey);
    uniforms.uSkyFill?.value.fromArray(sunset ? [0.34,0.43,0.63] : terrainPaint.skyFill);
    if (uniforms.uLateLight) uniforms.uLateLight.value = Number(sunset);
    if (uniforms.uRiverSeconds) {
      riverClocks.add(uniforms.uRiverSeconds);
    }
  });
  for (const button of lightButtons) {
    button.textContent = sunset ? "Sunset" : "Daylight";
    button.setAttribute("aria-pressed", String(sunset));
    button.title = sunset ? "Switch to daylight" : "Switch to sunset";
  }
}
for (const button of lightButtons) button.addEventListener("click", () => {
  sunset = !sunset;
  applyCanyonLight();
});

const keys = new Set();
let gamepadCombatPrevious = null;
const forward = new THREE.Vector3();
const right = new THREE.Vector3();
const movement = new THREE.Vector3();
const lookTarget = new THREE.Vector3();
const routePoint = { eastM: 0, upM: 0, northM: 0 };
const lookPoint = { eastM: 0, upM: 0, northM: 0 };
const routeTour = {};
const lookTour = {};
const frameSamples = new Float32Array(FRAME_SAMPLE_COUNT);
let frameSampleCursor = 0;
let frameSampleSize = 0;
let frameCounter = 0;
let frameP95Ms = 0;
let frameP99Ms = 0;
let lastRawFrameMs = 0;
let world = null;
let plan = null;
let presentation = null;
/** @type {{ atlas: import("../vendor/three.module.js").Texture, synthetic?: boolean } | null} */
let foliageTextures = null;
let surfaceTextures = null;
let roleGeometries = null;
let activeRoute = null;
let routeSampler = null;
let activeSetPieces = [];
let routeDistanceM = 0;
let routeComplete = false;
let tourCommandedAglM = COBRA_CANYON_TOUR_BASE_AGL_M;
let yaw = 0;
let pitch = 0;
let lastTimeMs = performance.now();
let animationFrame = 0;

// Per-frame cost seam. Six performance.now() reads per frame (tens of nanoseconds each) buy the
// only number that settles a "feels laggy" report: WHICH phase owns the frame. Weekend Ride
// exposes renderer.info the same way; this page needs the phase split as well because it runs a
// sim, a JSON snapshot, a canvas HUD and a three.js scene in the same callback.
const FRAME_PHASES = Object.freeze(["sim", "state", "presentation", "render", "hud", "total"]);
const framePhaseTotals = Object.fromEntries(FRAME_PHASES.map((phase) => [phase, 0]));
let framePhaseSamples = 0;
function recordPhase(phase, startedAtMs) {
  framePhaseTotals[phase] += performance.now() - startedAtMs;
}
window.__gunsOnlyCobraRenderInfo = renderer.info;
window.__gunsOnlyCobraFrameProfile = Object.freeze({
  reset() {
    for (const phase of FRAME_PHASES) framePhaseTotals[phase] = 0;
    framePhaseSamples = 0;
  },
  read() {
    const frames = Math.max(1, framePhaseSamples);
    const mean = Object.fromEntries(
      FRAME_PHASES.map((phase) => [phase, framePhaseTotals[phase] / frames]),
    );
    return { frames: framePhaseSamples, meanMs: mean, p95Ms: frameP95Ms, p99Ms: frameP99Ms };
  },
});

function setStatus(message, state = "loading") {
  statusText.textContent = message;
  status.dataset.ready = state === "ready" ? "true" : "false";
  status.dataset.error = state === "error" ? "true" : "false";
}

function recordTelemetry(nowMs) {
  if (!authorityState) return;
  if (nowMs - telemetryRowRecordedAtMs < TELEMETRY_ROW_INTERVAL_MS) return;
  telemetryRowRecordedAtMs = nowMs;
  const pose = vehiclePose?.x_m != null ? vehiclePose : null;
  const rotor = authorityState.vehicle?.rotorcraft;
  const battleDamage = authorityState.battle_damage;
  const turnaround = authorityState.turnaround;
  const threatBursts = Array.isArray(battleDamage?.recent_bursts)
    ? battleDamage.recent_bursts
    : [];
  const latestThreatBurst = threatBursts.length
    ? threatBursts[threatBursts.length - 1]
    : null;
  const telemetryPose = pose ?? authorityState.vehicle;
  const activeGateIndex = (authorityState.path_gates ?? [])
    .findIndex((gate) => gate?.active === true);
  const activeGate = activeGateIndex >= 0
    ? authorityState.path_gates[activeGateIndex]
    : null;
  const gateEastM = Number(activeGate?.east_m);
  const gateNorthM = Number(activeGate?.north_m);
  const gateUpM = Number(activeGate?.up_m);
  const ownEastM = Number(telemetryPose?.x_m);
  const ownNorthM = Number(telemetryPose?.z_m);
  const ownUpM = Number(telemetryPose?.y_m);
  const ownYawRad = Number(telemetryPose?.yaw_rad);
  const gateBearingRad = Number.isFinite(gateEastM) && Number.isFinite(gateNorthM)
    && Number.isFinite(ownEastM) && Number.isFinite(ownNorthM)
    ? Math.atan2(gateEastM - ownEastM, gateNorthM - ownNorthM)
    : null;
  const gateBearingErrorRad = gateBearingRad === null || !Number.isFinite(ownYawRad)
    ? null
    : Math.atan2(Math.sin(gateBearingRad - ownYawRad), Math.cos(gateBearingRad - ownYawRad));
  const livingAirThreats = (authorityState.ground_war?.units ?? [])
    .filter((unit) => unit?.alive === true && unit?.faction === "hostile"
      && unit?.role === "dshk-site").length;
  const telemetryLeadPose = cobraFormationLeadPose(authorityState, telemetryPose);
  const telemetryFormationRadio = cobraFormationRadio(authorityState, telemetryPose);
  telemetryChannel.record({
    k: "st",
    t: nowMs,
    s: {
      cobra_world_id: authorityState.world_id,
      cobra_route: authorityState.route,
      cobra_route_id: authorityState.route_id,
      cobra_status: authorityState.status,
      cobra_authority_tick: authorityState.authority_tick,
      cobra_x_m: pose?.x_m ?? authorityState.vehicle.x_m,
      cobra_y_m: pose?.y_m ?? authorityState.vehicle.y_m,
      cobra_z_m: pose?.z_m ?? authorityState.vehicle.z_m,
      cobra_ground_speed_mps: authorityState.vehicle.ground_speed_mps,
      cobra_vertical_speed_mps: authorityState.vehicle.vertical_speed_mps,
      cobra_collective: authorityState.vehicle.collective,
      cobra_pedal: authorityState.vehicle.pedal ?? authorityState.vehicle.yaw,
      cobra_power_margin: authorityState.vehicle.power_margin,
      cobra_main_rotor_rpm: rotor?.main_rotor_rpm ?? pose?.main_rotor_rpm,
      cobra_transmission_limit_fraction: rotor?.transmission_limit_fraction,
      cobra_engine_operating: rotor?.engine_operating,
      cobra_engine_shaft_power_w: rotor?.engine_shaft_power_w,
      cobra_engine_shaft_power_fraction: rotor?.engine_shaft_power_fraction,
      cobra_turnaround_phase: turnaround?.phase,
      cobra_turnaround_sequence: turnaround?.sequence,
      cobra_turnaround_action: turnaround?.action,
      cobra_turnaround_hold_progress: turnaround?.hold_progress,
      cobra_turnaround_flight_controls_enabled: turnaround?.flight_controls_enabled,
      cobra_turnaround_weapons_enabled: turnaround?.weapons_enabled,
      // Contact-envelope evidence: without these the crash card can name a cause live
      // while the uploaded owner-flight trace records none of it.
      cobra_contact_failure_cause: authorityState.vehicle.contact_failure_cause,
      cobra_gear_damaged: authorityState.vehicle.gear_damaged,
      cobra_touchdown_sink_mps: authorityState.vehicle.touchdown_sink_mps,
      cobra_touchdown_lateral_mps: authorityState.vehicle.touchdown_lateral_mps,
      cobra_touchdown_yaw_rate_rad_s: authorityState.vehicle.touchdown_yaw_rate_rad_s,
      // Prefer the per-frame hot pose: GetState is 30 Hz and a stale tab can pin spawn forever
      // while the flying tab's camera still reads hot pose (owner 16:41 flight diagnosis).
      cobra_pitch_rad: pose?.pitch_rad ?? authorityState.vehicle.pitch_rad,
      cobra_roll_rad: pose?.roll_rad ?? authorityState.vehicle.roll_rad,
      cobra_yaw_rad: pose?.yaw_rad ?? authorityState.vehicle.yaw_rad,
      cobra_yaw_rate_rad_s: authorityState.vehicle.yaw_rate_rad_s,
      cobra_horizontal_air_speed_mps: authorityState.vehicle.horizontal_air_speed_mps,
      cobra_directional_air_speed_mps: authorityState.vehicle.directional_air_speed_mps,
      cobra_air_track_rad: authorityState.vehicle.air_track_rad,
      cobra_sideslip_rad: authorityState.vehicle.sideslip_rad,
      cobra_advance_ratio: rotor?.advance_ratio,
      cobra_torque_yaw_demand_rad_s: rotor?.torque_yaw_demand_rad_s,
      cobra_scas_roll_rad_s: rotor?.scas_roll_rad_s,
      cobra_scas_pitch_rad_s: rotor?.scas_pitch_rad_s,
      cobra_scas_yaw_rad_s: rotor?.scas_yaw_rad_s,
      cobra_weathervane_yaw_rad_s: rotor?.weathervane_yaw_rad_s,
      cobra_yaw_residual_rad_s: rotor?.yaw_residual_rad_s,
      cobra_wind_e_mps: authorityState.vehicle.wind_e_mps,
      cobra_wind_u_mps: authorityState.vehicle.wind_u_mps,
      cobra_wind_n_mps: authorityState.vehicle.wind_n_mps,
      cobra_gust_pitch_moment_nm: rotor?.gust_pitch_moment_nm,
      cobra_gust_yaw_moment_nm: rotor?.gust_yaw_moment_nm,
      cobra_gust_roll_moment_nm: rotor?.gust_roll_moment_nm,
      cobra_mission_act: authorityState.mission_act,
      cobra_path_gate_count: authorityState.path_gates?.length ?? 0,
      cobra_path_active_gate_index: activeGateIndex,
      cobra_path_active_gate_east_m: Number.isFinite(gateEastM) ? gateEastM : null,
      cobra_path_active_gate_north_m: Number.isFinite(gateNorthM) ? gateNorthM : null,
      cobra_path_active_gate_up_m: Number.isFinite(gateUpM) ? gateUpM : null,
      cobra_path_active_gate_range_m: gateBearingRad === null ? null
        : Math.hypot(gateEastM - ownEastM, gateNorthM - ownNorthM),
      cobra_path_bearing_error_rad: gateBearingErrorRad,
      cobra_path_height_error_m: Number.isFinite(gateUpM) && Number.isFinite(ownUpM)
        ? gateUpM - ownUpM : null,
      cobra_formation_lead_visible: telemetryLeadPose !== null,
      cobra_formation_lead_range_m: telemetryLeadPose && Number.isFinite(ownEastM)
        && Number.isFinite(ownNorthM)
        ? Math.hypot(telemetryLeadPose.x_m - ownEastM, telemetryLeadPose.z_m - ownNorthM)
        : null,
      cobra_formation_radio_sequence: telemetryFormationRadio?.sequence ?? 0,
      cobra_air_threat_count: livingAirThreats,
      cobra_combat_live: authorityState.ground_war?.combat_live ?? false,
      cobra_frame_ms: lastRawFrameMs,
      cobra_route_remaining_m: authorityState.route_guidance.remaining_m,
      cobra_act_remaining_m: emberActRemainingM(authorityState, pose),
      cobra_cross_track_m: authorityState.route_guidance.cross_track_m,
      cobra_inside_corridor: authorityState.route_guidance.inside_corridor,
      cobra_masking: authorityState.masking.state,
      // Hostile-fire evidence must survive the owner-flight upload. A live HUD warning without
      // its acquisition, burst and named-subsystem truth is not diagnosable after the sortie.
      cobra_ground_fire_active_observer_id: battleDamage?.active_observer_id ?? null,
      cobra_ground_fire_acquisition_progress: battleDamage?.acquisition_progress ?? 0,
      cobra_ground_fire_tracking_observers: battleDamage?.tracking_observers ?? 0,
      cobra_ground_fire_threat_tracking: battleDamage?.threat_tracking ?? false,
      cobra_ground_fire_receiving_fire: battleDamage?.receiving_fire ?? false,
      cobra_ground_fire_bursts_fired: battleDamage?.bursts_fired ?? 0,
      cobra_ground_fire_pending_bursts: battleDamage?.pending_bursts ?? 0,
      cobra_ground_fire_damaging_hits: battleDamage?.damaging_hits ?? 0,
      cobra_ground_fire_seconds_to_next_impact: battleDamage?.seconds_to_next_impact ?? null,
      cobra_ground_fire_scas_damaged: battleDamage?.scas_damaged ?? false,
      cobra_ground_fire_engine_damaged: battleDamage?.engine_damaged ?? false,
      cobra_ground_fire_last_burst_sequence: latestThreatBurst?.sequence ?? null,
      cobra_ground_fire_last_burst_observer_id: latestThreatBurst?.observer_id ?? null,
      cobra_ground_fire_last_burst_will_hit: latestThreatBurst?.will_hit ?? null,
      cobra_ground_fire_last_burst_subsystem: latestThreatBurst?.subsystem ?? null,
      cobra_ground_fire_last_burst_has_impacted: latestThreatBurst?.has_impacted ?? null,
      cobra_gunner_state: authorityState.gunner.state,
      cobra_gunner_reason: authorityState.gunner.reason,
      cobra_fire_authorized: authorityState.gunner.fire_authorized,
      cobra_control: authorityState.ground_war?.control,
      cobra_friendly_tickets: authorityState.ground_war?.tickets?.friendly,
      cobra_hostile_tickets: authorityState.ground_war?.tickets?.hostile,
      cobra_ammo: authorityState.ground_war?.ammo_remaining,
      cobra_fob_range_m: authorityState.ground_war?.fob_range_m,
      cobra_hostile_kills: authorityState.ground_war?.debrief?.hostile_kills,
    },
  });
  telemetryChannel.flushIfDue(nowMs);
}

/**
 * Pull the full authority snapshot at HUD rate (30 Hz) and fan it out to every JSON consumer.
 * The camera does not wait on this — it reads the per-frame hot pose.
 */
function sampleAuthorityState(nowMs, { force = false } = {}) {
  if (!bridge) return;
  if (!force && nowMs - authorityStateSampledAtMs < AUTHORITY_STATE_SAMPLE_INTERVAL_MS) return;
  authorityStateSampledAtMs = nowMs;
  const stateStartedAtMs = performance.now();
  authorityState = JSON.parse(bridge.GetState());
  syncTurnaroundLifecycle();
  // Swap acknowledgement belongs at the snapshot boundary: every advance path (manual, parked
  // review, and guided lab tour) eventually samples here, and the sync itself never re-samples.
  // That makes a newly observed authority generation reset/ground exactly once without leaving a
  // camera-mode-specific path frozen on the bridge latch.
  syncParkedAirframes();
  // QA seam: headless smoke scripts steer against authoritative truth, not DOM guesses.
  window.__gunsOnlyCobraAuthority = authorityState;
  // Same contract for the one visual claim a screenshot cannot settle: first person must
  // render ZERO airframe geometry, exterior/tour must render the silhouette. A distant
  // ship on a tour rail is a handful of pixels either way, so this is measured, not eyed.
  window.__gunsOnlyCobraAirframeVisible = () => ah1gPresence?.group?.visible === true;
  refreshGroundTargets();
  const padlockLos = advancePadlockLosGrace({
    padlockActive,
    lockedTargetId: targetSelect?.value || null,
    gunner: authorityState.gunner,
    maskedSinceMs: padlockMaskedSinceMs,
    nowMs,
  });
  padlockActive = padlockLos.padlockActive;
  padlockMaskedSinceMs = padlockLos.maskedSinceMs;
  groundWarPresentation?.sync(
    authorityState.ground_war ?? null,
    targetSelect.value || null,
    authorityState.battle_damage ?? null,
  );
  recordTelemetry(nowMs);
  recordPhase("state", stateStartedAtMs);
}

/**
 * A replacement reaches Operational only after authority has observed governed Nr continuously.
 * Put play back at a neutral Ready edge at that exact published transition so W held through the
 * assisted start cannot turn completion into an uncommanded lift. This does not time or complete
 * the startup; it only gates the pilot's next control edge.
 */
function syncTurnaroundLifecycle() {
  const phase = String(authorityState?.turnaround?.phase ?? "operational");
  const turnaroundActive = cobraTurnaroundIsActive(authorityState?.turnaround);
  const previousTurnaroundActive = lastTurnaroundPhase !== null
    && cobraTurnaroundIsActive({ phase: lastTurnaroundPhase });
  if (PLAY_MODE && !BATTLE_REVIEW_MODE && previousTurnaroundActive && !turnaroundActive) {
    sortieReadiness.reset(false, { requireNeutral: true });
    pilotControls = createCobraGroundedPilotControlState();
    bridge?.SetTurnaroundAction(false);
    bridge?.SetControls(pilotControls.collective, 0, 0, 0);
    setStatus("SPARE READY · CONTROLS NEUTRAL — HOLD W TO LIFT", "ready");
  }
  lastTurnaroundPhase = phase;
}

function readVehiclePose() {
  if (!vehiclePoseView) return authorityState?.vehicle ?? null;
  // copyTo re-derives the underlying view, so WASM memory growth cannot detach this read.
  vehiclePoseView.copyTo(vehiclePoseScratch, 0);
  vehiclePose.x_m = vehiclePoseScratch[0];
  vehiclePose.y_m = vehiclePoseScratch[1];
  vehiclePose.z_m = vehiclePoseScratch[2];
  vehiclePose.pitch_rad = vehiclePoseScratch[3];
  vehiclePose.roll_rad = vehiclePoseScratch[4];
  vehiclePose.yaw_rad = vehiclePoseScratch[5];
  vehiclePose.main_rotor_rpm = vehiclePoseScratch[6];
  return vehiclePose;
}

function qualityPixelRatio() {
  const ceiling = QUALITY_PIXEL_RATIOS[qualitySelect.value] ?? QUALITY_PIXEL_RATIOS.balanced;
  return Math.min(window.devicePixelRatio || 1, ceiling);
}

function resize() {
  const width = Math.max(1, viewport.clientWidth);
  const height = Math.max(1, viewport.clientHeight);
  renderer.setPixelRatio(qualityPixelRatio());
  renderer.setSize(width, height, false);
  camera.aspect = width / height;
  camera.updateProjectionMatrix();
  // The HUD keeps device sharpness regardless of the scene quality tier — same
  // doctrine as app.js: adaptive/scene resolution owns the 3D surface only.
  hudViewport.width = width;
  hudViewport.height = height;
  hudViewport.pixelRatio = Math.min(window.devicePixelRatio || 1, 2);
  hud.resize(width, height, hudViewport.pixelRatio, HUD_SAFE_INSETS);
  sizeMapCanvas(minimapCanvas, minimapCtx);
  sizeMapCanvas(tacticalMapCanvas, tacticalMapCtx);
}

/**
 * Backing-store size for a map canvas, in device pixels, with the context scaled so the draw
 * module can work in CSS pixels. Only reassigns width/height when the CSS box actually changed:
 * writing canvas.width clears the surface AND resets the transform, so doing it per frame would
 * cost a full reallocation every frame and drop the scale on the floor.
 */
function sizeMapCanvas(canvasEl, ctx) {
  if (!canvasEl || !ctx) return null;
  const width = Math.round(canvasEl.clientWidth);
  const height = Math.round(canvasEl.clientHeight);
  if (!(width > 0) || !(height > 0)) return null;
  const ratio = Math.min(window.devicePixelRatio || 1, 2);
  const backingWidth = Math.round(width * ratio);
  const backingHeight = Math.round(height * ratio);
  if (canvasEl.width !== backingWidth || canvasEl.height !== backingHeight) {
    canvasEl.width = backingWidth;
    canvasEl.height = backingHeight;
  }
  ctx.setTransform(ratio, 0, 0, ratio, 0, 0);
  return { width, height };
}

/**
 * Projects the CURRENT authority ground war into a pixel box. One engine: sites, ownership,
 * capture progress, units and tickets are read from the snapshot and reprojected — nothing here
 * infers any of them. Returns null before the first snapshot carries sites.
 */
/**
 * Bakes the shaded-relief chart backdrop once. It samples the SAME terrain the aircraft flies
 * over (`groundAt`), so the chart and the world cannot disagree — one engine.
 */
function bakeTacticalMapBackdrop(bounds) {
  if (!plan || typeof document === "undefined") return null;
  try {
    const relief = bakeCobraTacticalRelief({
      sampleHeightM: (eastM, northM) => groundAt(eastM, northM),
      bounds,
      sizePx: 160,
      waterHeightM: COBRA_CANYON_VISUAL_PROFILE.water?.surfaceHeightM ?? null,
    });
    const canvasEl = document.createElement("canvas");
    canvasEl.width = relief.widthPx;
    canvasEl.height = relief.heightPx;
    const context = canvasEl.getContext("2d");
    if (!context) return null;
    const image = context.createImageData(relief.widthPx, relief.heightPx);
    image.data.set(relief.rgba);
    context.putImageData(image, 0, 0);
    return canvasEl;
  } catch (error) {
    // A chart without relief is still a chart; never let the backdrop take the mission down.
    console.warn("[cobra-lab] tactical relief bake failed", error);
    return null;
  }
}

/** The authored river polyline, in the chart's own {eastM, northM} terms. */
function tacticalMapRiverCourse() {
  const ribbon = (plan?.terrainRibbons ?? []).find((candidate) =>
    String(candidate.laneId ?? candidate.kind ?? "").includes("river"));
  const points = ribbon?.pointsLocalM ?? ribbon?.points ?? [];
  return points
    .map((point) => (Array.isArray(point)
      ? { eastM: Number(point[0]), northM: Number(point[2]) }
      : { eastM: Number(point?.eastM ?? point?.x), northM: Number(point?.northM ?? point?.z) }))
    .filter((point) => Number.isFinite(point.eastM) && Number.isFinite(point.northM));
}

/** Chart scale, for the scale bar. Null before the bounds are known. */
function tacticalMapMetresPerPixel(widthPx) {
  if (!tacticalMapBounds || !(widthPx > 0)) return null;
  return (tacticalMapBounds.maxEastM - tacticalMapBounds.minEastM) / widthPx;
}

function tacticalMapModelFor(widthPx, heightPx, showUnits) {
  const war = authorityState?.ground_war;
  const sites = war?.sites ?? [];
  if (!sites.length) return null;
  if (!tacticalMapBounds) {
    const fobBoundsPoint = [war?.fob?.x_m, war?.fob?.z_m].map(Number).every(Number.isFinite)
      ? [{ x_m: Number(war.fob.x_m), z_m: Number(war.fob.z_m) }]
      : [];
    tacticalMapBounds = cobraTacticalMapBounds([...sites, ...fobBoundsPoint]);
  }
  if (!tacticalMapBackdrop) tacticalMapBackdrop = bakeTacticalMapBackdrop(tacticalMapBounds);
  if (!tacticalMapRiver) tacticalMapRiver = tacticalMapRiverCourse();
  return cobraTacticalMapModel({
    sites,
    river: tacticalMapRiver,
    units: war.units ?? [],
    tickets: war.tickets,
    combatLive: war.combat_live,
    timeLimitSeconds: war.time_limit_s,
    timeRemainingSeconds: war.time_remaining_s,
    outcome: war.outcome,
    missionAct: authorityState?.mission_act,
    fob: war.fob,
    // Sim frame: x is east, z is north, yaw is the compass heading (0 = north), which is exactly
    // the north-up chart convention — no flip, no offset.
    player: {
      eastM: vehiclePose.x_m,
      northM: vehiclePose.z_m,
      headingRad: vehiclePose.yaw_rad,
    },
    bounds: tacticalMapBounds,
    widthPx,
    heightPx,
    showUnits,
  });
}

/** Per-frame chart paint. The open full map replaces the minimap rather than stacking on it. */
function drawTacticalMaps(timeMs) {
  if (parkedCamera) return;
  const nowSeconds = timeMs / 1_000;
  // The objective rides on the chart because the prose card is play-hidden by Build 302
  // (mission cues live on the instrument). Without this the conquest orders reach nobody who
  // is actually flying — which is the exact complaint this whole change answers.
  // The pose is not optional garnish: without it cobraObjectiveCopy falls back to snapshot
  // order rather than range, so the caption can order the pilot to the FAR garrison while a
  // nearer one is the actual job. In play this caption is the only order the pilot ever sees.
  const objectiveCaption = cobraObjectiveCopy(authorityState?.ground_war, {
    selectedTargetId: targetSelect?.value || authorityState?.gunner?.selected_target_id || "",
    playerHasInteracted,
    player: { eastM: vehiclePose.x_m, northM: vehiclePose.z_m },
    actOverlay: emberActObjectiveOverlay(authorityState?.mission_act, {
      remainingM: emberActRemainingM(authorityState, vehiclePose),
      speedKts: Number(vehiclePose.ground_speed_mps ?? authorityState?.vehicle?.ground_speed_mps) * 1.943844,
      sinkFpm: Math.max(0, -Number(authorityState?.vehicle?.vertical_speed_mps ?? 0) * 196.850394),
    }),
    turnaround: authorityState?.turnaround,
  });
  const caption = presentCaption(objectiveCaption, playerSettings.toyMode !== false);
  if (tacticalMapOpen) {
    const box = sizeMapCanvas(tacticalMapCanvas, tacticalMapCtx);
    const headerPx = COBRA_MAP_CAPTION_PX.full;
    const model = box && tacticalMapModelFor(box.width, box.height - headerPx, true);
    if (model) {
      drawCobraTacticalMap(tacticalMapCtx, model, {
        full: true, nowSeconds, caption, headerPx,
        backdrop: tacticalMapBackdrop,
        metresPerPixel: tacticalMapMetresPerPixel(model.widthPx),
      });
    }
    return;
  }
  const box = sizeMapCanvas(minimapCanvas, minimapCtx);
  const headerPx = COBRA_MAP_CAPTION_PX.mini;
  // Units stay off the minimap: at 200 px the whole valley is ~30 px per kilometre and a dozen
  // infantry markers would bury the four points the player is actually flying between.
  const model = box && tacticalMapModelFor(box.width, box.height - headerPx, false);
  if (model) {
    drawCobraTacticalMap(minimapCtx, model, {
      full: false, nowSeconds, caption, headerPx,
      backdrop: tacticalMapBackdrop,
      metresPerPixel: tacticalMapMetresPerPixel(model.widthPx),
    });
  }
}

/**
 * M opens and closes the full map. It does NOT pause the sim — the fight continues while the
 * player reads the chart, which is the whole tension of pulling it up.
 */
function setTacticalMapOpen(open) {
  if (!tacticalMapCanvas) return;
  tacticalMapOpen = Boolean(open);
  tacticalMapCanvas.hidden = !tacticalMapOpen;
  document.body.dataset.map = tacticalMapOpen ? "open" : "closed";
  if (tacticalMapOpen) sizeMapCanvas(tacticalMapCanvas, tacticalMapCtx);
}

function routeById(routeId) {
  return plan?.routeLanes.find((candidate) => candidate.id === routeId) ?? plan?.routeLanes[0];
}

function groundAt(eastM, northM) {
  return sampleCobraCanyonTerrain(plan, eastM, northM);
}

function cameraAglM() {
  return camera.position.y - groundAt(camera.position.x, -camera.position.z);
}

function updateRouteCard() {
  const details = ROUTE_NOTES[activeRoute.id] ?? { kind: "AUTHORED ROUTE", note: activeRoute.flightVerb };
  routeKind.textContent = details.kind;
  routeName.textContent = activeRoute.displayName;
  routeNote.textContent = details.note;
  activeSetPieces = (plan.setPieceCells ?? []).filter((setPiece) => setPiece.routeId === activeRoute.id);
  setPieceMetric.textContent = `${activeSetPieces.length}/${plan.setPieceCells?.length ?? 0}`;
  updateRouteProgress();
}

function formatRouteDistance(distanceM) {
  return formatAviationRange(distanceM, { style: "nav" });
}

function updateRouteProgress() {
  if (!routeSampler) return;
  const totalLengthM = routeSampler.lengthM;
  const authorityRemainingM = authorityState?.route_guidance?.remaining_m;
  const clampedDistanceM = authorityRemainingM == null
    ? THREE.MathUtils.clamp(routeDistanceM, 0, totalLengthM)
    : THREE.MathUtils.clamp(totalLengthM - authorityRemainingM, 0, totalLengthM);
  const authorityComplete = authorityState?.status === "route-complete";
  routeProgress.style.transform = `scaleX(${authorityComplete || routeComplete
    ? 1
    : clampedDistanceM / totalLengthM})`;
  if (authorityComplete || routeComplete) {
    routeFeature.textContent = "ROUTE COMPLETE · RESTART OR SELECT ANOTHER RUN";
    return;
  }
  if (tourInput.checked && routeTour.active) {
    const offsetFt = Math.abs(routeTour.lateralOffsetM) * 3.28084;
    const lateral = offsetFt >= 2
      ? ` · ${Math.round(offsetFt)} FT ${routeTour.lateralOffsetM > 0 ? "RIGHT" : "LEFT"}`
      : "";
    const aglFt = formatAviationAgl(tourCommandedAglM);
    routeFeature.textContent = `${routeTour.cue} · ${aglFt ?? "—"} FT AGL${lateral}`;
    return;
  }
  if (!activeSetPieces.length) {
    routeFeature.textContent = "Authored route inspection";
    return;
  }
  let nextSetPiece = null;
  let remainingM = 0;
  for (const candidate of activeSetPieces) {
    if (candidate.distanceAlongRouteM + 1 < clampedDistanceM) continue;
    nextSetPiece = candidate;
    remainingM = candidate.distanceAlongRouteM - clampedDistanceM;
    break;
  }
  if (!nextSetPiece) {
    routeFeature.textContent = `ROUTE EXIT · ${formatRouteDistance(totalLengthM - clampedDistanceM)}`;
    return;
  }
  const phase = remainingM <= 220 ? "NOW" : "NEXT";
  routeFeature.textContent = `${phase} · ${nextSetPiece.displayName} · ${formatRouteDistance(remainingM)}`;
}

function placeCameraOnRoute() {
  routeSampler.sample(routeDistanceM, routePoint);
  routeSampler.sample(routeDistanceM + ROUTE_CAMERA_LOOKAHEAD_M, lookPoint);
  const totalLengthM = routeSampler.lengthM;
  sampleCobraCanyonTour(activeRoute.id, routeDistanceM, totalLengthM, routeTour);
  sampleCobraCanyonTour(
    activeRoute.id,
    routeDistanceM + ROUTE_CAMERA_LOOKAHEAD_M,
    totalLengthM,
    lookTour,
  );
  const routeLateralM = tourInput.checked ? routeTour.lateralOffsetM : 0;
  const lookLateralM = tourInput.checked ? lookTour.lateralOffsetM : 0;
  const routeEastM = routePoint.eastM + routePoint.tangentNorth * routeLateralM;
  const routeNorthM = routePoint.northM - routePoint.tangentEast * routeLateralM;
  const lookEastM = lookPoint.eastM + lookPoint.tangentNorth * lookLateralM;
  const lookNorthM = lookPoint.northM - lookPoint.tangentEast * lookLateralM;
  const manualAglM = Number(heightInput.value);
  const routeAglM = tourInput.checked ? routeTour.commandedAglM : manualAglM;
  const lookAglM = tourInput.checked ? lookTour.commandedAglM : manualAglM;
  const groundM = groundAt(routeEastM, routeNorthM);
  const lookGroundM = groundAt(lookEastM, lookNorthM);
  const horizontalLookaheadM = Math.hypot(lookEastM - routeEastM, lookNorthM - routeNorthM);
  const lookDownM = Math.min(lookAglM * 0.38, horizontalLookaheadM * 0.06);
  tourCommandedAglM = routeAglM;
  camera.position.set(routeEastM, groundM + routeAglM, -routeNorthM);
  lookTarget.set(lookEastM, lookGroundM + lookAglM - lookDownM, -lookNorthM);
  camera.lookAt(lookTarget);
  camera.rotation.z = tourInput.checked
    ? THREE.MathUtils.clamp(-routeTour.lateralSlopePerM * 1.7, -0.14, 0.14)
    : 0;
  yaw = camera.rotation.y;
  pitch = camera.rotation.x;
}

function lockPlayRoute() {
  if (!PLAY_MODE || !routeSelect) return;
  routeSelect.selectedIndex = 0;
}

function restartRoute() {
  if (!plan) return;
  if (freeFlight && !missionBriefOpen && (missionTerminal || pilotLogbook.pending)) {
    pilotLogbook.finish({ outcome: "Restarted", durationSeconds: authorityState?.practice?.elapsed_s });
    pilotLogbook.begin({ activity: "Cobra free flight" });
  }
  formationRadioPresenter.reset();
  formationRadio = null;
  setMissionPaused(false, { focus: false });
  missionBriefOpen = false;
  if (missionBrief) missionBrief.hidden = true;
  document.body.dataset.brief = "false";
  setCobraMissionBackgroundInert(false);
  if (PLAY_MODE) setPlayCursorHidden(true);
  lockPlayRoute();
  const requireNeutralEdge = PLAY_MODE && authorityState !== null;
  sortieReadiness.reset(!PLAY_MODE || BATTLE_REVIEW_MODE, {
    requireNeutral: BATTLE_REVIEW_MODE ? false : requireNeutralEdge,
  });
  missionTerminal = false;
  document.body.dataset.terminal = "false";
  padlockActive = false;
  padlockMaskedSinceMs = null;
  if (debrief) debrief.hidden = true;
  activeRoute = routeById(routeSelect.value);
  if (freeFlight) bridge.StartFreeFlight(routeSelect.selectedIndex);
  else bridge?.StartRoute(
    routeSelect.selectedIndex,
    !PLAY_MODE || BATTLE_REVIEW_MODE,
    BATTLE_REVIEW_MODE,
  );
  authorityState = bridge ? JSON.parse(bridge.GetState()) : null;
  lastTurnaroundPhase = authorityState?.turnaround?.phase ?? null;
  pilotControls = PLAY_MODE && !BATTLE_REVIEW_MODE
    ? createCobraPilotControlState(authorityState?.initial_collective ?? 0)
    : createCobraPilotControlState(bridge?.GetHoverCollective() ?? 0.5);
  // Synchronise the spawn setting once. No trim or attitude feedback during flight.
  keys.clear();
  gamepadCombatPrevious = null;
  fineControl = false;
  if (minimapCanvas) minimapCanvas.hidden = freeFlight;
  if (groundWarPresentation) groundWarPresentation.group.visible = !freeFlight;
  if (emberGuidancePath) emberGuidancePath.object3d.visible = !freeFlight;
  if (formationLead) formationLead.group.visible = !freeFlight;
  if (goldenPath) goldenPath.group.visible = !freeFlight;
  bridge?.SetControls(
    pilotControls.collective,
    pilotControls.forwardCyclic,
    pilotControls.rightCyclic,
    pilotControls.yaw,
  );
  bridge?.SetTurnaroundAction(false);
  // A restart is a fresh mission, so the chart's enclosing square is recomputed once, here.
  tacticalMapBounds = null;
  tacticalMapBackdrop = null;
  tacticalMapRiver = null;
  routeSampler = createCobraCanyonRouteSampler(activeRoute);
  routeDistanceM = ROUTE_ENTRY_OFFSETS_M[activeRoute.id] ?? 0;
  routeComplete = false;
  // A restart is a fresh ramp: last mission's wrecks must not survive into it. The pool sync
  // prunes by live slot id, but it returns early on any frame without a pool, so a stale
  // wreck could otherwise linger in the scene.
  for (const [, parked] of parkedPresences) scene.remove(parked.group);
  parkedPresences.clear();
  lastAirframeSwaps = 0;
  // Ready does not advance or poll authority. Populate the ramp immediately from StartRoute's
  // direct snapshot so the two parked spares are present before the player's first input.
  syncParkedAirframes();
  placeCameraOnRoute();
  updateRouteCard();
  lastTargetKey = null;
  refreshGroundTargets();
  groundWarPresentation?.sync(
    authorityState?.ground_war ?? null,
    targetSelect.value || null,
    authorityState?.battle_damage ?? null,
  );
  // Restart must clear the terminal banner, otherwise "MISSION VEHICLE AUTHORITY LOST"
  // and data-error stay stale above a live sortie.
  if (bridge) {
    setStatus(PLAY_MODE
      ? (freeFlight ? "FREE FLIGHT · AH-1G ONLINE" : "HOLD THE BRIDGE · AH-1G ONLINE")
      : "AH-1G AUTHORITY ONLINE · LAB", "ready");
  }
  canvas?.focus?.({ preventScroll: true });
}

function ensureAh1gPresence() {
  if (ah1gPresence) return ah1gPresence;
  ah1gPresence = createAh1gPresence(THREE);
  scene.add(ah1gPresence.group);
  return ah1gPresence;
}

// The ramp: every non-flying airframe in the pool renders as a parked presence at its
// slot pose. A crippled bird lists visibly on its bent gear; a destroyed one lists harder.
const parkedPresences = new Map();
let lastAirframeSwaps = 0;
function syncParkedAirframes() {
  const swaps = authorityState?.airframe_swaps ?? 0;
  if (swaps > lastAirframeSwaps && bridge) {
    const turnaroundActive = cobraTurnaroundIsActive(authorityState?.turnaround);
    if (PLAY_MODE && !BATTLE_REVIEW_MODE && !turnaroundActive) {
      // A turnaround spare must keep authority advancing so its real turbine/rotor state can
      // start. Ordinary/non-turnaround generation changes retain the old neutral Ready defence.
      sortieReadiness.reset(false, { requireNeutral: true });
    }
    if (PLAY_MODE && !BATTLE_REVIEW_MODE) {
      pilotControls = createCobraGroundedPilotControlState();
    } else {
      // The lab intentionally remains a continuously-running visualization. Its explicit command
      // is the provider's calculated hover trim, not play's cold-ramp doctrine or a guessed 0.5.
      pilotControls = createCobraPilotControlState(bridge.GetHoverCollective());
    }
    // Never mark a generation consumed unless authority accepted that exact acknowledgement.
    // A mismatch leaves lastAirframeSwaps unchanged so the next fresh snapshot retries while the
    // bridge continues holding the spare cold.
    if (!bridge.AcknowledgeAirframeSwap(swaps)) return;
    bridge.SetControls(pilotControls.collective, 0, 0, 0);
    setStatus(turnaroundActive
      ? "SPARE COLD · RELEASE E, THEN HOLD E TO START"
      : "BIRD SWAP · SPARE'S YOURS — THE BENT ONE STAYS ON THE RAMP", "ready");
  }
  lastAirframeSwaps = swaps;
  const pool = authorityState?.airframe_pool;
  if (!Array.isArray(pool)) return;
  const liveIds = new Set();
  for (const slot of pool) {
    if (!slot || slot.state === "player-flying") continue;
    liveIds.add(slot.id);
    let presence = parkedPresences.get(slot.id);
    if (!presence) {
      presence = createParkedCobra(THREE);
      scene.add(presence.group);
      parkedPresences.set(slot.id, presence);
    }
    const listRad = slot.state === "crippled" ? 0.26 : slot.state === "destroyed" ? 0.6 : 0;
    placeParkedCobra(presence, slot, listRad);
  }
  for (const [id, presence] of parkedPresences) {
    if (liveIds.has(id)) continue;
    scene.remove(presence.group);
    parkedPresences.delete(id);
  }
}

function rebuildPresentation() {
  if (!world) return;
  skyMaterial.uniforms.proceduralCloudsEnabled.value = qualitySelect.value === "mobile" ? 0 : 1;
  presentation?.dispose();
  groundWarPresentation?.dispose();
  emberGuidancePath?.dispose();
  plan = planCobraCanyonWorld(world, { qualityTier: qualitySelect.value });
  // The world file's per-tier `maxShadowCasters` is the authority on whether this tier can afford
  // the pass at all (mobile budgets 0); the renderer gate follows the same tier selection.
  applyShadowQuality();
  presentation = createCobraCanyonPresentation(THREE, plan, {
    qualityTier: qualitySelect.value,
    foliageTextures,
    surfaceTextures,
    roleGeometries,
  });
  groundWarPresentation = createCobraGroundWarPresentation(THREE, {
    toyMode: () => playerSettings.toyMode !== false,
  });
  emberGuidancePath = createGuidancePath(THREE, {
    maxGates: 16,
    // Airborne soft volumes (owner 2026-08-10): look-through haze you fly through —
    // warm enough to find after lift-off, never a gorge-spanning diamond.
    gateOpacity: 0.22,
    activeOpacity: 0.42,
    activeColor: 0xffe8b8,
    maxVisualHalfM: 28,
  });
  scene.add(presentation.group);
  applyCanyonLight();
  scene.add(groundWarPresentation.group);
  scene.add(emberGuidancePath.object3d);
  // The golden path is quality-tier independent (one 160-triangle ribbon), so it survives a canyon
  // rebuild instead of being torn down and re-added with it.
  if (!goldenPath) scene.add((goldenPath = createCobraGoldenPath(THREE)).group);
  if (!formationLead) scene.add((formationLead = createCobraFormationLead(THREE)).group);
  // Presence is ownship, not canyon scenery — recreate after canyon rebuild so it stays on top.
  if (ah1gPresence) {
    scene.remove(ah1gPresence.group);
    ah1gPresence.dispose();
    ah1gPresence = null;
  }
  ensureAh1gPresence();
  restartRoute();
  resize();
  frameSamples.fill(0);
  frameSampleCursor = 0;
  frameSampleSize = 0;
  frameCounter = 0;
  frameP95Ms = 0;
  frameP99Ms = 0;
  lastTimeMs = performance.now();
  setStatus(`${plan.counts.landmarks} landmarks · ground war online`, "ready");
}

function refreshGroundTargets() {
  const war = authorityState?.ground_war;
  const units = war?.units ?? [];
  const vehicle = authorityState?.vehicle;
  const player = {
    eastM: Number(vehicle?.x_m),
    northM: Number(vehicle?.z_m),
  };
  const objectiveSiteId = cobraObjectiveSiteId({ sites: war?.sites, units, player });
  // Rebuild only when the living set changes: per-frame DOM churn reset focus and the
  // ever-shuffling order made Tab cycling unpredictable.
  const aliveKey = `${objectiveSiteId ?? "none"}|${units
    .filter((unit) => unit.alive)
    .map((unit) => unit.id)
    .sort()
    .join("|")}`;
  if (aliveKey === lastTargetKey) return;
  lastTargetKey = aliveKey;
  hostileTargetIds = cobraPrioritizedHostileTargetIds({
    sites: war?.sites,
    units,
    player,
  });
  const previous = targetSelect.value;
  targetSelect.replaceChildren();
  const none = document.createElement("option");
  none.value = "";
  none.textContent = "No target";
  targetSelect.append(none);
  for (const unit of units.filter((candidate) => candidate.alive)) {
    const option = document.createElement("option");
    option.value = unit.id;
    option.textContent = `${unit.faction === "friendly" ? "FRI" : "HOS"} · ${unit.role} · ${unit.id.slice(-7)}`;
    targetSelect.append(option);
  }
  if (previous && [...targetSelect.options].some((option) => option.value === previous)) {
    targetSelect.value = previous;
    hostileTargetIndex = hostileTargetIds.indexOf(previous);
  } else if (hostileTargetIds.length && playerHasInteracted) {
    // Auto-reselect keeps continuity after a kill, but never before the pilot's first input —
    // a cold-boot auto-selection dragged the camera toward a hostile on spawn.
    hostileTargetIndex = 0;
    targetSelect.value = hostileTargetIds[0];
    bridge?.SetGunnerTarget(targetSelect.value);
    // If the old locked unit died, this continuity mark is only a Tab-style gunner selection.
    // Never swing the eye to its replacement without a fresh V/authority LOS acquisition.
    padlockActive = false;
    padlockMaskedSinceMs = null;
  } else {
    hostileTargetIndex = -1;
    padlockActive = false;
    padlockMaskedSinceMs = null;
  }
}

function applyGunnerTarget(targetId) {
  if (!targetSelect) return;
  targetSelect.value = targetId || "";
  hostileTargetIndex = targetId ? hostileTargetIds.indexOf(targetId) : -1;
  bridge?.SetGunnerTarget(targetId || null);
  groundWarPresentation?.sync(
    authorityState?.ground_war ?? null,
    targetId || null,
    authorityState?.battle_damage ?? null,
  );
}

function cycleHostileTarget() {
  const nextId = nextHostileTargetId(hostileTargetIds, targetSelect?.value || null);
  if (!nextId) return;
  // Tab may select a masked mark for the gunner to report, but a visual lock cannot silently
  // jump to it. The pilot must press V, which goes through authority LOS below.
  padlockActive = false;
  padlockMaskedSinceMs = null;
  applyGunnerTarget(nextId);
}

function togglePadlock() {
  if (padlockActive) {
    padlockActive = false;
    padlockMaskedSinceMs = null;
    return;
  }
  const acquiredTargetId = acquireAuthorityVisualLockTarget({
    selectedTargetId: targetSelect?.value || null,
    hostileTargetIds,
    // One synchronous authority call both checks living-hostile + terrain/obstacle LOS and
    // assigns this exact ID to the AI gunner. No renderer raycast and no select-then-mask frame.
    tryAcquire: (targetId) => bridge?.TrySetVisualLockTarget(targetId) === true,
  });
  if (!acquiredTargetId) return;
  applyGunnerTarget(acquiredTargetId);
  padlockActive = true;
  padlockMaskedSinceMs = null;
}

function updateTour(deltaSeconds) {
  if (parkedCamera || routeComplete) return;
  const routeEndM = Math.max(0, routeSampler.lengthM - ROUTE_END_LOOKAHEAD_M);
  routeDistanceM = Math.min(
    routeEndM,
    routeDistanceM + Number(speedInput.value) * deltaSeconds,
  );
  routeComplete = routeDistanceM >= routeEndM;
  placeCameraOnRoute();
}

function updateManual(deltaSeconds) {
  // Cobra pause is a browser-owned lifecycle hold: without an Advance call, deterministic
  // authority time cannot move. Keep rendering the frozen sight picture but admit no controls.
  if (missionBriefOpen || missionPaused || onboarding?.isOpen() === true) return;
  // The proof gate advances real authority explicitly in fixed 0.05 s steps, then holds the exact
  // rendered frame. This QA-only latch prevents a slow software renderer from tying mission time
  // to wall-clock RAF throughput; ordinary play still uses the production 0.1 s spiral brake.
  if (BATTLE_REVIEW_MODE && battleProofHold) return;
  // Visual-review park owns the camera: keep the sim alive, but do not overwrite the eye
  // with the vehicle pose (that is what made overnight stills look like Camp Ember everywhere).
  if (parkedCamera) {
    if (bridge && !missionTerminal) {
      bridge.SetTurnaroundAction(false);
      const simStartedAtMs = performance.now();
      if (sortieReadiness.advance(deltaSeconds, (step) => bridge.Advance(step))) {
        recordPhase("sim", simStartedAtMs);
        sampleAuthorityState(lastTimeMs);
      }
    }
    return;
  }
  presenceDeltaSeconds = deltaSeconds;
  if (!bridge) {
    // Vestigial freelook: pre-authority camera control only.
    const lookRate = 1.12;
    if (keys.has("ArrowLeft")) yaw += lookRate * deltaSeconds;
    if (keys.has("ArrowRight")) yaw -= lookRate * deltaSeconds;
    if (keys.has("ArrowUp")) pitch += lookRate * deltaSeconds;
    if (keys.has("ArrowDown")) pitch -= lookRate * deltaSeconds;
    pitch = THREE.MathUtils.clamp(pitch, -1.18, 0.72);
    camera.rotation.set(pitch, yaw, 0);

    forward.set(Math.sin(yaw), 0, -Math.cos(yaw));
    right.set(Math.cos(yaw), 0, Math.sin(yaw));
    movement.set(0, 0, 0);
    if (keys.has("KeyW")) movement.add(forward);
    if (keys.has("KeyS")) movement.sub(forward);
    if (keys.has("KeyD")) movement.add(right);
    if (keys.has("KeyA")) movement.sub(right);
    // F is reserved for gunner engagement consent (AH-1G crew contract).
    if (keys.has("KeyR")) movement.y += 1;
    if (keys.has("KeyC")) movement.y -= 1;
    if (movement.lengthSq() > 0) {
      const boost = keys.has("ShiftLeft") || keys.has("ShiftRight") ? 2.8 : 1;
      movement.normalize().multiplyScalar(Number(speedInput.value) * boost * deltaSeconds);
      camera.position.add(movement);
    }
  }
  if (bridge) {
    const gamepad = flightPad;
    fineControl = keys.has("ShiftLeft") || keys.has("ShiftRight") || buttonDown(gamepad, 10);
    const keyboardIntent = cobraKeyboardControlIntent(keys, cobraControlProfile);
    const analogAxes = cobraGamepadControlAxes(gamepad);
    const combatState = cobraGamepadCombatState(gamepad, gamepadCombatPrevious);
    gamepadCombatPrevious = combatState;
    // A connected controller can continue reporting held buttons after the page loses focus.
    // Authority procedure holds count only while this cockpit owns focus, matching keyboard input.
    const turnaroundActionHeld = windowFocused
      && cobraTurnaroundActionHeld({ activeCodes: keys, gamepad });
    const turnaroundActive = cobraTurnaroundIsActive(authorityState?.turnaround);
    const turnaroundLocksControls = cobraTurnaroundLocksFlightControls(
      authorityState?.turnaround,
    );
    const deliberateInput = hasDeliberateCobraCockpitInput({
      keyboardIntent,
      analogAxes,
      turnaroundAction: turnaroundActive && turnaroundActionHeld,
    });
    if (windowFocused
      && sortieReadiness.observeInput(deliberateInput)
      && deliberateInput) {
      onboarding?.dismiss();
    }
    // A held input rejected by the restart edge gate must not silently preload collective/cyclic
    // while authority is paused. The first accepted edge flips Ready above, then reaches this
    // ordinary integrator on the same frame unchanged.
    if (sortieReadiness.ready && !turnaroundLocksControls) {
      // Authentic controls own only the pilot's physical inputs. Aircraft attitude never feeds
      // back through this browser seam as an unlabeled hold or recovery command.
      pilotControls = advanceCobraPilotControls(pilotControls, {
        keyboardIntent,
        analogAxes,
        fine: fineControl,
        deltaSeconds,
        focused: windowFocused,
      });
    } else if (turnaroundLocksControls) {
      // Authority also substitutes a zero command. Mirroring it here keeps the visible/published
      // lever honest and prevents held W from accumulating behind the lock.
      pilotControls = createCobraGroundedPilotControlState();
    }
    if (!missionTerminal) {
      // Cyclic goes through the expo curve on its way to the flight model; the control state
      // itself stays the raw stick position for the readouts and the slew maths.
      bridge.SetControls(
        pilotControls.collective,
        cobraCyclicCommand(pilotControls.forwardCyclic),
        cobraCyclicCommand(pilotControls.rightCyclic),
        pilotControls.yaw,
      );
      bridge.SetTurnaroundAction(turnaroundActionHeld);
      if (!freeFlight && windowFocused && combatState.cycleTargetPressed
        && sortieReadiness.observeInput(true)) {
        playerHasInteracted = true;
        onboarding?.dismiss();
        if (tourInput) tourInput.checked = false;
        cycleHostileTarget();
      }
      bridge.SetGunnerTarget(targetSelect.value || null);
      bridge.SetEngagementConsent(!turnaroundLocksControls
        && !freeFlight && windowFocused
        && (keys.has(cobraControlProfile.fire.code) || combatState.fire));
      // Rendering stays live at Ready, but authority time starts only after deliberate input.
      const simStartedAtMs = performance.now();
      if (sortieReadiness.advance(deltaSeconds, (step) => bridge.Advance(step))) {
        recordPhase("sim", simStartedAtMs);
        sampleAuthorityState(lastTimeMs);
      }
    }
    syncAuthorityCamera();
  }
  const bounds = plan.boundsLocalM;
  camera.position.x = THREE.MathUtils.clamp(
    camera.position.x,
    bounds.minimumEastM,
    bounds.maximumEastM,
  );
  camera.position.z = THREE.MathUtils.clamp(
    camera.position.z,
    -bounds.maximumNorthM,
    -bounds.minimumNorthM,
  );
  // Authority eye sits inside the airframe — do not yank it to a 4 m AGL freelook floor.
  if (!bridge) {
    camera.position.y = Math.max(camera.position.y, groundAt(camera.position.x, -camera.position.z) + 4);
  }
}

function syncAuthorityCamera() {
  const vehicle = readVehiclePose();
  if (!vehicle) return;
  const presence = ensureAh1gPresence();
  updateAh1gPresence(presence, vehicle, presenceDeltaSeconds);
  eyeWorldFromVehicle(THREE, vehicle, camera.position);
  // 0.30, not 0.12. Depth precision goes as z²/(near·2²⁴), so the cockpit's old near plane cost
  // 2.5× the resolution of the parked review camera's 0.5 — which is why review stills always
  // understated the Camp Ember shimmer that play showed. The nearest cockpit geometry to the
  // rear-seat eye is the canopy glass at ~0.38 m, so 0.30 clears it with margin while 0.5 would
  // clip it.
  if (camera.near !== 0.3) {
    camera.near = 0.3;
    camera.updateProjectionMatrix();
  }

  const lookDistanceM = 140;
  const bodyYaw = Number(vehicle.yaw_rad) || 0;
  const bodyPitch = Number(vehicle.pitch_rad) || 0;
  // Forward view is exactly body-aligned: body-forward projects to the camera principal point,
  // so the waterline is an honest optical-centre reference. Padlock alone may take the eye off
  // axis — F-22 contract: forward is nose-forward, V is the view toggle.
  const bodyLookOffset = lookOffsetFromAngles(bodyYaw, bodyPitch, lookDistanceM);
  const forwardLook = {
    x: camera.position.x + bodyLookOffset.x,
    y: camera.position.y + bodyLookOffset.y,
    z: camera.position.z + bodyLookOffset.z,
  };

  const selectedId = targetSelect?.value || authorityState?.gunner?.selected_target_id;
  const units = authorityState?.ground_war?.units ?? [];
  const selected = selectedId ? units.find((unit) => unit.id === selectedId && unit.alive) : null;
  if (padlockActive && !selected) {
    padlockActive = false;
    padlockMaskedSinceMs = null;
  }

  const lookAt = resolveAuthorityLookAtPoint({
    padlockActive,
    selectedUnit: selected,
    forwardLook,
  });
  lookTarget.set(lookAt.x, lookAt.y, lookAt.z);

  camera.lookAt(lookTarget);
  // Negated: three.js rolls the camera counter-clockwise for a positive rotation.z (right-hand
  // rule about +Z, which points back out of the screen), so feeding a right bank straight in
  // tilted the horizon the wrong way and a left cyclic input read as a roll to the right.
  // Padlock still inherits body roll so the horizon stays aircraft-honest while the eye tracks.
  camera.rotation.z = -(Number(vehicle.roll_rad) || 0);

  // A helicopter spends its useful work below fixed-wing speeds. Open the peripheral picture in
  // the hover and close it gradually through translational flight; the principal point never
  // moves, so the waterline and nose-forward sight line remain honest at the centre of the glass.
  // Ordinary perspective supplies the restrained edge expansion without a fisheye/post warp.
  const targetLens = lowSpeedLensTarget(
    Number(authorityState?.vehicle?.ground_speed_mps),
    COBRA_LOW_SPEED_LENS,
  );
  cobraLowSpeedLens = advanceLowSpeedLens(
    cobraLowSpeedLens,
    targetLens,
    presenceDeltaSeconds,
    COBRA_LOW_SPEED_LENS,
  );
  if (Math.abs(camera.fov - cobraLowSpeedLens.fovDeg) > 0.001) {
    camera.fov = cobraLowSpeedLens.fovDeg;
    camera.updateProjectionMatrix();
  }
}

function recordFrameDuration(durationMs) {
  lastRawFrameMs = durationMs;
  frameSamples[frameSampleCursor] = durationMs;
  frameSampleCursor = (frameSampleCursor + 1) % FRAME_SAMPLE_COUNT;
  frameSampleSize = Math.min(FRAME_SAMPLE_COUNT, frameSampleSize + 1);
  frameCounter += 1;
  if (frameCounter % 15 !== 0 || frameSampleSize < 15) return;
  const ordered = Array.from(frameSamples.subarray(0, frameSampleSize)).sort((a, b) => a - b);
  frameP95Ms = ordered[Math.floor((ordered.length - 1) * 0.95)];
  frameP99Ms = ordered[Math.floor((ordered.length - 1) * 0.99)];
}

function ambientBudgetLevel() {
  if (frameP95Ms > 28) return 2;
  if (frameP95Ms > 20) return 1;
  return 0;
}

function setText(node, value) {
  if (node) node.textContent = value;
}

function groundFireDebriefDetail(battleDamage) {
  const bursts = Math.max(0, Number(battleDamage?.bursts_fired) || 0);
  const hits = Math.max(0, Number(battleDamage?.damaging_hits) || 0);
  const systems = [];
  if (battleDamage?.scas_damaged === true) systems.push("SCAS OUT");
  if (battleDamage?.engine_damaged === true) systems.push("ENGINE OUT");
  if (!systems.length && hits === 0 && bursts === 0) return "";
  const facts = [];
  if (systems.length) facts.push(systems.join(" + "));
  if (hits > 0 || bursts > 0) facts.push(`${hits} hits / ${bursts} bursts`);
  return `Ground fire · ${facts.join(" · ")}.`;
}

function setOptionalDebriefFact(node, value, visible) {
  setText(node, value);
  if (node?.parentElement) node.parentElement.hidden = visible !== true;
}

function showMissionDebrief(war, status) {
  if (!debrief || missionTerminal) return;
  missionTerminal = true;
  document.body.dataset.terminal = "true";
  missionBriefOpen = false;
  if (missionBrief) missionBrief.hidden = true;
  document.body.dataset.brief = "false";
  keys.clear();
  pilotControls = releaseCobraPilotControls(pilotControls);
  bridge?.SetControls(pilotControls.collective, 0, 0, 0);
  bridge?.SetTurnaroundAction(false);
  bridge?.SetEngagementConsent(false);
  onboarding?.dismiss();
  setCobraMissionBackgroundInert(true);
  setPlayCursorHidden(false);
  // Every terminal state gets an explicit outcome + cause: the sim halts here, and a frozen
  // HUD with no card reads as a crash of the game rather than of the helicopter.
  let terminalTitle;
  let terminalDetail;
  const contactCause = authorityState?.vehicle?.contact_failure_cause;
  if (status === "obstacle-collision") {
    terminalTitle = "OBSTACLE STRIKE";
    terminalDetail = cobraObstacleStrikeDetail(
      authorityState?.collision_obstacle_id,
      war?.sites,
    );
  } else if (status === "vehicle-authority-lost") {
    // The sim names WHICH envelope violation ended the airframe; fall back to the generic
    // terrain-strike copy only when no specific cause was latched.
    const cause = cobraTerminalCauseCopy(contactCause);
    terminalTitle = cause ? cause.title : "AIRFRAME LOST";
    terminalDetail = cause
      ? cause.detail
      : "Terrain strike — the impact took the rotor and the airframe with it.";
  } else if (status === "terrain-unavailable") {
    terminalTitle = "OFF THE MAP";
    terminalDetail = "You left surveyed terrain; the sortie cannot continue.";
  } else if (cobraMissionStatusCopy(status)) {
    const missionCopy = cobraMissionStatusCopy(status);
    terminalTitle = missionCopy.title;
    terminalDetail = missionCopy.detail;
  } else {
    terminalTitle = "SORTIE ENDED";
    terminalDetail = `Sortie ended: ${status.replaceAll("-", " ")}.`;
  }
  if (freeFlight) {
    const p = authorityState.practice;
    const recovered = status === "practice-landed" && canFinish(authorityState);
    if (recovered) {
      terminalTitle = "LANDING LOGGED";
      terminalDetail = `Pad precision ${padPoints(p.last_pad_m)}/100 · ${p.last_pad_m.toFixed(1)} m from centre`;
    }
    pilotLogbook.finish({ outcome: terminalTitle, recovered, durationSeconds: p.elapsed_s,
      correction: flightRecord(p) });
    setText(debriefKicker, "Free flight");
    setText(debriefTitle, terminalTitle);
    setText(debriefBody, terminalDetail);
    debrief.querySelector(".debrief-facts").hidden = true;
    setText(debriefCorrection.parentElement.querySelector("strong"), "Flight");
    setText(debriefCorrection, flightRecord(p));
    debrief.hidden = false;
    queueMicrotask(() => debriefRestart.focus({ preventScroll: true }));
    return;
  }
  // Ground-war outcome and aircraft recovery are independent axes. The pure model preserves a
  // published valley result when a later RTB crash supplies the terminal cause.
  const presentation = cobraDebriefPresentation({
    war,
    authorityState,
    status,
    terminalTitle,
    terminalDetail,
  });
  const { evidence, title, detail: reason } = presentation;
  pilotLogbook.finish({ outcome: title, correction: cobraNextSortieCorrection({ presentation, status, contactCause }),
    durationSeconds: evidence.battleSeconds, rounds: evidence.roundsExpended,
    kills: evidence.hostileKills, recovered: status === "victory" || status === "defeat" });
  debrief.dataset.outcome = presentation.tone;
  setText(debriefKicker, toyLine(presentation.kicker));
  setText(debriefTitle, toyLine(title));
  const groundFireDetail = groundFireDebriefDetail(authorityState?.battle_damage);
  setText(debriefBody, toyLine([reason, groundFireDetail].filter(Boolean).join(" ")));
  setText(debriefPoints, `${evidence.friendlyPoints} / ${evidence.heldPoints}`);
  setOptionalDebriefFact(debriefKills, String(evidence.hostileKills), evidence.hostileKills > 0);
  setOptionalDebriefFact(
    debriefRounds,
    String(evidence.roundsExpended),
    evidence.roundsExpended > 0,
  );
  setOptionalDebriefFact(
    debriefFriendlyKills,
    String(evidence.friendlyKills),
    evidence.friendlyKills > 0,
  );
  setOptionalDebriefFact(debriefRearms, String(evidence.fobRearms), evidence.fobRearms > 0);
  setOptionalDebriefFact(debriefSwaps, String(evidence.airframeSwaps), evidence.airframeSwaps > 0);
  setOptionalDebriefFact(
    debriefBattleTime,
    `${evidence.battleSeconds.toFixed(0)} s`,
    evidence.battleSeconds > 0,
  );
  setText(debriefCorrection, cobraNextSortieCorrection({ presentation, status, contactCause }));
  debrief.hidden = false;
  queueMicrotask(() => debriefRestart?.focus({ preventScroll: true }));
  setStatus(presentation.statusText, presentation.statusLevel);
}

function updateObjectiveHud(war) {
  if (!war) return;
  // Two tracks, both published truth: points held, then the ticket pools that decide the
  // mission. The old control marker showed a hidden number that no longer settles anything.
  const sites = Array.isArray(war.sites) ? war.sites.filter(Boolean) : [];
  const heldSites = sites.filter((site) => site.owner === "friendly" || site.owner === "hostile");
  const friendlyPoints = heldSites.filter((site) => site.owner === "friendly").length;
  if (balanceFill) {
    balanceFill.style.width = heldSites.length
      ? `${((friendlyPoints / heldSites.length) * 100).toFixed(0)}%`
      : "0%";
  }
  setText(balanceLabel, heldSites.length
    ? `${friendlyPoints} / ${heldSites.length} POINTS`
    : "— POINTS");
  const friendlyTickets = Number(war.tickets?.friendly);
  const hostileTickets = Number(war.tickets?.hostile);
  const hasTickets = Number.isFinite(friendlyTickets) && Number.isFinite(hostileTickets);
  // Both pools share one scale so the two bars are directly comparable.
  const ticketScale = hasTickets ? Math.max(friendlyTickets, hostileTickets, 1) : 1;
  if (holdFill) {
    holdFill.style.width = hasTickets ? `${(friendlyTickets / ticketScale) * 100}%` : "0%";
  }
  if (hostileTicketFill) {
    hostileTicketFill.style.width = hasTickets ? `${(hostileTickets / ticketScale) * 100}%` : "0%";
  }
  setText(holdLabel, hasTickets
    ? `TICKETS ${Math.round(friendlyTickets)} · ${Math.round(hostileTickets)}`
    : "TICKETS — · —");
  // Ammo/FOB/kills/target/gunner/rotor truth moved from the DOM text strip into the
  // canvas HUD (production hud.js); the card keeps objective copy only for lab/metrics.
  const copy = cobraObjectiveCopy(war, {
    selectedTargetId: authorityState?.gunner?.selected_target_id ?? null,
    playerHasInteracted,
    player: { eastM: vehiclePose.x_m, northM: vehiclePose.z_m },
    actOverlay: emberActObjectiveOverlay(authorityState?.mission_act, {
      remainingM: emberActRemainingM(authorityState, vehiclePose),
      speedKts: Number(vehiclePose.ground_speed_mps ?? authorityState?.vehicle?.ground_speed_mps) * 1.943844,
      sinkFpm: Math.max(0, -Number(authorityState?.vehicle?.vertical_speed_mps ?? 0) * 196.850394),
    }),
    turnaround: authorityState?.turnaround,
  });
  if (copy) {
    setText(objectiveLine, toyLine(copy.line));
    setText(objectiveDetail, toyLine(copy.detail));
  }
}

function updateMetrics(aglM) {
  if (frameCounter % 12 !== 0) return;
  const diagnostics = presentation.diagnostics();
  const fps = frameP95Ms > 0 ? Math.round(1_000 / frameP95Ms) : 0;
  setText(frameMetric, frameP95Ms > 0 ? `${fps} fps · p95 ${frameP95Ms.toFixed(1)} ms` : "sampling…");
  setText(drawMetric, `${renderer.info.render.calls} live · ${diagnostics.drawCalls}/${diagnostics.budget.maxDrawCalls} world`);
  setText(instanceMetric, `${diagnostics.instances}/${diagnostics.budget.maxInstances}`);
  setText(hazardMetric, authorityState
    ? `${authorityState.masking.state} · ${authorityState.masking.observers_with_line_of_sight} LOS`
    : `${plan.counts.hazards} authority · ${diagnostics.hazardsVisible ? "visible" : "missing"}`);
  const clearanceM = authorityState?.route_guidance?.current_clearance_m == null
    ? Math.max(0, aglM)
    : authorityState.route_guidance.current_clearance_m;
  const aglFt = formatAviationAgl(clearanceM);
  setText(aglMetric, aglFt === null ? "—" : `${aglFt} ft`);
  setText(powerMetric, authorityState
    ? `${(authorityState.vehicle.hover_power_margin * 100).toFixed(0)}% · ${authorityState.vehicle.power_assessment}`
    : "—");
  setText(gunnerMetric, authorityState
    ? `${authorityState.gunner.state} · ${authorityState.gunner.reason}`
    : "—");
  const war = authorityState?.ground_war;
  if (war) {
    setText(controlMetric, `${war.control >= 0 ? "+" : ""}${war.control.toFixed(2)} · trend ${war.trend.toFixed(3)}`);
    setText(ammoMetric, war.ammo_dry
      ? "DRY · return to FOB"
      : `${war.ammo_remaining}/${war.ammo_capacity}${war.ammo_bingo ? " · BINGO" : ""}`);
    setText(fobMetric, war.over_fob
      ? "ON PAD · rearm"
      : `${formatAviationRange(war.fob_range_m, { style: "nav" })} · ${(war.fob_bearing_rad * 180 / Math.PI + 360) % 360 | 0}°`);
    setText(killsMetric, `${war.debrief.hostile_kills} hos · ${war.debrief.friendly_kills} fri · ${war.debrief.fob_rearms} rearm`);
    updateObjectiveHud(war);
  } else {
    setText(controlMetric, "—");
    setText(ammoMetric, "—");
    setText(fobMetric, "—");
    setText(killsMetric, "—");
  }
  if (authorityState && authorityState.status !== "active") {
    showMissionDebrief(war, authorityState.status);
  }
  updateRouteProgress();
}

function animate(timeMs) {
  animationFrame = requestAnimationFrame(animate);
  const rawDeltaMs = Math.max(0, timeMs - lastTimeMs);
  // Real elapsed time, capped only by the bridge's 0.1 s spiral brake (see the constant above):
  // at 20 fps the sim still runs 1.00x real time.
  const deltaSeconds = Math.min(rawDeltaMs / 1_000, SIM_MAX_FRAME_ADVANCE_SECONDS);
  lastTimeMs = timeMs;
  if (!plan || !presentation) return;

  const frameStartedAtMs = performance.now();
  if (PLAY_MODE && !BATTLE_REVIEW_MODE) {
    const pads = navigator.getGamepads?.() ?? [];
    flightPad = pollCobraPad(pads, timeMs, windowFocused && !document.hidden);
    if (missionTornDown) return;
  }
  if (!missionPaused) {
    if (tourInput.checked) updateTour(deltaSeconds);
    else updateManual(deltaSeconds);
  }
  applyParkedCamera();
  if (chaseView && freeFlight && !tourInput.checked && !parkedCamera && !missionTerminal && !missionBriefOpen && bridge) {
    if (!chase) {
      chase = createChase(THREE);
      scene.add(chase.group);
    }
    chase.update(readVehiclePose(), camera, missionPaused ? 0 : deltaSeconds, groundAt);
  } else chase?.hide();
  const aglM = tourInput.checked && !parkedCamera ? tourCommandedAglM : cameraAglM();
  const presentationStartedAtMs = performance.now();
  // Parked review stills must see the authored canopy, not the FPS shed path. Swiftshader /
  // headless park shots otherwise trip ambientBudgetLevel 2 and judge an empty corridor.
  presentation.update({
    cameraPosition: camera.position,
    cameraAglM: aglM,
    ambientBudgetLevel: parkedCamera ? 0 : ambientBudgetLevel(),
  });
  if (!freeFlight && emberGuidancePath && authorityState) {
    emberGuidancePath.update(emberPathGuidanceState(authorityState));
  }
  // "It is not obvious where I am supposed to fly." The ribbon of sunlit haze answers that through
  // the windscreen; on the tour rails or a parked scenery still there is no pilot to answer.
  if (!freeFlight) goldenPath?.update(cobraGoldenPathState({
    groundWar: authorityState?.ground_war,
    pathGates: authorityState?.path_gates,
    pose: readVehiclePose(),
    groundHeightAt: groundAt,
    nowSeconds: timeMs / 1_000,
    missionAct: authorityState?.mission_act,
    speedKts: Number(authorityState?.vehicle?.ground_speed_mps) * 1.943844,
    sinkFpm: Math.max(0, -Number(authorityState?.vehicle?.vertical_speed_mps ?? 0) * 196.850394),
    suppressed: tourInput.checked || Boolean(parkedCamera),
  }));
  const currentPose = readVehiclePose();
  formationLeadPose = freeFlight ? null : formationLead?.update(
    authorityState,
    currentPose,
    missionBriefOpen || missionPaused || missionTerminal || onboarding?.isOpen() === true
      ? 0 : deltaSeconds,
  ) ?? null;
  formationRadio = freeFlight ? null : formationRadioPresenter.update(
    cobraFormationRadio(authorityState, currentPose),
    timeMs / 1_000,
  );
  recordPhase("presentation", presentationStartedAtMs);
  if (tourInput.checked && bridge && !missionTerminal) {
    // A guided scenery camera has no pilot. Advancing the aircraft here used to relax the
    // collective toward zero and crash an unseen Cobra while reviewers were looking elsewhere,
    // eventually cold-swapping the bird and corrupting every later visual judgment. Freeze the
    // authority snapshot; the route camera and all streamed presentation still update normally.
    const pose = readVehiclePose();
    if (pose) updateAh1gPresence(ensureAh1gPresence(), pose, deltaSeconds);
  }
  // The camera mode is the ONLY input that decides whether the airframe exists: first
  // person renders zero cockpit geometry (Build 264 owner ruling), the tour camera looks
  // AT the ship so the silhouette returns. Parked scenery stills also hide the ship —
  // otherwise the AH-1G hull eats the near-field frame the emptiness gate scores.
  if (ah1gPresence) {
    ah1gPresence.setFirstPerson(!tourInput.checked || !!parkedCamera);
  }
  const renderStartedAtMs = performance.now();
  updateShadowFrame();
  sky.position.copy(camera.position);
  // Freeze weather on pause and on deterministic parked review frames.
  const seconds = parkedCamera ? 0 : (authorityState?.authority_tick ?? 0) / 120;
  skyMaterial.uniforms.sceneSeconds.value = seconds;
  for (const clock of riverClocks) clock.value = seconds;
  if (apron) {
    const practice = authorityState?.practice;
    if (freeFlight && practice && chase?.group.visible) {
      const p = chase.group.position;
      apron.aircraft.set(p.x, p.z, practice.skid_height_m ?? 1000, chase.group.rotation.y * -1);
      const goal = circuitGoal(practice);
      apron.target.set(goal.radius ?? 1, goal.ready ? 1 : Math.min(1, practice.hover_s / goal.target));
    } else {
      apron.aircraft.z = 1000;
      apron.target.x = 0;
    }
  }
  renderer.render(scene, camera);
  recordPhase("render", renderStartedAtMs);
  const hudStartedAtMs = performance.now();
  drawHud(timeMs, deltaSeconds);
  if (!freeFlight) drawTacticalMaps(timeMs);
  recordPhase("hud", hudStartedAtMs);
  recordFrameDuration(rawDeltaMs);
  updateMetrics(aglM);
  onboarding?.advanceNudges(missionBriefOpen || missionPaused || onboarding?.isOpen() === true
    ? {} : onboardingNudgeState(),
    missionBriefOpen || missionPaused || onboarding?.isOpen() === true ? 0 : deltaSeconds);
  recordPhase("total", frameStartedAtMs);
  framePhaseSamples += 1;
}

/**
 * World + shared flight HUD + AH-1G authority instruments, zero cockpit. Tour/preview clears the
 * combiner; a terminal sortie lets the debrief card own the frame.
 */
function drawHud(timeMs, deltaSeconds) {
  const pose = readVehiclePose();
  const firstPerson = Boolean(bridge) && !missionBriefOpen && !tourInput.checked && !missionTerminal
    && !parkedCamera
    && pose && authorityState;
  if (!firstPerson) {
    hudPresentationCtx.save();
    hudPresentationCtx.setTransform(1, 0, 0, 1, 0, 0);
    hudPresentationCtx.clearRect(0, 0, hudCanvas.width, hudCanvas.height);
    hudPresentationCtx.restore();
    updateFlightAudio(hudStateScratch, {
      muted: true,
      triggerHeld: false,
      nowSeconds: timeMs / 1000,
    });
    return;
  }
  cobraHudState(authorityState, pose, hudStateScratch);
  if (chase?.group.visible) {
    hudPresentationCtx.save();
    hudPresentationCtx.setTransform(1, 0, 0, 1, 0, 0);
    hudPresentationCtx.clearRect(0, 0, hudCanvas.width, hudCanvas.height);
    hudPresentationCtx.restore();
    drawHoverReference(hudPresentationCtx, hoverReference(authorityState), hudViewport, fineControl);
    updateFlightAudio(hudStateScratch, {
      muted: missionPaused || onboarding?.isOpen() === true || hud.audioEnabled === false,
      triggerHeld: false, toyMode: playerSettings.toyMode !== false, nowSeconds: timeMs / 1000,
    });
    return;
  }
  const selectedId = targetSelect?.value || authorityState?.gunner?.selected_target_id || "";
  const selectedUnit = selectedId
    ? (authorityState?.ground_war?.units ?? []).find((unit) => unit.id === selectedId && unit.alive)
    : null;
  hud.draw(hudFrameKit.update({
    camera,
    pose,
    state: hudStateScratch,
    dt: deltaSeconds,
    nowSeconds: timeMs / 1000,
    padlockActive,
    padlockTargetId: selectedUnit ? selectedId : "",
    padlockTargetUnit: selectedUnit,
  }));
  const medicCaption = groundWarPresentation?.friendlySplatCaption || "";
  if (medicCaption && medicCaption !== lastToyMedicCaption) cueToySound("siren");
  lastToyMedicCaption = medicCaption;
  drawCobraRotorcraftHud(
    hudPresentationCtx,
    cobraRotorcraftHudModel(authorityState, {
      lead: formationLeadPose,
      radio: medicCaption
        ? { speaker: "MEDIC", text: FRIENDLY_SPLAT_CAPTION }
        : formationRadio,
    }),
    {
      width: hudViewport.width,
      height: hudViewport.height,
      pixelRatio: hudViewport.pixelRatio,
      safeInsets: HUD_SAFE_INSETS,
      projectWorldPoint: projectSimPointToScreen,
      toyMode: playerSettings.toyMode !== false,
    },
  );
  if (freeFlight) drawHoverReference(hudPresentationCtx, hoverReference(authorityState), hudViewport, fineControl);
  // Jet gun reports stay off — Cobra tip fire is not the F-22 M61 voice.
  updateFlightAudio(hudStateScratch, {
    muted: missionBriefOpen || missionPaused || missionTerminal
      || onboarding?.isOpen() === true || hud.audioEnabled === false,
    triggerHeld: false,
    toyMode: playerSettings.toyMode !== false,
    nowSeconds: timeMs / 1000,
  });
}

/**
 * Sim-frame world point -> CSS pixels on the combiner, through the REAL render camera
 * (so the designation bracket and hud.js symbology cannot disagree). Sim Z is north and
 * the render frame flips it, exactly as the ground-war presentation places its units.
 */
function projectSimPointToScreen(xM, yM, zM) {
  projectionScratch.set(Number(xM) || 0, Number(yM) || 0, -(Number(zM) || 0));
  projectionScratch.project(camera);
  const inFrame = projectionScratch.z < 1
    && Math.abs(projectionScratch.x) <= 1 && Math.abs(projectionScratch.y) <= 1;
  return {
    x: (projectionScratch.x * 0.5 + 0.5) * hudViewport.width,
    y: (0.5 - projectionScratch.y * 0.5) * hudViewport.height,
    inFrame,
  };
}

// QA seam, alongside __gunsOnlyCobraAuthority: headless visual review parks the PRODUCTION camera
// at a named world pose so the same shot is comparable across builds. It overrides pose only —
// after the tour/manual update and after presentation.update(), so streaming, ambient shedding,
// budgets, shaders and the sim all still run their production path (one-engine doctrine). Visual
// work on this scene has to be judged from rendered frames, and a reviewer who cannot return to
// the same viewpoint is comparing two different pictures.
let parkedCamera = null;
function applyParkedCamera() {
  if (!parkedCamera) return;
  const groundM = groundAt(parkedCamera.eastM, parkedCamera.northM);
  camera.position.set(parkedCamera.eastM, groundM + parkedCamera.aglM, -parkedCamera.northM);
  camera.rotation.set(parkedCamera.pitchRad, parkedCamera.yawRad, 0);
  if (camera.near !== 0.5 || camera.fov !== parkedCamera.fovDeg) {
    camera.near = 0.5;
    camera.fov = parkedCamera.fovDeg;
    camera.updateProjectionMatrix();
  }
}
window.__gunsOnlyCobraLabCamera = Object.freeze({
  park(eastM, northM, aglM, yawRad, pitchRad = 0, fovDeg = DEFAULT_CAMERA_FOV_DEG) {
    // Review stills are exterior scenery shots — leave first-person / tour rails.
    if (tourInput) tourInput.checked = false;
    // Preserve the selected production quality tier. A proof-camera pose must not rebuild the
    // world, restart mission authority, or turn a balanced-player frame into a desktop-only claim.
    onboarding?.dismiss?.();
    // Strip mission chrome so park stills score the gorge, not the objective card.
    document.querySelector("#play-chrome")?.setAttribute("data-parked", "true");
    document.querySelector("#objective-hud")?.setAttribute("hidden", "");
    // The chart is mission chrome too: a review still must score the gorge, not the map.
    setTacticalMapOpen(false);
    minimapCanvas?.setAttribute("hidden", "");
    parkedCamera = {
      eastM: Number(eastM),
      northM: Number(northM),
      aglM: Number(aglM),
      yawRad: Number(yawRad),
      pitchRad: Number(pitchRad),
      fovDeg: THREE.MathUtils.clamp(
        Number.isFinite(Number(fovDeg)) ? Number(fovDeg) : DEFAULT_CAMERA_FOV_DEG,
        38,
        70,
      ),
    };
    applyParkedCamera();
    camera.updateMatrixWorld(true);
    return parkedCamera;
  },
  release() {
    parkedCamera = null;
    if (camera.fov !== DEFAULT_CAMERA_FOV_DEG) {
      camera.fov = DEFAULT_CAMERA_FOV_DEG;
      camera.updateProjectionMatrix();
    }
    cobraLowSpeedLens = neutralLowSpeedLens(COBRA_LOW_SPEED_LENS);
    document.querySelector("#play-chrome")?.removeAttribute("data-parked");
    document.querySelector("#objective-hud")?.removeAttribute("hidden");
    minimapCanvas?.removeAttribute("hidden");
  },
  // Read-only QA seam: acceptance can prove that the exact authority exchange it records is
  // actually inside the photographed production camera. Returning pixels does not move the eye,
  // alter authority, or create a presentation cue.
  projectSimPointToScreen(xM, yM, zM) {
    return projectSimPointToScreen(xM, yM, zM);
  },
  // Read-only companion to projection: returns only effects which are alive in the production
  // ground-war scene right now. The scenery gate can therefore prove a muzzle flash and the
  // exact moving dash packet it photographs instead of grading an undrawn authority line.
  renderedBattleEvidence(siteId, authorityTick = null, authorityUnitId = null) {
    return groundWarPresentation?.renderedBattleEvidence(
      siteId,
      authorityTick,
      authorityUnitId,
    ) ?? null;
  },
  // Read-only route-registration proof. Acceptance samples only lifecycle counters and shader
  // capabilities; it cannot move, rebuild or recolour the production guidance mesh.
  fixedGuidanceEvidence() {
    const group = goldenPath?.group;
    const material = group?.children?.[0]?.material;
    return {
      visible: group?.visible === true,
      rebuildCount: Number(group?.userData?.rebuildCount) || 0,
      activeMarkerCount: Number(group?.userData?.activeMarkerCount) || 0,
      timeDriven: material?.uniforms?.uFlow !== undefined,
    };
  },
  // Read-only optical proof for the autonomous pilot. This makes the live gate certify the
  // rendered camera projection instead of inferring a wider view from source wiring.
  cockpitLensEvidence() {
    return {
      active: Boolean(bridge) && !tourInput?.checked && !parkedCamera,
      fovDeg: camera.fov,
      opticalCenterX01: cobraLowSpeedLens.opticalCenterX01,
      opticalCenterY01: cobraLowSpeedLens.opticalCenterY01,
      groundSpeedMps: Number(authorityState?.vehicle?.ground_speed_mps),
    };
  },
  restartBattleReview() {
    if (!BATTLE_REVIEW_MODE || !bridge) return { supported: false };
    battleProofHold = true;
    restartRoute();
    sampleAuthorityState(performance.now(), { force: true });
    if (!parkedCamera) {
      syncAuthorityCamera();
      camera.updateMatrixWorld(true);
    }
    return {
      supported: true,
      missionAct: authorityState?.mission_act ?? null,
      elapsedS: authorityState?.ground_war?.debrief?.elapsed_s ?? null,
      status: authorityState?.status ?? null,
    };
  },
  stepBattleReview(seconds = 0.5) {
    if (!BATTLE_REVIEW_MODE || !bridge) return { supported: false };
    battleProofHold = true;
    const requestedSeconds = THREE.MathUtils.clamp(Number(seconds) || 0, 0, 5);
    let remainingSeconds = requestedSeconds;
    let steps = 0;
    while (remainingSeconds > 1e-6 && authorityState?.status === "active") {
      const stepSeconds = Math.min(0.05, remainingSeconds);
      bridge.Advance(stepSeconds);
      remainingSeconds -= stepSeconds;
      steps += 1;
      // Publish every fixed step in proof mode. Ground-war event snapshots are intentionally
      // short-lived; sampling only after a multi-second batch skips real volleys between endpoints
      // and leaves the renderer with nothing honest to photograph.
      sampleAuthorityState(performance.now(), { force: true });
    }
    if (steps === 0) sampleAuthorityState(performance.now(), { force: true });
    if (!parkedCamera) {
      syncAuthorityCamera();
      camera.updateMatrixWorld(true);
    }
    return {
      supported: true,
      steps,
      missionAct: authorityState?.mission_act ?? null,
      elapsedS: authorityState?.ground_war?.debrief?.elapsed_s ?? null,
      status: authorityState?.status ?? null,
      eventCount: authorityState?.ground_war?.events?.length ?? 0,
    };
  },
  renderStats() {
    return {
      frame: frameCounter,
      calls: renderer.info.render.calls,
      triangles: renderer.info.render.triangles,
      points: renderer.info.render.points,
      lines: renderer.info.render.lines,
    };
  },
});

function flightRecord(p) {
  const { medal } = circuitGoal(p);
  const award = medal ? medal + " precision · " : "";
  return award + `${Math.floor(p.elapsed_s / 60)}:${String(Math.floor(p.elapsed_s % 60)).padStart(2, "0")} · Best hover ${p.best_s.toFixed(1)} s · Landings ${p.landings}`
    + (padPoints(p.best_pad_m) === null ? "" : ` · Best pad ${padPoints(p.best_pad_m)}/100`);
}

function cobraPadBack() {
  if (onboarding?.isOpen()) onboarding.dismiss();
  else if (missionBriefOpen || missionTerminal) leaveMissionForMenu();
  else if (tacticalMapOpen) setTacticalMapOpen(false);
  else setMissionPaused(!missionPaused);
}

const pollCobraPad = createFlightMenu({
  root: () => missionBriefOpen ? missionBrief : missionTerminal ? debrief
    : missionPaused ? pauseMenu : onboarding?.isOpen() ? document.querySelector("#controls-onboarding") : null,
  initial: () => missionBriefOpen ? missionBriefStart : missionTerminal ? debriefRestart : pauseResume,
  back: cobraPadBack,
  pause() {
    if (missionBriefOpen) startMissionFromBrief();
    else if (missionTerminal) restartRoute();
    else cobraPadBack();
  },
  lost() { if (sortieReadiness.ready && !missionTerminal) setMissionPaused(true); },
  action(index, pad) {
    if (index === 8) onboarding?.open();
    else if (!freeFlight && index === 12) setTacticalMapOpen(!tacticalMapOpen);
    else if (index === faceIndex(pad.id, "X")) {
      if (freeFlight) toggleChase();
      else togglePadlock();
    }
  },
});

function isManualControl(code) {
  return code === "KeyW" || code === "KeyS" || code === "KeyA" || code === "KeyD"
    || code === "KeyR" || code === "KeyC" || code === "KeyE" || code === "KeyF"
    || code.startsWith("Arrow");
}

function pauseMenuFocusables() {
  return [pauseResume, pauseFinish?.hidden ? null : pauseFinish, document.querySelector("#pause-light"), pauseSound, freeFlight ? null : settingsToyMode, pauseRestart, pauseExit]
    .filter((node) => node && !node.disabled);
}

function debriefFocusables() {
  return [debriefRestart, debriefExit].filter((node) => node && !node.disabled);
}

function missionBriefFocusables() {
  return Array.from(missionBrief?.querySelectorAll("button:not([disabled]):not([hidden]), a[href]:not([hidden])") ?? []);
}

function setCobraMissionBackgroundInert(inert) {
  if (inert === true) {
    for (const node of missionBackground) {
      if (!missionBackgroundInertState.has(node))
        missionBackgroundInertState.set(node, node.inert === true);
      node.inert = true;
    }
    return;
  }
  for (const [node, wasInert] of missionBackgroundInertState) node.inert = wasInert;
  missionBackgroundInertState.clear();
}

function containDialogFocus(event, focusable) {
  if (event.code !== "Tab" || !focusable.length) return;
  event.stopPropagation();
  const first = focusable[0];
  const last = focusable[focusable.length - 1];
  const focusOutside = !focusable.includes(document.activeElement);
  if (event.shiftKey && (focusOutside || document.activeElement === first)) {
    event.preventDefault();
    last.focus({ preventScroll: true });
  } else if (!event.shiftKey && (focusOutside || document.activeElement === last)) {
    event.preventDefault();
    first.focus({ preventScroll: true });
  }
}

function showMissionBrief() {
  if (!PLAY_MODE || !bridge || missionTerminal || !missionBrief) return false;
  missionBriefOpen = true;
  missionBrief.hidden = false;
  if (missionBriefStart) {
    missionBriefStart.disabled = false;
    missionBriefStart.textContent = "Fly";
  }
  document.body.dataset.brief = "true";
  setCobraMissionBackgroundInert(true);
  setPlayCursorHidden(false);
  setStatus("READY · REVIEW FLIGHT BRIEF", "ready");
  queueMicrotask(() => missionBriefStart?.focus({ preventScroll: true }));
  return true;
}

function installFlightGuide() {
  const flightRows = [
    ["Arrows / LS", "Cyclic"],
    ["W S / RT LT", "Collective up and down"],
    ["A D / LB RB", "Pedals"],
    ["Shift / L3", "Hold for fine control"],
    ["Esc / Start", "Pause or resume"],
    ["H / Select", "Controls"],
  ];
  const guide = () => freeFlight ? [
    { label: "Flight", rows: flightRows },
    { label: "Hover", rows: [
      ["V / X", "Chase or pilot view"],
      ["Dot", "Drift · 1 kt inner ring, 2 kt outer"],
      ["Square", "Pad direction · 10 m outer ring"],
      ["Gold ring", "Move pad square inside to land"],
      ["Medals", "Hover + land · 5 s / 5 m, 15 s / 3 m, 30 s / 1 m"],
      ["Hold", "3–30 ft · drift ≤1 kt · ±50 ft/min"],
    ] },
  ] : [
    { label: "Flight", rows: flightRows },
    { label: "Mission", rows: [
      ["M / D-pad ↑", "Map"], ["V / X", "View lock"],
      ["Tab / B", "Select"], ["F / A", "Engage"], ["E / Y", "Turnaround"],
    ] },
  ];
  if (!PLAY_MODE || BATTLE_REVIEW_MODE) return;
  onboarding = createControlsOnboarding({
    modeId: COBRA_ONBOARDING_CONTENT.modeId,
    content: { ...COBRA_ONBOARDING_CONTENT, title: "AH-1G Cobra",
      desktop: guide(), touch: guide() },
    storage: safeLocalStorage(),
    touch: TOUCH_PRESENTATION,
    focusTarget: canvas,
    // Route-owned layers are mutually exclusive. In particular, H must not stack the full
    // controls dialog over the flight brief that already teaches the launch controls.
    canOpen: () => !missionBriefOpen && !missionPaused && !missionTerminal
      && !tacticalMapOpen,
    nudges: [
      { id: "lift", text: "HOLD W — COLLECTIVE UP", when: (s) => s.groundedIdle === true, afterSeconds: 3 },
    ],
  });
  for (const id of ["controls-onboarding-reopen", "controls-onboarding-nudge"]) {
    const node = document.getElementById(id);
    if (node) missionBackground.push(node);
  }
}

function startMissionFromBrief() {
  if (!missionBriefOpen || missionTerminal || !bridge || missionBriefStart?.disabled) return false;
  freeFlight = document.body.dataset.flight === "free";
  if (freeFlight !== authorityState?.free_flight) {
    restartRoute();
    window.__gunsOnlyCobraAuthority = authorityState;
  }
  if (!onboarding) installFlightGuide();
  // Start is the most reliable trusted gesture on this route. Retry the shared Web Audio unlock
  // here even though the capture listener also arms it, so a missed pointerdown cannot yield a
  // silent sortie with no recovery affordance.
  if (hud.audioEnabled) hud.armAudio();
  // The brief now teaches the first-ten-seconds controls. Its explicit Start action therefore
  // acknowledges this mode's lesson without forcing a second modal before the cockpit responds.
  markFirstRunSeen(safeLocalStorage(), COBRA_ONBOARDING_CONTENT.modeId);
  missionBriefOpen = false;
  missionBrief.hidden = true;
  document.body.dataset.brief = "false";
  setCobraMissionBackgroundInert(false);
  sortieReadiness.start();
  pilotLogbook.begin({ activity: freeFlight ? "Cobra free flight" : "Hold the Bridge" });
  lastTimeMs = performance.now();
  setPlayCursorHidden(true);
  canvas?.focus?.({ preventScroll: true });
  setStatus(freeFlight ? "FREE FLIGHT · AH-1G ONLINE" : "HOLD THE BRIDGE · AH-1G ONLINE", "ready");
  return true;
}

function setMissionPaused(paused, { focus = true } = {}) {
  if (missionBriefOpen || missionTerminal) return false;
  const next = paused === true;
  if (missionPaused === next) return false;
  missionPaused = next;
  document.body.dataset.paused = String(next);
  if (pauseMenu) pauseMenu.hidden = !next;
  if (pauseFinish) pauseFinish.hidden = !freeFlight || !canFinish(authorityState);
  if (next && freeFlight) {
    setText(pauseMenu.querySelector(".pause-kicker"), "Free flight");
    setText(pauseMenu.querySelector("#pause-detail"), flightRecord(authorityState.practice));
  }
  setCobraMissionBackgroundInert(next);
  if (next) {
    keys.clear();
    pilotControls = releaseCobraPilotControls(pilotControls);
    bridge?.SetControls(pilotControls.collective, 0, 0, 0);
    padlockActive = false;
    padlockMaskedSinceMs = null;
    bridge?.SetTurnaroundAction(false);
    bridge?.SetEngagementConsent(false);
    setPlayCursorHidden(false);
    if (focus) queueMicrotask(() => pauseResume?.focus({ preventScroll: true }));
  } else {
    // Do not feed the paused wall-clock gap into the first resumed fixed-step frame.
    lastTimeMs = performance.now();
    if (PLAY_MODE) setPlayCursorHidden(true);
    if (focus) canvas?.focus?.({ preventScroll: true });
  }
  return true;
}

// Escape peels the topmost route-owned layer, then toggles an in-mission pause. The shared
// controls onboarding owns capture first, so its acknowledgement can never leak into flight.
window.addEventListener("keydown", (event) => {
  if (event.code !== "Escape") return;
  event.preventDefault();
  event.stopPropagation();
  if (missionBriefOpen) { leaveMissionForMenu(); return; }
  const action = resolveEscapeAction({
    onboardingOpen: onboarding?.isOpen() === true,
    tacticalMapOpen,
    paused: missionPaused,
    terminal: missionTerminal,
  });
  if (action === "dismiss-onboarding") {
    onboarding.dismiss();
    return;
  }
  if (action === "close-map") {
    setTacticalMapOpen(false);
    return;
  }
  if (action === "noop") return;
  setMissionPaused(action === "pause");
});

pauseMenu?.addEventListener("keydown", (event) => {
  containDialogFocus(event, pauseMenuFocusables());
});
debrief?.addEventListener("keydown", (event) => {
  containDialogFocus(event, debriefFocusables());
});
missionBrief?.addEventListener("keydown", (event) => {
  containDialogFocus(event, missionBriefFocusables());
});
missionBriefStart?.addEventListener("click", startMissionFromBrief);
missionBriefSound?.addEventListener("click", () => {
  setCobraAudioEnabled(!playerSettings.audio, { arm: true });
});
document.querySelector("#flight-pause")?.addEventListener("click", () => setMissionPaused(true));
pauseFinish?.addEventListener("click", () => {
  if (!missionPaused || !freeFlight || !canFinish(authorityState)) return;
  setMissionPaused(false, { focus: false });
  showMissionDebrief(null, "practice-landed");
});
pauseResume?.addEventListener("click", () => setMissionPaused(false));
pauseSound?.addEventListener("click", () => {
  setCobraAudioEnabled(!playerSettings.audio, { arm: true });
});
pauseRestart?.addEventListener("click", restartRoute);
pauseExit?.addEventListener("click", leaveMissionForMenu);

window.addEventListener("keydown", (event) => {
  if (missionBriefOpen) return;
  if (missionPaused) return;
  // Terminal states freeze the sim; R is the keyboard path back into the fight (the debrief
  // card announces it). Guarded by missionTerminal so mid-sortie R keeps its freelook meaning.
  if (event.code === "KeyR" && missionTerminal) {
    event.preventDefault();
    restartRoute();
    return;
  }
  if (!missionTerminal && freeFlight && ["KeyV", "KeyM", "Tab"].includes(event.code)) {
    event.preventDefault();
    if (!event.repeat && event.code === "KeyV") toggleChase();
    return;
  }
  if (missionTerminal) return;
  if (event.code === "Tab") {
    event.preventDefault();
    if (!sortieReadiness.observeInput(true)) return;
    playerHasInteracted = true;
    onboarding?.dismiss();
    if (tourInput) tourInput.checked = false;
    cycleHostileTarget();
    return;
  }
  if (event.code === "KeyM") {
    event.preventDefault();
    if (!sortieReadiness.observeInput(true)) return;
    playerHasInteracted = true;
    onboarding?.dismiss();
    if (tourInput) tourInput.checked = false;
    setTacticalMapOpen(!tacticalMapOpen);
    return;
  }
  if (event.code === "KeyV") {
    event.preventDefault();
    if (!sortieReadiness.observeInput(true)) return;
    playerHasInteracted = true;
    onboarding?.dismiss();
    if (tourInput) tourInput.checked = false;
    togglePadlock();
    return;
  }
  if (!isManualControl(event.code) && event.code !== "ShiftLeft" && event.code !== "ShiftRight") return;
  event.preventDefault();
  playerHasInteracted = true;
  keys.add(event.code);
  if (hasDeliberateCobraCockpitInput({
    keyboardIntent: cobraKeyboardControlIntent(keys, cobraControlProfile),
    turnaroundAction: event.code === COBRA_TURNAROUND_ACTION_CODE
      && cobraTurnaroundIsActive(authorityState?.turnaround),
  }) && sortieReadiness.observeInput(true)) {
    onboarding?.dismiss();
  }
  if (isManualControl(event.code) && tourInput) tourInput.checked = false;
});
window.addEventListener("keyup", (event) => keys.delete(event.code));
window.addEventListener("blur", () => {
  keys.clear();
  bridge?.SetTurnaroundAction(false);
  windowFocused = false;
  pilotControls = releaseCobraPilotControls(pilotControls);
});
window.addEventListener("focus", () => {
  windowFocused = true;
});
document.addEventListener("visibilitychange", () => {
  if (document.visibilityState === "hidden") {
    keys.clear();
    bridge?.SetTurnaroundAction(false);
    windowFocused = false;
    pilotControls = releaseCobraPilotControls(pilotControls);
  } else {
    windowFocused = document.hasFocus();
  }
});
window.addEventListener("resize", resize, { passive: true });
routeSelect?.addEventListener("change", () => {
  if (PLAY_MODE) {
    lockPlayRoute();
    return;
  }
  restartRoute();
});
qualitySelect?.addEventListener("change", rebuildPresentation);
resetButton?.addEventListener("click", restartRoute);
debriefRestart?.addEventListener("click", restartRoute);
debriefExit?.addEventListener("click", leaveMissionForMenu);
targetSelect?.addEventListener("change", () => {
  if (!sortieReadiness.observeInput(true)) return;
  playerHasInteracted = true;
  onboarding?.dismiss();
  // A manual mark may be masked. Keep it as a gunner selection, but never drag an existing
  // visual lock to it without a fresh authority LOS acquisition.
  padlockActive = false;
  padlockMaskedSinceMs = null;
  applyGunnerTarget(targetSelect.value || null);
});
speedInput?.addEventListener("input", () => {
  if (speedValue) speedValue.textContent = `${speedInput.value} m/s`;
});
heightInput?.addEventListener("input", () => {
  if (heightValue) heightValue.textContent = `${heightInput.value} m AGL`;
  if (!tourInput?.checked) placeCameraOnRoute();
});
tourInput?.addEventListener("change", () => {
  if (tourInput.checked) {
    // The guided camera freezes flight authority. Release any action held on the last manual
    // frame so returning to the cockpit cannot complete a shutdown/start hold off-screen.
    bridge?.SetTurnaroundAction(false);
    padlockActive = false;
    padlockMaskedSinceMs = null;
  }
  if (tourInput.checked && routeComplete) restartRoute();
  else if (tourInput.checked) placeCameraOnRoute();
  else {
    yaw = camera.rotation.y;
    pitch = camera.rotation.x;
  }
});
canvas.addEventListener("webglcontextlost", (event) => {
  event.preventDefault();
  setStatus("WebGL context lost — reload the mission", "error");
});

/**
 * Stop the sortie and give everything back: the frame loop, the telemetry tail, the scene's GPU
 * resources, the held keys and the onboarding chrome (which lives on document.body and would
 * otherwise outlive the page it belongs to). Idempotent — pagehide and an Escape exit can both
 * reach it, and the second call must be a no-op rather than a double dispose.
 */
let missionTornDown = false;
function teardownMission(reason) {
  if (missionTornDown) return;
  missionTornDown = true;
  telemetryChannel.flush({ [reason]: true });
  cancelAnimationFrame(animationFrame);
  animationFrame = 0;
  keys.clear();
  bridge?.SetTurnaroundAction(false);
  pilotControls = releaseCobraPilotControls(pilotControls);
  onboarding?.dispose();
  onboarding = null;
  setPlayCursorHidden(false);
  presentation?.dispose();
  groundWarPresentation?.dispose();
  emberGuidancePath?.dispose();
  emberGuidancePath = null;
  if (ah1gPresence) {
    scene.remove(ah1gPresence.group);
    ah1gPresence.dispose();
    ah1gPresence = null;
  }
  chase?.dispose();
  renderer.dispose();
  disposeCobraCanyonSurfaceTextures(surfaceTextures);
  surfaceTextures = null;
}

/** Escape's exit: tear the mission down first, then hand the browser back to the sortie list. */
function leaveMissionForMenu() {
  teardownMission("exit");
  window.location.href = standaloneNavigationHref(MAIN_MENU_HREF, window.location);
}

window.addEventListener("pagehide", () => teardownMission("pagehide"), { once: true });

async function boot() {
  bindFlightPoster(document.querySelector(".flight-art canvas"), document.querySelector(".flight-art"));
  resize();
  try {
    await (globalThis.__gunsPrebootReady ?? Promise.resolve());
    // Fetch the world and authored foliage while WASM boots. These resources are independent;
    // serial waits made the first useful screen take roughly eleven seconds on a warm machine.
    const presentationAssets = Promise.all([
      loadCobraCanyonWorld(),
      resolveCobraVietnamFoliageTextures(THREE),
      loadCobraVietnamPalmGeometry(THREE),
      resolveCobraCanyonSurfaceTextures(THREE).then((textures) => {
        // Own the GPU resource as soon as it arrives, including a slower texture request after
        // the runtime has failed or the player has left. Quality rebuilds only borrow it.
        if (missionTornDown) {
          disposeCobraCanyonSurfaceTextures(textures);
          return null;
        }
        surfaceTextures = textures;
        return textures;
      }),
    ]);
    const runtimeBridge = (async () => {
      const blazor = await new Promise((resolve, reject) => {
        const deadline = performance.now() + 15_000;
        const poll = () => {
          if (globalThis.Blazor) return resolve(globalThis.Blazor);
          if (performance.now() >= deadline) return reject(new Error("Flight runtime unavailable."));
          window.setTimeout(poll, 25);
        };
        poll();
      });
      await blazor.start({
        // Subroute pages must never fetch framework assets under /cobra-lab/_framework/.
        loadBootResource(_type, name) {
          return `/_framework/${name}`;
        },
      });
      const runtimeAccessor = await new Promise((resolve, reject) => {
        const deadline = performance.now() + 15_000;
        const poll = () => {
          if (globalThis.getDotnetRuntime) return resolve(globalThis.getDotnetRuntime);
          if (performance.now() >= deadline) return reject(new Error("Cobra authority unavailable."));
          window.setTimeout(poll, 25);
        };
        poll();
      });
      const { getAssemblyExports } = await runtimeAccessor(0);
      const assemblyExports = await getAssemblyExports("GunsOnly.Web");
      return assemblyExports.GunsOnly.Web.CobraWebBridge;
    })();
    const [[loadedWorld, loadedFoliageTextures, palm, loadedSurfaceTextures], loadedBridge] = await Promise.all([
      presentationAssets,
      runtimeBridge,
    ]);
    if (missionTornDown) {
      loadedFoliageTextures?.atlas.dispose();
      palm?.geometry.dispose();
      return;
    }
    bridge = loadedBridge;
    // QA steering seam for crew-chain / headless lift-off (see web/smoke/cobra-crew-chain.test.mjs).
    window.__gunsOnlyCobraBridge = bridge;
    world = loadedWorld;
    foliageTextures = loadedFoliageTextures;
    surfaceTextures = loadedSurfaceTextures;
    // Authored CC0 palms for the jungle role; null keeps the procedural cards.
    roleGeometries = palm ? { jungle: palm.geometry } : null;
    lockPlayRoute();
    if (tourInput && PLAY_MODE) tourInput.checked = false;
    rebuildPresentation();
    // Fetched once: StartRoute/Advance refill the same WASM buffer, read per frame via copyTo.
    vehiclePoseView = bridge.GetHotPose();
    authorityState = JSON.parse(bridge.GetState());
    syncParkedAirframes();
    // Ready intentionally performs no Advance, but the initial GetState snapshot is already
    // authoritative. Publish it now so diagnostics and smoke can inspect the cold ramp without
    // requiring a fake pilot input to start mission time.
    window.__gunsOnlyCobraAuthority = authorityState;
    pilotControls = PLAY_MODE && !BATTLE_REVIEW_MODE
      ? createCobraPilotControlState(authorityState.initial_collective)
      : createCobraPilotControlState(bridge.GetHoverCollective());
    bridge.SetControls(
      pilotControls.collective,
      pilotControls.forwardCyclic,
      pilotControls.rightCyclic,
      pilotControls.yaw,
    );
    bridge.SetTurnaroundAction(false);
    refreshGroundTargets();
    groundWarPresentation?.sync(
      authorityState.ground_war,
      null,
      authorityState.battle_damage ?? null,
    );
    updateObjectiveHud(authorityState.ground_war);
    setStatus(PLAY_MODE
      ? (freeFlight ? "FREE FLIGHT · AH-1G ONLINE" : "HOLD THE BRIDGE · AH-1G ONLINE")
      : "AH-1G AUTHORITY ONLINE · LAB", "ready");
    if (PLAY_MODE && !BATTLE_REVIEW_MODE) {
      setPlayCursorHidden(true);
      showMissionBrief();
    }
    lastTimeMs = performance.now();
    animationFrame = requestAnimationFrame(animate);
  } catch (error) {
    teardownMission("boot-error");
    console.error(error);
    window.cobraBootFailed?.();
    setStatus(`Hold the Bridge failed: ${error.message}`, "error");
  }
}

boot();
