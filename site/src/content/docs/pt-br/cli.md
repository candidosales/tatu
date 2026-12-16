---
title: CLI
description: Gerencie usuários, crie um app com deploy key, faça deploy em primeiro plano e recarregue o Caddy.
---

Rode estes comandos como root no servidor instalado. O wrapper `tatu` lê `/srv/tatu/tatu.env`, entra em `/srv/tatu` e roda a CLI de produção como o usuário `tatu`. Use `tatu version` para identificar a release da instalação em execução.

## Gerencie usuários

| Task | Efeito |
|---|---|
| `tatu task user:create email:you@example.com name:"Your Name" <<< "$panel_password"` | Cria um usuário e imprime o email, o nome e o PID. [Defina antes a variável da senha](/tatu/pt-br/install/#crie-seu-usuário). |
| `tatu task user:totp_reset email:you@example.com <<< "$new_password"` | Limpa o cadastro do autenticador e define a nova senha lida do stdin. O usuário entra com ela e escaneia um novo QR code. Também troca o token do MCP. |
| `tatu task user:delete pid:USER_PID` | Mostra a conta escolhida e pede `yes`. Use o PID da criação. |

Confirme que você tem outro login funcionando antes de apagar sua única conta. O `force:true` opcional pula a confirmação.

## Crie um app

```sh
tatu task app:create slug:hello repo:git@github.com:owner/hello.git branch:main
```

Isto cria um [app com deploy key](/tatu/pt-br/git/#url-do-repositório-e-deploy-key) e imprime a chave pública, a URL do webhook e o secret. Mantenha a saída privada. Adicione a chave ao repositório, configure o webhook e salve as variáveis necessárias antes do deploy.

## Faça deploy em primeiro plano

```sh
tatu task deploy slug:hello
```

Procure `deployment <id> success <commit>`. Um comando que terminou também pode imprimir `failed`. Em automações, confira o status impresso e consulte `/srv/tatu/logs/<id>.log` ou o painel para os detalhes.

## Gere o Caddyfile de novo

```sh
tatu task caddy:sync
```

Isto recarrega o site de webhooks e todos os domínios salvos e imprime o caminho do Caddyfile quando dá certo. Ele pode ocupar as portas 80 e 443. Confira o [momento da migração](/tatu/pt-br/migrate-from-dokploy/#virada) antes de rodar ao lado de um proxy existente.
