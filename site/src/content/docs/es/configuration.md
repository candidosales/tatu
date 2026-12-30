---
title: Configuración
description: Variables de entorno en tatu.env y el payload del webhook de alertas.
---

## Aplica los ajustes

Edita `/srv/tatu/tatu.env` como root. Mantén el modo `0600`. Tanto systemd como el wrapper de la CLI lo leen, así que usa asignaciones simples `NOMBRE=valor` y pon entre comillas los valores con espacios. Conserva el session secret generado. Consulta la [plantilla del instalador](https://github.com/candidosales/tatu/blob/main/deploy/tatu.env.example) para ver el archivo inicial.

Tras cambiar el archivo, ejecuta `systemctl restart tatu` y comprueba `systemctl is-active tatu`. La siguiente llamada a la CLI lee los nuevos valores de inmediato. Para cambios de Caddy, ejecuta también [`tatu task caddy:sync`](/tatu/es/cli/#regenera-el-caddyfile) cuando los puertos estén libres. Si cambia el hostname de los hooks, actualiza el DNS y los destinos de webhook en tu proveedor Git.

Usa [Variables](/tatu/es/apps/#variables) para una app concreta. Mantén los ajustes del panel fuera de los repositorios de las apps.

## Referencia del entorno

| Variable | Por defecto | Descripción |
| :--- | :--- | :--- |
| `TATU_HOOKS_SITE` | obligatoria | Hostname público en el que Caddy sirve `/hooks/*` y `/health` |
| `TATU_CADDY_GLOBAL` | `""` | Opciones globales de Caddy, normalmente `email you@example.com` |
| `TATU_SESSION_SECRET` | generado | Firma las cookies de sesión; al menos 32 bytes aleatorios |
| `HOST` | obligatoria | URL del panel, `http://127.0.0.1:5150` |
| `DATABASE_URL` | obligatoria | Archivo SQLite, `sqlite:///srv/tatu/tatu.sqlite?mode=rwc` |
| `PORT` | `5150` | Puerto del panel |
| `BINDING` | `127.0.0.1` | Dirección del panel; mantenla local |
| `TATU_WEB_DIR` | `frontend/dist` | Frontend compilado. El instalador define `/srv/tatu/web` |
| `TATU_APPS_DIR` | `/srv/tatu/apps` | Un checkout por app |
| `TATU_LOGS_DIR` | `/srv/tatu/logs` | Logs de despliegue |
| `TATU_ENV_DIR` | `/srv/tatu/env` | Archivos `.env` de cada app |
| `TATU_KEYS_DIR` | `/srv/tatu/keys` | Deploy keys de cada app |
| `TATU_CADDYFILE` | `/srv/tatu/Caddyfile` | Caddyfile que escribe Tatu |
| `TATU_ROOT_SOCKET` | `/run/tatu-root.sock` | Socket del helper root |
| `TATU_GITHUB_API` | `https://api.github.com` | Base de la API de GitHub, normalmente sin cambios |
| `TATU_GITHUB_WEB` | `https://github.com` | Base de las URLs de instalación y clone de GitHub |
| `TATU_MAIL_API` | Por defecto del proveedor | Cambia el endpoint para pruebas |
| `LOG_LEVEL` | `info` | Nivel de log del servidor |
| `TATU_ALERT_TO` | `""` | Email que recibe las alertas |
| `TATU_ALERT_FROM` | — | Remitente, en un dominio verificado con el proveedor |
| `TATU_MAIL_PROVIDER` | `resend` | `resend` o `cloudflare` |
| `TATU_MAIL_KEY` | — | API key de Resend o API token de Cloudflare con permiso de envío de email |
| `TATU_CF_ACCOUNT` | — | ID de cuenta de Cloudflare, con `cloudflare` |
| `TATU_SLACK_URL` | `""` | URL del incoming webhook de Slack |
| `TATU_WEBHOOK_URL` | `""` | URL que recibe cada alerta como JSON firmado |
| `TATU_WEBHOOK_SECRET` | — | Secreto de firma, con `TATU_WEBHOOK_URL` |
| `TATU_ALERT_CPU` / `TATU_ALERT_MEM` | `90` | Porcentaje que, mantenido durante 5 comprobaciones, envía una alerta |
| `TATU_ALERT_EVERY` | `60` | Segundos entre comprobaciones |

## Base de datos del panel

Estos ajustes avanzados afectan a la base de datos del propio panel. Las credenciales de las bases de datos de las apps van en la pestaña Variables de cada app. Deja los ajustes del pool en sus valores de producción salvo que hayas medido un motivo para cambiarlos.

| Variable | Por defecto | Función |
|---|---|---|
| `DB_AUTO_MIGRATE` | `true` | Aplica las migraciones pendientes al arrancar. [Haz backup](/tatu/es/backups/) antes de actualizar. |
| `DB_LOGGING` | `false` | Registra las consultas SQL en el log |
| `DB_CONNECT_TIMEOUT` | `500` | Timeout para obtener una conexión |
| `DB_IDLE_TIMEOUT` | `500` | Timeout de conexión inactiva |
| `DB_MIN_CONNECTIONS` | `1` | Tamaño mínimo del pool |
| `DB_MAX_CONNECTIONS` | `10` | Tamaño máximo del pool |

## Alertas

Hasta que guardes ajustes en el panel, Tatu lee los canales y umbrales del entorno. Después, los valores guardados en SQLite tienen prioridad, incluidos los canales vacíos. Cámbialos en **Servidor → Alertas**. `TATU_ALERT_EVERY` sigue controlando el intervalo de comprobación. Usa un número positivo de segundos. Consulta [reglas de alerta y pruebas de envío](/tatu/es/alerts/).

## Payload del webhook

Tatu envía un `POST` con `Content-Type: application/json`. El header `X-Tatu-Event` coincide con el `event` del cuerpo. Responde con un 2xx en menos de 15 segundos. Este es un ejemplo de alerta de app.

```json
{
  "event": "down",
  "rule": "apps",
  "key": "app shop",
  "ok": false,
  "title": "shop down",
  "at": "2026-12-12T11:51:24Z",
  "rows": { "Service": "web · exited", "Server": "vps-1" },
  "log": ["…last log lines…"],
  "fix": null,
  "url": "http://127.0.0.1:5150/apps/shop/logs"
}
```

`event` es `down`, `resolved`, `deploy_failed` o `test`. Una alerta y su `resolved` comparten `key`. `X-Tatu-Signature: sha256=<hex>` es el HMAC-SHA256 del cuerpo sin procesar con el secreto; compáralo antes de confiar en el cuerpo.

```sh
printf '%s' "$BODY" | openssl dgst -sha256 -hmac "$TATU_WEBHOOK_SECRET" | sed 's/^.* /sha256=/'
```

Añadir o cambiar la URL del webhook en el panel genera un secreto y lo muestra una sola vez. Guardar una URL sin cambios conserva el secreto actual. En una configuración solo por entorno, define tanto `TATU_WEBHOOK_URL` como `TATU_WEBHOOK_SECRET`.

Usa los bytes exactos recibidos antes de parsear o reformatear el JSON. Define `BODY` con los bytes recibidos y `TATU_WEBHOOK_SECRET` con el secreto de firma. El ejemplo de shell imprime el header esperado para una comparación manual. Solo `down` y `resolved` forman un par. Trata `deploy_failed` y `test` por separado. Campos como `fix` y `url` pueden ser null.
