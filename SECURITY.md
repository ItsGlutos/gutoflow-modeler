# Segurança do GutoFlow Modeler

Este documento descreve a política de segurança, o modelo de ameaças, as proteções
implementadas e os riscos residuais conhecidos do **GutoFlow Modeler**. Ele acompanha o
código do repositório e deve ser atualizado sempre que uma mudança alterar entradas,
gravação de arquivos, atualização, instalador, workflow de publicação ou dependências.

- Versão documentada: **0.6.1** (release de 31/12/2026).
- Data da última auditoria: **23/12/2026**.
- Relatório detalhado dos achados e correções: [`docs/SECURITY-AUDIT.md`](docs/SECURITY-AUDIT.md).
- Código sob licença MIT; documentação sob CC BY 4.0 (`LICENSE`, `LICENSE-DOCS.md`).

A versão 0.5.0 é o primeiro instalador a conter as correções da auditoria de 23/12/2026.
A 0.4.0 foi publicada antes da revisão de segurança e não contém as proteções descritas
aqui para F-01 a F-15; quem ainda usa a 0.4.0 deve atualizar. As versões 0.6.0 e 0.6.1
mantêm essas proteções. A 0.6.0 trouxe mudanças de interface (ícones oficiais embutidos
em tempo de compilação e navegação guiada no modo apresentação); a 0.6.1 corrige apenas a
cadência das consultas automáticas ao GitHub Releases, sem novas dependências, entradas
de arquivo ou dados enviados.

## Como relatar uma vulnerabilidade

Não abra uma issue pública com detalhes que permitam explorar o problema. Use o recurso
**Report a vulnerability / Security advisories** do repositório no GitHub
(<https://github.com/ItsGlutos/gutoflow-modeler/security/advisories/new>) ou entre em
contato privado pelo perfil do mantenedor no GitHub. Inclua, se possível:

1. versão do GutoFlow Modeler e do Windows;
2. descrição do impacto e do limite de confiança afetado;
3. passos mínimos de reprodução com um arquivo de teste **sem dados reais**;
4. evidência (trecho de código, mensagem ou captura) e sugestão de correção, se houver.

Não envie arquivos pessoais, credenciais ou dados de terceiros. Vulnerabilidades
confirmadas serão corrigidas e registradas no `CHANGELOG.md` e neste documento.

## Modelo de ameaças

### Ativos protegidos

- Os projetos e diagramas da pessoa usuária (`.bpm`, `.gflow`, `.fluxo`, `.bpmn`).
- Os arquivos de preferências e recuperação em `%APPDATA%\GutoFlowModeler`.
- A integridade do executável instalado e do instalador distribuído.
- O computador da pessoa usuária (execução local, arquivos gravados, abas do navegador
  abertas pelo aplicativo).
- A cadeia de publicação no GitHub (código, tag, workflow, token e release).

### Fronteiras de confiança

| Fronteira | Ator de menor confiança | Entrada / ação | Controle principal |
| --- | --- | --- | --- |
| Documento não confiável → editor | Quem fornece um `.bpm`, `.bpmn`, `.xml`, `.gflow` ou `.fluxo` | Abrir, arrastar e soltar ou passar o caminho na linha de comando | Limites de bytes e elementos, XML sem DTD, validação de geometria/IDs, laço de grade limitado, truncamento seguro |
| Documento não confiável → planilha | Quem fornece o diagrama com rótulos maliciosos | Exportar CSV e abrir no Excel/LibreOffice | Células escapadas e prefixo `'` para fórmulas |
| Documento não confiável → XML/SVG/PDF | Quem fornece o diagrama | Exportar BPMN/SVG/PDF | Escape de XML/PDF, caracteres de controle substituídos, geometria validada |
| Diretório compartilhado → gravação | Outro processo/usuário com escrita na pasta de destino ou temporária | Salvar, exportar, autosave, config | Arquivo temporário exclusivo (`create_new`), nome aleatório, rename atômico, `data_base` sem fallback para o diretório atual |
| Rede → atualizador | Atacante de rede / servidor comprometido / redirect | Verificar e baixar atualização | HTTPS obrigatório, redirect sem downgrade HTTPS→HTTP, URL final em host oficial, nomes e URLs exatos da release, SHA-256, diretório privado, reverificação antes de executar |
| Release/CI → usuários | Quem controla tag, release, token ou ação de CI | Publicar instalador e checksums | Permissões por job, `persist-credentials: false`, actions fixadas por SHA, tag via ambiente, publicação só em push de tag, conferência de SHA-256 antes de publicar |
| Desenvolvedor → repositório | Ferramentas locais/opcionais | Abrir o projeto no OpenCode | MCP local opcional documentado; não faz parte do executável distribuído |

### Fora do escopo / mesma autoridade

- Um processo malicioso rodando **como o mesmo usuário** já pode ler os arquivos desse
  usuário, alterar `%APPDATA%` e substituir o executável; isso não é tratado como ganho de
  privilégio pelo aplicativo.
- O instalador é executado pelo usuário, sem elevação (`PrivilegesRequired=lowest`), e
  **não possui assinatura de código Authenticode**. Isso está documentado na interface,
  no instalador e nas notas de versão.
- Não há servidor, conta, sincronização em nuvem, multiusuário ou API de rede além da
  consulta opcional ao GitHub Releases.

## Proteções implementadas

### 1. Leitura e importação de documentos

- **Limites de bytes antes de alocar:** projeto nativo e autosave até 64 MiB (o pacote
  multiabas também aceita no máximo 256 abas); BPMN/XML até 16 MiB; configuração até
  1 MiB. A leitura usa `Read::take(limite + 1)` em vez de confiar apenas no tamanho do
  arquivo.
- **Limites de estrutura:** no máximo 2.000 elementos, 3.000 conexões, 500 raias e 512
  pontos por conexão. Cada texto é limitado a 200.000 bytes. Coordenadas e dimensões
  precisam ser finitas e ficam dentro de ±1.000.000; largura de raia é limitada entre
  1.200 e 100.000.
- **XML seguro:** `roxmltree` é usado com `allow_dtd: false` e `nodes_limit: 200_000`
  tanto no BPMN quanto no XPDL do Bizagi. Não há resolução de entidades externas nem
  XXE; o conteúdo do ZIP é lido em memória, sem extração para o disco (sem zip slip).
- **Bizagi:** arquivo externo de até 256 MiB, no máximo 64 páginas, 2.048 entradas no ZIP
  externo, 256 entradas em cada `.diag`, 16 MiB por entrada, 64 MiB de XML decompactado
  no total e 20.000 elementos somados entre as páginas. Só a melhor página é mantida na
  memória; as demais são descartadas.
- **Validação de projeto:** formato e versão precisam ser reconhecidos (`version == 1`),
  IDs precisam ser únicos, `next_id` é recalculado como `maior_id + 1` e a alocação usa
  adição saturante. Geometria não finita, dimensões inválidas, textos e vetores acima do
  limite são rejeitados com mensagem em português.
- **Dados da versão anterior:** config, projetos e autosaves legados continuam sendo
  lidos pelos mesmos caminhos; um autosave inválido ou grande demais é ignorado em favor
  do próximo candidato.

### 2. Renderização e exportação

- **Grade limitada:** `grid_lines` calcula no máximo 600 linhas por eixo, rejeita
  intervalos não finitos e ignora posições em que o `f32` não avança; `View` normaliza
  zoom/pan não finitos e o ajuste de vista rejeita geometria não finita. Isso elimina o
  travamento por coordenadas extremas.
- **CSV:** todo campo textual é entregue entre aspas, com aspas internas duplicadas,
  quebras de linha trocadas por espaço e prefixo `'` quando o primeiro caractere não
  branco é `=`, `+`, `-` ou `@`, bloqueando injeção de fórmulas no Excel/LibreOffice.
- **XML/SVG/BPMN:** `& < > " '` são escapados e caracteres de controle inválidos em XML
  1.0 são substituídos por `U+FFFD`, preservando arquivos bem formados.
- **PDF:** texto é convertido para WinAnsi e parênteses/barras são escapados; os números
  passam por geometria já validada.

### 3. Gravação de arquivos e dados locais

- **Escrita atômica:** o conteúdo vai para um arquivo temporário exclusivo criado com
  `create_new` e nome aleatório no mesmo diretório; depois é renomeado sobre o destino.
  O backup `nome.ext.bak` também é copiado para um temporário exclusivo e renomeado, em
  vez de seguir um link pré-existente.
- **Config e autosave:** usam escrita atômica sem rotação de `.bak`. O autosave grava
  todas as abas sujas em `autosave-tabs.bpm` (formato `gutoflow-autosave` v1), valida
  cada diagrama na leitura, limita o pacote a 256 abas/64 MiB e mantém os autosaves
  antigos de aba única (`autosave.bpm`, `autosave.gflow`, `autosave.fluxo`) como
  fallback; uma recuperação abre cada aba separadamente, sem associar caminho de arquivo.
- **Diretório de dados:** `%APPDATA%\GutoFlowModeler` (ou `$HOME/.local/share` /
  `USERPROFILE`); se nenhuma variável existir, usa a pasta temporária do sistema, nunca o
  diretório de trabalho atual.
- **Nomes sugeridos:** Salvar como, Salvar cópia e todas as exportações derivam o nome do
  documento por um sanitizador único que remove separadores, caracteres reservados do
  Windows, controles, pontos/espaços finais e nomes de dispositivo, limitando o tamanho.

### 4. Atualização pelo GitHub Releases

- **Só GitHub oficial:** URLs de página de release, download e checksum precisam apontar
  para `https://github.com/ItsGlutos/gutoflow-modeler/releases/...`; a página precisa ser
  exatamente `/tag/<tag>`, e cada asset precisa estar em `/download/<tag>/<nome>`.
- **Identidade exata:** o instalador deve ser exatamente
  `GutoFlow-Modeler-Setup-<versão>.exe` da versão anunciada. Não existe fallback para
  outro `.exe` parecido. Nomes com caminhos, caracteres inválidos, nomes reservados do
  Windows ou duplicados são rejeitados; o `SHA256SUMS.txt` também rejeita entradas
  duplicadas.
- **Rede:** WinHTTP com `WINHTTP_OPTION_REDIRECT_POLICY_DISALLOW_HTTPS_TO_HTTP` (sem
  downgrade para HTTP), verificação da URL final após redirecionamentos (precisa ser HTTPS
  em `github.com`, `api.github.com` ou `*.githubusercontent.com`), timeouts definidos,
  respostas de JSON/checksum limitadas e instalador limitado a 512 MiB.
- **Download isolado:** cada download cria uma pasta exclusiva e imprevisível dentro de
  `%TEMP%\GutoFlowModeler\updates`, confirma por `canonicalize` que ela está dentro da
  pasta temporária do sistema e recusa links/junctions que escapem dela. O `.part` é
  criado com `create_new`; em erro é removido.
- **Verificação dupla:** depois de conferir o SHA-256 durante o download, o instalador é
  aberto novamente, precisa ser arquivo comum (não link), `.exe`, ter tamanho coerente e
  o SHA-256 é recalculado imediatamente antes de `Command::new(...).spawn()`. A janela
  nunca instala sozinha: exige clique explícito e salva abas sujas antes, abortando se o
  salvamento for cancelado.
- **Cadência e privacidade:** a consulta automática é um GET à API oficial do GitHub
  Releases, sem credenciais nem dados do usuário, e pode ser desligada na janela de
  atualização. Ela acontece ao abrir o aplicativo e a cada 15 minutos enquanto ele estiver
  aberto; não há serviço em segundo plano nem consulta com o aplicativo fechado. O
  horário da última consulta concluída fica em `config.json` (`last_update_check`).
- **Abrir no GitHub:** usa caminho absoluto do `rundll32.exe` em
  `%SystemRoot%\System32` (ou `/usr/bin/open` / `/usr/bin/xdg-open`), sem resolução por
  PATH, e valida a URL pela mesma regra estrita.

### 5. Instalador, workflow e cadeia de suprimentos

- **Instalador por usuário:** Inno Setup com `PrivilegesRequired=lowest`, sem serviço,
  sem tarefa agendada e sem UAC. A associação `.bpm` usa `"%1"` entre aspas e o
  desinstalador só remove a associação se ela ainda apontar para o ProgID do GutoFlow.
- **Workflow de release:** `permissions: contents: read` por padrão e `contents: write`
  somente no job `publish`; checkout do job de build com `persist-credentials: false`;
  actions fixadas por SHA de commit (`checkout`, `upload-artifact`, `download-artifact`);
  nome da tag passado por variável de ambiente, nunca interpolado no script; publicação
  apenas em `push` de tag `v*` (execução manual não publica); `sha256sum -c` antes do
  upload; Inno Setup instalado em versão fixada (`6.7.1`) quando ausente. O
  `SHA256SUMS.txt` é gravado em ASCII com quebra LF (o `sha256sum` do Linux interpretaria
  um CR final como parte do nome do instalador). O job `publish` não faz checkout do
  código e informa `GH_REPO` ao `gh`, em vez de confiar na descoberta pelo diretório git.
- **Dependências:** as 9 dependências diretas estão fixadas com `=` nas versões exatas do
  `Cargo.lock`; `scripts\check.ps1` e o build do instalador usam `--locked`; o perfil de
  release liga `overflow-checks`.
- **Transparência no instalador:** `before-install.txt` informa que o instalador não tem
  assinatura digital, que a instalação é por usuário e que projetos e preferências não
  são alterados. O pacote inclui `SECURITY.md` e `docs/SECURITY-AUDIT.md`.
- **Sem segredos no código:** não há chaves, tokens ou senhas; os testes não acessam a
  rede. O code signing ainda não existe (ver riscos residuais).

### 6. Verificação automática

- `scripts\check.ps1` executa `cargo fmt --check`, `cargo clippy --locked --all-targets -- -D warnings`,
  `cargo test --locked`, `cargo build --locked` e as duas capturas reais do aplicativo.
- A suíte tem **86 testes** (13 de `io.rs`, 10 de `routing.rs`, 33 de `tests.rs`, 20 de
  `updater.rs`, 5 de `bizagi.rs`, 1 de `main.rs`, 2 de `canvas.rs`, 1 de `icon.rs` e 1 de
  `app.rs`).
  Entre eles estão regressões de fórmulas em CSV, DTD/geometria não finita, limites de
  projeto/config, autosave multiabas e fallback legado, diretório de download exclusivo,
  reverificação do instalador, nomes reservados, laço de grade limitado, navegação guiada
  e ícones oficiais por tema.
- Antes de cada release, rode também `scripts\build-installer.ps1` e confira o
  `SHA256SUMS.txt` gerado. Na publicação da 0.6.1, o workflow de release repete
  formatação, Clippy, os 86 testes e o build no Windows, e só depois gera e envia o
  instalador e os checksums.

## Resultado da auditoria de 23/12/2026 (publicado desde a 0.5.0)

A auditoria combinou revisão de código e testes locais sem rede, com um subagente
independente no papel de hacker ético somente leitura. Nenhum caminho de execução remota
sem autenticação foi encontrado. Os achados e o estado final estão detalhados em
[`docs/SECURITY-AUDIT.md`](docs/SECURITY-AUDIT.md). Ela foi feita depois da publicação da
0.4.0 e antes da 0.5.0: a 0.5.0 foi o primeiro instalador a receber os achados F-01 a
F-16, com as correções e mitigações descritas no relatório, e as versões 0.6.0 e 0.6.1
mantêm essas proteções. O instalador continua sem assinatura (F-10).

Resumo:

| ID | Severidade | Assunto | Estado |
| --- | --- | --- | --- |
| F-01 | Alta | Laço infinito/memória na grade com coordenadas extremas | Corrigido |
| F-02 | Alta | Amplificação de memória na importação de várias páginas do Bizagi | Corrigido |
| F-03 | Média | Arquivos nativos/BPMN sem limite e processamento quadrático | Corrigido |
| F-04 | Média | Injeção de fórmulas no CSV exportado | Corrigido |
| F-05 | Média | Caminhos temporários previsíveis e TOCTOU no instalador | Corrigido |
| F-06 | Média | Redirecionamento WinHTTP permitia downgrade/host arbitrário | Corrigido |
| F-07 | Média | Injeção de PowerShell pelo nome da tag no workflow | Corrigido |
| F-08 | Média | Token de escrita exposto ao job de build; actions sem pin | Corrigido |
| F-09 | Média | `.tmp`/`.bak` previsíveis e fallback para o diretório atual | Corrigido |
| F-10 | Média | Atualização sem assinatura/Authenticode independente | Residual documentado |
| F-11 | Baixa | Fallback para instalador de outra versão e checksums duplicados | Corrigido |
| F-12 | Baixa | `rundll32.exe` via PATH e validação fraca de URL | Corrigido |
| F-13 | Baixa | Nome do documento sem sanitização em cópia/exportação | Corrigido |
| F-14 | Baixa | Validação ausente de IDs/números e controles em XML | Corrigido |
| F-15 | Baixa | Autosave guarda só a aba ativa | Corrigido |
| F-16 | Info | Ferramentas de desenvolvimento e fixação de dependências | Mitigado/documentado |

## Riscos residuais e próximos passos

1. **Assinatura da atualização (F-10):** o instalador continua sem Authenticode e o
   `SHA256SUMS.txt` vem da mesma release. Um comprometimento da conta/release do GitHub
   ou do workflow ainda permite publicar instalador e checksum maliciosos. Próximo passo:
   obter certificado Authenticode (`SignTool`) ou chave offline de assinatura destacada,
   verificar a assinatura no atualizador antes de executar e documentar rotação/revogação.
   Não prometa assinatura na interface enquanto ela não existir.
2. **Proteções do repositório (F-07/F-08):** o código não controla regras de proteção de
   tags/branches, aprovação de environment ou política de actions do GitHub. Ative
   proteção de tags `v*`, environment de publicação com aprovação e revisão obrigatória.
3. **ACL da pasta temporária (F-05):** o download agora usa pasta exclusiva e reverifica
   o hash, mas a garantia de que `%TEMP%` não é compartilhado ou redirecionado depende da
   configuração do Windows. Não há pasta de atualização permanente em `%PROGRAMDATA%`.
4. **Verificação dinâmica e dependências:** os testes não acessam a rede e não há
   `cargo audit`/fuzzing no CI. Rode `cargo audit` (ou OSV) em ambiente com rede e
   adicione fuzzing dos parsers JSON/XML/ZIP em um job separado, sem credenciais.
5. **Ferramentas de desenvolvimento:** o MCP opcional `rea` em `opencode.json` executa
   `npx -y rea-agents@6.7.0` quando o projeto é aberto no OpenCode; ele não é incluído no
   executável e não roda em produção. Em máquinas de desenvolvimento de alto risco,
   remova a entrada ou restrinja a instalação de pacotes npm.
6. **Inno Setup no CI:** a versão foi fixada em 6.7.1, mas a instalação de fallback usa o
   repositório comunitário do Chocolatey. Prefira um runner com Inno Setup pré-instalado
   ou um pacote interno verificado por hash quando o processo de release amadurecer.
7. **Sem HWID/multiusuário/nuvem:** o aplicativo é local e de usuário único; não há
   autenticação, criptografia de projetos em repouso nem isolamento entre contas. Se
   sincronização em nuvem for adicionada, refaça o modelo de ameaças antes.
