// The Devices tool: several devices read at once, each with its own
// connection, unit ID and map. They are only read.

import { api, errorText } from "./api";
import { indexesOf, idsOf } from "./profiles";
import { pollRequestFor } from "./poll-request";
import { settings } from "./settings.svelte";
import type { SessionDevice } from "./session";
import { bench } from "./state.svelte";
import { t } from "./i18n.svelte.ts";
import type { ByteOrder, DeviceReport, PointResult } from "./types";

export interface Device extends SessionDevice {
  /** For this run of the app only. */
  id: number;
}

export interface DeviceState {
  results: Map<number, PointResult>;
  /** Why the link could not be opened. */
  error: string | null;
  duration: number;
  /** Reads so far, and how many of them had a register that failed. */
  reads: number;
  failed: number;
}

const KEY = "modbench.devices";

class Devices {
  list = $state.raw<Device[]>([]);
  states = $state.raw<Map<number, DeviceState>>(new Map());
  running = $state(false);
  error = $state<string | null>(null);
  selected = $state<number | null>(null);
  #next = 1;

  constructor() {
    try {
      const saved: SessionDevice[] = JSON.parse(
        localStorage.getItem(KEY) ?? "[]",
      );
      this.list = saved.map((d) => ({ ...d, id: this.#next++ }));
      this.selected = this.list[0]?.id ?? null;
    } catch {
      // Nothing saved yet, or storage unavailable.
    }
  }

  /** The list as it is saved. */
  saved(): SessionDevice[] {
    return this.list.map(({ id: _, ...d }) => d);
  }

  #set(list: Device[]) {
    this.list = list;
    if (!list.some((d) => d.id === this.selected))
      this.selected = list[0]?.id ?? null;
    try {
      localStorage.setItem(KEY, JSON.stringify(this.saved()));
    } catch {
      // Storage unavailable or full: the list lasts until the app closes.
    }
  }

  async replace(devices: SessionDevice[]) {
    await this.stop();
    this.states = new Map();
    this.#set(devices.map((d) => ({ ...d, id: this.#next++ })));
  }

  /** Whether the Main page has a device to add. */
  get canAdd(): boolean {
    return bench.map !== null && !bench.demo;
  }

  /** Adds the device of the Main page: its connection, unit ID, map and the
   * registers switched on. */
  async addCurrent() {
    const open = bench.map;
    if (!open || bench.demo) return;
    const meta = open.map.meta;
    const config = bench.config();
    const map = $state.snapshot(open.map);
    const device: Device = {
      id: this.#next++,
      name: `${meta.vendor} ${meta.model} #${config.unit_id}`.trim(),
      connection: config,
      maxRegisters: bench.maxRegisters,
      delayMs: bench.delayMs,
      intervalMs: bench.loopMs || 1000,
      path: open.path,
      map,
      order: bench.orderOverride,
      skipped: idsOf(bench.skipped, map.registers),
    };
    this.#set([...this.list, device]);
    this.selected = device.id;
    if (this.running) await this.start();
  }

  rename(id: number, name: string) {
    this.#set(this.list.map((d) => (d.id === id ? { ...d, name } : d)));
  }

  async remove(id: number) {
    this.#set(this.list.filter((d) => d.id !== id));
    if (this.running) await (this.list.length ? this.start() : this.stop());
  }

  async start() {
    if (!this.list.length) return;
    this.error = null;
    this.states = new Map();
    this.running = true;
    try {
      await api.devicesStart(
        this.list.map((d) => ({
          id: d.id,
          config: d.connection,
          request: pollRequestFor(d.map, {
            skipped: indexesOf(d.skipped, d.map.registers),
            readAs: new Map(),
            order: d.order as ByteOrder | null,
            version: null,
            intervalMs: d.intervalMs,
            delayMs: d.delayMs,
            maxRegisters: d.maxRegisters,
            reconnect: settings.autoReconnect,
          }),
        })),
      );
    } catch (e) {
      this.running = false;
      this.error = t("state.connectfail", { error: errorText(e) });
    }
  }

  async stop() {
    this.running = false;
    await api.devicesStop().catch(() => {});
  }

  onReport(report: DeviceReport) {
    if (!this.running) return;
    const before = this.states.get(report.id);
    const bad = report.error !== null || report.results.some((r) => r.error);
    const results = new Map(report.error ? [] : before?.results);
    for (const r of report.results) results.set(r.index, r);
    this.states = new Map(this.states).set(report.id, {
      results,
      error: report.error,
      duration: report.duration_ms,
      reads: (before?.reads ?? 0) + 1,
      failed: (before?.failed ?? 0) + (bad ? 1 : 0),
    });
  }
}

export const devices = new Devices();
