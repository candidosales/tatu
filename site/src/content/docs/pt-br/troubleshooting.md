---
title: Solução de problemas
description: Diagnostique problemas de instalação, túnel SSH, deploy, webhook, DNS, banco de dados e notificações.
---

Comece pelo primeiro passo que falhou. Um painel saudável, um deploy bem-sucedido e um domínio público funcionando são verificações separadas.

## O painel não abre

Rode no servidor como root.

```sh
systemctl status tatu caddy tatu-root.socket --no-pager
journalctl -u tatu -n 80 --no-pager
curl -I http://127.0.0.1:5150/
```

Se o Tatu nunca iniciou, procure valores `CHANGE_ME` não resolvidos em `/srv/tatu/tatu.env` e leia o erro de inicialização. Se o servidor responde localmente, abra de novo o [túnel](/tatu/pt-br/install/#abra-o-painel). Quando a porta 5150 do seu computador estiver ocupada, encaminhe outra porta local e abra a URL correspondente.

```sh
ssh -N -L 5151:127.0.0.1:5150 you@your-server
```

Neste exemplo, use `http://localhost:5151`. Callbacks de OAuth e clientes MCP precisam usar esse mesmo endereço local. Perdeu o autenticador? Use [a task de reset do TOTP](/tatu/pt-br/cli/#gerencie-usuários).

## Restrições de SSH indisponíveis

Se **Firewall e SSH** mostrar uma mudança pendente, termine o teste ou deixe ela ser revertida. Caso contrário, rode estas verificações somente leitura como root no servidor.

```sh
command -v nft
sshd -T | grep '^port '
systemctl is-enabled tatu-access.service
journalctl -u tatu-access.service -b --no-pager
```

Para editar, é preciso o pacote `nftables` e exatamente uma porta SSH. Se o helper ou a unit sumir depois de uma atualização, confira se você atualizou a [instalação inteira](/tatu/pt-br/maintenance/), inclusive os arquivos do instalador.

Se o Tatu avisar que as regras mudaram, mantenha sua conexão atual aberta. Compare `/etc/tatu-ssh.nft` com `/etc/tatu-ssh.confirmed`, o snapshot usado na reversão e no boot. Se o arquivo `.nft` estiver faltando ou diferente, confira o snapshot com `nft list table inet tatu_ssh` e a porta SSH atual depois que qualquer teste terminar. Restaure o arquivo `.nft` a partir do snapshot verificado antes de fazer outras mudanças. Recarregar o firewall ou trocar a porta pode invalidar a verificação anterior. Antes da primeira confirmação ou depois de remover a restrição, os dois arquivos e a tabela podem não existir.

## O build ou o deploy falhou

Leia o primeiro erro no log do deploy. As mensagens de rollback que vêm depois descrevem a recuperação e podem esconder a causa original.

| Sintoma | Próxima verificação |
|---|---|
| Repositório não encontrado ou clone negado | Confirme o acesso ao repositório, a branch exata e o [tipo de conexão](/tatu/pt-br/git/). Com deploy key, tente **Testar clone**. |
| Nenhum arquivo Compose ou Dockerfile | Confira os [nomes de arquivo suportados](/tatu/pt-br/apps/#compose) na raiz da branch publicada. |
| Variável faltando | Salve-a em Variáveis, referencie-a no serviço e faça o deploy de novo. |
| `--wait-timeout` desconhecido | Confira `docker compose version` e atualize o plugin Compose no servidor. |
| Address already in use | Escolha uma porta livre do host e atualize o Compose e o Domínio. |
| Unhealthy ou reiniciando | Leia as últimas linhas do serviço com falha no log do deploy, depois revise o comando de health check e o tempo de inicialização. Confira se os bancos necessários estão rodando. |
| Rollback falhou | Examine o log do rollback, as variáveis atuais e a compatibilidade dos dados. `rebuilding it` indica que não havia imagens marcadas e o commit antigo precisou compilar de novo. Corrija ou reverta a branch acompanhada e publique de novo. |
| No space left | Confira `df -h /srv/tatu` e `docker system df`. O Tatu remove imagens sem uso e cache de build com mais de uma semana após cada deploy bem-sucedido, então olhe primeiro volumes, logs e outros projetos. |

## O app compila mas o HTTPS falha

Confira primeiro a [porta local](/tatu/pt-br/domains/) e adapte este exemplo ao seu app.

```sh
curl -i http://127.0.0.1:8080/
journalctl -u caddy -n 80 --no-pager
```

- **Connection refused**: confira o mapeamento de porta do host e o endereço em que o app escuta dentro do container. Apps só com Dockerfile precisam de um novo deploy depois de configurar a porta.
- **502**: confira se o domínio encaminha para a porta do host e se o serviço responde HTTP ali.
- **`ports_in_use`**: outro proxy pode estar ocupando as portas 80 ou 443. Siga o [procedimento de virada](/tatu/pt-br/migrate-from-dokploy/#virada) antes de parar um proxy em produção.
- **Certificado pendente**: confira os registros A e AAAA e o acesso de entrada às portas 80 e 443. Leia o erro do certificado no log do Caddy.

## Um push não fez nada

Confira os [resultados de entrega no provedor](/tatu/pt-br/git/#verifique-um-push). Se o provedor não consegue conectar a uma instalação nova, confirme que você [ativou o site de webhooks](/tatu/pt-br/install/#ative-os-webhooks). Um túnel SSH funcionando só comprova o painel privado.

## Dados ou jobs parecem errados

- **Banco vazio depois da migração**: pause as escritas e compare o nome do projeto Compose, o volume e o caminho de mount com o [inventário da migração](/tatu/pt-br/migrate-from-dokploy/#mova-os-dados-persistentes).
- **Hostname do banco falha**: confira se o serviço que usa o banco entrou na [rede tatu](/tatu/pt-br/databases/#conecte-um-app-ao-postgres). Clientes desktop precisam do endereço do túnel.
- **Cron job falhou**: verifique a [porta local, o caminho GET e a resposta](/tatu/pt-br/cron/) e use **Rodar agora**.
- **Alerta não chegou**: confira os canais salvos, as regras desligadas e os limites. [Envie um teste](/tatu/pt-br/alerts/) e examine o journal do Tatu.

Se precisar de ajuda, inclua a versão do Tatu, o sistema operacional, a versão do Compose, o passo que falhou e um trecho curto do log, sem dados sensíveis, numa [issue no GitHub](https://github.com/candidosales/tatu/issues). Remova antes credenciais, tokens e URLs privadas.
