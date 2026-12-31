// A classic worker because the MediaPipe WASM loader uses importScripts.
// Only two angles (radians) cross back to the game.
let detector;
onmessage = async ({ data }) => {
  try {
    if (data.start) {
      const root = new URL("../vision-v1/", self.location.href).href;
      const { FaceLandmarker, FilesetResolver } = await import(root + "vision_bundle.js");
      const files = await FilesetResolver.forVisionTasks(root.slice(0, -1));
      detector = await FaceLandmarker.createFromOptions(files, {
        baseOptions: { modelAssetPath: root + "face.task" },
        runningMode: "VIDEO", numFaces: 1, outputFacialTransformationMatrixes: true,
      });
      postMessage({ ready: true });
      return;
    }
    const m = detector.detectForVideo(data.frame, data.time).facialTransformationMatrixes[0]?.data;
    // The third column is the outward face normal. The unmirrored camera sees pilot right at image left.
    postMessage({ pose: m ? [Math.atan2(-m[8], m[10]), Math.atan2(m[9], Math.hypot(m[8], m[10]))] : null });
  } catch (error) {
    postMessage({ error: String(error) });
  } finally {
    data.frame?.close();
  }
};
