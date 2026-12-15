# Fuentes de datos

Resultado de la investigación inicial (2026-09-25). Todos los ejemplos son sintéticos.

| Fuente | Oficial | Verificada en | Viabilidad |
| --- | --- | --- | --- |
| Registros de Claude Code (JSONL) | No (formato interno) | Windows | Las tres plataformas, misma ruta |
| API de uso y costes (Admin API) | Sí | Documentación | Independiente de la plataforma; exige cuenta de organización |

> **Desde la v0.2.0 la app no lee las credenciales de Claude Code ni hace ninguna petición con ellas.** Hasta la v0.1.6 leía el token OAuth de `~/.claude/.credentials.json` (o del llavero en macOS) y hacía una petición mínima a `/v1/messages` para leer las cabeceras de límites del plan. Ese método de acceso no se admite y se retiró: los porcentajes pasan a ser una estimación sobre los registros locales (sección 1).

---

## 1. Estimación a partir de los registros

Los registros (sección 2) solo traen tokens y hora de cada respuesta de Claude Code en este equipo. No traen ningún dato de los límites del plan: Anthropic no los publica en tokens. Por eso la app calcula:

- **Ventana de 5 h:** agrupa las respuestas ordenadas por hora. Una ventana empieza con la primera respuesta posterior al cierre de la anterior y dura 5 h. Está abierta si la hora actual cae dentro. Es una aproximación de la ventana del plan, cuyo inicio real no se conoce.
- **Últimos 7 días:** suma móvil de las respuestas en `(ahora − 7 d, ahora]`.
- **Tokens que cuentan:** todos los de cada respuesta deduplicada (entrada, salida, escritura y lectura de caché).
- **Porcentaje:** tokens ÷ **presupuesto que fija el usuario** × 100. Puede pasar de 100 (el icono lo limita).
- **Sugerencia de presupuesto:** con al menos 7 días entre la respuesta más antigua del historial (4 semanas como máximo) y ahora, el máximo de una ventana de 5 h y el máximo de la suma de cualquier periodo de 7 días. Con menos, no se sugiere nada.

**Qué no ve:** el uso de claude.ai, de la app de escritorio, del móvil y de Claude Code en otros equipos, aunque comparten el límite del plan.

**Detección de cambios de formato** (`usage_log.rs`): entre las últimas 200 líneas leídas se cuentan cuántas hay, las que parecen del asistente (`"type":"assistant"`) y las que el parser entiende. Se avisa si hay al menos 50 líneas y ninguna se entiende, o al menos 20 del asistente y se entienden menos de la mitad.

---

## 2. Registros: JSONL de Claude Code

### Ubicación

- `~/.claude/projects/<proyecto>/<sesión>.jsonl`
- Subagentes: `~/.claude/projects/<proyecto>/<sesión>/subagents/<agente>.jsonl`. También consumen tokens y se incluyen.

La misma ruta en las tres plataformas (con `dirs::home_dir()`). Claude Code permite cambiar el directorio con la variable de entorno `CLAUDE_CONFIG_DIR`: si existe, se usa `$CLAUDE_CONFIG_DIR/projects`.

### Formato

Una línea JSON por evento. Hay muchos tipos (`type`): `user`, `assistant`, `attachment`, `system`, `mode`, `file-history-snapshot`, etc. **Solo interesan las líneas `type == "assistant"` con `message.usage`.**

Campos que se leen (el resto, incluido `message.content`, se ignora y nunca se deserializa):

```
type: string                       "assistant"
timestamp: string                  RFC 3339 (UTC, con "Z")
requestId: string
sessionId: string
isSidechain: boolean
message.id: string
message.model: string
message.usage.input_tokens: number
message.usage.output_tokens: number
message.usage.cache_creation_input_tokens: number
message.usage.cache_read_input_tokens: number
```

Campos opcionales observados en `message.usage` que no se necesitan: `cache_creation.ephemeral_5m_input_tokens`, `cache_creation.ephemeral_1h_input_tokens`, `server_tool_use.*`, `output_tokens_details.thinking_tokens`, `service_tier`, `speed`, `inference_geo`, `iterations`.

### Duplicados

Claude Code escribe varias líneas `assistant` por respuesta (una por bloque de contenido) con el mismo `message.id` y `requestId`, y repite `usage`. En los datos reales: ~4 100 líneas con `usage` para ~2 300 respuestas únicas. En algunos duplicados `output_tokens` crece entre líneas (nunca disminuye) y el resto de campos es igual.

**Regla:** agrupar por `message.id` + `requestId` y quedarse con la última línea (la de mayor `output_tokens`). Sumar sin deduplicar casi duplicaría el total.

### Robustez

- En las pruebas no apareció ninguna línea malformada, pero la última línea puede estar a medio escribir: se ignora y se relee en el siguiente sondeo (la posición guardada debe quedarse al principio de la línea incompleta).
- Los campos de `usage` que falten cuentan como 0.

---

## 3. API de uso y costes (Admin API)

Documentación oficial: <https://platform.claude.com/docs/en/manage-claude/usage-cost-api>.

**Requisito:** una Admin API key (`sk-ant-admin01-...`), que solo existe en cuentas de **organización** de Claude Console. Las cuentas individuales no tienen Admin API.

Cabeceras comunes:

```
x-api-key: <ADMIN_KEY>
anthropic-version: 2023-06-01
```

Frescura: los datos aparecen en unos 5 min. Frecuencia máxima recomendada: una petición por minuto (encaja con el mínimo de 60 s).

### Uso: `GET /v1/organizations/usage_report/messages`

Parámetros relevantes: `starting_at` (RFC 3339, obligatorio), `ending_at`, `bucket_width` (`1m` | `1h` | `1d`, por defecto `1d`), `group_by[]` (`model`, `workspace_id`, `api_key_id`, …), `limit` (1d: máx. 31; 1h: máx. 168; 1m: máx. 1440), `page`.

```json
{
  "data": [
    {
      "starting_at": "2026-09-01T00:00:00Z",
      "ending_at": "2026-09-02T00:00:00Z",
      "results": [
        {
          "uncached_input_tokens": 1500,
          "cache_creation": { "ephemeral_5m_input_tokens": 0, "ephemeral_1h_input_tokens": 0 },
          "cache_read_input_tokens": 200,
          "output_tokens": 500,
          "server_tool_use": { "web_search_requests": 0 },
          "model": "claude-sonnet-5",
          "api_key_id": null, "workspace_id": null, "service_tier": null,
          "context_window": null, "inference_geo": null,
          "account_id": null, "service_account_id": null
        }
      ]
    }
  ],
  "has_more": false,
  "next_page": null
}
```

Los campos de agrupación valen `null` si no se agrupa por ellos. Los días sin uso aparecen con `results: []`.

### Coste: `GET /v1/organizations/cost_report`

Parámetros: `starting_at`, `ending_at`, `bucket_width` (solo `1d`), `group_by[]` (`description`, `workspace_id`), `limit` (1–31, por defecto 7), `page`.

```json
{
  "data": [
    {
      "starting_at": "2026-09-01T00:00:00Z",
      "ending_at": "2026-09-02T00:00:00Z",
      "results": [
        { "amount": "123.45", "currency": "USD", "cost_type": null, "description": null,
          "model": null, "token_type": null, "service_tier": null,
          "context_window": null, "inference_geo": null, "workspace_id": null }
      ]
    }
  ],
  "has_more": false,
  "next_page": null
}
```

**`amount` es un string decimal en centavos:** `"123.45"` son 1,2345 USD. Se parsea como decimal, no como entero. El coste de Priority Tier no aparece en este endpoint.

### Paginación

Si `has_more` es `true`, repetir la petición con `page=<next_page>`. Para "mes en curso" con `bucket_width=1d` y `limit=31` basta una página.

### Plan para la app

- Periodo: desde el día 1 del mes actual (UTC) hasta ahora.
- Uso: `usage_report/messages` con `bucket_width=1d`, sumando todos los buckets.
- Coste: `cost_report` sin agrupar, sumando `amount` de todos los buckets.
