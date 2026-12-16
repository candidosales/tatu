---
title: Migrar do Dokploy
description: Prepare os apps no mesmo servidor, mova os dados persistentes e passe o tráfego do Traefik para o Caddy com um plano de recuperação.
---

Este guia supõe que o Dokploy e o Tatu dividem o mesmo host. Você pode preparar containers web independentes lado a lado. Agende uma janela de manutenção para a transferência final de dados, a troca de proxy e a emissão dos certificados. Ensaie antes em uma cópia para estimar o tempo fora do ar.

:::caution[Antes de criar um app]
As conexões com GitHub App e GitLab iniciam um deploy na hora. Salvar um domínio pede na hora para o Caddy ocupar as portas públicas. Use o fluxo de URL manual do repositório durante a preparação e não defina domínios até o Traefik liberar as portas 80 e 443.
:::

## Inventário e backup

1. Anote cada repositório, commit publicado, branch, ambiente, domínio, porta do host e porta do container. Inclua versões dos bancos, nomes dos volumes, bind mounts, workers e agendamentos.
2. [Faça backup dos dados](/tatu/pt-br/backups/) e prove que consegue restaurá-los. Anote como reiniciar o proxy e os apps originais. Mantenha a configuração antiga até o substituto ser verificado.
3. Congele os deploys durante a mudança. Desligue os deploys automáticos no Dokploy e adie novos hooks de push. Planeje quais workers, cron jobs e integrações externas precisam ficar pausados para evitar ações duplicadas.

## Prepare os apps

1. [Instale o Tatu](/tatu/pt-br/install/) e entre. **Pule a ativação dos webhooks** enquanto o Traefik serve os sites antigos.
2. Escolha [URL do repositório e deploy key](/tatu/pt-br/git/#url-do-repositório-e-deploy-key). Use um slug único para cada app. Salve as variáveis antes de clicar em Deploy.
3. Prepare uma branch de staging se precisar. Mapeie cada serviço web para uma porta loopback livre, por exemplo `127.0.0.1:18080:3000`. Remova entradas fixas de `container_name` que conflitem com containers existentes. Mantenha workers e jobs agendados desligados.
4. Use um banco restaurado e isolado para testar. Verifique localmente a versão rodando, os dados e as respostas das páginas, por exemplo com `curl -i http://127.0.0.1:18080/`. Não mexa na aba **Domínio**.

## Mova os dados persistentes

O Tatu usa o slug como nome do projeto Compose. Por isso, um volume chamado `data` pode virar um volume novo e vazio. Confira o mount real antes de permitir escritas.

Prefira uma restauração testada em um volume separado. Se for reutilizar um volume local compatível, pare o serviço antigo e todos os que escrevem nele **antes** de iniciar o substituto. Nunca rode dois servidores de banco sobre o mesmo diretório de dados. Declare o volume existente explicitamente no Compose final, trocando o nome do exemplo pelo nome real no Docker.

```yaml
volumes:
  data:
    external: true
    name: existing_production_data
```

Mantenha o caminho de mount atual do serviço. Confirme que as versões do engine e o dono dos dados batem. Se o novo serviço aparecer vazio, pare-o e confira o volume montado e as credenciais antes de inicializar qualquer coisa.

## Virada

1. Pause as escritas dos usuários, workers e agendamentos. Faça um último backup consistente. Restaure os dados mais recentes ou conclua a passagem exclusiva do volume. Verifique as contagens de linhas esperadas e os arquivos enviados.
2. Pare o Traefik do Dokploy e garanta que ele continue parado. Com as portas 80 e 443 livres, salve o [domínio e a porta local](/tatu/pt-br/domains/) de cada app. Cada vez que salva, o Caddy recarrega. `tatu task caddy:sync` pode reaplicar os sites salvos e o host de webhooks.
3. Confira cada certificado HTTPS, uma requisição real à aplicação e a versão publicada. Teste a conexão com o banco antes de reabrir as escritas.
4. Ligue só os novos workers e agendamentos. Mude os webhooks manuais para a nova URL e o novo secret, depois [verifique um push](/tatu/pt-br/git/#verifique-um-push).

## Se a virada falhar

Mantenha as escritas pausadas. Pare os novos workers e qualquer banco substituto que use o volume original. Libere as portas 80 e 443 parando o Caddy neste host dedicado. Restaure os dados originais se precisar e reinicie a stack antiga e o Traefik. Verifique requisições e dados antes de retomar as escritas. Se o substituto aceitou escritas, reconcilie essas mudanças antes de voltar.

## Aposente o Dokploy

Depois de um período estável de observação e de um backup novo verificado, remova hooks e acessos obsoletos só depois de identificar os donos. Procure outras cargas do Swarm antes de desativar o Dokploy. Guarde a cópia de recuperação de acordo com sua política de retenção.
