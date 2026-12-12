// The button text is the accessible selection. This decorative layer never
// handles input and only repaints when the art or its available space changes.
const plates = {
  f22: ["jet-f22-generated-v4.webp", "F-22A", "Guns Only"],
  cobra: ["jet-cobra-generated-v4.webp", "AH-1G", "Cobra Canyon"],
  rc: ["saucer-springs.webp", "Jet Buggy", "RC Odyssey"],
};

export function drawFlightPoster(ctx, img, id, w, h) {
  const [, type, title] = plates[id];
  const compact = w > h * 1.35;
  const size = Math.min(w, h * 1.55);
  const scale = Math.max(w / img.width, h / img.height);
  const width = img.width * scale, height = img.height * scale;
  ctx.save();
  ctx.drawImage(img, (w - width) / 2, (h - height) * (id === "cobra" ? .31 : .45), width, height);
  const fade = ctx.createLinearGradient(0, 0, 0, h);
  fade.addColorStop(compact ? .45 : .52, "rgba(4,17,20,0)");
  fade.addColorStop(1, "rgba(4,17,20,.96)");
  ctx.fillStyle = fade;
  ctx.fillRect(0, 0, w, h);
  const left = size * .062;
  const base = h - size * .062;
  ctx.translate(left, base);
  ctx.fillStyle = "#fff9e7";
  ctx.textAlign = "left";
  ctx.textBaseline = "alphabetic";
  let px = size * (compact ? .094 : .116);
  const font = () => 'italic 900 ' + px + 'px "Arial Black", "Helvetica Neue", Arial, sans-serif';
  ctx.font = font();
  px *= Math.min(1, (w - left * 2.2) / ctx.measureText(title).width);
  ctx.font = font();
  ctx.fillText(title, 0, 0);
  // Three swept bars serve as the selection mark across all three vehicles.
  const bar = Math.max(2, size * .009);
  ctx.fillStyle = "#ffc166";
  ctx.save();
  ctx.translate(bar, -px * 1.02);
  ctx.transform(1, 0, -.42, 1, 0, 0);
  for (let i = 0; i < 3; i++) ctx.fillRect(i * 1.55 * bar, -3 * bar, bar, 3 * bar);
  ctx.restore();
  ctx.font = 'bold ' + Math.max(11, size * .035) + 'px Menlo, monospace';
  ctx.fillText(type.toUpperCase(), bar * 8, -px * 1.02);
  ctx.restore();
}

export function bindFlightPoster(canvas, screen) {
  if (!canvas || !screen) return;
  let image, selected;
  const draw = () => {
    const w = canvas.clientWidth, h = canvas.clientHeight;
    if (!image?.naturalWidth || !w || !h) return;
    const ratio = Math.min(devicePixelRatio || 1, 2, 2048 / Math.max(w, h));
    canvas.width = Math.round(w * ratio);
    canvas.height = Math.round(h * ratio);
    const ctx = canvas.getContext("2d");
    if (!ctx) return;
    ctx.scale(ratio, ratio);
    drawFlightPoster(ctx, image, selected, w, h);
  };
  const sync = () => {
    const id = screen.dataset.hero;
    if (id === selected) return;
    selected = id;
    canvas.width = 0;
    image = null;
    if (!Object.hasOwn(plates, id)) return;
    image = new Image();
    image.onload = draw;
    image.src = "/guns-only/art/" + plates[id][0];
  };
  new ResizeObserver(draw).observe(canvas);
  new MutationObserver(sync).observe(screen, {attributes:true, attributeFilter:["data-hero"]});
  sync();
}
