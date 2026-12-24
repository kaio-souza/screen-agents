# Screen Agents — Visão geral

Screen Agents coloca na tela, sobrepondo todas as janelas, um "bichinho" de
pixel art (desktop pet) para cada agente do Claude Code em execução. O bichinho:

- **anda sozinho** pela tela, com gravidade, chão e paredes;
- **pode ser arrastado e arremessado** com o mouse;
- **muda de animação** conforme o que o agente está fazendo (pensando, rodando
  Bash, lendo, editando, esperando permissão, terminou, erro...);
- mostra um **balão de fala** com a ação atual;
- ao ser clicado, abre um **painel de detalhes** com o histórico da sessão;
- permite **aprovar/negar permissões** direto no bichinho;
- permite **mandar mensagens** para o agente (agentes nativos ou sessões em tmux).

## Objetivos

| # | Objetivo |
|---|----------|
| O1 | Funcionar em Windows, Linux (X11 e Wayland via XWayland) e macOS com um único binário por plataforma |
| O2 | Zero dependência em runtime além do Claude Code (sem Node, sem WebView) |
| O3 | Nunca atrapalhar o Claude Code: se o app não estiver rodando, os hooks falham em silêncio |
| O4 | Arte substituível: spritesheet PNG + JSON, sem recompilar |
| O5 | Leve: alvo < 60 MB RAM e < 3% CPU com 5 pets |

## Não-objetivos (v1)

- Usar bordas de outras janelas como plataformas (roadmap).
- Wayland nativo (layer-shell) — usamos XWayland.
- Injetar texto em terminais que não sejam tmux.

## Documentos

1. [Visão geral](01-visao-geral.md) — este arquivo
2. [Arquitetura](02-arquitetura.md)
3. [Integração com o Claude Code (hooks)](03-hooks.md)
4. [Estados, comportamento e animações](04-estados-e-animacoes.md)
5. [Sprites e formato de arte](05-sprites.md)
6. [Interação: painel, permissões, mensagens](06-interacao.md)
7. [Plataformas](07-plataformas.md)
8. [Revisão de gaps](08-revisao-de-gaps.md)
