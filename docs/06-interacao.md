# Interação: painel, permissões, mensagens

## Gestos no pet

| Gesto | Ação |
|---|---|
| Passar o mouse | Balão com projeto, estado e ação atual |
| Clicar (sem arrastar) | Abre/foca a janela de **Detalhes** dessa sessão |
| Arrastar | Pet segue o mouse (esperneando); soltar ⇒ cai/é arremessado |
| Clique direito | Fixa/solta o pet no lugar (G35). Esconder: painel de controle |
| Permitir / Negar / Terminal no balão | Responde a permissão pendente |

Um clique só conta como clique se o mouse moveu < 4 px entre pressionar e soltar.
No Linux o arrasto lê a posição global do mouse direto do X11 (`src/cursor.rs`),
então passar por cima de outras janelas não "solta" nem faz o pet tremer.

## Quando o balão aparece

O balão só aparece quando vale a pena, para não ocupar espaço:

| Situação | Balão |
|---|---|
| Mouse em cima do pet | projeto, estado, ação atual e subagente |
| Pedido de permissão / esperando você | fica até ser resolvido |
| Resposta pronta (`Stop`) ou erro | início da resposta por 8 s |
| Trabalhando (lendo, editando, comandos) | não aparece |

![Permissão pelo balão](img/permissao.gif) ![Esperando você](img/esperando.gif)

## Painel

![Painel de controle](img/painel.png)

## Janela de Detalhes

- Cabeçalho: projeto, `cwd`, `session_id`, modelo, origem (terminal/tmux/nativo), estado.
- **Permissão pendente** (se houver): ferramenta, entrada completa, botões
  *Permitir*, *Negar*, *Decidir no terminal*.
- **Histórico**: últimas 200 linhas (prompts, ferramentas, respostas, erros).
- **Mensagem** (caixa de texto + Enviar), habilitada conforme o canal disponível.

## Canais de mensagem

| Origem da sessão | Como enviamos | Observação |
|---|---|---|
| **Nativa** (criada pelo app) | `claude -p "<msg>" --resume <id> --output-format stream-json --verbose` no `cwd` | Totalmente suportado; resposta aparece no histórico e no balão |
| **Terminal em tmux** (`X-Tmux-Pane` presente) | `tmux send-keys -t <pane> -l "<msg>"` + `Enter` | Vai para o prompt interativo como se você digitasse |
| **Terminal comum** | indisponível | O app explica o motivo e sugere tmux ou "Continuar como nativo" |

**Continuar como nativo**: para sessões de terminal **ociosas** e já encerradas
no terminal, o app pode retomar a conversa em modo headless (`--resume`). Fica
atrás de um aviso: se o terminal ainda estiver com a sessão aberta, as duas
cópias divergem.

## Agentes nativos

Painel → **Novo agente**: pasta de trabalho, prompt inicial, modo de permissão
(`default`, `acceptEdits`, `plan`, `bypassPermissions` — este último com aviso).

O app executa `claude -p ... --session-id <uuid> --output-format stream-json --verbose --permission-mode <modo>`.
Como em modo `-p` não existe diálogo interativo, permissões que precisariam de
confirmação passam pelo hook `PermissionRequest` → pet (se os hooks estiverem
instalados); caso contrário são negadas pelo próprio Claude Code.

Saída `stream-json` lida linha a linha:

- `{"type":"assistant", "message":{"content":[{"type":"text","text":…}|{"type":"tool_use","name":…}]}}` → log/balão
- `{"type":"result", "result":…, "is_error":…}` → `Done` ou `Error`

O pet de uma sessão nativa existe mesmo sem hooks instalados (o app cria a
sessão ao iniciar o processo); com hooks, os estados ficam mais detalhados.

## Painel de controle (janela raiz)

- Status do servidor (porta, nº de eventos recebidos, hooks instalados?).
- Botões: Instalar hooks / Remover hooks.
- Lista de sessões (cor, projeto, estado) → clicar abre Detalhes.
- Configurações: aprovar pelo pet (on/off), timeout de permissão, escala, margem do chão, pets dormem, "modo demo".
- Novo agente.
