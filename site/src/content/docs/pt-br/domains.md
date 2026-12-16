---
title: Domínios e HTTPS
description: Leve um hostname para a porta certa do host e verifique DNS, Caddy e a aplicação separadamente.
---

No [primeiro app](/tatu/pt-br/quickstart/), a requisição vai de `https://hello.example.com` para o Caddy, depois para `127.0.0.1:8080` no host e então para a porta `80` no container.

## Aponte o DNS para o servidor

Crie um registro A para o hostname do app. Se publicar um registro AAAA, garanta que o IPv6 chega ao mesmo servidor. Use um hostname diferente para `TATU_HOOKS_SITE`. Libere a entrada TCP 80 e 443 no seu provedor de hospedagem e no host.

## Escolha uma porta local

Use uma porta livre diferente do host para cada app web. Em `127.0.0.1:8080:80`, digite **8080** no Tatu. Apps só com Dockerfile precisam escutar na `PORT` configurada. A porta do painel (normalmente 5150) e a porta de administração do Caddy (2019) são reservadas.

## Salve e verifique

Digite um hostname em minúsculas, como `hello.example.com`, sem esquema, caminho ou porta. Ligue o HTTPS para ter certificados automáticos. Com o HTTPS desligado, o Tatu gera um site HTTP.

![Aba Domínio com hostname, porta e o bloco gerado do Caddy](../../../../../docs/domain.webp)

Salvar recarrega toda a configuração do Caddy na hora. O Caddy precisa aceitar a configuração antes de o Tatu salvar o domínio. A emissão do certificado pode continuar depois. Edições manuais no Caddyfile gerado são sobrescritas na próxima sincronização.

Se você mudou o mapeamento de porta, faça o deploy de novo. Teste a primeira URL no servidor e a segunda no seu computador.

```sh
curl -i http://127.0.0.1:8080/
curl -i https://hello.example.com/
```

Uma requisição local com falha aponta para o serviço ou o mapeamento de porta. Se só a requisição pública falhar, confira o DNS e os [logs do Caddy](/tatu/pt-br/troubleshooting/). Limpar o domínio também limpa a porta do app usada pelos [cron jobs](/tatu/pt-br/cron/).
