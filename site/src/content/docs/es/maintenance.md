---
title: Actualizar y eliminar
description: Actualiza la release instalada, verifica la salud de los servicios o retira el panel conservando los datos de las apps.
---

## Antes de actualizar

Lee el [changelog](https://github.com/candidosales/tatu/blob/main/CHANGELOG.md) y [haz backup del estado del panel y de los datos de las apps](/tatu/es/backups/). Espera a que terminen los despliegues. El instalador reinicia Caddy y Tatu. Planifica en torno a cron jobs y push sensibles al horario.

Ejecuta `dpkg-query -W tatu` para comprobar si hay un paquete Debian. En una instalación por script, revisa `tatu version` y anota la release instalada.

## Usa el método de instalación original

- **Script**: vuelve a ejecutar el [instalador de un comando](/tatu/es/install/#instala-con-un-comando) con tus valores actuales. Reemplaza los archivos de la release y conserva el archivo de entorno existente. Las flags rellenan los placeholders iniciales. Edita la [configuración](/tatu/es/configuration/) para cambiar un hostname o email existente.
- **Paquete Debian**: descarga el nuevo paquete y su checksum en un directorio limpio. Verifícalo con `sha256sum -c tatu_*_amd64.deb.sha256` y ejecuta `apt install ./tatu_*_amd64.deb` como root. El paquete ejecuta el instalador al actualizar.

Revisa `systemctl is-active tatu caddy tatu-root.socket`, abre el panel por el túnel y carga una app pública. Confirma el último despliegue y los próximos jobs. Si el arranque falla, [lee los logs](/tatu/es/troubleshooting/) antes de reintentar. Una release anterior puede requerir su backup de base de datos correspondiente.

## Restricción de SSH

Sigue la [guía de acceso SSH](/tatu/es/server/#restringe-el-acceso-ssh) para revisar, probar y confirmar un cambio. Tatu guarda las reglas en `/etc/tatu-ssh.nft` y una copia aparte en `/etc/tatu-ssh.confirmed` para la reversión y el arranque. La unit `tatu-access.service` ejecuta `/usr/local/lib/tatu-access` en el arranque para restaurar la tabla dedicada `inet tatu_ssh` desde esa copia. Editar o borrar el archivo `.nft` genera un aviso y bloquea nuevos cambios hasta que los archivos coincidan. Revisa estas reglas después de cambiar puertos de SSH o recargar otros firewalls. Eliminar el panel deja la restricción y el helper de arranque en su sitio. Para retirar la restricción, configura antes una protección de reemplazo, luego usa **Quitar restricción** y prueba antes de confirmar.

## Retira el panel

Planifica quién servirá los dominios existentes y gestionará los contenedores en ejecución. Desactiva los hooks de despliegue entrantes y los trabajos programados. Guarda tus backups antes de eliminar nada.

Con un **paquete Debian**, `apt remove tatu` detiene y desactiva el panel y el socket del helper y elimina sus units, el wrapper de la CLI y el override de Caddy. Conserva `/srv/tatu`.

Con una **instalación por script**, no hay paquete que eliminar. Para detener el panel e impedir que arranque solo, ejecuta como root en el servidor:

```sh
systemctl disable --now tatu.service tatu-root.socket
```

Después de mover el tráfico, archiva los archivos del instalador que se listan abajo fuera de las rutas de units de systemd y de la ruta de búsqueda de ejecutables. Busca antes cambios locales.

- `/etc/systemd/system/tatu.service`
- `/etc/systemd/system/tatu-root.socket` y `tatu-root@.service` en el mismo directorio
- `/etc/systemd/system/caddy.service.d/tatu.conf`
- `/usr/local/bin/tatu`

Ejecuta `systemctl daemon-reload`. Con cualquiera de los dos métodos, revisa la configuración de Caddy de reemplazo antes de su próximo reinicio. Eliminar el override cambia lo que Caddy carga al arrancar. Los contenedores en ejecución, los volúmenes con nombre, el usuario del sistema, las reglas de firewall y los archivos de `/srv/tatu` requieren decisiones aparte.
