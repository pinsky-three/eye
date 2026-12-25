import { el, type Send, type ChartState } from "./model.js";

export function timeline(send: Send) {
  const track = el("track"),
    selection = el("selection");
  const handles = [
    ["start-handle", "start"],
    ["pan", "panTo"],
    ["end-handle", "end"],
  ] as const;
  let state: ChartState | undefined;
  const position = (command: string, s: ChartState) =>
    command === "end" ? s.left + s.span : s.left;
  for (const [id, command] of handles) {
    const handle = el(id);
    let drag:
      { pointer: number; x: number; base: number; scale: number } | undefined;
    handle.onpointerdown = (e) => {
      if (!state || e.button !== 0) return;
      drag = {
        pointer: e.pointerId,
        x: e.clientX,
        base: position(command, state),
        scale: state.total / track.clientWidth,
      };
      handle.setPointerCapture(e.pointerId);
    };
    handle.onpointermove = (e) => {
      if (drag && drag.pointer === e.pointerId)
        send(command, drag.base + (e.clientX - drag.x) * drag.scale);
    };
    handle.onlostpointercapture = () => {
      drag = undefined;
    };
    handle.onkeydown = (e) => {
      if (!state || !["ArrowLeft", "ArrowRight", "Home", "End"].includes(e.key))
        return;
      e.preventDefault();
      const amount = e.shiftKey ? 30 : 1;
      const next =
        e.key === "Home"
          ? 0
          : e.key === "End"
            ? state.total
            : position(command, state) +
              (e.key === "ArrowRight" ? amount : -amount);
      send(command, next);
    };
  }
  track.onclick = (e) => {
    if (!state || e.target !== track) return;
    const x =
      (e.clientX - track.getBoundingClientRect().left) / track.clientWidth;
    send("panTo", x * state.total - state.span / 2);
  };
  return (s: ChartState) => {
    state = s;
    selection.style.left = (s.left / s.total) * 100 + "%";
    selection.style.width = (s.span / s.total) * 100 + "%";
    for (const [id, command] of handles) {
      const h = el(id);
      h.setAttribute(
        "aria-valuemax",
        String(Math.round(command === "panTo" ? s.total - s.span : s.total)),
      );
      h.setAttribute("aria-valuenow", String(Math.round(position(command, s))));
      h.setAttribute(
        "aria-valuetext",
        command === "end"
          ? s.to
          : command === "start"
            ? s.from
            : s.from + " to " + s.to,
      );
    }
  };
}
