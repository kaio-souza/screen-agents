# Screen Agents

Bichinhos na tela (estilo Shimeji) para cada agente do **Claude Code**. Eles
andam sozinhos, podem ser arrastados e arremessados, mudam de animação conforme
o que o agente faz, mostram balões com a ação atual, deixam você **aprovar
permissões** e **mandar mensagens**.

Windows • macOS • Linux (X11 e Wayland via XWayland). Binário único em Rust.

> Shimeji para o Claude Code: um bichinho na tela para cada agente.

![Pets na tela](docs/img/pets.gif)

![Pedido de permissão no balão](docs/img/permissao.gif)

## Começo rápido

```bash
cargo build --release
./target/release/screen-agents
```

Pronto. Na primeira execução o app sozinho:
- instala os hooks no `~/.claude/settings.json` (com backup);
- passa a abrir junto com a sessão (desligue em **Configurações → Abrir ao iniciar a sessão**).

Abra (ou reinicie) uma sessão do Claude Code e o pet aparece. Se o app estiver
fechado, o Claude Code segue normalmente, sem erros.

Para testar sem Claude Code: `screen-agents --demo`. Para remover os hooks:
botão **Remover hooks** no painel (ou `screen-agents uninstall-hooks`).

## Usando

| Gesto | Ação |
|---|---|
| Arrastar | Leva o pet; soltar em movimento arremessa |
| Clique | Abre detalhes: histórico, permissões, mensagem |
| Clique direito | Fixa/solta o pet no lugar |
| Permitir / Negar / Terminal no balão | Responde ao pedido de permissão |

**Mensagens** funcionam para agentes criados pelo painel ("Novo agente") e
para sessões rodando dentro do **tmux**. Sessões de terminal comum podem ser
"continuadas como nativas" depois de fechadas no terminal.

## Arte

O pet é um mascote laranja em pixel art, desenhado por um gerador procedural
(`screen-agents gen-sprites`). Cada situação tem variantes sorteadas (laptop,
laptop + café, fones, `</>`, mago, detetive…) e cada pet ganha um tom de corpo
diferente para não se confundirem.

![Todas as animações](docs/img/animacoes.gif)

Formato e como redesenhar: [docs/05-sprites.md](docs/05-sprites.md).

## Documentação

1. [Visão geral](docs/01-visao-geral.md)
2. [Arquitetura](docs/02-arquitetura.md)
3. [Hooks](docs/03-hooks.md)
4. [Estados e animações](docs/04-estados-e-animacoes.md)
5. [Sprites](docs/05-sprites.md)
6. [Interação](docs/06-interacao.md)
7. [Plataformas](docs/07-plataformas.md)
8. [Revisão de gaps](docs/08-revisao-de-gaps.md)

## Desenvolvimento

```bash
cargo test                       # modelo, física, sprites, merge de hooks
curl localhost:47777/health      # estado do app em JSON
```

## Aviso

Projeto de fã, **não oficial** e sem afiliação com a Anthropic. "Claude" e o
mascote do Claude Code são marcas da Anthropic; a arte daqui é uma
reinterpretação desenhada em código (`src/sprites.rs`).
