---
title: Deploy your first app
description: Publish a small site from Git, check it locally and verify automatic deployments over HTTPS.
---

Start with a [working panel and webhook hostname](/tatu/install/), a GitHub or GitLab repository you can push to, and a DNS record for `hello.example.com` pointing to your server. Substitute your own domain throughout.

## 1. Add three files

Copy the three files from [examples/hello](https://github.com/candidosales/tatu/tree/main/examples/hello) into the root of an empty repository, or create them below. Keep the files together at the root so Tatu finds `compose.yaml`. The example builds a static site and publishes it on port `8080` on the server's loopback interface. Choose another unused host port if necessary.

**index.html**

```html
<!doctype html>
<html lang="en">
  <title>Hello from Tatu</title>
  <h1>First deploy</h1>
</html>
```

**Dockerfile**

```dockerfile
FROM nginx:alpine
COPY index.html /usr/share/nginx/html/index.html
```

**compose.yaml**

```yaml
services:
  web:
    build: .
    restart: unless-stopped
    ports:
      - "127.0.0.1:8080:80"
```

If Docker is installed on your computer, you can check the example before pushing. Run these commands from the new repository and expect the HTML to contain `First deploy`.

```sh
docker compose up -d --build --wait --wait-timeout 60
curl -fsS http://127.0.0.1:8080/
docker compose down
```

Commit and push all three files to your default branch. With Compose present, Tatu uses the published port in this file. Nginx listens on port 80 inside the container.

## 2. Connect and deploy

1. Open the panel through your SSH tunnel. Pick **GitHub** or **GitLab** on the empty apps screen, or choose **New app**.
2. [Connect your Git provider](/tatu/git/) and grant access to the repository.
3. Choose the repository, confirm the branch and use `hello` as the app slug. Creating the app starts the first deploy.
4. Watch the build log. Wait for a successful deployment and a running `web` service.

![A deployment streaming its build log](../../../../docs/apps.webp)

On the **server**, check the site before adding a domain.

```sh
curl -fsS http://127.0.0.1:8080/
```

Look for `First deploy` in the HTML. If it is missing, check [build and port problems](/tatu/troubleshooting/) before changing DNS.

## 3. Publish the site

Open **Domain**, enter `hello.example.com` and local port `8080`, leave HTTPS enabled and save. Once Caddy has obtained a certificate, open the domain on your computer. You should see **First deploy**.

![Domain tab showing the host port and Caddy configuration](../../../../docs/domain.webp)

## 4. Prove that pushes work

Change the heading to `Second deploy`, commit and push to the same branch. Leave the Deploy button alone. A new deployment should appear with the new commit. Refresh the public page and confirm the new heading.

If a manual deploy works but a push does nothing, [check the webhook delivery](/tatu/git/#verify-a-push).

## Where to go next

- [Configure variables, health checks and rollback](/tatu/apps/).
- [Connect a database](/tatu/databases/) or [schedule an HTTP job](/tatu/cron/).
- [Set up alerts](/tatu/alerts/) and [plan backups](/tatu/backups/) before storing real data.
- Finished experimenting? [Remove the demo app](/tatu/apps/#remove-an-app) and its DNS record.
