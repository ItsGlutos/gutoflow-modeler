# Roteiro de melhorias — GutoFlow Modeler

Guia curto para o próximo agente decidir o que fazer depois. As prioridades devem ser
confirmadas com a pessoa (veja as perguntas em aberto no `AGENTS.md`, seção 12).

## Estado atual (31/12/2026)

- **Edição:** 12 tipos de elementos BPMN, raias, abas com desfazer/refazer, criação
  encadeada a partir de um elemento arrastando o novo tipo até o ponto desejado,
  conexões com trajetos ajustáveis, Precisão recalculando setas em tempo real durante o
  arraste, alinhamento magnético, exclusão arrastando para a paleta e modo turbo.
- **Visualização:** temas claro e escuro, com preenchimento chapado por categoria no tema
  claro e ícones oficiais por tema na barra superior, na janela e na taskbar, além do
  modo apresentação somente leitura com navegação guiada pelas setas do fluxo e pelo
  teclado, câmera animada, barras que aparecem nas bordas e entrada em gaveta dos painéis
  do editor.
- **Arquivos:** projeto nativo `.bpm` (JSON legível), leitura de `.gflow` e `.fluxo`
  antigos, importação de `.bpm` do Bizagi Modeler (XPDL 2.2 em ZIP, com raias largas),
  exportações `.gflow`, BPMN 2.0, SVG, PNG, JPG, PDF e CSV, cópia de segurança `.bak`,
  autosave de todas as abas sujas (com fallback para autosaves antigos) e histórico de
  versões.
- **Instalação e atualização:** versão 0.6.1, instalador Inno Setup por usuário
  (`scripts\build-installer.ps1`), associação de `.bpm`, atalhos e desinstalador.
  Atualização pelo GitHub Releases dentro do app, com verificação automática opcional (ao
  abrir e a cada 15 minutos durante o uso), download HTTPS sem downgrade, URL final
  oficial, instalador exato da versão, checksum SHA-256 reverificado antes de executar,
  pasta de download exclusiva, instalação silenciosa e reabertura. Workflow
  `.github/workflows/release.yml` com permissões mínimas por job, actions fixadas por
  SHA, tag via ambiente, publicação apenas em push de tag `vX.Y.Z` e conferência de
  checksum antes de publicar.
- **Segurança:** auditoria de 23/12/2026 concluída e publicada pela primeira vez na 0.5.0
  (veja `SECURITY.md` e
  `docs/SECURITY-AUDIT.md`): limites de importação e de XML/ZIP, validação de geometria e
  IDs, grade limitada, CSV sem fórmulas, escrita atômica com temporários exclusivos,
  autosave multiabas com leitura dos autosaves antigos, atualizador endurecido e workflow
  de release com privilégio mínimo. A 0.4.0 foi publicada antes da auditoria e não contém
  essas correções. Risco residual: assinatura digital do instalador e da atualização
  (F-10), adiada para um próximo momento.
- **Qualidade:** 86 testes automáticos e `scripts\check.ps1` cobrindo formatação, Clippy,
  testes, build, `--screenshot` e `--screenshot-presentation`. No GitHub Actions, o
  runner não tem OpenGL 2.0: o workflow usa `-SkipScreenshots` e as capturas ficam para
  a verificação local.
- **Publicação:** a versão 0.6.1 está publicada no GitHub Releases (tag `v0.6.1`) com o
  instalador, o `SHA256SUMS.txt` e as notas; as versões 0.6.0 e 0.5.0 continuam no
  histórico. O workflow de release segue validado para as próximas tags `vX.Y.Z`.

## Primeiro: lançar e ouvir quem usa

1. Conferir a release publicada em
   <https://github.com/ItsGlutos/gutoflow-modeler/releases/tag/v0.6.1> (instalador,
   `SHA256SUMS.txt` e notas) e pedir para a pessoa instalar pelo
   `GutoFlow-Modeler-Setup-0.6.1.exe` em um perfil
   limpo, abrir um `.bpm` por duplo clique, desinstalar e reinstalar. Confirmar que o
   aviso do SmartScreen (instalador sem assinatura) ficou claro.
2. Preparar uma versão de teste (por exemplo, 0.6.2) e confirmar de ponta a ponta: aviso
   automático ao abrir e durante o uso, janela de atualização, download, checksum, salvar
   abas sujas, fechamento, reinstalação e reabertura na versão nova. Testar também “Abrir
   no GitHub”, “Depois”, desligar a verificação automática e ficar sem internet.
3. Mostrar o instalador e a janela de atualização para a pessoa e perguntar o que ficou
   confuso ou faltou.
4. Testar a importação com outros `.bpm` reais do Bizagi (outras versões, pools
   múltiplos, raias sem geometria, arquivos grandes) e confirmar com a pessoa quais
   metadados do Bizagi precisam ser preservados.

## Candidatos de alto valor

- **Assinatura de código (adiada para outro momento):** comprar/obter um certificado de
  assinatura Authenticode e configurar `SignTool` no `.iss` e no workflow, eliminando o
  aviso do SmartScreen. Idealmente também verificar a assinatura (ou uma assinatura
  destacada com chave pública fixa) dentro do atualizador antes de executar o instalador.
  Enquanto não houver assinatura, não prometer assinatura na interface.
- **Fuzzing e auditoria de dependências:** adicionar `cargo audit`/OSV em CI com rede e
  fuzz targets locais para JSON, XML BPMN e ZIP/XPDL; testar o atualizador com servidor
  HTTPS local isolado (incluindo redirecionamentos e `verify_final_url`).
- **Embutir o ícone no `.exe`:** a janela/taskbar já usa a arte oficial por tema em tempo
  de execução e os atalhos e a associação usam `installer\gutoflow.ico`; o executável em si
  continua sem recurso de ícone embutido.
- **Mais associações:** oferecer `.gflow`, `.fluxo` e `.bpmn` como tarefas opcionais do
  instalador (hoje só `.bpm`, para não roubar extensões genéricas).
- **Canal de pré-lançamento:** permitir `releases` em modo beta, com escolha explícita
  na interface; hoje só a última versão estável é considerada.
- **Notificação nativa de atualização:** hoje o aviso é a janela do próprio GutoFlow,
  exibida na consulta ao abrir ou em até 15 minutos com o app aberto. Avaliar uma
  notificação do Windows que apareça mesmo com o GutoFlow minimizado.
- **Salvar em nuvem:** OneDrive/SharePoint ou Google Drive (exigem autenticação e rede;
  só fazer se a pessoa pedir).
- **Fluxo de aprovação visual:** já existe o painel Verificar; acrescentar sugestões de
  correção com um clique (ex.: “adicionar evento de fim”).
- **Modelos prontos:** biblioteca de processos-modelo (compras, férias, atendimento) além
  do exemplo embutido.
- **Mais BPMN:** grupos, anotações de texto ligadas a elementos, pools separados,
  marcadores de evento, exportação BPMN com metadados de documentação por elemento.
- **Integração Bizagi bidirecional:** exportar um projeto do GutoFlow como `.bpm` do
  Bizagi Modeler (XPDL 2.2 em ZIP) e importar as demais páginas, atores e bases de dados.
  A importação atual é somente do Bizagi para o GutoFlow e pega a página principal.
- **Acessibilidade e teclado:** navegação por Tab entre painéis, tamanho de fonte
  ajustável, atalhos para alternar abas (Ctrl+Tab / Ctrl+W) e para abrir os menus pelo
  teclado.

## Qualidade, desempenho e manutenção

- **Teste de fumaça do instalador no CI:** instalar em silêncio em uma pasta temporária,
  conferir arquivos, atalhos e associação, e desinstalar; hoje o workflow só compila e
  confere o hash do instalador. Fazer isso em um runner descartável ou numa máquina
  virtual, nunca no perfil de quem usa.
- **Teste ponta a ponta do atualizador:** subir um servidor HTTPS de mentira com um JSON
  de release e um instalador falso assinado pelo checksum, e exercitar o download real
  sem depender de uma release pública. Hoje os testes do atualizador são unitários e não
  acessam a rede.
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
