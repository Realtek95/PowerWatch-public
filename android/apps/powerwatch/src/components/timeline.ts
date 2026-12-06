import type { Dashboard, DayBand } from "../types";
import {
  escapeHtml as html,
  formatDuration,
  formatRange,
  formatTime,
} from "../format";
import { icon, type IconName } from "../icons";
import { uk } from "../strings";

/** Move callouts only; the actual rail remains proportional to elapsed time. */
export function calloutCenters(
  segments: DayBand["segments"],
  height: number,
  minimumGap = 32,
): number[] {
  const padding = (minimumGap / 2 + 2) / height;
  const gap = minimumGap / height;
  const centers = segments.map((part) =>
    Math.max(padding, Math.min(1 - padding, part.top + part.height / 2)),
  );
  for (let i = 1; i < centers.length; i++)
    centers[i] = Math.max(centers[i]!, centers[i - 1]! + gap);
  if (centers.length) {
    centers[centers.length - 1] = Math.min(
      centers[centers.length - 1]!,
      1 - padding,
    );
    for (let i = centers.length - 2; i >= 0; i--)
      centers[i] = Math.min(centers[i]!, centers[i + 1]! - gap);
  }
  return centers;
}

function description(value: Dashboard, index: number): string {
  const period = value.selectedDay.intervals[index];
  return period
    ? `${formatRange(period)} · ${uk.states[period.state]} · ${formatDuration((Date.parse(period.end) - Date.parse(period.start)) / 1000)}`
    : "";
}

function range(
  value: Dashboard,
  band: DayBand,
  part: DayBand["segments"][number],
): string {
  if (part.label) return part.label;
  const period = value.selectedDay.intervals[part.intervalIndex];
  return period
    ? formatRange({
        ...period,
        start: new Date(
          Math.max(Date.parse(period.start), Date.parse(band.start)),
        ).toISOString(),
        end: new Date(
          Math.min(Date.parse(period.end), Date.parse(band.end)),
        ).toISOString(),
      })
    : uk.states[part.state];
}

export function timelineMarkup(value: Dashboard): string {
  const stacked =
    window.innerWidth <= 370 ||
    (document.documentElement.dataset.fontSize === "large" &&
      window.innerWidth <= 480);
  const minimumGap = stacked ? 48 : 32;
  const height = Math.max(
    432,
    ...value.bands.map((band) => band.segments.length * (minimumGap + 4)),
  );
  const symbols: Record<string, IconName> = {
    available: "zap",
    outage: "zapOff",
    switching: "switching",
    unknown: "help",
  };
  return value.bands
    .map((band) => {
      const centers = calloutCenters(band.segments, height, minimumGap);
      const guides = [
        0,
        ...band.segments.map((part) => part.top + part.height),
      ];
      return `<div class="half-day${stacked ? " stacked-periods" : ""}"><div class="half-label">${html(band.label)}</div><div class="band-body" style="height:${height / 16}rem">
      <div class="period-guides" aria-hidden="true">${guides.map((point) => `<i style="top:${point * 100}%"></i>`).join("")}</div>
      <div class="ticks" aria-hidden="true">${band.ticks.map((tick) => `<span class="${tick.major === false || !tick.label ? "minor-tick" : "major-tick"}" style="top:${tick.position * 100}%"><em class="tick-label">${html(tick.label).replace(" ", "<small>")}${tick.label.includes(" ") ? "</small>" : ""}</em></span>`).join("")}</div>
      <div class="track">${band.segments.map((part) => `<button class="segment ${part.state}" style="top:${part.top * 100}%;height:calc(${part.height * 100}% - 2px)" data-interval="${part.intervalIndex}" aria-label="${html(description(value, part.intervalIndex))}"><span class="segment-pattern"></span></button>`).join("")}
      </div>
      <div class="period-annotations">${band.segments
        .map((part, i) => {
          const start = part.top * 100;
          const end = (part.top + part.height) * 100;
          const middle = (start + end) / 2;
          const edge = Math.min(0.5, (end - start) / 6);
          const center = centers[i]! * 100;
          const label = range(value, band, part).split("–");
          return `<div class="period-pair" data-state="${part.state}"><svg class="period-bracket" viewBox="0 0 14 100" preserveAspectRatio="none" aria-hidden="true"><path d="M0 ${start + edge}H2Q5 ${start + edge} 5 ${start + edge * 2}V${middle - edge}Q5 ${middle} 9 ${middle}Q5 ${middle} 5 ${middle + edge}V${end - edge * 2}Q5 ${end - edge} 2 ${end - edge}H0M9 ${middle}L14 ${center}"/></svg><button class="period-callout" style="top:${center}%" data-interval="${part.intervalIndex}" aria-label="${html(description(value, part.intervalIndex))}">${icon(symbols[part.state]!)}<span class="period-range"><span>${html(label[0]!)}</span>${label[1] ? `<span class="period-separator">–</span><span>${html(label[1])}</span>` : ""}</span></button></div>`;
        })
        .join(
          "",
        )}</div><div class="now-marker" data-band-start="${band.start}" data-band-end="${band.end}" hidden aria-hidden="true"><b></b></div></div></div>`;
    })
    .join("");
}

/** The clock covers only colliding axis text; hour marks stay visible. */
export function updateTimelineClock(root: ParentNode, now: number): void {
  root.querySelectorAll<HTMLElement>(".now-marker").forEach((marker) => {
    const start = Date.parse(marker.dataset.bandStart ?? "");
    const end = Date.parse(marker.dataset.bandEnd ?? "");
    marker.hidden = !Number.isFinite(now) || now < start || now >= end;
    marker.style.top = `${((now - start) / (end - start)) * 100}%`;
    const clock = marker.querySelector("b")!;
    clock.textContent = formatTime(now);
    const bounds = clock.getBoundingClientRect();
    marker
      .parentElement!.querySelectorAll<HTMLElement>(".major-tick")
      .forEach((tick) => {
        const label = tick
          .querySelector(".tick-label")!
          .getBoundingClientRect();
        tick.toggleAttribute(
          "data-time-covered",
          !marker.hidden &&
            bounds.height > 0 &&
            label.bottom > bounds.top - 1 &&
            label.top < bounds.bottom + 1,
        );
      });
  });
}
