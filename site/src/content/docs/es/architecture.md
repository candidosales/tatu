---
title: Arquitectura
description: Sigue una petición desde el panel privado o un webhook público hasta un despliegue y mira dónde guarda Tatu el estado.
---

Tatu está pensado para una persona que opera un servidor. Un proceso Loco sirve el panel React y la API JSON, ejecuta los jobs de despliegue, programa peticiones HTTP y comprueba las alertas. Las apps y las plantillas de bases de datos se ejecutan con Docker Compose.

![Los proveedores Git llegan a Tatu a través de Caddy, mientras el operador y los agentes de código usan un túnel SSH](../../../../../docs/architecture-light.webp)

## Cómo llegan las peticiones a Tatu

- **Operador**: SSH reenvía el puerto loopback del panel a tu equipo. El inicio de sesión usa una cookie de sesión y TOTP obligatorio. Los [clientes MCP](/tatu/es/mcp/) usan un bearer token en el mismo listener privado.
- **Proveedor Git**: Caddy reenvía `/hooks/*` en el hostname de webhooks. La [GitHub App o el hook por app](/tatu/es/git/) comprueba el evento y la rama seguida antes de programar el trabajo.
- **Visitante de la app**: Caddy hace de proxy de cada hostname configurado hacia el puerto local de la app. La app atiende la petición directamente.

## Qué cambia un despliegue

El worker usa una deploy key, un token de instalación de la GitHub App o un token OAuth de GitLab para obtener la rama configurada. Para una base de datos lee una plantilla incluida. Tatu ejecuta Compose, busca caídas y puede [intentar un rollback](/tatu/es/apps/#rollback) cuando existe un commit anterior correcto.

Guardar un dominio reconstruye todos los sitios de Caddy a partir de la tabla de apps. Tatu pide a Caddy que recargue la configuración candidata antes de reemplazar el archivo en uso. El [helper root](/tatu/es/server/) se encarga de un conjunto limitado de tareas de administración del host.

## Estructura de archivos por defecto

```text
/srv/tatu/
├── apps/          Git checkouts and generated Compose files
├── bin/           Tatu binary and root helper
├── config/        Production configuration
├── env/           Per-app variables
├── keys/          Per-app SSH deploy keys
├── logs/          One file per deployment ID
├── web/           Built panel
├── .ssh/          Known Git hosts
├── Caddyfile      Generated routes
├── tatu.env       Service settings
└── tatu.sqlite    Panel state and integration settings
```

[Configuración](/tatu/es/configuration/) indica cómo cambiar estas rutas. Los volúmenes Docker con nombre están aparte. Un [backup](/tatu/es/backups/) completo cubre ambos.

## Mientras las apps se ejecutan

Los [jobs HTTP](/tatu/es/cron/) y las [alertas](/tatu/es/alerts/) se ejecutan dentro de Tatu. Los contenedores existentes siguen sirviendo mientras el panel está detenido, pero la programación, el procesamiento de despliegues y la monitorización se pausan. Planifica backups independientes y una [comprobación externa de disponibilidad](/tatu/es/alerts/#vigila-tatu-desde-fuera). Tatu no ofrece roles de equipo ni orquestación de clústeres.
