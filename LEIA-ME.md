# Terravias — Protótipo 1 (arquivos novos/alterados)

Copie as pastas sobre o repositório (mesmos caminhos). Arquivos **não** incluídos permanecem como estão
(`geometry/curve.rs`, `polygon.rs`, `geometry/mod.rs`, `camera.rs`, `viewport.rs`, `layers.rs`, `spatial/*`,
`world/*`, `buildings/*`, `data/*`, `infrastructure/intersections.rs`, `railways.rs`, docs GDD/TDD).

Novo/alterado: `Cargo.toml`, `src/lib.rs`, `src/main.rs`, `src/application/*`, `src/edit/*`, `src/topology/*`,
`src/rendering/{mod,overlay,renderer,tess_cache,tessellate,vertex}.rs` + `shader.wgsl`,
`src/infrastructure/{mod,roads,cross_section}.rs`, `src/geometry/{point,intersection}.rs`, docs (DECISIONS, ROADMAP, ARCHITECTURE).

## Rodar
    cargo run --release
    TERRAVIAS_BACKEND=gl cargo run --release   # ou vulkan / dx12
Rust ≥ 1.85 (a árvore de dependências usa wayland-protocols 0.32, que pede 1.86 no Linux/Wayland; use rustup atualizado).

## Controles
V selecionar · R desenhar via · clique = ponto · Enter/botão direito = concluir · Esc cancela
Duplo clique na via = inserir nó · Del = remover nó · Shift+Del = remover via
Botão do meio / Espaço+arrastar / botão direito (selecionar) = mover · roda = zoom no cursor
Ctrl+Z / Ctrl+Y = desfazer/refazer · Alt = sem snap · G = grade · Home = início

## Validado aqui
`cargo check` e `cargo test`: 67 testes passando (geometria, edição/undo, topologia, tesselação, cache, shader WGSL via naga).
**Não validado aqui:** execução com janela/GPU (sem display neste ambiente). O primeiro passo no seu PC é rodar e
conferir no painel "Gráficos" qual adaptador/backend o wgpu escolheu na HD 2500.
