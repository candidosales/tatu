---
title: Dominios y HTTPS
description: Dirige un hostname al puerto correcto del host y comprueba DNS, Caddy y la aplicación por separado.
---

En la [primera app](/tatu/es/quickstart/), la petición va de `https://hello.example.com` a Caddy, luego a `127.0.0.1:8080` en el host y después al puerto `80` del contenedor.

## Apunta el DNS al servidor

Crea un registro A para el hostname de la app. Si publicas un registro AAAA, asegúrate de que IPv6 llega al mismo servidor. Usa un hostname distinto para `TATU_HOOKS_SITE`. Permite la entrada TCP 80 y 443 en tu proveedor de hosting y en el host.

## Elige un puerto local

Usa un puerto libre distinto del host para cada app web. En `127.0.0.1:8080:80`, escribe **8080** en Tatu. Las apps con solo Dockerfile deben escuchar en el `PORT` configurado. El puerto del panel (normalmente 5150) y el puerto de administración de Caddy (2019) están reservados.

## Guarda y verifica

Escribe un hostname en minúsculas, como `hello.example.com`, sin esquema, ruta ni puerto. Activa HTTPS para tener certificados automáticos. Con HTTPS desactivado, Tatu genera un sitio HTTP.

![Pestaña Dominio con hostname, puerto y el bloque de Caddy generado](../../../../../docs/domain.webp)

Guardar recarga toda la configuración de Caddy de inmediato. Caddy debe aceptar la configuración antes de que Tatu guarde el dominio. La emisión del certificado puede continuar después. Las ediciones manuales del Caddyfile generado se sobrescriben en la siguiente sincronización.

Si cambiaste el mapeo de puertos, despliega de nuevo. Prueba la primera URL en el servidor y la segunda desde tu equipo.

```sh
curl -i http://127.0.0.1:8080/
curl -i https://hello.example.com/
```

Si la petición local falla, el problema está en el servicio o el mapeo de puertos. Si solo falla la petición pública, revisa el DNS y los [logs de Caddy](/tatu/es/troubleshooting/). Vaciar el dominio también vacía el puerto de la app que usan los [cron jobs](/tatu/es/cron/).
