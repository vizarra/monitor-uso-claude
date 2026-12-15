// Datos ficticios para las capturas del README. Sustituye la IPC de Tauri por
// respuestas fijas (`mockIPC`), así que la página no lee nada del equipo.
import { mockIPC } from "@tauri-apps/api/mocks";

const now = Date.now();
const HOUR = 60 * 60 * 1000;

const snapshot = {
  estimate: {
    status: "ok",
    updatedAtMs: now,
    reading: {
      metrics: [
        { key: "session", label: "5 h: % de tu presupuesto", value: { kind: "percent", value: 63.2 }, resetsAtMs: null },
        { key: "sessionTokens", label: "5 h: tokens", value: { kind: "tokens", value: 25_280_000 }, resetsAtMs: now + 2 * HOUR + 13 * 60 * 1000 },
        { key: "weekly", label: "7 días: % de tu presupuesto", value: { kind: "percent", value: 41 }, resetsAtMs: null },
        { key: "weeklyTokens", label: "7 días: tokens", value: { kind: "tokens", value: 102_500_000 }, resetsAtMs: null },
      ],
      notes: [
        {
          kind: "info",
          text: "Estimación a partir de los registros de Claude Code en este equipo. No incluye claude.ai, la app de escritorio, el móvil ni Claude Code en otros equipos.",
        },
      ],
    },
  },
  tokens: {
    status: "ok",
    updatedAtMs: now,
    reading: {
      metrics: [
        { key: "total", label: "Total (ventana de 5 h actual)", value: { kind: "tokens", value: 25_280_000 }, resetsAtMs: null },
        { key: "input", label: "Entrada", value: { kind: "tokens", value: 1_920 }, resetsAtMs: null },
        { key: "output", label: "Salida", value: { kind: "tokens", value: 214_300 }, resetsAtMs: null },
        { key: "cacheWrite", label: "Escritura en caché", value: { kind: "tokens", value: 1_830_000 }, resetsAtMs: null },
        { key: "cacheRead", label: "Lectura de caché", value: { kind: "tokens", value: 23_233_780 }, resetsAtMs: null },
      ],
      notes: [],
    },
  },
  api: {
    status: "noData",
    updatedAtMs: now,
    reason: "desactivada: añade una Admin key en Ajustes (solo cuentas de organización)",
  },
};

const settings = {
  intervalSecs: 180,
  showEstimate: true,
  sessionBudgetTokens: 40_000_000,
  weeklyBudgetTokens: 250_000_000,
  showTokens: true,
  showApi: true,
  showPercentInIcon: true,
  alertThresholds: [80, 95],
  launchAtLogin: true,
  showWidget: false,
  showPercentInWidget: true,
  widgetSize: "large",
  pinHintDismissed: true,
};

mockIPC((cmd) => {
  switch (cmd) {
    case "get_snapshot":
      return snapshot;
    case "get_settings":
      return settings;
    case "get_budget_suggestion":
      return { session: 41_200_000, weekly: 262_000_000 };
    case "has_admin_key":
    case "pin_hint_visible":
      return false;
    case "plugin:app|version":
      return "0.2.0";
    default:
      return null;
  }
});

const page = new URLSearchParams(location.search).get("vista");
await import(page === "widget" ? "../../src/widget.ts" : "../../src/main.ts");
// El import dinámico llega después de DOMContentLoaded: se repite el evento
// para que el script de la página arranque.
window.dispatchEvent(new Event("DOMContentLoaded"));

if (page === "ajustes") {
  // Espera a que main.ts pinte y abre los ajustes.
  setTimeout(() => document.querySelector<HTMLButtonElement>("#toggle-settings")?.click(), 300);
}
