---
title: Publique seu primeiro app
description: Publique um site pequeno a partir do Git, teste localmente e confirme os deploys automáticos por HTTPS.
---

Comece com um [painel funcionando e um hostname de webhook](/tatu/pt-br/install/), um repositório GitHub ou GitLab onde você possa fazer push e um registro DNS de `hello.example.com` apontando para o seu servidor. Troque pelo seu próprio domínio em todo o guia.

## 1. Adicione três arquivos

Copie os três arquivos de [examples/hello](https://github.com/candidosales/tatu/tree/main/examples/hello) para a raiz de um repositório vazio, ou crie-os abaixo. Mantenha os arquivos juntos na raiz para que o Tatu encontre o `compose.yaml`. O exemplo gera um site estático e o publica na porta `8080` da interface loopback do servidor. Escolha outra porta livre do host se precisar.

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

Se o Docker estiver instalado no seu computador, você pode testar o exemplo antes do push. Rode estes comandos no novo repositório e espere que o HTML contenha `First deploy`.

```sh
docker compose up -d --build --wait --wait-timeout 60
curl -fsS http://127.0.0.1:8080/
docker compose down
```

Faça commit e push dos três arquivos para a branch padrão. Com o Compose presente, o Tatu usa a porta publicada neste arquivo. O Nginx escuta na porta 80 dentro do container.

## 2. Conecte e faça o deploy

1. Abra o painel pelo túnel SSH. Escolha **GitHub** ou **GitLab** na tela vazia de apps, ou clique em **Novo app**.
2. [Conecte seu provedor Git](/tatu/pt-br/git/) e dê acesso ao repositório.
3. Escolha o repositório, confirme a branch e use `hello` como slug do app. Criar o app inicia o primeiro deploy.
4. Acompanhe o log do build. Espere um deploy bem-sucedido e um serviço `web` rodando.

![Um deploy transmitindo o log do build](../../../../../docs/apps.webp)

No **servidor**, teste o site antes de adicionar um domínio.

```sh
curl -fsS http://127.0.0.1:8080/
```

Procure `First deploy` no HTML. Se não aparecer, veja [problemas de build e porta](/tatu/pt-br/troubleshooting/) antes de mexer no DNS.

## 3. Publique o site

Abra **Domínio**, digite `hello.example.com` e a porta local `8080`, deixe o HTTPS ligado e salve. Quando o Caddy obtiver o certificado, abra o domínio no seu computador. Você deve ver **First deploy**.

![Aba Domínio mostrando a porta do host e a configuração do Caddy](../../../../../docs/domain.webp)

## 4. Prove que os pushes funcionam

Troque o título para `Second deploy`, faça commit e push para a mesma branch. Não toque no botão Deploy. Um novo deploy deve aparecer com o novo commit. Recarregue a página pública e confirme o novo título.

Se o deploy manual funciona mas um push não faz nada, [verifique a entrega do webhook](/tatu/pt-br/git/#verifique-um-push).

## Próximos passos

- [Configure variáveis, health checks e rollback](/tatu/pt-br/apps/).
- [Conecte um banco de dados](/tatu/pt-br/databases/) ou [agende um job HTTP](/tatu/pt-br/cron/).
- [Configure alertas](/tatu/pt-br/alerts/) e [planeje backups](/tatu/pt-br/backups/) antes de guardar dados reais.
- Terminou de testar? [Remova o app de demonstração](/tatu/pt-br/apps/#remova-um-app) e o registro DNS dele.
