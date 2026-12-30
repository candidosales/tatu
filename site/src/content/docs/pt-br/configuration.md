---
title: Configuração
description: Variáveis de ambiente no tatu.env e o payload do webhook de alertas.
---

## Aplique as configurações

Edite `/srv/tatu/tatu.env` como root. Mantenha o modo `0600`. O systemd e o wrapper da CLI leem esse arquivo, então use atribuições simples `NOME=valor` e coloque entre aspas os valores com espaços. Preserve o session secret gerado. Veja o [template do instalador](https://github.com/candidosales/tatu/blob/main/deploy/tatu.env.example) para o arquivo inicial.

Depois de mudar o arquivo, rode `systemctl restart tatu` e confira `systemctl is-active tatu`. A próxima chamada da CLI lê os novos valores na hora. Para mudanças no Caddy, rode também [`tatu task caddy:sync`](/tatu/pt-br/cli/#gere-o-caddyfile-de-novo) quando as portas estiverem livres. Se o hostname dos hooks mudar, atualize o DNS e os destinos de webhook no seu provedor Git.

Use [Variáveis](/tatu/pt-br/apps/#variáveis) para um app específico. Mantenha as configurações do painel fora dos repositórios dos apps.

## Referência do ambiente

| Variável | Padrão | Descrição |
| :--- | :--- | :--- |
| `TATU_HOOKS_SITE` | obrigatória | Hostname público em que o Caddy serve `/hooks/*` e `/health` |
| `TATU_CADDY_GLOBAL` | `""` | Opções globais do Caddy, normalmente `email you@example.com` |
| `TATU_SESSION_SECRET` | gerado | Assina os cookies de sessão; pelo menos 32 bytes aleatórios |
| `HOST` | obrigatória | URL do painel, `http://127.0.0.1:5150` |
| `DATABASE_URL` | obrigatória | Arquivo SQLite, `sqlite:///srv/tatu/tatu.sqlite?mode=rwc` |
| `PORT` | `5150` | Porta do painel |
| `BINDING` | `127.0.0.1` | Endereço do painel; mantenha local |
| `TATU_WEB_DIR` | `frontend/dist` | Frontend compilado. O instalador define `/srv/tatu/web` |
| `TATU_APPS_DIR` | `/srv/tatu/apps` | Um checkout por app |
| `TATU_LOGS_DIR` | `/srv/tatu/logs` | Logs de deploy |
| `TATU_ENV_DIR` | `/srv/tatu/env` | Arquivos `.env` de cada app |
| `TATU_KEYS_DIR` | `/srv/tatu/keys` | Deploy keys de cada app |
| `TATU_CADDYFILE` | `/srv/tatu/Caddyfile` | Caddyfile que o Tatu escreve |
| `TATU_ROOT_SOCKET` | `/run/tatu-root.sock` | Socket do helper root |
| `TATU_GITHUB_API` | `https://api.github.com` | Base da API do GitHub, normalmente sem mudança |
| `TATU_GITHUB_WEB` | `https://github.com` | Base das URLs de instalação e clone do GitHub |
| `TATU_MAIL_API` | Padrão do provedor | Troca o endpoint para testes |
| `LOG_LEVEL` | `info` | Nível de log do servidor |
| `TATU_ALERT_TO` | `""` | Email que recebe os alertas |
| `TATU_ALERT_FROM` | — | Remetente, num domínio verificado no provedor |
| `TATU_MAIL_PROVIDER` | `resend` | `resend` ou `cloudflare` |
| `TATU_MAIL_KEY` | — | API key do Resend ou API token da Cloudflare com permissão de envio de email |
| `TATU_CF_ACCOUNT` | — | Account id da Cloudflare, com `cloudflare` |
| `TATU_SLACK_URL` | `""` | URL do incoming webhook do Slack |
| `TATU_WEBHOOK_URL` | `""` | URL que recebe cada alerta como JSON assinado |
| `TATU_WEBHOOK_SECRET` | — | Segredo de assinatura, com `TATU_WEBHOOK_URL` |
| `TATU_ALERT_CPU` / `TATU_ALERT_MEM` | `90` | Percentual que, mantido por 5 verificações, envia um alerta |
| `TATU_ALERT_EVERY` | `60` | Segundos entre verificações |

## Banco do painel

Estas configurações avançadas afetam o banco do próprio painel. As credenciais dos bancos dos apps ficam na aba Variáveis de cada app. Deixe as configurações do pool nos padrões de produção, a menos que você tenha medido um motivo para mudar.

| Variável | Padrão | Função |
|---|---|---|
| `DB_AUTO_MIGRATE` | `true` | Aplica migrações pendentes ao iniciar. [Faça backup](/tatu/pt-br/backups/) antes de atualizar. |
| `DB_LOGGING` | `false` | Registra as consultas SQL no log |
| `DB_CONNECT_TIMEOUT` | `500` | Timeout para obter uma conexão |
| `DB_IDLE_TIMEOUT` | `500` | Timeout de conexão ociosa |
| `DB_MIN_CONNECTIONS` | `1` | Tamanho mínimo do pool |
| `DB_MAX_CONNECTIONS` | `10` | Tamanho máximo do pool |

## Alertas

Até você salvar as configurações no painel, o Tatu lê os canais e limites do ambiente. Depois disso, os valores salvos no SQLite têm prioridade, inclusive canais vazios. Mude-os em **Servidor → Alertas**. `TATU_ALERT_EVERY` continua controlando o intervalo de verificação. Use um número positivo de segundos. Veja [regras de alerta e testes de envio](/tatu/pt-br/alerts/).

## Payload do webhook

O Tatu envia um `POST` com `Content-Type: application/json`. O header `X-Tatu-Event` é igual ao `event` do corpo. Responda com 2xx em até 15 segundos. Este é um exemplo de alerta de app.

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

`event` é `down`, `resolved`, `deploy_failed` ou `test`. Um alerta e o `resolved` dele compartilham a `key`. `X-Tatu-Signature: sha256=<hex>` é o HMAC-SHA256 do corpo bruto com o segredo; compare antes de confiar no corpo.

```sh
printf '%s' "$BODY" | openssl dgst -sha256 -hmac "$TATU_WEBHOOK_SECRET" | sed 's/^.* /sha256=/'
```

Adicionar ou trocar a URL do webhook no painel gera um segredo e mostra ele uma única vez. Salvar uma URL sem mudança mantém o segredo atual. Numa configuração só por ambiente, defina `TATU_WEBHOOK_URL` e `TATU_WEBHOOK_SECRET`.

Use os bytes exatos recebidos, antes de fazer parse ou reformatar o JSON. Defina `BODY` com os bytes recebidos e `TATU_WEBHOOK_SECRET` com o segredo de assinatura. O exemplo em shell imprime o header esperado para uma comparação manual. Só `down` e `resolved` formam um par. Trate `deploy_failed` e `test` separadamente. Campos como `fix` e `url` podem ser null.
