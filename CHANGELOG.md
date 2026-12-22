# Changelog

Todas as mudanças visíveis para quem usa o GutoFlow Modeler ficam registradas aqui.
O formato segue [Keep a Changelog](https://keepachangelog.com/pt-BR/1.1.0/) e a versão
segue [Versionamento Semântico](https://semver.org/lang/pt-BR/).

## [Não lançado]

### Adicionado

- **Licenças abertas de recurso educacional aberto (REA):** código sob MIT (`LICENSE`,
  campo `license` no `Cargo.toml` e linha SPDX nos arquivos de `src/` e `scripts/`),
  documentação sob CC BY 4.0 com o texto legal em português (`LICENSE-DOCS.md`) e avisos
  de terceiros com as licenças de todos os pacotes e das fontes embutidas
  (`THIRD_PARTY_NOTICES.md`, refeito por `scripts/third-party.ps1`).
- Seção "Licença e uso como recurso educacional aberto (REA)" no `README.md` e regras de
  licença no `AGENTS.md`.
- **Repositório público:** <https://github.com/ItsGlutos/gutoflow-modeler>, com o código
  sob MIT e a documentação sob CC BY 4.0.

### Mudado

- Projeto movido para `C:\opencode\gutoflow-modeler`, agora com o repositório git na
  raiz (antes o código ficava numa subpasta `app`); comandos e guias atualizados.

## [0.2.0] — 21/12/2026

### Mudado

- Aplicativo renomeado de **Fluxo Modeler** para **GutoFlow Modeler**: título da janela,
  marca na barra superior ("GutoFlow · MODELADOR BPMN"), janela "Sobre", aviso de saída,
  textos de ajuda, executável (`gutoflow-modeler`) e pasta de dados (`%APPDATA%\GutoFlowModeler`).
- Projetos novos passam a ser gravados com o formato `gutoflow-modeler` e a extensão
  `.gflow`; o BPMN exportado usa o namespace `http://gutoflow.local/bpmn`.
- Tema e código reorganizados para servirem de base de manutenção: formatação padronizada
  (`cargo fmt`) e zero avisos no `cargo clippy --all-targets -- -D warnings`.

### Adicionado

- **Compatibilidade com a versão anterior:** projetos `.fluxo` (formato `fluxo-modeler`)
  continuam abrindo e podem ser salvos normalmente; preferências em
  `%APPDATA%\FluxoModeler\config.json` são migradas na primeira execução; autosaves
  antigos (`autosave.fluxo`) ainda são oferecidos para recuperação.
- **Ambiente para agentes de código:** `AGENTS.md` (guia de passagem completo),
  `README.md`, `docs/ROADMAP.md`, `docs/screenshot.png`, `CHANGELOG.md`,
  `scripts/check.ps1` (formatação + análise estática + testes + build + captura real),
  `.gitignore`, `.gitattributes`, `.editorconfig` e repositório git inicializado.
- Teste automático cobrindo leitura de projetos `.fluxo` antigos, recuperação de autosave
  antigo e preferências da versão anterior.

### Corrigido

- Avisos de futura incompatibilidade de tipos numéricos (`f32`) e avisos do Clippy
  eliminados; nenhum comportamento visual ou de edição foi alterado.

## [0.1.0] — 20/12/2026

### Adicionado

- Primeira versão do editor BPMN (então chamado Fluxo Modeler): paleta com 12 elementos,
  raias, conexões, abas, desfazer/refazer, atalhos, painel de propriedades, verificação de
  pendências, histórico de versões, minimapa, modo turbo e diagrama de exemplo.
- Salvamento em projeto próprio (com cópia `.bak`), cópia, versões, autosave com
  recuperação, exportação em BPMN 2.0, SVG, PNG e CSV, e abertura de BPMN externo.
- Captura de tela por linha de comando (`--screenshot`) e exportação direta (`--export-png`).
- 13 testes automáticos (4 de arquivos/regras e 9 de interface sem janela).
