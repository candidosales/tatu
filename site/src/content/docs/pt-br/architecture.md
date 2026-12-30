---
title: Arquitetura
description: Acompanhe uma requisição do painel privado ou de um webhook público até um deploy e veja onde o Tatu guarda o estado.
---

O Tatu foi feito para uma pessoa operando um servidor. Um processo Loco serve o painel React e a API JSON, roda os jobs de deploy, agenda requisições HTTP e verifica os alertas. Apps e templates de banco rodam sob o Docker Compose.

![Provedores Git chegam ao Tatu pelo Caddy, enquanto o operador e os agentes de código usam um túnel SSH](../../../../../docs/architecture-light.webp)

## Como as requisições chegam ao Tatu

- **Operador**: o SSH encaminha a porta loopback do painel para o seu computador. O login usa um cookie de sessão e TOTP obrigatório. Os [clientes MCP](/tatu/pt-br/mcp/) usam um bearer token no mesmo listener privado.
- **Provedor Git**: o Caddy encaminha `/hooks/*` no hostname de webhooks. O [GitHub App ou o hook por app](/tatu/pt-br/git/) confere o evento e a branch acompanhada antes de agendar o trabalho.
- **Visitante do app**: o Caddy faz proxy de cada hostname configurado para a porta local do app. O app atende a requisição diretamente.

## O que um deploy muda

O worker usa uma deploy key, um token de instalação do GitHub App ou um token OAuth do GitLab para buscar a branch configurada. Para um banco, ele lê um template embutido. O Tatu roda o Compose, procura crashes e pode [tentar um rollback](/tatu/pt-br/apps/#rollback) quando existe um commit anterior bem-sucedido.

Salvar um domínio reconstrói todos os sites do Caddy a partir da tabela de apps. O Tatu pede ao Caddy para recarregar a configuração candidata antes de substituir o arquivo em uso. O [helper root](/tatu/pt-br/server/) cuida de um conjunto limitado de tarefas de administração do host.

## Estrutura padrão de arquivos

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

A [Configuração](/tatu/pt-br/configuration/) lista como trocar esses caminhos. Os volumes Docker nomeados ficam à parte. Um [backup](/tatu/pt-br/backups/) completo cobre os dois.

## Enquanto os apps rodam

Os [jobs HTTP](/tatu/pt-br/cron/) e os [alertas](/tatu/pt-br/alerts/) rodam dentro do Tatu. Os containers existentes continuam atendendo enquanto o painel está parado, mas o agendamento, o processamento de deploys e o monitoramento ficam em pausa. Planeje backups independentes e uma [verificação externa de uptime](/tatu/pt-br/alerts/#vigie-o-tatu-de-fora). O Tatu não oferece papéis de equipe nem orquestração de cluster.
