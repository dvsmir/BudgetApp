import type { Reason } from "./api";

/** The reasons of a value update, in the order the app offers them. */
export const REASONS: [Reason, string][] = [
  ["interest", "Interest"],
  ["dividend", "Dividend"],
  ["costs", "Costs"],
  ["market", "Market change"],
];

export const reasonName = (reason: Reason) => REASONS.find(([r]) => r === reason)![1];
