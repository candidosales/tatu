# Mascote

Tatu em lápis de cor e giz de cera, no mesmo estilo da ilustração do login (`gemini/login-cerrado.jpg`). Gerado com o Gemini (`gemini-3-pro-image`) usando o tatu recortado dessa ilustração (`gemini/referencia.webp`) como referência.

![](folha.png)

## Aprovado

`final/` tem os PNGs com fundo transparente em 64, 128, 256 e 512 px:

| Arquivo | Estado | Origem em `gemini/` |
|---|---|---|
| `tatu` | parado | `tatu.jpg` |
| `tatu-deploy` | fazendo deploy | `tatu-deploy.jpg` |
| `tatu-ok` | no ar | `tatu-ok.jpg` |
| `tatu-falhou` | falhou | `tatu-falhou.jpg` |
| `tatu-icone` | ícone do app | `tatu-icone.jpg` |

A textura de lápis vira borrão abaixo de 64 px. Por isso `favicon.ico` (16–64) e `tatu-icone-32.png` saem de `gemini/tatu-favicon.png`, em vetor chapado com as mesmas cores. `apple-touch-icon.png` (180) é o ícone em lápis sobre fundo opaco.

`recorte.py` remove o fundo (flood fill a partir das bordas) e gera `final/`: `python3 recorte.py`, de dentro desta pasta.

## Para gerar um estado novo

Mande `gemini/referencia.webp` junto com o pedido, proporção 1:1, e comece com:

> The attached image is the approved mascot. Draw this exact same armadillo character: same hand-drawn children's storybook style with colored pencils and wax crayons, grainy paper texture, pencil hatching, wobbly dark-brown ink outline, same warm brown-grey banded shell with light dotted pattern, tan body, pink nose and ears, big round eye, rosy cheek, striped tail. Single character only, full body, no scenery, no ground, no text, no letters. Centered on a plain flat #f4efe6 background with wide margin. State: …

Peça o personagem virado para a direita, como os outros estados. Depois rode `recorte.py`.

## Na UI

Ainda não está no app.

## Esboços

A versão anterior em vetor chapado está no histórico do git. Rodadas anteriores, em SVG desenhado à mão: `a-tatu-bola.html`, `b-tatu-carregador.html`, `c-tatu-terminal.html`, as perspectivas `a1-tres-quartos.html`, `a2-perfil.html`, `a3-frente.html`, e as comparações do Gemini `a1-gemini.html` e `b-estados.html`.
