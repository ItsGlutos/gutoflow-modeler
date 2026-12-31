# AGENTS.md — guia de passagem do GutoFlow Modeler

Este arquivo é para qualquer agente de código (ou pessoa) que for assumir o
**GutoFlow Modeler** daqui em diante. Leia até o fim antes de mexer no código.
Ele explica o que é o programa, como rodar, onde está cada coisa, o que não pode
quebrar e quais são as armadilhas conhecidas.

---

## 1. Em uma frase

Editor de processos **BPMN 2.0** para desktop em **Rust + eframe/egui 0.31**, com
interface em português, executável único, edição sem rede, com projeto nativo `.bpm`,
importação de `.bpm` do Bizagi Modeler, exportação para `.gflow` / BPMN 2.0 / SVG / PNG /
JPG / PDF / CSV, autosave,
recuperação, histórico de versões, temas claro/escuro, Precisão e modo apresentação
somente leitura, instalador para Windows e atualização pelo GitHub Releases.

- Versão atual: **0.6.1** (`Cargo.toml`).
- Crate/binário: `gutoflow-modeler` (crate de binário único, sem `lib.rs`; os módulos
  ficam declarados em `src/main.rs`).
- Não existe dependência de tempo de execução além do Windows e do próprio `.exe`; a
  única rede é a verificação opcional de atualizações no GitHub.
- É um projeto de **código aberto**: código sob **MIT** e documentação sob
  **CC BY 4.0**, titular **ItsGlutos** (veja `LICENSE`, `LICENSE-DOCS.md` e
  `THIRD_PARTY_NOTICES.md`).

## 2. Regras de ouro (não negociáveis)

1. **Alterações só dentro deste repositório.** O projeto fica em
   `C:\opencode\gutoflow-modeler`, com o repositório git na raiz. As pastas vizinhas de
   `C:\opencode\` pertencem a outros projetos e não devem ser tocadas.
2. **Clean room:** nunca abra, liste, leia, execute nem descompile o Bizagi Modeler
   original (`...\Programs\Bizagi\Bizagi Modeler\`) nem a pasta dele. A tela foi
   reconstruída a partir do pedido da pessoa e de práticas usuais de BPMN.
3. **Nunca inicie servidores de desenvolvimento, `cargo watch` ou processos que não
   terminam.** Este app é um executável de janela; build, testes e `--screenshot` terminam sozinhos.
4. **`--screenshot <arquivo.png>` tem de continuar funcionando.** É assim que a
   verificação automática externa tira a foto do app:
   - modo não assistido: janela sem foco (`ViewportBuilder::with_active(false)`), no
     Windows com `WindowLevel::AlwaysOnBottom`, no macOS com
     `with_activate_ignoring_other_apps(false)` (veja `src/main.rs`);
   - desenha ~120 quadros (`ShotState.frames >= 120`), pede a captura, salva o PNG e sai;
   - uma captura em branco ou um app que não fecha contam como falha.
   - `--export-png <arquivo.png>`, `--export-jpg <arquivo.jpg>` são outros modos assistidos
     (exportam só o diagrama, fundo claro); `--export-pdf <arquivo.pdf>` exporta o
     diagrama de exemplo em PDF vetorial e sai sem abrir janela.
   - `--screenshot-presentation <arquivo.png>` usa o mesmo modo assistido já dentro do modo
     apresentação; `scripts\check.ps1` confere essa captura além da captura normal.
5. **Textos vistos pela pessoa são em português do Brasil**, com voz direta e sem
   jargão técnico (o menu "Ajuda → Atalhos e dicas" é o tom de referência).
6. **Compatibilidade de arquivos:** o projeto nativo novo usa `.bpm`, mas tudo o que as
   versões 0.2 (`.gflow`) e 0.1 (`.fluxo`, formato `fluxo-modeler`,
   `%APPDATA%\FluxoModeler\`) gravavam tem de continuar abrindo, inclusive autosaves
   (`autosave.bpm`, `autosave.gflow`, `autosave.fluxo`). Não renomeie nem apague os
   caminhos "legacy" em `io.rs`; o pacote multiabas novo usa `autosave-tabs.bpm`.
7. **Portão de qualidade:** antes de considerar qualquer mudança pronta, rode
   `powershell -ExecutionPolicy Bypass -File scripts\check.ps1` e ele tem de terminar com
   "Tudo certo". Isso inclui `cargo fmt --check`, `cargo clippy --locked --all-targets -- -D warnings`,
   `cargo test --locked` e duas capturas reais (`--screenshot` e `--screenshot-presentation`).
   O instalador também precisa compilar com `scripts\build-installer.ps1`.
   Leia `SECURITY.md` e mantenha `docs/SECURITY-AUDIT.md` atualizado quando mexer em
   parsers, arquivos, atualizador, instalador ou workflow.
8. **Dependências:** pense duas vezes antes de adicionar uma. O app é intencionalmente
   leve (9 dependências diretas; a nona é `zip`, usada para ler os pacotes do Bizagi).
   As dependências diretas ficam fixadas com `=` nas versões exatas do `Cargo.lock`.
   Se adicionar, fixe a versão no `Cargo.toml`, rode os testes e explique no commit por
   que ela vale o peso.
9. **Licenças:** não remova `LICENSE` (MIT), `LICENSE-DOCS.md` (CC BY 4.0) nem
   `THIRD_PARTY_NOTICES.md`. Código novo entra sob MIT (mantenha a linha
   `SPDX-License-Identifier: MIT` no topo dos arquivos); documentação entra sob CC BY 4.0.
   Só aceite dependência ou arquivo de terceiros com licença compatível (MIT, Apache-2.0,
   BSD, ISC, Zlib; OFL/UFL para fontes) e registre a origem. Depois de mudar
   `Cargo.toml`/`Cargo.lock`, rode `scripts\third-party.ps1` e versione o
   `THIRD_PARTY_NOTICES.md` atualizado. Nunca copie imagem, ícone, texto ou código de
   terceiros (muito menos do Bizagi) sem licença e registro; o ícone oficial do GutoFlow
   fica em `assets/` e `installer/gutoflow.ico`, e os ícones dos elementos BPMN são
   desenhados por código. **REA** neste repositório é apenas a sigla da skill/MCP
   `reverse-engineer-anything` (seção 8); não descreva o GutoFlow Modeler como
   "recurso educacional aberto" nem use REA como selo do projeto.

## 3. Comandos (executar na raiz do repositório, `C:\opencode\gutoflow-modeler`)

```powershell
cargo run                              # abre o app (build debug)
cargo run -- --screenshot shots\now.png   # captura de tela e sai
cargo test                             # 86 testes automáticos
cargo run -- --screenshot-presentation shots\apresentacao.png   # captura do modo apresentação
cargo test large_diagram               # só o teste de carga (600 elementos)
cargo build                            # target\debug\gutoflow-modeler.exe
cargo build --release                  # target\release\gutoflow-modeler.exe (sem console)
cargo clippy --all-targets -- -D warnings
cargo fmt
powershell -ExecutionPolicy Bypass -File scripts\check.ps1   # tudo acima + captura
powershell -ExecutionPolicy Bypass -File scripts\check.ps1 -SkipScreenshots  # só fmt, Clippy, testes e build (CI sem OpenGL 2.0)
powershell -ExecutionPolicy Bypass -File scripts\build-installer.ps1  # instalador + SHA256SUMS.txt em dist\installer
powershell -ExecutionPolicy Bypass -File scripts\release-notes.ps1 -Version 0.6.1  # notas a partir do CHANGELOG
powershell -ExecutionPolicy Bypass -File scripts\third-party.ps1  # refaz THIRD_PARTY_NOTICES.md (após mudar Cargo.lock)
```

- No Windows, o build `release` usa `#![windows_subsystem = "windows"]` e não abre
  console; para ver logs de pânico use `cargo run` (debug).
- Para gerar o instalador é preciso o Inno Setup 6
  (`winget install --id JRSoftware.InnoSetup -e`; o CI instala pelo Chocolatey se
  faltar). `build-installer.ps1` roda `cargo build --release --locked` e passa
  `AppVersion`, `SourceDir` e `OutputDir` ao `.iss`.
- `shots/` é ignorada pelo git; as capturas oficiais versionadas são `docs/screenshot.png`
  (tema escuro), `docs/screenshot-light.png` (tema claro) e `docs/presentation.png`
  (modo apresentação). Ao mudar algo visível, refaça-as e confira a olho. Para gerar as
  capturas com as preferências visuais oficiais sem tocar no `%APPDATA%` real, aponte
  `APPDATA` para uma pasta temporária com um `GutoFlowModeler\config.json` (sem BOM; o
  PowerShell 5.1 grava BOM com `Set-Content -Encoding utf8`). O tema escuro usa
  `{"theme":"dark"}` e o claro, `{"theme":"light"}`; restaure `APPDATA` depois da captura.
  O modo apresentação segue o tema configurado (a captura oficial usa o escuro, com as
  barras recolhidas).
- **Documentos que acompanham o código:** `README.md` (guia de quem usa), `CHANGELOG.md`
  (seção "Não lançado"), este `AGENTS.md`, `docs/ROADMAP.md`, `SECURITY.md` (política,
  modelo de ameaças e proteções) e `docs/SECURITY-AUDIT.md` (achados e correções da
  auditoria). Ao mudar comportamento, atalhos, formatos, contagem de testes, limites de
  importação, atualizador ou telas, revise os documentos afetados.
  `THIRD_PARTY_NOTICES.md` é gerado por `scripts\third-party.ps1` e não se edita à mão.

## 4. Mapa do código (`src/`)

| Arquivo | Responsabilidade | Pontos de entrada importantes |
| --- | --- | --- |
| `main.rs` | Janela, argumentos | `APP_NAME`, `parse_arg`, `positional_file` (caminho do `.bpm` vindo do duplo clique), `main` (abre com `icon::window_icon` do tema salvo; `--screenshot`, `--screenshot-presentation`, `--export-png`, `--export-jpg`, `--export-pdf`) |
| `icon.rs` | Ícones oficiais por tema | `DARK_PNG`, `LIGHT_PNG`, `png_for`, `window_icon`, `IconTextures`, `load_textures` |
| `app.rs` | Estado global, abas, edição, salvar/exportar, atalhos, autosave, captura, atualização | `App`, `Doc`, `App::frame(ctx)`, `App.updater`, `allow_update_checks`, `save_active`, `save_copy`, `write_project`, `export`, `autosave_tick`, `recover_pending`, `handle_screenshot`, `screenshot_tick`, `handle_shortcuts`, `handle_update_action`, `install_update` |
| `model.rs` | Modelo e regras do diagrama | `Id`, `NodeKind` (12 tipos), `Node`, `Flow`, `Lane`, `Diagram` (`lane_width` opcional e `lane_width()`), `Diagram::validate`, `Issue`, `sample()` |
| `routing.rs` | Geometria das conexões e da régua | `RoutePlan`, `auto_route_plan`, `expand_route`, `move_segment`, `precision_route`, `reroute_for_precision`, `find_overlaps`, `magnetic_alignment`, `best_aligned_placement`, `successor_kinds` |
| `io.rs` | Arquivos e formatos | `PROJECT_FORMAT`/`PROJECT_EXT`/`GFLOW_EXT`/`LEGACY_*`, limites `MAX_*`, `write_atomic`/`write_atomic_no_backup`, `read_bytes_limited`, `validate_diagram`, `csv_cell`, `save_project`, `load_project`, `SourceKind`, `open_any_kind`, `open_any` (só testes), `export_bpmn`, `import_bpmn`, `export_svg`, `export_pdf`, `export_csv`, `save_png`, `save_jpg`, `appdata_dir`, `load_config`, `autosave_bundle_path`, `write_autosave_bundle`, `save_autosave`, `load_autosave`, `clear_autosave` |
| `bizagi.rs` | Leitura de `.bpm` do Bizagi Modeler (ZIP com páginas XPDL 2.2) | `import(path)`, `import_bytes` (testes), `parse_page`, `activity_kind`, `html_to_text` |
| `canvas.rs` | Quadro: zoom, desenho, interação | `Tool`, `View` (`to_screen`/`to_world`/`fit`/`fit_clean`/`fit_presentation`/`zoom_around`), `DragState`, `canvas::show(app, ui)`, `draw_grid`, `draw_lanes`, `draw_node`, `quick_add_matches` |
| `backdrop.rs` | Blur real da paleta durante a exclusão | `BackdropBlur::new(gl)`, `BackdropBlur::shape(rect, sigma)` (callback OpenGL; ausente nos testes sem janela) |
| `panels.rs` | Painéis e menus | `top_bar` (marca, abas, desfazer/refazer, Exportar, Salvar como, tema, Salvar), `theme_toggle_button`, `toolbar` (Apresentar, Selecionar, Conectar, Grade, Encaixar, Precisão, Modo turbo, zoom, Ajustar), `status_bar`, `left_panel` (paleta), `right_panel` (abas), `central`, `menu_arquivo`, `menu_editar`, `menu_exibir`, `menu_ajuda`, `menu_exportar` |
| `props.rs` | Abas do painel direito | `props_tab` (processo, raias, elemento, conexão), `check_tab` (pendências), `history_tab` (versões e desfazer) |
| `overlays.rs` | Sobreposições e janelas | `overlays(ctx)` (busca rápida, janela "Criar a partir de", overlay de exclusão com blur, renomear no lugar, zoom, minimapa, menus de contexto, avisos, recuperação), `quick_next_tile_rects`, `windows(ctx)` (Ajuda, Sobre, sair, fechar aba) |
| `presentation.rs` | Modo apresentação guiado, câmera animada, entrada em gaveta e barras nas bordas | `Presentation`, `NavDirection`, `NavBadge`, `nav_choices`, `layout_nav_badges`, `hit_nav_choice`, `node_legend_rect`, `focus_ring`, `Presentation::starting`, `starting_capture`, `HINT_TEXT`, `enter_presentation`, `exit_presentation`, `presentation_frame`, `presentation_entry_frame`, `presentation_chrome`, `presentation_dock`, `presentation_key`, `draw_canvas_guide` |
| `updater.rs` | GitHub Releases, download verificado, janela de atualização e instalador silencioso | `Version`, `ReleaseInfo`, `parse_version`, `release_from_json`, `asset_url_matches`, `Sha256`, `fetch_latest_release`, `prepare_download_dir`, `download_installer`, `verify_installer`, `run_installer`, `open_release_page`, `Updater` (`auto_tick`, `start_check`, `start_download`, `poll`, `ui`), `UpdateAction`, `Phase` |
| `ui.rs` | Temas e widgets | `Theme` (`Dark`/`Light`), `Palette` (`PALETTE_DARK`/`PALETTE_LIGHT`), `active_theme`, `palette`, `apply_style`, `kind_accent`, `blend_rgb`, `light_node_fill`, `light_node_tint_applies`, `rrect`, `rrect_stroke`, `outline`, `dashed`, `text_in_rect`, botões prontos |
| `tests.rs` | Testes de interface sem janela | `Harness` (ver seção 8) |

Fluxo de um quadro (`App::frame`): trata captura → arquivos soltos → atalhos → autosave →
processa mensagens do atualizador e agenda a checagem automática → valida (para o painel
Verificar) → desenha `top_bar`, `toolbar`, `status_bar`, `left_panel`,
`right_panel`, `central` (quadro) → `overlays` → `windows` → janela do atualizador e
sua ação → agenda repintura só se
necessário. `eframe::App::update` apenas chama `App::frame(ctx)`.
Com `App.presenting == true`, o quadro retorna cedo e chama `presentation_frame`: só o
`canvas` em tela cheia, as barras de borda e o aviso inicial; `issues`/`overlaps` não são
recalculados e todos os diálogos ficam suprimidos.

### Estado e ciclo de vida

- `App.docs: Vec<Doc>` — uma aba por diagrama. `Doc` tem `diagram`, `path`, `dirty`,
  `undo: Vec<Diagram>`, `redo: Vec<Diagram>`, `versions: Vec<Version>` (máx. 12) e `saved_at`.
- Estado de interface relevante em `App`: `precision` (preferência persistida, padrão
  desligado; controla alertas, roteamento novo e replanejamento), `quick_next`/`quick_next_rect`
  (janela de criação aberta), `palette_rect` e `palette_drop_active` (alvo de exclusão),
  `overlaps` (recalculado por quadro somente com `precision` ligada; vazio caso contrário) e
  `backdrop_blur` (criado em `App::new` quando há contexto OpenGL).
- `App.presenting: bool` e `App.presentation: Presentation` guardam o modo apresentação.
  `enter_presentation(ctx)` limpa seleção, popups, ferramentas e diálogos, desfaz um
  arraste em andamento, escolhe o elemento inicial pelo `start_node` e agenda a câmera até
  `View::fitted_presentation` (por isso não liga `needs_fit`; `needs_fit` fica só para a
  captura assistida). `exit_presentation()` só desliga o modo, limpa `drag` e volta a
  ajustar a vista. `present_button_rect` é a área do botão **Apresentar** da barra de
  ferramentas (também usada pelos testes de interface).
- `push_undo()` guarda um instantâneo antes de cada ação (limite de 100 passos) e marca
  `dirty`. `commit_edit(before)` é para edições contínuas de texto/campos e junta
  alterações feitas em menos de 700 ms num único passo de desfazer.
- `App::from_config(...)` existe para os testes construírem o app sem janela. O último
  parâmetro (`allow_recovery`) liga a oferta de recuperação do autosave.
- O app abre sempre com o exemplo `Processo de Compras` (12 elementos, 11 conexões, 3 raias).

## 5. Formatos e compatibilidade de dados

### Projeto nativo (`.bpm`, formato `gutoflow-modeler`)

JSON legível gravado por `save_project`; a mesma estrutura é exportada como `.gflow`.
`.bpm` aqui é o formato próprio do GutoFlow Modeler, não um binário de terceiros.

```json
{
  "format": "gutoflow-modeler",
  "version": 1,
  "saved_at": "21/12/2026 20:30",
  "diagram": {
    "name": "...", "author": "...", "notes": "...",
    "nodes": [{ "id", "kind", "name", "desc", "x", "y", "w", "h", "lane", "fill" }],
    "flows": [{ "id", "from", "to", "label",
                "from_port": "Right", "to_port": "Left",
                "waypoints": [{ "x": 140.0, "y": 130.0 }] }],
    "lanes": [{ "id", "name", "y", "h" }],
    "lane_width": 4579.0,
    "next_id": 42
  }
}
```

| Constante (`io.rs`) | Valor | Observação |
| --- | --- | --- |
| `PROJECT_FORMAT` | `gutoflow-modeler` | gravado nos arquivos novos |
| `LEGACY_PROJECT_FORMAT` | `fluxo-modeler` | aceito na leitura (versão 0.1) |
| `PROJECT_EXT` | `bpm` | extensão padrão ao criar, salvar, salvar como e salvar cópia |
| `GFLOW_EXT` | `gflow` | extensão da versão 0.2; aceita ao abrir e usada em Exportar → Projeto GutoFlow |
| `LEGACY_PROJECT_EXT` | `fluxo` | aceita em `open_any` e no filtro de abertura |
| `PROJECT_VERSION` | `1` | estrutura do diagrama não mudou na 0.2.0 |

- `Flow.from_port`, `Flow.to_port` e `Flow.waypoints` são opcionais, têm
  `#[serde(default)]` e só são gravados quando há trajeto ajustado/roteado; arquivos
  antigos sem eles abrem com rota automática. `Flow::new` inicializa tudo vazio/`None`.
- `Diagram.lane_width: Option<f32>` é opcional (`#[serde(default)]`, omitido quando
  `None`); `Diagram::lane_width()` devolve 1200 para projetos antigos e aceita de 1200 a
  100000. Canvas, minimapa, `bounds`, SVG, PDF e BPMN usam esse método em vez da constante
  `LANE_WIDTH`. O importador do Bizagi grava a largura original; o importador BPMN também
  lê a largura das raias do DI.
- `open_any_kind` devolve `(Diagram, SourceKind)` (`Native`, `Bpmn` ou `Bizagi`):
  `bpmn`/`xml` → `import_bpmn`; `.bpm` com assinatura ZIP → `bizagi::import`; os demais
  tentam `load_project`, depois `import_bpmn` e por fim `bizagi::import`. O `.bpm` do
  Bizagi é reconhecido pelo conteúdo, não pela extensão. `open_any` é só um atalho de
  teste. Em `App::open_path`, só `SourceKind::Native` guarda o caminho em `Doc.path`;
  importados abrem com `path = None` para que Ctrl+S nunca sobrescreva o original.
- `write_atomic` copia o arquivo existente para `nome.ext.bak` por um temporário
  exclusivo, grava o novo conteúdo num temporário aleatório criado com `create_new` e
  renomeia por cima. `write_atomic_no_backup` faz o mesmo sem `.bak` (config/autosave).
  Use-o em toda gravação de arquivo do usuário. Os arquivos lidos de disco passam por
  `read_bytes_limited` e os diagramas por `validate_diagram` (limites em `MAX_*`: 64 MiB
  projeto/autosave, 16 MiB BPMN, 1 MiB config, 2.000 nós, 3.000 fluxos, 500 raias, 512
  waypoints, coordenadas ±1.000.000, IDs únicos e `next_id` normalizado).
- Projetos `.gflow`/`.fluxo` abertos continuam associados ao caminho antigo; ao salvar, o
  conteúdo passa a ser gravado no formato novo (`gutoflow-modeler`) no mesmo arquivo.
- **Se mudar a estrutura do `Diagram`**, adicione `#[serde(default)]` nos campos novos,
  aceite ler as versões anteriores e escreva um teste de ida e volta em `io.rs::tests`.

### Importação do Bizagi Modeler (`.bpm` XPDL 2.2)

- O `.bpm` do Bizagi é um ZIP externo com entradas `*.diag`; cada `.diag` é outro ZIP
  com `Diagram.xml` (pacote XPDL 2.2, namespace `http://www.wfmc.org/2009/XPDL2.2`).
  `bizagi::import` lê os dois níveis com `zip` (limites: 256 MiB no arquivo, 16 MiB por
  entrada, 64 páginas), escolhe a página com mais elementos e devolve um `Diagram`.
- São lidos: `Package/@Name`, `RedefinableHeader/Author`, descrição geral,
  `Pools/Pool/Lanes/Lane` (geometria e nome), `WorkflowProcess/Activities/Activity`
  (`Event/StartEvent|EndEvent|IntermediateEvent`, `Route/@GatewayType` →
  `ParallelGateway`/`InclusiveGateway`/`ExclusiveGateway`, `Implementation/SubFlow` →
  `SubProcess`, `Implementation/Task` → `Task`), `Artifacts/Artifact[@ArtifactType=
  'Annotation']` → `TextNote`, e `Transitions/Transition` com
  `ConnectorGraphicsInfos/ConnectorGraphicsInfo/Coordinates`.
- As coordenadas são relativas ao canto esquerdo e superior das raias (`origin_x` e
  `origin_y`); as raias são empilhadas a partir de y=0 e `lane_width` recebe a largura
  original (mínimo 1200). O centro vertical de cada nó escolhe a raia. Descrições HTML
  do Bizagi passam por `html_to_text` (remove tags, decodifica entidades, preserva
  parágrafos). Os trajetos usam `routing::simplify` + `routing::assign_route`, como o
  importador BPMN.
- **Limitações atuais:** só a página principal é importada; outras páginas, participantes
  (atores), data stores, regras de negócio e vínculos de anotação não são copiados. Um
  `SubFlow` vira um nó `SubProcess` sem abrir a página correspondente. Não há exportação
  de volta para o formato do Bizagi. O arquivo real usado para validar
  (`FRETE_EXTRA_Fluxo_Completo.bpm`, 57 elementos, 55 conexões, 5 raias) não é
  versionado; os testes criam um pacote sintético com o mesmo formato.

### Exportações

- **Projeto `.gflow`** (`ExportKind::Gflow`): usa o mesmo `save_project` do projeto nativo,
  com cópia `.bak`; é uma exportação independente e não troca o arquivo atual.
- **BPMN 2.0** (`export_bpmn` / `import_bpmn`): grava `collaboration` + `process` +
  `laneSet` + nós + `sequenceFlow` + `BPMNDiagram` (shapes e edges); `targetNamespace`
  `http://gutoflow.local/bpmn`. A importação lê processo, raias, nós, fluxos e o DI
  quando existe (inclusive os `waypoint` de cada `BPMNEdge`, que viram `waypoints` e portas
  do fluxo); sem DI, distribui os elementos automaticamente e cria uma raia padrão.
  Arquivos BPMN importados abrem como aba **não salva** (Ctrl+S pergunta o destino `.bpm`).
- **SVG** (`export_svg`): desenho vetorial próprio, fundo claro, fontes Segoe UI/Arial.
  Usa `Diagram::flow_points`, portanto já segue trajetos ajustados. Não usa o pintor do
  egui; se criar um tipo de elemento novo, atualize também o SVG e o PDF.
- **PNG/JPG** (`export` + `ImageExport` + `save_png`/`save_jpg`): esconde a interface,
  ajusta a vista limpa
  (`fit_clean`), espera o layout assentar (estágios 1–3 em `App::frame`) e pede uma captura
  do viewport. O JPEG achata transparência sobre branco e usa qualidade 92. O mesmo
  mecanismo serve ao `--export-png` e ao `--export-jpg`.
- **PDF** (`export_pdf`): PDF 1.4 vetorial de uma página, desenhado sem dependências
  externas com primitivas e as fontes padrão Helvetica/Helvetica-Bold com codificação
  WinAnsi. Cobre os acentos do português (e outros caracteres WinAnsi; os demais viram
  `?`), espelha o desenho do SVG e deve ser atualizado junto com ele quando surgir um tipo
  novo.
- **CSV** (`export_csv`): UTF-8 com BOM (`\u{feff}`), uma linha por elemento, abre no Excel.

### Dados do usuário (`io.rs`)

| Constante/função | Caminho |
| --- | --- |
| `appdata_dir()` | `%APPDATA%\GutoFlowModeler` (ou `$HOME/.local/share/GutoFlowModeler`) |
| `config_path()` | `...\GutoFlowModeler\config.json` — `recent`, `autosave`, `grid`, `snap`, `precision`, `theme`, `check_updates`, `last_update_check` |
| `autosave_bundle_path()` | `...\GutoFlowModeler\autosave-tabs.bpm` — pacote `gutoflow-autosave` v1 gravado a cada 20 s com todas as abas sujas (até 256 abas/64 MiB) e o índice da aba ativa |
| `autosave_path()` | `...\GutoFlowModeler\autosave.bpm` — autosave de aba única das versões anteriores, só recuperação |
| `previous_autosave_path()` | `...\GutoFlowModeler\autosave.gflow` — autosave da versão 0.2, só recuperação |
| `legacy_appdata_dir()` | `%APPDATA%\FluxoModeler` — pasta da 0.1, só leitura/migração |
| `legacy_autosave_path()` | `...\FluxoModeler\autosave.fluxo` — recuperado se não houver um novo |
| `legacy_config_path()` | `...\FluxoModeler\config.json` — migrado para a pasta nova no primeiro uso |
| `%LOCALAPPDATA%\Programs\GutoFlow Modeler` | pasta padrão do instalador por usuário (`PrivilegesRequired=lowest`) |
| `%TEMP%\GutoFlowModeler\updates` | instalador baixado pelo atualizador; `.part` enquanto baixa |

`load_autosave()` procura nesta ordem: `autosave-tabs.bpm` (pacote `gutoflow-autosave`,
`tabs` com os diagramas e `active`), `autosave.bpm`, `autosave.gflow`, `autosave.fluxo`;
os três últimos são projetos de aba única e continuam aceitos. O pacote é validado aba a
aba por `validate_diagram` e rejeita mais de 256 abas, lista vazia, versão desconhecida ou
mais de 64 MiB; um candidato inválido é ignorado em favor do próximo. Uma recuperação abre
cada diagrama como uma aba própria `dirty = true`, `path = None`, e seleciona `active`
quando o usuário clica em **Recuperar**. `clear_autosave()` apaga os quatro caminhos
quando todas as abas estão salvas; `save_autosave()` recusa mais de 256 abas ou JSON
acima de 64 MiB sem sobrescrever o pacote anterior.

## 6. Interface e comportamento

- **Cores e tema:** `Theme::Dark` (padrão) e `Theme::Light` trocam `Palette`, `Visuals` do
  egui e o tema ativo no contexto; toda a paleta está em `PALETTE_DARK`/`PALETTE_LIGHT` no
  topo de `ui.rs`. O botão da barra superior e **Ctrl+Shift+L** chamam `App::toggle_theme`,
  que salva `theme` em `config.json` sem tocar no diagrama. `config.json` antigo sem esse
  campo abre no escuro. O logotipo da barra superior e o ícone da janela/taskbar usam o
  PNG oficial do tema (`assets/gutoflow-claro.png` e `assets/gutoflow-escuro.png`):
  `toggle_theme` também envia `ViewportCommand::Icon` com o ícone do novo tema e a janela
  já abre com o ícone do tema salvo. A exportação PNG/JPG continua sempre limpa e clara
  (`light_export`), independentemente do tema da interface; não use `light_export` para
  decidir cores temáticas nem esconda alças/portas no tema claro interativo.
  No tema claro, `draw_node` (em `canvas.rs`) aplica um preenchimento chapado a eventos,
  atividades e decisões sem `fill` personalizado: `light_node_fill` mistura 24% da cor
  da categoria sobre o branco e cobre o elemento na íntegra; a borda usa a cor cheia.
  Não há brilho, gradiente, reflexo nem sombra nesses elementos. Notas de texto, conexões,
  painéis e o tema escuro ficam como estão; `light_node_tint_applies` impede que o efeito
  sobrescreva um preenchimento escolhido pela pessoa. O teste de contraste garante pelo
  menos 7:1 para o texto em todos os tipos de nó do tema claro.
- **Barra superior:** logotipo oficial do tema (`draw_logo` em `panels.rs` recebe a
  textura de `App.icons`) + "GutoFlow" +
  "MODELADOR BPMN"; abas com indicador de alterações não salvas e botão fechar; `+` para
  novo diagrama; Desfazer/Refazer; Exportar; Salvar como; **Tema claro/Tema escuro**; Salvar.
- **Ferramentas:** **Apresentar** (F5) e, em seguida, Selecionar (V), Conectar (C), Grade,
  Encaixar, **Precisão** (exatamente entre Encaixar e Modo turbo), Modo turbo, zoom
  (− % +, Ajustar). `Precisão` ligada replaneja setas em conflito e mostra os **!**;
  desligada oculta os alertas e usa rotas automáticas nas setas novas. Ferramentas da
  paleta entram em modo "armado": clique no quadro coloca o elemento. `Encaixar` controla
  a grade ao mover; a régua magnética de alinhamento atua junto com o arraste.
- **Quadro (`canvas.rs`):**
  - `View { pan, zoom }`; zoom entre 0.2 e 3.0; roda do mouse rola, Ctrl+roda dá zoom,
    botão do meio (ou Espaço + arrastar) move a tela.
  - Só o que está dentro da área visível é desenhado (culling por `canvas_rect`).
  - `turbo` simplifica o desenho (sem sombras/gradientes e menos detalhe) para fluxos enormes;
    em zoom baixo o desenho também é simplificado.
  - Arrastar elementos, seleção em área, setas para mover (Shift = mais rápido), F2 ou
    duplo clique para renomear no lugar, duplo clique no vazio abre a busca rápida de
    elementos, bolinhas de conexão criam setas, minimapa no canto inferior direito.
  - Clique simples em um elemento com a ferramenta Selecionar abre a janela **Criar a
    partir de** (`quick_next`) com `routing::successor_kinds()` (11 tipos; nunca oferece
    um novo evento de início). A janela tem um aviso curto: **arraste** um tipo para o
    ponto desejado do quadro; um clique simples não cria nada. `quick_next_popup` inicia
    `DragState::NewSuccessor { doc, source, kind, cursor, preview }` e fecha a janela.
    `app::successor_preview` monta uma cópia provisória do diagrama com o elemento na
    posição do ponteiro (com o encaixe de grade, se ligado), a seta de origem e as
    rotas de Precisão do instante; o canvas desenha esse fantasma e a seta. Soltar
    dentro do quadro chama `App::commit_successor_preview` (um passo de desfazer, mesmo
    com eventuais desvios de Precisão); soltar fora, Esc ou trocar de apresentação
    descarta a prévia sem alterar o diagrama. `routing::best_aligned_placement` ficou
    só como heurística testada (marcada `allow(dead_code)`); a interface não a chama
    mais.
  - Arrastar elementos até `palette_rect` ativa `palette_drop_active`: `overlays.rs` cobre
    a paleta com blur real (`backdrop.rs`, downsample 2× + box blur) ou véu fosco de
    reserva sem GL, e o cartão vermelho **"Solte aqui para deletar"**. Soltar ali remove os
    elementos de `DragState::Move.orig` e todas as conexões ligadas a eles, com desfazer;
    soltar em qualquer outro lugar mantém o comportamento antigo de mover.
  - Selecionar uma conexão cria `DragState::FlowSegment`: o trajeto é materializado,
    cada trecho mostra uma alça no ponto médio e arrastar um trecho chama
    `routing::move_segment` (sempre ortogonal, com dog-legs para manter as portas presas).
    `Flow::from_port`/`to_port`/`waypoints` guardam o resultado; o painel de propriedades
    oferece **Redefinir trajeto** (`Flow::clear_route`).
  - `Diagram::overlaps()`/`routing::find_overlaps` gera uma entrada por região de
    sobreposição: seta×elemento (trechos consecutivos dentro do mesmo elemento fundidos)
    ou seta×seta somente em cruzamento perpendicular real (vertical×horizontal ou
    horizontal×vertical, com o ponto no interior dos dois segmentos; sobreposições
    colineares horizontal×horizontal ou vertical×vertical e encostos são ignoradas).
    `canvas.rs` desenha um **!** vermelho por entrada, com pequena linha indicadora e
    deslocamento se marcadores coincidirem; invisível com `precision` desligada e em
    exportação limpa. `Diagram::apply_precision_routes`/`routing::reroute_for_precision`
    recalcula somente setas envolvidas em conflito quando `precision` é ligada, ao abrir
    um diagrama com ela já ligada e depois de mover, posicionar ou duplicar elementos;
    ativar pelo botão vira um passo de desfazer. **Durante o arraste** e com Precisão
    ligada, o canvas refaz as rotas a cada quadro a partir da `snapshot` do início do
    movimento com os nós móveis na posição atual (`apply_precision_routes`), e o
    `successor_preview` refaz a seta do novo elemento mais as setas existentes afetadas;
    os marcadores desenhados usam `preview.overlaps`. Fora do arraste ou com Precisão
    desligada nada disso roda por quadro. O A* é uma melhor tentativa: quando não há rota
    livre ele devolve a melhor encontrada e o **!** continua indicando o cruzamento
    inevitável. Novas conexões usam `add_routed_flow` com `precision`. Desligar não
    desfaz rotas já calculadas, mas oculta os alertas e devolve as setas novas à rota
    automática.
  - Durante `DragState::Move`, `routing::magnetic_alignment` encaixa centro/bordas na régua
    e `routing::alignment_guides` fornece as linhas tracejadas âmbar.
  - O rótulo da conexão (ex.: "Sim"/"Não") é desenhado no ponto médio da linha
    (`io::flow_label_pos`) e editado pelo painel de propriedades.
- **Painel direito:** Propriedades (processo, raias, elemento selecionado, conexão
  selecionada), Verificar (lista de pendências com foco no elemento), Histórico (versões
  guardadas + restaurar, contadores de desfazer/refazer).
- **Atalhos:** Ctrl+N, Ctrl+O, Ctrl+S, Ctrl+Shift+S, Ctrl+Z/Ctrl+Y, Ctrl+D, Delete, F2,
  Ctrl+A, Ctrl+0, Ctrl+=/−, Ctrl+Shift+L (tema), F5 (modo apresentação), Esc, V, C. A
  tabela completa e a lista de salvamento ficam em `overlays.rs` (`windows`).
- **Modo apresentação (F5):** entra pelo botão **Apresentar**, **Exibir → Modo
  apresentação** ou **F5**, e sai por **ESC** (ou F5). `App::frame` desenha apenas o quadro
  em tela cheia mais o aviso transitório `Modo apresentação · Pressione ESC para sair`
  (`HINT_TEXT`, 6 s, renovado a cada entrada). Não há menus, painéis, minimapa, barra de
  zoom, seleção, portas, alças, marcadores de Precisão nem janelas. O canvas zera o
  `hovered` de edição em `canvas::show`; só o arraste com botão principal/do meio (que vira
  `DragState::Pan`), a roda e Ctrl+roda continuam ativos. `handle_shortcuts` aceita somente
  ESC/F5, as quatro setas de navegação, Ctrl+0, Ctrl+= e Ctrl+−; arquivos soltos são
  ignorados.
  - **Tour guiado:** ao entrar, `start_node` escolhe o evento de início (ou a primeira
    raiz/elemento no canto superior esquerdo) e o destaca com um anel. O tour ignora
    `TextNote`. `nav_choices` transforma cada fluxo adjacente ao foco numa escolha: saídas
    avançam para o destino, entradas retornam à origem. A direção de uma escolha é a do
    último trecho do traçado (a ponta da seta); ao voltar, é a oposta. `←` prefere a
    entrada à esquerda e, sem ela, recua pelo histórico de elementos visitados; `→` prefere
    a saída à direita e, sem ela, segue a primeira saída existente (por isso avança mesmo
    num fluxo vertical). `↑/↓` só escolhem um caminho quando a direção visual existe (saída
    correspondente ou, na falta dela, entrada cuja seta aponta ao contrário); nunca usam o
    histórico. Em caso de mais de uma seta na mesma direção, vence a mais próxima; clicar
    numa seta do diagrama (`hit_nav_choice` em `canvas::show`) escolhe o fluxo exato.
    `presentation_key` e `presentation_activate_flow` chamam `presentation_goto`, que limpa
    o estado de clique, guarda o nó anterior no histórico (limite de 512) e agenda uma
    `CameraMove` de 0,44 s. A câmera usa interpolação com ease-in-out cúbico até centralizar
    o nó na área acima da barra de navegação, mantendo o zoom entre 1,0 e 1,55. Roda,
    arraste e controles de zoom cancelam a animação de câmera antes de alterar a vista.
    `node_legend_rect` mede a legenda com a mesma fonte, largura e limite de duas linhas
    de `draw_node`; `focus_ring` une o retângulo do símbolo ao da legenda (e ao pulso),
    então o contorno envolve o texto inteiro, sem cortar nomes longos. O resultado do
    quadro fica em `Presentation.focus_outline`/`focus_legend`.
  - **Barra de navegação:** `presentation_dock` fica sempre visível no rodapé (exceto
    enquanto a barra inferior de borda está aberta), com botões de anterior/próximo
    desenhados por `nav_arrow_button` (as fontes embutidas não têm glifos de seta), o nome
    do foco e um subtítulo com as direções disponíveis. Os botões chamam a mesma lógica
    de `presentation_key(Left/Right)`; `nav_dock`, `nav_prev_button` e `nav_next_button`
    ficam em `Presentation` para os testes. Passar o ponteiro numa seta adjacente guarda
    `nav_hover` e mostra uma dica com o destino; a linha inteira da seta e sua ponta são
    áreas de clique (raio de 11 px em coordenadas de tela). Além disso,
    `layout_nav_badges` posiciona uma pequena tecla (`NavBadge`, 30×24) perto de cada seta
    adjacente: nas saídas, perto de onde a linha parte do elemento atual; nas entradas,
    perto da ponta que chega ao elemento atual. O ícone é desenhado por
    `draw_direction_arrow` (as fontes não têm glifos de seta) e aponta a direção que a
    tecla segue. As teclas evitam nós, legendas e umas às outras (e o contorno do foco),
    buscam posições progressivamente mais longe do elemento e também são áreas de clique:
    clicar numa tecla escolhe o fluxo exato, mesmo quando duas setas apontam para o mesmo
    lado e a tecla escolheria a mais próxima. `←` sem entrada à esquerda ainda pode seguir
    uma saída que termine apontando para a esquerda; senão usa o histórico.
  - **Entrada em gaveta:** `Presentation::starting` liga `entering`; durante 0,5 s
    `presentation_entry_frame` desenha o quadro de apresentação em tela cheia numa camada
    de fundo e redesenha os cinco painéis do editor por cima. Os shapes de cada painel são
    registrados por índice na `PaintList` e deslocados por `transform_range`: barra
    superior e barra de ferramentas sobem, status desce, paleta vai para a esquerda e
    inspetor para a direita, com atrasos escalonados (`ENTRY_DELAYS`) e ease-in-out cúbico.
    Um `Area` de `Order::Foreground` cobre a tela durante a animação e impede cliques nos
    painéis em movimento. A câmera parte da vista do editor e chega ao ajuste de
    apresentação em 0,54 s. Em capturas assistidas, `starting_capture` já começa sem
    animação de entrada para o PNG ser determinístico.
  - `View::fit_presentation` deixa 60 px no topo e 92 px embaixo para o aviso, a barra de
    navegação e as barras de borda. `fit_presentation_animated` anima o botão
    **Ajustar à tela** e Ctrl+0; `fit_presentation` é o ajuste imediato usado pela captura.

  A barra superior (título,
  **Sair da apresentação · ESC**) e a inferior (zoom e **Ajustar à tela**) ficam recolhidas
  fora da janela e deslizam em 0,16 s quando o ponteiro entra nos 8 px da borda
  correspondente (`EDGE_ZONE`), permanecendo abertas enquanto o ponteiro está sobre elas.
  O fechamento da janela com alterações não salvas cancela o fechamento, sai da
  apresentação e abre o diálogo normal de salvar. A vista de apresentação não usa o
  `fit_clean` das exportações. Em capturas assistidas o ponteiro é ignorado para as barras
  ficarem fechadas e o primeiro ajuste espera 4 quadros para a janela terminar de mudar o
  tamanho.
- **Fechamento:** aba ou janela com alterações não salvas pergunta antes (Salvar tudo e
  sair / Sair sem salvar / Cancelar). O fechamento da janela é cancelado com
  `ViewportCommand::CancelClose` até a pessoa decidir.
- **Repintura sob demanda:** em repouso, `App::frame` só chama `request_repaint_after` para
  avisos temporários, autosave pendente, exportação PNG, captura, a próxima consulta
  automática de atualizações e aviso do modo apresentação. Nesse modo, só há repintura
  contínua durante a animação de entrada, o movimento da câmera, o pulso do destaque ou a
  animação das barras; em repouso valem as mesmas regras de autosave e do aviso. Durante um arraste
  (`drag.is_some()`) ou com `palette_drop_active`, pede repintura contínua para as guias,
  alças e o blur responderem na hora; isso para assim que o botão é solto. Não peça
  repintura contínua sem necessidade — é o que mantém o consumo de CPU baixo em repouso.

### Instalador, atualizações e publicação

- **Instalador:** `installer\GutoFlowModeler.iss` (Inno Setup 6) instala por usuário com
  `PrivilegesRequired=lowest` em `{autopf}\GutoFlow Modeler` (na prática
  `%LOCALAPPDATA%\Programs\GutoFlow Modeler`), sem UAC. Cria atalhos no menu Iniciar e
  na área de trabalho (tarefa `desktopicon`, desmarcada), associa `.bpm` ao ProgID
  `GutoFlow.Modeler.Project` (tarefa `associate`, marcada; `ChangesAssociations=yes`) e
  registra o desinstalador. O `[Code]` remove `.bpm` ao desinstalar apenas se o valor
  ainda for o nosso ProgID. O `.iss` deve ficar **somente em ASCII** (Inno lê scripts
  sem BOM como ANSI); `before-install.txt` precisa de **UTF-8 com BOM**. O instalador
  inclui o `.exe`, `gutoflow.ico` (ícone oficial escuro), README, CHANGELOG, licenças, AGENTS, `SECURITY.md`,
  `docs\*.png`, `docs\ROADMAP.md` e `docs\SECURITY-AUDIT.md`. Saída:
  `dist\installer\GutoFlow-Modeler-Setup-<versão>.exe` e `SHA256SUMS.txt` (formato
  `sha256  nome.exe`, ASCII, uma linha terminada em LF — o `sha256sum -c` do job Linux
  trata CR como parte do nome do arquivo e falharia).
- **Nomes acoplados:** o atualizador procura `GutoFlow-Modeler-Setup-<versão>.exe` e
  `SHA256SUMS.txt` entre os assets da release. Se mudar qualquer um dos nomes, mude
  `INSTALLER_PREFIX`/`CHECKSUMS_NAME` em `updater.rs`, o `.iss`, o workflow e o
  `release-notes.ps1`.
- **Instalação silenciosa:** `updater::run_installer` executa o Setup com
  `/SILENT /CLOSEAPPLICATIONS /RELAUNCH=1 /NORESTART`. O `[Code]` do `.iss` relança o
  `.exe` depois de `ssPostInstall` quando `WizardSilent` e `/RELAUNCH=1` estão presentes;
  `RestartApplications=no` evita um segundo relançamento pelo Restart Manager. Não
  remova o `/RELAUNCH=1` sem trocar esse mecanismo.
- **`Updater` (`updater.rs`):** `auto_tick` roda na primeira oportunidade de cada sessão,
  mesmo que `last_check` em `config.json` seja recente, e repete a consulta a cada 15
  minutos (`CHECK_INTERVAL_SECONDS = 900`) enquanto o app estiver aberto.
  `last_auto_attempt` fica só em memória para calibrar o intervalo e impedir novas
  tentativas quando a thread não inicia; `last_check` continua sendo a última consulta
  concluída, persistida no config. Em repouso, `auto_tick` agenda `request_repaint_after`
  para acordar na próxima consulta. Só roda quando `allow_update_checks` é verdadeiro —
  isso é falso em testes, capturas, exportações e modos assistidos — e também recebe
  `!presenting`. Não inicia outra consulta com janela aberta, checagem/download em
  andamento ou resultado `Available`/`Ready`/`Error` já conhecido; fechar o aviso de
  versão nova em **Depois** mantém o resultado até a próxima abertura. A checagem
  automática só abre a janela quando há versão maior; erros automáticos são silenciosos.
  A checagem manual (`start_check(true, ctx)`, menu **Ajuda → Verificar atualizações...**
  ou botão na janela Sobre) abre a janela sempre: mostrando “atualizado” ou o erro.
  `start_check` retorna cedo se já está baixando/checando/`Ready`; checar de novo com
  resultado antigo só reabre a janela.
- **Protocolo e segurança:** as únicas URLs aceitas são as constantes oficiais
  (`RELEASES_PAGE`, `LATEST_RELEASE_API`), a página `/releases/tag/<tag>` e assets em
  `/releases/download/<tag>/<nome>`. `release_from_json` rejeita rascunho/pré-lançamento,
  tag fora de `vX.Y.Z`, URL de outro repositório, hosts/URLs com caracteres perigosos e
  assets duplicados; exige o instalador exato `GutoFlow-Modeler-Setup-<versão>.exe`, sem
  fallback para outra versão. O download usa HTTPS (WinHTTP no Windows; em outros
  sistemas a função devolve instrução para abrir o GitHub), política de redirecionamento
  que proíbe HTTPS→HTTP, verificação da URL final (`WINHTTP_OPTION_URL = 34`, host oficial
  ou `*.githubusercontent.com`), tamanho máximo de 512 MiB, pasta exclusiva e
  imprevisível dentro de `%TEMP%\GutoFlowModeler\updates`, `.part` criado com
  `create_new`, `Sha256` próprio e só renomeia depois de comparar com o `SHA256SUMS.txt`.
  `Phase::Ready` guarda o SHA-256 e `verify_installer` recalcula o hash e recusa links
  imediatamente antes do `spawn`. Em erro o `.part` e a pasta da execução são apagados.
  `Sha256` tem vetores de teste conhecidos; não troque por lógica sem teste. O instalador
  continua sem assinatura Authenticode (risco residual em `SECURITY.md`).
- **Fluxo de download e instalação:** `start_download` só aceita `Phase::Available` ou
  `Phase::Error { release: Some(_) }`, e só na UI com `install_block_reason() == None`
  (Windows, com instalador e checksums presentes). O worker manda `Progress` (limitado a
  ~1 a cada 120 ms) e `Downloaded` (caminho + SHA-256); o worker chama
  `ctx.request_repaint()`, não há repintura contínua. Fechar a janela durante o download
  só a oculta; ao terminar ela reabre. Fechar durante a checagem descarta o resultado
  (`rx = None`). O estado `Ready` guarda o caminho verificado e o hash. A janela recebe
  `dirty_docs`; com documentos sujos o botão vira **Salvar tudo e atualizar**
  (`UpdateAction::SaveAndInstall(path, sha256)`), e `App::install_update` salva cada aba
  suja via `save_active(false)` e **aborta se qualquer uma continuar suja** (diálogo
  cancelado). Só depois de `run_installer(path, sha256)` retornar `Ok` é que
  `updater.installing()` limpa o estado, `allow_close = true` e o app envia
  `ViewportCommand::Close`. Se o `spawn` falhar, `fail_install` volta para `Error` com a
  release preservada e a janela continua aberta. Não instale nada antes de salvar ou sem
  o clique explícito.
- **Config persistida:** `io::Config` ganhou `check_updates` (padrão `true`) e
  `last_update_check` (Unix time, padrão 0). `persist_config` grava ambos a partir de
  `App.updater`. A caixa **Verificar atualizações automaticamente** na janela altera
  `updater.auto_check` e devolve `PreferencesChanged`; o app persiste. Qualquer literal
  de `io::Config` em testes precisa dos dois campos novos.
- **Publicação:** `.github/workflows/release.yml` roda em `windows-latest` para tags
  `v*` e para `workflow_dispatch`, com `permissions: contents: read` no topo e
  `contents: write` só no job `publish`. Actions fixadas por SHA (`checkout`,
  `upload-artifact`, `download-artifact`), checkout de build com
  `persist-credentials: false`, tag passada por `env` (`RELEASE_TAG`) em vez de
  interpolada no script, publicação apenas em `push` de tag `v*`, `sha256sum -c` antes
  do upload e Inno Setup fixado em `6.7.1` no fallback do Chocolatey. Etapas: conferir
  tag × `Cargo.toml`, `scripts\check.ps1 -SkipScreenshots` (o runner não tem OpenGL 2.0;
  as capturas continuam obrigatórias no portão local), `scripts\build-installer.ps1`,
  notas via `scripts\release-notes.ps1` (extrai `## [versão]` do CHANGELOG), upload do
  artefato (instalador, checksums, notas) e job `publish` em `ubuntu-latest` sem checkout
  do código, com `GH_TOKEN=${{ github.token }}` e `GH_REPO=${{ github.repository }}`
  (sem o checkout, o `gh` precisa que o repositório seja informado), `gh release create`
  ou `edit` + `upload --clobber` para reexecuções. Em `workflow_dispatch` o job `publish`
  é pulado.
  O instalador **não é assinado**; não faça a UI prometer assinatura. Se um dia houver
  certificado, adicione `SignTool` ao `.iss` e a verificação de assinatura no atualizador.
- **Ícone e ícone do `.exe`:** `installer\gutoflow.ico` é o `.ico` oficial escuro
  (7 tamanhos, PNGs embutidos), usado em `SetupIconFile`, atalhos, associação e
  desinstalador. O atalho/associação usa esse `.ico` porque o `.exe` ainda não tem recurso
  de ícone embutido. O `.ico` é versionado; `build-installer.ps1` falha claramente se ele
  faltar (não há mais gerador procedural).
- **Versão e release:** antes de lançar, feche `[Não lançado]` no CHANGELOG, suba a versão
  em `Cargo.toml` e `Cargo.lock`, rode `scripts\check.ps1` e
  `scripts\build-installer.ps1`, faça commit, `git tag -a vX.Y.Z -m ...` e
  `git push origin vX.Y.Z`. A tag precisa apontar para o commit com `Cargo.toml` já
  atualizado. `workflow_dispatch` gera o artefato sem publicar. Não publique uma release
  com a tag `v0.2.0` usando este código sem antes alinhar a versão.

## 7. Desempenho — o que já está feito e o que preservar

- Culling no quadro; desenho simplificado em zoom baixo e no Modo turbo.
- `validate()` roda uma vez por quadro em `App::frame`; a contagem de entradas/saídas usa
  `HashMap` (`O(nós + fluxos)`). `Diagram::overlaps()` só roda quando `precision` está
  ligada (com ela desligada `App.overlaps` fica vazio) e o roteamento visual
  (`flow_points`) é O(nós + fluxos). A checagem de sobreposições é
  O(fluxos² × segmentos + fluxos × nós) por quadro, mas o teste de carga de 600 elementos
  e 599 conexões segue bem abaixo do limite de 120 ms por quadro headless. A grade usa
  `grid_lines` com no máximo 600 linhas por eixo e ignora intervalos não finitos.
- `routing::precision_route`/`reroute_for_precision` rodam ao criar uma conexão,
  posicionar um elemento, ligar a Precisão, após edições que mudam a geometria e — por
  pedido explícito de tempo real — a cada quadro enquanto houver arraste com Precisão
  ligada (`DragState::Move` ou `NewSuccessor`). Fora do arraste não rodam por quadro.
  Usa A* numa grade de Hanan formada pelas bordas expandidas (`ROUTE_CLEARANCE = 24`) e
  stubs das portas, com penalidade alta para cruzar setas existentes. O arraste com
  Precisão é uma exceção deliberada de custo; o teste de carga usa Precisão desligada.
  No arquivo real de fretes (57 nós, 55 fluxos), uma chamada de `apply_precision_routes`
  ficou em torno de 3 ms em build de teste.
- O blur da paleta só é calculado enquanto `palette_drop_active`; lê apenas a região da
  paleta, reduz para metade da resolução e aplica `image::imageops::fast_blur`, subindo
  de volta com filtro linear. Sem contexto GL (testes headless), o overlay usa véu fosco.
- `cargo build` já usa `opt-level = 1` no crate e `2` nas dependências; `release` usa
  `opt-level = 3` e LTO fino.
- Teste de carga (`large_diagram_stays_responsive_and_consistent`): 600 elementos e 599
  conexões; roteamento e validação têm de ficar abaixo de 250 ms cada e um quadro
  headless abaixo de 120 ms (na prática ficam bem abaixo disso).
- Ao adicionar recursos, meça com `cargo test large_diagram -- --nocapture` e evite
  clonar o `Diagram` inteiro fora dos pontos de desfazer/versão.

## 8. Testes

- `src/io.rs::tests` (13 testes): ida e volta do projeto `.bpm` (incluindo `.bak`,
  rotas ajustadas e fallback por conteúdo) e exportação `.gflow` reabrindo, rotas
  personalizadas via `.bpm` e DI do BPMN, compatibilidade com
  `.gflow`/`.fluxo`/config/autosave antigos e rejeição de formatos desconhecidos,
  BPMN 2.0 válido e ida e volta, SVG/CSV/BPMN externo/arquivos inválidos, JPEG real e
  PDF com objetos/offsets válidos, validação de regras, limites/validação de documentos
  hostis (geometria não finita, 1e38, IDs duplicados, excesso de nós/waypoints, config
  grande, versão futura), neutralização de fórmulas no CSV, DTD/geometria não finita no
  BPMN, caracteres inválidos em XML, escrita atômica de config sem `.bak`/`.tmp` e pacote
  de autosave multiabas com roundtrip, limite de abas, geometria inválida e fallback para
  autosave legado de aba única.
- `src/routing.rs::tests` (10 testes): expansão ortogonal após mover elementos, arraste
  de segmento, Precisão evitando nós e cruzamentos com setas existentes, replanejamento
  de seta antiga, contagem de uma exclamação por cruzamento perpendicular, ignorar
  sobreposições colineares e encostos, posicionamento alinhado e imã de alinhamento.
- `src/bizagi.rs::tests` (5 testes): leitura de um pacote XPDL 2.2 sintético (raias,
  geometria relativa à origem, tipos de atividade, decisões exclusiva/paralela,
  subprocesso, anotação, descrição HTML, rótulos e trajetos), escolha da página com mais
  elementos, rejeição de ZIP/XML inválidos, conversão de HTML em texto simples,
  abertura de `.bpm` do Bizagi pelo conteúdo com gravação/reabertura nativa, SVG e BPMN
  preservando `lane_width` e rejeição de excesso de entradas internas/DTD. Nenhum teste
  acessa a rede nem o arquivo real da pessoa.
- `src/updater.rs::tests` (20 testes): leitura e comparação de versões `vX.Y.Z`, leitura
  do JSON do GitHub Releases e escolha de instalador/checksums, rejeição de URL de outro
  repositório/pré-lançamento/asset externo, release sem instalador, parser do
  `SHA256SUMS.txt`, vetores conhecidos e streaming do SHA-256, notas em texto legível,
  transições de `Updater` (checagem automática × manual, erros, progresso, conclusão),
  rejeição de nomes de asset com caminho sem tocar no disco, renderização da janela em
  todos os estados sem clique (nenhuma ação é disparada sozinha) e transição
  `Available → Downloading → Ready` no mesmo contexto egui — o teste pegou um NaN no
  layout causado por `ProgressBar::desired_width(f32::INFINITY)`; use uma largura
  finita (`ui.available_width()`). Os testes de segurança cobrem validação estrita de
  URLs/tags/nomes, rejeição de versão errada/checksum duplicado, diretório de download
  exclusivo dentro de `%TEMP%` e reverificação do SHA-256 antes de executar. Também
  cobrem a consulta ao abrir mesmo com `last_check` recente, o intervalo periódico, a
  suspensão com a janela aberta ou atualização já conhecida, o desligamento em modo em
  lote e o pedido de repintura para a próxima consulta. Nenhum desses testes acessa a rede.
  `src/main.rs::tests` (1 teste) cobre o argumento posicional que o instalador usa para
  abrir `.bpm` por duplo clique.
- `src/canvas.rs::tests` (2 testes): `grid_lines` limitado para intervalos extremos/não
  finitos sem laço infinito e `View` que rejeita geometria não finita.
- `src/app.rs::tests` (1 teste): `safe_file_stem` contra separadores, caracteres
  reservados/controle, nomes de dispositivo, vazio e tamanho excessivo.
- `src/icon.rs::tests` (1 teste): os PNGs oficiais dos dois temas são distintos, os
  `IconData` têm 256×256 e o símbolo de cada um fica no fundo correto (amarelo no escuro,
  escuro no claro).
- `src/tests.rs` (33 testes): `Harness` dirige o `App::frame` real, sem janela, com
  `RawInput` sintético em 1500×940 (cliques, arrastar, teclado, texto). Há testes para:
  - layout inicial; busca rápida + desfazer/refazer; arrastar e setas; seleção em área e
    exclusão; conectar/apagar conexões; renomear sem disparar atalhos; abas/duplicar/
    validação; fechar com alterações não salvas; autosave de duas abas sujas gravando o
    pacote com a aba ativa e recuperando cada uma como aba separada;
  - janela de criação + arraste do tipo até o quadro + soltar no ponto + desfazer;
    janela de criação perto da borda direita, presa ao quadro e fechada com Esc;
    exclusão por arraste à paleta com estado de alvo; arraste de trecho da seta;
  - Precisão desligada ocultando alertas e usando rota automática; ativação replanejando
    setas existentes com desfazer; exemplo embutido replanejado ao ligar a Precisão;
    abertura com Precisão já ligada; ímã de alinhamento com guias;
  - troca do tema pelo botão e por Ctrl+Shift+L, persistência após reiniciar, texturas
    oficiais distintas por tema, envio de `ViewportCommand::Icon` correto na troca e
    contraste dos preenchimentos chapados do tema claro em todos os tipos de nó;
  - modo apresentação: somente leitura, atalhos bloqueados, barras que entram/saem nas
    bordas, saída por ESC, aviso renovado, fechamento com trabalho não salvo e rollback de
    arraste interrompido; navegação guiada por todas as direções (incluindo fluxo vertical
    e fallback do histórico), escolha exata de um ramo por clique na seta, botões de
    anterior/próximo da barra de navegação, centralização animada da câmera, bloqueio de
    cliques durante a entrada em gaveta e progresso da animação de entrada; teclas de
    direção por caminho, posicionamento sem sobreposição e clique exato numa tecla de
    ramo; contorno do foco medindo e envolvendo legendas de duas linhas de eventos e
    decisões;
  - criar a partir de: arrastar um tipo da janela até o ponto desejado (clique simples não
    cria), fantasma e seta ao vivo, soltar dentro/fora do quadro, um único desfazer, e
    Precisão replanejando ao vivo a seta nova e as setas existentes durante o arraste;
  - teste de carga (`large_diagram`).
  O `Harness` redireciona `APPDATA` para uma pasta temporária para que cliques em
  preferências não alterem a configuração real de quem roda os testes; ele não remove
  essas pastas `gutoflow-modeler-tests-appdata-*` depois (limpeza automática está no
  roteiro). Total: **86 testes** (13 de `io.rs`, 10 de `routing.rs`, 33 de `tests.rs`,
  20 de `updater.rs`, 5 de `bizagi.rs`, 1 de `main.rs`, 2 de `canvas.rs`, 1 de `icon.rs`
  e 1 de `app.rs`). Os literais de `io::Config` no `Harness` e em `tests.rs` usam
  `check_updates: false` e `last_update_check: 0`.
- Para testar algo novo de interface, prefira estender `Harness` (ex.: `h.click(world)`,
  `h.key(Key::S, Modifiers::COMMAND)`, `h.double_click_at(screen)`), porque ele exercita o
  mesmo código que a janela real. Evite testes que dependam de abrir `rfd::FileDialog`.
- Testes de arquivo usam `temp_dir("nome")` em `%TEMP%\gutoflow-modeler-tests-nome` e
  recriam a pasta a cada execução.

### Skills de agente instaladas neste projeto (opcionais)

- **REA (`reverse-engineer-anything`):** skill de terceiros instalada **só neste projeto**,
  em `.opencode/skills/reverse-engineer-anything/`, com o servidor MCP `rea` registrado em
  `opencode.json` na raiz (`npx -y rea-agents@6.7.0 mcp`). Origem e licença (MIT, morluto):
  `.opencode/skills/reverse-engineer-anything/SOURCE.md` e `LICENSE`. É a cópia sem
  alterações do pacote npm `rea-agents@6.7.0`; a versão 6.7.0 foi escolhida porque o
  Node.js 24.22.0 instalado ainda não atende ao REA 7.x (exige >= 24.22.1).
- **Security Audit (`security-audit`):** skill de terceiros copiada do projeto
  `bia-videomaker`, em `.opencode/skills/security-audit/`, sem alterações. Origem e licença
  (MIT, Cloudflare): `.opencode/skills/security-audit/SOURCE.md` e `LICENSE`. Modo
  orientação por padrão; a auditoria completa só roda quando pedida explicitamente. Usa
  apenas os arquivos da própria pasta e Node.js, sem MCP nem dependências externas.
- Não há nenhuma dessas skills nem o MCP `rea` na configuração global do OpenCode. Elas
  servem para investigar artefatos, binários e páginas de terceiros ou revisar segurança —
  não são necessárias para o desenvolvimento normal do GutoFlow Modeler.
- Para atualizar o REA, instale uma versão mais nova do `rea-agents` (atualizando o
  Node.js se preciso), copie de novo `skills/reverse-engineer-anything` e ajuste a versão
  em `opencode.json` e `SOURCE.md`. Para atualizar o Security Audit, copie de novo
  `skills/security-audit` do repositório da Cloudflare (ou do projeto de referência) e
  mantenha `LICENSE` e `SOURCE.md`. Ao remover, apague a pasta da skill; para o REA,
  apague também a entrada `rea` de `opencode.json` (ou o próprio `opencode.json` se ficar
  vazio).

## 9. Estilo e qualidade

- `cargo fmt` é obrigatório (sem discussão de estilo em revisão).
- `cargo clippy --all-targets -- -D warnings` precisa ficar limpo. Se um `allow` for
  realmente necessário, justifique com um comentário curto acima.
- Comentários e nomes de código em inglês; textos de interface em pt-BR. Mantenha os
  `//!` no topo de cada módulo atualizados quando a responsabilidade mudar.
- Não use `unwrap()` em caminho de entrada do usuário; erros viram `String` em português
  e aparecem como aviso (toast) ou diálogo.
- Nunca apague dados da pessoa: gravações usam `write_atomic`; exclusões só atingem
  arquivos temporários/autosave.

## 10. Git e fluxo de trabalho

- O repositório git fica na raiz do projeto (`C:\opencode\gutoflow-modeler`), branch
  `main`, com o remote `origin` em <https://github.com/ItsGlutos/gutoflow-modeler> e um
  commit inicial limpo.
- Antes de começar: `git status` limpo e `scripts\check.ps1` passando.
- Crie uma branch por mudança (`feat/...`, `fix/...`, `docs/...`) e commits pequenos em
  Conventional Commits (`feat:`, `fix:`, `perf:`, `docs:`, `test:`, `chore:`, `refactor:`).
- Rode `scripts\check.ps1` antes de cada commit. Atualize `CHANGELOG.md` (seção
  "Não lançado") quando a mudança for visível para a pessoa e as capturas oficiais
  afetadas em `docs/` (`screenshot.png`, `screenshot-light.png` e/ou `presentation.png`)
  quando a tela mudar. Revise `README.md`, `AGENTS.md` e `docs/ROADMAP.md` sempre que o
  comportamento documentado mudar.
- Nunca versione `target/` nem `shots/` (já estão no `.gitignore`).
- **Fluxo de release:** feche `[Não lançado]` no `CHANGELOG.md` com a data, atualize a
  versão em `Cargo.toml` e `Cargo.lock`, rode `scripts\check.ps1` e
  `scripts\build-installer.ps1`; faça commit, crie a tag anotada `vX.Y.Z` no commit
  final e envie `git push origin vX.Y.Z`. O workflow publica instalador, checksums e
  notas. Antes de enviar, confira que a `main` (ou a branch/commit tagueado) contém o
  código lançado; a tag é a fonte da verdade para o workflow. Para gerar só o artefato,
  rode o workflow manualmente (`workflow_dispatch`), que não publica a release.

## 11. Mapa da renomeação (Fluxo Modeler 0.1 → GutoFlow Modeler 0.2)

Se encontrar algum destes nomes antigos, é intencional (compatibilidade) ou é um resquício
a corrigir:

| Antes (0.1) | Agora (0.2) | Onde |
| --- | --- | --- |
| Título "Fluxo · Modelador BPMN" | `APP_NAME` = "GutoFlow Modeler" | `main.rs` |
| Marca "Fluxo" / "MODELADOR BPMN" | "GutoFlow" / "MODELADOR BPMN" | `panels.rs` (`top_bar`) |
| "Sobre o Fluxo", "Sair do Fluxo" | "Sobre o GutoFlow Modeler", "Sair do GutoFlow Modeler" | `panels.rs`, `overlays.rs` |
| crate/bin `fluxo-modeler` 0.1.0 | `gutoflow-modeler` 0.2.0 | `Cargo.toml` |
| formato `fluxo-modeler` | grava `gutoflow-modeler`, lê os dois | `io.rs` |
| extensão `.fluxo` | projeto nativo grava `.bpm`, abre `.bpm`/`.gflow`/`.fluxo`/`.bpmn` | `io.rs`, `app.rs` |
| `%APPDATA%\FluxoModeler` | `%APPDATA%\GutoFlowModeler`, com migração/fallback | `io.rs` |
| `targetNamespace` `fluxo.local` | `gutoflow.local` | `io.rs` (`export_bpmn`) |

Palavras como "fluxo" e "o fluxo tem início e fim" em `model.rs`/`props.rs` são o
substantivo comum (processo/fluxograma), não a marca — podem ficar.

## 12. Limitações conhecidas e perguntas em aberto

Nada disso foi confirmado com a pessoa ainda; trate como hipótese ao priorizar:

- **Comparação com o Bizagi Modeler original:** não foi possível ver o programa original
  (clean room), então não há comparação lado a lado de visual, atalhos ou velocidade com
  fluxos reais da pessoa.
- **Tamanho real dos fluxos:** o teste de carga usa 600 elementos; não se sabe o porte dos
  diagramas reais dela.
- **Integração com o Bizagi Modeler:** o GutoFlow importa o `.bpm` do Bizagi (XPDL 2.2
  em ZIP), mas não exporta de volta para esse formato. A importação pega a página com
  mais elementos; outras páginas, atores, bases de dados, regras de negócio e vínculos
  de anotação ficam de fora. O fluxo real `FRETE_EXTRA_Fluxo_Completo.bpm` foi validado
  em 23/12/2026 (57 elementos, 55 conexões, 5 raias, 1 subprocesso, 3 anotações); ele
  tem 8 avisos de validação que já existem no desenho de origem. O arquivo da pessoa não
  é versionado.
- **Preferência de salvamento:** foram entregues projeto nativo `.bpm`, exportações
  `.gflow`, BPMN 2.0, SVG, PNG, JPG, PDF e CSV, cópia, histórico e autosave. Ainda não há
  salvamento em **nuvem** nem integração com SharePoint/Teams/Drive.
- **Tipografia do PDF:** o PDF vetorial usa Helvetica/WinAnsi embutida nos leitores, o que
  cobre o português; símbolos fora dessa tabela aparecem como `?` no PDF (nas imagens
  PNG/JPG e no SVG as fontes do sistema continuam sendo usadas).
- **Abrir arquivo por duplo clique / "Abrir com":** o instalador associa `.bpm`
  (tarefa marcada por padrão) e o app aceita o caminho posicional; sem o instalador, o
  app continua abrindo pela linha de comando e pelo diálogo Abrir e aceitando arquivos
  arrastados. `.gflow`/`.fluxo`/`.bpmn` ainda não são associados pelo instalador.
- **Ícone do executável:** a janela/taskbar usa o ícone oficial do tema em tempo de
  execução (`icon.rs`) e o instalador usa `installer\gutoflow.ico` nos atalhos e na
  associação, mas o próprio `.exe` ainda não tem recurso de ícone embutido.
- **Atualizações:** só a versão estável mais recente (`releases/latest`) é considerada;
  não há canal beta, atualização diferencial nem rollback automático. A instalação pelo
  próprio app é só para Windows x64; em outros sistemas o download vai pelo navegador.
  O instalador não é assinado digitalmente (SmartScreen pode avisar).
- **Sem servidor de desenvolvimento:** para depurar visualmente, use `--screenshot` e leia
  o PNG gerado.
- **Licenças e marca:** o titular dos direitos autorais está como o nome informal do git
  (`ItsGlutos`); se a pessoa quiser nome completo ou instituição, troque em `LICENSE`,
  `LICENSE-DOCS.md` e `Cargo.toml` (`authors`). Não foi feita busca de anterioridade nem
  registro da marca "GutoFlow" no INPI. O projeto está publicado em
  <https://github.com/ItsGlutos/gutoflow-modeler> (público, branch `main`); os commits
  usam o e-mail noreply do GitHub para não expor o e-mail pessoal. A versão 0.6.1 é a
  atual, com tag `v0.6.1` e instalador publicado no GitHub Releases em 31/12/2026; as
  versões 0.6.0, 0.5.0 e 0.4.0 continuam no histórico. O workflow de release segue sendo
  o caminho para as próximas versões.

O roteiro sugerido de próximos passos está em [`docs/ROADMAP.md`](docs/ROADMAP.md).

## 13. Definição de pronto para uma mudança

- [ ] `scripts\check.ps1` termina com "Tudo certo".
- [ ] Se a mudança toca código, `scripts\build-installer.ps1` compila o instalador e gera
      o `SHA256SUMS.txt`; números de versão, tag do workflow e CHANGELOG estão alinhados
      quando for um lançamento.
- [ ] Comportamento novo tem teste (unitário em `io.rs`/`model.rs` ou de interface em `tests.rs`).
- [ ] Nenhum texto em outra língua apareceu na interface; nenhuma menção à marca antiga fora
      da tabela de compatibilidade.
- [ ] Se a tela mudou, as capturas oficiais afetadas em `docs/` (`screenshot.png`,
      `screenshot-light.png`, `presentation.png`) foram refeitas e conferidas a olho.
- [ ] `README.md`, `AGENTS.md`, `docs/ROADMAP.md` e `CHANGELOG.md` refletem a mudança
      (incluindo contagem de testes, atalhos e formatos, quando aplicável).
- [ ] Commit no padrão Conventional Commits (`docs:`, `feat:`, `fix:` etc.).
- [ ] Se mudou dependências, `scripts\third-party.ps1` foi rodado e
      `THIRD_PARTY_NOTICES.md` está atualizado; nenhum arquivo de terceiros entrou sem
      licença compatível e registro de origem.
- [ ] Nenhum arquivo fora deste repositório foi tocado.
