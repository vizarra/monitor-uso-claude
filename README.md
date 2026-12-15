# Monitor de uso de Claude

> [!IMPORTANT]
> **Proyecto personal y no oficial.** Esta app la he creado yo por mi cuenta y la comparto gratis, sin ánimo de lucro. No está hecha, respaldada ni revisada por Anthropic, la empresa que desarrolla Claude. "Claude" y "Anthropic" son marcas de Anthropic y aquí solo se usan para indicar con qué servicio funciona la app.

> [!WARNING]
> **Las versiones 0.1.x (hasta la v0.1.6) quedan obsoletas.** Para leer los límites del plan reutilizaban el token de inicio de sesión de Claude Code, un método de acceso que no se admite. Desde la **v0.2.0** la app no lee esas credenciales ni hace peticiones con ellas: todo sale de los registros locales de Claude Code. Si tienes una 0.1.x, actualiza (Ajustes → Acerca de → Buscar actualizaciones) o instala la última versión desde [Descargar](#descargar).

App de escritorio que vive en la bandeja del sistema y muestra, con un anillo de color, una **estimación** de cuánto llevas usado de Claude Code, a partir de los registros que el propio Claude Code guarda en tu equipo:

- **Estimación (registros locales):** tokens de la ventana de 5 h actual y de los últimos 7 días, y qué porcentaje suponen de **tu presupuesto**: una cifra de tokens que fijas tú (la app te sugiere una a partir de tu historial). **No es el límite oficial del plan**, que no se puede conocer desde aquí.
- **Claude Code:** desglose de los tokens de la ventana de 5 h actual (entrada, salida y caché).
- **API de pago por uso** (opcional): tokens y coste del mes, con una Admin key de organización y la Admin API oficial.

> [!NOTE]
> La estimación **solo ve Claude Code en este equipo**. No cuenta el uso de claude.ai, de la app de escritorio, del móvil ni de Claude Code en otros equipos, aunque todo eso comparte el mismo límite del plan.

El icono es propio: no usa logos ni recursos gráficos de Anthropic o Claude.

<p>
  <img src="docs/capturas/ventana.png" alt="Ventana de detalle con la estimación de la ventana de 5 h y de los últimos 7 días (datos ficticios)" width="280">
  <img src="docs/capturas/ajustes.png" alt="Ajustes con el presupuesto de referencia y su sugerencia (datos ficticios)" width="280">
  <img src="docs/capturas/widget.png" alt="Mini-widget con el anillo al 64 % de tu presupuesto (datos ficticios)" width="64">
</p>

*Capturas con datos ficticios.*

## Descargar

| Sistema | Descarga |
| --- | --- |
| **Windows 10/11** | [**Instalador (.exe)**](https://github.com/vizarra/monitor-uso-claude/releases/latest/download/monitor-uso-claude_windows_x64-setup.exe) · alternativa: [.msi](https://github.com/vizarra/monitor-uso-claude/releases/latest/download/monitor-uso-claude_windows_x64.msi) |
| **macOS** (Apple Silicon: M1, M2…) · *experimental* | [**Imagen de disco (.dmg)**](https://github.com/vizarra/monitor-uso-claude/releases/latest/download/monitor-uso-claude_darwin_aarch64.dmg) |
| **Linux:** Ubuntu, Debian, Mint… · *experimental* | [**Paquete .deb**](https://github.com/vizarra/monitor-uso-claude/releases/latest/download/monitor-uso-claude_linux_amd64.deb) |
| **Linux:** Fedora, openSUSE… · *experimental* | [**Paquete .rpm**](https://github.com/vizarra/monitor-uso-claude/releases/latest/download/monitor-uso-claude_linux_x86_64.rpm) |
| **Linux:** otras distribuciones · *experimental* | [**AppImage**](https://github.com/vizarra/monitor-uso-claude/releases/latest/download/monitor-uso-claude_linux_amd64.AppImage) (sin instalar: dale permiso de ejecución y ábrela) |

Los enlaces descargan siempre la última versión. Todas las versiones están en [Releases](https://github.com/vizarra/monitor-uso-claude/releases). No hay versión para Mac con procesador Intel.

Los instaladores no están firmados, así que la primera vez el sistema mostrará un aviso: en [Instalación](#instalación) se explica cómo continuar en cada sistema.

## Cómo se usa

- **El anillo** refleja el porcentaje de **tu presupuesto** de 5 h: verde por debajo del 50 %, naranja hasta el 80 % y rojo a partir del 80 %. Gris con una raya significa "sin datos": aún no has fijado un presupuesto, no hay lectura o la lectura falló. Sin actividad en las últimas 5 h, el anillo aparece vacío (0 %).
- **La ventana de 5 h** se deduce de los registros: empieza con tu primera respuesta de Claude Code después de que se cierre la anterior y dura 5 h. **Los 7 días** son una suma móvil. Es una aproximación: las horas reales de reinicio del plan no se pueden conocer desde aquí.
- **Pasa el ratón** por encima para ver un resumen, o **haz clic** para abrir la ventana con el desglose. La ventana se cierra al hacer clic fuera.
- **⟳ Recargar datos** (en la ventana, o con clic derecho en el icono): vuelve a leer los registros al momento.
- **Clic derecho:** Abrir, Recargar datos y Salir.
- **En Windows 11**, la ventana tiene aspecto de cristal: deja ver desenfocado lo que hay detrás, con un tono claro u oscuro según el tema de Windows. En Windows 10, Linux y macOS se ve con fondo sólido.
- **⚙ Ajustes:** intervalo de consulta (de 1 a 60 min), secciones visibles, presupuesto de referencia, número dentro del icono, alertas, arranque con el sistema, mini-widget (con su tamaño y su número), Admin key y "Acerca de" (versión, enlace al repo y actualizaciones).

### Presupuesto de referencia

En **Ajustes → Presupuesto de referencia** fijas cuántos tokens (en millones) consideras tu presupuesto para una ventana de 5 h y para 7 días. El porcentaje del anillo, del widget, del resumen y de las alertas es siempre **de ese presupuesto**.

- Si tienes **al menos una semana de registros**, la app sugiere como presupuesto lo máximo que has usado en una ventana de 5 h y en 7 días durante las últimas 4 semanas. **Usar la sugerencia** la copia en los campos.
- Con **menos de una semana**, no sugiere nada (sería una cifra inventada): fíjalo a mano. Mientras no haya presupuesto, solo se muestran los tokens.
- Se cuentan todos los tokens de las respuestas (entrada, salida, escritura y lectura de caché), deduplicados.

### Actualizaciones

En **Ajustes → Acerca de → Buscar actualizaciones**, la app consulta la última release en GitHub. Si hay una versión nueva, **Instalar y reiniciar** la descarga, comprueba su firma, la instala y vuelve a abrir la app. Nunca lo comprueba por su cuenta: solo al pulsar el botón.

- Funciona a partir de la versión 0.1.3: si tienes una anterior, instala la nueva a mano una vez.
- En Linux solo está garantizado con la **AppImage**; con el `.deb` o el `.rpm`, actualiza descargando el paquete nuevo.

### Alertas

Por defecto se avisa con una notificación del sistema al llegar al **80 %** y al **95 %** de **tu presupuesto** de 5 h y de 7 días: una sola vez por ventana de 5 h y, para los 7 días, una vez por semana natural (de lunes a domingo, UTC). Sin presupuesto no hay alertas. Se cambian en Ajustes → Alertas (hasta tres valores; vacío para no avisar).

### Mini-widget

Windows 11 solo muestra la bandeja en la barra de la **pantalla principal**. Si trabajas en otra pantalla, activa en Ajustes → Sistema el **mini-widget flotante**: un anillo pequeño, siempre visible, que puedes arrastrar a cualquier pantalla. Con un clic abre la ventana de detalle.

El anillo refleja el porcentaje de tu presupuesto de 5 h con los mismos colores que el icono, y en el centro muestra el porcentaje (se puede quitar con "Mostrar el porcentaje en el widget"). Hay cuatro tamaños: mini, pequeño, mediano (por defecto) y grande.

## Instalación

Descarga el instalador de tu sistema desde la tabla de [Descargar](#descargar).

Los instaladores **no están firmados**, así que el sistema avisará la primera vez:

### Windows 10/11

1. Ejecuta el `.msi` o el `-setup.exe`.
2. Si aparece **"Windows protegió tu PC"** (SmartScreen), pulsa **Más información → Ejecutar de todos modos**.
3. **Fija el icono en la barra de tareas.** Windows 11 esconde los iconos nuevos en el desplegable (^). Lo más fiable es **arrastrar el anillo** desde el desplegable y soltarlo justo entre la ^ y los iconos de red o sonido; en otro sitio aparece el símbolo de prohibido. La alternativa (clic derecho en la barra de tareas → **Configuración de la barra de tareas** → **Otros iconos de la bandeja del sistema** → activar **Monitor de uso de Claude**) no siempre surte efecto en Windows 11. La propia app muestra un aviso con estas instrucciones.

Requiere WebView2, que ya viene con Windows 10/11 actualizados.

### macOS

1. Abre el `.dmg` y arrastra la app a Aplicaciones.
2. La primera vez, macOS la bloqueará por no estar firmada. Ve a **Ajustes del Sistema → Privacidad y seguridad** y pulsa **Abrir igualmente**.

La app vive en la barra de menús, sin icono en el Dock.

### Linux

Hay paquete `.deb`, `.rpm` y `.AppImage`. En **Ubuntu 24.04** no hace falta nada más: ya trae todo lo necesario para la bandeja. En otras distribuciones, la bandeja depende de **`libayatana-appindicator`**:

```bash
# Debian y derivadas (Ubuntu ya lo trae)
sudo apt install libayatana-appindicator3-1
```

- **GNOME sin los ajustes de Ubuntu** (Debian, Fedora…) no muestra iconos de bandeja de serie: instala la extensión **[AppIndicator and KStatusNotifierItem Support](https://extensions.gnome.org/extension/615/appindicator-support/)**. Ubuntu la trae activada.
- En Linux el icono de la bandeja no recibe clics ni muestra el resumen al pasar el ratón (AppIndicator no lo permite): la ventana se abre con **clic derecho → Abrir**.
- La Admin key se guarda en el llavero del escritorio (Secret Service: GNOME Keyring o KWallet).
- Con **Wayland** (lo normal en Ubuntu) las apps no pueden colocar sus ventanas: la ventana de detalle y el mini-widget se abren arriba a la izquierda y el widget no recuerda su posición. Mientras la ventana está abierta, la app aparece también en el dock.

## Requisitos

- **Para la estimación y los tokens:** haber usado **Claude Code** en este equipo. La app no necesita ni lee tus credenciales.
- **Para la API:** una **Admin key** (`sk-ant-admin…`). Solo existe en cuentas de **organización** de Claude Console; con una cuenta individual, la sección de API queda desactivada.

## Fuentes de datos

| Sección | De dónde sale | Oficial |
|---|---|---|
| Estimación y Claude Code | Registros JSONL que Claude Code guarda en `~/.claude/projects/` (o `$CLAUDE_CONFIG_DIR/projects`). Sin conexión a internet | No (formato interno) |
| API | Admin API de uso y costes (`/v1/organizations/usage_report/messages` y `/cost_report`), solo con una Admin key | Sí |

Detalles técnicos en [`docs/fuentes-datos.md`](docs/fuentes-datos.md).

**El formato de los registros es interno de Claude Code** y puede cambiar sin aviso. El lector está aislado en un módulo con tests y, si hay registros pero casi ninguna línea se reconoce, la ventana muestra un aviso: "el formato de los registros de Claude Code parece haber cambiado".

## Privacidad

- **Sin Admin key, la app no se conecta a ningún servidor** salvo a **`github.com`** cuando pulsas "Buscar actualizaciones". Con Admin key, además consulta la Admin API en **`api.anthropic.com`**. Sin telemetría.
- **No lee las credenciales de Claude Code** (ni `.credentials.json` ni el llavero) desde la v0.2.0.
- **Admin key:** solo en el llavero del sistema (Credential Manager, Keychain o Secret Service). Ninguna pantalla la vuelve a mostrar.
- **Conversaciones:** de los JSONL solo se leen los campos de uso. El contenido de los mensajes nunca se guarda ni se muestra.
- **Nunca escribe en `~/.claude`.** Sus ajustes van en la carpeta de configuración del sistema, en la subcarpeta `monitor-uso-claude` (`%APPDATA%` en Windows, `~/Library/Application Support` en macOS y `~/.config` en Linux).

## Consumo

En reposo, con la ventana cerrada, la app es un solo proceso: unos **20 MB de RAM** (4,5 MB de memoria privada) y **0 % de CPU** entre consultas, medido en Windows con la v0.1.x. La v0.2.0 guarda además en memoria el uso (solo cifras, sin texto) de las últimas 4 semanas para sugerir el presupuesto. La ventana de detalle se crea al abrirla y se destruye al cerrarla. El mini-widget, si está activo, mantiene un webview abierto y sube el consumo.

## Estado por plataforma

| Sistema | Estado | Detalles |
| --- | --- | --- |
| **Windows 10/11** | ✅ Probado | Uso diario con la v0.1.x. La v0.2.0, con tests y arranque sobre registros sintéticos. |
| **Ubuntu 24.04** | ✅ Probado | En máquina virtual (GNOME, Wayland) con la v0.1.x: bandeja, ventana, llavero y arranque con el sistema. Pendiente: alertas. |
| **Ubuntu 22.04** | 🧪 En pruebas | Compila en CI; pendiente de confirmar que arranca (versión de `glibc`). |
| **macOS (Apple Silicon)** | 🧪 En pruebas | Compila en CI; sin probar en un Mac. |
| **Otras distribuciones Linux** | ❔ Sin probar | Deberían funcionar con `libayatana-appindicator` instalado. |
| **macOS (Intel)** | ❌ No disponible | No se genera versión para este procesador. |

Si lo pruebas en un sistema marcado como "en pruebas", me ayuda mucho que abras un [issue](https://github.com/vizarra/monitor-uso-claude/issues) contando si funciona o qué falla.

## Desarrollo

Requisitos: Rust estable, Node 22 y las [dependencias de Tauri 2](https://tauri.app/start/prerequisites/) de tu sistema.

```bash
npm ci
npm run tauri dev                                          # desarrollo
cargo test --manifest-path src-tauri/Cargo.toml            # tests
cargo clippy --manifest-path src-tauri/Cargo.toml -- -D warnings
cargo fmt --manifest-path src-tauri/Cargo.toml --check
npx tsc --noEmit                                           # tipos del frontend
npm run tauri build                                        # instaladores locales
```

Para publicar una versión: sube una etiqueta `vX.Y.Z`. El workflow `release.yml` genera los instaladores en un borrador de release, que se publica tras probarlo.

Las capturas del README se generan con datos ficticios, sin leer nada del equipo: ver [`scripts/capturas/`](scripts/capturas/).

## Licencia

[MIT](LICENSE). Herramienta personal no oficial, sin relación con Anthropic.

---

## English summary

**Claude usage monitor** is an unofficial, personal desktop tray app (Tauri 2 + Rust + TypeScript) for Windows, macOS and Linux. It is not made, endorsed or reviewed by Anthropic.

- It shows an **estimate** of your Claude Code usage over the current 5-hour window and the last 7 days, read from the **local log files Claude Code writes on your machine** (`~/.claude/projects/*.jsonl`). It never reads Claude Code's credentials and, without an Admin key, makes no network requests.
- The percentage is **of your own budget**: a token amount you set (the app suggests your historical maximum once there is at least a week of logs). **It is not the official plan limit**, which cannot be known from local data.
- It only sees Claude Code on this computer: usage from claude.ai, the desktop app, mobile or other computers is not counted.
- Optional: monthly API tokens and cost through Anthropic's official Admin API (organization accounts only).
- **Versions 0.1.x are deprecated**: they reused Claude Code's login token to read plan limits, an access method that is not allowed. Please update to v0.2.0 or later.

Download the installer for your OS from the [Download](#descargar) table. Installers are not code-signed; only in-app updates are signed. License: MIT.
