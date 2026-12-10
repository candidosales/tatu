# Mascote

Tatu em vetor chapado, gerado com o Gemini (`gemini-nano-banana-3`) a partir do esboço `a1-tres-quartos.html`.

## Aprovado

`final/` tem os PNGs com fundo transparente em 32, 64, 128, 256 e 512 px:

| Arquivo | Estado | Origem em `gemini/` |
|---|---|---|
| `tatu` | parado | `mascote-b.png` |
| `tatu-deploy` | fazendo deploy | `b-bola-a.png` |
| `tatu-ok` | no ar | `b-feliz-a.png` |
| `tatu-falhou` | falhou | `b-falhou-b.png` |
| `tatu-icone` | ícone do app | `b-icone-b.png` |

Também em `final/`: `favicon.ico` (16–64) e `apple-touch-icon.png` (180).

## Para gerar um estado novo

Use o script `sprite.py edita` do projeto cabeca-de-cuia com `--ref gemini/mascote-b.png --modelo gemini-nano-banana-3 --proporcao 1:1` e comece o pedido com:

> The attached image is the approved mascot. Draw this exact same armadillo character: same flat vector style, same shapes, proportions, colors, ears, long snout with dark nose, oval eyes and bands. No outlines, no text, no letters. … Centered on a plain #f4efe6 background with wide margin.

## Na UI

Ainda não está no app.

## Esboços

Rodadas anteriores, em SVG desenhado à mão: `a-tatu-bola.html`, `b-tatu-carregador.html`, `c-tatu-terminal.html`, as perspectivas `a1-tres-quartos.html`, `a2-perfil.html`, `a3-frente.html`, e as comparações do Gemini `a1-gemini.html` e `b-estados.html`.
