import {
  button,
  dayNumber,
  el,
  input,
  select,
  showDate,
  signed,
  text,
  type Asset,
  type Catalog,
  type ChartModule,
  type ChartState,
  type Send,
} from "./model.js";
import { timeline } from "./timeline.js";
import { EventList } from "./event-list.js";

type Panel = "compare" | "benchmark" | "events" | "view";
const titles: Record<Panel, string> = {
  compare: "Compare instruments",
  benchmark: "Benchmark",
  events: "Dates of interest",
  view: "Chart view",
};
const compact = matchMedia("(max-width:759px), (max-height:499px)");
const cover = matchMedia(
  "(min-width:366px) and (max-width:759px) and (min-aspect-ratio:59/100) and (min-height:530px)",
);

function instrument(asset: Asset) {
  const dot = document.createElement("span");
  dot.className = "dot";
  dot.style.backgroundColor = asset.color;
  const label = document.createElement("span");
  label.className = "instrument";
  const ticker = document.createElement("strong");
  ticker.textContent = asset.symbol;
  const name = document.createElement("small");
  name.textContent = asset.name;
  label.append(ticker, name);
  return { dot, label };
}

export function mountDashboard(engine: ChartModule, catalog: Catalog) {
  const send: Send = (type, value?: number | string | boolean | null) =>
    engine.chart_command(JSON.stringify({ type, value }));
  const workspace = el("workspace"),
    dialog = el<HTMLDialogElement>("panel");
  const prefs = [
    { watch: true, inspector: false, events: false, overview: true },
    { watch: false, inspector: false, events: false, overview: false },
  ];
  const prefsNow = () => prefs[Number(compact.matches)];
  const assets = catalog.assets,
    epoch = dayNumber(catalog.start);
  const dateBounds = (id: string) => {
    input(id).min = catalog.start;
    input(id).max = catalog.end;
  };
  for (const id of [
    "range-start",
    "range-end",
    "inspect-date",
    "event-from",
    "event-to",
  ])
    dateBounds(id);
  text(el("asset-count"), String(assets.length));
  text(
    el("years"),
    catalog.start.slice(0, 4) + " — " + catalog.end.slice(0, 4),
  );
  select("reference-select").add(new Option("None", ""));
  for (const [i, a] of assets.entries()) {
    const label = a.symbol + " · " + a.name;
    select("reference-select").add(new Option(label, String(i)));
    select("event-asset").add(new Option(label, String(i)));
  }
  for (const p of catalog.periods)
    select("period").add(new Option(p + " sessions", String(p)));
  for (const c of catalog.cycles)
    select("cycles").add(new Option(c + " cycles", String(c)));
  let current: ChartState | undefined,
    active: Panel | undefined,
    focused = false,
    subscribed = "off";
  const eventList = new EventList(
    (day) => send("inspect", day),
    () => open("events"),
  );
  function open(panel: Panel) {
    active = panel;
    for (const key of Object.keys(titles)) el(key).hidden = key !== panel;
    text(el("panel-title"), titles[panel]);
    if (!dialog.open) dialog.showModal();
    dialog.scrollTop = 0;
    if (panel === "compare") input("asset-search").focus();
    layout();
  }
  dialog.addEventListener("close", () => {
    active = undefined;
    layout();
  });
  dialog.addEventListener("click", (event) => {
    if (event.target === dialog) {
      const r = dialog.getBoundingClientRect();
      if (
        event.clientX < r.left ||
        event.clientX > r.right ||
        event.clientY < r.top ||
        event.clientY > r.bottom
      )
        dialog.close();
    }
  });
  el("close").onclick = () => dialog.close();
  function layout() {
    const p = prefsNow();
    for (const key of ["watch", "inspector", "events", "overview"] as const)
      input("show-" + key).checked = p[key];
    workspace.classList.toggle("watch", p.watch && !focused);
    workspace.classList.toggle("focus", focused);
    el("watchlist").hidden = !p.watch || focused;
    el("overview").hidden = !p.overview || focused;
    el("marker-strip").hidden = !p.events || focused;
    el("inspector").hidden = focused || !(p.inspector || current?.readout);
    el("exit-focus").hidden = !focused;
    const ranges = workspace.querySelector(".ranges")!,
      tools = workspace.querySelector(".tools")!,
      foot = workspace.querySelector(".chart-foot")!;
    if (cover.matches && ranges.parentNode !== tools) tools.append(ranges);
    if (!cover.matches && ranges.parentNode !== foot) foot.prepend(ranges);
    const needEvents =
      active === "events" ? "browse" : p.events && !focused ? "markers" : "off";
    if (needEvents !== subscribed) {
      subscribed = needEvents;
      send("events", needEvents);
    }
  }
  compact.addEventListener("change", layout);
  cover.addEventListener("change", layout);
  document
    .querySelectorAll<HTMLElement>("[data-dialog]")
    .forEach((b) => (b.onclick = () => open(b.dataset.dialog as Panel)));
  for (const key of ["watch", "inspector", "events", "overview"] as const)
    input("show-" + key).onchange = () => {
      prefsNow()[key] = input("show-" + key).checked;
      if (key === "inspector" && !prefsNow().inspector) send("dismissReading");
      layout();
    };
  el("focus").onclick = () => {
    focused = true;
    dialog.close();
    layout();
  };
  el("exit-focus").onclick = () => {
    focused = false;
    layout();
  };
  el("dismiss").onclick = () => {
    prefsNow().inspector = false;
    send("dismissReading");
    layout();
  };
  document
    .querySelectorAll<HTMLButtonElement>("[data-phase]")
    .forEach(
      (b) => (b.onclick = () => send("phase", b.dataset.phase === "true")),
    );
  document
    .querySelectorAll<HTMLButtonElement>("[data-range]")
    .forEach((b) => (b.onclick = () => send("range", Number(b.dataset.range))));
  document.querySelectorAll<HTMLButtonElement>("[data-action]").forEach(
    (b) =>
      (b.onclick = () => {
        const action = b.dataset.action;
        if (action === "zoom-in" || action === "zoom-out")
          send("zoom", action === "zoom-in" ? 1.4 : 1 / 1.4);
        if (action === "latest" || action === "reset") send(action);
      }),
  );
  select("reference-select").onchange = () => {
    const v = select("reference-select").value;
    send("benchmark", v === "" ? null : Number(v));
    dialog.close();
  };
  select("event-asset").onchange = () =>
    send("select", Number(select("event-asset").value));
  select("projection").onchange = () =>
    send("layers", select("projection").value === "layers");
  select("visibility").onchange = () =>
    send("visibility", select("visibility").value);
  for (const id of ["period", "cycles"] as const)
    select(id).onchange = () => send(id, Number(select(id).value));
  input("orbit").onchange = () => send("orbit", input("orbit").checked);
  const updateTimeline = timeline(send);
  input("inspect-date").onchange = () => {
    const e = input("inspect-date");
    if (e.value && e.validity.valid) send("inspect", e.value);
  };
  for (const [id, cmd] of [
    ["range-start", "start"],
    ["range-end", "end"],
  ] as const)
    input(id).onchange = () => {
      const e = input(id);
      if (e.value && e.validity.valid)
        send(cmd, dayNumber(e.value) - epoch + (cmd === "end" ? 1 : 0));
    };
  const watch = assets.map((a, i) => {
    const b = button("", () => send("select", i));
    b.className = "asset-row";
    const { dot, label } = instrument(a);
    const number = document.createElement("span");
    b.append(dot, label, number);
    el("watch-rows").append(b);
    return { b, number };
  });
  const compare = assets.map((a, i) => {
    const row = document.createElement("div");
    row.className = "asset-row";
    const { dot, label } = instrument(a);
    const title = button("", () => send("select", i));
    title.append(label);
    const toggle = button("Add", () => send("peer", i));
    toggle.className = "dialog-action";
    row.append(dot, title, toggle);
    el("compare-rows").append(row);
    return { row, toggle };
  });
  input("asset-search").oninput = () => {
    const query = input("asset-search").value.trim().toLowerCase();
    compare.forEach(
      ({ row }, i) =>
        (row.hidden = !(assets[i].symbol + " " + assets[i].name)
          .toLowerCase()
          .includes(query)),
    );
  };
  const quoted = (n: number | null, a: Asset) =>
    n == null
      ? "—"
      : n.toLocaleString("en-US", {
          minimumFractionDigits: a.category === "FX" ? 4 : 2,
          maximumFractionDigits: a.category === "FX" ? 4 : 2,
        });
  let legendKey = "",
    legendValues: HTMLElement[] = [];
  function render(s: ChartState) {
    current = s;
    const selected = assets[s.selected],
      row = s.rows[s.selected],
      raw = !s.phase && !s.layers && !s.peers.length;
    const val = (i: number) =>
      s.phase
        ? signed(s.rows[i].angle, "°", 1)
        : raw
          ? quoted(s.rows[i].close, assets[i])
          : signed(s.rows[i].change, "%");
    text(el("symbol"), selected.symbol);
    text(el("name"), selected.name);
    el("primary-dot").style.backgroundColor = selected.color;
    text(el("value"), val(s.selected));
    text(
      el("unit"),
      s.phase
        ? s.benchmark === null
          ? "cycle phase"
          : "relative phase"
        : raw
          ? selected.symbol === "PEN=X"
            ? "PEN per USD"
            : selected.currency
          : "window return",
    );
    text(
      el("reference"),
      s.benchmark === null
        ? ""
        : (s.phase ? "" : signed(s.gap, " pp") + " ") +
            "vs " +
            assets[s.benchmark].symbol,
    );
    text(
      el("as-of"),
      "As of " +
        showDate(s.date) +
        (s.phase ? " · " + s.period + " sessions × " + s.cycles : ""),
    );
    text(el("interval"), showDate(s.from) + " — " + showDate(s.to));
    text(el("column-unit"), s.phase ? "Phase at cursor" : "Window return");
    select("event-asset").value = String(s.selected);
    select("reference-select").value =
      s.benchmark === null ? "" : String(s.benchmark);
    text(
      el("benchmark-hint"),
      s.phase
        ? "Compare cycle timing at the selected period. Positive phase means the inspected asset leads."
        : "Compare returns over shared closing dates. The difference is shown in percentage points.",
    );
    for (const [key, v] of [
      ["projection", s.layers ? "layers" : "flat"],
      ["visibility", s.visibility],
      ["period", String(s.period)],
      ["cycles", String(s.cycles)],
    ])
      select(key).value = v;
    el("visibility-field").hidden = el("orbit-field").hidden = !s.layers;
    input("orbit").checked = s.orbit;
    document
      .querySelectorAll<HTMLElement>(".phase-only")
      .forEach((node) => (node.hidden = !s.phase));
    text(el("required"), s.required + " prior returns per estimate");
    input("inspect-date").value = s.date;
    input("range-start").value = s.from;
    input("range-end").value = s.to;
    updateTimeline(s);
    const observed = s.phase ? row.phaseDate : row.quoteDate;
    const metric = s.phase
      ? s.benchmark === null
        ? "Amplitude " + (row.level == null ? "—" : row.level.toFixed(3) + "%")
        : "Coherence " + (row.level?.toFixed(2) ?? "—")
      : quoted(row.close, selected) + " " + selected.currency;
    text(
      el("observation"),
      metric +
        (observed && observed !== s.date
          ? " · observed " + showDate(observed)
          : ""),
    );
    document
      .querySelectorAll<HTMLButtonElement>("[data-phase]")
      .forEach((b) =>
        b.setAttribute(
          "aria-pressed",
          String(b.dataset.phase === String(s.phase)),
        ),
      );
    document
      .querySelectorAll<HTMLButtonElement>("[data-range]")
      .forEach((b) =>
        b.setAttribute(
          "aria-pressed",
          String(Math.abs(s.span - (Number(b.dataset.range) || s.total)) < 0.5),
        ),
      );
    const group =
      s.layers && s.visibility === "all"
        ? assets.map((_, i) => i)
        : [s.selected, ...(s.layers && s.visibility === "solo" ? [] : s.peers)];
    const key = group.join(",");
    if (legendKey !== key) {
      legendKey = key;
      legendValues = [];
      el("legend").replaceChildren(
        ...group.map((i) => {
          const b = button("", () => send("select", i));
          const dot = document.createElement("span");
          dot.className = "dot";
          dot.style.backgroundColor = assets[i].color;
          const value = document.createElement("span");
          legendValues.push(value);
          b.append(dot, assets[i].symbol, value);
          return b;
        }),
      );
    }
    el("legend").hidden = group.length < 2;
    group.forEach((i, j) => {
      text(legendValues[j], val(i));
      legendValues[j].parentElement!.setAttribute(
        "aria-pressed",
        String(s.selected === i),
      );
    });
    watch.forEach(({ b, number }, i) => {
      text(
        number,
        s.phase
          ? signed(s.rows[i].angle, "°", 1)
          : signed(s.rows[i].change, "%"),
      );
      b.classList.toggle("selected", i === s.selected);
      b.setAttribute("aria-pressed", String(i === s.selected));
      const change = s.rows[i].change;
      number.classList.toggle(
        "gain",
        !s.phase && change !== null && change > 0,
      );
      number.classList.toggle(
        "loss",
        !s.phase && change !== null && change < 0,
      );
      const item = compare[i];
      item.row.classList.toggle("selected", i === s.selected);
      item.toggle.disabled = i === s.selected;
      text(
        item.toggle,
        i === s.selected
          ? "Inspecting"
          : s.peers.includes(i)
            ? "Remove"
            : "Add",
      );
      item.toggle.setAttribute(
        "aria-label",
        item.toggle.textContent + " " + assets[i].symbol,
      );
      item.toggle.setAttribute(
        "aria-pressed",
        String(i === s.selected || s.peers.includes(i)),
      );
    });
    eventList.updateState(s);
    layout();
  }
  engine.on_chart_update((topic, message) => {
    const payload = JSON.parse(message);
    if (topic === "chart") render(payload);
    else if (topic === "events") eventList.update(payload);
    else if (topic === "coverage") text(el("coverage"), payload.join(" · "));
  });
  layout();
}
