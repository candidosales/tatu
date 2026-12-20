---
title: Apps e deploys
description: Configure o Compose ou um Dockerfile, passe variáveis aos serviços, investigue falhas e entenda o rollback.
---

Comece pelo [seu primeiro deploy](/tatu/pt-br/quickstart/) ou [conecte um repositório existente](/tatu/pt-br/git/). Os templates de banco de dados têm uma [configuração separada](/tatu/pt-br/databases/).

## Compose

Coloque um entre `compose.yaml`, `compose.yml`, `docker-compose.yaml` ou `docker-compose.yml` na raiz do repositório. O Compose tem prioridade sobre um Dockerfile sozinho. O Tatu roda o projeto com o slug do app.

Este exemplo gera um serviço a partir do Dockerfile do seu repositório. O app precisa escutar em `0.0.0.0:3000` dentro do container e servir `/health`. O health check supõe que a imagem tem `wget`.

```yaml
services:
  web:
    build: .
    restart: unless-stopped
    ports: ["127.0.0.1:8080:3000"]
    environment:
      PORT: "3000"
      DATABASE_URL: ${DATABASE_URL:?Set DATABASE_URL in Variables}
    healthcheck:
      test: ["CMD", "wget", "-q", "-O", "-", "http://127.0.0.1:3000/health"]
      interval: 5s
      timeout: 3s
      retries: 8
```

Use **8080** em [Domínio](/tatu/pt-br/domains/). Mantenha workers e outros serviços internos na rede do Compose, sem publicar portas extras. Cada serviço tem o próprio status no cabeçalho do app.

![Status dos serviços web, worker, db e de uma migração encerrada](../../../../../docs/services.webp)

## Só Dockerfile

Com apenas um `Dockerfile` na raiz, o Tatu gera um único serviço chamado `app` com `restart: unless-stopped` e o arquivo de ambiente do app. Por exemplo, um repositório com um `index.html` pode usar este servidor mínimo de demonstração.

```dockerfile
FROM python:3-alpine
WORKDIR /site
COPY index.html .
CMD ["sh", "-c", "exec python -m http.server ${PORT:-8080} --bind 0.0.0.0"]
```

Defina um domínio e uma porta e **faça o deploy de novo**. Só quando há uma porta configurada o Tatu define `PORT` e mapeia a mesma porta no host e no container. Um serviço com porta interna fixa diferente da porta do host precisa do Compose. Use um servidor web de produção para um site real.

## Variáveis

Salve um `NOME=valor` por linha em **Variáveis**. O Tatu guarda o arquivo fora do checkout, em `/srv/tatu/env/<slug>.env`, com modo `0600`. As mudanças valem a partir do **próximo deploy**.

![Aba Variáveis com valores mascarados](../../../../../docs/variables.webp)

No Compose, `${DATABASE_URL}` lê um valor desse arquivo. Atribua-o em `environment` para passá-lo a um serviço. Apps só com Dockerfile recebem o arquivo como variáveis de ambiente em tempo de execução. Nenhuma das duas formas copia o arquivo para a imagem. Mantenha segredos fora dos build arguments do Dockerfile e dos logs de build.

As conexões com GitHub e GitLab iniciam um deploy na hora. Se o build precisar de um valor que falta, salve-o e faça o deploy de novo.

## Deploy e verificação

Faça push na branch acompanhada ou clique em **Deploy**. Espere terminar qualquer deploy na fila ou rodando neste app antes de iniciar outro. O Tatu busca a branch, reseta o checkout para o head dela e roda o Compose com `up -d --build --remove-orphans --wait --wait-timeout 60`. Mudanças feitas direto em arquivos versionados no servidor podem ser sobrescritas. O Tatu roda um deploy por vez entre todos os apps, então dois builds nunca disputam memória.

A verificação de inicialização passa quando, em até 60 segundos, todo container está rodando e cada um com health check aparece como saudável. Um container que sai com erro, fica unhealthy ou ainda está iniciando depois de 60 segundos faz o deploy falhar. Dez segundos depois, o Tatu procura crashes e reinícios de novo. Sem health check, um processo rodando passa mesmo sem conseguir responder requisições ainda, por exemplo durante migrações. Adicione um health check que só passa quando o app atende requisições. Verifique também uma requisição real pelo domínio.

![Tela de apps com um deploy transmitindo o log do build](../../../../../docs/apps.webp)

## Rollback

Depois de um build ou verificação de inicialização com falha, o Tatu grava no log do deploy as últimas 50 linhas da saída de cada serviço que falhou. Em seguida, procura o deploy bem-sucedido mais recente com commit, reseta o checkout para ele e sobe as imagens que aquele deploy rodou. Nada é recompilado, então o rollback funciona mesmo quando a versão antiga não compila mais. Os containers restaurados passam pela mesma verificação de crash. Leia o fim do log do deploy para ver `rollback to …: ok` ou `failed`. O deploy original continua marcado como falho mesmo depois de uma recuperação bem-sucedida.

![Deploy com falha seguido de um rollback](../../../../../docs/rollback.webp)

Não há commit anterior no primeiro deploy nem em um template de banco. Um rollback reutiliza as variáveis atuais e os dados persistentes. Ele não desfaz migrações de schema nem recupera arquivos apagados. Planeje [backups](/tatu/pt-br/backups/) e migrações compatíveis com versões anteriores. Corrija ou reverta a mudança no Git antes de publicar de novo.

Depois de cada deploy bem-sucedido, o Tatu marca as imagens dele como `tatu-pin/<app>:<serviço>-<commit>` e remove as marcas de deploys anteriores. Em seguida, roda `docker image prune -f` e `docker builder prune -f --filter until=168h`. Esses comandos removem imagens sem tag e cache de build sem uso há uma semana em todo o servidor, não só os do Tatu. Um deploy feito antes do Tatu 0.16 não tem marcas, então um rollback para ele recompila o commit.

## Logs e terminal

Use o log do deploy para erros de clone, build e inicialização. Use **Logs** para a saída de um serviço rodando. Escolha o serviço antes de abrir o **Terminal**. Arquivos escritos só dentro do container podem sumir quando ele é substituído.

![Logs do container com contadores de erros e avisos](../../../../../docs/logs.webp)

![Terminal dentro do container web](../../../../../docs/terminal.webp)

## Volumes

**Volumes** lista os volumes nomeados e as pastas do servidor (bind mounts) do app, com o tamanho e os serviços que montam cada um e em qual caminho. `ro` marca uma montagem só de leitura. O Docker nomeia um volume como `<slug>_<nome>`; a aba mostra `<nome>`. Só os dados nesses caminhos sobrevivem a um redeploy.

## Cron jobs

[Agende uma requisição HTTP](/tatu/pt-br/cron/) para a porta local do app, veja os resultados recentes ou rode um job manualmente.

## Paleta de comandos

Abra com **⌘K** ou **Ctrl+K**. Encontre um app, aperte → para ver ações e ⌫ para voltar. Na página de um app, **⇧⌘D** faz deploy e **⇧⌘L** abre os logs. As ações de banco incluem **Conexão**.

![Paleta de comandos mostrando as ações do app](../../../../../docs/palette.webp)

## Remova um app

Espere os deploys ativos terminarem e [faça backup dos dados](/tatu/pt-br/backups/). Apagar um app para os containers dele e remove o site no Caddy, o checkout, as variáveis, a deploy key, os logs e os registros. Volumes nomeados ficam, a menos que você escolha apagar os volumes. Volumes externos ficam de qualquer jeito. Anote os nomes dos volumes listados em **Volumes** e as configurações de conexão antes de apagar o app. Remova os webhooks manuais e registros DNS de que não precisa mais.
