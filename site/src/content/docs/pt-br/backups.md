---
title: Backup e restauração
description: Proteja o estado do painel, os bancos dos apps e os arquivos enviados e teste uma recuperação em outro host.
---

O Tatu não agenda backups. Decida quantos dados você pode perder, agende cópias de acordo e mantenha cópias criptografadas fora do servidor. Um rollback do Git só recupera código.

## Liste o que você precisa

| Dados | Onde procurar |
|---|---|
| Usuários do painel, apps, integrações, histórico de deploys e definições de cron | `/srv/tatu/tatu.sqlite` |
| Configurações do serviço, variáveis dos apps e chaves | `/srv/tatu/tatu.env`, `env/`, `keys/` e `.ssh/` |
| Checkouts, arquivos Compose gerados e logs | `/srv/tatu/apps/` e `/srv/tatu/logs/` |
| Conteúdo dos bancos e arquivos enviados | Volumes Docker, bind mounts e qualquer armazenamento externo que o app use |
| Release e ajustes locais | Versão da release instalada, caminhos personalizados e configuração do systemd |

Os caminhos acima supõem a [configuração padrão](/tatu/pt-br/configuration/). O banco do painel contém configurações sensíveis de integrações. Trate o arquivo inteiro como privado.

## Copie o estado do painel

Para uma cópia offline simples, espere os deploys e jobs terminarem. Pause pushes e outras mudanças. O exemplo abaixo roda como root, em Bash, num servidor com o Tatu rodando. Ele para o painel por um instante, então entregas de webhook e jobs agendados podem ser perdidos. Os containers dos apps continuam rodando de forma independente.

```bash
(
  set -eu
  umask 077
  archive="/root/tatu-$(date -u +%Y%m%dT%H%M%SZ).tar.gz"
  systemctl stop tatu
  trap 'systemctl start tatu' EXIT
  tar -C /srv -czf "$archive" tatu
  tar -tzf "$archive" >/dev/null
  printf 'Panel archive: %s\n' "$archive"
)
systemctl is-active tatu
```

Exija as duas coisas: um arquivo gerado com sucesso e o serviço ativo. Copie o arquivo para fora do host de forma segura. Se os checkouts contêm dados vivos da aplicação, pare as escritas ali separadamente. Este arquivo **não** inclui os volumes nomeados do Docker.

## Copie os dados dos apps

Use o método de backup do próprio engine para bancos rodando. Anote a versão do engine, os nomes dos roles e o nome do banco junto de cada backup. Guarde as variáveis do app correspondentes. Use o mesmo ponto no tempo para uploads e registros do banco relacionados.

| Engine | Método de backup e recuperação |
|---|---|
| [Postgres](https://www.postgresql.org/docs/17/backup-dump.html) | Faça o dump com `pg_dump`. Restaure um arquivo custom com `pg_restore` ou um dump SQL com `psql`. Trate os roles à parte. |
| [MySQL](https://dev.mysql.com/doc/refman/8.4/en/backup-and-recovery.html) / [MariaDB](https://mariadb.com/docs/server/server-usage/backup-and-restore) | Use a ferramenta de dump do engine correspondente e importe num banco vazio compatível. Inclua routines e events se usar. |
| [MongoDB](https://www.mongodb.com/docs/database-tools/mongodump/) | Combine `mongodump` com `mongorestore`. Planeje um snapshot consistente se as escritas continuarem. |
| [Redis](https://redis.io/docs/latest/operate/oss_and_stack/management/persistence/) | Confira o modo de persistência ativo e preserve os arquivos de snapshot ou append-only necessários. |
| [SQLite](https://www.sqlite.org/backup.html) | Use o backup online do SQLite ou pare quem escreve antes de copiar o diretório do banco. |

Para um template Postgres chamado `shop-db`, abra o [túnel SSH](/tatu/pt-br/databases/#conecte-do-seu-computador) na porta local `15432`. No seu computador, com ferramentas cliente do PostgreSQL compatíveis, use o usuário e o banco reais mostrados em **Conexão**. Digite a senha quando pedir.

```sh
pg_dump -h 127.0.0.1 -p 15432 -U shop_db -W -Fc -f shop.dump shop_db
pg_restore --list shop.dump
```

Teste num banco **separado e vazio**. Aqui, um segundo túnel na porta `15433` chega ao servidor de recuperação. O exemplo restaura os objetos com o usuário de recuperação, sem as permissões de produção.

```sh
pg_restore --exit-on-error --no-owner --no-privileges -h 127.0.0.1 -p 15433 -U recovery -W -d recovery shop.dump
```

Verifique as contagens de linhas e uma consulta representativa da aplicação. Só listar o arquivo não prova que os dados podem ser usados.

## Ensaie uma restauração completa

1. Prepare um host isolado com a mesma release do Tatu, Docker e Caddy. Impeça que notificações reais, eventos de push e trabalhos agendados cheguem à produção. Pare o serviço do Tatu recém-instalado antes de substituir o estado.
2. Extraia o arquivo do painel num diretório separado. Inspecione os caminhos. Restaure os arquivos SQLite, configurações, variáveis, chaves, known hosts e arquivos dos apps nos locais configurados. Preserve os modos restritivos e ajuste o dono para a conta `tatu` do novo host. Use os binários e as units de serviço instalados para essa release.
3. Restaure volumes e bind mounts antes de iniciar quem os usa. Confira os nomes dos projetos Compose e os caminhos montados. Inicie primeiro os bancos e verifique o conteúdo antes de publicar os apps dependentes.
4. Inicie o Tatu com os agendamentos isolados. Confira o login, as configurações dos apps, os deploys e uma leitura e escrita de teste. Confirme o head da branch pretendido antes de publicar, já que o Tatu busca a branch de novo.
5. Numa substituição real, desligue os escritores antigos antes de trocar o tráfego. Reaplique os domínios com `tatu task caddy:sync` quando as portas estiverem livres. Verifique webhooks, alertas e jobs. Anote o tempo total de recuperação e qualquer passo que faltou.
