---
title: Backup e restauração
description: Proteja o estado do painel, os bancos dos apps e os arquivos enviados e teste uma recuperação em outro host.
---

O Tatu copia o próprio estado e todo app Postgres, MySQL, MariaDB e MongoDB para um bucket compatível com S3 toda noite. Cada cópia é criptografada no servidor antes do envio. O estado do Tatu é o banco dele, o `tatu.env`, as variáveis de cada app e as chaves SSH. Redis, arquivos enviados e outros volumes ficam de fora. [Copie-os à mão](#liste-o-que-você-precisa).

## Agende backups

1. Crie um bucket privado no Cloudflare R2, Backblaze B2 ou AWS S3 e uma chave de acesso limitada a esse bucket.
2. Abra **Servidor → Backups**. Informe endpoint, bucket, chave de acesso e chave secreta. Escolha o horário e quantas cópias de cada banco manter.
3. Clique em **Testar envio** e depois em **Salvar**.
4. Clique em **Baixe agora** e guarde `tatu-backup.key` fora do servidor, por exemplo num gerenciador de senhas.

:::caution
Sem a chave ninguém abre uma cópia, nem você. Ela fica em `/srv/tatu/keys/_backup.age`. Se o servidor se perder e você não tiver outra cópia da chave, os backups se perdem junto.
:::

| Provedor | Endpoint |
|---|---|
| Cloudflare R2 | `https://<account-id>.r2.cloudflarestorage.com` |
| Backblaze B2 | `https://s3.<region>.backblazeb2.com` |
| AWS S3 | `https://s3.<region>.amazonaws.com` |

As cópias se chamam `tatu-<id>/<app>/<hora UTC>.<ext>.age`, e `_panel/` guarda as do Tatu. O id vem da chave, então servidores com chaves diferentes podem dividir um bucket. Passado o número a manter, as mais antigas são apagadas. As cópias feitas por **Fazer backup agora** terminam em `-manual` e são contadas à parte, então nunca apagam uma cópia noturna. Um banco desligado na página fica de fora. **Fazer backup agora** roda todos os bancos de uma vez. Uma cópia com falha deixa a linha Backups da página Servidor vermelha e, com [alertas](/tatu/pt-br/alerts/) ligados, envia um alerta **Backups**. Uma cópia com menos da metade do tamanho da anterior também envia.

Se o Tatu estiver fora do ar no horário, o backup começa quando ele voltar. Um banco que leva mais de 6 horas para copiar e enviar conta como falha. A cópia é montada em `/var/tmp` antes do envio, então o disco precisa de espaço para a maior delas.

- Cada cópia de Postgres, MySQL e MariaDB guarda o banco do próprio app. Outros bancos no mesmo servidor e roles do Postgres ficam de fora. Usuários do MongoDB não são restaurados.
- Um envio com falha pode deixar partes no bucket que continuam sendo cobradas. Crie uma regra de ciclo de vida que apague uploads multipart incompletos depois de um dia.

### Testes de restauração

Depois de cada backup noturno, o Tatu baixa uma das cópias novas e a carrega, então cada banco tem a sua vez. A cópia de um app entra num banco vazio da mesma imagem, num contêiner temporário sem rede e com limite de 512 MB. A página Backups mostra a data do último teste bem-sucedido de cada banco.

Uma cópia que não carrega conta como backup com falha. O Tatu testa esse banco de novo a cada execução e não apaga nenhuma cópia antiga dele até que uma carregue. O teste é pulado quando o servidor tem menos de 1 GB de memória disponível, ou menos disco livre que o dobro do banco, ou quando o teste esgota os seus 512 MB. Um teste pulado não é uma falha e não envia alerta.

## Restaure do bucket

No servidor, como root:

```sh
tatu task backup:restore app:shop-db
tatu task backup:restore app:shop-db at:2026-12-20T030000Z
```

O primeiro comando pega a cópia mais nova e `at:` escolhe uma pelo horário. Depois que você digita `yes`, a cópia substitui o que o banco do app guarda, inclusive tabelas criadas depois dela. O MongoDB é a exceção: coleções e bancos criados depois permanecem. Abrir um banco na página Backups mostra o comando dele.

O Tatu abre a cópia inteira antes de tocar no banco, então uma chave errada ou uma cópia danificada não muda nada. O Postgres carrega a cópia ao lado do banco ativo e depois troca os dois, o que exige espaço em disco para ambos; se falhar, o ativo permanece. MySQL, MariaDB e MongoDB são substituídos no lugar. Se essa carga falhar, corrija a causa e rode o comando de novo.

`app:_panel` grava os arquivos do Tatu na pasta `/srv/tatu/<hora>/` e não mexe no painel em execução. Para usá-los:

```sh
cd /srv/tatu
systemctl stop tatu
rm -f tatu.sqlite-wal tatu.sqlite-shm
cp -a <hora>/tatu.sqlite <hora>/env <hora>/keys <hora>/.ssh .
systemctl start tatu
```

A pasta também traz o `tatu.env` antigo, com as configurações de e-mail e alertas. Copie as linhas de que precisar para `/srv/tatu/tatu.env` antes de iniciar. A pasta contém segredos, então apague-a quando terminar.

## Restaure em um servidor novo

1. Instale o Tatu. Antes de abrir a página Backups, coloque a chave guardada no lugar, como root:

   ```sh
   install -d -o tatu -g tatu -m 0700 /srv/tatu/keys
   install -o tatu -g tatu -m 0600 tatu-backup.key /srv/tatu/keys/_backup.age
   ```

2. Informe o mesmo bucket em **Servidor → Backups** e salve.
3. Restaure `app:_panel` e copie os arquivos dele como mostrado acima. Isso traz de volta os usuários, apps, variáveis, integrações e configurações antigos. Entre com o usuário e a senha do servidor antigo.
4. Faça o deploy de cada app de banco, por exemplo com `tatu task deploy slug:shop-db`. Ele começa vazio, com a senha antiga. Se você tinha criado roles do Postgres ou usuários do MongoDB, crie-os de novo. Depois rode o `backup:restore` dele.
5. Faça o deploy dos outros apps.

Dois servidores com a mesma chave gravam na mesma pasta e apagam as cópias antigas um do outro. Antes de restaurar, desligue os backups no servidor antigo se ele ainda estiver rodando. Num servidor de ensaio, use uma chave de acesso que só leia o bucket.

## Abra uma cópia sem o Tatu

Em qualquer computador com o [age](https://age-encryption.org) e a chave baixada:

```sh
age -d -i tatu-backup.key -o shop.dump 2026-12-20T030000Z.dump.age
```

| Cópia | Restaure com |
|---|---|
| `.dump` (Postgres) | `pg_restore --clean --if-exists --no-owner -d <db> shop.dump` |
| `.sql.gz` (MySQL / MariaDB) | `gunzip -c shop.sql.gz | mysql <db>` ou `gunzip -c shop.sql.gz | mariadb <db>` |
| `.archive` (MongoDB) | `mongorestore --archive=shop.archive --gzip --drop --nsExclude 'admin.system.*'` |
| `.tar.gz` (Tatu) | `tar -xzf`, e copie os arquivos para `/srv/tatu` com o Tatu parado |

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
