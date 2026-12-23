# Roteiro de melhorias — GutoFlow Modeler

Guia curto para o próximo agente decidir o que fazer depois. As prioridades devem ser
confirmadas com a pessoa (veja as perguntas em aberto no `AGENTS.md`, seção 12).

## Estado atual (22/12/2026)

- **Edição:** 12 tipos de elementos BPMN, raias, abas com desfazer/refazer, criação
  encadeada a partir de um elemento, conexões com trajetos ajustáveis, Precisão com
  replanejamento de setas, alinhamento magnético, exclusão arrastando para a paleta e
  modo turbo.
- **Visualização:** temas claro e escuro, com preenchimento chapado por categoria no tema
  claro, além do modo apresentação somente leitura com barras que aparecem nas bordas.
- **Arquivos:** projeto nativo `.bpm` (JSON legível), leitura de `.gflow` e `.fluxo`
  antigos, exportações `.gflow`, BPMN 2.0, SVG, PNG, JPG, PDF e CSV, cópia de segurança
  `.bak`, autosave e histórico de versões.
- **Qualidade:** 40 testes automáticos e `scripts\check.ps1` cobrindo formatação, Clippy,
  testes, build, `--screenshot` e `--screenshot-presentation`.
- **Publicação:** o repositório é público, mas ainda não há release, tag, instalador nem
  pacote pronto para download. As mudanças desde a 0.2.0 estão em "Não lançado" no
  `CHANGELOG.md`.

## Primeiro: ouvir quem usa

1. Pedir para a pessoa abrir um fluxo real dela e usar por alguns minutos no editor e no
   modo apresentação; anotar o que faltou, o que ficou confuso e o que foi mais lento que
   o esperado.
2. Mostrar as novidades ainda não lançadas (projeto `.bpm`, exportações JPG e PDF, tema
   claro com preenchimento chapado, Precisão e modo apresentação) e perguntar quais delas
   realmente entram no uso do dia a dia.
3. Perguntar quais formatos de salvamento e exportação ela usa de fato (`.bpm`, `.gflow`,
   BPMN, SVG, PNG, JPG, PDF, CSV, cópia, versões, autosave) e se precisa de nuvem.
4. Perguntar o tamanho típico dos diagramas (dezenas ou centenas de elementos) para
   calibrar o modo turbo e os testes de carga.

## Candidatos de alto valor

- **Publicar a próxima versão:** definir o número (o `Cargo.toml` ainda está em 0.2.0),
  fechar a seção "Não lançado" do `CHANGELOG.md`, criar a tag e um release com as capturas
  oficiais, um zip do executável de release, instruções de uso e o aviso de licenças.
  Decidir também se o titular fica como "ItsGlutos" ou com nome completo/instituição.
- **Abrir por duplo clique (Windows):** associar `.bpm` (e, por compatibilidade,
  `.gflow`/`.fluxo`) ao executável, aceitar o caminho do arquivo como argumento
  posicional na linha de comando e embutir um ícone no `.exe` (recurso do Windows) +
  instalador simples.
- **Salvar em nuvem:** OneDrive/SharePoint ou Google Drive (exigem autenticação e rede;
  só fazer se a pessoa pedir).
- **Fluxo de aprovação visual:** já existe o painel Verificar; acrescentar sugestões de
  correção com um clique (ex.: "adicionar evento de fim").
- **Modelos prontos:** biblioteca de processos-modelo (compras, férias, atendimento) além
  do exemplo embutido.
- **Mais BPMN:** grupos, anotações de texto ligadas a elementos, pools separados,
  marcadores de evento, exportação BPMN com metadados de documentação por elemento.
- **Acessibilidade e teclado:** navegação por Tab entre painéis, tamanho de fonte
  ajustável, atalhos para alternar abas (Ctrl+Tab / Ctrl+W) e para abrir os menus pelo
  teclado.

## Qualidade, desempenho e manutenção

- Teste de carga também no desenho com centenas de conexões visíveis simultaneamente
  (medindo o quadro completo, não só o modelo).
- Testes de interface para salvar/carregar usando um diretório temporário (hoje os
  diálogos nativos do sistema não são automatizados).
- Geração automática das capturas oficiais (`docs/screenshot.png`,
  `docs/screenshot-light.png` e `docs/presentation.png`) com `APPDATA` temporário e
  validação de tamanho/dimensões, para reduzir o roteiro manual descrito no `AGENTS.md`.
- Limpeza automática das pastas temporárias criadas pelos testes
  (`gutoflow-modeler-tests-appdata-*` e `gutoflow-modeler-tests-*` em `%TEMP%`), que hoje
  ficam para trás e só são removidas manualmente.
- Perfis de release para Windows (`cargo build --release`, conferir tamanho do `.exe` com
  `strip`/LTO) e um roteiro de publicação (zip + atalho + README curto para quem não
  programa).
