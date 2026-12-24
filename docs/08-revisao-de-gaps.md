# Revisão de gaps

Revisão feita sobre os documentos 01–07 antes da implementação. Cada gap tem
uma decisão; os itens marcados **[resolvido]** foram incorporados ao design e
ao código, **[roadmap]** ficam para depois e **[limitação]** são restrições
conhecidas.

## Fluxo de eventos

| # | Gap | Decisão |
|---|---|---|
| G1 | Várias permissões pendentes ao mesmo tempo (agente + subagentes em paralelo) — o doc assumia uma | **[resolvido]** Fila de pendências por sessão; o balão mostra a primeira e "+N" |
| G2 | Eventos de subagentes (`agent_id` presente) mudariam o estado do pai | **[resolvido]** Com `agent_id`, o evento atualiza a atividade do mini-pet; o pai fica em `Delegating` |
| G3 | Sessão morre sem `SessionEnd` (crash, terminal fechado, kill) → pet eterno | **[resolvido]** Sem eventos por 30 min ⇒ dorme; por 3 h ⇒ removido (exceto `Waiting`) |
| G4 | Usuário aperta Esc (interrompe) — nenhum evento previsto | **[parcial]** Handler de `Interrupt` ⇒ `Idle` existe, mas o evento não é instalado (G32). Na prática o próximo `UserPromptSubmit`/`Notification(idle_prompt)` corrige o estado |
| G5 | `PermissionDenied` e `Notification(permission_prompt)` depois de responder `{}` | **[resolvido]** `PermissionDenied` vai para o log e `Error` curto; `permission_prompt` vira `Waiting` sem botões ("responda no terminal") |
| G6 | Eventos de tipos desconhecidos / campos faltando | **[resolvido]** Parse tolerante (`serde_json::Value`), evento ignorado sem erro, 200 OK |
| G7 | Hooks instalados não valem para sessões já abertas | **[limitação]** Documentado: reinicie as sessões (ou revise em `/hooks`) |
| G8 | Pets de sessões abertas antes do app iniciar | **[resolvido]** `discovery.rs`: transcripts modificados nos últimos 10 min viram pets `Idle` (best-effort; formato do transcript não é contrato) |
| G9 | Sessões nativas disparam `SessionStart` também (duplicação) | **[resolvido]** Chave única é `session_id`; nativa é criada antes com o mesmo id |

## Permissões

| # | Gap | Decisão |
|---|---|---|
| G10 | O app fecha enquanto um hook espera | **[resolvido]** Conexão cai ⇒ hook HTTP não-bloqueante ⇒ diálogo normal no terminal |
| G11 | Timeout do Claude Code menor que o do app ⇒ decisão do usuário se perde | **[resolvido]** Hook com `timeout: 120`, app no máximo 90 s (validado no config) |
| G12 | Usuário quer responder no terminal mas o diálogo não aparece enquanto o hook espera | **[resolvido]** Botão "Decidir no terminal" + timeout padrão 60 s + toggle global |
| G13 | Falsificação de eventos por processos locais | **[limitação]** Só 127.0.0.1; decisão só responde a conexões abertas pelo Claude Code. Sem autenticação na v1 |

## Interface e janelas

| # | Gap | Decisão |
|---|---|---|
| G14 | Fontes padrão do egui não têm a maioria dos emojis (🔍 ✏) | **[resolvido]** Balões usam texto/ASCII (`$`, `>`, `...`, `!`, `?`) |
| G15 | Sprites borrados em escala (filtro linear) e em HiDPI | **[resolvido]** Textura com filtro `Nearest`; escala inteira configurável |
| G16 | Janelas de pet roubando foco ao aparecer | **[resolvido]** `with_active(false)`, sem decoração, fora da taskbar |
| G17 | Balão aumenta a área que bloqueia cliques | **[resolvido]** Janela só cresce quando há balão; balões informativos somem após 4 s (exceto `Waiting`) |
| G18 | Muitos agentes ⇒ muitas janelas | **[resolvido]** Máximo de 12 pets visíveis (config); excedentes só no painel |
| G19 | Esconder um pet específico | **[resolvido]** Menu de contexto "Esconder" + reexibir no painel |
| G20 | Diferenciar clique de arrasto | **[resolvido]** Limiar de 4 px |
| G21 | Pets "perdidos" fora da tela após mudar resolução | **[resolvido]** Clamp das posições a cada frame com o tamanho atual do monitor |
| G22 | CPU com pets dormindo | **[resolvido]** Repaint a 30 fps só enquanto houver animação; dormindo ⇒ 8 fps |

## Mensagens

| # | Gap | Decisão |
|---|---|---|
| G23 | Mensagem multilinha via tmux (newline envia antes) | **[resolvido]** Newlines viram espaço no tmux |
| G24 | `claude -p --resume` em sessão ainda aberta no terminal ⇒ divergência | **[resolvido]** "Continuar como nativo" atrás de confirmação explícita |
| G25 | `claude` fora do PATH (comum em GUI no macOS) | **[resolvido]** Procura em `$SCREEN_AGENTS_CLAUDE`, PATH, `~/.local/bin`, `~/.claude/local`; erro claro no painel |
| G26 | Enviar mensagem enquanto o agente nativo ainda responde | **[resolvido]** Botão desabilitado até o processo atual terminar (fila de 1) |

## Operação

| # | Gap | Decisão |
|---|---|---|
| G27 | Duas instâncias / porta ocupada | **[resolvido]** Falha no bind ⇒ mensagem no painel e no stderr; porta via `SCREEN_AGENTS_PORT` (hooks precisam usar a mesma — `install-hooks` lê a mesma variável) |
| G28 | Instalar hooks sobrescrevendo hooks do usuário | **[resolvido]** Merge idempotente + backup + `uninstall-hooks` |
| G29 | Privacidade: prompts e comandos ficam onde? | **[resolvido]** Somente em memória; nada é gravado em disco |
| G30 | Corpo de requisição gigante (tool_input enorme) | **[resolvido]** Limite de 2 MB; textos truncados |
| G31 | Testar sem Claude Code | **[resolvido]** `--demo` cria pets em todos os estados e cicla eventos |

## Gaps encontrados nos testes de integração

| # | Gap | Decisão |
|---|---|---|
| G32 | O Claude Code instalado (testado em 2026-12-24) rejeita o evento `Interrupt` ("Unknown hook event … was ignored") apesar de estar na documentação | **[resolvido]** Removido da lista instalada; mantido o handler |
| G33 | Sem forma de inspecionar o estado do app de fora (testes, scripts) | **[resolvido]** `GET /health` devolve nº de eventos e sessões |
| G34 | No GNOME Wayland não há captura de tela sem interação → validação visual automatizada impossível | **[resolvido]** A tela inteira sai preta, mas cada janela X pode ser capturada: `ffmpeg -f x11grab -window_id <id> -i :0` (como foram feitos os GIFs em `docs/img/`) |
| G35 | Clique direito com menu de contexto não cabe numa janela de 96 px | **[resolvido]** Clique direito alterna "fixar no lugar"; esconder/mostrar fica no painel e nos detalhes |

## Gaps encontrados no uso (2026-12-24)

| # | Gap | Decisão |
|---|---|---|
| G36 | Hooks `http` mostram "connection refused" no Claude Code quando o app está fechado | **[resolvido]** Hooks `command` chamando `screen-agents hook`, que sai em silêncio se a porta estiver fechada |
| G37 | Balões a cada ferramenta ocupavam espaço demais | **[resolvido]** Balão só no hover, ao pedir algo, ou com a resposta final/erro (8 s) |
| G38 | Iniciante precisa rodar `install-hooks` e configurar autostart | **[resolvido]** O app instala hooks (e reinstala se o binário mudou de lugar) e o autostart sozinho; "Remover hooks" desliga a reinstalação |
| G39 | Janela do pet redimensionada para o balão: frame preto no XWayland e posição errada (WM ignorava o move) | **[resolvido]** Janela do pet com tamanho fixo; balão em janela própria que só aparece depois de desenhada |
| G40 | Travadas ao clicar/trocar de janela: vsync por janela (N × 16 ms) e eventos de "janela movida" gerando repaint sem fim | **[resolvido]** vsync desligado + limitador de fps (30/60/8); frame caiu de ~12 ms para ~1,6 ms, CPU de até 43% para ~8% |
| G41 | Arrastar por cima de botões de outras janelas "soltava" ou fazia o pet tremer | **[resolvido]** Durante o arrasto a posição e o botão vêm do X11 (`QueryPointer`), não da janela que se move |
| G42 | Vários pets iguais se confundem | **[resolvido]** 5 tons de corpo; cada pet novo pega o menos usado |

## Roadmap (fora da v1)

- Bordas de janelas como plataformas e escalar paredes (`climb`).
- Wayland nativo com `wlr-layer-shell` (KDE/Sway).
- Multi-monitor em área virtual única.
- macOS: aparecer sobre apps em tela cheia (`canJoinAllSpaces`).
- Mensagens para terminais fora do tmux (ex.: integração com extensões de IDE).
- Agent SDK (TypeScript/Python) como backend alternativo ao `claude -p`.
