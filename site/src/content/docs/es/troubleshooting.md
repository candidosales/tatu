---
title: Solución de problemas
description: Diagnostica problemas de instalación, túnel SSH, despliegue, webhook, DNS, base de datos y notificaciones.
---

Empieza por el primer paso que falló. Un panel sano, un despliegue correcto y un dominio público que funciona son comprobaciones distintas.

## El panel no abre

Ejecuta en el servidor como root.

```sh
systemctl status tatu caddy tatu-root.socket --no-pager
journalctl -u tatu -n 80 --no-pager
curl -I http://127.0.0.1:5150/
```

Si Tatu nunca arrancó, busca valores `CHANGE_ME` sin resolver en `/srv/tatu/tatu.env` y revisa el error de arranque. Si el servidor responde en local, vuelve a abrir el [túnel](/tatu/es/install/#abre-el-panel). Cuando el puerto 5150 de tu equipo esté ocupado, reenvía otro puerto local y abre la URL correspondiente.

```sh
ssh -N -L 5151:127.0.0.1:5150 you@your-server
```

En este ejemplo, usa `http://localhost:5151`. Los callbacks de OAuth y los clientes MCP deben usar esa misma dirección local. ¿Perdiste tu autenticador? Usa [la task de reseteo de TOTP](/tatu/es/cli/#gestiona-usuarios).

## Restricciones de SSH no disponibles

Si **Firewall y SSH** muestra un cambio pendiente, termina de probarlo o deja que se revierta. Si no, ejecuta estas comprobaciones de solo lectura como root en el servidor.

```sh
command -v nft
sshd -T | grep '^port '
systemctl is-enabled tatu-access.service
journalctl -u tatu-access.service -b --no-pager
```

Para editar se necesita el paquete `nftables` y exactamente un puerto SSH. Si falta el helper o la unit tras una actualización, comprueba que actualizaste la [instalación completa](/tatu/es/maintenance/), incluidos los archivos del instalador.

Si Tatu indica que las reglas cambiaron, mantén abierta tu conexión actual. Compara `/etc/tatu-ssh.nft` con `/etc/tatu-ssh.confirmed`, el snapshot usado para la reversión y el arranque. Si el archivo `.nft` falta o es distinto, comprueba el snapshot con `nft list table inet tatu_ssh` y el puerto SSH actual cuando termine cualquier prueba. Restaura el archivo `.nft` desde el snapshot verificado antes de hacer más cambios. Recargar el firewall o cambiar el puerto puede invalidar la comprobación anterior. Antes de la primera confirmación o tras quitar la restricción, ambos archivos y la tabla pueden no existir.

## El build o el despliegue falló

Lee el primer error del log del despliegue. Los mensajes de rollback posteriores describen la recuperación y pueden ocultar la causa original.

| Síntoma | Siguiente comprobación |
|---|---|
| Repositorio no encontrado o clone denegado | Confirma el acceso al repositorio, la rama exacta y el [tipo de conexión](/tatu/es/git/). Con deploy key, prueba **Probar clone**. |
| Ningún archivo Compose ni Dockerfile | Revisa los [nombres de archivo soportados](/tatu/es/apps/#compose) en la raíz de la rama desplegada. |
| Falta una variable | Guárdala en Variables, referénciala en el servicio y despliega de nuevo. |
| `--wait-timeout` desconocido | Revisa `docker compose version` y actualiza el plugin Compose en el servidor. |
| Address already in use | Elige un puerto libre del host y actualiza tanto Compose como Dominio. |
| Unhealthy o reiniciándose | Lee las últimas líneas del servicio que falló en el log del despliegue y luego revisa el comando de health check y el tiempo de arranque. Comprueba que las bases de datos necesarias estén en marcha. |
| Falló el rollback | Examina el log del rollback, las variables actuales y la compatibilidad de los datos. `rebuilding it` indica que no había imágenes etiquetadas y el commit anterior tuvo que compilarse de nuevo. Corrige o revierte la rama seguida y despliega de nuevo. |
| No space left | Revisa `df -h /srv/tatu` y `docker system df`. Tatu elimina imágenes sin uso y caché de build de más de una semana tras cada despliegue correcto, así que mira primero volúmenes, logs y otros proyectos. |

## La app compila pero HTTPS falla

Revisa primero el [puerto local](/tatu/es/domains/) y adapta este ejemplo a tu app.

```sh
curl -i http://127.0.0.1:8080/
journalctl -u caddy -n 80 --no-pager
```

- **Connection refused**: revisa el mapeo de puertos del host y la dirección en la que escucha la app dentro del contenedor. Las apps con solo Dockerfile necesitan un nuevo despliegue tras configurar el puerto.
- **502**: comprueba que el dominio redirige al puerto del host y que el servicio responde HTTP allí.
- **`ports_in_use`**: otro proxy puede estar ocupando los puertos 80 o 443. Sigue el [procedimiento de cambio](/tatu/es/migrate-from-dokploy/#cambio) antes de detener un proxy en producción.
- **Certificado pendiente**: revisa los registros A y AAAA y el acceso entrante a los puertos 80 y 443. Lee el error del certificado en el log de Caddy.

## Un push no hizo nada

Revisa los [resultados de entrega en el proveedor](/tatu/es/git/#verifica-un-push). Si el proveedor no puede conectar con una instalación nueva, confirma que [activaste el sitio de webhooks](/tatu/es/install/#activa-los-webhooks). Un túnel SSH que funciona solo verifica el panel privado.

## Los datos o los jobs no cuadran

- **Base de datos vacía tras la migración**: pausa las escrituras y compara el nombre del proyecto Compose, el volumen y la ruta de mount con el [inventario de la migración](/tatu/es/migrate-from-dokploy/#mueve-los-datos-persistentes).
- **Falla el hostname de la base de datos**: comprueba que el servicio que la usa se unió a la [red tatu](/tatu/es/databases/#conecta-una-app-a-postgres). Los clientes de escritorio necesitan la dirección del túnel.
- **Falló un cron job**: verifica el [puerto local, la ruta GET y la respuesta](/tatu/es/cron/) y usa **Ejecutar ahora**.
- **No llega una alerta**: revisa los canales guardados, las reglas desactivadas y los umbrales. [Envía una prueba](/tatu/es/alerts/) e inspecciona el journal de Tatu.

Si necesitas ayuda, incluye la versión de Tatu, el sistema operativo, la versión de Compose, el paso que falló y un fragmento corto del log sin datos sensibles en un [issue de GitHub](https://github.com/candidosales/tatu/issues). Quita antes credenciales, tokens y URLs privadas.
