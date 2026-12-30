---
title: Cron jobs
description: Programa una petición GET en una zona horaria, ejecútala manualmente y diagnostica jobs fallidos.
---

Un job llama a una ruta en el puerto HTTP local de la app. Define antes ese puerto en [Dominio](/tatu/es/domains/). Tatu envía una petición GET a `http://127.0.0.1:<port><path>`. El job se ejecuta en tu app web.

## Programa una comprobación

1. Abre **Cron** en la app. Escribe una ruta que tu app ya sirva, como `/health`.
2. Escribe una programación de cinco campos y una zona horaria como `UTC` o `America/Mexico_City`. Revisa las próximas ejecuciones antes de activar el job.
3. Guarda y elige **Ejecutar ahora**. Abre el resultado más reciente y confirma que el estado HTTP y la respuesta son los esperados.

![Editor de cron con programación, zona horaria, próximas ejecuciones y respuestas](../../../../../docs/cron.webp)

| Programación | En la zona horaria elegida |
|---|---|
| `*/15 * * * *` | En los minutos 0, 15, 30 y 45 |
| `0 * * * *` | Cada hora en punto |
| `0 2 * * *` | Todos los días a las 02:00 |
| `0 9 * * 1` | Los lunes a las 09:00 |

Tatu revisa la hora local cada minuto. Con los cambios de horario de verano, un minuto local puede saltarse u ocurrir dos veces. Elige UTC para una programación fija.

:::caution[Las ejecuciones perdidas se saltan]
Si Tatu está caído en el minuto programado, esa ejecución nunca ocurre. Un job diario de las 07:00 espera hasta las 07:00 del día siguiente, salvo que elijas **Ejecutar ahora**. Para un job que no puede fallar, haz que avise a un servicio como [Healthchecks.io](https://healthchecks.io) al terminar, que te alerta si el aviso no llega, y [vigila Tatu desde fuera](/tatu/es/alerts/#vigila-tatu-desde-fuera).
:::

Una ejecución nueva puede empezar mientras la anterior sigue en curso, así que diseña jobs repetibles o evita el solapamiento en la app.

## Lee el resultado

Una respuesta final 2xx es un éxito. Otros estados, fallos de conexión y peticiones que superan diez minutos fallan. Tatu guarda las últimas 50 ejecuciones de cada job, con la duración y los primeros 2.048 bytes de la respuesta. Evita devolver datos sensibles. Una ruta servida por la app pública también puede llamarse por su dominio.

La [alerta de cron](/tatu/es/alerts/) sigue la última ejecución de un job activado. Tras una corrección, usa **Ejecutar ahora** o [MCP](/tatu/es/mcp/) para confirmar la recuperación.
