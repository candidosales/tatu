---
title: Bases de datos
description: Crea una base de datos, conecta una app por la red de Docker y conecta un cliente de escritorio por SSH.
---

Elige **Nueva base de datos** en la pantalla de apps. Escoge un motor, dale un slug único como `shop-db` y créala. Tatu genera las credenciales, inicia un servicio `db` y guarda sus datos en un volumen con nombre. Espera a que el despliegue termine bien antes de conectarte.

![Selector de bases de datos con cinco motores, un nombre y Crear](../../../../../docs/new-database.webp)

| Plantilla | Puerto interno | Formato de URL en la red tatu |
|---|---|---|
| Postgres 17 | 5432 | `postgres://USER:PASSWORD@shop-db:5432/DB` |
| MySQL 8.4 | 3306 | `mysql://USER:PASSWORD@shop-db:3306/DB` |
| MariaDB 11.4 | 3306 | `mysql://USER:PASSWORD@shop-db:3306/DB` |
| MongoDB 8 | 27017 | `mongodb://USER:PASSWORD@shop-db:27017/?authSource=admin` |
| Redis 7 | 6379 | `redis://:PASSWORD@shop-db:6379` |

## Conecta una app a Postgres

1. Abre **Conexión** en `shop-db` y copia la URL. La copia incluye la contraseña real aunque la pantalla la oculte.
2. Abre las **Variables** de la app que la usará. Guarda `DATABASE_URL=` seguido de esa URL. Mantén la contraseña fuera de Git.
3. Une el servicio a la red externa `tatu`. Combina lo siguiente con tu archivo Compose actual. Conserva `default` si la app también habla con sus propios servicios.
4. Despliega la app. Revisa sus logs y abre una página que lea de la base de datos.

```yaml
services:
  web:
    build: .
    environment:
      DATABASE_URL: ${DATABASE_URL:?Set DATABASE_URL in Variables}
    networks: [tatu, default]
networks:
  tatu:
    external: true
```

Dentro de `web`, `localhost` apunta al contenedor web. Usa el slug de la base de datos y el puerto interno que muestra **Conexión**. Añade a la misma red los workers que necesiten la base de datos. Para una app con solo Dockerfile, añade un archivo Compose para declarar esta red y conservar tu [mapeo de puertos](/tatu/es/apps/#compose).

## Conéctate desde tu equipo

Copia el comando SSH de **Conexión**, cambia el login y el servidor y ejecútalo en tu equipo. La plantilla publica un puerto aparte, elegido automáticamente, en la dirección loopback del servidor. Por ejemplo, si Tatu muestra el puerto `49160` en el servidor y el puerto local `5432` está ocupado, usa este túnel.

```sh
ssh -N -L 15432:127.0.0.1:49160 you@your-server
```

Apunta tu cliente a `127.0.0.1`, puerto `15432`. Conserva el nombre de la base de datos, el usuario, la contraseña y las opciones de URL de **Conexión**. En Postgres, prueba `SELECT current_database(), current_user;` para comprobar la conexión.

## Conserva los datos

[Haz backup y prueba una restauración](/tatu/es/backups/) antes de actualizaciones, cambios de credenciales o eliminaciones. Trata las variables generadas como ajustes de inicialización. Editar solo la variable de contraseña puede dejar la base de datos en marcha con la contraseña antigua. Cambia las credenciales en el motor, actualiza las apps que dependen de ella y verifica cada conexión.

Eliminar la app de la base de datos borra sus variables guardadas aunque conserves el volumen. Anota antes, en un lugar seguro, el nombre del volumen y las credenciales. Marcar la eliminación de volúmenes puede borrar los datos para siempre.

## SQLite

SQLite se ejecuta dentro de tu aplicación. Monta un volumen con nombre en el directorio que contiene el archivo. Adapta la URL al driver de tu base de datos y asegúrate de que la app pueda escribir en `/data`.

```yaml
services:
  web:
    build: .
    environment:
      DATABASE_URL: sqlite:///data/app.db
    volumes: [data:/data]
volumes:
  data:
```
