// Renders the visualizer's paint operations (harness/SCHEMA_VIZ.md, level "draw") as SVG.
// The ops are what Java's Graph.draw paints, in device coordinates; this is a 1:1 mapping (no layout here).

export type Seg = ["M" | "L", number, number] | ["Q", number, number, number, number] |
  ["C", number, number, number, number, number, number] | ["Z"];

export interface Stroke {
  width: number;
  cap: number; // java.awt.BasicStroke: 0 BUTT, 1 ROUND, 2 SQUARE
  join: number; // 0 MITER, 1 ROUND, 2 BEVEL
  miter: number;
  dash: number[] | null;
  phase: number;
}

export type DrawOp =
  | { op: "stroke_path"; color: string; stroke: Stroke; path: Seg[] }
  | { op: "fill_path"; color: string; path: Seg[] }
  | { op: "rect" | "fill_rect"; color: string; stroke?: Stroke; box: [number, number, number, number] }
  | { op: "round_rect" | "fill_round_rect"; color: string; stroke?: Stroke; box: [number, number, number, number]; arc: [number, number] }
  | { op: "line"; color: string; stroke: Stroke; from: [number, number]; to: [number, number] }
  | { op: "arc" | "fill_arc"; color: string; stroke?: Stroke; box: [number, number, number, number]; start: number; extent: number }
  | { op: "text"; color: string; text: string; at: [number, number]; bold: boolean; size: number }
  | { op: string; color: string };

export interface DrawList {
  scale: number;
  ops: DrawOp[];
}

const SVG_NS = "http://www.w3.org/2000/svg";
const CAPS = ["butt", "round", "square"];
const JOINS = ["miter", "round", "bevel"];

/** Number formatting: enough precision for sub-pixel paths, short output. */
function n(x: number): string {
  return Number.isInteger(x) ? String(x) : x.toFixed(3).replace(/0+$/, "").replace(/\.$/, "");
}

export function pathData(path: Seg[]): string {
  return path.map((s) => s[0] + (s.length > 1 ? " " + (s.slice(1) as number[]).map(n).join(" ") : "")).join(" ");
}

/** Java draws stroke widths and dashes in user space; the ops are in device space, so scale them. */
function strokeAttrs(s: Stroke, scale: number): Record<string, string> {
  const a: Record<string, string> = {
    fill: "none",
    "stroke-width": n(s.width * scale),
    "stroke-linecap": CAPS[s.cap] ?? "square",
    "stroke-linejoin": JOINS[s.join] ?? "miter",
    "stroke-miterlimit": n(s.miter),
  };
  if (s.dash && s.dash.length > 0) {
    a["stroke-dasharray"] = s.dash.map((d) => n(d * scale)).join(" ");
    if (s.phase) a["stroke-dashoffset"] = n(s.phase * scale);
  }
  return a;
}

/** Java arc angles: degrees counter-clockwise from 3 o'clock, y axis pointing down on screen. */
function arcPath(box: [number, number, number, number], start: number, extent: number, close: boolean): string {
  const [x, y, w, h] = box;
  const cx = x + w / 2, cy = y + h / 2, rx = w / 2, ry = h / 2;
  const p = (deg: number) => [cx + rx * Math.cos((deg * Math.PI) / 180), cy - ry * Math.sin((deg * Math.PI) / 180)];
  const [x0, y0] = p(start), [x1, y1] = p(start + extent);
  const large = Math.abs(extent) > 180 ? 1 : 0, sweep = extent > 0 ? 0 : 1;
  return `M ${n(x0)} ${n(y0)} A ${n(rx)} ${n(ry)} 0 ${large} ${sweep} ${n(x1)} ${n(y1)}` + (close ? ` L ${n(cx)} ${n(cy)} Z` : "");
}

export interface SvgOptions {
  width: number;
  height: number;
  fontFamily?: string;
  background?: string;
}

/** Builds the SVG markup string (no DOM needed: usable in tests and in the app). */
export function drawToSvg(list: DrawList, opt: SvgOptions): string {
  const font = opt.fontFamily ?? "system-ui, 'Segoe UI', sans-serif";
  const out: string[] = [];
  const attrs = (a: Record<string, string | number>) =>
    Object.entries(a).map(([k, v]) => `${k}="${escapeXml(String(v))}"`).join(" ");
  out.push(`<svg xmlns="${SVG_NS}" width="${n(opt.width)}" height="${n(opt.height)}" viewBox="0 0 ${n(opt.width)} ${n(opt.height)}">`);
  out.push(`<rect x="0" y="0" width="100%" height="100%" fill="${opt.background ?? "#ffffff"}"/>`);
  for (const o of list.ops) {
    const color = o.color;
    switch (o.op) {
      case "stroke_path": {
        const s = o as Extract<DrawOp, { op: "stroke_path" }>;
        out.push(`<path ${attrs({ d: pathData(s.path), stroke: color, ...strokeAttrs(s.stroke, list.scale) })}/>`);
        break;
      }
      case "fill_path": {
        const s = o as Extract<DrawOp, { op: "fill_path" }>;
        out.push(`<path ${attrs({ d: pathData(s.path), fill: color })}/>`);
        break;
      }
      case "rect":
      case "fill_rect":
      case "round_rect":
      case "fill_round_rect": {
        const r = o as { box: [number, number, number, number]; arc?: [number, number]; stroke?: Stroke; op: string };
        const [x, y, w, h] = r.box;
        const a: Record<string, string | number> = { x: n(x), y: n(y), width: n(w), height: n(h) };
        if (r.arc) {
          a.rx = n(r.arc[0] / 2);
          a.ry = n(r.arc[1] / 2);
        }
        Object.assign(a, r.op.startsWith("fill") ? { fill: color } : { stroke: color, ...strokeAttrs(r.stroke!, list.scale) });
        out.push(`<rect ${attrs(a)}/>`);
        break;
      }
      case "line": {
        const l = o as Extract<DrawOp, { op: "line" }>;
        out.push(`<line ${attrs({ x1: n(l.from[0]), y1: n(l.from[1]), x2: n(l.to[0]), y2: n(l.to[1]), stroke: color, ...strokeAttrs(l.stroke, list.scale) })}/>`);
        break;
      }
      case "arc":
      case "fill_arc": {
        const a = o as { box: [number, number, number, number]; start: number; extent: number; stroke?: Stroke; op: string };
        const fill = a.op === "fill_arc";
        const paint: Record<string, string> = fill ? { fill: color } : { stroke: color, ...strokeAttrs(a.stroke!, list.scale) };
        if (Math.abs(a.extent) >= 360) {
          const [x, y, w, h] = a.box;
          out.push(`<ellipse ${attrs({ cx: n(x + w / 2), cy: n(y + h / 2), rx: n(w / 2), ry: n(h / 2), ...paint })}/>`);
        } else {
          out.push(`<path ${attrs({ d: arcPath(a.box, a.start, a.extent, fill), ...paint })}/>`);
        }
        break;
      }
      case "text": {
        const t = o as Extract<DrawOp, { op: "text" }>;
        out.push(`<text ${attrs({ x: n(t.at[0]), y: n(t.at[1]), fill: color, "font-family": font, "font-size": n(t.size), "font-weight": t.bold ? "bold" : "normal" })} xml:space="preserve">${escapeXml(t.text)}</text>`);
        break;
      }
      default:
        out.push(`<!-- unsupported op ${escapeXml(o.op)} -->`);
    }
  }
  out.push("</svg>");
  return out.join("\n");
}

function escapeXml(s: string): string {
  return s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;");
}
