# Ícone oficial por tema — plano de implementação

> **For agentes:** SUB-SKILL OBRIGATÓRIA: usar superpowers:subagent-driven-development ou superpowers:executing-plans para implementar este plano tarefa a tarefa. Marque os passos com `- [ ]`.

**Objetivo:** exibir o ícone oficial do GutoFlow no tema claro/escuro na barra superior e no ícone da janela/taskbar, e usar o `.ico` oficial no instalador.

**Arquitetura:** novo módulo `src/icon.rs` embute dois PNGs oficiais (256 px) via `include_bytes!`, decodifica com `image` e expõe `window_icon(theme)` e `IconTextures`. `App` carrega as texturas uma vez e a barra superior desenha a do tema ativo. `toggle_theme` envia `ViewportCommand::Icon` com o `IconData` do novo tema. O instalador usa o `.ico` oficial escuro versionado em `installer/gutoflow.ico`.

**Stack:** Rust, eframe/egui 0.31, crate `image` já existente, Inno Setup 6.

**Especificação:** `docs/superpowers/specs/2026-12-31-icone-oficial-temas-design.md`

## Restrições globais

- Sem novas dependências; `image` já está em `Cargo.toml` com feature `png`.
- Código e comentários em inglês; textos de interface em pt-BR.
- Assets oficiais fornecidos pela pessoa em `C:\Users\gusta\Downloads\GutoFlow-separados\`:
  `GutoFlow-claro.png`/`.ico` (tema claro) e `GutoFlow-escuro.png`/`.ico` (tema escuro).
- PNGs embutidos com 256×256 px, gerados por downscale de alta qualidade dos 1024×1024 oficiais.
- `scripts\check.ps1` precisa terminar com "Tudo certo"; `scripts\build-installer.ps1` precisa gerar instalador e `SHA256SUMS.txt`.
- Não tocar em arquivos fora do repositório; nunca apagar dados da pessoa.

## Foco de revisão

- Configuração salva em tema claro na abertura: a janela deve já nascer com o ícone claro, não piscar o escuro. Coberto na Tarefa 1 (main lê `io::load_config().theme` antes de montar o viewport).
- Alternância por Ctrl+Shift+L: deve atualizar o ícone da janela igual ao clique no botão. Coberto na Tarefa 3.
- PNG oficial ausente/corrompido em build: `include_bytes!` deve falhar na compilação, não em tempo de execução. Coberto na Tarefa 1.
- Instalador sem `installer/gutoflow.ico`: build deve falhar com mensagem clara em vez de gerar o ícone procedural antigo. Coberto na Tarefa 2.
- Repintura/CPU em repouso: a troca de tema continua pontual, sem criar repintura contínua. Coberto na Tarefa 3 (o teste de tema existente permanece).

---

### Tarefa 1: assets oficiais e módulo `src/icon.rs`

**Arquivos:**
- Criar: `assets/gutoflow-claro.png`, `assets/gutoflow-escuro.png` (256×256, RGBA)
- Criar: `src/icon.rs`
- Modificar: `src/main.rs` (declarar `mod icon;`, usar ícone inicial do tema salvo)
- Modificar: `src/ui.rs` (se necessário remover `logo_bg`? não; manter paleta intacta)

**Interfaces:**
- Produz:
  - `icon::DARK_PNG: &[u8]`, `icon::LIGHT_PNG: &[u8]`
  - `pub fn png_for(theme: crate::ui::Theme) -> &'static [u8]`
  - `pub fn window_icon(theme: crate::ui::Theme) -> eframe::egui::IconData`
  - `pub struct IconTextures { dark: TextureHandle, light: TextureHandle }`
  - `pub fn load_textures(ctx: &eframe::egui::Context) -> IconTextures`
  - `impl IconTextures { pub fn get(&self, theme: Theme) -> &TextureHandle }`
- Consome: `crate::ui::Theme` (`Dark`/`Light`).

- [ ] **Passo 1: gerar os PNGs de 256 px** com System.Drawing (bicubic, `PixelFormat.Format32bppArgb`) a partir de `GutoFlow-claro.png` e `GutoFlow-escuro.png` da pasta de downloads para `assets/gutoflow-claro.png` e `assets/gutoflow-escuro.png`; conferir dimensões 256×256 e transparência nos cantos.

- [ ] **Passo 2: escrever teste de falha em `src/icon.rs`** (`#[cfg(test)] mod tests`):
```rust
#[test]
fn theme_assets_are_distinct_official_pngs_and_icons_match() {
    assert_ne!(png_for(Theme::Dark), png_for(Theme::Light));
    let dark = window_icon(Theme::Dark);
    let light = window_icon(Theme::Light);
    assert_eq!((dark.width, dark.height), (256, 256));
    assert_eq!((light.width, light.height), (256, 256));
    assert_ne!(dark.rgba, light.rgba);
    // Dark icon: yellow mark on a dark tile; light icon: dark mark on a yellow tile.
    let dark_center = dark.rgba[(128 * 256 + 128) * 4..(128 * 256 + 128) * 4 + 4].to_vec();
    let light_center = light.rgba[(128 * 256 + 128) * 4..(128 * 256 + 128) * 4 + 4].to_vec();
    assert_ne!(dark_center, light_center);
}
```
Rodar `cargo test icon::tests -- --nocapture` e ver falhar pela ausência do módulo/funções.

- [ ] **Passo 3: implementar `src/icon.rs`** com `include_bytes!("../assets/gutoflow-escuro.png")`, `include_bytes!("../assets/gutoflow-claro.png")`; `png_for` escolhe por `Theme`; `window_icon` decodifica via `image::load_from_memory(png)` → `to_rgba8()` e devolve `IconData { rgba, width, height }`; `load_textures` decodifica ambos para `ColorImage::from_rgba_unmultiplied([w, h], &rgba)` e chama `ctx.load_texture("gutoflow-icon-dark"/"gutoflow-icon-light", image, TextureOptions::LINEAR)`; `IconTextures::get` devolve `&self.dark` ou `&self.light`.

- [ ] **Passo 4: `src/main.rs`**: adicionar `mod icon;`; em `main`, antes de `ViewportBuilder`, ler `let initial_theme = io::load_config().theme;` e usar `.with_icon(std::sync::Arc::new(icon::window_icon(initial_theme)))`; apagar `fn app_icon()` procedural (e o código não usado).

- [ ] **Passo 5: rodar** `cargo test icon::tests -- --nocapture` (PASS) e `cargo test --locked` (todos passam).

- [ ] **Passo 6: commit** `feat: adiciona icones oficiais por tema`.

---

### Tarefa 2: barra superior e troca de tema usam o ícone certo

**Arquivos:**
- Modificar: `src/app.rs` (campo `pub icons: crate::icon::IconTextures`, carregar em `from_config`, enviar `ViewportCommand::Icon` em `toggle_theme`)
- Modificar: `src/panels.rs` (`draw_logo` desenha textura; `top_bar` passa `self.icons.get(self.theme)`)
- Modificar: `src/tests.rs` (capturar comandos do viewport e novo teste de tema)

**Interfaces:**
- Consome: `icon::load_textures`, `icon::window_icon`, `IconTextures::get`.
- Produz: campo `App.icons`; `draw_logo(p: &Painter, rect: Rect, texture: &egui::TextureHandle)`.

- [ ] **Passo 1: teste de falha em `src/tests.rs`**:
  - adicionar campo `last_commands: Vec<egui::ViewportCommand>` ao `Harness` e em `frame_with_mods` guardar os comandos do viewport raiz a partir do `FullOutput` de `ctx.run(...)` (`output.viewport_output.get(&ViewportId::ROOT).map(|v| v.commands.clone()).unwrap_or_default()`).
  - teste:
```rust
#[test]
fn theme_switch_uses_official_icon_and_updates_window_icon() {
    let mut h = Harness::new();
    let dark_icon = crate::icon::window_icon(ui::Theme::Dark);
    let light_icon = crate::icon::window_icon(ui::Theme::Light);
    assert_ne!(h.app.icons.get(ui::Theme::Dark).id(), h.app.icons.get(ui::Theme::Light).id());
    h.click_at(h.app.theme_toggle_rect.center());
    h.idle(2);
    assert_eq!(h.app.theme, ui::Theme::Light);
    assert!(h.last_commands.iter().any(|c| matches!(c, egui::ViewportCommand::Icon(Some(icon)) if icon.rgba == light_icon.rgba)));
    h.key(Key::L, Modifiers { command: true, shift: true, ..Modifiers::NONE });
    h.idle(2);
    assert_eq!(h.app.theme, ui::Theme::Dark);
    assert!(h.last_commands.iter().any(|c| matches!(c, egui::ViewportCommand::Icon(Some(icon)) if icon.rgba == dark_icon.rgba)));
}
```
Rodar `cargo test theme_switch_uses_official_icon -- --nocapture` e ver falhar pela ausência de `icons`/comando.

- [ ] **Passo 2: implementar em `src/app.rs`**: `use crate::icon;`, campo `pub icons: icon::IconTextures`, em `from_config` inicializar `icons: icon::load_textures(ctx)`; em `toggle_theme`, depois de `apply_style`, chamar `ctx.send_viewport_cmd(egui::ViewportCommand::Icon(Some(std::sync::Arc::new(icon::window_icon(self.theme)))));` (o `Arc` já está importado em `app.rs`).

- [ ] **Passo 3: implementar em `src/panels.rs`**: substituir o corpo procedural de `draw_logo` por `p.image(texture.id(), rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);`; em `top_bar`, chamar `draw_logo(ui.painter(), r, self.icons.get(self.theme));` (ajustar empréstimo se necessário copiando a referência antes do closure). Manter o espaço de 28×28.

- [ ] **Passo 4: rodar** `cargo test --locked` (todos passam, incluindo `theme_button_shortcut_and_restart_keep_the_chosen_palette`).

- [ ] **Passo 5: commit** `feat: troca o icone da barra e da janela com o tema`.

---

### Tarefa 3: ícone oficial no instalador e remoção do gerador procedural

**Arquivos:**
- Substituir: `installer/gutoflow.ico` pelo `.ico` oficial escuro (`GutoFlow-separados/GutoFlow-escuro.ico`)
- Excluir: `scripts/make-icon.ps1`
- Modificar: `scripts/build-installer.ps1` (se o `.ico` não existir, falhar com mensagem clara; não chamar mais `make-icon.ps1`)

**Interfaces:**
- Consome: `installer/gutoflow.ico` já referenciado por `installer/GutoFlowModeler.iss` (`SetupIconFile`, `[Files]`, atalhos, `UninstallDisplayIcon`, associação `.bpm`).

- [ ] **Passo 1: copiar** `GutoFlow-separados\GutoFlow-escuro.ico` para `installer/gutoflow.ico`; conferir que o arquivo tem 7 imagens (16–256 px) e assinatura ICO `00 00 01 00`.

- [ ] **Passo 2: remover** `scripts/make-icon.ps1` e trocar o bloco de geração em `build-installer.ps1` por uma verificação que lança erro em pt-BR caso `installer\gutoflow.ico` não exista.

- [ ] **Passo 3: commit** `feat: usa o icone oficial no instalador`.

---

### Tarefa 4: documentação, capturas oficiais e portão de qualidade

**Arquivos:**
- Modificar: `README.md`, `AGENTS.md`, `CHANGELOG.md`, `docs/ROADMAP.md`
- Regerar: `docs/screenshot.png` (tema escuro), `docs/screenshot-light.png` (tema claro); verificar se `docs/presentation.png` precisa mudar (barra superior não aparece no modo apresentação; só regerar se o logotipo aparecer)
- Criar: nada em `src/` (contagem de testes sobe de 74 para 76: 1 em `icon.rs` + 1 em `tests.rs`; conferir a contagem real e documentar exatamente)

**Interfaces:**
- Consome: tudo das tarefas 1–3.

- [ ] **Passo 1: atualizar textos**: README (árvore com `assets/` e `icon.rs`, remover `make-icon.ps1`, dizer que o `.ico` oficial fica em `installer/gutoflow.ico` e que o ícone da barra/janela segue o tema); AGENTS (tabela do mapa com `icon.rs` e `assets/`, regra de ouro sobre ícones oficiais, seção de instalador/ícone, seção de testes com a contagem real, limitações dizendo que o `.exe` continua sem recurso de ícone embutido); CHANGELOG em `## [Não lançado]` com seção `### Adicionado` descrevendo o ícone oficial nos temas e no instalador; ROADMAP ajustando o item de embutir ícone no `.exe` (janela já usa o oficial por tema; recurso no `.exe` continua pendente).

- [ ] **Passo 2: capturas oficiais**: gerar `docs/screenshot.png` e `docs/screenshot-light.png` usando `--screenshot` com `APPDATA` temporário contendo `GutoFlowModeler\config.json` sem BOM (`{"theme":"dark"}` e `{"theme":"light"}`), restaurando `APPDATA` depois; conferir a olho que o ícone oficial aparece na barra superior nos dois temas.

- [ ] **Passo 3: rodar** `powershell -ExecutionPolicy Bypass -File scripts\check.ps1` e confirmar "Tudo certo".

- [ ] **Passo 4: rodar** `powershell -ExecutionPolicy Bypass -File scripts\build-installer.ps1` e confirmar instalador + `SHA256SUMS.txt` gerados.

- [ ] **Passo 5: inspecionar** `git status` (sem `target/`, `shots/` ou arquivos fora do repo) e **commit** `docs: documenta o icone oficial por tema`.
