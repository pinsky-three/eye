import {
  button,
  dayNumber,
  el,
  input,
  isoDate,
  select,
  showDate,
  text,
  type ChartState,
} from "./model.js";

const kinds: Record<string, string> = {
  Price: "Price move",
  Reversal: "Phase reversal",
  Correlation: "Correlation shift",
  Coherence: "Coherence",
  Landmark: "Cycle landmark",
  Calendar: "Calendar",
  Filing: "SEC filing",
  Headline: "Headline",
};
interface Observation {
  kind: string;
  date: string;
  title: string;
  source: string;
  detail: string;
  url: string;
  id: string;
}
export interface EventUpdate {
  rows: Observation[];
  pending: boolean;
}

export class EventList {
  private rows: Observation[] = [];
  private pending = true;
  private filtered: Observation[] = [];
  private cursor = 0;
  private state?: ChartState;
  private marked = new Set([
    "Price",
    "Reversal",
    "Correlation",
    "Coherence",
    "Calendar",
  ]);
  private selectedId = "";
  private markerKey = "";
  constructor(
    private inspect: (day: string) => void,
    private open: () => void,
  ) {
    select("event-kind").add(new Option("All types", ""));
    select("event-source").add(new Option("All sources", ""));
    for (const [key, name] of Object.entries(kinds)) {
      select("event-kind").add(new Option(name, key));
      const label = document.createElement("label");
      const check = document.createElement("input");
      label.className = "check";
      check.type = "checkbox";
      check.checked = this.marked.has(key);
      check.onchange = () => {
        if (check.checked) this.marked.add(key);
        else this.marked.delete(key);
        this.markers();
      };
      label.append(check, name);
      el("marker-kinds").append(label);
    }
    for (const id of [
      "event-kind",
      "event-source",
      "event-search",
      "event-from",
      "event-to",
    ]) {
      el(id).addEventListener("input", () => {
        this.cursor = 0;
        this.render();
      });
    }
    el("prev-events").onclick = () => {
      this.cursor = Math.max(0, this.cursor - 20);
      this.render();
    };
    el("next-events").onclick = () => {
      this.cursor += 20;
      this.render();
    };
    const step = (toOlder: boolean) => {
      if (!this.state) return;
      const at = this.filtered.findIndex((r) => r.id === this.selectedId);
      const next =
        at >= 0
          ? this.filtered[at + (toOlder ? 1 : -1)]
          : toOlder
            ? this.filtered.find((r) => r.date <= this.state!.date)
            : [...this.filtered]
                .reverse()
                .find((r) => r.date >= this.state!.date);
      if (!next) return;
      this.cursor = Math.floor(this.filtered.indexOf(next) / 20) * 20;
      this.selectedId = next.id;
      this.inspect(next.date);
      this.render();
    };
    el("older-event").onclick = () => step(true);
    el("newer-event").onclick = () => step(false);
    el("nearby").onclick = () => {
      if (!this.state) return;
      const day = dayNumber(this.state.date);
      this.dates(isoDate(day - 3), isoDate(day + 3));
    };
    el("all-dates").onclick = () => this.dates("", "");
    new ResizeObserver(() => this.markers()).observe(el("markers"));
  }
  private dates(from: string, to: string) {
    input("event-from").value = from;
    input("event-to").value = to;
    this.cursor = 0;
    this.render();
  }
  private render() {
    const needle = input("event-search").value.trim().toLowerCase();
    const kind = select("event-kind").value,
      source = select("event-source").value;
    const from = input("event-from").value,
      to = input("event-to").value;
    const found = this.rows.filter(
      (r) =>
        (!kind || r.kind === kind) &&
        (!source || r.source === source) &&
        (!from || r.date >= from) &&
        (!to || r.date <= to) &&
        (!needle ||
          [r.title, r.detail, r.source]
            .join(" ")
            .toLowerCase()
            .includes(needle)),
    );
    this.filtered = found;
    const selected = found.findIndex((r) => r.id === this.selectedId);
    el<HTMLButtonElement>("older-event").disabled =
      !found.length || selected === found.length - 1;
    el<HTMLButtonElement>("newer-event").disabled =
      !found.length || selected === 0;
    this.cursor = Math.min(
      this.cursor,
      Math.max(0, Math.floor((found.length - 1) / 20) * 20),
    );
    el<HTMLButtonElement>("prev-events").disabled = this.cursor === 0;
    el<HTMLButtonElement>("next-events").disabled =
      this.cursor + 20 >= found.length;
    const range = found.length
      ? this.cursor +
        1 +
        "–" +
        Math.min(this.cursor + 20, found.length) +
        " of " +
        found.length
      : "No matching events";
    text(el("result-count"), this.pending ? range + " · loading" : range);
    const rows = found.slice(this.cursor, this.cursor + 20).map((r) => {
      const article = document.createElement("article");
      article.className = "event-item";
      const date = document.createElement("small");
      date.textContent =
        showDate(r.date) + " · " + kinds[r.kind] + " · " + r.source;
      const title = button(r.title, () => {
        this.selectedId = r.id;
        this.inspect(r.date);
        this.render();
      });
      title.setAttribute("aria-pressed", String(r.id === this.selectedId));
      const detail = document.createElement("p");
      detail.textContent = r.detail;
      article.append(date, title, detail);
      if (/^https?:\/\//i.test(r.url)) {
        const a = document.createElement("a");
        a.href = r.url;
        a.rel = "noopener noreferrer";
        a.target = "_blank";
        a.textContent = "Open source";
        article.append(a);
      }
      return article;
    });
    el("results").replaceChildren(...rows);
  }
  private markers() {
    const area = el("markers"),
      state = this.state;
    if (!state || !area.clientWidth) return;
    const start = dayNumber(state.from),
      span = Math.max(1, dayNumber(state.to) - start),
      bins = Math.max(1, Math.floor(area.clientWidth / 38));
    const groups = new Map<number, Observation[]>();
    for (const r of this.rows) {
      if (r.date < state.from || r.date > state.to || !this.marked.has(r.kind))
        continue;
      const at = Math.min(
        bins - 1,
        Math.floor(((dayNumber(r.date) - start) / span) * bins),
      );
      const group = groups.get(at);
      if (group) group.push(r);
      else groups.set(at, [r]);
    }
    area.replaceChildren(
      ...Array.from(groups, ([i, list]) => {
        const b = button(list.length > 1 ? String(list.length) : "●", () => {
          select("event-kind").value = "";
          select("event-source").value = "";
          input("event-search").value = "";
          this.dates(list[list.length - 1].date, list[0].date);
          this.inspect(list[0].date);
          this.open();
        });
        b.style.left = ((i + 0.5) / bins) * 100 + "%";
        b.title = list[0].date + " · " + list[0].title;
        b.setAttribute("aria-label", b.title);
        return b;
      }),
    );
  }
  updateState(state: ChartState) {
    if (
      this.state &&
      (this.state.selected !== state.selected ||
        this.state.period !== state.period ||
        this.state.cycles !== state.cycles ||
        this.state.benchmark !== state.benchmark)
    ) {
      this.selectedId = "";
      this.update({ rows: [], pending: true });
    }
    this.state = state;
    const key = state.from + "/" + state.to;
    if (this.markerKey !== key) {
      this.markerKey = key;
      this.markers();
    }
  }
  update(data: EventUpdate) {
    this.pending = data.pending;
    this.rows = data.rows.sort(
      (a, b) => b.date.localeCompare(a.date) || a.id.localeCompare(b.id),
    );
    const sources = select("event-source"),
      was = sources.value;
    sources.replaceChildren(
      new Option("All sources", ""),
      ...Array.from(new Set(this.rows.map((r) => r.source)))
        .sort()
        .map((s) => new Option(s, s)),
    );
    if (Array.from(sources.options).some((o) => o.value === was))
      sources.value = was;
    this.render();
    this.markers();
  }
}
