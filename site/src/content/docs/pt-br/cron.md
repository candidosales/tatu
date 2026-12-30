---
title: Cron jobs
description: Agende uma requisição GET em um fuso horário, rode manualmente e diagnostique jobs com falha.
---

Um job chama um caminho na porta HTTP local do app. Defina essa porta antes em [Domínio](/tatu/pt-br/domains/). O Tatu envia uma requisição GET para `http://127.0.0.1:<port><path>`. O job roda no seu app web.

## Agende uma verificação

1. Abra **Cron** no app. Digite um caminho que o app já serve, como `/health`.
2. Digite um agendamento de cinco campos e um fuso horário como `UTC` ou `America/Sao_Paulo`. Confira as próximas execuções antes de ligar o job.
3. Salve e escolha **Rodar agora**. Abra o resultado mais recente e confirme que o status HTTP e a resposta são os esperados.

![Editor de cron com agendamento, fuso, próximas execuções e respostas](../../../../../docs/cron.webp)

| Agendamento | No fuso escolhido |
|---|---|
| `*/15 * * * *` | Nos minutos 0, 15, 30 e 45 |
| `0 * * * *` | Toda hora cheia |
| `0 2 * * *` | Todo dia às 02:00 |
| `0 9 * * 1` | Às segundas, às 09:00 |

O Tatu confere a hora local a cada minuto. Nas mudanças de horário de verão, um minuto local pode ser pulado ou acontecer duas vezes. Escolha UTC para um agendamento fixo.

:::caution[Execuções perdidas são puladas]
Se o Tatu estiver fora do ar no minuto agendado, aquela execução nunca acontece. Um job diário das 07:00 espera até as 07:00 do dia seguinte, a menos que você escolha **Rodar agora**. Para um job que não pode falhar, faça-o avisar um serviço como o [Healthchecks.io](https://healthchecks.io) quando terminar, que alerta você se o aviso não chegar, e [vigie o Tatu de fora](/tatu/pt-br/alerts/#vigie-o-tatu-de-fora).
:::

Uma nova execução pode começar enquanto a anterior ainda roda, então faça jobs que possam se repetir ou evite sobreposição no app.

## Leia o resultado

Uma resposta final 2xx conta como sucesso. Outros status, falhas de conexão e requisições que passam de dez minutos falham. O Tatu guarda as últimas 50 execuções de cada job, com a duração e os primeiros 2.048 bytes da resposta. Evite devolver dados sensíveis. Um caminho servido pelo app público também pode ser chamado pelo domínio dele.

O [alerta de cron](/tatu/pt-br/alerts/) acompanha a última execução de um job ligado. Depois de corrigir, use **Rodar agora** ou o [MCP](/tatu/pt-br/mcp/) para confirmar a recuperação.
