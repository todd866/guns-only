export const CAMPAIGN_STORAGE_KEY = "guns-only.raptor-program.v1";
export const CAMPAIGN_PROFILE_VERSION = 2;
export const MAX_APPLIED_RAPIER_SORTIES = 64;

export const EXPERIENCE_RELEASE_STATE = Object.freeze({
  PRODUCTION: "production",
  COMING_SOON: "coming-soon",
  PREVIEW: "preview",
  QUARANTINED: "quarantined",
  RETIRED: "retired",
});

function experience(definition) {
  return Object.freeze({
    visible: false,
    route: definition.mission == null
      ? `/guns-only/${definition.id}/`
      : `/guns-only/?program=${definition.id}`,
    blocker: "",
    ...definition,
  });
}

// This is the release source of truth for every experience reachable from the production shell.
// `hidden` HTML is presentation, never a release gate: routing, menu rendering, tests and status
// documentation consume these states instead. Only PRODUCTION entries may start from a public
// route; PREVIEW and QUARANTINED entries remain in the repository for focused development.
export const EXPERIENCE_CATALOG = Object.freeze([
  experience({
    id: "first-merge",
    mission: 7,
    sequence: 1,
    aircraft: "F-22A",
    title: "Guns Only",
    shortObjective: "Waves get harder. Land for a bonus. Beat your best score.",
    qualification: "",
    releaseState: EXPERIENCE_RELEASE_STATE.PRODUCTION,
    visible: true,
  }),
  experience({
    id: "ace-duel",
    mission: 9,
    sequence: 14,
    aircraft: "F-22A",
    title: "Ace Duel",
    shortObjective: "Beat one Ace in a decisive guns-only duel.",
    qualification: "",
    releaseState: EXPERIENCE_RELEASE_STATE.PREVIEW,
    blocker: "A complete human capstone flight is still outstanding.",
  }),
  experience({
    id: "multiplayer",
    mission: 7,
    sequence: 2,
    aircraft: "F-22A",
    title: "Multiplayer",
    shortObjective: "1v1 guns. An opponent is waiting.",
    qualification: "",
    releaseState: EXPERIENCE_RELEASE_STATE.PREVIEW,
    blocker: "Rated arena matchmaking and the complete player path still require acceptance.",
  }),
  experience({
    id: "low-level-drone",
    mission: 8,
    sequence: 3,
    aircraft: "F-22A",
    title: "Low-Level Drone Intercept",
    shortObjective: "Stop four low-flying raiders over a fictional Ukrainian training sector.",
    qualification: "",
    releaseState: EXPERIENCE_RELEASE_STATE.QUARANTINED,
    blocker: "Ground-target and complete player-path acceptance are outstanding.",
  }),
  experience({
    id: "medevac",
    mission: 13,
    sequence: 4,
    aircraft: "Air Ambulance",
    title: "Medevac",
    shortObjective: "Fly low to one pickup, secure the capsule, and hand it over at the clinic.",
    qualification: "",
    releaseState: EXPERIENCE_RELEASE_STATE.QUARANTINED,
    blocker: "The orchard-gap guidance is wired; an end-to-end human flight is still outstanding.",
  }),
  // Circuits sits BEFORE the intercept deliberately. The trap is the hardest thing the aircraft
  // asks for and the intercept offered exactly one attempt at it, far from home and low on fuel.
  experience({
    id: "rapier-circuits",
    mission: 11,
    sequence: 5,
    aircraft: "Rapier",
    title: "Rapier Circuits",
    shortObjective: "Launch west, fly the pattern, trap. Repeat until the hook is easy.",
    qualification: "",
    releaseState: EXPERIENCE_RELEASE_STATE.PREVIEW,
    blocker: "This training route is not part of the production front door yet.",
  }),
  experience({
    id: "rapier-intercept",
    mission: 12,
    sequence: 6,
    aircraft: "Rapier",
    title: "Rapier Intercept",
    shortObjective: "Fly the visible high-speed path to three balloon mines at 45,000 ft, destroy their lethal drone payloads before deployment, then recover.",
    qualification: "",
    releaseState: EXPERIENCE_RELEASE_STATE.PRODUCTION,
    visible: true, // public route; owner 2026-10-22 took it off the menu (index.html `hidden`),
  }),
  // Korea 1951. The oldest aircraft in the game and the only one flown from a straight deck —
  // and until now the only one with no way in at all: the F9F-2 and the paddles/LSO machinery
  // built around it existed solely inside a unit test.
  experience({
    id: "korea-panther",
    mission: 14,
    sequence: 7,
    aircraft: "F9F-2 Panther",
    title: "Korea — Panther off Essex",
    shortObjective: "Catshot off USS Essex, fly the sortie, and bring it back to the wires. Straight deck: there is no bolter.",
    qualification: "",
    releaseState: EXPERIENCE_RELEASE_STATE.QUARANTINED,
    blocker: "The terrain-loaded open-water launch is green; full sortie, recovery, and human acceptance are still outstanding.",
  }),
  experience({
    id: "indoor",
    mission: null,
    sequence: 8,
    aircraft: "MIDGE-03",
    title: "Facility Nine",
    shortObjective: "Fly the indoor reconnaissance exercise without breaking stealth.",
    qualification: "",
    releaseState: EXPERIENCE_RELEASE_STATE.QUARANTINED,
    blocker: "Advertised controls and stealth-failure behavior require player-path acceptance.",
  }),
  experience({
    id: "medevac-command",
    mission: null,
    sequence: 9,
    route: "/guns-only/medevac/",
    aircraft: "Command prototype",
    title: "Medevac command prototype",
    shortObjective: "Exercise the parked medical logistics and selective-relay prototype.",
    qualification: "",
    releaseState: EXPERIENCE_RELEASE_STATE.QUARANTINED,
    blocker: "This research prototype is not the canonical flight course and has not graduated its player-path acceptance gate.",
  }),
  experience({
    id: "cobra-lab",
    mission: null,
    sequence: 10,
    route: "/guns-only/cobra-lab/",
    aircraft: "AH-1G Cobra · Hold the Bridge",
    title: "Hold the Bridge",
    shortObjective: "Destroy fortified gun pits, clear and cover each capture, then hold the point majority until hostile tickets reach zero in the AH-1G.",
    qualification: "",
    releaseState: EXPERIENCE_RELEASE_STATE.PRODUCTION,
    visible: true,
    blocker: "",
  }),
  experience({
    id: "weekend-ride",
    mission: null,
    sequence: 15,
    route: "/guns-only/weekend-ride/",
    aircraft: "YZF-R1",
    title: "Weekend Ride",
    shortObjective: "Open helmet-view lapping on the painted 10,000 ft Rapier-strip circuit; end the ride when ready and review the session.",
    qualification: "",
    // Owner, 2026-10-21: RC Odyssey (Saucer Springs AFB) replaces the driving slot on the front door. The route and
    // its code stay for development behind ?preview=1.
    releaseState: EXPERIENCE_RELEASE_STATE.PREVIEW,
    visible: false,
    blocker: "Replaced on the front door by RC Odyssey (owner direction 2026-10-21)",
  }),
  experience({
    id: "area-51",
    mission: null,
    sequence: 11,
    route: "https://guns-only.cohort.md/rc/",
    aircraft: "RC buggy",
    title: "RC Odyssey",
    shortObjective: "Explore the base in an RC car, join races and battle rivals.",
    qualification: "",
    releaseState: EXPERIENCE_RELEASE_STATE.PRODUCTION,
    visible: true,
    blocker: "",
  }),
  experience({
    id: "top-gun",
    mission: null,
    // Top Gun has NO standalone page: it stages onto the bridge inside the main shell, unlike
    // cobra-lab or weekend-ride. Without this, experience() defaults a missionless entry's
    // route to `/top-gun/`, launchMission takes the standalone branch, and the launch button
    // navigates to a 404. The preview gate hid that for as long as the mode was unreachable.
    route: null,
    sequence: 12,
    aircraft: "F-14A",
    title: "Top Gun",
    shortObjective: "Splash two MiG-28s, then trap aboard.",
    qualification: "",
    releaseState: EXPERIENCE_RELEASE_STATE.PRODUCTION,
    visible: true, // public route; owner 2026-10-22 took it off the menu (index.html `hidden`),
    // Build 326 repairs the string-selector terrain-owner stall that invalidated the first
    // promotion attempt. The owner explicitly ordered production promotion on 2026-08-14 after
    // the corrected launch/authority path passed 108 focused checks. This is a transparent
    // product decision, not a claim that a post-fix human ACM flight was recorded.
    blocker: "",
  }),
  experience({
    id: "okanagan-fireboss",
    mission: null,
    route: "/guns-only/okanagan/",
    sequence: 13,
    aircraft: "AT-802F Fire Boss",
    title: "Okanagan Fire Boss",
    shortObjective: "Learn the lake scoop, put water on a fire you can see, then hold for Air Attack on the large-force hop.",
    qualification: "",
    releaseState: EXPERIENCE_RELEASE_STATE.PRODUCTION,
    visible: true, // public route; owner 2026-10-22 took it off the menu (index.html `hidden`),
    blocker: "",
  }),
]);

export const CAMPAIGN_NODES = Object.freeze(
  EXPERIENCE_CATALOG.filter((entry) => Number.isInteger(entry.mission)),
);

const NODE_BY_ID = new Map(CAMPAIGN_NODES.map((node) => [node.id, node]));
const EXPERIENCE_BY_ID = new Map(EXPERIENCE_CATALOG.map((entry) => [entry.id, entry]));

export function experienceById(experienceId) {
  return EXPERIENCE_BY_ID.get(String(experienceId || "")) ?? null;
}

export function experienceLaunchable(experienceId) {
  return experienceById(experienceId)?.releaseState === EXPERIENCE_RELEASE_STATE.PRODUCTION;
}

export function experienceComingSoon(experienceId) {
  return experienceById(experienceId)?.releaseState === EXPERIENCE_RELEASE_STATE.COMING_SOON;
}

export function productionExperiences() {
  return EXPERIENCE_CATALOG.filter((entry) =>
    entry.visible && entry.releaseState === EXPERIENCE_RELEASE_STATE.PRODUCTION);
}

function cleanQualification(value) {
  if (!value || typeof value !== "object") return null;
  const qualifiedAt = Number(value.qualifiedAt);
  return Object.freeze({
    qualifiedAt: Number.isFinite(qualifiedAt) ? qualifiedAt : 0,
    score: Math.max(0, Math.round(Number(value.score) || 0)),
    kills: Math.max(0, Math.round(Number(value.kills) || 0)),
  });
}

function cleanAppliedRapierSorties(value) {
  if (!Array.isArray(value)) return Object.freeze([]);
  const unique = [];
  const seen = new Set();
  for (const candidate of value) {
    const key = String(candidate || "").trim().toLowerCase();
    if (!/^[a-f0-9]{64}$/.test(key) || seen.has(key)) continue;
    seen.add(key);
    unique.push(key);
  }
  return Object.freeze(unique.slice(-MAX_APPLIED_RAPIER_SORTIES));
}

export function createCampaignProfile(value = null) {
  const source = value && typeof value === "object" ? value : {};
  const qualifications = {};
  for (const node of CAMPAIGN_NODES) {
    const qualification = cleanQualification(source.qualifications?.[node.id]);
    if (qualification) qualifications[node.id] = qualification;
  }
  return Object.freeze({
    version: CAMPAIGN_PROFILE_VERSION,
    // Version 1 called the same fictional allocation unit "points". Accept it once as migration
    // input, but keep the Rapier budget explicitly separate from arcade scores thereafter.
    rapierBalanceCredits: Math.trunc(Number(
      source.rapierBalanceCredits ?? source.pointsBalance,
    ) || 0),
    appliedRapierSortieKeys: cleanAppliedRapierSorties(
      source.appliedRapierSortieKeys,
    ),
    qualifications: Object.freeze(qualifications),
  });
}

export function loadCampaignProfile(storage = globalThis.localStorage) {
  try {
    const raw = storage?.getItem?.(CAMPAIGN_STORAGE_KEY);
    return createCampaignProfile(raw ? JSON.parse(raw) : null);
  } catch {
    return createCampaignProfile();
  }
}

export function saveCampaignProfile(profile, storage = globalThis.localStorage) {
  const clean = createCampaignProfile(profile);
  try {
    storage?.setItem?.(CAMPAIGN_STORAGE_KEY, JSON.stringify(clean));
  } catch {
    // Storage can be unavailable in private/embedded contexts. The in-memory profile still works.
  }
  return clean;
}

export function applyRapierSortieCredits(profile, applicationKey, credits) {
  const current = createCampaignProfile(profile);
  const key = String(applicationKey || "").trim().toLowerCase();
  if (!/^[a-f0-9]{64}$/.test(key)
    || current.appliedRapierSortieKeys.includes(key)) {
    return Object.freeze({ profile: current, applied: false });
  }
  const next = createCampaignProfile({
    ...current,
    rapierBalanceCredits:
      current.rapierBalanceCredits + Math.trunc(Number(credits) || 0),
    appliedRapierSortieKeys: [
      ...current.appliedRapierSortieKeys,
      key,
    ],
  });
  return Object.freeze({ profile: next, applied: true });
}

export function campaignNode(nodeId) {
  return NODE_BY_ID.get(String(nodeId || "")) ?? null;
}

export function campaignNodeUnlocked(profile, nodeId) {
  // This function historically described qualification locks. It now answers the more important
  // release question: may this production route start? Profile progress never promotes preview or
  // quarantined content; a release-state change must be explicit and reviewed in the catalog.
  return experienceLaunchable(nodeId);
}

export function campaignNodeQualified() {
  // Retained as a no-op so callers keep compiling; there is no qualification any more.
  return false;
}

export function recommendedCampaignNode(profile) {
  return CAMPAIGN_NODES.find((node) =>
    campaignNodeUnlocked(profile, node.id) && !campaignNodeQualified(profile, node.id))
    ?? CAMPAIGN_NODES.at(-1);
}

export function nextCampaignNode(profile, nodeId) {
  const node = campaignNode(nodeId);
  if (!node || !campaignNodeQualified(profile, node.id)) return node;
  return CAMPAIGN_NODES.find((candidate) => candidate.sequence > node.sequence
    && campaignNodeUnlocked(profile, candidate.id)
    && !campaignNodeQualified(profile, candidate.id)) ?? null;
}

export function qualifyCampaignNode(profile) {
  // Qualification progression was retired when route availability moved to the explicit release
  // catalog. Keep this compatibility export side-effect-free while older callers roll off: it
  // must never resurrect saved qualifications, write storage, or emit an earned event.
  const current = createCampaignProfile(profile);
  return Object.freeze({ profile: current, newlyQualified: false });
}
