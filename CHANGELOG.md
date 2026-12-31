# Changelog

Todas as mudanças visíveis para quem usa o GutoFlow Modeler ficam registradas aqui.
O formato segue [Keep a Changelog](https://keepachangelog.com/pt-BR/1.1.0/) e a versão
segue [Versionamento Semântico](https://semver.org/lang/pt-BR/).

## [0.6.1] — 31/12/2026

### Corrigido

- **Aviso de atualização ao abrir e durante o uso:** o GutoFlow agora consulta o GitHub
  Releases assim que cada sessão começa, mesmo que a sessão anterior tenha consultado há
  pouco tempo, e repete a consulta a cada 15 minutos enquanto o aplicativo estiver aberto.
  Antes, a consulta automática só acontecia uma vez a cada 24 horas; por isso um release
  publicado pouco depois de uma consulta podia não aparecer ao reabrir o GutoFlow. Se o
  aviso for fechado em **Depois**, ele volta a ser oferecido na próxima abertura. A opção
  de desligar a verificação automática continua disponível na janela de atualização.

## [0.6.0] — 31/12/2026

### Adicionado

- **Ícone oficial por tema:** a barra superior e o ícone da janela/taskbar passam a usar
  a arte oficial do GutoFlow. O tema claro mostra o ícone de fundo amarelo com símbolo
  escuro e o tema escuro mostra o de fundo escuro com símbolo amarelo (contraste de
  ~7,9:1 nos dois). A janela já abre com o ícone do tema salvo e o botão de tema ou
  Ctrl+Shift+L atualiza o logotipo e o ícone da janela na hora.
- **Instalador:** `installer\gutoflow.ico` passa a ser o `.ico` oficial escuro, usado no
  Setup, nos atalhos, na associação `.bpm` e no desinstalador; o antigo gerador procedural
  `scripts\make-icon.ps1` foi removido e `build-installer.ps1` falha claramente se o
  arquivo oficial faltar.
- **Navegação guiada no modo apresentação:** o modo agora começa no evento inicial e
  destaca o elemento atual. As setas ligadas a ele ficam realçadas e podem ser clicadas
  para escolher o caminho exato; no teclado, **→** avança, **←** retrocede e **↑/↓**
  funcionam apenas quando o fluxo tem um caminho visual naquela direção. A câmera desliza
  até o próximo elemento e uma barra discreta no rodapé mostra o elemento foco, os botões
  de anterior/próximo e as direções disponíveis. As setas são desenhadas pelo próprio
  aplicativo, sem depender de glifos de fonte.
- **Entrada em gaveta no modo apresentação:** ao iniciar a apresentação, os menus, as
  barras, a paleta e o inspetor saem suavemente pelas bordas da janela, escalonados e
  com desaceleração. A câmera acompanha a transição até o diagrama ajustado à tela, e
  cliques nos painéis em movimento são bloqueados.
- **Legendas sempre legíveis e tecla visível em cada caminho:** o contorno do elemento
  atual agora mede a legenda e envolve o símbolo e todo o texto, inclusive nomes longos
  em duas linhas. Cada seta disponível ganha uma pequena tecla desenhada com a seta na
  direção do caminho; a tecla também é clicável e escolhe aquele ramo exato.

### Corrigido

- **Documentação:** removida a rotulagem incorreta do projeto como "recurso educacional
  aberto (REA)". O GutoFlow Modeler é um projeto de código aberto (código MIT e
  documentação CC BY 4.0); neste repositório, REA é somente a skill/MCP de engenharia
  reversa `reverse-engineer-anything`.

## [0.5.0] — 23/12/2026

### Segurança

- **Auditoria de segurança pesada (23/12/2026):** revisão independente com agente
  hacker ético somente leitura e correções aplicadas. Documento completo em
  `SECURITY.md` e achados/correções em `docs/SECURITY-AUDIT.md`.
- **Primeira versão com as correções da auditoria:** a 0.4.0 foi publicada antes da
  revisão de segurança e não contém estas proteções. Quem ainda usa a 0.4.0 deve
  instalar a 0.5.0.
- **Importação de documentos hostis:** limites de bytes e de estrutura (projeto/autosave
  64 MiB, BPMN 16 MiB, config 1 MiB, 2.000 elementos, 3.000 conexões, 500 raias, 512
  waypoints), XML sem DTD e com limite de nós, limites por página/total no Bizagi e
  validação de geometria finita, IDs únicos e `next_id` normalizado. A grade do quadro
  não entra mais em laço infinito com coordenadas extremas e a validação ficou O(nós +
  fluxos).
- **Exportação CSV:** fórmulas de planilha iniciadas por `=`, `+`, `-` ou `@` são
  neutralizadas com prefixo `'`; quebras de linha e aspas são tratadas. SVG/BPMN
  substituem caracteres de controle inválidos em XML.
- **Atualizador:** instalador exato da versão anunciada (sem fallback para outra versão),
  URL de release/download/asset estrita, checksums sem duplicatas, HTTPS sem downgrade
  para HTTP, verificação da URL final em hosts oficiais do GitHub, pasta de download
  exclusiva/imprevisível, `.part` com `create_new` e reverificação do SHA-256 antes de
  executar. `rundll32.exe` é chamado por caminho absoluto.
- **Gravação de arquivos:** temporários exclusivos e aleatórios (`create_new`) para
  projetos, backups, config e autosave; backup sem seguir links; `APPDATA` ausente não
  cai mais no diretório atual; nomes sugeridos de Salvar cópia/exportações são
  sanitizados.
- **Workflow de release:** permissões mínimas por job, actions fixadas por SHA, checkout
  de build sem credenciais persistidas, tag via ambiente, publicação apenas em push de
  tag `v*`, conferência de SHA-256 antes de publicar e Inno Setup fixado em 6.7.1 no
  fallback do Chocolatey.
- **Dependências:** versões diretas fixadas com `=` nas versões do `Cargo.lock`,
  `scripts\check.ps1` com `--locked` e `overflow-checks` no perfil de release.
- **Risco residual documentado:** o instalador e a atualização ainda não têm assinatura
  digital independente (Authenticode/assinatura destacada); a assinatura fica para um
  próximo momento e está registrada em `SECURITY.md`.

### Alterado

- **Autosave de todas as abas sujas:** a cada 20 s o GutoFlow grava
  `%APPDATA%\GutoFlowModeler\autosave-tabs.bpm` com todas as abas com alterações e o
  índice da aba ativa. Na reabertura após um fechamento inesperado, **Recuperar** abre
  cada uma como um diagrama próprio, ainda não salvo, na mesma ordem. O formato aceita até
  256 abas/64 MiB e mantém a leitura dos autosaves antigos de aba única (`autosave.bpm`,
  `autosave.gflow` e `autosave.fluxo`) como fallback. Isso resolve o risco residual F-15
  da auditoria.
- **Criar a partir de um elemento arrastando até o ponto desejado:** a janela que abre
  ao clicar em um elemento não coloca mais o próximo elemento automaticamente. Escolha
  um tipo e arraste-o da janela até o quadro: um fantasma do elemento acompanha o
  ponteiro, com a seta partindo do elemento de origem. Soltar cria o elemento e a
  conexão no ponto escolhido, dentro da raia correspondente; um clique simples ou
  soltar fora do quadro não cria nada.
- **Setas em tempo real durante o arraste:** a seta do novo elemento é recalculada a
  cada movimento do ponteiro. Com **Precisão** ligada, ela tenta desviar dos elementos
  e das outras setas, e as setas já existentes também são replanejadas ao vivo quando
  o elemento arrastado (novo ou existente) passa a atrapalhá-las. Quando não há rota
  livre possível, o GutoFlow mantém a melhor rota disponível e mostra os avisos de
  cruzamento; ao soltar, o resultado é um único passo de desfazer.

## [0.4.0] — 23/12/2026

### Adicionado

- **Abrir projetos do Bizagi Modeler:** arquivos `.bpm` gravados pelo Bizagi
  (pacote ZIP com páginas XPDL 2.2) agora são reconhecidos pelo conteúdo e abertos
  pelo GutoFlow, sem precisar renomear nem converter à parte. São importados a
  página com mais elementos, os nomes completos, as descrições, as raias, as
  posições e dimensões dos elementos, os rótulos, as anotações e os trajetos das
  conexões. Tarefas, eventos de início, fim e intermediários, decisões exclusiva,
  paralela e inclusiva, subprocessos e notas de texto viram elementos editáveis.
- **Raias de até 100 mil pixels:** os diagramas importados do Bizagi mantêm a
  largura original das raias e as coordenadas dos elementos, em vez de serem
  espremidos nos 1200 pixels padrão. Essa largura é guardada no projeto nativo
  (campo opcional `lane_width`), no BPMN e nas imagens SVG e PDF. Projetos antigos
  continuam abrindo com a largura padrão.
- **O arquivo do Bizagi não é sobrescrito:** um `.bpm` do Bizagi abre como uma aba
  ainda não salva; **Salvar** pede um destino para o projeto nativo do GutoFlow. O
  aviso e a janela **Ajuda → Atalhos e dicas** explicam que a importação gera um
  projeto do GutoFlow.

### Observações

- Esta versão importa do Bizagi para o GutoFlow. A exportação de um projeto do
  GutoFlow de volta para o formato do Bizagi não faz parte desta versão.
- Só a página principal (a que tem mais elementos) de cada arquivo do Bizagi é
  importada; outras páginas, atores, bases de dados e regras de negócio do Bizagi
  não são copiados. O subprocesso vira um elemento do tipo Subprocesso, sem abrir
  internamente a página correspondente.
- A importação foi validada com um fluxo real de frete extra (57 elementos, 55
  conexões, 5 raias e 1 subprocesso). O teste automatizado usa um arquivo Bizagi
  sintético; o arquivo real não é versionado.

## [0.3.0] — 23/12/2026

### Adicionado

- **Instalador para Windows:** `GutoFlow-Modeler-Setup-0.3.0.exe`, gerado com Inno
  Setup por `scripts\build-installer.ps1`. Instala só para o usuário atual (sem UAC),
  em `%LOCALAPPDATA%\Programs\GutoFlow Modeler`, cria atalhos no menu Iniciar e um
  atalho opcional na área de trabalho, instala guia, licenças e capturas, e traz
  desinstalador. O instalador é leve, não pede senha de administrador e ainda não tem
  assinatura digital de código.
- **Abrir projeto por duplo clique:** o instalador associa arquivos `.bpm` ao GutoFlow
  Modeler (tarefa marcada por padrão). O executável aceita o caminho do projeto como
  argumento posicional e abre o arquivo na inicialização; ao desinstalar, a associação
  só é removida se ainda apontar para o GutoFlow.
- **Atualizações ligadas ao GitHub Releases:** o aplicativo consulta
  `releases/latest` no repositório oficial, no máximo uma vez por dia, e abre uma
  janela própria quando há uma versão mais nova. Em **Ajuda → Verificar atualizações**
  (ou no botão da janela **Sobre**), a verificação pode ser feita a qualquer momento.
  A janela mostra a versão atual, a nova versão e as novidades, e oferece **Baixar e
  instalar**, **Abrir no GitHub** ou **Depois**.
- **Atualização em três passos:** o botão **Baixar e instalar** baixa o instalador
  oficial e o `SHA256SUMS.txt` por HTTPS, confere a soma SHA-256 e só então abre o
  instalador. Se houver diagramas com alterações não salvas, eles são salvos antes; o
  GutoFlow fecha, a nova versão é instalada e o programa abre de novo. As verificações
  fazem só requisições ao GitHub (sem telemetria nem envio de diagramas) e podem ser
  desligadas na própria janela de atualização; a preferência fica em `config.json`
  (`check_updates` e `last_update_check`). O download fica em
  `%TEMP%\GutoFlowModeler\updates`.
- **Publicação automática no GitHub Releases:** `.github/workflows/release.yml` roda
  formatação, Clippy, testes e build, compila o instalador, gera o `SHA256SUMS.txt`,
  monta as notas a partir deste changelog (`scripts\release-notes.ps1`) e publica
  instalador e checksums na release da tag `vX.Y.Z`. As capturas de tela exigem OpenGL
  2.0 e ficam para o `check.ps1` local; o runner usa `-SkipScreenshots`. O workflow
  também pode ser executado manualmente para gerar o artefato sem publicar.
- **Ícone do instalador:** `installer\gutoflow.ico`, desenhado por
  `scripts\make-icon.ps1` a partir do mesmo logotipo procedural do aplicativo; é usado
  nos atalhos, no desinstalador e na associação de `.bpm`.
- **Modo apresentação (F5):** o botão **Apresentar**, o menu **Exibir → Modo
  apresentação** ou **F5** escondem menus, painéis e barras de edição e deixam só o
  diagrama, ajustado à tela. O quadro fica somente para leitura: arrastar move a tela,
  a roda rola e Ctrl+roda (ou Ctrl+=/− e Ctrl+0) controla o zoom; cliques, duplo
  clique, seleção, atalhos de edição e arquivos arrastados não alteram o projeto. As
  barras de controle (sair, zoom e ajustar à tela) ficam recolhidas acima e abaixo da
  janela e deslizam para dentro quando o ponteiro encosta na borda, sumindo de novo ao
  sair. Ao entrar, sempre aparece o aviso **“Modo apresentação · Pressione ESC para
  sair”**; **ESC** (ou **F5**) volta ao editor sem desfazer nada. Se houver alterações
  não salvas e a janela for fechada durante a apresentação, o programa volta ao editor
  e pergunta antes de sair.
- **Projeto nativo `.bpm`:** arquivos criados e modificados pelo GutoFlow Modeler agora
  usam a extensão `.bpm` (continua sendo o projeto JSON legível `gutoflow-modeler`), com
  cópia de segurança `.bpm.bak` e autosave `autosave.bpm`. Projetos `.gflow` da versão
  0.2 e `.fluxo` da 0.1 continuam abrindo, e o autosave antigo é consultado se o novo
  não existir.
- **Exportar em `.gflow`:** o projeto continua podendo ser exportado como cópia editável
  `.gflow` pelo menu **Exportar**, além de BPMN 2.0.
- **Exportar em JPG:** imagem limpa do diagrama em `.jpg`, em fundo claro, pelo menu
  **Exportar** e pela opção de linha de comando `--export-jpg`.
- **Exportar em PDF:** documento vetorial de uma página com raias, setas, rótulos,
  eventos, decisões e atividades, pronto para imprimir, pelo menu **Exportar** e pela
  opção `--export-pdf`. Usa as fontes padrão Helvetica/WinAnsi (sem dependência nova) e
  preserva acentos do português.
- **Tema claro e escuro:** botão **Tema claro** / **Tema escuro** sempre visível na barra
  superior, com ícone de sol ou lua, e atalho **Ctrl+Shift+L**. A troca atualiza toda a
  interface — barras, painéis, menus, janelas, avisos, quadro, minimapa e seleção — sem
  alterar o diagrama nem o histórico de desfazer. A preferência fica salva em
  `config.json`; configurações antigas continuam abrindo no tema escuro.
- **Destaque amarelo nos dois temas:** ações principais, ferramentas ativas, seleção,
  conexões, alças e foco usam a mesma família de amarelo. Sobre o amarelo, os textos e
  ícones ficam escuros; no tema claro, contornos e textos de destaque usam um dourado
  mais profundo para manter a leitura.
- **Criar a partir do elemento:** clicar em qualquer elemento do diagrama abre uma
  janela com os 11 tipos que podem ser criados como próximo passo (todos, exceto um
  novo evento de início). Ao escolher, o elemento entra na mesma linha de centro do
  elemento clicado, dentro de uma raia quando couber, na posição livre mais próxima e
  já ligado por uma seta ortogonal que desvia de elementos e setas existentes. A
  criação inteira é um único passo de desfazer.
- **Excluir arrastando para a paleta:** ao levar elementos do quadro até o menu
  lateral, ele recebe um leve blur de verdade e mostra o aviso vermelho
  **"Solte aqui para deletar"**. Soltar ali remove os elementos arrastados e as
  conexões ligadas a eles; soltar no quadro continua movendo. A ação é reversível.
- **Setas ajustáveis:** selecionar uma conexão mostra alças no meio de cada trecho
  reto. Arrastar um trecho muda sua trajetória mantendo segmentos retos e ângulos de
  90°, com as pontas presas aos elementos. O trajeto fica guardado no projeto e pode
  ser redefinido para o automático no painel de propriedades.
- **Modo Precisão:** botão entre **Encaixar** e **Modo turbo**. Ligado, replaneja as
  conexões existentes e novas que cruzam elementos ou que se cruzam perpendicularmente
  com outras setas, respeitando a régua de encaixe e as raias. O replanejamento ao
  ativar é um passo de desfazer; desligado, oculta os alertas e novas setas voltam à
  rota automática.
- **Alertas de sobreposição:** com a Precisão ligada, cada seta que atravessa um elemento
  ou cruza outra seta em ângulo reto ganha um **!** vermelho ao lado do trecho — uma
  exclamação por conflito, não por elemento. Sobreposições no mesmo eixo
  (horizontal × horizontal ou vertical × vertical) e encostos sem cruzamento são ignorados.
- **Régua de alinhamento magnética:** ao mover elementos, centros e bordas se alinham
  aos elementos próximos com guias tracejadas; a mesma régua posiciona os novos
  elementos criados pelo clique.
- **Rotas persistentes e compatíveis:** trajetos ajustados e rotas de precisão são
  gravados no projeto `.bpm` (e na exportação `.gflow`) e nos waypoints do BPMN 2.0
  (DI), exportados em SVG/PNG/JPG/PDF e reabrem iguais. Projetos e preferências antigos
  continuam abrindo; os novos campos são opcionais e a preferência `precision` entra
  desligada por padrão.
- **Licenças abertas:** código sob MIT (`LICENSE`,
  campo `license` no `Cargo.toml` e linha SPDX nos arquivos de `src/` e `scripts/`),
  documentação sob CC BY 4.0 com o texto legal em português (`LICENSE-DOCS.md`) e avisos
  de terceiros com as licenças de todos os pacotes e das fontes embutidas
  (`THIRD_PARTY_NOTICES.md`, refeito por `scripts/third-party.ps1`).
- Seção "Licença" no `README.md` e regras de licença no `AGENTS.md`.
- **Repositório público:** <https://github.com/ItsGlutos/gutoflow-modeler>, com o código
  sob MIT e a documentação sob CC BY 4.0.

### Mudado

- **Documentação e capturas oficiais:** `README.md`, `AGENTS.md`, `docs/ROADMAP.md` e
  este changelog foram revisados para refletir o projeto nativo `.bpm`, as exportações
  atuais, os temas, a Precisão e o modo apresentação. As três capturas de `docs/`
  (tema escuro, tema claro e modo apresentação) foram refeitas a partir do aplicativo.
- **Verificação automática:** `scripts\check.ps1` agora também gera e valida uma captura
  do modo apresentação (`--screenshot-presentation`), além da captura normal.
- **Elementos do fluxograma no tema claro:** eventos, atividades e decisões deixam o
  fundo branco e ganham corpo preenchido com um tom claro da própria cor da categoria,
  borda colorida mais firme e preenchimento chapado na íntegra — sem brilho, reflexo,
  iluminação ou sombra. Os painéis, as conexões, as notas, o tema escuro e os
  preenchimentos personalizados escolhidos pela pessoa continuam como estavam.
- Projeto movido para `C:\opencode\gutoflow-modeler`, agora com o repositório git na
  raiz (antes o código ficava numa subpasta `app`); comandos e guias atualizados.
- Textos de ajuda e dicas passam a falar em **bolinhas de conexão** e **alça do trecho**,
  sem depender da cor antiga.

### Corrigido

- Os nomes das decisões (gateways) agora aparecem também nas exportações SVG e PDF.
- A **Precisão** agora pode ser desligada de fato: com o botão desativado, nenhum **!**
  aparece e as novas setas usam a rota automática; com ele ativado, rotas antigas que
  cruzam elementos ou outras setas também são recalculadas.
- O **!** de cruzamento entre setas só aparece em cruzamentos perpendiculares
  (vertical × horizontal ou horizontal × vertical); sobreposições no mesmo sentido
  deixaram de ser sinalizadas.

### Notas da versão

- A versão do crate/binário passa a ser **0.3.0**. A atualização pelo próprio
  aplicativo usa a API HTTPS do GitHub por meio do WinHTTP do Windows e um SHA-256
  interno; nenhuma dependência Rust nova foi adicionada.
- O total de testes automáticos passa a ser 53 (os 40 anteriores, 12 do atualizador e 1
  dos argumentos de linha de comando).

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
