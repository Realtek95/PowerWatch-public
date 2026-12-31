import {
  escapeHtml as html,
  formatDate,
  formatMoment,
  formatRange,
  formatTime,
  scheduleDate,
} from "../format";
import { icon, type IconName } from "../icons";
import { uk } from "../strings";
import type {
  ChangeRecord,
  DaySchedule,
  Interval,
  ScheduleChange,
  ScheduleState,
} from "../types";

const copy = uk.comparison;
type Pair = { before: string; after: string; label?: string };
const symbols: Record<ScheduleState, IconName> = {
  available: "zap",
  outage: "zapOff",
  switching: "switching",
  unknown: "help",
};

export function touchesDay(change: ScheduleChange, day: DaySchedule) {
  if (!change.before && !change.after) return true;
  return [change.before, change.after].some(
    (period) =>
      period &&
      day.intervals.some(
        (interval) =>
          Date.parse(period.end) > Date.parse(interval.start) &&
          Date.parse(period.start) < Date.parse(interval.end),
      ),
  );
}

function times(before: string, after: string): Pair {
  const format =
    scheduleDate(Date.parse(before), 0) === scheduleDate(Date.parse(after), 0)
      ? formatTime
      : formatMoment;
  return { before: format(before), after: format(after) };
}

// Keep the compact preview and the detailed comparison on the same boundaries.
export function changeLines(record: ChangeRecord): (string | Pair)[] {
  return record.changes.map(({ kind, before, after }) => {
    if (before && after) {
      if (before.end === after.end) return times(before.start, after.start);
      if (before.start === after.start) return times(before.end, after.end);
      const dated =
        scheduleDate(Date.parse(before.start), 0) !==
        scheduleDate(Date.parse(after.start), 0);
      const range = (part: Interval) =>
        (dated ? formatMoment(part.start).slice(0, 10) + ", " : "") +
        formatRange(part);
      return { before: range(before), after: range(after) };
    }
    if (
      kind === "expected_restoration" &&
      record.before.expectedRestoration &&
      record.after.expectedRestoration
    )
      return {
        ...times(
          record.before.expectedRestoration,
          record.after.expectedRestoration,
        ),
        label: copy.restoration,
      };
    if (kind === "queue")
      return {
        label: uk.queue,
        before: record.before.address.queue ?? "—",
        after: record.after.address.queue ?? "—",
      };
    const part = before ?? after;
    return uk.changeKinds[kind] + (part ? " · " + formatRange(part) : "");
  });
}

function summary(lines: (string | Pair)[]) {
  if (!lines.length) return "";
  const rows = lines.map((line) =>
    typeof line === "string"
      ? `<div class="comparison-notice">${html(line)}</div>`
      : `<div class="comparison-row">${line.label ? `<b>${html(line.label)}</b>` : ""}<span>${uk.before}: <strong>${html(line.before)}</strong></span><span aria-hidden="true">→</span><span>${uk.after}: <strong>${html(line.after)}</strong></span></div>`,
  );
  return `<div class="comparison-summary">${icon("swap")}<div>${[...new Set(rows)].join("")}</div></div>`;
}

function sameInterval(a: Interval, b: Interval) {
  return a.start === b.start && a.end === b.end && a.state === b.state;
}

function hasSchedule(parts: Interval[]) {
  return parts.some((part) => part.state !== "unknown");
}

// The normalized day covers both local midnights, including explicit unknown gaps.
// Positions use elapsed time, so a clock change can make the day 23 or 25 hours.
function strip(parts: Interval[]) {
  const start = Date.parse(parts[0]!.start);
  const end = Date.parse(parts[parts.length - 1]!.end);
  const elapsed = end - start;
  const position = (time: number) => (100 * (time - start)) / elapsed;
  const labels = [0, 6, 12, 18, 24]
    .map((hour) => {
      const at = hour === 0 ? start : end - (24 - hour) * 3600000;
      return `<span style="left:${position(at)}%">${String(hour).padStart(2, "0")}:00</span>`;
    })
    .join("");
  return `<div class="comparison-scale" aria-hidden="true"><div class="comparison-axis">${labels}</div><div class="comparison-track">${parts
    .map(
      (part) =>
        `<i data-state="${part.state}" style="flex-grow:${Date.parse(part.end) - Date.parse(part.start)}"></i>`,
    )
    .join("")}</div></div>`;
}

function scheduleCard(
  title: string,
  date: string,
  parts: Interval[],
  previous?: Interval[],
) {
  const fresh = previous !== undefined && hasSchedule(parts);
  const items = parts.map((part) => {
    const changed = fresh && !previous.some((old) => sameInterval(old, part));
    return `<li data-state="${part.state}">${icon(symbols[part.state])}<span class="comparison-time${changed ? " is-changed" : ""}">${formatRange(part)}</span><span>${uk.states[part.state]}</span></li>`;
  });
  return `<section class="comparison-card${fresh ? " is-new" : ""}"><header>${icon("calendar")}<h3>${title}</h3>${fresh ? `<span class="comparison-badge">${copy.fresh}</span>` : ""}<time datetime="${html(date)}">${formatDate(date)}</time></header>${
    hasSchedule(parts)
      ? `${strip(parts)}<ul>${items.join("")}</ul>`
      : `<div class="comparison-empty">${copy.missing}</div>`
  }</section>`;
}

function operatorLines(record: ChangeRecord): Pair[] {
  const { before, after } = record;
  const lines: Pair[] = [];
  if (record.changes.some((change) => change.kind === "source_status")) {
    const message = (value: ChangeRecord["after"]) =>
      [
        copy[value.sourceStatus],
        value.reason || value.addressCheck?.event?.reason,
      ]
        .filter(Boolean)
        .join(" · ");
    const previous = message(before),
      current = message(after);
    if (previous !== current) {
      lines.push({ label: copy.status, before: previous, after: current });
    }
  }
  if (record.changes.some((change) => change.kind === "expected_restoration")) {
    const old = before.expectedRestoration,
      next = after.expectedRestoration;
    lines.push({
      label: copy.restoration,
      ...(old && next
        ? times(old, next)
        : {
            before: old ? formatMoment(old) : copy.notProvided,
            after: next ? formatMoment(next) : copy.notProvided,
          }),
    });
  }
  return lines;
}

export function changeDetails(record: ChangeRecord, selectedDate?: string) {
  const oldDays = record.before.queueDays ?? record.before.days;
  const newDays = record.after.queueDays ?? record.after.days;
  // Match calendar dates, not positions in the rolling today/tomorrow window.
  // A day leaving the window at midnight is not a cancelled schedule.
  const visible = newDays
    .filter((day) => !selectedDate || day.date === selectedDate)
    .map((day) => {
      const old = oldDays.find((item) => item.date === day.date);
      const before = old?.intervals ?? [],
        after = day.intervals;
      const changed =
        !!old &&
        (hasSchedule(before) || hasSchedule(after)) &&
        (before.length !== after.length ||
          before.some((item, i) => !sameInterval(item, after[i]!)));
      return { date: day.date, day, before, after, changed, comparable: !!old };
    });
  const revised = visible.some((pair) => pair.changed);
  const queue = record.changes.some((change) => change.kind === "queue");
  const notices = operatorLines(record);
  const operator = record.changes.some(
    (change) =>
      change.kind === "source_status" || change.kind === "expected_restoration",
  );
  const info: string[] = [];
  const cards = visible
    .map(({ date, day, before, after, changed, comparable }) => {
      if (!hasSchedule(before) && !hasSchedule(after)) return "";
      if (!comparable)
        return selectedDate ? scheduleCard(uk.schedule, date, after) : "";
      if (!changed)
        return revised ? "" : scheduleCard(copy.unchanged, date, after);
      const periods = record.changes.filter(
        (change) => (change.before || change.after) && touchesDay(change, day),
      );
      return `<div class="comparison-day">${summary(changeLines({ ...record, changes: periods }))}${scheduleCard(uk.before, date, before)}${scheduleCard(uk.after, date, after, before)}</div>`;
    })
    .join("");
  if (!queue && record.after.address.queue)
    info.push(`${uk.queue} ${record.after.address.queue}`);
  for (const day of newDays) {
    if (
      !hasSchedule(day.intervals) &&
      !oldDays.some(
        (old) => old.date === day.date && hasSchedule(old.intervals),
      )
    ) {
      info.push(
        `${formatDate(day.date)} — ${copy.missing.toLocaleLowerCase("uk-UA")}`,
      );
    }
  }
  const queueLines = queue
    ? changeLines({
        ...record,
        changes: record.changes.filter((change) => change.kind === "queue"),
      })
    : [];
  const caption = revised
    ? copy.schedule
    : queue
      ? copy.queue
      : operator
        ? copy.operator
        : uk.changeKinds.data_availability;
  const context = info.length
    ? `<div class="comparison-info">${icon("info")}<span>${html(info.join(" · "))}</span></div>`
    : "";
  const content = `<div class="comparison-scroll">${summary(queueLines)}${revised ? "" : summary(notices)}${cards}${revised ? summary(notices) : ""}${context}</div><button class="primary-button comparison-ok" data-action="close-dialog">${icon("check")}${copy.confirm}</button>`;
  return { caption, content };
}
