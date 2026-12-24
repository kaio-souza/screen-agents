# Estados, comportamento e animações

O pet tem **duas camadas de estado**:

1. **Estado do agente** (`AgentState`) — vem dos hooks: o que o Claude está fazendo.
2. **Estado do corpo** (`Body`) — física + intenção atual: o que o bichinho está fazendo na tela.

O estado do agente define *quais intenções são prováveis*. A física e a
interação do usuário (arrastar) têm prioridade sobre tudo.

## Estados do agente

| `AgentState` | Origem | Balão | Duração |
|---|---|---|---|
| `Idle` | `SessionStart`, `Interrupt`, `Notification(idle_prompt)` | — | até próximo evento |
| `Thinking` | `UserPromptSubmit`, `PostToolUse` | "…" | até próximo evento |
| `Bash` | `PreToolUse(Bash)` | `$ comando` | até `PostToolUse` |
| `Reading` | `PreToolUse(Read/Grep/...)` | `> arquivo/padrão` | até `PostToolUse` |
| `Editing` | `PreToolUse(Edit/Write)` | `* arquivo` | até `PostToolUse` |
| `Working` | outras ferramentas | nome da ferramenta | até `PostToolUse` |
| `Delegating` | `PreToolUse(Task/Agent)` | "delegando…" | até `PostToolUse` |
| `Waiting` | `PermissionRequest`, `Notification(permission_prompt)` | pergunta + botões | até decisão/próximo evento |
| `Error` | `PostToolUseFailure`, `StopFailure`, `PermissionDenied` | "deu ruim" | 4 s → `Thinking` |
| `Done` | `Stop` | resumo da resposta | 3 s comemorando → `Idle`; dorme após 120 s em `Idle` |
| `Leaving` | `SessionEnd` | "tchau!" | anda até sair da tela → removido |

## Corpo: física

- Gravidade 1800 px/s², velocidade terminal 1400 px/s.
- Chão: `monitor_h - floor_margin`; paredes: `0` e `monitor_w - largura_pet`.
- Ao arremessar: velocidade = média das últimas posições do arrasto; quica
  nas paredes com restituição 0.4; atrito no chão.
- Queda de mais de ~400 px → animação `fall`, ao tocar o chão tremidinha (`land`, reaproveita `jump` frame 0).

## Corpo: intenções (cérebro)

A cada 2–6 s (ou quando a intenção atual termina) o cérebro sorteia uma
intenção, com pesos dependentes do `AgentState`:

| AgentState | Intenções (peso) |
|---|---|
| Idle | wander 5, sit 3, look 2, idle 2 (após 120 s: sleep 10) |
| Thinking | pace 6, think 4 |
| Bash / Working | work 10 |
| Reading | read 7, wander-lento 3 |
| Editing | edit 10 |
| Delegating | wave 3, think 7 |
| Waiting | run_to_center 4, jump 6 (sempre visível; não dorme) |
| Error | error 10 |
| Done | celebrate 10 (uma vez), depois Idle |
| Leaving | exit (anda para a borda mais próxima) |

Prioridade: `Dragged` > `Falling` > reação a evento (ex.: celebrar) > intenção sorteada.

### Interação entre pets

Quando dois pets andando ficam a menos de 40 px um do outro, ambos param,
viram um para o outro e acenam (`wave`) por 1,5 s. Cooldown de 20 s por par.

## Tabela de animações

| Animação | Frames | FPS | Loop | Uso |
|---|---|---|---|---|
| `idle` | 4 | 4 | sim | parado, respirando |
| `walk` | 6 | 10 | sim | andando/pace/exit |
| `sit` | 2 | 2 | sim | sentado |
| `sleep` | 4 | 2 | sim | dormindo (zZz) |
| `fall` | 2 | 8 | sim | caindo |
| `dragged` | 4 | 10 | sim | sendo arrastado (esperneando) |
| `think` | 4 | 4 | sim | pensando |
| `typing` | 4 | 12 | sim | Bash/Working |
| `read` | 4 | 4 | sim | Reading |
| `edit` | 4 | 8 | sim | Editing |
| `wave` | 4 | 8 | sim | cumprimento/delegando |
| `jump` | 4 | 8 | sim | Waiting (chamando atenção) |
| `celebrate` | 6 | 10 | não | Done |
| `error` | 4 | 6 | sim | Error |
| `look` | 4 | 3 | não | olha para os lados |

Os sprites olham para a **direita**; o app espelha horizontalmente para andar à esquerda.

## Identidade visual por sessão

- **Tom do corpo**: cada pet novo recebe o tom de laranja menos usado entre os
  pets na tela (5 tons, do mais escuro ao mais claro), para vários agentes não
  se confundirem. A cor do projeto (hash do `cwd`) continua no painel.
- **Variantes**: cada animação pode ter variantes `nome@N`, sorteadas a cada
  troca (ver [05-sprites](05-sprites.md)).

![Pets em estados diferentes](img/pets.gif)
- **Nome**: nome da pasta do `cwd`, mostrado no hover e no painel.
- **Mini-pets** (subagentes): mesmo sprite em escala 1,5× (metade), seguem o pai.
