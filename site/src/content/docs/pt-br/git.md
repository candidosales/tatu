---
title: Conecte o Git e os webhooks
description: Conecte um GitHub App, autorize o GitLab ou configure uma URL de repositório com deploy key.
---

Escolha uma origem na tela vazia de apps ou em **Novo app**. Mantenha o [túnel SSH](/tatu/pt-br/install/#abra-o-painel) aberto durante a autorização. O navegador volta ao painel pelo túnel. Os eventos de push chegam separadamente pelo [hostname público de webhooks](/tatu/pt-br/install/#ative-os-webhooks).

| Origem | Primeiro deploy | Endpoint de push |
|---|---|---|
| GitHub App | Na criação | `/hooks/_github`, compartilhado pelos repositórios conectados |
| GitLab OAuth | Na criação | `/hooks/<slug>`, adicionado pelo Tatu |
| URL do repositório | Clique em Deploy depois de configurar | Configure você mesmo `/hooks/<slug>` em provedores compatíveis |

Escolha um slug único de 1 a 63 letras minúsculas, dígitos ou hífens, começando com letra ou dígito. O Tatu usa ele como nome do projeto Compose. Ao migrar, procure projetos existentes com esse nome.

## GitHub

1. Escolha **GitHub** e siga as instruções do GitHub para criar o GitHub App privado.
2. Instale-o na conta dona do repositório. Escolha quais repositórios o Tatu pode ler.
3. De volta ao Tatu, busque o repositório. Confira o slug sugerido e a branch padrão e crie o app.
4. Abra o log do deploy. Se faltar um repositório, confira o acesso da instalação pelo link do GitHub em **Servidor**.

O Tatu usa tokens de instalação de curta duração para os clones. Um único webhook associa o repositório e a branch a cada app conectado. Você pode publicar duas branches do mesmo repositório com slugs diferentes.

### Migre um repositório GitHub existente

Para um app do GitHub com deploy key, dê primeiro ao GitHub App acesso ao mesmo repositório. Escolha a ação **Passar para o GitHub App** no app. O Tatu verifica o acesso e remove a deploy key local. Confirme o próximo push pelo webhook compartilhado e depois remova no GitHub o hook manual obsoleto e a deploy key pública.

## GitLab

1. Escolha **GitLab**. Mantenha `https://gitlab.com` ou digite a URL da sua instância self-hosted.
2. Abra **Applications → Add new application** pelo formulário. Use `tatu` como nome e copie exatamente a redirect URI mostrada. Por exemplo, `http://localhost:5150/api/gitlab/callback`.
3. Mantenha **Confidential** marcado. Selecione `api` para gerenciar os webhooks do projeto e `read_repository` para clonar.
4. Digite o application ID e o secret no Tatu, autorize o acesso e escolha um projeto e uma branch.

O Tatu registra um webhook de push no projeto. Se a criação falhar nesta etapa, confira se sua conta do GitLab pode gerenciar webhooks do projeto. Se você desconectar o GitLab antes, talvez precise remover os hooks antigos no GitLab manualmente.

## URL do repositório e deploy key

Use este fluxo para preparar variáveis antes do primeiro deploy ou para conectar outro host Git.

1. Escolha a opção de URL. Digite o slug, a branch e a URL do repositório, por exemplo `git@github.com:owner/hello.git`.
2. Crie o app. Para SSH, adicione a chave **pública** mostrada a este repositório como deploy key somente leitura. A chave privada fica no servidor.
3. Clique em **Testar clone**. Em hosts que não sejam o GitHub, confira se o usuário `tatu` do servidor já confia na chave verificada do host.
4. Salve as [variáveis](/tatu/pt-br/apps/#variáveis) e clique em **Deploy**.
5. Para deploys automáticos, copie a URL do webhook e o secret do Tatu para as configurações de webhook do repositório. Escolha eventos de push. No GitHub, escolha JSON e defina o secret. No GitLab, use o campo secret token.

Outros hosts Git podem usar deploys manuais. Os payloads de push deles precisam seguir as convenções do GitHub ou do GitLab para funcionar direto com o Tatu.

## Verifique um push

Faça push de uma mudança pequena na branch acompanhada. Compare o commit no Tatu com o head da branch. O Tatu busca a branch configurada quando o worker roda, então pushes em sequência rápida podem publicar o mesmo head.

| Resultado da entrega no provedor | O que verificar |
|---|---|
| Nenhuma entrega | Acesso ao repositório, eventos de push selecionados e registro do webhook |
| Erro de conexão ou TLS | DNS, certificado e [ativação do Caddy](/tatu/pt-br/install/#ative-os-webhooks) |
| `401` | A URL, o slug e o secret precisam ser da mesma integração |
| `ignored` na resposta | Confira o evento, a branch e a origem. Repositórios do GitHub App ignoram hooks por app. |
| `202` | Confira `deployment_id` ou o `deployment_ids` do hook compartilhado. Uma lista vazia significa que nenhum repositório e branch bateram. Acompanhe o build no Tatu. |

Esses hooks disparam deploys. Os [webhooks de alerta](/tatu/pt-br/configuration/#payload-do-webhook) mandam notificações no sentido contrário.
