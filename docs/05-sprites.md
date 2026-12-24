# Sprites e formato de arte

![Todas as animações e variantes](img/animacoes.gif)

A arte vive em `assets/` e é carregada em runtime — troque os arquivos e
reinicie o app, sem recompilar.

```
assets/
  spritesheet.png     # grade de frames, fundo transparente
  animations.json     # descreve onde está cada animação
  spritesheet_guide.png  # cópia com grade e linhas coloridas, para desenhar por cima
```

Ordem de busca: `$SCREEN_AGENTS_ASSETS`, `./assets`, `<pasta do executável>/assets`.
Se nada for encontrado, o placeholder procedural é gerado em memória.

## Formato

- Frame: **32×32 px** (configurável em `animations.json`).
- Uma **linha por animação**, frames da esquerda para a direita.
- Largura da imagem = `frame_w × max_frames` (8), altura = `frame_h × nº de animações`.
- Personagem **olhando para a direita**, pés na linha inferior do frame (y = 31)
  e centralizado horizontalmente — a física usa a base do frame como "pé".
- Cores: o mascote usa corpo **laranja-coral** e `"tint": false`. Com
  `"tint": true` o sprite é multiplicado pela cor do projeto (para arte em
  tons claros/neutros).
- **Tons por pet**: o app gera 5 cópias da textura com o corpo laranja
  clareado/escurecido (`sprites::SHADES`) e dá a cada pet novo o tom menos usado.
  Só pixels "laranja" mudam (`r ≥ 170`, `70 ≤ g ≤ 170`, `b < g`); acessórios
  ficam iguais. Arte própria em outra cor simplesmente não é afetada.

## `animations.json`

```json
{
  "frame_w": 32,
  "frame_h": 32,
  "tint": false,
  "animations": {
    "idle":     { "row": 0,  "frames": 4, "fps": 4,  "loop": true },
    "idle@2":   { "row": 1,  "frames": 6, "fps": 5,  "loop": true },
    "walk":     { "row": 2,  "frames": 6, "fps": 10, "loop": true },
    "typing":   { "row": 11, "frames": 4, "fps": 12, "loop": true },
    "typing@2": { "row": 12, "frames": 6, "fps": 8,  "loop": true }
    // ...
  }
}
```

### Variantes (`nome@N`)

Uma entrada `nome@N` é uma **variante** de `nome`. Sempre que o pet troca de
animação ele sorteia entre `nome` e suas variantes, para não ficar repetitivo.
Para acrescentar uma variante desenhada à mão basta uma linha nova no PNG e uma
entrada `"typing@5"` no JSON — sem recompilar.

| Animação | Uso | Variantes do gerador |
|---|---|---|
| `idle` | ocioso | piscando · `@2` tomando café |
| `walk` | andando | — |
| `sit` / `sleep` | parado / dormindo | `sleep@2` touca e travesseiro |
| `fall` / `dragged` | caindo / arrastado | — |
| `think` | pensando | `@2` mago com varinha |
| `typing` | Bash e outras ferramentas | laptop · `@2` laptop + café · `@3` fones · `@4` `</>` saindo da tela |
| `read` | Read/Grep/Web | lupa · `@2` detetive |
| `edit` | Edit/Write | martelo · `@2` lápis no papel |
| `wave` / `jump` | acenando / chamando atenção | — |
| `celebrate` | terminou | confete · `@2` chapéu de festa |
| `error` / `look` | erro / olhando em volta | — |

Animação ausente no JSON ⇒ o app usa `idle` como fallback (e avisa no log).
Você pode mudar `frames`/`fps`/`row` livremente e usar frames maiores (ex. 48×48).

## Gerar o placeholder

```bash
screen-agents gen-sprites            # escreve em ./assets
screen-agents gen-sprites minha/pasta
```

Gera `spritesheet.png`, `spritesheet_guide.png` (com grade e faixa colorida por
linha) e `animations.json`. O mascote é desenhado em código (`src/sprites.rs`,
função `clawd` + acessórios); dá para usar o guia para **redesenhar por cima**
no Aseprite/Piskel/LibreSprite.

## Dicas para desenhar

- Mantenha o pé no mesmo pixel entre frames para não "flutuar".
- `walk` em 6 frames: contato, passagem, contato (lado oposto)…
- `celebrate` não faz loop: o último frame é mantido até a animação trocar.
- Teste rápido: `screen-agents run --demo` cria pets falsos em todos os estados.
- O tamanho na tela é `32 × escala` (padrão 2,5 ⇒ 80 px), ajustável no painel.
