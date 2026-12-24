# Plataformas

| Recurso | Windows | macOS | Linux X11 | Linux Wayland |
|---|---|---|---|---|
| Transparência | ✅ | ✅ | ✅ (precisa compositor) | via XWayland ✅ |
| Always-on-top | ✅ | ✅ | ✅ | via XWayland ✅* |
| Posicionar janela | ✅ | ✅ | ✅ | ❌ nativo → XWayland |
| Fora da taskbar | ✅ | ✅ (sem ícone no Dock: `LSUIElement`, ver abaixo) | ✅ (`_NET_WM_STATE_SKIP_TASKBAR`) | via XWayland |

\* No GNOME/Mutter, janelas XWayland always-on-top funcionam; em alguns
compositores o foco pode trazer outra janela por cima momentaneamente — o app
reaplica o nível a cada 5 s.

## Linux

- No início, se `WAYLAND_DISPLAY` estiver definido e `SCREEN_AGENTS_WAYLAND`
  não for `1`, o app remove `WAYLAND_DISPLAY` do próprio ambiente para que o
  winit use X11/XWayland. (Sem isso, no Wayland as janelas não podem ser
  posicionadas.)
- Precisa de `libGL`/`libEGL`, `libX11`, `libxkbcommon` (presentes em qualquer desktop).
- Sem compositor (X11 puro antigo) o fundo fica preto.

## macOS

- Rodar como app de "agente" sem ícone no Dock: empacotar como `.app` com
  `LSUIElement = true` no `Info.plist` (ver `packaging/macos/Info.plist`).
- Janelas sobre apps em tela cheia exigem `NSWindowCollectionBehavior.canJoinAllSpaces`;
  não exposto pelo egui — limitação documentada (roadmap).
- Coordenadas: o egui já converte (origem no canto superior esquerdo).

## Windows

- Compilar com `windows_subsystem = "windows"` em release para não abrir console.
- Os hooks (`screen-agents.exe hook`) funcionam igual e são instalados em
  `%USERPROFILE%\.claude\settings.json`; o autostart usa a chave `Run` do registro.
- tmux não existe → mensagens só para agentes nativos (ou WSL + tmux, fora do escopo).

## Multi-monitor

v1 usa o monitor onde está a janela raiz. Pets ficam limitados a ele.
(Roadmap: área virtual com todos os monitores.)

## Build

```bash
cargo build --release
# Linux/macOS: target/release/screen-agents ; Windows: target\release\screen-agents.exe
```
