---
title: Servidor
description: Lee las comprobaciones del host, entiende los puertos expuestos y planifica actualizaciones del sistema, cambios de SSH y reinicios.
---

Abre **Servidor** para revisar el host. Despliega una fila para ver los detalles antes de actuar. La página muestra primero las comprobaciones más urgentes.

![Detalles de firewall y SSH con políticas IPv4 e IPv6 separadas y ejemplos de orígenes de confianza](../../../../../docs/firewall-ssh.png)

## Qué es público

El panel y [MCP](/tatu/es/mcp/) usan el túnel SSH. Caddy sirve las rutas de webhook y los dominios configurados de las apps. El instalador define `127.0.0.1` como dirección predeterminada de Docker, así que `8080:80` en Compose queda fuera de internet. Docker ignora UFW, así que `0.0.0.0:8080:80` es público incluso con UFW activo. En un servidor donde `/etc/docker/daemon.json` ya existía, el instalador muestra la línea que hay que añadir.

## Lee las comprobaciones del firewall

Abre **Firewall y SSH → Entrada predeterminada**. Lee las columnas IPv4 e IPv6 por separado.

| Fila | Qué te dice |
| --- | --- |
| Entrada predeterminada | La política por defecto de la cadena INPUT del host. Una política de denegar puede tener excepciones. |
| UFW · SSH | Qué orígenes coinciden con reglas allow o de rate limit de UFW para el puerto SSH. |
| Tatu · SSH | Qué orígenes pasan la restricción SSH adicional de Tatu. Otras reglas de firewall aún pueden bloquearlos. |

Por ejemplo, UFW puede mostrar **Cualquier origen** mientras Tatu lista solo la red de tu oficina. Ambas reglas se aplican. **Desconocido** significa que Tatu no pudo verificar el ajuste. La página no ve el firewall de tu proveedor de hosting ni evalúa todas las reglas personalizadas.

## Restringe el acceso SSH

Para editar se necesita systemd, el comando `nft` del paquete `nftables` y un único puerto informado por `sshd -T`. Comprueba que el puerto mostrado coincide con el que escucha SSH. Mantén tu sesión original abierta y asegúrate de poder usar la consola del proveedor.

1. En **Firewall y SSH**, escribe hasta 16 direcciones IP o redes CIDR separadas por comas en **Orígenes de confianza**. Incluye la dirección de origen que ve el servidor para tu conexión. Si usas una VPN, comprueba su dirección de salida.
2. Elige **Revisar**. Comprueba ambas familias de direcciones. Si solo listas direcciones IPv4, Tatu bloquea las nuevas conexiones SSH remotas por IPv6, y viceversa.
3. Elige **Aplicar**. El servidor programa la reversión en 60 segundos, aunque el panel se desconecte.
4. En otra terminal, abre una conexión nueva sin reutilizar la sesión SSH existente. Cambia el usuario y el host de abajo y añade `-p PORT` si hace falta.

   ```sh
   ssh -S none you@your-server
   ```

5. Si obtienes un shell, elige **Entré, confirmar**. Si el login falla, elige **Deshacer** o deja que el temporizador termine. Comprueba que un login nuevo funciona antes de cerrar tu sesión original.

**Quitar restricción** usa los mismos pasos de revisión y confirmación. Revisa antes las reglas de firewall restantes. Quitar la restricción de Tatu puede hacer que SSH sea accesible desde otras redes.

Consulta [cómo sobreviven las reglas confirmadas a un reinicio](/tatu/es/maintenance/#restricción-de-ssh) y [qué revisar si la edición no está disponible](/tatu/es/troubleshooting/#restricciones-de-ssh-no-disponibles).

## SSH y fail2ban

Al investigar problemas de login, revisa juntos el estado de fail2ban y la actividad SSH reciente. Los cambios aquí afectan al acceso a todo el host, incluido el túnel que usas para Tatu.

## Actualizaciones y reinicio

Revisa los paquetes del sistema pendientes y [haz backup de los datos](/tatu/es/backups/) antes de actualizar. Los paquetes pueden reiniciar servicios. Programa un reinicio cuando la interrupción sea aceptable y revisa antes las políticas de reinicio de las apps. Después, reconecta el túnel SSH, revisa los servicios y prueba una petición pública. Para una release de Tatu instalada con el script, sigue [Actualizar y eliminar](/tatu/es/maintenance/).

## Cómo se ejecutan las acciones

El panel se ejecuta con la cuenta `tatu`, que tiene [acceso al grupo Docker](https://docs.docker.com/engine/install/linux-postinstall/). Trata el acceso al panel como acceso de administrador al host. Un helper root aparte se encarga de las acciones de servidor soportadas a través de `/run/tatu-root.sock`. Si la página falla mientras los despliegues de apps funcionan, revisa `systemctl status tatu-root.socket` y los [logs del servicio](/tatu/es/troubleshooting/).
