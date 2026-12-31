# Auditoria de segurança — GutoFlow Modeler (23/12/2026)

Este é o registro da auditoria de segurança pesada feita na árvore de desenvolvimento que
antecedeu a versão **0.5.0**, com correções aplicadas e testes de regressão. A 0.5.0 é o
primeiro instalador a incluir essas correções; a 0.4.0 já estava publicada antes da
auditoria e não contém as proteções de F-01 a F-15. A política geral e as medidas vigentes
estão em [`../SECURITY.md`](../SECURITY.md).

Nota das versões **0.6.0 e 0.6.1** (31/12/2026): a auditoria e seu escopo continuam os
mesmos. A 0.6.0 acrescentou apenas interface — ícones oficiais embutidos em tempo de
compilação por `include_bytes!` e navegação guiada no modo apresentação — sem novas
dependências, entradas de rede ou leitura de arquivos. A 0.6.1 corrigiu a cadência das
consultas automáticas: somente GET à API pública do GitHub Releases, ao abrir e a cada 15
minutos enquanto o app estiver aberto, com a opção de desligar preservada. A suíte está em
86 testes; o instalador continua sem assinatura digital (risco residual F-10).

## Escopo e método

- **Dois papéis:** o agente principal (especialista em segurança) fez a varredura inicial,
  aplicou correções e validou a suíte; um subagente independente atuou como hacker ético
  em modo **somente leitura**, tentando encontrar falhas e documentando cada uma antes da
  correção final.
- **Sem rede, sem dano:** nenhum teste atingiu serviços externos, releases reais, contas,
  arquivos pessoais ou credenciais. O subagente não alterou arquivos nem executou
  payloads maliciosos. Os PoCs abaixo são planos/entradas mínimas seguras, não instruções
  para atacar terceiros.
- **Escopo revisado:** leitura/importação de `.bpm` nativo, `.bpm` do Bizagi (ZIP/XPDL),
  `.bpmn`/`.xml`, exportações BPMN/SVG/PDF/CSV/PNG/JPG, gravação atômica, config/autosave,
  caminhos e nomes de arquivo, atualizador WinHTTP/GitHub Releases, instalador Inno Setup,
  workflow de release, scripts PowerShell, dependências e blocos `unsafe`/FFI.
- **Fora do escopo:** proteção real do GitHub (regras de tags/environments), ACL efetiva
  de `%TEMP%` na máquina da pessoa, comportamento de versões específicas do Excel/Windows,
  auditoria de vulnerabilidades com banco externo (`cargo audit`/OSV) e fuzzing contínuo.

## Resumo executivo

Não foi encontrado caminho de execução remota sem autenticação. Foram encontrados e
corrigidos dois problemas de disponibilidade de severidade alta (um laço infinito na
grade e amplificação de memória na importação do Bizagi), um vetor de injeção de fórmulas
no CSV, fragilidades reais no atualizador e na cadeia de publicação, além de lacunas de
validação e de manuseio de arquivos. O risco residual documentado é a ausência de
assinatura independente da atualização (F-10); o autosave multiabas (F-15) foi corrigido
em seguida com pacote retrocompatível e teste headless.

| ID | Severidade | Confiança | Título | Estado final |
| --- | --- | --- | --- | --- |
| F-01 | Alta | Alta | Laço infinito e consumo de memória na grade com coordenadas extremas | **Corrigido** |
| F-02 | Alta | Alta | Amplificação de memória em 64 páginas e nomes de entrada sem limite no Bizagi | **Corrigido** |
| F-03 | Média | Alta | Arquivos nativos/BPMN sem limite e processamento quadrático por quadro | **Corrigido** |
| F-04 | Média | Alta | Injeção de fórmulas no CSV exportado | **Corrigido** |
| F-05 | Média | Alta (padrão) / Média (exploração) | Caminhos temporários previsíveis e TOCTOU entre SHA-256 e execução | **Corrigido** |
| F-06 | Média | Alta (config.) / condicional | Política WinHTTP permitia HTTPS→HTTP e host arbitrário | **Corrigido** |
| F-07 | Média | Alta | Injeção de PowerShell pelo nome da tag em `release.yml` | **Corrigido** |
| F-08 | Média | Alta | Token de escrita no job de build, actions sem pin e dispatch publicando | **Corrigido** |
| F-09 | Média | Alta (padrão) / condicional | `.tmp`/`.bak` previsíveis, links seguidos e fallback para `.` | **Corrigido** |
| F-10 | Média | Alta | Atualização depende de TLS + checksum da mesma release, sem Authenticode | **Residual documentado** |
| F-11 | Baixa | Alta | Fallback para `.exe` de outra versão e checksums duplicados | **Corrigido** |
| F-12 | Baixa | Alta (padrão) / condicional | `rundll32.exe` via PATH e validação fraca de URLs de release | **Corrigido** |
| F-13 | Baixa | Alta | Nome do documento sem sanitização em Salvar cópia/Exportar | **Corrigido** |
| F-14 | Baixa | Alta | IDs duplicados, `next_id` estourando, NaN/inf e caracteres inválidos em XML | **Corrigido** |
| F-15 | Baixa | Alta | Autosave guarda só a aba ativa (perda de dados não adversarial) | **Corrigido** |
| F-16 | Info | Alta | Ferramentas de desenvolvimento e fixação de dependências | **Mitigado/documentado** |

### Entrega no instalador 0.5.0

A versão 0.5.0 reúne as correções e mitigações desta auditoria, o autosave de todas as
abas sujas (F-15), a importação do Bizagi e a criação de elementos arrastando o tipo até
o quadro. O autosave multiabas foi acrescentado depois das correções iniciais, com um
pacote próprio (`gutoflow-autosave` v1), limite de 256 abas/64 MiB e leitura de cada
diagrama pelo mesmo `validate_diagram`; os autosaves antigos de aba única continuam
aceitos como fallback. A release é gerada pelo workflow endurecido descrito em
`SECURITY.md`, que repete
formatação, Clippy, os 74 testes e o build antes de gerar e publicar o instalador e o
`SHA256SUMS.txt`. O instalador inclui este relatório e o aviso de que não possui assinatura
digital (risco residual F-10).

## Achados e correções

### F-01 — Laço infinito e consumo de memória na grade (Alta) — corrigido

**Onde estava:** `src/canvas.rs` (`draw_grid`, `View::fit_padded`), `src/io.rs`
(`load_project`, `import_bpmn`), `src/model.rs` (`bounds`).

**Causa:** `draw_grid` incrementava `x += GRID` (20.0) enquanto `x <= wr.x`. Com `f32`
em torno de `1e38`, o ULP é maior que 20 e a soma não avança, travando a interface e
crescendo memória até OOM. `fit_padded` e `View` não checavam finitude; JSON nativo e BPMN
aceitavam coordenadas extremas, `inf` e `NaN`.

**Reprodução segura (descartável):** abrir um `.bpm` nativo com um nó em `x = 1e38`,
grade ligada (padrão), sem sessão real aberta. Não executado na máquina da pessoa.

**Correção:**
- `grid_lines` calcula posições com no máximo 600 linhas por eixo, rejeita intervalos
  não finitos, ignora valores que não avançam e não entra em laço aberto.
- `View` normaliza zoom/pan não finitos; `fit_padded` rejeita geometria não finita e
  `zoom_around` ignora fatores inválidos.
- `validate_diagram` rejeita coordenadas/dimensões não finitas ou fora de ±1.000.000.
- Importadores BPMN/Bizagi limitam e validam os números antes de montar o diagrama.

**Testes:** `canvas.rs::grid_lines_are_bounded_for_extreme_and_non_finite_ranges`,
`canvas.rs::fit_rejects_non_finite_geometry_and_keeps_a_usable_view`,
`io.rs::hostile_documents_are_bounded_and_normalized`.

### F-02 — Amplificação de memória na importação do Bizagi (Alta) — corrigido

**Onde estava:** `src/bizagi.rs` (`import_bytes`, `read_page`, `parse_page`).

**Causa:** todas as até 64 páginas eram mantidas em `Vec<Diagram>` até escolher a maior;
cada página podia ter até 16 MiB de XML com centenas de milhares de `<Activity>`, sem
limite de nós XML, total de elementos ou total de XML descompactado. O ZIP externo e o
`.diag` interno também colecionavam todos os nomes de entrada antes de limitar.

**Reprodução segura (descartável):** ZIP externo com 64 `.diag` pequenos, cada um com XML
comprimido cheio de atividades vazias, aberto em VM com limite de memória. Não executado.

**Correção:**
- Só a melhor página fica em memória; as outras são descartadas após a contagem.
- XML com `allow_dtd: false` e `nodes_limit: 200_000`; orçamento total de 64 MiB de XML
  descompactado e 20.000 elementos somados entre páginas.
- Até 2.048 entradas no ZIP externo, 256 no `.diag`, 64 páginas, 16 MiB por entrada,
  2.000 elementos, 3.000 conexões e 500 raias por página.
- Leitura do arquivo externo com limite (`read_bytes_limited`), sem depender de
  `metadata` seguido de `read` (TOCTOU de crescimento).

**Testes:** `bizagi.rs::rejects_excessive_inner_entries_and_dtd` e os testes existentes de
importação/limites.

### F-03 — Arquivos sem limite e processamento quadrático (Média) — corrigido

**Onde estava:** `src/io.rs` (`load_project`, `import_bpmn`), `src/model.rs::validate`,
`src/app.rs::frame`, `src/routing.rs`.

**Causa:** `read_to_string` sem limite para projeto/BPMN/config/autosave; `validate`
varria todas as conexões para cada elemento (`O(nós × fluxos)`) a cada quadro; os
importadores aceitavam milhares de elementos, IDs duplicados e referências inconsistentes.

**Correção:**
- Limites de bytes (64 MiB projeto/autosave, 16 MiB BPMN/XML, 1 MiB config) e de
  estrutura (2.000 nós, 3.000 fluxos, 500 raias, 512 waypoints, textos ≤ 200.000 bytes;
  no autosave multiabas, no máximo 256 abas, verificado durante a desserialização).
- `validate` conta entradas/saídas em `HashMap` uma vez por validação (`O(nós + fluxos)`).
- Projetos exigem versão suportada, IDs únicos, geometria finita e `next_id` normalizado;
  BPMN usa `ParsingOptions` com limite de nós. O fallback `bizagi::import` só é tentado
  quando o arquivo tem assinatura ZIP, evitando ler arquivos enormes com parsers extras.

**Testes:** `io.rs::hostile_documents_are_bounded_and_normalized`,
`io.rs::bpmn_import_rejects_dtd_and_sanitizes_non_finite_geometry`.

### F-04 — Injeção de fórmulas no CSV (Média) — corrigido

**Onde estava:** `src/io.rs::export_csv`.

**Causa:** nomes, descrições, raias e destinos de conexão eram interpolados entre aspas,
mas células começando com `=`, `+`, `-`, `@`, tab ou CR podiam ser avaliadas como fórmulas
ao abrir o CSV no Excel/LibreOffice. O menu anuncia “Abre no Excel”, tornando o fluxo
realista quando o diagrama vem de fonte não confiável.

**Reprodução segura (descartável):** BPMN com nó chamado `=1+1`; exportar CSV e abrir em
planilha descartável. Não usar comandos/DDE em máquina real.

**Correção:** `csv_cell` normaliza CR/LF para espaço, duplica aspas, envolve o campo entre
aspas e prefixa `'` se o texto (ignorando espaços iniciais) começar com `= + - @` ou com
tab/CR/LF. Números das colunas de geometria permanecem numéricos.

**Teste:** `io.rs::csv_export_neutralizes_spreadsheet_formulas_and_line_breaks`.

### F-05 — Caminhos temporários previsíveis e TOCTOU no instalador (Média) — corrigido

**Onde estava:** `src/updater.rs` (`updates_dir`, `download_installer`, `run_installer`),
`src/app.rs` (`install_update`).

**Causa:** destino e `.part` fixos em `%TEMP%\GutoFlowModeler\updates`; verificação feita
no download e não imediatamente antes do `spawn`; `run_installer` só checava `is_file()`.
Com escrita no diretório temporário, o `.exe` poderia ser substituído entre a verificação
e o clique em instalar.

**Correção:**
- `prepare_download_dir` cria uma pasta `download-<pid>-<token>` exclusiva com token
  aleatório (`RandomState` + tempo + contador), confirma por `canonicalize` que está
  dentro da pasta temporária do sistema e recusa links/junctions que escapem; no Unix
  aplica modo `0700`.
- `.part` é criado com `OpenOptions::create_new(true)`; a pasta é removida em erro.
- O SHA-256 conferido é guardado em `Phase::Ready` e levado na ação de instalar.
  `verify_installer` reabre o arquivo, recusa link/arquivo especial, exige `.exe` no
  Windows, limita a 512 MiB, recalcula o hash e compara em tempo constante antes do
  `spawn`. Se o arquivo mudar durante a leitura, falha.
- A pasta de download antiga não é limpa automaticamente (evita apagar dados fora do
  escopo); cada download usa uma subpasta nova.

**Testes:** `updater.rs::installer_hash_is_checked_again_before_launch`,
`updater.rs::downloads_use_unique_directories_inside_temp`,
`updater.rs::download_rejects_path_like_or_wrong_version_names_before_network`.

### F-06 — Redirecionamento WinHTTP permissivo (Média) — corrigido

**Onde estava:** `src/updater.rs` (módulo `http`, `parse_https_url`, `get`).

**Causa:** `WINHTTP_OPTION_REDIRECT_POLICY_ALWAYS` (2) seguia redirecionamentos inclusive
HTTPS→HTTP e para qualquer host; só a URL inicial era validada. Um redirect para HTTP ou
host inadequado poderia permitir alterar checksum e instalador em conjunto.

**Correção:**
- Política alterada para `WINHTTP_OPTION_REDIRECT_POLICY_DISALLOW_HTTPS_TO_HTTP` (valor 1,
  o padrão documentado), bloqueando downgrade HTTPS→HTTP.
- Após `WinHttpReceiveResponse`, `verify_final_url` consulta `WINHTTP_OPTION_URL` (34),
  exige HTTPS, porta 443 implicitamente, host em `github.com`, `api.github.com` ou
  `*.githubusercontent.com` e rejeita URL final inválida.
- `parse_https_url` exige ASCII, sem controles/espaços/aspas/barra invertida, host com
  rótulos válidos, porta 443 e sem segmentos `..`; hosts iniciais só `github.com` e
  `api.github.com`.
- Constantes FFI conferidas contra `winhttp.h` (URL=34, não 91; DISALLOW_HTTPS_TO_HTTP=1,
  não 0/2).

**Validação:** revisão de `winhttp.h`/documentação Microsoft e testes de unidade das
regras de URL; o redirecionamento real precisa ser validado futuramente em ambiente com
rede/rede isolada (não foi feito aqui para não contatar serviços reais).

### F-07 — Injeção de PowerShell pelo nome da tag (Média) — corrigido

**Onde estava:** `.github/workflows/release.yml`, passo “Conferir se a tag corresponde à
versão do Cargo.toml”.

**Causa:** `${{ github.ref_name }}` era interpolado dentro de string PowerShell em `run`.
Uma tag `v0.4.0$(...)` poderia executar comandos no runner com o token do job.

**Correção:** a tag agora entra por `env: RELEASE_TAG: ${{ github.ref_name }}` e é lida
como `$env:RELEASE_TAG`; o workflow só publica em `push` de tag `v*`, e a tag precisa ser
exatamente `v<versão do Cargo.toml>`. A mesma variável já era usada no job de publicação.

**Observação:** o passo de checagem ainda usa PowerShell para ler `Cargo.toml`, mas sem
interpolar dados do evento; a comparação final usa `$env:RELEASE_TAG` como dado.

### F-08 — Permissões e supply chain do CI (Média) — corrigido

**Onde estava:** `.github/workflows/release.yml`.

**Causa:** `contents: write` no topo valia para o job de build/teste que executa código
do repositório e dependências; checkout persistia credenciais por padrão; actions em tags
mutáveis; `workflow_dispatch` em ref de tag podia chegar ao job `publish`; não havia
conferência do checksum do artefato antes de publicar; Inno Setup sem versão fixa.

**Correção:**
- `permissions: contents: read` no topo; `contents: write` só em `publish`.
- `actions/checkout` (11bd71901bbe5b1630ceea73d27597364c9af683, v4.2.2) com
  `persist-credentials: false`; `upload-artifact`
  (ea165f8d65b6e75b540449e92b4886f43607fa02, v4.6.2) e `download-artifact`
  (d3f86a106a0bac45b974a628896c90dbdf5c8093, v4.3.0) fixados por SHA de commit.
- O job `publish` não faz checkout do código (só baixa o artefato) e só roda com
  `github.event_name == 'push'`; ele passa `GH_REPO` ao `gh`, já que sem checkout não há
  diretório git para o CLI descobrir o repositório.
- Passo `sha256sum -c SHA256SUMS.txt` antes de `gh release create/edit`.
- O manifesto de checksums é gerado em ASCII com quebra LF; durante a preparação da
  0.5.0, um teste com o `sha256sum` do Git para Windows confirmou que o CRLF anterior
  fazia o comando procurar `GutoFlow-Modeler-Setup-0.5.0.exe\r` e falhar. O gerador foi
  corrigido para LF antes da publicação.
- A primeira execução do job `publish` sem checkout, na tag `v0.5.0`, falhou porque o
  `gh` tentou descobrir o repositório pelo git (`fatal: not a git repository`). O
  workflow passou a definir `GH_REPO=${{ github.repository }}`; a correção foi publicada
  antes de o release ser criado, e a tag foi atualizada para o commit corrigido.
- Fallback do Chocolatey fixado em `innosetup --version=6.7.1`.
- `scripts\check.ps1` usa `--locked` em clippy/test/build.

**Pendência de verificação:** regras de proteção de tags/environment e política de
actions são configuração do GitHub fora do repositório; devem ser ativadas no projeto.

### F-09 — `.tmp`/`.bak` previsíveis e fallback para `.` (Média) — corrigido

**Onde estava:** `src/io.rs::write_atomic`, `write_config_to`, `data_base`;
`src/app.rs::autosave_tick`.

**Causa:** nomes fixos `arquivo.ext.tmp`/`.bak` podiam ser pré-criados como links em
diretório compartilhado; `fs::write`/`fs::copy` seguiam o link; config/autosave escreviam
direto ou em `.tmp` fixo; sem `APPDATA`/`HOME`, os dados iam para o diretório atual.

**Correção:**
- Temporários exclusivos com `OpenOptions::create_new(true)` e nome aleatório
  (`RandomState` + pid + tempo + contador), com até 16 tentativas; `rename` atômico.
- Backup copiado para temporário exclusivo e renomeado sobre `nome.ext.bak` (substitui o
  link em vez de segui-lo).
- Config e autosave usam o mesmo mecanismo sem criar `.bak`; `data_base` cai para
  `%TEMP%` se não houver variável de perfil, nunca para `.`.
- `clear_autosave` continua apagando só os nomes fixos conhecidos.

**Testes:** `io.rs::preferences_are_written_atomically_without_predictable_temp_files`,
`io.rs::project_roundtrip_preserves_everything` (`.bak`), `updater.rs` (download exclusivo).

### F-10 — Atualização sem assinatura independente (Média) — residual documentado

**Onde está:** `src/updater.rs` (download/checksum), `installer/before-install.txt`,
`scripts/release-notes.ps1`, workflow de release.

**Risco:** o `SHA256SUMS.txt` vem da mesma release do instalador. Quem controla a conta
GitHub, a release ou o workflow pode trocar os dois e ter o payload verificado e
executado. O instalador também não tem Authenticode. As correções F-05/F-06/F-07/F-08
reduzem o caminho de rede/CI, mas não criam uma raiz de confiança independente.

**Por que não foi corrigido nesta rodada:** exigiria gerar e guardar uma chave privada de
assinatura (offline) ou comprar um certificado Authenticode; não há chave/certificado no
projeto e criar uma chave no CI seria pior. Recomenda-se assinatura destacada com chave
offline e chave pública fixa no binário, e/ou Authenticode verificado com `WinVerifyTrust`
antes do `spawn`, além de proteção de tags/environment. A interface continua avisando
que o instalador não é assinado.

### F-11 — Fallback de instalador e checksums ambíguos (Baixa) — corrigido

**Onde estava:** `src/updater.rs::release_from_json`, `download_installer`,
`checksums_from_text`, `safe_file_name`.

**Causa:** se não houvesse o `.exe` exato, escolhia qualquer
`GutoFlow-Modeler-Setup-*.exe` pelo maior nome; a URL só era validada por prefixo;
checksums duplicados ficavam com o último valor; nomes com caminho eram reduzidos ao
basename em vez de rejeitados.

**Correção:** só o nome exato da versão é aceito; cada URL de asset precisa ser
`/download/<tag>/<nome>`; nomes com separadores, caracteres inválidos, nomes reservados,
pontos/espaços finais ou controles são rejeitados; assets duplicados e checksums
duplicados falham fechado; a página precisa ser exatamente `/tag/<tag>`.

**Testes:** `updater.rs::release_urls_names_and_checksums_fail_closed`,
`updater.rs::release_payload_selects_the_installer_and_checksums`,
`updater.rs::release_payload_rejects_wrong_repository_prerelease_and_unsafe_assets`.

### F-12 — `rundll32.exe` via PATH e URL de release fraca (Baixa) — corrigido

**Onde estava:** `src/updater.rs::open_release_page`, `release_from_json`,
`official_download_url`.

**Causa:** `Command::new("rundll32.exe")` (e `open`/`xdg-open` sem caminho) dependia de
PATH/CWD; `page_url` só era prefixada.

**Correção:** caminho absoluto `%SystemRoot%\System32\rundll32.exe` (ou `/usr/bin/open`,
`/usr/bin/xdg-open`), rejeitando `SystemRoot` relativo/com `..`; URLs de release e de
download com validação estrita de ASCII, sem controles/espaços/aspas/barra invertida,
prefixo exato do repositório, sem `..`, tag e nome de asset coincidentes.

**Testes:** `updater.rs::release_urls_names_and_checksums_fail_closed`.

### F-13 — Nome do documento em cópia/exportação (Baixa) — corrigido

**Onde estava:** `src/app.rs::save_copy`, `App::export` (e `save_active` parcialmente).

**Causa:** `diagram.name` de origem não confiável era usado em `set_file_name` sem
sanitização em Salvar cópia e Exportar; separadores, `:`, caracteres de controle, nomes
reservados e tamanho excessivo podiam sugerir caminho/local enganoso no diálogo.

**Correção:** `App::safe_file_stem` centraliza a sanitização para Salvar como, Salvar
cópia e todas as exportações: remove controles, troca `\ / : * ? " < > |` por `-`, corta
em 120 caracteres, remove pontos/espaços finais e usa “Processo” para vazio, `.`/`..` ou
nomes reservados (`CON`, `PRN`, `AUX`, `NUL`, `COM1`–`COM9`, `LPT1`–`LPT9`).

**Teste:** `app.rs::suggested_names_cannot_escape_the_save_dialog`.

### F-14 — Validação de esquema, IDs e caracteres XML (Baixa) — corrigido

**Onde estava:** `src/io.rs` (`load_project`, `import_bpmn`, `esc`), `src/model.rs`
(`alloc_id`, `Diagram`).

**Causa:** JSON nativo aceitava `next_id` extremo (estouro em debug/duplicados em release),
IDs duplicados, dimensões inválidas; BPMN aceitava `inf`/`NaN`; exportações XML/SVG
podiam conter controles C0 inválidos.

**Correção:** `validate_diagram` valida contagens, textos, geometria finita/limitada,
IDs únicos, recalcula `next_id` com `checked_add`; `alloc_id` usa `saturating_add` para
não entrar em pânico; importadores filtram/limitam números; `esc` substitui caracteres
fora do conjunto XML 1.0 por `U+FFFD`; estrutura de `.bpm` exige `version == 1`.

**Testes:** `io.rs::hostile_documents_are_bounded_and_normalized`,
`io.rs::xml_exports_replace_illegal_control_characters`,
`io.rs::bpmn_import_rejects_dtd_and_sanitizes_non_finite_geometry`.

### F-15 — Autosave guarda só a aba ativa (Baixa) — corrigido

**Onde estava:** `src/app.rs::autosave_tick`, `src/io.rs::load_autosave`.

**Descrição:** a cada 20 s só a aba ativa era serializada em `autosave.bpm`; abas sujas em
segundo plano não entravam no arquivo de recuperação. Em queda do processo, o trabalho das
outras abas podia se perder. Não é explorável por atacante e não cruza fronteira de
privilégio; é uma limitação de integridade/dados.

**Correção:** `autosave_tick` coleta todas as abas `dirty` e grava o pacote
`autosave-tabs.bpm` (`format: "gutoflow-autosave"`, `version: 1`), com a lista `tabs` e o
índice `active`. A leitura valida cada diagrama por `validate_diagram`, limita o pacote a
64 MiB e 256 abas, rejeita lista vazia/versão desconhecida e continua aceitando os
autosaves antigos de aba única (`autosave.bpm`, `autosave.gflow`, `autosave.fluxo`) como
fallback. Ao clicar em **Recuperar**, cada diagrama vira uma aba própria `dirty = true`,
`path = None`, na mesma ordem, com a aba ativa preservada e aviso de quantas foram
recuperadas.

**Testes:** `io.rs::autosave_bundle_roundtrips_every_tab_and_legacy_still_loads` e
`tests::autosave_bundle_saves_every_dirty_tab_and_recovers_them` (teste headless com duas
abas sujas, gravando o pacote, reabrindo com recuperação ligada e conferindo as duas abas).

### F-16 — Ferramentas de desenvolvimento e fixação de dependências (Info) — mitigado

**Onde estava:** `Cargo.toml`, `Cargo.lock`, `scripts/check.ps1`, `opencode.json`.

**Achados:** `zip = "2.2.2"` permitia resolver `2.6.1` (já estava no `Cargo.lock`);
`check.ps1` rodava sem `--locked`; `opencode.json` executa
`npx -y rea-agents@6.7.0 mcp` (ferramenta opcional de desenvolvimento, fora do
executável).

**Mitigação:** todas as dependências diretas foram fixadas com `=` nas versões exatas do
`Cargo.lock`; `check.ps1` e o build do instalador usam `--locked`; o perfil release liga
`overflow-checks`. O MCP local continua opcional e documentado como risco de
desenvolvimento; não foi removido para não quebrar a skill REA instalada no projeto.

## Itens revisados sem achado de segurança

- **Zip slip:** o conteúdo do Bizagi é lido em memória com `Cursor`; nomes de entrada são
  usados só para localizar `.diag`/`Diagram.xml`, nunca como caminho de disco.
- **XXE/billion laughs:** DTD desabilitado por opção explícita e `roxmltree` não resolve
  entidades externas; há limite de nós XML.
- **HTML do Bizagi:** conversão manual linear para texto; entidades limitadas a 12
  caracteres; HTML nunca é interpretado como marcação pela interface.
- **SVG/BPMN/PDF:** textos escapados; nenhum script, `href` externo ou objeto inseguro é
  emitido; caracteres inválidos são substituídos; IDs derivam de inteiros, não de texto.
- **FFI/unsafe:** WinHTTP (WinHttpOpen/Connect/OpenRequest/Send/Receive/QueryHeaders/
  QueryDataAvailable/Read/Close) e o desenho OpenGL foram revisados quanto a ownership de
  handles, strings UTF-16 terminadas em NUL, tamanhos e buffers; não há defeito de
  memória conhecido. (Nota não relacionada a segurança: `BackdropBlur` não libera
  programa/textura/buffers OpenGL no `Drop`, vazamento único de recursos.)
- **Instalador:** Inno Setup em modo por usuário, sem elevação/serviço/tarefa agendada;
  associação `.bpm` com `"%1"` entre aspas; desinstalação só remove `.bpm` se ainda for
  o ProgID do GutoFlow; `.iss` em ASCII e `before-install.txt` em UTF-8 com BOM.
- **Scripts PowerShell locais:** `build-installer.ps1` valida versão `X.Y.Z` e a presença
  do ícone oficial, `release-notes.ps1` escapa a versão na regex, `check.ps1` usa caminhos
  fixos e `third-party.ps1` só lê metadados/arquivos locais.
- **Segredos:** nenhuma chave, token, senha ou endpoint secreto encontrado no código, nos
  scripts ou no histórico pesquisado; `.gitignore` cobre `target/`, `dist/`, `shots/` e
  `*.tmp`.

## Limitações da validação

- Os testes são locais e não acessam a rede; não foram executados downloads reais de
  release nem instalação de um instalador malicioso.
- O comportamento exato de ACLs de `%TEMP%`, do SmartScreen, de versões específicas do
  Excel/LibreOffice e das regras do repositório GitHub depende do ambiente de quem usa.
- Não foi possível rodar `cargo audit`/OSV nem fuzzing contínuo neste ambiente sem rede;
  as versões do `Cargo.lock` estão fixadas e devem ser auditadas antes do próximo release.
- O bloqueio `unsafe` do WinHTTP foi validado por revisão e pela documentação/header, mas
  o redirecionamento HTTPS real (incluindo `verify_final_url`) precisa de um teste de
  integração em ambiente isolado com servidor HTTPS local.

## Recomendações de continuidade

1. Implementar assinatura independente da atualização (chave offline + chave pública no
   binário ou Authenticode verificado) e proteger tags/environments no GitHub; a
   assinatura digital fica para um próximo momento e continua sendo o risco residual F-10.
2. Adicionar `cargo audit`/OSV e fuzzing de JSON/XML/ZIP em CI sem credenciais.
3. Adicionar um teste de integração do updater com servidor HTTPS local isolado para
   validar `verify_final_url`, limites e rejeição de redirecionamentos.
4. Revisar periodicamente os limites de importação e o custo de renderização conforme
   aparecerem fluxos reais maiores, sem relaxar a validação de finitude/IDs.
