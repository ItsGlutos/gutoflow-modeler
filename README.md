# GutoFlow Modeler

Editor de processos **BPMN 2.0** para desktop, leve e rápido, feito em Rust com egui/eframe.
A tela é em português e a edição funciona sem internet. O programa é um único executável;
a única conexão é a verificação de atualizações no GitHub, que pode ser desligada.
É um projeto de **código aberto**: o código é livre sob licença MIT e a
documentação é livre sob CC BY 4.0. O repositório público fica em
<https://github.com/ItsGlutos/gutoflow-modeler>.

![Tela do GutoFlow Modeler no tema escuro](docs/screenshot.png)

![Tela do GutoFlow Modeler no tema claro, com os elementos em preenchimento chapado](docs/screenshot-light.png)

![Modo apresentação: só o diagrama e o aviso de que ESC sai do modo](docs/presentation.png)

> **Para agentes de código:** leia primeiro o [AGENTS.md](AGENTS.md). Ele tem os comandos,
> o mapa dos módulos, as regras que não podem ser quebradas e as armadilhas conhecidas.

## O que ele faz

- **12 tipos de elementos BPMN:** eventos de início, fim e intermediário; tarefas (simples,
  de usuário, de serviço, de script), subprocesso, decisões exclusiva, paralela e inclusiva,
  e nota de texto.
- **Raias** com nome, altura ajustável e redistribuição automática dos elementos.
- **Importar do Bizagi Modeler:** abre o `.bpm` do Bizagi sem renomear ou converter à
  parte, com raias, elementos, descrições, anotações e trajetos. O arquivo original
  nunca é sobrescrito: o GutoFlow pede um destino para o projeto nativo ao salvar.
- **Vários diagramas abertos em abas**, cada um com seu próprio desfazer/refazer.
- **Edição direta no quadro:** arrastar, mover, selecionar em área, duplicar, renomear no
  lugar (F2 ou duplo clique), setas do teclado, encaixe na grade, alinhamento magnético
  com guias e exclusão — inclusive arrastando o elemento até a paleta.
- **Criar a partir de qualquer elemento:** com a ferramenta **Selecionar**, um clique em um
  elemento abre uma janela com os 11 tipos que podem ser criados como próximo passo.
  Escolha um tipo e **arraste-o até o ponto desejado do quadro**: um fantasma do elemento
  acompanha o ponteiro e a seta de origem é calculada ao vivo. Soltar cria o elemento e a
  conexão ali; um clique simples ou soltar fora do quadro não cria nada. A criação inteira
  é um único passo de desfazer.
- **Conexões ajustáveis:** arraste as bolinhas de conexão ou use **Conectar** para criar setas;
  selecione uma seta e arraste um trecho (ou a alça no meio dele) para mudar a
  trajetória, sempre com segmentos retos e ângulos de 90°. O rótulo (ex.: "Sim" / "Não")
  fica no painel de propriedades, junto da opção de redefinir o trajeto.
- **Precisão e cruzamentos:** o botão **Precisão**, entre **Encaixar** e **Modo turbo**,
  liga o roteamento que desvia elementos e cruzamentos perpendiculares entre setas
  (horizontal × vertical). Ao ligar, as setas existentes com conflito são replanejadas;
  durante um arraste, as setas envolvidas (inclusive a do novo elemento) são recalculadas
  em tempo real para o ponteiro atual;
  ao desligar, os **!** vermelhos somem e novas setas voltam à rota automática. O **!**
  aparece uma vez por seta dentro de um elemento ou por cruzamento perpendicular;
  sobreposições no mesmo eixo (horizontal × horizontal ou vertical × vertical) não são
  sinalizadas. A Precisão entra desligada por padrão.
- **Excluir pela paleta:** ao arrastar elementos do quadro para o menu lateral, ele fica
  desfocado e mostra o aviso vermelho **"Solte aqui para deletar"**; soltar ali exclui os
  elementos e suas conexões, com desfazer.
- **Painel de propriedades** do processo, das raias, dos elementos e das conexões.
- **Verificação automática** de boas práticas: evento de início e fim, elementos sem
  entrada ou saída, início com entrada, fim com saída, decisões com menos de duas saídas,
  elementos sem nome e conexões repetidas.
- **Histórico de versões** por documento, com restauração.
- **Minimapa**, barra de zoom, ajuste à tela e **Modo turbo** (desenho simplificado para
  diagramas muito grandes).
- **Temas claro e escuro:** o botão **Tema claro** / **Tema escuro** fica sempre visível na
  barra superior (atalho **Ctrl+Shift+L**) e a escolha é guardada para a próxima abertura.
  O amarelo é o destaque das ações, seleções e ferramentas ativas nos dois temas; a
  exportação de imagem continua limpa e com fundo claro. No tema claro, eventos,
  atividades e decisões sem preenchimento personalizado recebem um preenchimento chapado
  em um tom claro da própria cor da categoria e uma borda colorida mais firme, sem brilho,
  gradiente nem sombra. Notas de texto, tema escuro e preenchimentos escolhidos pela pessoa
  continuam como estavam.
- **Modo apresentação (F5):** o botão **Apresentar**, o menu **Exibir → Modo
  apresentação** ou **F5** esconde menus, painéis e barras de edição e mostra só o
  diagrama, ajustado à tela. Ao iniciar, os painéis e as barras do editor saem pelas
  bordas como gavetas e o elemento inicial fica destacado. O modo funciona como uma
  apresentação guiada: as setas ligadas ao elemento atual ficam realçadas e podem ser
  clicadas para seguir aquele caminho exato; no teclado, **→** avança (preferindo a saída
  à direita), **←** volta (preferindo a entrada à esquerda) e **↑/↓** só funcionam quando
  existe um caminho visual nessa direção. Cada seta disponível ganha uma pequena tecla
  com uma seta desenhada na direção do caminho, que também pode ser clicada; o contorno
  do foco envolve o símbolo e toda a legenda, inclusive quando o nome quebra em duas
  linhas. A câmera desliza suavemente até o elemento seguinte. Uma barra discreta no
  rodapé traz os botões de anterior e próximo, o nome do elemento foco e as direções
  disponíveis. Nada no quadro é editável: arrastar move a tela, a roda rola e
  **Ctrl+roda** (ou **Ctrl+=/−** e **Ctrl+0**) controla o zoom. As
  barras de controle ficam recolhidas fora da janela e deslizam para dentro quando o
  ponteiro encosta nos 8 px da borda correspondente: a de cima traz o título e **Sair da
  apresentação · ESC**; a de baixo traz o zoom e **Ajustar à tela**. O aviso **"Modo
  apresentação · Pressione ESC para sair"** aparece por 6 segundos sempre que o modo é
  iniciado; **ESC** (ou **F5**) volta ao editor. Se houver alterações não salvas, fechar a
  janela durante a apresentação pergunta antes, como no editor.
- **Abrir recentes** e **arrastar e soltar** arquivos na janela.
- **Instalador e atualizações:** o instalador do Windows associa arquivos `.bpm`, cria
  atalhos e traz desinstalador. Dentro do programa, **Ajuda → Verificar atualizações**
  (ou a verificação automática ao abrir e a cada 15 minutos durante o uso) mostra uma
  janela quando há uma versão nova, baixa o instalador oficial, confere a soma SHA-256 e
  atualiza o GutoFlow sem pedir senha de administrador.

## Instalação no Windows

Requisitos: Windows 10 ou 11, 64 bits.

**Baixar direto da release (versão 0.6.1):**
[GutoFlow-Modeler-Setup-0.6.1.exe](https://github.com/ItsGlutos/gutoflow-modeler/releases/download/v0.6.1/GutoFlow-Modeler-Setup-0.6.1.exe)
· [SHA256SUMS.txt](https://github.com/ItsGlutos/gutoflow-modeler/releases/download/v0.6.1/SHA256SUMS.txt)

1. Baixe o instalador acima e o `SHA256SUMS.txt`; para outras versões, veja a página de
   [Releases](https://github.com/ItsGlutos/gutoflow-modeler/releases).
2. Execute o instalador. Ele instala **só para o seu usuário**, em
   `%LOCALAPPDATA%\Programs\GutoFlow Modeler`, sem pedir senha de administrador, e cria
   atalhos no menu Iniciar (e na área de trabalho, se você marcar a opção).
3. Deixe marcada a opção **Abrir arquivos .bpm com o GutoFlow Modeler** para abrir
   projetos com duplo clique. A associação pode ser desfeita depois em Configurações do
   Windows → Aplicativos → Aplicativos padrão.
4. Para desinstalar, use Configurações → Aplicativos → GutoFlow Modeler ou o atalho
   **Desinstalar o GutoFlow Modeler** no menu Iniciar. Seus projetos e preferências não
   são apagados.

O instalador é distribuído **sem assinatura digital de código**. Na primeira execução, o
Windows SmartScreen pode dizer “O Windows protegeu o computador”; clique em **Mais
informações → Executar assim mesmo**. Para conferir o arquivo antes de abrir:

```powershell
Get-FileHash .\GutoFlow-Modeler-Setup-0.6.1.exe -Algorithm SHA256
# compare com o hash em SHA256SUMS.txt
```

## Atualizações

- **Automática:** ao abrir o GutoFlow, ele consulta as versões públicas do repositório no
  GitHub, mesmo que a última consulta tenha sido há pouco tempo, e repete a consulta a
  cada 15 minutos enquanto estiver aberto. Se houver uma mais nova, a janela
  **Atualização disponível** aparece dentro do próprio programa, com o número da versão
  e as novidades. Se você fechar o aviso em **Depois**, ele volta a ser oferecido na
  próxima abertura. Sem novidades (ou sem internet), nada interrompe seu trabalho.
- **Manual:** use **Ajuda → Verificar atualizações...** ou o botão **Verificar
  atualizações** na janela **Sobre o GutoFlow Modeler**. A janela mostra “Você está
  atualizado” quando não há versão nova.
- **Baixar e instalar:** baixa o instalador oficial e o `SHA256SUMS.txt` por HTTPS,
  exige o nome exato `GutoFlow-Modeler-Setup-<versão>.exe` da release, recusa
  redirecionamentos que saiam de HTTPS ou de hosts oficiais do GitHub e confere a soma
  SHA-256. O instalador fica numa subpasta exclusiva dentro de
  `%TEMP%\GutoFlowModeler\updates` e o hash é conferido de novo imediatamente antes de
  abrir o instalador. Se houver diagramas com alterações não salvas, o GutoFlow os salva
  antes (se você cancelar o salvamento, nada é instalado). O programa fecha, a nova versão
  é instalada e o GutoFlow abre de novo. **Abrir no GitHub** leva à página da versão;
  **Depois** fecha a janela sem baixar.
- **Privacidade:** a verificação faz só requisições ao GitHub Releases; não envia
  diagramas, preferências nem dados pessoais. As consultas automáticas ocorrem ao abrir e
  a cada 15 minutos enquanto o GutoFlow estiver aberto. Para não verificar sozinho,
  desmarque **Verificar atualizações automaticamente** na própria janela. A escolha fica
  gravada em `config.json` (`check_updates`), junto com a data da última consulta
  (`last_update_check`).
- **Onde o download fica:** `%TEMP%\GutoFlowModeler\updates\download-*` (uma pasta nova
  por download). O instalador baixado só é executado depois de a soma SHA-256 conferir
  duas vezes. O instalador continua **sem assinatura de código**; veja os riscos residuais
  em [`SECURITY.md`](SECURITY.md).
- **Fora do Windows:** a janela de atualização continua disponível, mas a instalação
  automática é feita pelo instalador do Windows; nos demais sistemas o botão
  **Abrir no GitHub** leva à página de download.

O instalador é um projeto Inno Setup em `installer\GutoFlowModeler.iss`. Ele instala o
executável e seus documentos, registra o desinstalador, cria atalhos e associa `.bpm`.
Para gerar localmente, com o Inno Setup 6 instalado:

```powershell
powershell -ExecutionPolicy Bypass -File scripts\build-installer.ps1
```

O resultado fica em `dist\installer\` (instalador e `SHA256SUMS.txt`). Para publicar no
GitHub Releases, feche a seção “Não lançado” do `CHANGELOG.md`, suba a versão do
`Cargo.toml`, faça commit na `main` e envie uma tag:

```powershell
git tag -a v0.6.1 -m "GutoFlow Modeler 0.6.1"
git push origin v0.6.1
```

O workflow [Instalador e GitHub Release](.github/workflows/release.yml) roda formatação,
Clippy, testes e build, compila o instalador, gera os checksums, monta as notas a partir
do changelog e publica os arquivos na release da tag. As capturas de tela exigem OpenGL
2.0, que o runner do GitHub não oferece; por isso o workflow usa
`scripts\check.ps1 -SkipScreenshots` e as duas capturas continuam obrigatórias na
verificação local. O workflow também pode ser disparado manualmente (sem publicar) para
gerar o artefato.

## Importar projetos do Bizagi Modeler

O GutoFlow abre o `.bpm` gerado pelo **Bizagi Modeler** (um pacote ZIP com páginas
XPDL 2.2) sem precisar renomear nem converter o arquivo à parte. Use **Arquivo → Abrir**
(Ctrl+O), arraste o arquivo para a janela ou dê duplo clique nele com o GutoFlow
associado a `.bpm`. O formato é reconhecido pelo conteúdo, então o `.bpm` nativo do
GutoFlow continua abrindo normalmente.

Da página com mais elementos são importados:

- as raias, com os nomes, a ordem, as alturas e a largura original (o fluxo real de
  frete extra tem cinco raias e 4579 pixels de largura);
- tarefas, eventos de início, fim e intermediário, decisões exclusiva, paralela e
  inclusiva, subprocessos e anotações de texto, com nomes completos, descrições em
  texto simples, posição e tamanho;
- as conexões com rótulos e trajetos ortogonais, quando o arquivo do Bizagi os traz;
- o nome do processo, o autor e a descrição geral.

O diagrama importado é editável como qualquer outro. Ele abre como uma aba **ainda não
salva**: **Salvar** (Ctrl+S) pergunta onde criar um projeto `.bpm` do GutoFlow e nunca
sobrescreve o arquivo do Bizagi. **Exportar → BPMN 2.0** também cria uma cópia em BPMN
com o diagrama.

**Limitações:** somente a página principal é importada; outras páginas, atores,
bases de dados e regras de negócio do Bizagi não são copiados. Um subprocesso vira um
elemento do tipo Subprocesso, sem abrir nele a página correspondente. A importação é
do Bizagi para o GutoFlow; ainda não há exportação de volta para o formato do Bizagi.

## Opções para salvar e exportar

| Ação | O que grava | Onde fica |
| --- | --- | --- |
| **Salvar** (Ctrl+S) | Projeto nativo `.bpm` (JSON legível) e uma versão no histórico | No arquivo aberto; na primeira vez pergunta onde salvar |
| **Salvar como** (Ctrl+Shift+S) | Projeto novo em outro nome ou pasta | Onde a pessoa escolher |
| **Salvar uma cópia** | Um projeto `.bpm` extra sem trocar o arquivo atual | Onde a pessoa escolher |
| **Guardar versão** | Cópia interna no histórico da aba (até 12 versões) | Dentro do programa, em "Histórico" |
| **Autosave** | Cópia de recuperação de todas as abas com alterações a cada 20 s, com o índice da aba ativa | `%APPDATA%\GutoFlowModeler\autosave-tabs.bpm` |
| **Exportar → Projeto GutoFlow** | Cópia editável em `.gflow` (JSON legível) | Onde a pessoa escolher |
| **Exportar → BPMN 2.0** | `.bpmn` com diagrama (DI), abre em outras ferramentas BPMN | Onde a pessoa escolher |
| **Exportar → SVG** | Imagem vetorial `.svg` | Onde a pessoa escolher |
| **Exportar → PNG** | Imagem `.png` limpa, só o diagrama | Onde a pessoa escolher |
| **Exportar → JPG** | Imagem `.jpg` leve, só o diagrama | Onde a pessoa escolher |
| **Exportar → PDF** | Documento `.pdf` vetorial de uma página, pronto para imprimir | Onde a pessoa escolher |
| **Exportar → CSV** | Planilha `.csv` (UTF-8 com BOM) dos elementos | Onde a pessoa escolher |
| **Abrir** (Ctrl+O) | `.bpm` nativo, `.bpm` do Bizagi Modeler, `.gflow` (versão 0.2), `.fluxo` (versão 0.1) e `.bpmn` | — |

**Segurança na gravação:** antes de sobrescrever, o arquivo anterior vira
`nome.bpm.bak`; a escrita é feita num arquivo temporário exclusivo e só depois renomeada.
Preferências e autosave também são gravados de forma atômica. O CSV neutraliza fórmulas
(`=`, `+`, `-`, `@`) para que nomes vindos de arquivos externos não sejam executados pelo
Excel/LibreOffice. Se o programa fechar sem salvar, a próxima abertura oferece recuperar
cada aba não salva como um diagrama próprio, na mesma ordem e com a aba ativa preservada.

**Compatibilidade:** projetos `.gflow` da versão 0.2 e `.fluxo` da versão 0.1
(Fluxo Modeler, formato `fluxo-modeler`) continuam abrindo, assim como os autosaves
antigos de aba única (`autosave.bpm`, `autosave.gflow` e `autosave.fluxo`), usados como
alternativa quando não há um pacote multiabas. Preferências antigas são migradas na
primeira execução. A extensão `.bpm` é o formato próprio do GutoFlow Modeler (JSON
legível), não o formato binário de outra ferramenta. Um arquivo `.gflow` ou `.fluxo`
aberto continua no caminho antigo; ao salvar, o conteúdo novo é gravado no mesmo
arquivo. Arquivos `.bpmn` e `.bpm` do Bizagi importados abrem como uma aba ainda não
salva, e o primeiro **Ctrl+S** pergunta o destino `.bpm`.

## Segurança

O GutoFlow trata todo documento aberto como não confiável. As correções e mitigações da
auditoria de 23/12/2026 chegaram ao instalador pela primeira vez na **0.5.0** e seguem
incluídas na **0.6.1**; a 0.4.0 foi publicada antes da revisão e não contém essas
proteções. As principais proteções são:

- **Limites de importação:** projeto/autosave até 64 MiB, BPMN/XML até 16 MiB, config
  até 1 MiB, pacote de autosave com até 256 abas, até 2.000 elementos, 3.000 conexões,
  500 raias e 512 pontos por conexão; geometria precisa ser finita e ficar dentro de
  ±1.000.000; IDs duplicados e versões desconhecidas são rejeitados.
- **XML sem DTD:** BPMN e Bizagi usam `roxmltree` com DTD desabilitado e limite de nós,
  sem XXE e sem extrair ZIP para o disco; a importação do Bizagi tem limites por entrada,
  por página e no total.
- **Gravação atômica:** temporários exclusivos com nome aleatório (`create_new`), backup
  `.bak` sem seguir links e config/autosave atômicos; nomes sugeridos de cópia/exportação
  são sanitizados. O autosave grava todas as abas sujas em `autosave-tabs.bpm` e mantém
  leitura dos autosaves antigos como fallback.
- **Exportações seguras:** SVG/BPMN escapam XML e substituem caracteres de controle
  inválidos; PDF escapa a sintaxe; CSV neutraliza fórmulas de planilha.
- **Atualização endurecida:** HTTPS obrigatório sem downgrade, URL final só em hosts
  oficiais do GitHub, instalador exato da versão anunciada, checksum sem duplicatas,
  pasta de download exclusiva e reverificação do SHA-256 antes de executar. Ainda não há
  assinatura digital de código; isso está registrado como risco residual.
- **Cadeia de publicação:** workflow com permissão mínima por job, actions fixadas por
  commit, credenciais de checkout não persistidas, tag via ambiente, publicação apenas em
  push de tag e conferência do SHA-256 antes do upload.
- **Dependências:** versões diretas fixadas com `=` nas versões do `Cargo.lock`;
  `check.ps1` e o build do instalador usam `--locked`.

O modelo de ameaças completo, como relatar vulnerabilidades e os riscos residuais estão
em [`SECURITY.md`](SECURITY.md); os achados da auditoria de 23/12/2026, o que foi
corrigido em cada ponto e o que continua pendente estão em
[`docs/SECURITY-AUDIT.md`](docs/SECURITY-AUDIT.md).

## Como usar

1. Abra o programa: ele já vem com o diagrama de exemplo **Processo de Compras**.
2. Para continuar o fluxo, com a ferramenta **Selecionar** clique em um elemento e
   **arraste** um dos tipos da janela **Criar a partir de** até o ponto desejado do
   quadro; o fantasma e a seta acompanham o ponteiro e são criados ao soltar. Também é
   possível arrastar um tipo da paleta esquerda para o quadro (ou clicar nele e depois no
   quadro); duplo clique num espaço vazio abre a busca rápida.
3. Ligue um elemento ao outro arrastando uma bolinha de conexão, ou use **Conectar** na
   barra. Ative **Precisão** para replanejar em tempo real as setas que cruzam elementos
   ou outras setas em ângulo reto enquanto um elemento é arrastado; com ela desligada,
   novas setas usam a rota automática e nenhum alerta é exibido.
4. Selecione uma seta e arraste um trecho para ajustar a trajetória. Os trechos continuam
   retos, com ângulos de 90°. Para excluir, use **Delete** (ou **Backspace**) ou arraste os
   elementos até a paleta e solte no aviso vermelho **"Solte aqui para deletar"**.
5. Edite nomes, descrições, raias e rótulos no painel da direita; confira pendências na aba
   **Verificar**. Com a **Precisão** ligada, os **!** vermelhos no quadro apontam cada seta
   que passa por um elemento ou cruza perpendicularmente outra seta.
6. Salve com **Ctrl+S** em `.bpm` (ou use **Exportar** para gerar `.gflow`, BPMN, SVG,
   PNG, JPG, PDF ou CSV).
7. Para exibir o diagrama sem menus, clique em **Apresentar** (ou pressione **F5**).
   Use **→** para avançar, **←** para voltar e **↑/↓** nos caminhos que sobem ou descem;
   também é possível clicar nas setas realçadas do diagrama ou nos botões da barra de
   navegação. Encoste o ponteiro na borda de cima para ver o botão de sair e na borda de
   baixo para zoom e ajuste à tela; **ESC** volta ao editor.

A lista completa de atalhos está no menu **Ajuda → Atalhos e dicas**.

## Como compilar e rodar

Requisitos: Windows 10/11 e Rust estável recente (testado com `rustc 1.100.1`).

```powershell
cd C:\opencode\gutoflow-modeler

cargo run                      # abre o programa
cargo test --locked            # roda os 86 testes automáticos
cargo build                    # gera target\debug\gutoflow-modeler.exe
cargo build --release          # gera target\release\gutoflow-modeler.exe (sem janela de console)
cargo clippy --locked --all-targets -- -D warnings
cargo fmt --check

powershell -ExecutionPolicy Bypass -File scripts\check.ps1   # verificação completa
powershell -ExecutionPolicy Bypass -File scripts\build-installer.ps1   # instalador + checksums
```

Para compilar o instalador, instale o Inno Setup 6 (`winget install --id JRSoftware.InnoSetup -e`).
O `check.ps1` roda formatação, Clippy, os 86 testes, o build e duas capturas reais
(`--screenshot` e `--screenshot-presentation`); só termina com "Tudo certo" quando tudo
passa. Em um ambiente sem OpenGL 2.0 (como o runner do GitHub Actions), use
`-SkipScreenshots`; isso pula só as capturas e não substitui o portão completo local.

Opções de linha de comando:

| Opção | Para que serve |
| --- | --- |
| `--screenshot <arquivo.png>` | Abre a janela sem roubar o foco, desenha ~120 quadros, salva a captura e sai. |
| `--screenshot-presentation <arquivo.png>` | Igual à anterior, já no modo apresentação, com o aviso de ESC visível e as barras recolhidas. |
| `--export-png <arquivo.png>` | Exporta só o diagrama de exemplo, em fundo claro, e sai. |
| `--export-jpg <arquivo.jpg>` | Exporta só o diagrama de exemplo em JPEG, em fundo claro, e sai. |
| `--export-pdf <arquivo.pdf>` | Exporta só o diagrama de exemplo em PDF vetorial de uma página e sai. |
| `<arquivo.bpm>` | Abre o projeto, o BPMN ou o `.bpm` do Bizagi Modeler (ou `.gflow`, `.fluxo`) ao iniciar. É o que o instalador usa no duplo clique. |

```powershell
.\target\debug\gutoflow-modeler.exe --screenshot shots\now.png
```

## Onde ficam os arquivos

| O que | Caminho |
| --- | --- |
| Projetos | Onde a pessoa salvar (extensão `.bpm`) |
| Cópia de segurança | `nome.bpm.bak`, ao lado do projeto |
| Preferências e recentes | `%APPDATA%\GutoFlowModeler\config.json` (tema, grade, encaixe, Precisão, autosave, recentes e atualizações) |
| Autosave / recuperação | `%APPDATA%\GutoFlowModeler\autosave-tabs.bpm` (pacote de todas as abas sujas; os antigos `autosave.bpm`, `autosave.gflow` e `autosave.fluxo` continuam sendo lidos como fallback) |
| Dados da versão anterior (só leitura/migração) | `%APPDATA%\FluxoModeler\` |
| Instalador do GutoFlow (instalação por usuário) | `%LOCALAPPDATA%\Programs\GutoFlow Modeler` |
| Instalador baixado pela atualização | `%TEMP%\GutoFlowModeler\updates\download-*` |

## Estrutura do projeto

```
gutoflow-modeler/
├─ Cargo.toml, Cargo.lock      dependências fixadas
├─ LICENSE                     código sob licença MIT (Copyright 2026 ItsGlutos)
├─ LICENSE-DOCS.md             documentação sob CC BY 4.0, com o texto legal em português
├─ THIRD_PARTY_NOTICES.md      licenças dos 284 pacotes Rust e das fontes embutidas
├─ README.md                   este arquivo
├─ SECURITY.md                 política, modelo de ameaças e proteções de segurança
├─ AGENTS.md                   guia de passagem para o próximo agente de código
├─ CHANGELOG.md                o que mudou em cada versão
├─ docs/
│  ├─ screenshot.png           captura oficial no tema escuro
│  ├─ screenshot-light.png     captura oficial no tema claro
│  ├─ presentation.png         captura oficial do modo apresentação
│  ├─ SECURITY-AUDIT.md        achados, correções e riscos residuais da auditoria
│  └─ ROADMAP.md               roteiro de melhorias
├─ assets/
│  ├─ gutoflow-escuro.png      ícone oficial do tema escuro (embutido no app)
│  └─ gutoflow-claro.png       ícone oficial do tema claro (embutido no app)
├─ installer/
│  ├─ GutoFlowModeler.iss      projeto do instalador (Inno Setup 6)
│  ├─ gutoflow.ico             ícone oficial usado no instalador e nos atalhos
│  └─ before-install.txt       aviso mostrado antes de instalar
├─ .github/workflows/release.yml  testes, instalador e publicação em tags v*
├─ scripts/
│  ├─ check.ps1                verificação completa em um comando
│  ├─ build-installer.ps1      gera dist\installer\*.exe e SHA256SUMS.txt
│  ├─ release-notes.ps1        notas do release a partir do CHANGELOG.md
│  └─ third-party.ps1          refaz o THIRD_PARTY_NOTICES.md a partir do Cargo.lock
└─ src/
   ├─ main.rs                  janela, ícone inicial, argumentos de linha de comando
   ├─ icon.rs                  ícones oficiais claro/escuro (PNG embutido e ícone da janela)
   ├─ app.rs                   estado do app: abas, edição, salvar/exportar, atalhos, autosave
   ├─ model.rs                 modelo do diagrama: nós, fluxos, raias, validação, exemplo
   ├─ io.rs                    projetos .bpm/.gflow/.fluxo, BPMN 2.0, SVG, PNG, JPG, PDF, CSV, config, autosave
   ├─ bizagi.rs                leitura do .bpm do Bizagi Modeler (XPDL 2.2 em ZIP)
   ├─ canvas.rs                quadro: zoom, desenho, seleção, arrastar, conectar, minimapa
   ├─ routing.rs               rotas ortogonais, Precisão, alinhamento e sobreposições
   ├─ backdrop.rs              blur real da paleta durante a exclusão por arraste
   ├─ panels.rs                barra superior, abas, menus, barra de ferramentas, paleta, status
   ├─ props.rs                 painel direito: propriedades, verificação, histórico
   ├─ overlays.rs              diálogos, busca rápida, renomear, avisos, menus de contexto
   ├─ presentation.rs          modo apresentação: quadro somente leitura e barras nas bordas
   ├─ updater.rs               GitHub Releases, download verificado e janela de atualização
   ├─ ui.rs                    temas, estilos e desenho de widgets
   └─ tests.rs                 testes de interface sem janela (quadro sintético)
```

Detalhes de arquitetura, convenções e armadilhas estão no [AGENTS.md](AGENTS.md).

## Licença

Titular dos direitos autorais: **ItsGlutos** (2026). O projeto usa duas licenças abertas,
adequadas ao tipo de obra:

| O que | Licença | Arquivo |
| --- | --- | --- |
| Código-fonte (`src/`, `scripts/`, `Cargo.toml`) | **MIT** — use, copie, modifique, distribua e venda, mantendo o aviso de direitos autorais e a licença | [LICENSE](LICENSE) |
| Documentação (`README.md`, `SECURITY.md`, `AGENTS.md`, `CHANGELOG.md`, `docs/ROADMAP.md`, `docs/SECURITY-AUDIT.md`) e imagens em `docs/` | **CC BY 4.0** — compartilhe e adapte para qualquer fim, inclusive comercial, com crédito, aviso de alterações, referência à licença e sem sugerir endosso | [LICENSE-DOCS.md](LICENSE-DOCS.md) |
| Bibliotecas e fontes de terceiros | Licenças próprias (MIT, Apache-2.0, OFL, Unicode, BSD, entre outras) | [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) |

**Como dar crédito (exemplo):**

> "GutoFlow Modeler" por ItsGlutos — código sob licença MIT
> (<https://opensource.org/license/mit>) e documentação sob CC BY 4.0
> (<https://creativecommons.org/licenses/by/4.0/>). Alterações: [descreva, se houver].

Em texto simples:

> GutoFlow Modeler, de ItsGlutos — código sob licença MIT, documentação sob CC BY 4.0.

**Ao redistribuir o programa** (o `.exe` ou uma versão modificada), leve junto `LICENSE`
e `THIRD_PARTY_NOTICES.md`: a MIT exige incluir o aviso de direitos autorais e a permissão
nas cópias, e as fontes embutidas (Ubuntu, Hack, Noto Emoji, Emoji Icon Font) têm avisos
próprios. O nome e o logotipo "GutoFlow" identificam o projeto original; a licença não dá
direito a usá-los para sugerir que uma versão modificada é oficial ou foi endossada pelo
autor.

**Origem do conteúdo:** o programa foi escrito do zero a partir do pedido da pessoa, sem
abrir, copiar ou descompilar o Bizagi Modeler (clean room). O ícone oficial do aplicativo,
fornecido pelo próprio projeto, fica em `assets/` (tema claro e escuro) e em
`installer/gutoflow.ico`; os ícones dos elementos BPMN são desenhados por código
(`canvas.rs`, `panels.rs`), o diagrama de exemplo e os textos são originais e as
capturas em `docs/screenshot.png`, `docs/screenshot-light.png` e `docs/presentation.png`
são do próprio GutoFlow Modeler. As únicas obras de terceiros são as bibliotecas e fontes
listadas em `THIRD_PARTY_NOTICES.md`. Ao adicionar um arquivo novo (imagem, som, fonte,
texto), registre a origem e a licença dele.

Este texto é um resumo prático, não é parecer jurídico. Se o uso for institucional e
exigir comprovação formal, um responsável jurídico pode conferir os arquivos de licença.

## Versão

A versão declarada no `Cargo.toml` é **0.6.1**. Ela reúne a identidade GutoFlow Modeler,
o projeto nativo `.bpm` com leitura de `.gflow` e `.fluxo`, as exportações `.gflow`, BPMN
2.0, SVG, PNG, JPG, PDF e CSV, os temas claro e escuro com os ícones oficiais, a
Precisão, o modo apresentação com navegação guiada, câmera animada e entrada em gaveta,
o autosave de todas as abas sujas, o histórico de versões, a importação de arquivos do
Bizagi Modeler, a criação encadeada arrastando o novo tipo e as setas em tempo real
durante o arraste, o instalador do Windows e a atualização pelo GitHub Releases. A versão
0.6.1 corrige a periodicidade das consultas automáticas e mantém as correções de
segurança da auditoria de 23/12/2026. Ela está publicada em
<https://github.com/ItsGlutos/gutoflow-modeler/releases/tag/v0.6.1>. O histórico completo
está no [CHANGELOG.md](CHANGELOG.md).
