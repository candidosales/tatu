---
title: CLI
description: Gestiona usuarios, crea una app con deploy key, despliega en primer plano y recarga Caddy.
---

Ejecuta estos comandos como root en el servidor instalado. El wrapper `tatu` lee `/srv/tatu/tatu.env`, entra en `/srv/tatu` y ejecuta la CLI de producción como el usuario `tatu`. Usa `tatu version` para identificar la release de la instalación en marcha.

## Gestiona usuarios

| Task | Efecto |
|---|---|
| `tatu task user:create email:you@example.com name:"Your Name" <<< "$panel_password"` | Crea un usuario e imprime el email, el nombre y el PID. [Define antes la variable de la contraseña](/tatu/es/install/#crea-tu-usuario). |
| `tatu task user:totp_reset email:you@example.com <<< "$new_password"` | Borra el registro del autenticador y define la nueva contraseña leída de stdin. El usuario inicia sesión con ella y escanea un nuevo código QR. También rota el token de MCP. |
| `tatu task user:delete pid:USER_PID` | Muestra la cuenta elegida y pide `yes`. Usa el PID de la creación. |

Confirma que tienes otro login que funciona antes de eliminar tu única cuenta. El `force:true` opcional omite la confirmación.

## Crea una app

```sh
tatu task app:create slug:hello repo:git@github.com:owner/hello.git branch:main
```

Esto crea una [app con deploy key](/tatu/es/git/#url-del-repositorio-y-deploy-key) e imprime su clave pública, la URL del webhook y el secret. Mantén la salida en privado. Añade la clave al repositorio, configura el webhook y guarda las variables necesarias antes de desplegar.

## Despliega en primer plano

```sh
tatu task deploy slug:hello
```

Busca `deployment <id> success <commit>`. Un comando terminado también puede imprimir `failed`. En automatizaciones, revisa el estado impreso y consulta `/srv/tatu/logs/<id>.log` o el panel para ver los detalles.

## Regenera el Caddyfile

```sh
tatu task caddy:sync
```

Esto recarga el sitio de webhooks y todos los dominios guardados e imprime la ruta del Caddyfile si todo va bien. Puede ocupar los puertos 80 y 443. Revisa el [momento de la migración](/tatu/es/migrate-from-dokploy/#cambio) antes de ejecutarlo junto a un proxy existente.
