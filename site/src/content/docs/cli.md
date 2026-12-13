---
title: CLI
description: Commands for the tatu binary on the server.
---


`tatu` on the server runs as the `tatu` user with the production environment.

| Command | What it does |
| :--- | :--- |
| `tatu task user:create email:… name:… password:…` | Create the panel user |
| `tatu task user:totp_reset email:…` | Lost phone: next sign-in enrolls a new authenticator |
| `tatu task deploy slug:…` | Deploy an app from the shell |
| `tatu task caddy:sync` | Rebuild the Caddyfile from the apps table |

