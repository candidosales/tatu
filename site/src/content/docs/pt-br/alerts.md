---
title: Alertas
description: Configure o envio por email, Slack ou webhook assinado e entenda as oito regras de alerta.
---

Abra **Servidor → Alertas** (`/server/alerts`). Escolha um ou mais canais. Sem nenhum canal configurado, o Tatu não envia nada.

## Configure e teste o envio

| Canal | O que preencher |
|---|---|
| Resend | Destinatário, remetente em um domínio verificado e uma API key do Resend |
| Cloudflare | Destinatário, remetente verificado, account ID e API token com permissão de envio de email |
| Slack | A URL do incoming webhook do canal de destino |
| Webhook | Um endpoint HTTPS que aceite [JSON assinado](/tatu/pt-br/configuration/#payload-do-webhook) |

Salve e escolha **Enviar teste**. Confira cada destino. O teste informa quais canais falharam. Ao adicionar ou trocar uma URL de webhook, copie na hora o segredo de assinatura da resposta do salvamento. Salvar a mesma URL mantém o segredo atual.

![Página de alertas com controles de email, Slack, webhook e regras](../../../../../docs/alerts.webp)

As configurações do painel valem sem reiniciar e substituem os [padrões do ambiente](/tatu/pt-br/configuration/#alertas). Use um destino em que os destinatários possam ver trechos de log e respostas de cron. Os links para o painel usam `HOST` e normalmente exigem o túnel SSH.

## Quando o Tatu envia uma notificação

| Regra | Gatilho |
|---|---|
| Apps | Um container cai ou reinicia, ou um app tem containers mas nenhum rodando |
| Deploy | Cada deploy com falha, inclusive uma falha seguida de rollback bem-sucedido |
| Disco | Pelo menos 95% usado no sistema de arquivos do diretório de trabalho do Tatu. A página do servidor avisa a partir de 80%. |
| CPU | No limite configurado ou acima por cinco verificações seguidas |
| Memória | No limite configurado ou acima por cinco verificações seguidas |
| Serviços | O Docker falha na verificação de versão ou a porta de administração local do Caddy não responde |
| Portas | Um container Docker publica uma porta em todas as interfaces |
| Cron | A execução mais recente de um job ligado falhou |
| Backups | O [backup](/tatu/pt-br/backups/) mais recente de um banco falhou |

Por padrão, as verificações rodam a cada 60 segundos e os dois limites de recursos são 90%. Nas condições monitoradas, o Tatu envia `down` quando o problema aparece e `resolved` quando some. Um reinício limpa o histórico de notificações na memória, então um incidente em andamento pode gerar outra mensagem.

Falhas de deploy enviam `deploy_failed` uma a uma. Um deploy bem-sucedido depois não envia o `resolved` correspondente. Use o histórico de deploys para confirmar a recuperação.

![Email de alerta com o app afetado e logs recentes](../../../../../docs/alert-mail.webp)

Se um canal falhar, corrija as configurações e envie outro teste. O loop de monitoramento não tenta reenviar a cada verificação enquanto a mesma condição continua.

## Vigie o Tatu de fora

Os alertas rodam dentro do Tatu, então param quando o Tatu ou o servidor para. Aponte um monitor de uptime em outra máquina ou serviço para o seu hostname de webhooks:

```text
https://hooks.example.com/health
```

Ele responde 200 enquanto o Tatu e o banco dele funcionam. Quando o Tatu cai, o Caddy responde 502 mesmo que seus apps continuem no ar. Quando o servidor cai, nada responde. O endereço funciona depois que o [site de webhooks está ativo](/tatu/pt-br/install/#ative-os-webhooks). Se você atualizou da 0.17.2 ou anterior, rode `tatu task caddy:sync` uma vez como root.
