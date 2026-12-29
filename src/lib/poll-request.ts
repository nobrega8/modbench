// The request that reads a map's registers, for the Main page and the
// Devices tool.

import { isComputed } from "./computed";
import { appliesTo, type Version } from "./identity";
import type { Area, ByteOrder, DeviceMap, PollRequest } from "./types";

export interface PollChoices {
  /** Registers switched off, by map index. */
  skipped: Set<number>;
  /** Registers read with the other function code. */
  readAs: Map<number, Area>;
  order: ByteOrder | null;
  /** Firmware of the device; null to read every register. */
  version: Version | null;
  intervalMs: number;
  delayMs: number;
  maxRegisters: number;
  reconnect: boolean;
}

export function pollRequestFor(
  map: DeviceMap,
  choices: PollChoices,
): PollRequest {
  const m = map.meta;
  const all = map.registers;
  const indexes = all
    .map((_, i) => i)
    .filter(
      (i) =>
        !choices.skipped.has(i) &&
        !isComputed(all[i]) &&
        appliesTo(all[i], choices.version),
    );
  const registers = indexes.map((i) => {
    const area = choices.readAs.get(i);
    return area ? { ...all[i], area } : all[i];
  });
  // Scale factors of read registers are read too, even when switched off.
  const names = new Set(registers.map((r) => r.name));
  const scale_registers = [];
  for (const r of registers) {
    const sf = r.scale_factor;
    if (!sf || names.has(sf)) continue;
    const target = all.find((x) => x.name === sf);
    if (target) {
      scale_registers.push(target);
      names.add(sf);
    }
  }
  return {
    indexes,
    sentinels: m.sentinels,
    registers,
    scale_registers,
    byte_order: m.byte_order ?? "ABCD",
    byte_order_override: choices.order,
    // Like a manual loop: Delay is the pause between every two requests,
    // and a cycle starts at most every interval.
    interval_ms: Math.max(0, Math.round(choices.intervalMs) || 0),
    delay_ms: choices.delayMs,
    reconnect: choices.reconnect,
    limits: {
      max_registers: Math.min(
        m.max_read_registers ?? 125,
        choices.maxRegisters,
      ),
      max_bits: m.max_read_bits ?? 2000,
      max_gap: 0,
    },
  };
}
