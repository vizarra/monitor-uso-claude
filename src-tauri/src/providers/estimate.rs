//! Estimación del uso a partir de los registros locales de Claude Code.
//!
//! No hay ningún dato oficial: Anthropic no publica los límites del plan en
//! tokens, y los registros solo cubren Claude Code en este equipo (no
//! claude.ai, la app de escritorio, el móvil ni otros equipos). Por eso el
//! porcentaje es siempre "de tu presupuesto": una cifra de tokens que fija
//! el usuario, con una sugerencia sacada de su propio historial.
//!
//! - **Ventana de 5 h:** empieza con la primera respuesta posterior al cierre
//!   de la anterior y dura 5 h. Es una aproximación de cómo funciona la del
//!   plan, cuya hora real de inicio no se conoce sin preguntar a Anthropic.
//! - **7 días:** suma móvil de los últimos 7 días (el día real de reinicio
//!   semanal tampoco se conoce).

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use serde::Serialize;

use super::usage_log::{lock_scanner, Entry, SharedScanner};
use super::{
    now_ms, FetchFuture, Metric, MetricValue, Note, Provider, ProviderError, ProviderId, Reading,
    HISTORY_MS, SESSION_WINDOW_MS, WEEK_MS,
};

/// Historial mínimo para sugerir un presupuesto.
pub const MIN_HISTORY_MS: u64 = WEEK_MS;

/// Aviso fijo de la sección: qué cuenta y qué no.
pub const SCOPE_NOTE: &str = "Estimación a partir de los registros de Claude Code en este equipo. \
No incluye claude.ai, la app de escritorio, el móvil ni Claude Code en otros equipos.";

/// Aviso si el formato de los registros ha cambiado.
pub const FORMAT_NOTE: &str = "El formato de los registros de Claude Code parece haber cambiado: \
las cifras pueden no ser fiables hasta actualizar la app.";

// --- Cálculos ---------------------------------------------------------------

/// Una ventana de 5 h deducida de los registros.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Block {
    pub start_ms: u64,
    pub tokens: u64,
}

impl Block {
    pub fn end_ms(&self) -> u64 {
        self.start_ms.saturating_add(SESSION_WINDOW_MS)
    }
}

/// Agrupa las respuestas (ordenadas por hora) en ventanas de 5 h: cada
/// ventana empieza con la primera respuesta que llega después de que la
/// anterior se cierre.
pub fn blocks(entries: &[Entry]) -> Vec<Block> {
    let mut out: Vec<Block> = Vec::new();
    for e in entries {
        let tokens = e.usage.total();
        match out.last_mut() {
            Some(b) if e.ts_ms < b.end_ms() => b.tokens = b.tokens.saturating_add(tokens),
            _ => out.push(Block {
                start_ms: e.ts_ms,
                tokens,
            }),
        }
    }
    out
}

/// Ventana abierta ahora mismo, si la hay.
pub fn current_block(blocks: &[Block], now: u64) -> Option<Block> {
    blocks
        .last()
        .copied()
        .filter(|b| b.start_ms <= now && now < b.end_ms())
}

/// Tokens de los últimos 7 días (`(now - 7 d, now]`).
pub fn last_week_tokens(entries: &[Entry], now: u64) -> u64 {
    let from = now.saturating_sub(WEEK_MS);
    entries
        .iter()
        .filter(|e| e.ts_ms > from && e.ts_ms <= now)
        .fold(0u64, |acc, e| acc.saturating_add(e.usage.total()))
}

/// Presupuesto sugerido a partir del propio historial.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Suggestion {
    /// Máximo de una ventana de 5 h en el historial.
    pub session: Option<u64>,
    /// Máximo de cualquier periodo de 7 días en el historial.
    pub weekly: Option<u64>,
}

/// Sugiere un presupuesto solo si hay al menos una semana de registros: con
/// menos, cualquier cifra sería inventada.
pub fn suggest(entries: &[Entry], now: u64) -> Suggestion {
    let Some(first) = entries.first() else {
        return Suggestion::default();
    };
    if now.saturating_sub(first.ts_ms) < MIN_HISTORY_MS {
        return Suggestion::default();
    }
    let session = blocks(entries).iter().map(|b| b.tokens).max();

    // Máximo de la suma móvil de 7 días, terminando en cada respuesta.
    let mut weekly = 0u64;
    let mut sum = 0u64;
    let mut start = 0;
    for (i, e) in entries.iter().enumerate() {
        sum = sum.saturating_add(e.usage.total());
        while entries[start].ts_ms + WEEK_MS <= e.ts_ms {
            sum = sum.saturating_sub(entries[start].usage.total());
            start += 1;
        }
        debug_assert!(start <= i);
        weekly = weekly.max(sum);
    }

    Suggestion {
        session: session.filter(|&s| s > 0),
        weekly: Some(weekly).filter(|&w| w > 0),
    }
}

/// Porcentaje de un presupuesto. Puede pasar de 100 (el icono lo limita).
pub fn percent_of(tokens: u64, budget: u64) -> f64 {
    // Las cifras de tokens caben de sobra en f64 sin pérdida apreciable.
    tokens as f64 * 100.0 / budget as f64
}

// --- Estado compartido con la app -----------------------------------------

/// Presupuestos (los fija el usuario) y sugerencias (las calcula el
/// proveedor). Atómicos: los leen y escriben hilos distintos sin cerrojo.
/// 0 significa "sin valor".
#[derive(Default)]
pub struct Budgets {
    session: AtomicU64,
    weekly: AtomicU64,
    suggested_session: AtomicU64,
    suggested_weekly: AtomicU64,
}

fn load(a: &AtomicU64) -> Option<u64> {
    Some(a.load(Ordering::Relaxed)).filter(|&v| v > 0)
}

fn store(a: &AtomicU64, v: Option<u64>) {
    a.store(v.unwrap_or(0), Ordering::Relaxed);
}

impl Budgets {
    pub fn set(&self, session: Option<u64>, weekly: Option<u64>) {
        store(&self.session, session);
        store(&self.weekly, weekly);
    }

    pub fn session(&self) -> Option<u64> {
        load(&self.session)
    }

    pub fn weekly(&self) -> Option<u64> {
        load(&self.weekly)
    }

    pub fn suggestion(&self) -> Suggestion {
        Suggestion {
            session: load(&self.suggested_session),
            weekly: load(&self.suggested_weekly),
        }
    }

    fn set_suggestion(&self, s: Suggestion) {
        store(&self.suggested_session, s.session);
        store(&self.suggested_weekly, s.weekly);
    }
}

// --- Conversión a métricas --------------------------------------------------

fn tokens_metric(key: &'static str, label: &'static str, n: u64, reset: Option<u64>) -> Metric {
    Metric {
        key,
        label,
        value: MetricValue::Tokens(n),
        resets_at_ms: reset,
    }
}

fn percent_metric(key: &'static str, label: &'static str, p: f64, reset: Option<u64>) -> Metric {
    Metric {
        key,
        label,
        value: MetricValue::Percent(p),
        resets_at_ms: reset,
    }
}

/// Construye la lectura de la sección a partir de los registros.
pub fn reading(
    entries: &[Entry],
    now: u64,
    session_budget: Option<u64>,
    weekly_budget: Option<u64>,
    format_changed: bool,
) -> Reading {
    let current = current_block(&blocks(entries), now);
    let session_tokens = current.map_or(0, |b| b.tokens);
    let reset = current.map(|b| b.end_ms());
    let week_tokens = last_week_tokens(entries, now);

    let mut metrics = Vec::new();
    if let Some(budget) = session_budget {
        metrics.push(percent_metric(
            "session",
            "5 h: % de tu presupuesto",
            percent_of(session_tokens, budget),
            None,
        ));
    }
    metrics.push(tokens_metric(
        "sessionTokens",
        if current.is_some() {
            "5 h: tokens"
        } else {
            "5 h: tokens (sin actividad)"
        },
        session_tokens,
        reset,
    ));
    if let Some(budget) = weekly_budget {
        metrics.push(percent_metric(
            "weekly",
            "7 días: % de tu presupuesto",
            percent_of(week_tokens, budget),
            None,
        ));
    }
    metrics.push(tokens_metric(
        "weeklyTokens",
        "7 días: tokens",
        week_tokens,
        None,
    ));

    let mut notes = Vec::new();
    if format_changed {
        notes.push(Note::warning(FORMAT_NOTE));
    }
    if session_budget.is_none() || weekly_budget.is_none() {
        let enough_history = entries
            .first()
            .is_some_and(|f| now.saturating_sub(f.ts_ms) >= MIN_HISTORY_MS);
        notes.push(Note::info(if enough_history {
            "Fija un presupuesto en Ajustes para ver el porcentaje (hay una sugerencia a partir de tu historial)."
        } else {
            "Hay menos de una semana de registros: fija el presupuesto a mano en Ajustes para ver el porcentaje."
        }));
    }
    notes.push(Note::info(SCOPE_NOTE));
    Reading { metrics, notes }
}

// --- Proveedor --------------------------------------------------------------

pub struct EstimateProvider {
    scanner: SharedScanner,
    budgets: Arc<Budgets>,
}

impl EstimateProvider {
    pub fn new(scanner: SharedScanner, budgets: Arc<Budgets>) -> Self {
        Self { scanner, budgets }
    }
}

impl Provider for EstimateProvider {
    fn id(&self) -> ProviderId {
        ProviderId::Estimate
    }

    fn fetch(&self) -> FetchFuture<'_> {
        let scanner = Arc::clone(&self.scanner);
        let budgets = Arc::clone(&self.budgets);
        Box::pin(async move {
            // La lectura de disco es bloqueante: va a un hilo aparte para no
            // frenar el resto de la app.
            tokio::task::spawn_blocking(move || {
                let now = now_ms();
                let log = lock_scanner(&scanner).scan(now.saturating_sub(HISTORY_MS))?;
                budgets.set_suggestion(suggest(&log.entries, now));
                Ok(reading(
                    &log.entries,
                    now,
                    budgets.session(),
                    budgets.weekly(),
                    log.format_changed,
                ))
            })
            .await
            .unwrap_or_else(|_| Err(ProviderError("error interno al leer los registros".into())))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::super::usage_log::TokenTotals;
    use super::super::NoteKind;
    use super::*;

    const HOUR: u64 = 60 * 60 * 1000;
    const DAY: u64 = 24 * HOUR;

    fn entry(ts_ms: u64, tokens: u64) -> Entry {
        Entry {
            ts_ms,
            usage: TokenTotals {
                input: tokens,
                ..TokenTotals::default()
            },
        }
    }

    fn metric<'a>(r: &'a Reading, key: &str) -> Option<&'a MetricValue> {
        r.metric(key).map(|m| &m.value)
    }

    #[test]
    fn blocks_start_after_previous_window_closes() {
        let base = 100 * DAY;
        let entries = [
            entry(base, 10),
            entry(base + 4 * HOUR, 20),
            // Justo al cerrarse la primera: abre una nueva.
            entry(base + 5 * HOUR, 30),
            entry(base + 9 * HOUR, 40),
            // Hueco largo: otra ventana.
            entry(base + 20 * HOUR, 50),
        ];
        assert_eq!(
            blocks(&entries),
            vec![
                Block {
                    start_ms: base,
                    tokens: 30
                },
                Block {
                    start_ms: base + 5 * HOUR,
                    tokens: 70
                },
                Block {
                    start_ms: base + 20 * HOUR,
                    tokens: 50
                },
            ]
        );
    }

    #[test]
    fn current_block_only_while_open() {
        let base = 100 * DAY;
        let b = blocks(&[entry(base, 10)]);
        assert_eq!(current_block(&b, base + HOUR).map(|b| b.tokens), Some(10));
        assert_eq!(current_block(&b, base + 5 * HOUR), None);
        assert_eq!(current_block(&[], base), None);
    }

    #[test]
    fn last_week_is_rolling() {
        let now = 100 * DAY;
        let entries = [
            entry(now - 8 * DAY, 1000),
            entry(now - 7 * DAY, 100), // en el borde: ya fuera
            entry(now - 6 * DAY, 10),
            entry(now - HOUR, 1),
        ];
        assert_eq!(last_week_tokens(&entries, now), 11);
    }

    #[test]
    fn no_suggestion_with_less_than_a_week() {
        let now = 100 * DAY;
        let entries = [entry(now - 6 * DAY, 500), entry(now - HOUR, 10)];
        assert_eq!(suggest(&entries, now), Suggestion::default());
        assert_eq!(suggest(&[], now), Suggestion::default());
    }

    #[test]
    fn suggestion_is_the_historic_maximum() {
        let now = 100 * DAY;
        let entries = [
            entry(now - 20 * DAY, 300),
            entry(now - 20 * DAY + HOUR, 300), // misma ventana: 600
            entry(now - 10 * DAY, 400),
            entry(now - 9 * DAY, 400),
            entry(now - 2 * DAY, 100),
        ];
        let s = suggest(&entries, now);
        assert_eq!(s.session, Some(600));
        // El periodo de 7 días más cargado: las dos de 400 más la de 100
        // quedan a más de 7 días entre sí; el máximo es 400 + 400 = 800.
        assert_eq!(s.weekly, Some(800));
    }

    #[test]
    fn percent_of_budget() {
        assert!((percent_of(50, 200) - 25.0).abs() < 1e-9);
        assert!((percent_of(300, 200) - 150.0).abs() < 1e-9);
    }

    #[test]
    fn without_budget_only_tokens_are_shown() {
        let now = 100 * DAY;
        let entries = [entry(now - HOUR, 42)];
        let r = reading(&entries, now, None, None, false);
        assert_eq!(metric(&r, "session"), None);
        assert_eq!(metric(&r, "weekly"), None);
        assert_eq!(metric(&r, "sessionTokens"), Some(&MetricValue::Tokens(42)));
        assert_eq!(metric(&r, "weeklyTokens"), Some(&MetricValue::Tokens(42)));
        // Poco historial: pide fijarlo a mano, sin inventar una cifra.
        assert!(r
            .notes
            .iter()
            .any(|n| n.text.contains("menos de una semana")));
        assert!(r.notes.iter().any(|n| n.text == SCOPE_NOTE));
    }

    #[test]
    fn with_budget_percent_and_tokens_side_by_side() {
        let now = 100 * DAY;
        let entries = [entry(now - 10 * DAY, 5), entry(now - HOUR, 250)];
        let r = reading(&entries, now, Some(1000), Some(500), false);
        assert_eq!(metric(&r, "session"), Some(&MetricValue::Percent(25.0)));
        assert_eq!(metric(&r, "sessionTokens"), Some(&MetricValue::Tokens(250)));
        assert_eq!(metric(&r, "weekly"), Some(&MetricValue::Percent(50.0)));
        // El reinicio de la ventana va con sus tokens.
        let reset = r.metric("sessionTokens").and_then(|m| m.resets_at_ms);
        assert_eq!(reset, Some(now - HOUR + SESSION_WINDOW_MS));
        // Ninguna etiqueta habla de límite: siempre "tu presupuesto".
        assert!(r.metrics.iter().all(|m| !m.label.contains("límite")));
        assert!(!r
            .notes
            .iter()
            .any(|n| n.text.contains("Fija un presupuesto")));
    }

    #[test]
    fn no_activity_gives_zero_not_no_data() {
        let now = 100 * DAY;
        let entries = [entry(now - 6 * HOUR, 99)];
        let r = reading(&entries, now, Some(1000), None, false);
        assert_eq!(metric(&r, "session"), Some(&MetricValue::Percent(0.0)));
        assert!(r
            .metric("sessionTokens")
            .is_some_and(|m| m.resets_at_ms.is_none()));
    }

    #[test]
    fn format_change_is_a_warning() {
        let r = reading(&[], 100 * DAY, None, None, true);
        assert!(r
            .notes
            .iter()
            .any(|n| n.kind == NoteKind::Warning && n.text == FORMAT_NOTE));
    }

    #[test]
    fn budgets_zero_means_none() {
        let b = Budgets::default();
        assert_eq!((b.session(), b.weekly()), (None, None));
        b.set(Some(10), Some(0));
        assert_eq!((b.session(), b.weekly()), (Some(10), None));
    }
}
