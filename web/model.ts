export interface Asset {
  symbol: string;
  name: string;
  currency: string;
  category: string;
  color: string;
}
export interface Catalog {
  assets: Asset[];
  start: string;
  end: string;
  periods: number[];
  cycles: number[];
}
export interface Reading {
  close: number | null;
  quoteDate: string | null;
  change: number | null;
  angle: number | null;
  level: number | null;
  phaseDate: string | null;
}
export interface ChartState {
  selected: number;
  peers: number[];
  phase: boolean;
  layers: boolean;
  benchmark: number | null;
  cycles: number;
  period: number;
  required: number;
  gap: number | null;
  readout: boolean;
  visibility: "solo" | "all" | "compared";
  orbit: boolean;
  left: number;
  span: number;
  total: number;
  from: string;
  to: string;
  date: string;
  rows: Reading[];
}
export interface ChartModule {
  chart_command(message: string): void;
  on_chart_update(callback: (topic: string, message: string) => void): void;
}
export type Send = (
  ...command:
    | [type: "dismissReading" | "reset" | "latest"]
    | [
        type:
          | "select"
          | "peer"
          | "period"
          | "cycles"
          | "range"
          | "zoom"
          | "panTo"
          | "start"
          | "end",
        value: number,
      ]
    | [type: "benchmark", value: number | null]
    | [type: "phase" | "layers" | "orbit", value: boolean]
    | [type: "events", value: "browse" | "markers" | "off"]
    | [type: "inspect" | "visibility", value: string]
) => void;
export function el<T extends HTMLElement = HTMLElement>(id: string): T {
  const element = document.getElementById(id);
  if (!element) throw new Error("Missing dashboard element " + id);
  return element as T;
}
export const input = (id: string) => el<HTMLInputElement>(id);
export const select = (id: string) => el<HTMLSelectElement>(id);
export const dayNumber = (date: string) =>
  Date.parse(date + "T00:00:00Z") / 86400000;
export const isoDate = (day: number) =>
  new Date(day * 86400000).toISOString().slice(0, 10);
const formatter = new Intl.DateTimeFormat("en-GB", {
  day: "2-digit",
  month: "short",
  year: "numeric",
  timeZone: "UTC",
});
export const showDate = (iso: string) =>
  formatter.format(new Date(iso + "T00:00:00Z"));
export const signed = (n: number | null, unit: string, digits = 2) =>
  n == null ? "—" : (n >= 0 ? "+" : "−") + Math.abs(n).toFixed(digits) + unit;
export function text(node: HTMLElement, value: string) {
  if (node.textContent !== value) node.textContent = value;
}
export function button(label: string, action: () => void) {
  const b = document.createElement("button");
  b.type = "button";
  b.textContent = label;
  b.onclick = action;
  return b;
}
