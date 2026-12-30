---
title: Alertas
description: Configura el envío por email, Slack o webhook firmado y entiende las ocho reglas de alerta.
---

Abre **Servidor → Alertas** (`/server/alerts`). Elige uno o más canales. Sin canales configurados, Tatu no envía nada.

## Configura y prueba el envío

| Canal | Qué escribir |
|---|---|
| Resend | Destinatario, remitente en un dominio verificado y una API key de Resend |
| Cloudflare | Destinatario, remitente verificado, ID de cuenta y API token con permiso de envío de email |
| Slack | La URL del incoming webhook del canal de destino |
| Webhook | Un endpoint HTTPS que acepte [JSON firmado](/tatu/es/configuration/#payload-del-webhook) |

Guarda y elige **Enviar prueba**. Revisa cada destino. La prueba indica qué canales fallaron. Al añadir o cambiar una URL de webhook, copia de inmediato el secreto de firma de la respuesta al guardar. Guardar la misma URL conserva el secreto actual.

![Página de alertas con controles de email, Slack, webhook y reglas](../../../../../docs/alerts.webp)

Los ajustes del panel se aplican sin reiniciar y reemplazan los [valores por defecto del entorno](/tatu/es/configuration/#alertas). Usa un destino donde los destinatarios puedan ver fragmentos de logs y respuestas de cron. Los enlaces al panel usan `HOST` y normalmente requieren el túnel SSH.

## Cuándo envía Tatu una notificación

| Regla | Disparador |
|---|---|
| Apps | Un contenedor se cae o se reinicia, o una app tiene contenedores pero ninguno en ejecución |
| Despliegue | Cada despliegue fallido, incluido un fallo seguido de un rollback correcto |
| Disco | Al menos un 95% usado en el sistema de archivos del directorio de trabajo de Tatu. La página del servidor avisa desde el 80%. |
| CPU | En el umbral configurado o por encima durante cinco comprobaciones seguidas |
| Memoria | En el umbral configurado o por encima durante cinco comprobaciones seguidas |
| Servicios | Docker falla su comprobación de versión o el puerto de administración local de Caddy no responde |
| Puertos | Un contenedor Docker publica un puerto en todas las interfaces |
| Cron | La ejecución más reciente de un job activado falló |
| Backups | El [backup](/tatu/es/backups/) más reciente de una base falló |

Por defecto las comprobaciones se ejecutan cada 60 segundos y ambos umbrales de recursos son del 90%. En las condiciones vigiladas, Tatu envía `down` cuando aparece el problema y `resolved` cuando desaparece. Un reinicio borra el historial de notificaciones en memoria, así que un incidente en curso puede generar otro mensaje.

Los despliegues fallidos envían `deploy_failed` uno a uno. Un despliegue correcto posterior no envía el `resolved` correspondiente. Usa el historial de despliegues para confirmar la recuperación.

![Email de alerta con la app afectada y logs recientes](../../../../../docs/alert-mail.webp)

Si un canal falla, corrige los ajustes y envía otra prueba. El bucle de monitorización no reintenta el envío en cada comprobación mientras persiste la misma condición.

## Vigila Tatu desde fuera

Las alertas se ejecutan dentro de Tatu, así que se detienen cuando Tatu o el servidor se detiene. Apunta un monitor de disponibilidad en otra máquina o servicio a tu hostname de webhooks:

```text
https://hooks.example.com/health
```

Responde 200 mientras Tatu y su base de datos funcionan. Cuando Tatu cae, Caddy responde 502 aunque tus apps sigan en línea. Cuando cae el servidor, nada responde. La dirección funciona una vez que el [sitio de webhooks está activo](/tatu/es/install/#activa-los-webhooks). Si actualizaste desde la 0.17.2 o anterior, ejecuta `tatu task caddy:sync` una vez como root.
