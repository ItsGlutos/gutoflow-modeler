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
- **Instalação e atualização:** versão 0.3.0, instalador Inno Setup por usuário
  (`scripts\build-installer.ps1`), associação de `.bpm`, atalhos e desinstalador.
  Atualização pelo GitHub Releases dentro do app, com verificação diária opcional,
  download HTTPS, conferência SHA-256, instalação silenciosa e reabertura. Workflow
  `.github/workflows/release.yml` publica instalador, checksums e notas a partir de tags
  `vX.Y.Z`.
- **Qualidade:** 53 testes automáticos e `scripts\check.ps1` cobrindo formatação, Clippy,
  testes, build, `--screenshot` e `--screenshot-presentation`. No GitHub Actions, o
  runner não tem OpenGL 2.0: o workflow usa `-SkipScreenshots` e as capturas ficam para
  a verificação local.
- **Publicação:** o código, o instalador e o workflow estão prontos. A primeira release
  pública ainda depende de integrar a branch atual à `main` e enviar a tag `v0.3.0`; até
  então a consulta ao GitHub Releases encontra “nenhuma versão publicada”.

## Primeiro: lançar e ouvir quem usa

1. Integrar as mudanças na `main`, rodar `scripts\check.ps1` e
   `scripts\build-installer.ps1`, enviar a tag `v0.3.0` e conferir a release publicada
   (instalador, `SHA256SUMS.txt` e notas).
2. Pedir para a pessoa instalar pelo `GutoFlow-Modeler-Setup-0.3.0.exe` em um perfil
   limpo, abrir um `.bpm` por duplo clique, desinstalar e reinstalar. Confirmar que o
   aviso do SmartScreen (instalador sem assinatura) ficou claro.
3. Depois de lançar a 0.3.0, preparar uma 0.3.1 de teste e confirmar de ponta a ponta:
   aviso diário, janela de atualização, download, checksum, salvar abas sujas,
   fechamento, reinstalação e reabertura na versão nova. Testar também “Abrir no GitHub”,
   “Depois”, desligar a verificação automática e ficar sem internet.
4. Mostrar o instalador e a janela de atualização para a pessoa e perguntar o que ficou
   confuso ou faltou.

## Candidatos de alto valor

- **Assinatura de código:** comprar/obter um certificado de assinatura Authenticode e
  configurar `SignTool` no `.iss` e no workflow, eliminando o aviso do SmartScreen.
  Enquanto não houver certificado, não prometer assinatura na interface.
- **Embutir o ícone no `.exe`:** hoje os atalhos e a associação usam
  `installer\gutoflow.ico`; o executável em si continua sem recurso de ícone.
- **Mais associações:** oferecer `.gflow`, `.fluxo` e `.bpmn` como tarefas opcionais do
  instalador (hoje só `.bpm`, para não roubar extensões genéricas).
- **Canal de pré-lançamento:** permitir `releases` em modo beta, com escolha explícita
  na interface; hoje só a última versão estável é considerada.
- **Atualização mais visível sem interromper:** verificar também ao voltar do modo
  apresentação ou a cada poucas horas com o app aberto; hoje a checagem automática é no
  máximo uma vez por dia ao abrir.
- **Salvar em nuvem:** OneDrive/SharePoint ou Google Drive (exigem autenticação e rede;
  só fazer se a pessoa pedir).
- **Fluxo de aprovação visual:** já existe o painel Verificar; acrescentar sugestões de
  correção com um clique (ex.: “adicionar evento de fim”).
- **Modelos prontos:** biblioteca de processos-modelo (compras, férias, atendimento) além
  do exemplo embutido.
- **Mais BPMN:** grupos, anotações de texto ligadas a elementos, pools separados,
  marcadores de evento, exportação BPMN com metadados de documentação por elemento.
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
