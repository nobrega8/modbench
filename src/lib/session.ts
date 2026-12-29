// Session files (.mbsession): the connection, the request of step 2, the
// open maps with what was chosen for the one in use, and the devices of the
// Devices tool. Maps are kept in the file too, so a session still opens when
// a map file has moved. Opening one never sends anything to a device.

import type { Area, ConnectionConfig, DeviceMap } from "./types";

export const SESSION_EXTENSION = "mbsession";
const VERSION = 1;

/** One device of the Devices tool. */
export interface SessionDevice {
  name: string;
  connection: ConnectionConfig;
  maxRegisters: number;
  delayMs: number;
  intervalMs: number;
  /** The map file. */
  path: string;
  map: DeviceMap;
  order: string | null;
  /** Registers switched off, by id (see profiles.ts). */
  skipped: string[];
}

export interface Session {
  /** Step 1: the fields of CONNECTION_FIELDS. */
  connection: Record<string, unknown>;
  request: {
    source: "manual" | "map";
    fc: number;
    address: number;
    quantity: number;
    loop: boolean;
  };
  maps: { path: string; map: DeviceMap }[];
  /** The map in use, as a position in `maps`. */
  active: number | null;
  /** Chosen for the map in use; registers by id. */
  choices: {
    skipped: string[];
    readAs: Record<string, Area>;
    order: string | null;
    chart: string[];
  };
  devices: SessionDevice[];
}

export type SessionProblem = "invalid" | "newer";

export function sessionText(session: Session): string {
  return (
    JSON.stringify({ modbench_session: VERSION, ...session }, null, 2) + "\n"
  );
}

const KINDS = ["tcp", "rtuovertcp", "udp", "rtuoverudp", "rtu", "ascii"];

const isObject = (v: unknown): v is Record<string, unknown> =>
  typeof v === "object" && v !== null && !Array.isArray(v);
const isInt = (v: unknown, min: number, max: number): v is number =>
  Number.isInteger(v) && (v as number) >= min && (v as number) <= max;
const isStrings = (v: unknown): v is string[] =>
  Array.isArray(v) && v.every((x) => typeof x === "string");
const isMap = (v: unknown) =>
  isObject(v) && isObject(v.meta) && Array.isArray(v.registers);
const isOrder = (v: unknown) => v === null || typeof v === "string";

function isDevice(d: unknown): boolean {
  if (!isObject(d) || !isObject(d.connection)) return false;
  const c = d.connection;
  return (
    typeof d.name === "string" &&
    isObject(c.transport) &&
    KINDS.includes(c.transport.kind as string) &&
    isInt(c.unit_id, 0, 255) &&
    isInt(c.timeout_ms, 1, 3_600_000) &&
    isInt(d.maxRegisters, 1, 2000) &&
    isInt(d.delayMs, 0, 3_600_000) &&
    isInt(d.intervalMs, 0, 86_400_000) &&
    typeof d.path === "string" &&
    isMap(d.map) &&
    isOrder(d.order) &&
    isStrings(d.skipped)
  );
}

/** Reads a session file; says what is wrong with it otherwise. */
export function parseSession(
  text: string,
): Session | { problem: SessionProblem } {
  const invalid = { problem: "invalid" } as const;
  let data: unknown;
  try {
    data = JSON.parse(text);
  } catch {
    return invalid;
  }
  if (!isObject(data) || typeof data.modbench_session !== "number")
    return invalid;
  if (data.modbench_session > VERSION) return { problem: "newer" };
  const { connection, request, maps, active, choices, devices } = data;
  const ok =
    isObject(connection) &&
    isObject(request) &&
    (request.source === "manual" || request.source === "map") &&
    isInt(request.fc, 1, 16) &&
    isInt(request.address, 0, 65535) &&
    isInt(request.quantity, 1, 2000) &&
    typeof request.loop === "boolean" &&
    Array.isArray(maps) &&
    maps.every(
      (m) => isObject(m) && typeof m.path === "string" && isMap(m.map),
    ) &&
    (active === null || isInt(active, 0, maps.length - 1)) &&
    isObject(choices) &&
    isStrings(choices.skipped) &&
    isObject(choices.readAs) &&
    isOrder(choices.order) &&
    isStrings(choices.chart) &&
    Array.isArray(devices) &&
    devices.every(isDevice);
  if (!ok) return invalid;
  return data as unknown as Session;
}
