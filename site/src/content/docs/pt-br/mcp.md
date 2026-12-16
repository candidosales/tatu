---
title: MCP para agentes de código
description: Pesquise a documentação pública ou conecte-se em privado ao seu servidor para inspecionar deploys e rodar jobs.
---

## Pesquise a documentação pública

O servidor **tatu-docs** pesquisa estes guias. Ele não precisa de token nem de túnel. As três ferramentas dele são `list_pages`, `search` e `fetch`. Ele não tem acesso ao seu servidor, logs ou apps. Mantenha tokens privados do painel e dados sensíveis fora das consultas públicas. O índice do MCP está em inglês.

**Codex**

```sh
codex mcp add tatu-docs --url https://tatu-docs-mcp.candidosg.workers.dev/api/mcp
```

**Claude Code**

```sh
claude mcp add --transport http tatu-docs https://tatu-docs-mcp.candidosg.workers.dev/api/mcp
```

**Cursor**: junte esta entrada à sua configuração MCP em `.cursor/mcp.json`.

```json
{
  "mcpServers": {
    "tatu-docs": { "url": "https://tatu-docs-mcp.candidosg.workers.dev/api/mcp" }
  }
}
```

Experimente pedir “Pesquise rollback na documentação do Tatu e traga a seção sobre deploys com falha.” Você também pode usar o [índice em Markdown](/tatu/llms.txt) ou a [documentação completa](/tatu/llms-full.txt) sem MCP.

## Gerencie seu próprio servidor

O Tatu serve o Model Context Protocol por HTTP streamable em `/mcp`. Use um cliente rodando no computador onde você abriu o [túnel SSH](/tatu/pt-br/install/#abra-o-painel).

### Conecte um cliente

1. Entre e abra **Conta → MCP**.
2. Copie a configuração pronta para as configurações MCP privadas do seu cliente. O exemplo abaixo mostra o formato com um placeholder.
3. Recarregue o cliente e peça para ele listar os apps. Confira se os nomes batem com o painel.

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

Mantenha a configuração copiada fora do controle de versão. Este token permite deploys e execuções manuais de jobs. Trocar o token em **Conta** invalida o antigo em todos os clientes. Atualize cada cliente depois.

### Ferramentas do painel

| Ferramenta | Entrada | Resultado |
|---|---|---|
| `list_apps` | Nenhuma | Apps e seus últimos deploys |
| `app_status` | `slug` | Status dos serviços e até dez deploys recentes |
| `deployment_log` | `id` do deploy | Final do log de build e deploy |
| `container_logs` | `slug`, `tail` opcional | Saída recente por serviço, 200 linhas por padrão |
| `list_cron_jobs` | `slug` | Jobs agendados e execuções recentes |
| `deploy` | `slug` | Inicia um deploy |
| `run_cron_job` | `id` do job | Inicia uma execução e espera até 30 segundos pelo resultado |

Experimente pedir “Qual commit está rodando no hello? Resuma o log do deploy mais recente sem fazer mudanças.” Se uma execução de cron ainda estiver em andamento, confira `list_cron_jobs` antes de iniciar outra.

Em falhas de conexão, abra o painel no mesmo host e porta a partir da máquina do cliente. Em caso de `401`, troque o token salvo no cliente pelo token atual da Conta.
