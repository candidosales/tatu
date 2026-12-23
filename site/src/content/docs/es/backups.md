---
title: Backup y restauración
description: Protege el estado del panel, las bases de datos de las apps y los archivos subidos, y prueba una recuperación en otro host.
---

Tatu copia su propio estado y cada app Postgres, MySQL, MariaDB y MongoDB a un bucket compatible con S3 cada noche. Cada copia se cifra en el servidor antes de subirla. El estado de Tatu es su base de datos, `tatu.env`, las variables de cada app y las claves SSH. Redis, archivos subidos y otros volúmenes quedan fuera. [Cópialos a mano](#haz-inventario-de-lo-que-necesitas).

## Programa backups

1. Crea un bucket privado en Cloudflare R2, Backblaze B2 o AWS S3 y una clave de acceso limitada a ese bucket.
2. Abre **Servidor → Backups**. Introduce endpoint, bucket, clave de acceso y clave secreta. Elige la hora y cuántas copias de cada base guardar.
3. Haz clic en **Probar subida** y luego en **Guardar**.
4. Haz clic en **Descárgala ahora** y guarda `tatu-backup.key` fuera del servidor, por ejemplo en un gestor de contraseñas.

:::caution
Sin la clave nadie abre una copia, ni tú. Vive en `/srv/tatu/keys/_backup.age`. Si pierdes el servidor y no tienes otra copia de la clave, los backups se pierden con él.
:::

| Proveedor | Endpoint |
|---|---|
| Cloudflare R2 | `https://<account-id>.r2.cloudflarestorage.com` |
| Backblaze B2 | `https://s3.<region>.backblazeb2.com` |
| AWS S3 | `https://s3.<region>.amazonaws.com` |

Las copias se llaman `tatu-<id>/<app>/<hora UTC>.<ext>.age`, y `_panel/` guarda las de Tatu. El id sale de la clave, así que servidores con claves distintas pueden compartir un bucket. Pasado el número a guardar, se borran las más antiguas. Las copias hechas con **Respaldar ahora** terminan en `-manual` y se cuentan aparte, así que nunca borran una copia nocturna. Una base desactivada en la página se omite. **Respaldar ahora** ejecuta todas las bases a la vez. Una copia fallida pone en rojo la fila Backups de la página Servidor y, con las [alertas](/tatu/es/alerts/) activas, envía una alerta **Backups**. Una copia con menos de la mitad del tamaño de la anterior también la envía.

Si Tatu está caído a la hora fijada, el backup empieza cuando vuelve. Una base que tarda más de 6 horas en copiarse y subirse cuenta como fallo. La copia se arma en `/var/tmp` antes de subirla, así que el disco necesita espacio para la más grande.

- Cada copia de Postgres, MySQL y MariaDB guarda la base de la propia app. Otras bases del mismo servidor y los roles de Postgres quedan fuera. Los usuarios de MongoDB no se restauran.
- Una subida fallida puede dejar partes en el bucket que se siguen cobrando. Crea una regla de ciclo de vida que borre las subidas multipart incompletas después de un día.

### Pruebas de restauración

Después de cada backup nocturno, Tatu descarga una de las copias nuevas y la carga, así que a cada base le llega su turno. La copia de una app entra en una base vacía de la misma imagen, en un contenedor temporal sin red y con un límite de 512 MB. La página Backups muestra la fecha de la última prueba correcta de cada base.

Una copia que no carga cuenta como backup fallido. Tatu prueba esa base de nuevo en cada ejecución y no borra ninguna de sus copias antiguas hasta que una cargue. La prueba se omite cuando el servidor tiene menos de 1 GB de memoria disponible, o menos disco libre que el doble de la base, o cuando la prueba agota sus 512 MB. Una prueba omitida no es un fallo y no envía alerta.

## Restaura desde el bucket

En el servidor, como root:

```sh
tatu task backup:restore app:shop-db
tatu task backup:restore app:shop-db at:2026-12-20T030000Z
```

El primer comando toma la copia más reciente y `at:` elige una por su hora. Cuando escribes `yes`, la copia reemplaza lo que guarda la base de la app, incluidas las tablas creadas después. MongoDB es la excepción: las colecciones y bases creadas después permanecen. Abrir una base en la página Backups muestra su comando.

Tatu abre la copia entera antes de tocar la base, así que una clave equivocada o una copia dañada no cambia nada. Postgres carga la copia junto a la base activa y luego las intercambia, lo que exige espacio en disco para ambas; si falla, la activa permanece. MySQL, MariaDB y MongoDB se reemplazan en el sitio. Si esa carga falla, corrige la causa y ejecuta el comando otra vez.

`app:_panel` escribe los archivos de Tatu en la carpeta `/srv/tatu/<hora>/` y no toca el panel en ejecución. Para usarlos:

```sh
cd /srv/tatu
systemctl stop tatu
rm -f tatu.sqlite-wal tatu.sqlite-shm
cp -a <hora>/tatu.sqlite <hora>/env <hora>/keys <hora>/.ssh .
systemctl start tatu
```

La carpeta también trae el `tatu.env` antiguo, con los ajustes de correo y alertas. Copia las líneas que necesites a `/srv/tatu/tatu.env` antes de arrancar. La carpeta contiene secretos, así que bórrala al terminar.

## Restaura en un servidor nuevo

1. Instala Tatu. Antes de abrir la página Backups, coloca la clave guardada en su sitio, como root:

   ```sh
   install -d -o tatu -g tatu -m 0700 /srv/tatu/keys
   install -o tatu -g tatu -m 0600 tatu-backup.key /srv/tatu/keys/_backup.age
   ```

2. Introduce el mismo bucket en **Servidor → Backups** y guarda.
3. Restaura `app:_panel` y copia sus archivos como se muestra arriba. Así vuelven los usuarios, apps, variables, integraciones y ajustes anteriores. Entra con el usuario y la contraseña del servidor antiguo.
4. Despliega cada app de base de datos, por ejemplo con `tatu task deploy slug:shop-db`. Arranca vacía, con su contraseña anterior. Si habías creado roles de Postgres o usuarios de MongoDB, créalos de nuevo. Después ejecuta su `backup:restore`.
5. Despliega las demás apps.

Dos servidores con la misma clave escriben en la misma carpeta y se borran las copias antiguas entre sí. Antes de restaurar, desactiva los backups en el servidor antiguo si sigue en marcha. En un servidor de ensayo, usa una clave de acceso que solo lea el bucket.

## Abre una copia sin Tatu

En cualquier ordenador con [age](https://age-encryption.org) y la clave descargada:

```sh
age -d -i tatu-backup.key -o shop.dump 2026-12-20T030000Z.dump.age
```

| Copia | Restaura con |
|---|---|
| `.dump` (Postgres) | `pg_restore --clean --if-exists --no-owner -d <db> shop.dump` |
| `.sql.gz` (MySQL / MariaDB) | `gunzip -c shop.sql.gz | mysql <db>` o `gunzip -c shop.sql.gz | mariadb <db>` |
| `.archive` (MongoDB) | `mongorestore --archive=shop.archive --gzip --drop --nsExclude 'admin.system.*'` |
| `.tar.gz` (Tatu) | `tar -xzf`, y copia los archivos a `/srv/tatu` con Tatu detenido |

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
