# Integração com o Claude Code (hooks)

Referência: https://code.claude.com/docs/en/hooks

## Por que hooks `type: "command"` com o próprio binário

Cada evento roda `"<caminho>/screen-agents" hook`, que lê o JSON do stdin,
repassa por HTTP para `127.0.0.1:47777/hook` e imprime a resposta (usada no
`PermissionRequest`). Se o app **não estiver rodando**, o comando sai com
código 0 sem saída — o Claude Code segue normalmente, sem mensagens de erro.

A primeira versão usava hooks `type: "http"`, mas com o app fechado o Claude
Code exibia "connection refused" a cada evento (G36). O repasse leva ~8 ms.

## Eventos usados

| Evento | Campos que usamos | Efeito no pet |
|---|---|---|
| `SessionStart` | `session_id`, `cwd`, `source`, `model` | Cria o pet (cai do topo) |
| `UserPromptSubmit` | `prompt` | Estado `thinking`; log "você: …" |
| `PreToolUse` | `tool_name`, `tool_input` | Estado conforme a ferramenta (tabela abaixo) |
| `PostToolUse` | `tool_name` | Volta a `thinking` |
| `PostToolUseFailure` | `tool_name`, `error` | Estado `error` por alguns segundos |
| `PermissionRequest` | `tool_name`, `tool_input` | Estado `waiting`; balão com ✅/❌ — **bloqueante** |
| `Notification` | `notification_type`, `message` | `permission_prompt` → `waiting`; `idle_prompt` → `idle` |
| `SubagentStart` | `agent_id`, `agent_type` | Mini-pet aparece |
| `SubagentStop` | `agent_id` | Mini-pet some |
| `Stop` | `last_assistant_message` | Estado `done` (comemora), log da resposta |
| `StopFailure` | — | Estado `error` |
| `Interrupt` | — | Estado `idle`. **Não instalado**: a versão atual do Claude Code rejeita esse evento (ver G32); o handler existe para versões futuras |
| `PermissionDenied` | `tool_name` | Log + `error` curto |
| `SessionEnd` | `reason` | Pet vai embora andando e é removido |

Campos comuns a todos: `session_id`, `transcript_path`, `cwd`, `hook_event_name`.
Eventos desconhecidos são ignorados (compatibilidade futura).

### Ferramenta → estado

| `tool_name` | Estado | Animação |
|---|---|---|
| `Bash`, `BashOutput`, `KillShell` | `bash` | digitando |
| `Read`, `Glob`, `Grep`, `LS`, `NotebookRead` | `reading` | lupa/livro |
| `Edit`, `Write`, `MultiEdit`, `NotebookEdit` | `editing` | martelando |
| `WebFetch`, `WebSearch` | `reading` | lupa |
| `Task`, `Agent` | `delegating` | assobia (mini-pet aparece no `SubagentStart`) |
| `mcp__*` e outras | `working` | digitando |

## Configuração gerada

**Não é preciso rodar nada**: ao abrir, o app instala os hooks se eles não
existirem ou se apontarem para outro caminho do binário (G38), com backup
`settings.json.bak-<timestamp>`. `screen-agents hooks-snippet` mostra o
resultado, e `install-hooks` / `uninstall-hooks` continuam disponíveis.

```json
{
  "hooks": {
    "SessionStart":      [{ "hooks": [{ "type": "command", "command": "\"/caminho/screen-agents\" hook #screen-agents", "timeout": 3 }] }],
    "PermissionRequest": [{ "hooks": [{ "type": "command", "command": "\"/caminho/screen-agents\" hook #screen-agents", "timeout": 120 }] }]
    // ... demais eventos iguais ao primeiro
  }
}
```

- O comentário `#screen-agents` marca as nossas entradas (o shell o ignora).
- `timeout` curto (3 s) nos eventos informativos: se o app travar, o Claude Code
  não espera.
- `PermissionRequest` usa timeout maior que o do app (padrão do app: 60 s) para
  que o **app** responda "sem decisão" antes de o Claude Code desistir.
- O pane `$TMUX_PANE` é lido do ambiente pelo `hook` e enviado no header
  `X-Tmux-Pane`.
- A instalação é **idempotente**: nossas entradas (inclusive as antigas `http`)
  são substituídas, as demais são preservadas.
- **Remover hooks** no painel (ou `uninstall-hooks`) remove só as nossas
  entradas e desliga a reinstalação automática.

## Protocolo de permissão

1. `PermissionRequest` chega → o servidor cria `PendingPermission { id, tool, resumo }`.
2. Se "Aprovar pelo pet" estiver **desligado**, responde `{}` imediatamente
   (o Claude Code mostra o diálogo normal no terminal).
3. Se ligado, espera até `permission_timeout_s` pela decisão do usuário:
   - ✅ → `{"hookSpecificOutput":{"hookEventName":"PermissionRequest","decision":{"behavior":"allow"}}}`
   - ❌ → `{"hookSpecificOutput":{"hookEventName":"PermissionRequest","decision":{"behavior":"deny","message":"Negado pelo usuário via Screen Agents"}}}`
   - "Decidir no terminal" ou timeout → `{}` (o diálogo aparece no terminal)
4. A pendência é removida em qualquer caso.

> Enquanto o hook está esperando, o diálogo do terminal **não** aparece. Por isso
> o timeout padrão é moderado e existe o botão "Decidir no terminal".

## Segurança

- O servidor escuta **somente em 127.0.0.1**.
- Qualquer processo local pode mandar eventos falsos. Para permissões isso não
  é um risco de escalonamento (o pet só *responde* a um hook que o próprio
  Claude Code abriu; um evento falso não tem para onde enviar a decisão).
- Conteúdo de `tool_input` é tratado como texto (truncado a 300 caracteres no
  balão, 4 KB no log).
