// Pure formatting of analyzer results (no DOM), so it can be unit-tested and reused by UI tests.
import type { CommandDto, RunDto } from "./backend";

/** The verdict sentence of Java's SimpleReporter ("Instance found. Predicate is consistent, as expected."). */
export function verdict(cmd: CommandDto, sat: boolean): string {
  const chk = cmd.kind === "check";
  let s = sat
    ? `${chk ? "Counterexample" : "Instance"} found. ${chk ? "Assertion is invalid" : "Predicate is consistent"}`
    : `No ${chk ? "counterexample" : "instance"} found. ${chk ? "Assertion may be valid" : "Predicate may be inconsistent"}`;
  // SimpleReporter: for SAT, expects 0 is contrary and 1 as expected; for UNSAT the other way round
  if (cmd.expects === (sat ? 0 : 1)) s += ", contrary to expectation";
  else if (cmd.expects === (sat ? 1 : 0)) s += ", as expected";
  return s + ".";
}

export function timing(r: RunDto): string {
  return `translate ${r.translate_ms.toFixed(0)} ms, solve ${r.solve_ms.toFixed(0)} ms`;
}

/** One state of an instance as text: `this/Book = {Book$0}`, `this/Book.addr = {Book$0->Name$0->Addr$0}`. */
export function stateText(state: Record<string, string[][]>): string {
  const keys = Object.keys(state).sort((a, b) => rank(a) - rank(b) || (a < b ? -1 : a > b ? 1 : 0));
  return keys
    .map((k) => {
      const name = k.startsWith("skolem:") ? k.slice("skolem:".length) : k;
      const tuples = state[k].map((t) => t.join("->"));
      return `${name} = {${tuples.join(", ")}}`;
    })
    .join("\n");
}

function rank(key: string): number {
  if (key.startsWith("skolem:")) return 2;
  return key.includes(".") ? 1 : 0;
}

/** Label of state `i` of a trace; the state the trace loops back to is marked "(loop)". */
export function stateLabel(i: number, loopState: number, traceLength: number): string {
  return traceLength > 1 && i === loopState ? `${i} (loop)` : `${i}`;
}
