import type { Address } from "../types";
import { uk } from "../strings";
import { escapeHtml as html } from "../format";

export function connectionsMarkup(address: Address): string {
  const connections = address.details?.connections ?? [];
  if (
    connections.length < 2 &&
    connections.some((q) => q.code === address.queue)
  )
    return "";
  if (!connections.length) return "";
  return `<div class="connection-tabs" role="group" aria-label="${uk.chooseConnection}">${connections.map((connection, index) => `<button class="connection-tab" data-action="select-connection" data-code="${html(connection.code)}" aria-pressed="${address.queue === connection.code}"><span>${uk.connection} ${index + 1}</span><small> · ${html(connection.code)}</small></button>`).join("")}</div>`;
}
