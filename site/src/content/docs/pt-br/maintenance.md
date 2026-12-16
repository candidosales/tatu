---
title: Atualizar e remover
description: Atualize a release instalada, confira a saúde dos serviços ou aposente o painel preservando os dados dos apps.
---

## Antes de atualizar

Leia o [changelog](https://github.com/candidosales/tatu/blob/main/CHANGELOG.md) e [faça backup do estado do painel e dos dados dos apps](/tatu/pt-br/backups/). Espere os deploys terminarem. O instalador reinicia o Caddy e o Tatu. Planeje em torno de cron jobs e pushes sensíveis a horário.

Rode `dpkg-query -W tatu` para ver se há um pacote Debian. Numa instalação por script, confira `tatu version` e anote a release instalada.

## Use o método de instalação original

- **Script**: rode de novo o [instalador de um comando](/tatu/pt-br/install/#instale-com-um-comando) com os valores atuais. Ele substitui os arquivos da release e mantém o arquivo de ambiente existente. As flags preenchem os placeholders iniciais. Edite a [configuração](/tatu/pt-br/configuration/) para trocar um hostname ou email existente.
- **Pacote Debian**: baixe o novo pacote e o checksum dele num diretório limpo. Verifique com `sha256sum -c tatu_*_amd64.deb.sha256` e rode `apt install ./tatu_*_amd64.deb` como root. O pacote roda o instalador na atualização.

Confira `systemctl is-active tatu caddy tatu-root.socket`, abra o painel pelo túnel e carregue um app público. Confirme o último deploy e os próximos jobs. Se a inicialização falhar, [leia os logs](/tatu/pt-br/troubleshooting/) antes de tentar de novo. Uma release anterior pode exigir o backup do banco correspondente.

## Restrição de SSH

Siga o [guia de acesso SSH](/tatu/pt-br/server/#restrinja-o-acesso-ssh) para revisar, testar e confirmar uma mudança. O Tatu salva as regras em `/etc/tatu-ssh.nft` e guarda uma cópia separada em `/etc/tatu-ssh.confirmed` para a reversão e o boot. A unit `tatu-access.service` roda `/usr/local/lib/tatu-access` no boot para restaurar a tabela dedicada `inet tatu_ssh` a partir dessa cópia. Editar ou apagar o arquivo `.nft` gera um aviso e bloqueia novas mudanças até os arquivos baterem. Confira essas regras depois de trocar portas do SSH ou recarregar outros firewalls. Remover o painel deixa a restrição e o helper de boot no lugar. Para aposentar a restrição, configure antes uma proteção substituta, depois use **Remover restrição** e teste antes de confirmar.

## Aposente o painel

Planeje quem vai servir os domínios existentes e gerenciar os containers rodando. Desligue os hooks de deploy de entrada e os trabalhos agendados. Guarde seus backups antes de remover qualquer coisa.

Num **pacote Debian**, `apt remove tatu` para e desliga o painel e o socket do helper e remove as units, o wrapper da CLI e o override do Caddy. Ele mantém `/srv/tatu`.

Numa **instalação por script**, não há pacote para remover. Para parar o painel e impedir que ele inicie sozinho, rode como root no servidor:

```sh
systemctl disable --now tatu.service tatu-root.socket
```

Depois de mover o tráfego, arquive os arquivos do instalador listados abaixo fora dos caminhos de units do systemd e do caminho de busca de executáveis. Procure antes por mudanças locais.

- `/etc/systemd/system/tatu.service`
- `/etc/systemd/system/tatu-root.socket` e `tatu-root@.service` no mesmo diretório
- `/etc/systemd/system/caddy.service.d/tatu.conf`
- `/usr/local/bin/tatu`

Rode `systemctl daemon-reload`. Nos dois métodos, confira a configuração substituta do Caddy antes do próximo reinício dele. Remover o override muda o que o Caddy carrega ao iniciar. Containers rodando, volumes nomeados, o usuário do sistema, as regras de firewall e os arquivos em `/srv/tatu` precisam de decisões separadas.
