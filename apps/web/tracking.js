// Camera and inference worker belong to one explicit activation. No microphone or network video.
export function tracking(game, button, centre, canvas, flying) {
  let active;
  function label(message) {
    button.textContent = message;
    button.toggleAttribute("data-error", !active && message !== "Head tracking");
    button.setAttribute("aria-pressed", String(!!active));
    centre.hidden = !active;
  }
  function stop(message = "Head tracking") {
    const old = active;
    active = null;
    if (old) {
      old.worker?.terminate();
      old.video?.pause();
      old.stream?.getTracks().forEach(track => track.stop());
      if (old.video) old.video.srcObject = null;
      game.head_pose(0, 0, true);
    }
    label(message);
  }
  // Match the Mac view. A stationary pointer still supplies a pose each frame.
  let drag;
  function clear() {
    if (drag) game.head_pose(0, 0, true);
    drag = null;
  }
  if (canvas) {
    canvas.onpointerdown = e => {
      if (active || !flying() || e.pointerType !== "mouse" || e.button) return;
      canvas.setPointerCapture(e.pointerId);
      if (!drag) game.head_pose(0, 0, false);
      drag = { id:e.pointerId, x:e.clientX, y:e.clientY, right:0, up:0 };
    };
    canvas.onpointermove = e => {
      if (drag?.id !== e.pointerId) return;
      drag.right = (e.clientX - drag.x) * 1.35 / canvas.clientWidth;
      drag.up = (drag.y - e.clientY) * 0.9 / canvas.clientHeight;
    };
    canvas.onlostpointercapture = canvas.onpointerup = canvas.onpointercancel = e => {
      if (drag?.id === e.pointerId) drag = { right:0, up:0, until:performance.now()+600 };
    };
    addEventListener("blur", clear);
  }
  function toggle() {
    clear();
    if (active) return stop();
    if (!navigator.mediaDevices?.getUserMedia) return stop("Camera unavailable");
    const run = active = { neutralAfter: -Infinity, direct: !!globalThis.VideoFrame };
    label("Loading · cancel");
    const fail = () => { if (active === run) stop("Tracking unavailable · retry"); };
    const freshAt = t => t > run.neutralAfter && performance.now() - t < 250;
    const next = () => {
      if (active !== run) return;
      run.video.requestVideoFrameCallback(async (time) => {
        if (active !== run) return;
        // Allow jitter without banking missed frames.
        if (time < run.due) return next();
        run.due = (time - run.due < 12 ? run.due : time - 4) + 1000/30;
        if (!freshAt(time)) return next();
        run.last = time;
        if (run.direct) {
          let frame;
          try {
            frame = new VideoFrame(run.video);
            return run.worker.postMessage({ frame, time }, [frame]);
          } catch {
            frame?.close();
            run.direct = false;
          }
        }
        try {
          const frame = await createImageBitmap(run.video);
          if (active !== run) return frame.close();
          if (!freshAt(time)) {
            frame.close();
            return next();
          }
          run.worker.postMessage({ frame, time }, [frame]);
        } catch { fail(); }
      });
    };
    try {
      run.worker = new Worker(new URL("./pose-worker.js", import.meta.url));
      run.worker.onerror = fail;
      run.worker.onmessage = async ({ data }) => {
        if (active !== run) return;
        if (data.error) return fail();
        if (data.ready) {
          try {
            label("Allow camera · cancel");
            const stream = await navigator.mediaDevices.getUserMedia({
              video: { facingMode: "user", width: { ideal: 640 }, height: { ideal: 480 }, frameRate: { ideal: 30 } },
              audio: false,
            });
            if (active !== run) return stream.getTracks().forEach(track => track.stop());
            run.stream = stream;
            stream.getVideoTracks()[0].onended = fail;
            run.video = Object.assign(document.createElement("video"), { muted: true, playsInline: true, srcObject: stream });
            await run.video.play();
            if (active !== run) return;
            run.due = -Infinity;
          } catch (error) {
            if (active === run) stop(error.name === "NotAllowedError" ? "Camera denied · retry" : "Camera unavailable · retry");
            return;
          }
        }
        // Only one frame in flight.
        const fresh = data.pose && freshAt(run.last);
        if (fresh) game.head_pose(...data.pose, false);
        const text = data.ready ? "Starting · cancel" : fresh ? "Tracking · stop" :
          data.pose ? "Waiting for frame · stop" : "Finding face · stop";
        if (button.textContent !== text) label(text);
        next();
      };
      run.worker.postMessage({ start: true });
    } catch { fail(); }
  }
  button.onclick = toggle;
  centre.onclick = () => {
    if (!active) return;
    active.neutralAfter = performance.now();
    game.head_pose(0, 0, true);
  };
  addEventListener("keydown", e => {
    if (!e.altKey || e.shiftKey || e.repeat || e.metaKey || e.ctrlKey || game.writes()) return;
    if (e.code !== "KeyK" && e.code !== "KeyJ") return;
    e.preventDefault();
    e.stopImmediatePropagation();
    if (e.code === "KeyK") toggle(); else centre.click();
  }, true);
  addEventListener("pagehide", () => stop());
  document.addEventListener("visibilitychange", () => { if (document.hidden) stop(); });
  label("Head tracking");
  return now => {
    if (!drag) return;
    if (!flying() || now >= drag.until) return clear();
    game.head_pose(Math.max(-0.5, Math.min(0.5, drag.right)), Math.max(-0.35, Math.min(0.35, drag.up)), false);
  };
}
