import { describe, expect, it } from "vitest";
import { parseSession, sessionText, type Session } from "./session";
import type { DeviceMap } from "./types";

const map = { meta: {}, registers: [] } as unknown as DeviceMap;
const session: Session = {
  connection: { host: "10.0.0.5", tcpPort: 502 },
  request: { source: "map", fc: 3, address: 0, quantity: 10, loop: true },
  maps: [{ path: "a.mbmap.json", map }],
  active: 0,
  choices: { skipped: [], readAs: {}, order: null, chart: [] },
  devices: [
    {
      name: "Meter",
      connection: {
        transport: { kind: "tcp", host: "10.0.0.5", port: 502 },
        unit_id: 1,
        timeout_ms: 1000,
      },
      maxRegisters: 125,
      delayMs: 0,
      intervalMs: 1000,
      path: "a.mbmap.json",
      map,
      order: null,
      skipped: [],
    },
  ],
};

describe("session files", () => {
  it("read back what was written", () => {
    expect(parseSession(sessionText(session))).toMatchObject(session);
  });

  it("refuse other files and newer versions", () => {
    expect(parseSession("nope")).toEqual({ problem: "invalid" });
    expect(parseSession("{}")).toEqual({ problem: "invalid" });
    expect(parseSession('{"modbench_session": 2}')).toEqual({
      problem: "newer",
    });
  });

  it("refuse a map in use that is not there, and a broken device", () => {
    for (const broken of [
      { ...session, active: 1 },
      { ...session, devices: [{ ...session.devices[0], connection: {} }] },
    ])
      expect(parseSession(sessionText(broken as Session))).toEqual({
        problem: "invalid",
      });
  });
});
