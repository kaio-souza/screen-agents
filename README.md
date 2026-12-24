# Screen Agents

Um bichinho de pixel art na sua tela para cada sessão do **Claude Code**.
Ele anda pelo desktop, muda de animação conforme o agente lê, edita ou roda
comandos, mostra um balão quando precisa de você e deixa você **aprovar
permissões** sem voltar ao terminal.

Linux (X11 e Wayland) • macOS • Windows — binário único em Rust.

![Pets na tela](docs/img/pets.gif)

![Pedido de permissão no balão](docs/img/permissao.gif)

---

## Sumário

1. [Requisitos](#1-requisitos)
2. [Instalação passo a passo](#2-instalação-passo-a-passo)
3. [Primeiro uso](#3-primeiro-uso)
4. [Usando no dia a dia](#4-usando-no-dia-a-dia)
5. [Configurações](#5-configurações)
6. [Atualizar](#6-atualizar)
7. [Desinstalar](#7-desinstalar)
8. [Problemas comuns](#8-problemas-comuns)
9. [Personalizar a arte](#9-personalizar-a-arte)
10. [Documentação técnica](#10-documentação-técnica)

---

## 1. Requisitos

| O quê | Por quê | Como conferir |
|---|---|---|
| **Claude Code** instalado | é ele que avisa o app do que cada agente está fazendo | `claude --version` |
| **Rust** (1.85 ou mais novo) | para compilar o app | `cargo --version` |
| **git** | para baixar o código | `git --version` |
| Linux: um desktop com compositor (GNOME, KDE, XFCE…) | para o fundo dos pets ser transparente | qualquer desktop moderno já tem |
| Opcional: **tmux** | para mandar mensagens a sessões abertas no terminal | `tmux -V` |

Não tem Rust? Instale com um comando (Linux/macOS):

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
```

No Windows, baixe o instalador em <https://rustup.rs>. Depois de instalar,
**feche e abra o terminal** para o comando `cargo` passar a existir.

---

## 2. Instalação passo a passo

**Passo 1 — Baixe o código**

```bash
git clone https://github.com/kaio-souza/screen-agents.git
cd screen-agents
```

**Passo 2 — Compile e instale**

```bash
cargo install --path .
```

Isso leva alguns minutos na primeira vez e coloca o executável em
`~/.cargo/bin/screen-agents` (Windows: `%USERPROFILE%\.cargo\bin\screen-agents.exe`),
uma pasta que o instalador do Rust já põe no seu `PATH`.

> Instale assim (e não rodando direto de `target/release/`) para que o app
> fique num lugar fixo: os hooks e o "abrir ao iniciar" apontam para o
> caminho do executável.

**Passo 3 — Abra o app**

```bash
screen-agents
```

Pronto, não há mais nada para configurar. Na primeira vez o app, sozinho:

- liga-se ao Claude Code (adiciona hooks em `~/.claude/settings.json`, com
  backup do arquivo anterior);
- passa a abrir automaticamente quando você entra no computador.

O painel do Screen Agents abre e mostra o aviso
*"Hooks do Claude Code instalados…"*.

**Passo 4 — Abra (ou reinicie) o Claude Code**

Sessões que já estavam abertas **não** enxergam os hooks novos. Feche-as e
abra de novo, ou simplesmente comece uma nova:

```bash
claude
```

Um pet cai do topo da tela e fica andando pela parte de baixo. 🎉

> Quer ver antes como fica, sem usar o Claude Code? Rode
> `screen-agents --demo`: ele cria pets falsos em todos os estados.

---

## 3. Primeiro uso

| Você faz | O pet faz |
|---|---|
| Manda um prompt | pensa ("…" ou chapéu de mago) |
| O agente roda comandos | digita no laptop (às vezes com café, fones ou `</>` saindo da tela) |
| O agente lê arquivos ou pesquisa | usa a lupa (às vezes de detetive) |
| O agente edita arquivos | martela ou escreve com lápis |
| O agente pede permissão | pula e mostra um balão com botões |
| O agente terminou | comemora e mostra o início da resposta |
| Nada acontece por um tempo | anda, senta, toma café e depois dorme |

Cada pet ganha um **tom de laranja diferente**, para você não confundir
vários agentes. Subagentes aparecem como **mini-pets** ao lado do principal.

![Todas as animações](docs/img/animacoes.gif)

---

## 4. Usando no dia a dia

### Gestos

| Gesto | O que acontece |
|---|---|
| Passar o mouse | Balão com projeto, estado e ação atual |
| Arrastar | Leva o pet; soltar em movimento arremessa |
| Clique | Abre a janela de **Detalhes** da sessão |
| Clique direito | Fixa o pet no lugar (clique direito de novo para soltar) |

### Balões

O balão só aparece quando importa, para não ocupar sua tela:

- quando você passa o mouse;
- quando o agente **precisa de você** (permissão ou esperando resposta);
- por alguns segundos quando o agente **termina** ou dá **erro**.

### Aprovar permissões pelo pet

Quando o Claude Code pede permissão (ex.: rodar um comando), o pet mostra:

- **Permitir** — libera e o agente continua;
- **Negar** — recusa;
- **Terminal** — devolve a pergunta para o diálogo normal do terminal.

Se você não responder em 60 s (configurável), a pergunta volta para o
terminal. Se o app estiver fechado, nada muda: o Claude Code pergunta no
terminal como sempre.

### Janela de Detalhes

Clique num pet para ver o histórico da sessão (seus prompts, ferramentas,
respostas e erros), a permissão pendente completa e uma caixa para **mandar
mensagem** ao agente:

| Onde a sessão roda | Mensagens |
|---|---|
| Dentro do **tmux** | ✅ o texto é digitado no prompt da sessão |
| Criada pelo painel (**Novo agente**) | ✅ |
| Terminal comum | ❌ — use tmux, ou "Continuar como nativo" depois de fechar a sessão no terminal |

### Painel

O painel lista as sessões, deixa esconder/mostrar pets e criar agentes novos
(**Novo agente**: escolha a pasta, o prompt e o modo de permissão).

![Painel](docs/img/painel.png)

Fechar o painel encerra o app. Os pets somem sozinhos quando a sessão termina
(ou depois de 3 h sem nenhum sinal dela).

---

## 5. Configurações

No painel, abra **Configurações**:

| Opção | Padrão | O que faz |
|---|---|---|
| Aprovar permissões pelo pet | ligado | desligado ⇒ toda permissão vai direto para o terminal |
| Timeout da permissão | 60 s | quanto tempo o pet espera sua resposta |
| Escala | 2,5 | tamanho dos pets (32 px × escala) |
| Margem do chão | 48 px | espaço para a barra de tarefas / dock |
| Máximo de pets | 12 | excedentes ficam só no painel |
| Pets dormem quando ociosos | ligado | |
| Abrir ao iniciar a sessão | ligado | abre o app quando você entra no computador |

As configurações ficam em `~/.config/screen-agents/config.json`
(macOS: `~/Library/Application Support/screen-agents/`, Windows: `%APPDATA%\screen-agents\`).

Variáveis de ambiente (opcionais):

| Variável | Para quê |
|---|---|
| `SCREEN_AGENTS_PORT` | trocar a porta local (padrão 47777) |
| `SCREEN_AGENTS_ASSETS` | usar outra pasta de sprites |
| `SCREEN_AGENTS_CLAUDE` | caminho do executável `claude`, se não estiver no `PATH` |
| `SCREEN_AGENTS_PROFILE=1` | imprime o tempo de cada frame (diagnóstico) |

---

## 6. Atualizar

```bash
cd screen-agents
git pull
cargo install --path .
```

Feche o app (fechando o painel) e abra de novo com `screen-agents`.

---

## 7. Desinstalar

1. No painel, clique em **Remover hooks** (ou rode `screen-agents uninstall-hooks`).
   Só as entradas do Screen Agents saem do `settings.json`; seus outros hooks ficam.
2. Em **Configurações**, desmarque **Abrir ao iniciar a sessão**.
3. Feche o app e remova o executável:

   ```bash
   cargo uninstall screen-agents
   ```

4. (Opcional) Apague as configurações: `rm -r ~/.config/screen-agents`.

---

## 8. Problemas comuns

**Nenhum pet aparece**
1. O app está aberto? O painel "Screen Agents" deve estar visível (ou rode `screen-agents`).
2. Você reiniciou a sessão do Claude Code depois de instalar? Sessões antigas não mandam eventos.
3. Confira se o app está recebendo eventos:
   ```bash
   curl localhost:47777/health
   ```
   `"events"` deve aumentar enquanto o agente trabalha.
4. No painel, veja se aparece "Hooks: instalados".

**Erro de porta no painel ("Servidor: …")**
Outra cópia do app já está aberta (por exemplo, a do "abrir ao iniciar").
Feche uma delas. Se a porta 47777 for usada por outro programa, defina
`SCREEN_AGENTS_PORT` **no ambiente do sistema** (para o app e para o Claude Code
enxergarem o mesmo valor).

**Pets com fundo preto (Linux)**
Seu desktop está sem compositor. Ative os efeitos/compositor do seu ambiente gráfico.

**macOS: "claude não encontrado" ao mandar mensagens**
Apps abertos pelo Finder não herdam o `PATH` do terminal. Defina
`SCREEN_AGENTS_CLAUDE` com o caminho de `which claude`.

**Mudei o executável de lugar**
Abra o app de novo: ele percebe e atualiza os hooks e o "abrir ao iniciar".

**Prefiro responder permissões no terminal**
Desligue *Aprovar permissões pelo pet* em Configurações.

---

## 9. Personalizar a arte

Os sprites ficam em `assets/` (`spritesheet.png` + `animations.json`) e são
lidos ao abrir o app — dá para trocar sem recompilar. Para gerar de novo o
mascote padrão:

```bash
screen-agents gen-sprites assets
```

Cada animação pode ter **variantes** (`typing@2`, `typing@3`…) que o app sorteia.
Formato completo em [docs/05-sprites.md](docs/05-sprites.md).

---

## 10. Documentação técnica

1. [Visão geral](docs/01-visao-geral.md)
2. [Arquitetura](docs/02-arquitetura.md)
3. [Hooks](docs/03-hooks.md)
4. [Estados e animações](docs/04-estados-e-animacoes.md)
5. [Sprites](docs/05-sprites.md)
6. [Interação](docs/06-interacao.md)
7. [Plataformas](docs/07-plataformas.md)
8. [Revisão de gaps](docs/08-revisao-de-gaps.md)

### Desenvolvimento

```bash
cargo test                          # modelo, física, sprites, merge de hooks
cargo run --release -- --demo       # pets falsos em todos os estados
curl localhost:47777/health         # estado do app em JSON
```

Comandos do executável:

```
screen-agents                  abre o app
screen-agents --demo           abre com pets de demonstração
screen-agents gen-sprites DIR  gera o spritesheet padrão
screen-agents hooks-snippet    mostra a configuração de hooks
screen-agents install-hooks    instala os hooks manualmente
screen-agents uninstall-hooks  remove os hooks
```

---

## Aviso

Projeto de fã, **não oficial** e sem afiliação com a Anthropic. "Claude" e o
mascote do Claude Code são marcas da Anthropic; a arte daqui é uma
reinterpretação desenhada em código (`src/sprites.rs`).
