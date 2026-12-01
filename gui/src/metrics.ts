// Text measurement for the visualizer layout: the Rust side lays out node boxes with these widths, and the SVG
// renders labels in the same font, so boxes fit their text (Java uses Artist's font metrics the same way).
import type { MetricsDto } from "./backend";

/** The font the graph view draws labels with (size comes from the paint ops: 12 px × graph scale). */
export const GRAPH_FONT = `"Segoe UI", system-ui, sans-serif`;

/** Characters measured individually; anything else uses the width of "n". */
function measuredChars(): string[] {
  const out: string[] = [];
  const ranges: [number, number][] = [[0x20, 0x7e], [0xa0, 0x17f], [0x391, 0x3c9], [0x2190, 0x21ff], [0x2200, 0x22ff]];
  for (const [a, b] of ranges) for (let c = a; c <= b; c++) out.push(String.fromCodePoint(c));
  return out;
}

export function measureTextMetrics(): MetricsDto {
  const canvas = document.createElement("canvas");
  const ctx = canvas.getContext("2d");
  if (!ctx) throw new Error("no 2d canvas");
  const table = (bold: boolean) => {
    ctx.font = `${bold ? "bold " : ""}12px ${GRAPH_FONT}`;
    const m: Record<string, number> = {};
    for (const ch of measuredChars()) m[ch] = ctx.measureText(ch).width;
    return { m, fallback: ctx.measureText("n").width };
  };
  const plain = table(false);
  const bold = table(true);
  ctx.font = `12px ${GRAPH_FONT}`;
  const probe = ctx.measureText("MgÅ|");
  return {
    ascent: probe.fontBoundingBoxAscent ?? 12,
    descent: probe.fontBoundingBoxDescent ?? 4,
    plain: plain.m,
    bold: bold.m,
    fallback_plain: plain.fallback,
    fallback_bold: bold.fallback,
  };
}
