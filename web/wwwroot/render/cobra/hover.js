import { pad_score, hover_tier, circuit_rank } from "./flight_core.js";

export function padPoints(m) {
  return Number.isFinite(m) && m >= 0 ? pad_score(Math.min(1100, Math.round(m * 100))) : null;
}

export function canFinish(state) {
  return state?.free_flight === true && state.practice?.landings > 0
    && padPoints(state.practice.last_pad_m) !== null
    && state.vehicle?.contact_kind === "stable-surface-contact";
}

const KT = 3600 / 1852;
const FT = 1 / 0.3048;

// Sim +X east, +Z north, yaw clockwise. In this plan view the nose is up.
// Ground-relative velocity matters over a fixed point, even in strong wind.
export function hoverReference(state) {
  const p = state?.practice;
  const v = state?.vehicle;
  if (!p || !v) return null;
  const sin = Math.sin(v.yaw_rad);
  const cos = Math.cos(v.yaw_rad);
  const body = (e, n) => ({ x: e * cos - n * sin, y: -e * sin - n * cos });
  const drift = body(v.velocity_x_mps * KT, v.velocity_z_mps * KT);
  const pad = body(p.pad_east_m, p.pad_north_m);
  const distance = Math.hypot(pad.x, pad.y);
  const speed = Math.hypot(drift.x, drift.y);
  const skid = Number.isFinite(p.skid_height_m) ? Math.max(0, p.skid_height_m * FT) : null;
  return {
    drift, speed, pad, distance, skid, circuit: circuitGoal(p),
    landed: canFinish(state) ? padPoints(p.last_pad_m) : null,
    vsi: v.vertical_speed_mps * FT * 60,
    lever: v.collective * 100,
    hold: p.hover_s, best: p.best_s, landings: p.landings,
  };
}

// New attempts always begin from the first interval. Award a tier only
// after the physics clock has credited one uninterrupted hover.
export function hoverGoal(best) {
  const targets = [5, 15, 30];
  const tier = hover_tier(Math.floor(Math.min(30, Math.max(0, best)) * 1000));
  return { tier, next: targets[tier] };
}

// Both personal bests must come from the current free-flight session.
export function circuitGoal(p) {
  const cm = p.landings > 0 && padPoints(p.best_pad_m) !== null
    ? Math.min(1100, Math.round(p.best_pad_m * 100)) : -1;
  const ms = Math.floor(Math.min(30, Math.max(0, p.best_s)) * 1000);
  const rank = circuit_rank(ms, cm);
  const medal = ["", "Bronze", "Silver", "Gold"][rank];
  const target = [5, 15, 30][rank];
  const radius = [5, 3, 1][rank];
  return { rank, medal, target, radius, ready: rank === 3 || ms >= target * 1000 };
}

export function circuitCue(m) {
  const goal = m.circuit;
  if (goal.rank === 3) return m.landed == null ? "GOLD · LAND TO LOG" : "GOLD · PAUSE TO LOG";
  if (goal.ready) return "LAND WITHIN " + goal.radius + " m";
  if (m.skid == null) return "FIND THE PAD";
  if (m.skid < 3) return "LIFT TO 3–30 ft";
  if (m.skid > 30) return "DESCEND TO 30 ft";
  if (m.speed > 1) return "DRIFT ≤ 1 kt";
  if (Math.abs(m.vsi) > 50) return m.vsi < 0 ? "SLOW DESCENT" : "SLOW CLIMB";
  return "HOLD " + goal.target + " s";
}

const mono = 'ui-monospace, "SFMono-Regular", Menlo, monospace';
export function drawHoverReference(ctx, model, { width, height, pixelRatio = 1 }, fine) {
  if (!model) return;
  const { drift, pad, speed, distance, skid, lever, hold, best, landings } = model;
  const green = "#88f9af", white = "#fff8e8", gold = "#ffd08a";
  const compact = height < 510 || width < 500;
  const w = compact ? 197 : 242;
  const h = compact ? 88 : 109;
  const { rank, target, ready, radius } = model.circuit;
  ctx.save();
  ctx.setTransform(pixelRatio, 0, 0, pixelRatio, 0, 0);
  ctx.translate(Math.round((width - w) / 2), height - h - (compact ? 8 : 22));
  ctx.fillStyle = "rgba(7,19,21,.88)";
  ctx.fillRect(0, 0, w, h);
  const barY = -42;
  ctx.fillRect(0, barY, w, -barY);
  ctx.fillStyle = "#314d4c";
  ctx.fillRect(0, -3, w, 3);
  ctx.fillStyle = ready ? gold : green;
  ctx.fillRect(0, -3, ready ? w : w * Math.min(1, hold / target), 3);
  ctx.font = `700 ${compact ? 11 : 12}px ${mono}`;
  ctx.textAlign = "left";
  ctx.textBaseline = "middle";
  ctx.fillText(circuitCue(model), 9, -13);
  ctx.fillStyle = white;
  const title = rank === 3 ? "PRECISION GOLD"
    : ["BRONZE","SILVER","GOLD"][rank] + "  " + target + "s / " + radius + "m";
  ctx.fillText(model.landed == null ? title : "PAD " + model.landed + " · PAUSE TO LOG", 9, -31);
  for (let i = 0; i < 3; i++) {
    ctx.fillStyle = i < rank ? gold : "#486865";
    ctx.fillRect(w - 49 + 14 * i, -35, 10, 8);
  }
  const rad = compact ? 30 : 39;
  const line = (x1, y1, x2, y2, colour, thickness = 1) => {
    ctx.strokeStyle = colour; ctx.lineWidth = thickness;
    ctx.beginPath(); ctx.moveTo(x1, y1); ctx.lineTo(x2, y2); ctx.stroke();
  };
  ctx.save();
  ctx.translate(h / 2, h / 2);
  for (const scale of [1, 0.5]) {
    ctx.strokeStyle = scale === 1 ? "#638581" : green;
    ctx.lineWidth = 1;
    ctx.beginPath(); ctx.arc(0, 0, rad * scale, 0, 2 * Math.PI); ctx.stroke();
  }
  // Pad square uses 10 m at full scale. Match the scoring radius in that scale.
  ctx.strokeStyle = gold;
  ctx.beginPath(); ctx.arc(0, 0, rad * (radius ?? 1) / 10, 0, 2 * Math.PI); ctx.stroke();
  line(-rad, 0, rad, 0, "#658585");
  line(0, -rad, 0, rad, "#658585");
  // Hollow amber square is the pad, pegged at the rim beyond 10 metres.
  const m = rad / Math.max(10, distance);
  ctx.strokeStyle = gold;
  ctx.lineWidth = 2;
  ctx.strokeRect(pad.x * m - 4, pad.y * m - 4, 8, 8);
  // A filled dot is drift. Inner circle 1 kt, outer 2 kt, actual speed always numeric.
  const k = rad / Math.max(2, speed);
  const x = drift.x * k, y = drift.y * k;
  line(0, 0, x, y, white, 2);
  ctx.fillStyle = white;
  ctx.beginPath(); ctx.arc(x, y, 3.5, 0, 2 * Math.PI); ctx.fill();
  ctx.restore();
  ctx.textBaseline = "middle";
  ctx.font = `600 ${compact ? 11 : 13}px ${mono}`;
  const rows = [
    ["Pad", distance < 10 ? distance.toFixed(1) + " m" : distance < 1000 ? `${distance.toFixed(0)} m` : `${(distance / 1852).toFixed(1)} NM`, gold],
    ["Drift", `${speed.toFixed(1)} kt`, speed <= 1 ? green : gold],
    ["Skids", skid === null ? "—" : `${skid.toFixed(1)} ft`, white],
    ["VSI", Math.round(model.vsi) + " fpm", Math.abs(model.vsi) <= 50 ? green : gold],
    [fine ? "Fine" : "Lever", `${lever.toFixed(1)}%`, fine ? gold : white],
    hold > 0 ? ["Hover", `${hold.toFixed(1)} s`, green]
      : best > 0 ? ["Best", `${best.toFixed(1)} s`, green] : ["Landings", String(landings), green],
  ];
  rows.forEach(([label, value, color], i) => {
    const y = 5 + (i + 0.5) * (h - 10) / rows.length;
    ctx.fillStyle = color;
    const room = w - h - 12;
    const needed = ctx.measureText(label).width + ctx.measureText(value).width;
    ctx.save();
    if (needed > room) ctx.font = `600 ${(compact ? 11 : 13) * room / needed}px ${mono}`;
    ctx.textAlign = "left"; ctx.fillText(label, h - 2, y);
    ctx.textAlign = "right"; ctx.fillText(value, w - 9, y);
    ctx.restore();
  });
  ctx.restore();
}
