---
title: MCP para agentes de código
description: Busca en la documentación pública o conéctate en privado a tu servidor para inspeccionar despliegues y ejecutar jobs.
---

## Busca en la documentación pública

El servidor **tatu-docs** busca en estas guías. No necesita token ni túnel. Sus tres herramientas son `list_pages`, `search` y `fetch`. No tiene acceso a tu servidor, logs ni apps. Mantén los tokens privados del panel y los datos sensibles fuera de las consultas públicas. El índice del MCP está en inglés.

**Codex**

```sh
codex mcp add tatu-docs --url https://tatu-docs-mcp.candidosg.workers.dev/api/mcp
```

**Claude Code**

```sh
claude mcp add --transport http tatu-docs https://tatu-docs-mcp.candidosg.workers.dev/api/mcp
```

**Cursor**: combina esta entrada con tu configuración MCP en `.cursor/mcp.json`.

```json
{
  "mcpServers": {
    "tatu-docs": { "url": "https://tatu-docs-mcp.candidosg.workers.dev/api/mcp" }
  }
}
```

Prueba a pedir “Busca rollback en la documentación de Tatu y trae la sección sobre despliegues fallidos.” También puedes usar el [índice en Markdown](/tatu/llms.txt) o la [documentación completa](/tatu/llms-full.txt) sin MCP.

## Gestiona tu propio servidor

Tatu sirve el Model Context Protocol por HTTP streamable en `/mcp`. Usa un cliente que se ejecute en el equipo donde abriste el [túnel SSH](/tatu/es/install/#abre-el-panel).

### Conecta un cliente

1. Inicia sesión y abre **Cuenta → MCP**.
2. Copia la configuración lista en los ajustes MCP privados de tu cliente. El ejemplo de abajo muestra el formato con un placeholder.
3. Recarga el cliente y pídele que liste las apps. Comprueba que los nombres coinciden con el panel.

```json
{
  "mcpServers": {
    "tatu": {
      "type": "http",
      "url": "http://localhost:5150/mcp",
      "headers": { "Authorization": "Bearer YOUR_TOKEN" }
    }
  }
}
```

Mantén la configuración copiada fuera del control de versiones. Este token permite despliegues y ejecuciones manuales de jobs. Reemplazar el token en **Cuenta** invalida el anterior en todos los clientes. Actualiza cada cliente después.

### Herramientas del panel

| Herramienta | Entrada | Resultado |
|---|---|---|
| `list_apps` | Ninguna | Apps y sus últimos despliegues |
| `app_status` | `slug` | Estado de los servicios y hasta diez despliegues recientes |
| `deployment_log` | `id` del despliegue | Final del log de build y despliegue |
| `container_logs` | `slug`, `tail` opcional | Salida reciente por servicio, 200 líneas por defecto |
| `list_cron_jobs` | `slug` | Jobs programados y ejecuciones recientes |
| `deploy` | `slug` | Inicia un despliegue |
| `run_cron_job` | `id` del job | Inicia una ejecución y espera hasta 30 segundos su resultado |

Prueba a pedir “¿Qué commit se está ejecutando en hello? Resume el log del despliegue más reciente sin hacer cambios.” Si una ejecución de cron sigue en curso, revisa `list_cron_jobs` antes de iniciar otra.

Ante fallos de conexión, abre el panel en el mismo host y puerto desde la máquina del cliente. Ante un `401`, reemplaza el token guardado en el cliente por el actual de Cuenta.
