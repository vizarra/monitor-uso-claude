# Cambios

## v0.2.0

**Las versiones 0.1.x (hasta la v0.1.6) quedan obsoletas.** Para leer los límites del plan Pro/Max reutilizaban el token de inicio de sesión de Claude Code: leían `~/.claude/.credentials.json` (o el llavero en macOS) y hacían una petición mínima a la API con él. Ese método de acceso no se admite, así que se ha retirado por completo.

- **La app ya no lee las credenciales de Claude Code ni hace peticiones con ellas.** Sin Admin key, no se conecta a ningún servidor (salvo a GitHub al pulsar "Buscar actualizaciones").
- **Nueva sección "Estimación (registros locales)"**, en lugar de "Plan Pro/Max": tokens de la ventana de 5 h actual y de los últimos 7 días, sacados de los registros que Claude Code guarda en tu equipo.
- **El porcentaje es de tu presupuesto**, no del límite oficial del plan (que no se puede conocer desde aquí). Lo fijas en Ajustes → Presupuesto de referencia. Con al menos una semana de registros, la app sugiere tu máximo de las últimas 4 semanas; con menos, no sugiere nada y solo muestra tokens.
- **Solo cuenta Claude Code en este equipo:** no incluye claude.ai, la app de escritorio, el móvil ni Claude Code en otros equipos. La ventana, el tooltip y el README lo indican.
- **Aviso de formato:** si Claude Code cambia el formato de sus registros y la app deja de entenderlos, la ventana lo avisa.
- **Alertas** sobre tu presupuesto: una por ventana de 5 h y, para los 7 días, una por semana natural.
- Se conservan tus ajustes de la 0.1.x. El presupuesto empieza vacío.
- Sin cambios: sección de la API (Admin API oficial), mini-widget, arranque con el sistema y actualizador.

## v0.1.6 y anteriores

Obsoletas: ver la nota de la v0.2.0.
