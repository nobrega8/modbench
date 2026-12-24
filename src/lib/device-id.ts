/** What a device says about itself (FC17 and FC43), read once when the main
 * page starts reading and shown as one line each. */

import type { DeviceIdentity } from "#lib/types.ts";

export type Answer<T> = { ok: T } | { error: string };

export interface DeviceId {
  /** The connection and unit ID that answered. */
  where: string;
  /** `null` while the device has not been asked yet. */
  serverId: Answer<number[]> | null;
  identification: Answer<DeviceIdentity> | null;
}

/** Why there is no answer, for the cases worth their own words. */
export function failure(
  error: string,
): "not_supported" | "no_answer" | "other" {
  if (error.includes("0x01")) return "not_supported";
  return error.startsWith("timed out") ? "no_answer" : "other";
}

const hexBytes = (bytes: number[]) =>
  bytes.map((b) => b.toString(16).padStart(2, "0").toUpperCase()).join(" ");

/** An FC17 answer (server id, run indicator, the device's own bytes). The
 * bytes are shown as text when they are text, in hex otherwise. */
export function serverIdText(bytes: number[]): string {
  const [id, run, ...data] = bytes;
  const end = data.findLastIndex((b) => b !== 0) + 1;
  const text = data.slice(0, end);
  const printable = text.every((b) => b >= 0x20 && b <= 0x7e);
  return [
    `ID ${hexBytes([id])}`,
    `RUN ${run ? "ON" : "OFF"}`,
    printable ? String.fromCharCode(...text).trim() : hexBytes(data),
  ]
    .filter(Boolean)
    .join(" · ");
}

/** The FC43 values on one line. The vendor URL (object 3) is left to the
 * tooltip. */
export function identificationText(identity: DeviceIdentity): string {
  return identity.objects
    .filter((o) => o.id !== 3 && o.value)
    .map((o) => o.value)
    .join(" · ");
}
