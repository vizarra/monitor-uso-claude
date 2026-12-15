//! Proveedor de tokens: desglose del uso de Claude Code en la ventana de
//! 5 h actual, a partir de sus registros locales (ver `usage_log.rs`).

use std::sync::Arc;

use super::estimate::{blocks, current_block, FORMAT_NOTE};
use super::usage_log::{lock_scanner, totals_between, Entry, SharedScanner, TokenTotals};
use super::{
    now_ms, FetchFuture, Metric, MetricValue, Note, Provider, ProviderError, ProviderId, Reading,
    HISTORY_MS,
};

/// Totales de la ventana de 5 h abierta (todo a cero si no hay ninguna).
fn window_totals(entries: &[Entry], now: u64) -> TokenTotals {
    match current_block(&blocks(entries), now) {
        Some(b) => totals_between(entries, b.start_ms, b.end_ms()),
        None => TokenTotals::default(),
    }
}

fn reading(t: &TokenTotals, format_changed: bool) -> Reading {
    let metric = |key, label, value| Metric {
        key,
        label,
        value: MetricValue::Tokens(value),
        resets_at_ms: None,
    };
    let mut reading = Reading::new(vec![
        metric("total", "Total (ventana de 5 h actual)", t.total()),
        metric("input", "Entrada", t.input),
        metric("output", "Salida", t.output),
        metric("cacheWrite", "Escritura en caché", t.cache_creation),
        metric("cacheRead", "Lectura de caché", t.cache_read),
    ]);
    if format_changed {
        reading.notes.push(Note::warning(FORMAT_NOTE));
    }
    reading
}

pub struct TokensProvider {
    scanner: SharedScanner,
}

impl TokensProvider {
    pub fn new(scanner: SharedScanner) -> Self {
        Self { scanner }
    }
}

impl Provider for TokensProvider {
    fn id(&self) -> ProviderId {
        ProviderId::Tokens
    }

    fn fetch(&self) -> FetchFuture<'_> {
        let scanner = Arc::clone(&self.scanner);
        Box::pin(async move {
            // La lectura de disco es bloqueante: va a un hilo aparte para no
            // frenar el resto de la app.
            tokio::task::spawn_blocking(move || {
                let now = now_ms();
                let log = lock_scanner(&scanner).scan(now.saturating_sub(HISTORY_MS))?;
                Ok(reading(
                    &window_totals(&log.entries, now),
                    log.format_changed,
                ))
            })
            .await
            .unwrap_or_else(|_| Err(ProviderError("error interno al leer los tokens".into())))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOUR: u64 = 60 * 60 * 1000;

    fn entry(ts_ms: u64, input: u64, cache_read: u64) -> Entry {
        Entry {
            ts_ms,
            usage: TokenTotals {
                input,
                cache_read,
                ..TokenTotals::default()
            },
        }
    }

    #[test]
    fn only_the_open_window_counts() {
        let now = 1000 * HOUR;
        let entries = [
            entry(now - 8 * HOUR, 1000, 0), // ventana anterior, ya cerrada
            entry(now - 2 * HOUR, 10, 100),
            entry(now - HOUR, 5, 50),
        ];
        let t = window_totals(&entries, now);
        assert_eq!((t.input, t.cache_read, t.total()), (15, 150, 165));
    }

    #[test]
    fn no_open_window_is_zero() {
        let now = 1000 * HOUR;
        assert_eq!(
            window_totals(&[entry(now - 6 * HOUR, 7, 0)], now),
            TokenTotals::default()
        );
    }

    #[test]
    fn format_warning_is_passed_on() {
        let r = reading(&TokenTotals::default(), true);
        assert_eq!(r.notes, vec![Note::warning(FORMAT_NOTE)]);
        assert!(reading(&TokenTotals::default(), false).notes.is_empty());
    }
}
