import { final_score } from "../cobra/flight_core.js";
// Display only. The kernel owns the approach, the flare edge and runway contact.
export function landingCue(s, pull) {
  const m = s.lesson_remaining_m;
  if (s.runway_touchdown_contact) {
    if (!s.runway_touchdown_survivable) return { text: "Hard landing" };
    const speed = s.ground_speed_kts;
    const speedLabel = Number.isFinite(speed) ? " · " + Math.ceil(Math.max(0, speed)) + " kt" : "";
    return { text: "Rollout · braking" + speedLabel };
  }
  if (Number.isFinite(s.lesson_flare_m)) return {
    text: "Flare set · release",
    feedback: Math.round(s.lesson_flare_m) + " m · " +
      (s.lesson_flare_m > 250 ? "Early" : s.lesson_flare_m < 215 ? "Late" : "On target"),
  };
  if (!Number.isFinite(m)) return {text: "On final"};
  // 600 m of scale, with the recommended 275–190 m band in green.
  const position = Math.max(0, Math.min(100, (600 - m) / 6));
  if (s.lesson_pull_held) return { position, text: "Release · wait for FLARE" };
  if (m <= 275) return { position, active: true, text: "FLARE · " + pull };
  return { position, text: "On final · " + Math.ceil(m - 275) + " m to flare" };
}

export function paintLandingCue(node, state, pull) {
  const cue = landingCue(state, pull);
  if (node.textContent !== cue.text) {
    node.textContent = cue.text;
    node.setAttribute("aria-label", cue.text);
    node.title = cue.text;
  }
  if (cue.feedback) node.dataset.feedback = cue.feedback;
  else delete node.dataset.feedback;
  node.dataset.flare = cue.active ? "now" : cue.position == null ? "off" : "wait";
  if (cue.position != null) node.style.setProperty("--marker", cue.position + "%");
}

export function landingGrade(s) {
  const flare = s.lesson_flare_m, sink = s.runway_touchdown_sink_mps, cross = s.runway_touchdown_cross_m;
  const stopped = s.practice_completed === true && s.runway_recovery_phase_name === "RECOVERED"
    && s.ground_speed_kts === 0 && s.runway_touchdown_contact === true
    && s.runway_touchdown_survivable === true;
  const values = [flare, sink, cross];
  const measured = values.every(x => Number.isFinite(x) && Math.abs(x) <= 21474836);
  const points = measured ? final_score(Number(stopped), ...values.map(x => Math.round(x * 100))) : -1;
  const score = points < 0 ? null : points;
  const facts = [];
  if (Number.isFinite(flare)) facts.push("Flare " + Math.round(flare) + " m");
  if (s.runway_touchdown_contact && Number.isFinite(sink)) facts.push(Math.round(sink * 60 / .3048) + " ft/min");
  if (s.runway_touchdown_contact && Number.isFinite(cross)) facts.push(Math.abs(cross).toFixed(1) + " m off centre");
  const tip = !Number.isFinite(flare) ? "Release the controls on final. Pull back once when FLARE appears."
    : flare > 250 ? "Try a slightly later pull." : flare < 215 ? "Try pulling a little sooner."
    : stopped ? "Try Fly manual for the full approach." : "Aim for the middle of the green band.";
  return { score, stopped, facts: facts.join(" · "), tip };
}

const recordKey = "guns-only.landing.v1";
export function landingBest(score) {
  try {
    const value = Number(globalThis.localStorage.getItem(recordKey));
    const previous = Number.isInteger(value) && value > 0 && value <= 100 ? value : 0;
    if (score > previous) globalThis.localStorage.setItem(recordKey, String(score));
    return Math.max(previous, score ?? 0);
  } catch { return null; }
}
