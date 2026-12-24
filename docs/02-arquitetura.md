# Arquitetura

## Stack

- **Rust** + **eframe/egui 0.38** (backend `glow`/OpenGL). Motivos: binário único,
  janelas transparentes, sem borda, always-on-top e fora da taskbar já suportadas
  em Windows/macOS/X11; texto e UI (balões, painel, chat) prontos.
- **tiny_http**: servidor HTTP local que recebe os hooks.
- **image**: carregar/gerar o spritesheet PNG.

## Modelo de janelas: uma janela pequena por pet

Avaliamos duas abordagens:

| | Overlay do tamanho da tela | **Janela por pet (escolhida)** |
|---|---|---|
| Click-through | Precisa ligar/desligar por pixel e saber a posição global do mouse (não disponível em egui quando o passthrough está ligado) | Trivial: fora da janela não há nada |
| Custo | 1 janela | 1 janela por pet (até ~10 é tranquilo) |
| Wayland | Não posiciona | Não posiciona → usamos XWayland |

A janela do pet tem **tamanho fixo** (80×80 px: sprite 32×32 em escala 2,5×; só
alarga quando há mini-pets). O **balão é uma janela separada** posicionada acima
do pet, que nasce invisível e só aparece com o conteúdo já desenhado. Redimensionar
janelas transparentes no XWayland mostrava um frame preto e o WM às vezes
ignorava o reposicionamento (G39).

Renderização: todas as janelas são desenhadas no mesmo thread, então o **vsync
fica desligado** (com N janelas seriam N esperas de ~16 ms por frame) e um
limitador mantém 30 fps (60 durante o arrasto, 8 com tudo calmo) (G40).

Janelas:

- **Raiz (painel de controle)**: janela normal, lista sessões, configurações,
  "Novo agente". Pode ser minimizada; fechar encerra o app.
- **Pet** (uma por sessão + mini-pets de subagentes desenhados dentro da janela
  do pai): transparente, sem borda, always-on-top, fora da taskbar.
- **Detalhes** (uma, sob demanda): histórico, permissões pendentes, chat.

## Componentes

```
┌──────────────────────── processo screen-agents ────────────────────────┐
│                                                                        │
│  server.rs (thread)          world.rs (Arc<Mutex<World>>)              │
│  POST /hook  ───────────────► sessões, estado do agente, log,          │
│  (PermissionRequest espera    permissões pendentes, fila de eventos    │
│   decisão via canal)                     │                             │
│                                          ▼                             │
│  native.rs (threads)        app.rs (thread de UI, ~30 fps)             │
│  `claude -p` stream-json ──► pets: física + cérebro + animação         │
│                              janelas: painel, pets, detalhes           │
│                                          │                             │
│  messaging.rs ◄──────────────────────────┘ enviar mensagem             │
│  (claude --resume / tmux send-keys)                                    │
└────────────────────────────────────────────────────────────────────────┘
          ▲  HTTP 127.0.0.1:47777
          │
   Claude Code (hooks "type": "http")
```

### Módulos

| Arquivo | Responsabilidade |
|---|---|
| `main.rs` | CLI (`run`, `gen-sprites`, `hooks-snippet`, `install-hooks`), força X11 no Linux |
| `config.rs` | Configuração (porta, timeout de permissão, escala, margem do chão) |
| `server.rs` | HTTP, parse dos hooks, long-poll de permissões |
| `world.rs` | Modelo de domínio: `Session`, `AgentState`, log, permissões |
| `pet.rs` | Física, máquina de estados do corpo, cérebro (intenções ponderadas) |
| `sprites.rs` | Carregar spritesheet + `animations.json`; gerador procedural de placeholder |
| `app.rs` | Loop de UI, janelas, desenho, arrasto, balões, painel |
| `native.rs` | Agentes nativos (`claude -p --output-format stream-json`) |
| `messaging.rs` | Enviar mensagens: nativo, tmux |
| `hooks_install.rs` | Gera/mescla configuração de hooks no `settings.json` |
| `discovery.rs` | Descobre sessões recentes pelos transcripts ao iniciar |

## Fluxo de dados

1. Claude Code dispara um hook → `POST /hook` com o JSON do evento (+ header
   `X-Tmux-Pane` quando disponível).
2. `server.rs` converte em `HookEvent` e aplica no `World` (cria sessão se
   necessário, muda `AgentState`, adiciona linha ao log). Chama
   `ctx.request_repaint()`.
3. Para `PermissionRequest`, o servidor registra uma `PendingPermission` com um
   canal e **bloqueia a resposta HTTP** até o usuário decidir ou dar timeout.
4. A UI, a cada frame: sincroniza pets com sessões, roda `pet.tick(dt)`,
   desenha cada janela e move-a com `ViewportCommand::OuterPosition`.

## Concorrência

- Um `Mutex<World>` compartilhado; seções críticas curtas (sem I/O dentro do lock).
- Cada requisição HTTP é tratada numa thread própria (o long-poll de permissão
  não pode bloquear os demais hooks).
- A UI nunca espera rede.

## Coordenadas

Todas as posições são em **pontos lógicos** do egui, relativas ao monitor
principal. O chão é `altura_monitor - margem_chão` (padrão 48 px, para não
ficar atrás da barra de tarefas/dock).
