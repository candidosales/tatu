---
title: MCP for coding agents
description: Search public documentation or connect privately to your server to inspect deployments and run jobs.
---

## Search the public documentation

The **tatu-docs** server searches these guides. It needs no token or tunnel. Its three tools are `list_pages`, `search` and `fetch`. It has no access to your server, logs or apps. Keep private panel tokens and sensitive data out of public queries.

**Codex**

```sh
codex mcp add tatu-docs --url https://tatu-docs-mcp.candidosg.workers.dev/api/mcp
```

**Claude Code**

```sh
claude mcp add --transport http tatu-docs https://tatu-docs-mcp.candidosg.workers.dev/api/mcp
```

**Cursor** — merge this entry into your MCP configuration in `.cursor/mcp.json`.

```json
{
  "mcpServers": {
    "tatu-docs": { "url": "https://tatu-docs-mcp.candidosg.workers.dev/api/mcp" }
  }
}
```

Try asking “Search the Tatu docs for rollback and fetch the section about failed deployments.” You can also use the [Markdown index](/tatu/llms.txt) or [complete documentation](/tatu/llms-full.txt) without MCP.

## Manage your own server

Tatu serves the Model Context Protocol over streamable HTTP at `/mcp`. Use a client running on the computer where you opened the [SSH tunnel](/tatu/install/#open-the-panel).

### Connect a client

1. Sign in and open **Account → MCP**.
2. Copy the ready-made configuration into your client's private MCP settings. The example below shows the format with a placeholder.
3. Reload the client and ask it to list the apps. Check that the names match the panel.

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

Keep the copied configuration out of source control. This token allows deployments and manual job runs. Replacing the token in **Account** invalidates the old one for all clients. Update each client afterward.

### Available panel tools

| Tool | Input | Result |
|---|---|---|
| `list_apps` | None | Apps and their latest deployments |
| `app_status` | `slug` | Service states and up to ten recent deployments |
| `deployment_log` | Deployment `id` | Tail of the build and deployment log |
| `container_logs` | `slug`, optional `tail` | Recent output per service, default 200 lines |
| `list_cron_jobs` | `slug` | Scheduled jobs and recent runs |
| `deploy` | `slug` | Starts a deployment |
| `run_cron_job` | Job `id` | Starts a run and waits up to 30 seconds for its result |

Try asking “Which commit is running for hello? Summarize the most recent deployment log without making changes.” If a cron run is still in progress, check `list_cron_jobs` before starting another one.

For connection failures, open the panel at the same host and port from the client machine. For `401`, replace the client's saved token with the current one from Account.
