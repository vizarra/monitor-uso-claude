//! Lector de los registros locales de Claude Code (JSONL).
//!
//! Es la única parte de la app que conoce el formato de esos archivos, así
//! que si Claude Code lo cambia, solo hay que tocar este módulo. Formato
//! documentado en `docs/fuentes-datos.md`.
//!
//! - Solo se deserializan los campos de uso: el texto de los mensajes se
//!   salta sin copiarse ni guardarse nunca.
//! - Nada se escribe bajo `~/.claude`.
//! - Si hay archivos pero casi ninguna línea se reconoce, `format_changed`
//!   lo indica para que la app avise de que las cifras pueden no ser fiables.

use std::collections::{HashMap, VecDeque};
use std::fs::{self, File};
use std::io::{self, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};

use serde::Deserialize;

use super::claude_dir::{collect_jsonl, modified_ms};
use super::time::parse_rfc3339_ms;
use super::ProviderError;

/// Suma de tokens por tipo.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct TokenTotals {
    pub input: u64,
    pub output: u64,
    pub cache_creation: u64,
    pub cache_read: u64,
}

impl TokenTotals {
    pub fn total(&self) -> u64 {
        self.input
            .saturating_add(self.output)
            .saturating_add(self.cache_creation)
            .saturating_add(self.cache_read)
    }

    fn add(&mut self, other: &TokenTotals) {
        self.input = self.input.saturating_add(other.input);
        self.output = self.output.saturating_add(other.output);
        self.cache_creation = self.cache_creation.saturating_add(other.cache_creation);
        self.cache_read = self.cache_read.saturating_add(other.cache_read);
    }
}

// --- Parser de líneas -------------------------------------------------------

// Structs parciales: serde ignora cualquier campo no declarado, así que el
// texto de los mensajes (`message.content`) se salta sin copiarse.
#[derive(Deserialize)]
struct RawLine {
    #[serde(rename = "type")]
    kind: Option<String>,
    timestamp: Option<String>,
    #[serde(rename = "requestId")]
    request_id: Option<String>,
    message: Option<RawMessage>,
}

#[derive(Deserialize)]
struct RawMessage {
    id: Option<String>,
    usage: Option<RawUsage>,
}

#[derive(Deserialize)]
struct RawUsage {
    input_tokens: Option<u64>,
    output_tokens: Option<u64>,
    cache_creation_input_tokens: Option<u64>,
    cache_read_input_tokens: Option<u64>,
}

/// Uso extraído de una línea válida.
#[derive(Debug, PartialEq)]
struct UsageLine {
    key: String,
    ts_ms: u64,
    usage: TokenTotals,
}

/// Interpreta una línea del JSONL. Devuelve `None` si no es una respuesta
/// del asistente con uso, o si está malformada.
fn parse_line(line: &str) -> Option<UsageLine> {
    // Filtro barato: la mayoría de líneas no tienen `usage` y no merece la
    // pena analizarlas.
    if !line.contains("\"usage\"") {
        return None;
    }
    let raw: RawLine = serde_json::from_str(line).ok()?;
    if raw.kind.as_deref() != Some("assistant") {
        return None;
    }
    let message = raw.message?;
    let usage = message.usage?;
    let ts_ms = parse_rfc3339_ms(raw.timestamp.as_deref()?)?;
    // Claude Code repite `usage` en cada bloque de una misma respuesta:
    // la clave agrupa esas líneas para contarlas una sola vez.
    let key = format!("{}|{}", message.id?, raw.request_id.unwrap_or_default());
    Some(UsageLine {
        key,
        ts_ms,
        usage: TokenTotals {
            input: usage.input_tokens.unwrap_or(0),
            output: usage.output_tokens.unwrap_or(0),
            cache_creation: usage.cache_creation_input_tokens.unwrap_or(0),
            cache_read: usage.cache_read_input_tokens.unwrap_or(0),
        },
    })
}

// --- Salud del formato ------------------------------------------------------

/// Mínimo de líneas leídas para opinar sobre el formato.
const MIN_LINES_FOR_CHECK: usize = 50;
/// Mínimo de líneas del asistente para comparar cuántas se entienden.
const MIN_ASSISTANT_FOR_CHECK: usize = 20;
/// Solo cuentan las últimas líneas leídas: así, si el formato cambia, el
/// aviso no espera a que lo nuevo supere a semanas de registros antiguos.
const RECENT_LINES: usize = 200;

/// Cómo fue cada una de las últimas líneas leídas.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct LineOutcome {
    /// Parece del asistente (aunque no se entienda).
    assistant_like: bool,
    /// El parser entendió su uso.
    understood: bool,
}

/// Recuento de las últimas líneas leídas, para detectar un cambio de formato.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
struct FormatHealth {
    recent: VecDeque<LineOutcome>,
}

impl FormatHealth {
    fn record(&mut self, line: &str, understood: bool) {
        if self.recent.len() == RECENT_LINES {
            self.recent.pop_front();
        }
        self.recent.push_back(LineOutcome {
            assistant_like: line.contains(r#""type":"assistant""#),
            understood,
        });
    }

    /// `true` si hay datos de sobra y casi nada se entiende: o ninguna línea
    /// reciente es reconocible, o menos de la mitad de las del asistente.
    fn format_changed(&self) -> bool {
        let lines = self.recent.len();
        let assistant = self.recent.iter().filter(|o| o.assistant_like).count();
        let understood = self.recent.iter().filter(|o| o.understood).count();
        let nothing_understood = lines >= MIN_LINES_FOR_CHECK && understood == 0;
        let mostly_unknown =
            assistant >= MIN_ASSISTANT_FOR_CHECK && understood.saturating_mul(2) < assistant;
        nothing_understood || mostly_unknown
    }
}

// --- Libro de respuestas deduplicadas ---------------------------------------

/// Una respuesta única del asistente.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Entry {
    pub ts_ms: u64,
    pub usage: TokenTotals,
}

/// Respuestas únicas vistas hasta ahora, indexadas por `message.id|requestId`.
#[derive(Default)]
struct Ledger {
    entries: HashMap<String, Entry>,
}

impl Ledger {
    /// Añade una línea. Si la respuesta ya estaba, la última línea sustituye a
    /// la anterior (lleva el `output_tokens` definitivo). Devuelve si la
    /// línea se ha entendido.
    fn ingest(&mut self, line: &str) -> bool {
        match parse_line(line) {
            Some(u) => {
                self.entries.insert(
                    u.key,
                    Entry {
                        ts_ms: u.ts_ms,
                        usage: u.usage,
                    },
                );
                true
            }
            None => false,
        }
    }

    /// Olvida lo anterior al historial que se guarda, para que la memoria no crezca.
    fn prune_before(&mut self, since_ms: u64) {
        self.entries.retain(|_, e| e.ts_ms >= since_ms);
    }

    /// Respuestas ordenadas por hora.
    fn sorted(&self) -> Vec<Entry> {
        let mut out: Vec<Entry> = self.entries.values().copied().collect();
        out.sort_by_key(|e| e.ts_ms);
        out
    }
}

/// Suma de los tokens de las respuestas en `[from_ms, until_ms)`.
pub fn totals_between(entries: &[Entry], from_ms: u64, until_ms: u64) -> TokenTotals {
    let mut totals = TokenTotals::default();
    for e in entries
        .iter()
        .filter(|e| e.ts_ms >= from_ms && e.ts_ms < until_ms)
    {
        totals.add(&e.usage);
    }
    totals
}

// --- Lectura incremental de archivos ----------------------------------------

/// Recorre los JSONL recordando hasta qué byte se leyó cada uno, para leer
/// solo lo nuevo en cada sondeo.
pub struct Scanner {
    root: Option<PathBuf>,
    offsets: HashMap<PathBuf, u64>,
    ledger: Ledger,
    health: FormatHealth,
}

/// Lo que devuelve cada lectura.
#[derive(Debug, Clone, PartialEq)]
pub struct LogSnapshot {
    /// Respuestas únicas desde el inicio del historial, ordenadas por hora.
    pub entries: Vec<Entry>,
    /// Los archivos existen pero casi nada se entiende.
    pub format_changed: bool,
}

impl Scanner {
    pub fn new(root: Option<PathBuf>) -> Self {
        Self {
            root,
            offsets: HashMap::new(),
            ledger: Ledger::default(),
            health: FormatHealth::default(),
        }
    }

    /// Lee lo nuevo y devuelve las respuestas desde `history_start_ms`.
    pub fn scan(&mut self, history_start_ms: u64) -> Result<LogSnapshot, ProviderError> {
        let root = self
            .root
            .clone()
            .filter(|r| r.is_dir())
            .ok_or_else(|| ProviderError("no se encuentra la carpeta de Claude Code".into()))?;

        let files = collect_jsonl(&root);
        for path in &files {
            // Un archivo ilegible (bloqueado, borrado a medias…) se salta
            // y se reintenta en el siguiente sondeo.
            let _ = self.scan_file(path, history_start_ms);
        }
        self.offsets.retain(|p, _| files.contains(p));
        self.ledger.prune_before(history_start_ms);
        Ok(LogSnapshot {
            entries: self.ledger.sorted(),
            format_changed: self.health.format_changed(),
        })
    }

    fn scan_file(&mut self, path: &Path, history_start_ms: u64) -> io::Result<()> {
        let meta = fs::metadata(path)?;
        let len = meta.len();
        let offset = match self.offsets.get(path).copied() {
            // Primera vez: si no se ha tocado desde antes del historial, no
            // puede aportar nada; se marca como leído sin abrirlo.
            None if modified_ms(&meta).is_some_and(|m| m < history_start_ms) => {
                self.offsets.insert(path.to_path_buf(), len);
                return Ok(());
            }
            None => 0,
            Some(o) if o == len => return Ok(()),
            // El archivo ha encogido (reescrito): se vuelve a leer entero.
            // Las claves evitan contar dos veces lo que ya estaba.
            Some(o) if o > len => 0,
            Some(o) => o,
        };

        let mut file = File::open(path)?;
        file.seek(SeekFrom::Start(offset))?;
        let mut buf = Vec::new();
        file.take(len - offset).read_to_end(&mut buf)?;

        // Solo se procesan líneas completas; una línea a medio escribir se
        // queda para el siguiente sondeo.
        let Some(last_newline) = buf.iter().rposition(|&b| b == b'\n') else {
            return Ok(());
        };
        for line in buf[..last_newline].split(|&b| b == b'\n') {
            let text = std::str::from_utf8(line).unwrap_or("");
            if text.trim().is_empty() {
                continue;
            }
            let understood = self.ledger.ingest(text);
            self.health.record(text, understood);
        }
        self.offsets
            .insert(path.to_path_buf(), offset + last_newline as u64 + 1);
        Ok(())
    }
}

/// Lector compartido por los proveedores que usan los registros locales.
/// Cada uno lo lee en su turno; como la lectura es incremental, la segunda
/// lectura de un mismo sondeo apenas cuesta.
pub type SharedScanner = Arc<Mutex<Scanner>>;

pub fn shared_scanner(root: Option<PathBuf>) -> SharedScanner {
    Arc::new(Mutex::new(Scanner::new(root)))
}

/// Bloquea el lector aunque otro hilo haya entrado en pánico con él tomado.
pub fn lock_scanner(scanner: &SharedScanner) -> MutexGuard<'_, Scanner> {
    scanner.lock().unwrap_or_else(|p| p.into_inner())
}

#[cfg(test)]
pub mod test_support {
    use std::fs;
    use std::path::PathBuf;

    /// Carpeta temporal propia de cada test, que se borra al terminar.
    pub struct TempDir(pub PathBuf);
    impl TempDir {
        pub fn new(name: &str) -> Self {
            let dir = std::env::temp_dir()
                .join(format!("monitor-uso-claude-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).expect("temp");
            Self(dir)
        }
    }
    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    /// Línea sintética de una respuesta del asistente.
    pub fn line(id: &str, ts: &str, input: u64, output: u64) -> String {
        format!(
            r#"{{"type":"assistant","timestamp":"{ts}","requestId":"req_{id}","message":{{"id":"msg_{id}","content":[],"usage":{{"input_tokens":{input},"output_tokens":{output}}}}}}}"#
        )
    }
}

#[cfg(test)]
mod tests {
    use super::test_support::{line, TempDir};
    use super::*;
    use std::io::Write;

    fn fixture(name: &str) -> String {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures")
            .join(name);
        fs::read_to_string(path).expect("fixture")
    }

    fn ingest_all(text: &str) -> Ledger {
        let mut ledger = Ledger::default();
        for line in text.lines() {
            ledger.ingest(line);
        }
        ledger
    }

    fn total_input(snapshot: &LogSnapshot) -> u64 {
        totals_between(&snapshot.entries, 0, u64::MAX).input
    }

    #[test]
    fn basic_fixture_dedupes_streaming_lines() {
        let ledger = ingest_all(&fixture("session_basic.jsonl"));
        assert_eq!(ledger.entries.len(), 3);
        let t = totals_between(&ledger.sorted(), 0, u64::MAX);
        assert_eq!(
            t,
            TokenTotals {
                input: 31,
                output: 82,
                cache_creation: 100,
                cache_read: 1500,
            }
        );
        assert_eq!(t.total(), 1713);
    }

    #[test]
    fn malformed_fixture_only_counts_valid_lines() {
        let ledger = ingest_all(&fixture("session_malformed.jsonl"));
        let t = totals_between(&ledger.sorted(), 0, u64::MAX);
        assert_eq!((t.input, t.output), (7, 3));
    }

    #[test]
    fn range_and_pruning() {
        let ledger = ingest_all(&fixture("session_basic.jsonl"));
        // msg_A es de las 10:00:06; msg_B y msg_C, de las 10:05 y 10:06.
        let since = parse_rfc3339_ms("2026-09-20T10:05:00Z").expect("fecha");
        let t = totals_between(&ledger.sorted(), since, u64::MAX);
        assert_eq!((t.input, t.output), (21, 32));
        // El final del rango es exclusivo.
        let t = totals_between(&ledger.sorted(), 0, since);
        assert_eq!(t.input, 10);

        let mut ledger = ledger;
        ledger.prune_before(since);
        assert_eq!(ledger.entries.len(), 2);
    }

    #[test]
    fn entries_are_sorted_by_time() {
        let mut ledger = Ledger::default();
        ledger.ingest(&line("B", "2026-09-20T12:00:00Z", 1, 1));
        ledger.ingest(&line("A", "2026-09-20T10:00:00Z", 1, 1));
        let sorted = ledger.sorted();
        assert!(sorted[0].ts_ms < sorted[1].ts_ms);
    }

    #[test]
    fn non_assistant_and_foreign_lines_ignored() {
        assert!(parse_line(r#"{"type":"user","message":{"usage":{}}}"#).is_none());
        assert!(parse_line(r#"{"type":"assistant","usage":{}}"#).is_none());
        assert!(parse_line("[1,2,3]").is_none());
        assert!(
            parse_line(r#"{"type":"assistant","message":{"usage":{"input_tokens":"x"}}}"#)
                .is_none()
        );
    }

    #[test]
    fn missing_folder_gives_no_data() {
        let mut scanner = Scanner::new(Some(PathBuf::from("/no/existe/esta/carpeta")));
        assert!(scanner.scan(0).is_err());
        let mut scanner = Scanner::new(None);
        assert!(scanner.scan(0).is_err());
    }

    #[test]
    fn incremental_reading_and_partial_lines() {
        let tmp = TempDir::new("incremental");
        let sub = tmp.0.join("proyecto").join("sesion").join("subagents");
        fs::create_dir_all(&sub).expect("subagents");
        let main_file = tmp.0.join("proyecto").join("sesion.jsonl");
        let agent_file = sub.join("agente.jsonl");
        let ts = "2026-09-20T10:00:00Z";

        fs::write(&main_file, format!("{}\n", line("A", ts, 10, 1))).expect("escribir");
        fs::write(&agent_file, format!("{}\n", line("B", ts, 5, 1))).expect("escribir");

        let mut scanner = Scanner::new(Some(tmp.0.clone()));
        assert_eq!(total_input(&scanner.scan(0).expect("scan")), 15);

        // Se añade una línea completa y otra a medio escribir.
        let mut f = fs::OpenOptions::new()
            .append(true)
            .open(&main_file)
            .expect("abrir");
        let partial = line("D", ts, 1000, 1);
        let (first_half, second_half) = partial.split_at(partial.len() / 2);
        write!(f, "{}\n{first_half}", line("C", ts, 100, 1)).expect("añadir");
        assert_eq!(total_input(&scanner.scan(0).expect("scan")), 115);

        // Al completarse la línea, se cuenta una sola vez.
        writeln!(f, "{second_half}").expect("completar");
        assert_eq!(total_input(&scanner.scan(0).expect("scan")), 1115);
        assert_eq!(total_input(&scanner.scan(0).expect("scan")), 1115);
    }

    #[test]
    fn rewritten_file_is_reread_without_double_counting() {
        let tmp = TempDir::new("rewrite");
        let file = tmp.0.join("s.jsonl");
        let ts = "2026-09-20T10:00:00Z";
        fs::write(
            &file,
            format!("{}\n{}\n", line("A", ts, 10, 1), line("B", ts, 20, 1)),
        )
        .expect("escribir");
        let mut scanner = Scanner::new(Some(tmp.0.clone()));
        assert_eq!(total_input(&scanner.scan(0).expect("scan")), 30);

        // Más corto que antes: se relee desde el principio.
        fs::write(&file, format!("{}\n", line("A", ts, 10, 1))).expect("reescribir");
        assert_eq!(total_input(&scanner.scan(0).expect("scan")), 30);
    }

    #[test]
    fn known_format_is_healthy() {
        let tmp = TempDir::new("healthy");
        let mut text = String::new();
        for i in 0..60 {
            // Mezcla realista: líneas del usuario y del asistente.
            text.push_str(r#"{"type":"user","message":{"content":"…"}}"#);
            text.push('\n');
            text.push_str(&line(&i.to_string(), "2026-09-20T10:00:00Z", 1, 1));
            text.push('\n');
        }
        fs::write(tmp.0.join("s.jsonl"), text).expect("escribir");
        let mut scanner = Scanner::new(Some(tmp.0.clone()));
        assert!(!scanner.scan(0).expect("scan").format_changed);
    }

    #[test]
    fn unknown_format_is_detected() {
        // Las líneas del asistente ya no traen `message.usage`.
        let tmp = TempDir::new("changed");
        let mut text = String::new();
        for i in 0..30 {
            text.push_str(&format!(
                r#"{{"type":"assistant","timestamp":"2026-09-20T10:00:00Z","message":{{"id":"m{i}","tokens":{{"in":1}}}}}}"#
            ));
            text.push('\n');
        }
        fs::write(tmp.0.join("s.jsonl"), text).expect("escribir");
        let mut scanner = Scanner::new(Some(tmp.0.clone()));
        assert!(scanner.scan(0).expect("scan").format_changed);
    }

    #[test]
    fn no_recognizable_line_at_all_is_detected() {
        // Ni siquiera el campo `type`: se renombró todo.
        let tmp = TempDir::new("renamed");
        let text: String = (0..60)
            .map(|i| format!("{{\"kind\":\"x{i}\"}}\n"))
            .collect();
        fs::write(tmp.0.join("s.jsonl"), text).expect("escribir");
        let mut scanner = Scanner::new(Some(tmp.0.clone()));
        assert!(scanner.scan(0).expect("scan").format_changed);
    }

    #[test]
    fn little_data_is_not_judged() {
        let mut health = FormatHealth::default();
        for _ in 0..10 {
            health.record(r#"{"type":"assistant"}"#, false);
        }
        assert!(!health.format_changed());
    }

    #[test]
    fn change_after_long_history_is_detected_soon() {
        // Semanas de registros en el formato conocido…
        let mut health = FormatHealth::default();
        for _ in 0..5000 {
            health.record(r#"{"type":"assistant"}"#, true);
        }
        assert!(!health.format_changed());
        // …y luego unas pocas líneas que ya no se entienden: basta con que
        // dominen entre las recientes, no entre todas las leídas.
        for _ in 0..150 {
            health.record(r#"{"type":"assistant"}"#, false);
        }
        assert!(health.format_changed());
    }
}
