---
title: Instalação
description: Instale o Tatu no Ubuntu ou Debian, verifique os serviços e entre pelo SSH.
---

Use um servidor onde o Tatu possa gerenciar o Caddy. Se o Traefik já serve seus apps, leia [Migrar do Dokploy](/tatu/pt-br/migrate-from-dokploy/) antes de começar.

## Prepare o servidor

| Requisito | O que verificar |
|---|---|
| Sistema | Ubuntu 22.04+ ou Debian 12+ com systemd e apt. Os pacotes de release são para x86_64 (amd64). |
| Docker | Instale o Docker Engine e o plugin Compose para [Ubuntu](https://docs.docker.com/engine/install/ubuntu/) ou [Debian](https://docs.docker.com/engine/install/debian/). |
| Memória | Comece com 512 MB mais espaço para os apps rodando e o seu maior build ([medido](https://github.com/candidosales/tatu/blob/main/bench/results/2026-12-14-aarch64-min-ram.md); um build de Next.js ao lado de dois apps rodando ocupou 660 MiB, [medido](https://github.com/candidosales/tatu/blob/main/bench/results/2026-12-20-aarch64-build-ram.md)). |
| Armazenamento | Reserve 100 MB para o Tatu mais checkouts, cache de build, imagens, logs e dados persistentes. |
| Rede | Acesso SSH a partir do seu computador, normalmente TCP 22. Libere entrada TCP 80 e 443 para domínios e webhooks. Mantenha a 5150 local. |
| DNS | Aponte um hostname dedicado, como `hooks.example.com`, para o servidor. Reserve um hostname separado para cada app. |

Rode estas verificações como root no servidor. Espere `x86_64`, um servidor Docker rodando e uma ajuda do Compose que inclua `--wait-timeout`.

```sh
uname -m
docker version
docker compose version
docker compose up --help | grep -- --wait-timeout
```

O instalador precisa de downloads por HTTPS e, na primeira configuração, de SSH de saída para o GitHub para registrar a chave do host. Tenha `curl`, `openssl` e `openssh-client` disponíveis.

:::caution[Já usa o Caddy?]
O instalador substitui a configuração de inicialização do serviço por um override do systemd e reinicia o Caddy usando `/srv/tatu/Caddyfile`. Planeje antes como mover os sites existentes. Se o UFW estiver ativo, o instalador libera TCP 80 e 443.
:::

## Instale com um comando

Troque o hostname do webhook e o email de contato do certificado. Rode como root.

```sh
curl -fsSL https://github.com/candidosales/tatu/releases/latest/download/install.sh \
  | bash -s -- --domain hooks.example.com --email you@example.com
```

O script baixa o arquivo da release e confere com o arquivo SHA-256, cria um usuário de sistema `tatu` com acesso ao Docker, instala Git e Caddy se necessário e inicia os serviços. Continue em [Verifique a instalação](#verifique-a-instalação).

## Instale um pacote Debian

Como alternativa, baixe o `.deb` amd64 e o `.sha256` correspondente da [última release](https://github.com/candidosales/tatu/releases/latest). No Ubuntu 22.04, adicione antes o [repositório apt do Caddy](https://caddyserver.com/docs/install#debian-ubuntu-raspbian). Rode em um diretório que contenha só um pacote do Tatu e o checksum dele. Pare se a verificação falhar.

```sh
sha256sum -c tatu_*_amd64.deb.sha256 &&
  apt install ./tatu_*_amd64.deb &&
  /usr/lib/tatu/deploy/install.sh --domain hooks.example.com --email you@example.com
```

## Verifique a instalação

```sh
systemctl is-active tatu caddy tatu-root.socket
curl -fsS -o /dev/null http://127.0.0.1:5150/
```

Espere três linhas `active` e uma requisição bem-sucedida. Se a inicialização falhar, veja [Solução de problemas](/tatu/pt-br/troubleshooting/).

## Crie seu usuário

No Bash do servidor, troque o email e o nome e digite uma senha única no prompt. Use pelo menos dois caracteres no nome. Guarde o PID do usuário que o comando imprime para a [administração de contas](/tatu/pt-br/cli/).

```bash
read -rs -p 'Panel password: ' panel_password
echo
tatu task user:create email:you@example.com name:"Your Name" <<< "$panel_password"
unset panel_password
```

## Abra o painel

No **seu computador**, troque `you@your-server` pelo seu login SSH. Mantenha o terminal aberto enquanto usa o painel.

```sh
ssh -N -L 5150:127.0.0.1:5150 you@your-server
```

Acesse [localhost:5150](http://localhost:5150). Escaneie o QR code com um app autenticador e digite o código de seis dígitos. O login em duas etapas é obrigatório. Você pode trocar o idioma do painel na tela de login ou na barra superior.

![Etapa do código de seis dígitos no login](../../../../../docs/sign-in-code.webp)

O instalador não mexe no acesso SSH. Para [restringir o SSH a endereços confiáveis](/tatu/pt-br/server/#restrinja-o-acesso-ssh), confirme antes que você consegue acessar o host pelo console do seu provedor.

## Ative os webhooks

Um Caddyfile novo começa só com a API de administração local. Em um servidor novo, assim que o DNS apontar para cá e as portas 80 e 443 estiverem livres, rode isto como root para carregar o site de webhooks antes mesmo de ter um domínio de app.

```sh
tatu task caddy:sync
```

Salvar um domínio também carrega o site de webhooks. Depois, [vigie `/health` de fora](/tatu/pt-br/alerts/#vigie-o-tatu-de-fora) para saber quando o Tatu ou o servidor cair. Se outro proxy ocupa essas portas, espere a [virada](/tatu/pt-br/migrate-from-dokploy/#virada).

Em seguida, [publique seu primeiro app](/tatu/pt-br/quickstart/). Para uma instalação existente, veja [Atualizar e remover](/tatu/pt-br/maintenance/).
