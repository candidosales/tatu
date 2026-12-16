---
title: Benchmark
description: Compare o uso medido de recursos em repouso do Tatu v0.12.0 e do Dokploy v0.31.12 com uma base só com Docker.
---

Em 14 de dezembro de 2026, o host de teste em repouso usou **125 MiB com o Tatu** e **729 MiB com o Dokploy**. Nenhum app de usuário foi publicado. Estes números descrevem as versões e o ambiente de teste abaixo. Veja [Instalação](/tatu/pt-br/install/) para os requisitos da release atual.

## Resultados

| Medida | Tatu v0.12.0 | Dokploy v0.31.12 | Só Docker |
|---|---:|---:|---:|
| Memória do host | 125 MiB | 729 MiB | 41 MiB |
| CPU em repouso, um núcleo | 0,73% | 1,10% | 0,16% |
| Disco nos caminhos medidos | 73 MiB | 5.965 MiB | 1 MiB |
| Imagens Docker | 0 | 4 | 0 |
| Containers rodando | 0 | 3 | 0 |
| Processos | 10 | 30 | 7 |
| Tempo até o painel responder | 10 s | 50 s | — |
| Listeners TCP públicos | Nenhum | 80, 443, 3000, 2377, 7946 | Nenhum |

## O que significam 57 MiB?

O snapshot de processos registrou 23 MiB de memória residente (RSS) para o Tatu e 34 MiB para o Caddy. Somando, dá **57 MiB**. O RSS pode incluir páginas compartilhadas. A medida do host usa a memória do cgroup menos o cache de arquivos inativo. O host só com Docker mediu 233 MiB numa execução e 41 MiB na seguinte neste engine, por isso estes resultados não subtraem uma base.

O Docker aninhado reportou memória zero para os containers do Dokploy, então não há um número de processo comparável para o Dokploy. Use as linhas do host para comparar as duas instalações. Os campos brutos usam o sufixo `_mb`, mas o script divide a memória por 1.048.576 e usa `du -m` para o disco.

## Como o teste rodou

Cada execução usou o próprio container Ubuntu 24.04 privilegiado num Apple Silicon com o Kiri Docker engine, um daemon Docker privado, duas CPUs e 4 GB de memória. As execuções foram sequenciais. O script esperou 120 segundos depois da instalação e então tirou a média da CPU em 300 segundos.

- **Instalação**: o arquivo da release do Tatu já estava baixado e a imagem principal do Dokploy já estava carregada. O cronômetro parou quando uma requisição HTTP local deu certo. Ficam de fora DNS, emissão de certificado e primeiro deploy.
- **Disco**: o script contou o armazenamento do Docker, `/etc/dokploy`, `/srv/tatu` e o executável do Caddy. Ele não mediu o sistema operacional inteiro.
- **Portas**: o teste registrou os sockets TCP em escuta. O Tatu tinha listeners loopback em 2019 e 5150. Ativar um site de webhooks ou um domínio de app muda o resultado. Regras de firewall são outra coisa.
- **Arquitetura**: esta execução usou aarch64 e um build local do arquivo v0.12.0. As releases empacotadas são para x86_64.
- **Cargas**: o teste não mede picos de build, vazão da aplicação nem capacidade de produção. Dimensione o servidor para os seus próprios apps e builds.

## Reproduza a medição

Revise o [script do benchmark](https://github.com/candidosales/tatu/blob/main/bench/run.sh), o [JSON bruto](https://github.com/candidosales/tatu/blob/main/bench/results/2026-12-14-aarch64.json) e o [relatório gerado](https://github.com/candidosales/tatu/blob/main/bench/results/2026-12-14-aarch64.md). Use uma máquina de teste dedicada com Docker, GitHub CLI, Bash, jq, bc e shasum. O script inicia containers privilegiados. Confira se a release escolhida tem um arquivo para a sua máquina.

Na raiz do repositório, `bench/run.sh` escolhe a release mais recente do Tatu. Passe uma tag de release para escolher outra versão. Defina `TATU_TARBALL` com um arquivo local quando a release não tiver um para a sua CPU. O instalador do Dokploy baixa a versão atual dele, então anote as duas versões e guarde a saída antes de repetir uma execução no mesmo dia.

## Comparação

O teste cobre só o Tatu e o Dokploy. Para uma visão geral de recursos que inclui Coolify, Openship e Temps, veja a [comparação do projeto](https://github.com/candidosales/tatu#compared). Requisitos de RAM publicados e tamanhos de planos de nuvem descrevem cargas diferentes e não substituem o uso medido em repouso.
