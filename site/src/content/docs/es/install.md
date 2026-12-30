---
title: Instalación
description: Instala Tatu en Ubuntu o Debian, verifica los servicios e inicia sesión por SSH.
---

Usa un servidor donde Tatu pueda gestionar Caddy. Si Traefik ya sirve tus apps, lee [Migrar desde Dokploy](/tatu/es/migrate-from-dokploy/) antes de empezar.

## Prepara el servidor

| Requisito | Qué comprobar |
|---|---|
| Sistema | Ubuntu 22.04+ o Debian 12+ con systemd y apt. Los paquetes de release son para x86_64 (amd64). |
| Docker | Instala Docker Engine y el plugin Compose para [Ubuntu](https://docs.docker.com/engine/install/ubuntu/) o [Debian](https://docs.docker.com/engine/install/debian/). |
| Memoria | Empieza con 512 MB más espacio para las apps en ejecución y tu build más grande ([medido](https://github.com/candidosales/tatu/blob/main/bench/results/2026-12-14-aarch64-min-ram.md); un build de Next.js junto a dos apps en ejecución ocupó 660 MiB, [medido](https://github.com/candidosales/tatu/blob/main/bench/results/2026-12-20-aarch64-build-ram.md)). |
| Almacenamiento | Reserva 100 MB para Tatu más checkouts, caché de build, imágenes, logs y datos persistentes. |
| Red | Acceso SSH desde tu equipo, normalmente TCP 22. Permite entrada TCP 80 y 443 para dominios y webhooks. Mantén el 5150 local. |
| DNS | Apunta un hostname dedicado, como `hooks.example.com`, al servidor. Reserva un hostname distinto para cada app. |

Ejecuta estas comprobaciones como root en el servidor. Espera `x86_64`, un servidor Docker en marcha y una ayuda de Compose que incluya `--wait-timeout`.

```sh
uname -m
docker version
docker compose version
docker compose up --help | grep -- --wait-timeout
```

El instalador necesita descargas por HTTPS y, en la primera configuración, SSH saliente hacia GitHub para registrar su clave de host. Ten `curl`, `openssl` y `openssh-client` disponibles.

:::caution[¿Ya usas Caddy?]
El instalador reemplaza la configuración de arranque del servicio por un override de systemd y reinicia Caddy usando `/srv/tatu/Caddyfile`. Planifica antes cómo mover los sitios existentes. Si UFW está activo, el instalador permite TCP 80 y 443.
:::

## Instala con un comando

Reemplaza el hostname del webhook y el email de contacto del certificado. Ejecuta como root.

```sh
curl -fsSL https://github.com/candidosales/tatu/releases/latest/download/install.sh \
  | bash -s -- --domain hooks.example.com --email you@example.com
```

El script descarga el archivo de la release y lo comprueba con su archivo SHA-256, crea un usuario de sistema `tatu` con acceso a Docker, instala Git y Caddy si hace falta e inicia los servicios. Continúa en [Verifica la instalación](#verifica-la-instalación).

## Instala un paquete Debian

Como alternativa, descarga el `.deb` amd64 y el `.sha256` correspondiente de la [última release](https://github.com/candidosales/tatu/releases/latest). En Ubuntu 22.04, añade antes el [repositorio apt de Caddy](https://caddyserver.com/docs/install#debian-ubuntu-raspbian). Ejecuta en un directorio que contenga solo un paquete de Tatu y su checksum. Detente si la verificación falla.

```sh
sha256sum -c tatu_*_amd64.deb.sha256 &&
  apt install ./tatu_*_amd64.deb &&
  /usr/lib/tatu/deploy/install.sh --domain hooks.example.com --email you@example.com
```

## Verifica la instalación

```sh
systemctl is-active tatu caddy tatu-root.socket
curl -fsS -o /dev/null http://127.0.0.1:5150/
```

Espera tres líneas `active` y una petición correcta. Si el arranque falla, consulta [Solución de problemas](/tatu/es/troubleshooting/).

## Crea tu usuario

En Bash en el servidor, reemplaza el email y el nombre y escribe una contraseña única en el prompt. Usa al menos dos caracteres para el nombre. Guarda el PID de usuario que imprime el comando para la [administración de cuentas](/tatu/es/cli/).

```bash
read -rs -p 'Panel password: ' panel_password
echo
tatu task user:create email:you@example.com name:"Your Name" <<< "$panel_password"
unset panel_password
```

## Abre el panel

En **tu equipo**, reemplaza `you@your-server` por tu login SSH. Mantén la terminal abierta mientras usas el panel.

```sh
ssh -N -L 5150:127.0.0.1:5150 you@your-server
```

Visita [localhost:5150](http://localhost:5150). Escanea el código QR con una app de autenticación y escribe su código de seis dígitos. El inicio de sesión en dos pasos es obligatorio. Puedes cambiar el idioma del panel en la pantalla de inicio de sesión o en la barra superior.

![Paso del código de seis dígitos en el inicio de sesión](../../../../../docs/sign-in-code.webp)

El instalador no toca el acceso SSH. Para [restringir SSH a direcciones de confianza](/tatu/es/server/#restringe-el-acceso-ssh), asegúrate antes de poder llegar al host desde la consola de tu proveedor.

## Activa los webhooks

Un Caddyfile nuevo empieza solo con la API de administración local. En un servidor nuevo, en cuanto el DNS apunte aquí y los puertos 80 y 443 estén libres, ejecuta esto como root para cargar el sitio de webhooks incluso antes de tener un dominio de app.

```sh
tatu task caddy:sync
```

Guardar un dominio también carga el sitio de webhooks. Después, [vigila `/health` desde fuera](/tatu/es/alerts/#vigila-tatu-desde-fuera) para saber cuándo cae Tatu o el servidor. Si otro proxy ocupa esos puertos, espera al [cambio](/tatu/es/migrate-from-dokploy/#cambio).

A continuación, [despliega tu primera app](/tatu/es/quickstart/). Para una instalación existente, consulta [Actualizar y eliminar](/tatu/es/maintenance/).
