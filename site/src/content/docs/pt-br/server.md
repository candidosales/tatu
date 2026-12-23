---
title: Servidor
description: Leia as verificações do host, entenda as portas expostas e planeje atualizações do sistema, mudanças no SSH e reinícios.
---

Abra **Servidor** para revisar o host. Expanda uma linha para ver detalhes antes de agir. A página mostra primeiro as verificações mais urgentes.

![Detalhes de firewall e SSH com políticas IPv4 e IPv6 separadas e exemplos de origens confiáveis](../../../../../docs/firewall-ssh.png)

## O que é público

O painel e o [MCP](/tatu/pt-br/mcp/) usam o túnel SSH. O Caddy serve os caminhos de webhook e os domínios configurados dos apps. O instalador define `127.0.0.1` como endereço padrão do Docker, então `8080:80` no Compose fica fora da internet. O Docker ignora o UFW, então `0.0.0.0:8080:80` fica público mesmo com o UFW ativo. Num servidor em que `/etc/docker/daemon.json` já existia, o instalador mostra a linha a acrescentar.

## Leia as verificações do firewall

Abra **Firewall e SSH → Entrada padrão**. Leia as colunas IPv4 e IPv6 separadamente.

| Linha | O que ela diz |
| --- | --- |
| Entrada padrão | A política padrão da chain INPUT do host. Um padrão de negar ainda pode ter exceções. |
| UFW · SSH | Quais origens batem com regras de allow ou rate limit do UFW para a porta SSH. |
| Tatu · SSH | Quais origens passam pela restrição extra de SSH do Tatu. Outras regras de firewall ainda podem bloqueá-las. |

Por exemplo, o UFW pode mostrar **Qualquer origem** enquanto o Tatu lista só a rede do seu escritório. As duas regras valem. **Desconhecido** significa que o Tatu não conseguiu verificar a configuração. A página não enxerga o firewall do seu provedor de hospedagem nem avalia todas as regras personalizadas.

## Restrinja o acesso SSH

Para editar, é preciso systemd, o comando `nft` do pacote `nftables` e uma única porta informada por `sshd -T`. Confira se a porta mostrada é a mesma em que o SSH escuta. Mantenha sua sessão original aberta e garanta que consegue usar o console do provedor.

1. Em **Firewall e SSH**, digite até 16 endereços IP ou redes CIDR separados por vírgula em **Origens confiáveis**. Inclua o endereço de origem que o servidor vê na sua conexão. Se usa VPN, confira o endereço de saída dela.
2. Escolha **Revisar**. Confira as duas famílias de endereços. Se listar só endereços IPv4, o Tatu bloqueia novas conexões SSH remotas por IPv6, e vice-versa.
3. Escolha **Aplicar**. O servidor agenda a reversão para dali a 60 segundos, mesmo que o painel desconecte.
4. Em outro terminal, abra uma nova conexão sem reaproveitar a sessão SSH existente. Troque o usuário e o host abaixo e adicione `-p PORT` se precisar.

   ```sh
   ssh -S none you@your-server
   ```

5. Se você conseguir um shell, escolha **Entrei, confirmar**. Se o login falhar, escolha **Desfazer** ou deixe o tempo acabar. Confirme que um login novo funciona antes de fechar a sessão original.

**Remover restrição** usa os mesmos passos de revisão e confirmação. Confira antes as regras de firewall restantes. Remover a restrição do Tatu pode deixar o SSH acessível a partir de outras redes.

Veja [como as regras confirmadas sobrevivem a um reinício](/tatu/pt-br/maintenance/#restrição-de-ssh) e [o que verificar se a edição não estiver disponível](/tatu/pt-br/troubleshooting/#restrições-de-ssh-indisponíveis).

## SSH e fail2ban

Ao investigar problemas de login, confira juntos o status do fail2ban e a atividade recente de SSH. Mudanças aqui afetam o acesso ao host inteiro, inclusive o túnel que você usa para o Tatu.

## Atualizações e reinício

Revise os pacotes do sistema pendentes e [faça backup dos dados](/tatu/pt-br/backups/) antes de atualizar. Pacotes podem reiniciar serviços. Agende um reinício quando a interrupção for aceitável e confira antes as políticas de restart dos apps. Depois, reconecte o túnel SSH, confira os serviços e teste uma requisição pública. Para uma release do Tatu instalada pelo script, siga [Atualizar e remover](/tatu/pt-br/maintenance/).

## Como as ações rodam

O painel roda com a conta `tatu`, que tem [acesso ao grupo Docker](https://docs.docker.com/engine/install/linux-postinstall/). Trate o acesso ao painel como acesso administrativo ao host. Um helper root separado cuida das ações de servidor suportadas por `/run/tatu-root.sock`. Se a página falhar enquanto os deploys dos apps funcionam, confira `systemctl status tatu-root.socket` e os [logs do serviço](/tatu/pt-br/troubleshooting/).
