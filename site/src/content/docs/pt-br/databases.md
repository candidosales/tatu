---
title: Bancos de dados
description: Crie um banco de dados, conecte um app pela rede do Docker e conecte um cliente desktop pelo SSH.
---

Escolha **Novo banco** na tela de apps. Escolha um engine, dê um slug único como `shop-db` e crie. O Tatu gera as credenciais, inicia um serviço `db` e guarda os dados em um volume nomeado. Espere o deploy terminar com sucesso antes de conectar.

![Seletor de banco com cinco engines, um nome e Criar](../../../../../docs/new-database.webp)

| Template | Porta interna | Formato da URL na rede tatu |
|---|---|---|
| Postgres 17 | 5432 | `postgres://USER:PASSWORD@shop-db:5432/DB` |
| MySQL 8.4 | 3306 | `mysql://USER:PASSWORD@shop-db:3306/DB` |
| MariaDB 11.4 | 3306 | `mysql://USER:PASSWORD@shop-db:3306/DB` |
| MongoDB 8 | 27017 | `mongodb://USER:PASSWORD@shop-db:27017/?authSource=admin` |
| Redis 7 | 6379 | `redis://:PASSWORD@shop-db:6379` |

## Conecte um app ao Postgres

1. Abra **Conexão** em `shop-db` e copie a URL. A cópia inclui a senha real mesmo quando a tela a mascara.
2. Abra as **Variáveis** do app que vai usar o banco. Salve `DATABASE_URL=` seguido dessa URL. Mantenha a senha fora do Git.
3. Coloque o serviço na rede externa `tatu`. Junte o trecho abaixo ao seu arquivo Compose atual. Mantenha `default` se o app também fala com os próprios serviços.
4. Faça o deploy do app. Confira os logs e abra uma página que leia do banco.

```yaml
services:
  web:
    build: .
    environment:
      DATABASE_URL: ${DATABASE_URL:?Set DATABASE_URL in Variables}
    networks: [tatu, default]
networks:
  tatu:
    external: true
```

Dentro de `web`, `localhost` aponta para o container web. Use o slug do banco e a porta interna mostrados em **Conexão**. Coloque na mesma rede os workers que precisam do banco. Para um app só com Dockerfile, adicione um arquivo Compose para declarar essa rede e manter o seu [mapeamento de porta](/tatu/pt-br/apps/#compose).

## Conecte do seu computador

Copie o comando SSH de **Conexão**, troque o login e o servidor e rode no seu computador. O template publica uma porta separada, escolhida automaticamente, no endereço loopback do servidor. Por exemplo, se o Tatu mostra a porta `49160` no servidor e a porta local `5432` está ocupada, use este túnel.

```sh
ssh -N -L 15432:127.0.0.1:49160 you@your-server
```

Aponte seu cliente para `127.0.0.1`, porta `15432`. Mantenha o nome do banco, o usuário, a senha e as opções de URL mostrados em **Conexão**. No Postgres, rode `SELECT current_database(), current_user;` para testar a conexão.

## Preserve os dados

[Faça backup e teste uma restauração](/tatu/pt-br/backups/) antes de atualizações, mudanças de credenciais ou exclusão. Trate as variáveis geradas como configurações de inicialização. Editar só a variável de senha pode deixar o banco rodando com a senha antiga. Troque as credenciais no engine, atualize os apps que dependem dele e verifique cada conexão.

Apagar o app do banco remove as variáveis salvas mesmo que você mantenha o volume. Anote antes, em lugar seguro, o nome do volume e as credenciais. Marcar a remoção de volumes pode apagar os dados para sempre.

## SQLite

O SQLite roda dentro da sua aplicação. Monte um volume nomeado no diretório que contém o arquivo. Adapte a URL ao driver do seu banco e garanta que o app consegue escrever em `/data`.

```yaml
services:
  web:
    build: .
    environment:
      DATABASE_URL: sqlite:///data/app.db
    volumes: [data:/data]
volumes:
  data:
```
