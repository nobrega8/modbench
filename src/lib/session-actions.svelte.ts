// Saving and opening session files (see session.ts).

import { open as openDialog, save } from "@tauri-apps/plugin-dialog";
import { tick } from "svelte";
import { api, errorText } from "./api";
import { devices } from "./devices.svelte";
import { t } from "./i18n.svelte.ts";
import { idsOf, indexesOf, readAsIds, readAsIndexes } from "./profiles";
import {
  SESSION_EXTENSION,
  parseSession,
  sessionText,
  type Session,
} from "./session";
import { CONNECTION_FIELDS, bench } from "./state.svelte";
import { toasts } from "./toast.svelte";
import { MAX_SERIES } from "./trend";
import type { ByteOrder } from "./types";

const filters = () => [
  { name: t("session.name"), extensions: [SESSION_EXTENSION] },
];

function capture(): Session {
  const fields = bench as unknown as Record<string, unknown>;
  const registers = bench.map?.map.registers ?? [];
  // The demo's map is not a file.
  const maps = bench.demo ? [] : bench.maps;
  const active = bench.demo ? null : bench.activeMap;
  return {
    connection: Object.fromEntries(
      CONNECTION_FIELDS.map((f) => [f, fields[f]]),
    ),
    request: {
      source: active === null ? "manual" : bench.source,
      fc: bench.fc,
      address: bench.address,
      quantity: bench.quantity,
      loop: bench.loop,
    },
    maps: maps.map((m) => ({ path: m.path, map: $state.snapshot(m.map) })),
    active,
    choices: {
      skipped: idsOf(bench.skipped, registers),
      readAs: readAsIds(bench.readAs, registers) ?? {},
      order: bench.orderOverride,
      chart: [
        ...idsOf(new Set(bench.chartSeries.map((s) => s.index)), registers),
      ],
    },
    devices: devices.saved(),
  };
}

export async function saveSession() {
  const path = await save({
    defaultPath: `session.${SESSION_EXTENSION}`,
    filters: filters(),
  });
  if (!path) return;
  try {
    await api.saveText(path, sessionText(capture()));
    toasts.show(t("session.saved"));
  } catch (e) {
    toasts.fail(t("session.notsaved", { problem: errorText(e) }));
  }
}

async function apply(session: Session) {
  await devices.replace(session.devices);
  const wanted = new Set(session.maps.map((m) => m.path));
  for (const m of [...bench.maps])
    if (!wanted.has(m.path)) bench.closeMapPath(m.path);
  for (const { path, map } of session.maps) {
    try {
      await bench.openMap(path);
    } catch {
      // Moved or deleted: the copy in the session will do.
    }
    if (!bench.maps.some((m) => m.path === path))
      bench.openMapObject(map, path);
  }
  bench.mapError = null;

  // After the maps: opening one brings its own connection.
  const fields = bench as unknown as Record<string, unknown>;
  for (const f of CONNECTION_FIELDS) {
    const value = session.connection[f];
    if (typeof value === typeof fields[f]) fields[f] = value;
  }
  const { request, choices, active } = session;
  if (active !== null) {
    const path = session.maps[active].path;
    bench.selectMap(bench.maps.findIndex((m) => m.path === path));
  }
  bench.source = active === null ? "manual" : request.source;
  bench.fc = request.fc;
  bench.address = request.address;
  bench.setQuantity(request.quantity, false);
  bench.page = "main";

  // The choices kept for this device are put back when it changes; the
  // session's go over them.
  await tick();
  const registers = bench.map?.map.registers;
  if (active !== null && registers) {
    bench.skipped = indexesOf(choices.skipped, registers);
    bench.readAs = readAsIndexes(choices.readAs, registers);
    bench.setLoop(request.loop);
    bench.setOrderOverride(choices.order as ByteOrder | null);
    bench.chartSeries = [...indexesOf(choices.chart, registers)]
      .slice(0, MAX_SERIES)
      .map((index, slot) => ({ index, slot }));
  } else bench.setLoop(request.loop);
}

export async function openSessionFile(path: string) {
  if (bench.running || bench.scanning || bench.demo) {
    toasts.fail(t("session.busy"));
    return;
  }
  const file = path.split(/[\\/]/).pop() ?? path;
  try {
    const session = parseSession(await api.readText(path));
    if ("problem" in session) {
      toasts.fail(
        t(session.problem === "newer" ? "session.newer" : "session.invalid"),
      );
      return;
    }
    await apply(session);
    toasts.show(t("session.opened", { file }));
  } catch (e) {
    toasts.fail(t("session.notopened", { problem: errorText(e) }));
  }
}

export async function openSession() {
  const path = await openDialog({ multiple: false, filters: filters() });
  if (typeof path === "string") await openSessionFile(path);
}
