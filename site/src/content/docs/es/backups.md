---
title: Backup y restauración
description: Protege el estado del panel, las bases de datos de las apps y los archivos subidos, y prueba una recuperación en otro host.
---

Tatu no programa backups. Decide cuántos datos puedes permitirte perder, programa las copias en consecuencia y guarda copias cifradas fuera del servidor. Un rollback de Git solo recupera código.

## Haz inventario de lo que necesitas

| Datos | Dónde buscar |
|---|---|
| Usuarios del panel, apps, integraciones, historial de despliegues y definiciones de cron | `/srv/tatu/tatu.sqlite` |
| Ajustes del servicio, variables de las apps y claves | `/srv/tatu/tatu.env`, `env/`, `keys/` y `.ssh/` |
| Checkouts, archivos Compose generados y logs | `/srv/tatu/apps/` y `/srv/tatu/logs/` |
| Contenido de las bases de datos y archivos subidos | Volúmenes Docker, bind mounts y cualquier almacenamiento externo que use tu app |
| Release y ajustes locales | Versión de la release instalada, rutas personalizadas y configuración de systemd |

Las rutas anteriores suponen la [configuración por defecto](/tatu/es/configuration/). La base de datos del panel contiene ajustes sensibles de integraciones. Trata el archivo completo como privado.

## Copia el estado del panel

Para una copia offline sencilla, espera a que terminen los despliegues y jobs. Pausa los push y otros cambios. El siguiente ejemplo se ejecuta como root, en Bash, en un servidor con Tatu en marcha. Detiene el panel un momento, así que pueden perderse entregas de webhooks y jobs programados. Los contenedores de las apps siguen funcionando de forma independiente.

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

Exige ambas cosas: un archivo correcto y el servicio activo. Copia el archivo fuera del host de forma segura. Si tus checkouts contienen datos vivos de la aplicación, detén allí las escrituras por separado. Este archivo **no** incluye los volúmenes con nombre de Docker.

## Copia los datos de las apps

Usa el método de backup del propio motor para bases de datos en ejecución. Anota la versión del motor, los nombres de los roles y el nombre de la base de datos junto a cada backup. Conserva las variables de la app correspondientes. Usa el mismo punto en el tiempo para los archivos subidos y los registros relacionados.

| Motor | Método de backup y recuperación |
|---|---|
| [Postgres](https://www.postgresql.org/docs/17/backup-dump.html) | Haz el dump con `pg_dump`. Restaura un archivo custom con `pg_restore` o un dump SQL con `psql`. Trata los roles aparte. |
| [MySQL](https://dev.mysql.com/doc/refman/8.4/en/backup-and-recovery.html) / [MariaDB](https://mariadb.com/docs/server/server-usage/backup-and-restore) | Usa la herramienta de dump del motor correspondiente e importa en una base de datos vacía compatible. Incluye routines y events si los usas. |
| [MongoDB](https://www.mongodb.com/docs/database-tools/mongodump/) | Combina `mongodump` con `mongorestore`. Planifica un snapshot consistente si las escrituras continúan. |
| [Redis](https://redis.io/docs/latest/operate/oss_and_stack/management/persistence/) | Revisa el modo de persistencia activo y conserva los archivos de snapshot o append-only necesarios. |
| [SQLite](https://www.sqlite.org/backup.html) | Usa el backup online de SQLite o detén a quien escriba antes de copiar el directorio de la base de datos. |

Para una plantilla Postgres llamada `shop-db`, abre el [túnel SSH](/tatu/es/databases/#conéctate-desde-tu-equipo) en el puerto local `15432`. En tu equipo, con herramientas cliente de PostgreSQL compatibles, usa el usuario y la base de datos reales de **Conexión**. Escribe la contraseña cuando la pida.

```sh
pg_dump -h 127.0.0.1 -p 15432 -U shop_db -W -Fc -f shop.dump shop_db
pg_restore --list shop.dump
```

Prueba en una base de datos **separada y vacía**. Aquí un segundo túnel en `15433` llega al servidor de recuperación. El ejemplo restaura los objetos con el usuario de recuperación, sin los permisos de producción.

```sh
pg_restore --exit-on-error --no-owner --no-privileges -h 127.0.0.1 -p 15433 -U recovery -W -d recovery shop.dump
```

Verifica los recuentos de filas y una consulta representativa de la aplicación. Listar el archivo no demuestra por sí solo que los datos sirvan.

## Ensaya una restauración completa

1. Prepara un host aislado con la misma release de Tatu, Docker y Caddy. Evita que notificaciones reales, eventos de push y trabajos programados lleguen a producción. Detén el servicio de Tatu recién instalado antes de reemplazar el estado.
2. Extrae el archivo del panel en un directorio aparte. Inspecciona las rutas. Restaura los archivos SQLite, ajustes, variables, claves, known hosts y archivos de las apps en sus ubicaciones configuradas. Conserva los modos restrictivos y ajusta el propietario a la cuenta `tatu` del nuevo host. Usa los binarios y las units de servicio instalados para esa release.
3. Restaura volúmenes y bind mounts antes de iniciar a quien los usa. Revisa los nombres de los proyectos Compose y las rutas montadas. Inicia primero las bases de datos y verifica su contenido antes de desplegar las apps dependientes.
4. Inicia Tatu con las tareas programadas aisladas. Revisa el inicio de sesión, los ajustes de las apps, los despliegues y una lectura y escritura de prueba. Confirma el head de la rama previsto antes de desplegar, ya que Tatu vuelve a obtener la rama.
5. En un reemplazo real, retira a los escritores antiguos antes de cambiar el tráfico. Vuelve a aplicar los dominios con `tatu task caddy:sync` cuando los puertos estén libres. Verifica webhooks, alertas y jobs. Anota el tiempo total de recuperación y cualquier paso que faltara.
