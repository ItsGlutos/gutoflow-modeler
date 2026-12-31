# Ícone oficial por tema (claro/escuro) — desenho

## Intenção

Usar o ícone oficial do GutoFlow no programa e no instalador, escolhendo a
versão de acordo com o tema ativo: no tema claro, o ícone de fundo amarelo com
símbolo escuro; no tema escuro, o de fundo escuro com símbolo amarelo. O
símbolo tem contraste de ~7,9:1 contra o fundo nos dois casos, acima da WCAG
(3:1 para gráficos e 7:1 para texto).

## Abordagens consideradas

1. **PNGs oficiais embutidos + texturas do egui (escolhida).** Os dois PNGs
   oficiais (256 px, derivados dos arquivos de 1024 px) entram no binário via
   `include_bytes!`. A barra superior desenha a textura do tema ativo; a janela
   e a taskbar recebem `IconData` do mesmo tema, trocando por
   `ViewportCommand::Icon` ao alternar. O instalador usa o `.ico` oficial
   escuro (tema padrão).
2. Manter o desenho procedural e apenas recolorir por tema. Não atende ao
   pedido de usar o ícone oficial.
3. Carregar imagens de disco em tempo de execução. Cria dependência de arquivos
   externos e caminhos de instalação; o app é um executável único.

## Escopo

- Barra superior (logotipo do canto esquerdo) nos dois temas.
- Ícone da janela/taskbar na abertura (segue `config.json`) e ao alternar o
  tema pelo botão ou Ctrl+Shift+L.
- Instalador: `installer/gutoflow.ico` passa a ser o `.ico` oficial escuro para
  Setup, atalhos, associação `.bpm` e desinstalador. O Windows não alterna
  ícone de atalho por tema; o escuro combina com o tema padrão.
- Testes de interface verificando o asset/textura correto e o comando de
  ícone da janela na troca de tema.
- Documentação (`README.md`, `AGENTS.md`, `CHANGELOG.md`, `docs/ROADMAP.md`),
  capturas oficiais e validação com `scripts\check.ps1` e
  `scripts\build-installer.ps1`.

## Fora de escopo

- Embutir recurso de ícone no `.exe` (continua usando o `.ico` do instalador
  nos atalhos), salvo se necessário para o pedido.
- Ícone temático em atalhos do Windows (limitação do shell).
- Outras telas além da barra superior e do ícone da janela.
