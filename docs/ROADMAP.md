# Roteiro de melhorias — GutoFlow Modeler

Guia curto para o próximo agente decidir o que fazer depois. As prioridades devem ser
confirmadas com a pessoa (veja as perguntas em aberto no `AGENTS.md`, seção 12).

## Primeiro: ouvir quem usa

1. Pedir para a pessoa abrir um fluxo real dela, usar por alguns minutos e contar o que
   sentiu falta, o que ficou confuso e o que foi mais lento que o esperado.
2. Perguntar quais das opções de salvar ela realmente usa (`.gflow`, BPMN, SVG, PNG, CSV,
   cópia, versões, autosave) e se precisa de PDF ou nuvem.
3. Perguntar o tamanho típico dos diagramas (dezenas ou centenas de elementos) para
   calibrar o modo turbo e os testes de carga.

## Candidatos de alto valor

- **Publicar como REA:** as licenças já estão no repositório (MIT para o código, CC BY 4.0
  para a documentação), mas o material só circula como recurso educacional aberto quando
  for publicado (por exemplo, num repositório público) junto com `LICENSE`,
  `LICENSE-DOCS.md` e `THIRD_PARTY_NOTICES.md`. Decidir também se o titular fica como
  "ItsGlutos" ou com nome completo/instituição.
- **Exportar em PDF:** gerar um PDF vetorial de uma página a partir do mesmo desenho do
  SVG (sem dependências pesadas, se possível) e oferecer em Exportar.
- **Abrir por duplo clique (Windows):** associar `.gflow`/`.fluxo` ao executável, aceitar
  o caminho do arquivo como argumento posicional na linha de comando e embutir um ícone
  no `.exe` (recurso do Windows) + instalador simples.
- **Salvar em nuvem:** OneDrive/SharePoint ou Google Drive (exigem autenticação e rede;
  só fazer se a pessoa pedir).
- **Fluxo de aprovação visual:** já existe o painel Verificar; acrescentar sugestões de
  correção com um clique (ex.: "adicionar evento de fim").
- **Modelos prontos:** biblioteca de processos-modelo (compras, férias, atendimento) além
  do exemplo embutido.
- **Mais BPMN:** grupos, anotações de texto ligadas a elementos, pools separados,
  marcadores de evento, exportação BPMN com metadados de documentação por elemento.
- **Acessibilidade e teclado:** navegação por Tab entre painéis, tamanho de fonte
  ajustável, atalhos para alternar abas (Ctrl+Tab / Ctrl+W) e para o menu Arquivo.

## Qualidade e desempenho

- Teste de carga também no desenho com centenas de conexões visíveis simultaneamente
  (medindo o quadro completo, não só o modelo).
- Testes de interface para salvar/carregar usando um diretório temporário (hoje os
  diálogos nativos do sistema não são automatizados).
- Perfis de release para Windows (`cargo build --release`, conferir tamanho do `.exe` com
  `strip`/LTO) e um roteiro de publicação (zip + atalho + README curto para quem não programa).
