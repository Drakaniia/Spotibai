import { BANDS, stepSpring } from "$lib/audio/levels";
import type { SpectrumLevels } from "$lib/audio/spectrum";
import type { SpectrumStyle } from "$lib/state/settings.svelte";

/**
 * Turns the analyzer's levels into SVG path data for every visualizer style. Each draw yields
 * three layers (back, middle, front) so CSS owns the colours; bars and dots are stroked
 * round-capped lines, waves and mirror are filled shapes.
 */

/** Where a box draws: a pixel size, a centre line or a floor, and a size multiplier. */
export interface SpectrumBox {
  width: number;
  height: number;
  anchor: "center" | "bottom";
  /** 1 at seek-bar size; geometry (pitch, dot size, wave amplitude) grows with it. */
  scale: number;
  /** 0..1 multiplier on every level; the seek bar flattens to ~0 while dragging. */
  gain: number;
  /** Seek-track thickness the waves sit on; 0 when there is no track. */
  trackH: number;
}

// Column pitch and stroke width at scale 1 (seek bar).
const GEOMETRY: Record<
  Exclude<SpectrumStyle, "waves">,
  { pitch: number; stroke: number }
> = {
  bars: { pitch: 5, stroke: 2.5 },
  dots: { pitch: 5, stroke: 3 },
  mirror: { pitch: 6, stroke: 0 },
};
// Back, middle, front wave layers: [wavelength px, amplitude px, period s, phase offset, edge].
const WAVES = [
  [160, 13, 2.4, 2.2, 1.8],
  [125, 10, 1.8, 1.2, 1.8],
  [95, 7.5, 1.3, 0, 1.0],
] as const;
// Every wave period divides this, so wrapping the clock never jumps a wave.
const CLOCK_WRAP = 93.6;
const IDLE = 0.04;

export function wavePhase(seconds: number, periodSeconds: number): number {
  const cycles = seconds / periodSeconds;
  return (cycles - Math.floor(cycles)) * 2 * Math.PI;
}

function smootherstep(c: number): number {
  if (c <= 0) return 0;
  if (c >= 1) return 1;
  return c * c * c * (c * (c * 6 - 15) + 10);
}

export function strokeWidth(style: SpectrumStyle, scale: number): number {
  return style === "waves" ? 0 : GEOMETRY[style].stroke * scale;
}

export function columnCount(
  style: SpectrumStyle,
  box: Pick<SpectrumBox, "width" | "scale">,
): number {
  if (style === "waves" || box.width <= 0) return 0;
  return Math.max(
    1,
    Math.floor(box.width / (GEOMETRY[style].pitch * box.scale)),
  );
}

/**
 * Per-consumer motion: macro springs for the waves, and fast-attack / slow-release columns
 * with decaying peaks for the other styles. Kept across draws so position reports don't reset it.
 */
export class SpectrumMotion {
  readonly low: [number, number] = [0, 0];
  readonly mid: [number, number] = [0, 0];
  readonly high: [number, number] = [0, 0];
  clock = 0;
  cols = new Float32Array(0);
  peaks = new Float32Array(0);
  #pace = 0;
  #seeded = false;

  step(lvl: SpectrumLevels | null, dt: number, columns: number): void {
    if (this.cols.length !== columns) {
      this.cols = new Float32Array(columns);
      this.peaks = new Float32Array(columns);
    }
    const tLow = lvl?.tLow ?? 0;
    const tMid = lvl?.tMid ?? 0;
    const tHigh = lvl?.tHigh ?? 0;
    if (!this.#seeded) {
      this.low[0] = tLow;
      this.mid[0] = tMid;
      this.high[0] = tHigh;
      this.#seeded = true;
    }
    if (dt <= 0) return;

    stepSpring(this.low, tLow, dt, 14, 26);
    stepSpring(this.mid, tMid, dt, 14, 26);
    stepSpring(this.high, tHigh, dt, 14, 26);
    this.#pace += ((lvl?.pace ?? 0) - this.#pace) * (1 - Math.exp(-dt / 0.4));
    this.clock = (this.clock + dt * (0.3 + this.#pace * 1.3)) % CLOCK_WRAP;

    const bands = lvl?.bands;
    const rise = 1 - Math.exp(-dt / 0.03);
    const fall = 1 - Math.exp(-dt / 0.16);
    const ripple = wavePhase(this.clock, 1.3);
    for (let i = 0; i < columns; i++) {
      let target = IDLE;
      if (bands) {
        // Bass on the left; neighbouring bands blend so columns don't step in blocks.
        const u = ((i + 0.5) / columns) * (BANDS - 1);
        const b = Math.floor(u);
        const f = u - b;
        const v = bands[b] * (1 - f) + bands[Math.min(BANDS - 1, b + 1)] * f;
        target = Math.max(IDLE, v * (0.8 + 0.2 * Math.sin(i * 0.7 - ripple)));
      }
      const cur = this.cols[i];
      this.cols[i] = cur + (target - cur) * (target > cur ? rise : fall);
      this.peaks[i] = Math.max(this.cols[i], this.peaks[i] - dt * 0.5);
    }
  }
}

function wavePath(
  box: SpectrumBox,
  layer: number,
  m: SpectrumMotion,
  level: number,
): string {
  const span = box.width;
  if (span <= 2) return "";
  const [wl, ampBase, period, offset, edge] = WAVES[layer];
  const mid = box.anchor === "center" ? box.height / 2 : box.height;
  const r = box.trackH / 2;
  const topY = mid - r;
  const amp = ampBase * box.scale * box.gain * (0.18 + level * 1.2);
  const k = (2 * Math.PI) / (wl * Math.sqrt(box.scale));
  const phase = wavePhase(m.clock, period) + offset;
  const transition = Math.min(48 * box.scale, span * 0.18);
  const invTransition = transition > 0 ? 1 / transition : 0;
  const step = 2 * Math.max(1, Math.round(box.scale / 2));
  const fillToBottom = layer === 2 && box.anchor === "center";

  const baseY = (x: number) => {
    const d = Math.min(x, span - x);
    return d >= r
      ? topY
      : mid - Math.sqrt(Math.max(0, r * r - (r - d) * (r - d)));
  };

  let path = `M0 ${mid}`;
  for (let x = step; x < span; x += step) {
    const env =
      invTransition > 0
        ? smootherstep(x * invTransition * edge) *
          smootherstep((span - x) * invTransition * edge)
        : 1;
    const y = baseY(x) - (0.5 + 0.5 * Math.sin(x * k - phase)) * amp * env;
    path += `L${x} ${y.toFixed(2)}`;
  }
  path += `L${span.toFixed(1)} ${mid}`;
  for (let bx = Math.floor(span - step); bx > 0; bx -= step) {
    const top = baseY(bx);
    path += `L${bx} ${(fillToBottom ? 2 * mid - top : top).toFixed(2)}`;
  }
  return `${path}Z`;
}

/** Stroked vertical line per column; peaks ride above as dots when anchored to the floor. */
function barPaths(
  box: SpectrumBox,
  m: SpectrumMotion,
): [string, string, string] {
  const n = m.cols.length;
  const sw = strokeWidth("bars", box.scale);
  const pitch = box.width / n;
  const room = Math.max(0, box.height - sw);
  let bars = "";
  let peaks = "";
  for (let i = 0; i < n; i++) {
    const x = ((i + 0.5) * pitch).toFixed(1);
    const len = Math.max(0.01, m.cols[i] * box.gain * room);
    if (box.anchor === "center") {
      const cy = box.height / 2;
      bars += `M${x} ${(cy - len / 2).toFixed(2)}V${(cy + len / 2).toFixed(2)}`;
    } else {
      const y0 = box.height - sw / 2;
      bars += `M${x} ${y0.toFixed(2)}V${(y0 - len).toFixed(2)}`;
      const py =
        y0 - Math.max(len + sw * 1.5, m.peaks[i] * box.gain * room + sw * 1.5);
      peaks += `M${x} ${py.toFixed(2)}h0.01`;
    }
  }
  return ["", peaks, bars];
}

/** A column of dots per band slot: lit ones to the front layer, the rest dim behind. */
function dotPaths(
  box: SpectrumBox,
  m: SpectrumMotion,
): [string, string, string] {
  const n = m.cols.length;
  const sw = strokeWidth("dots", box.scale);
  const pitchX = box.width / n;
  const pitchY = sw * 1.5;
  const rows = Math.max(1, Math.floor((box.height - sw) / pitchY) + 1);
  let lit = "";
  let dim = "";
  for (let i = 0; i < n; i++) {
    const x = ((i + 0.5) * pitchX).toFixed(1);
    const v = m.cols[i] * box.gain;
    if (box.anchor === "center") {
      const half = Math.floor((rows - 1) / 2);
      const on = Math.round(v * half);
      const cy = box.height / 2;
      for (let j = -half; j <= half; j++) {
        const d = `M${x} ${(cy + j * pitchY).toFixed(2)}h0.01`;
        if (Math.abs(j) <= on) lit += d;
        else dim += d;
      }
    } else {
      const on = Math.max(1, Math.round(v * rows));
      for (let j = 0; j < rows; j++) {
        const d = `M${x} ${(box.height - sw / 2 - j * pitchY).toFixed(2)}h0.01`;
        if (j < on) lit += d;
        else dim += d;
      }
    }
  }
  return [dim, "", lit];
}

/** A smooth outline mirrored about the centre line; the slower peaks trail behind as a glow. */
function mirrorPath(box: SpectrumBox, values: Float32Array): string {
  const n = values.length;
  if (n === 0 || box.width <= 2) return "";
  const cy = box.anchor === "center" ? box.height / 2 : box.height;
  const half = box.anchor === "center" ? box.height / 2 : box.height;
  const pitch = box.width / n;
  const pts: [number, number][] = [[0, 0]];
  for (let i = 0; i < n; i++)
    pts.push([(i + 0.5) * pitch, values[i] * box.gain * half]);
  pts.push([box.width, 0]);

  // Quadratic curves through midpoints keep the outline smooth without overshoot.
  const edge = (sign: 1 | -1, list: [number, number][]) => {
    let d = "";
    for (let i = 1; i < list.length - 1; i++) {
      const [x, h] = list[i];
      const [nx, nh] = list[i + 1];
      d += `Q${x.toFixed(1)} ${(cy - sign * h).toFixed(2)} ${((x + nx) / 2).toFixed(1)} ${(cy - (sign * (h + nh)) / 2).toFixed(2)}`;
    }
    const [lx, lh] = list[list.length - 1];
    return `${d}L${lx.toFixed(1)} ${(cy - sign * lh).toFixed(2)}`;
  };
  const back = [...pts].reverse();
  return `M0 ${cy}${edge(1, pts)}${box.anchor === "center" ? edge(-1, back) : `L0 ${cy}`}Z`;
}

/** Path data for the back, middle and front layers of one frame. */
export function spectrumShapes(
  style: SpectrumStyle,
  box: SpectrumBox,
  m: SpectrumMotion,
): [string, string, string] {
  switch (style) {
    case "waves":
      return [
        wavePath(box, 0, m, m.low[0]),
        wavePath(box, 1, m, m.mid[0]),
        wavePath(box, 2, m, m.high[0]),
      ];
    case "bars":
      return barPaths(box, m);
    case "dots":
      return dotPaths(box, m);
    case "mirror":
      return [mirrorPath(box, m.peaks), "", mirrorPath(box, m.cols)];
  }
}

/** A square SVG of `size`, with columns rising outward from a circle of `radius` by up to `room`. */
export interface RingBox {
  size: number;
  radius: number;
  room: number;
  scale: number;
}

// Back, middle, front ring waves: [lobes, period s, phase offset]. Whole lobes close the loop.
const RING_WAVES = [
  [5, 2.4, 2.2],
  [7, 1.8, 1.2],
  [9, 1.3, 0],
] as const;
const RING_WAVE_STEPS = 120;

/** Columns for half the ring; the other half mirrors it, so the bass meets at the top. */
export function ringColumns(style: SpectrumStyle, box: RingBox): number {
  return columnCount(style, { width: Math.PI * box.radius, scale: box.scale });
}

/** The same styles as spectrumShapes, wrapped around a circle. */
export function ringShapes(
  style: SpectrumStyle,
  box: RingBox,
  m: SpectrumMotion,
): [string, string, string] {
  const c = box.size / 2;
  const xy = (a: number, r: number): [number, number] => [
    c + Math.cos(a) * r,
    c + Math.sin(a) * r,
  ];
  const pt = (a: number, r: number) =>
    xy(a, r)
      .map((v) => v.toFixed(1))
      .join(" ");
  // Filled styles cut the base circle out (fill-rule evenodd) so the art shows through.
  const r = box.radius.toFixed(1);
  const hole = `M${pt(0, box.radius)}A${r} ${r} 0 1 0 ${pt(Math.PI, box.radius)}A${r} ${r} 0 1 0 ${pt(0, box.radius)}Z`;

  if (style === "waves") {
    const levels = [m.low[0], m.mid[0], m.high[0]];
    const layer = (i: number) => {
      const [lobes, period, offset] = RING_WAVES[i];
      const amp = box.room * 0.5 * Math.min(1, 0.18 + levels[i] * 1.2);
      const phase = wavePhase(m.clock, period) + offset;
      let d = "";
      for (let s = 0; s < RING_WAVE_STEPS; s++) {
        const a = (s / RING_WAVE_STEPS) * 2 * Math.PI;
        d += `${s ? "L" : "M"}${pt(a, box.radius + (0.5 + 0.5 * Math.sin(lobes * a - phase)) * amp)}`;
      }
      return `${d}Z${hole}`;
    };
    return [layer(0), layer(1), layer(2)];
  }

  const n = m.cols.length;
  const slots = n * 2;
  if (n === 0) return ["", "", ""];
  const angle = (j: number) => -Math.PI / 2 + ((j + 0.5) / slots) * 2 * Math.PI;
  const col = (j: number) => (j < n ? j : slots - 1 - j);

  if (style === "mirror") {
    // Quadratic curves through midpoints, as mirrorPath, closed around the circle.
    const outline = (values: Float32Array) => {
      const p = (j: number) =>
        xy(angle(j % slots), box.radius + values[col(j % slots)] * box.room);
      const [px, py] = p(slots - 1);
      const [qx, qy] = p(0);
      let d = `M${((px + qx) / 2).toFixed(1)} ${((py + qy) / 2).toFixed(1)}`;
      for (let j = 0; j < slots; j++) {
        const [x, y] = p(j);
        const [nx, ny] = p(j + 1);
        d += `Q${x.toFixed(1)} ${y.toFixed(1)} ${((x + nx) / 2).toFixed(1)} ${((y + ny) / 2).toFixed(1)}`;
      }
      return `${d}Z${hole}`;
    };
    return [outline(m.peaks), "", outline(m.cols)];
  }

  const sw = strokeWidth(style, box.scale);
  const r0 = box.radius + sw / 2;
  let back = "";
  let middle = "";
  let front = "";
  for (let j = 0; j < slots; j++) {
    const a = angle(j);
    const v = m.cols[col(j)];
    if (style === "bars") {
      const len = Math.max(0.01, v * box.room);
      front += `M${pt(a, r0)}L${pt(a, r0 + len)}`;
      middle += `M${pt(a, r0 + Math.max(len, m.peaks[col(j)] * box.room) + sw * 1.5)}h0.01`;
    } else {
      const pitch = sw * 1.5;
      const rows = Math.max(1, Math.floor(box.room / pitch) + 1);
      const on = Math.max(1, Math.round(v * rows));
      for (let row = 0; row < rows; row++) {
        const d = `M${pt(a, r0 + row * pitch)}h0.01`;
        if (row < on) front += d;
        else back += d;
      }
    }
  }
  return [back, middle, front];
}
