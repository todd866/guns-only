// Run the real published .NET browser assembly with no web server, GPU or audio device.
import assert from "node:assert/strict";
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";

if (!process.argv[2]) throw new Error("Expected published wwwroot");
const load = path => import(pathToFileURL(resolve(process.argv[2], path)).href);
const { dotnet } = await load("_framework/dotnet.js");
const { landingCue, landingGrade } = await load("render/onboarding/landing_lesson.js");
const { standardGamepadState } = await load("render/input/dual_stick_input.js");
const { parseHotLayout, decodeHotFrame } = await load("render/state/hot_snapshot.js");
const { hoverReference, canFinish, padPoints } = await load("render/cobra/hover.js");
const { cobraKeyboardControlIntent } = await load("render/cobra/cobra_control_profile.js");
const pilot = await load("render/cobra/cobra_pilot_input.js");

const pad = { id: "Standard", index: 0, connected:true, mapping: "standard", axes: [0,0,0,0],
  buttons: Array.from({length: 17}, () => ({ value: 0, pressed: false })) };

async function check() {
  const runtime = await dotnet.withConfigSrc("blazor.boot.json").create();
  const { GunsOnly: { Web: { CobraWebBridge: cobra, WebBridge: jet } } } =
    await runtime.getAssemblyExports("GunsOnly.Web");
  cobra.StartRoute(0, false, false);
  const initial = JSON.parse(cobra.GetState());
  assert.ok(initial.initial_collective > 0 && initial.initial_collective < .5);
  for (let i = 0; i < 100; i++) cobra.Advance(.05);
  const rise = JSON.parse(cobra.GetState()).vehicle.y_m - initial.vehicle.y_m;
  assert.ok(Math.abs(rise) < 4, "Air start drift: " + rise);
  console.log("Cobra 5 s height change", rise.toFixed(2), "m");

  for (const device of ["keyboard", "pad"]) {
    cobra.StartFreeFlight(0);
    let controls = pilot.createCobraGroundedPilotControlState();
    let peak = 0;
    const staged = JSON.parse(cobra.GetState());
    assert.equal(staged.initial_collective, 0);
    assert.equal(staged.ground_war, null);
    assert.equal(staged.practice.landings, 0);
    for (let frame = 0; frame < 240; frame++) {
      const up = frame < 36, down = frame >= 72;
      const keys = new Set(up ? ["KeyW"] : down ? ["KeyS"] : []);
      pad.buttons[7].value = up ? 1 : 0;
      pad.buttons[6].value = down ? 1 : 0;
      controls = pilot.advanceCobraPilotControls(controls, { deltaSeconds: 1 / 24,
        ...(device === "pad" ? { analogAxes: pilot.cobraGamepadControlAxes(pad) }
          : { keyboardIntent: cobraKeyboardControlIntent(keys) }) });
      cobra.SetControls(controls.collective, 0, 0, 0);
      cobra.Advance(1 / 24);
      if (frame % 6 === 0) {
        const model = hoverReference(JSON.parse(cobra.GetState()));
        assert.ok(Number.isFinite(model.speed) && Number.isFinite(model.distance));
        peak = Math.max(peak, model.skid);
      }
    }
    const end = JSON.parse(cobra.GetState());
    console.log("Cobra", device, peak.toFixed(1), "ft peak,", end.practice.landings, "landings,", end.vehicle.contact_kind);
    assert.ok(peak > 3 && end.vehicle.flyable);
    assert.equal(end.practice.landings, 1);
    assert.equal(canFinish(end), true);
    assert.equal(end.practice.best_pad_m, end.practice.last_pad_m);
    console.log("Pad", padPoints(end.practice.last_pad_m), end.practice.last_pad_m, "m");
  }
  pad.buttons[6].value = 0;
  const layout = parseHotLayout(jet.GetHotLayout());
  const view = jet.GetHotFrame();
  try {
    const frame = new Float64Array(view.length);
    for (const device of ["keyboard", "pad"]) {
      assert.equal(jet.StartPractice(4), true);
      assert.equal(jet.EnableLandingLesson(), true);
      jet.SetAutoGcasEnabled(true);
      jet.Begin();
      jet.RefreshHotFrame();
      let cold = JSON.parse(jet.GetState());
      let version = -1;
      let cueAt, s;
      for (let i = 0; i < 3700; ++i) {
        view.copyTo(frame, 0);
        if (version !== frame[layout.coldVersionIndex]) {
          version = frame[layout.coldVersionIndex];
          cold = JSON.parse(jet.GetState());
        }
        s = decodeHotFrame(layout, frame, cold);
        if (s.session_phase === "FINISHED") break;
        if (landingCue(s, "pull").active && cueAt === undefined) cueAt = i;
        const pull = i >= cueAt + 7 && i < cueAt + 15;
        if (device === "pad") {
          pad.axes[1] = pull ? .75 : 0;
          jet.SetAnalogPitchControl(standardGamepadState(pad, {}, { expo: .55 }).pitch);
        } else jet.FeedKey(0, pull);
        jet.Advance(.05, 1);
      }
      const result = landingGrade(s);
      console.log("Final", device, s.session_phase, s.practice_status, s.runway_recovery_phase_name, s.ground_speed_kts, result);
      assert.ok(Number.isFinite(cueAt));
      // Practice does not award the separate campaign recovery bonus.
      assert.equal(s.runway_recovery_phase_name, "RECOVERED");
      assert.equal(s.ground_speed_kts, 0);
      assert.equal(result.stopped, true);
      assert.ok(result.score > 0);
    }
  } finally { view.dispose(); }
}
try { await check(); process.exit(0); }
catch (error) { console.error(error); process.exit(1); }
