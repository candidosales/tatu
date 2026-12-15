---
title: CLI
description: Manage users, create a deploy-key app, deploy in the foreground and reload Caddy.
---

Run these commands as root on the installed server. The `tatu` wrapper reads `/srv/tatu/tatu.env`, changes to `/srv/tatu` and runs the production CLI as the `tatu` user. Use `tatu version` to identify the running installation's release.

## Manage users

| Task | Effect |
|---|---|
| `tatu task user:create email:you@example.com name:"Your Name" <<< "$panel_password"` | Creates a user and prints the email, name and PID. [Set the password variable first](/tatu/install/#create-your-user). |
| `tatu task user:totp_reset email:you@example.com <<< "$new_password"` | Clears authenticator enrollment and sets the new password read from stdin. The user signs in with it and scans a new QR code. Also rotates the MCP token. |
| `tatu task user:delete pid:USER_PID` | Prints the selected account and prompts for `yes`. Use the PID from creation. |

Confirm you have another working login before deleting your only account. The optional `force:true` skips confirmation.

## Create an app

```sh
tatu task app:create slug:hello repo:git@github.com:owner/hello.git branch:main
```

This creates a [deploy-key app](/tatu/git/#repository-url-and-deploy-key) and prints its public key, webhook URL and secret. Keep the output private. Add the key to the repository, configure the webhook and save any required variables before deploying.

## Deploy in the foreground

```sh
tatu task deploy slug:hello
```

Look for `deployment <id> success <commit>`. A completed command can also print `failed`. Check the printed status in automation and consult `/srv/tatu/logs/<id>.log` or the panel for details.

## Rebuild the Caddyfile

```sh
tatu task caddy:sync
```

This reloads the webhook site and every saved domain, then prints the Caddyfile path on success. It can claim ports 80 and 443. Check [migration timing](/tatu/migrate-from-dokploy/#cut-over) before running beside an existing proxy.
