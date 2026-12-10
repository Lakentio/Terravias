# Terravias — Arquitetura Modular

Este documento descreve a organização dos módulos em `src/` e as fronteiras de responsabilidade entre os subsistemas do motor.

---

## Visão geral das camadas

```text
+-------------------------------------------------------+
|                   Application Layer                   |
|   (janela, loop de eventos, UI egui, Editor/History)  |
+---------------------------+---------------------------+
                            |
            +---------------+---------------+
            v                               v
+-----------------------+       +-----------------------+
|   Rendering Engine    |       | Infrastructure/World/ |
| (câmera, tesselação,  |       |  Building/Topology    |
|  cache, wgpu, overlay)|       | (dados lógicos/topol.)|
+-----------+-----------+       +-----------+-----------+
            |                               |
            +---------------+---------------+
                            v
            +-------------------------------+
            |   Geometry & Spatial Engines  |
            +---------------+---------------+
                            |
                            v
            +-------------------------------+
            |          Data Engine          |
            +-------------------------------+
```

---

## Descrição dos módulos (`src/`)

### `application/`
- `app.rs`: ciclo de vida (`winit` + `egui` + renderizador), tradução de eventos em ações do editor, overlays e agendamento de quadros sob demanda.
- `editor.rs`: ferramentas (selecionar/desenhar), seleção, arraste de nós/alças, snap, propriedades e histórico — **sem dependência de janela/GPU** (testável).
- `input.rs`: estado de mouse/teclado, detecção de duplo clique.
- `ui.rs`: barra de ferramentas, painel de propriedades, camadas, rótulos de vias, barra de escala, status.
- `demo.rs`: cena de demonstração determinística (lago, rio, zonas, edificações, vias).

### `edit/`
- `history.rs`: undo/redo por comandos (`AddRoad`, `RemoveRoad`, `ReplaceRoad`) com snapshots das vias afetadas.

### `topology/`
- `junctions.rs`: grafo topológico **derivado**: detecta cruzamentos, T e conexões ponta-a-ponta respeitando níveis verticais.

### `geometry/`
- `point.rs`: `Point2D` em `f64` (metros), operadores vetoriais e `Aabb2D`.
- `curve.rs`: segmentos e Bézier cúbica (avaliação, divisão De Casteljau, amostragem adaptativa, ponto mais próximo).
- `polygon.rs`: polígonos com furos, área, ponto interno.
- `intersection.rs`: interseções segmento-segmento com tolerância relativa e distância ponto-segmento.

### `rendering/`
- `camera.rs`, `viewport.rs`, `layers.rs`: câmera `f64`, dimensões/DPI, modos e camadas.
- `tessellate.rs`: `lyon` → `MeshData` em espaço local (vias em 3 camadas, polígonos, traços).
- `tess_cache.rs`: cache `RoadMeshCache<M>` por (via, LOD) + offset câmera-relativo em `f64`.
- `overlay.rs`: geometria dinâmica (grade de escala, alças, pré-visualização) reutilizando buffers.
- `renderer.rs` + `shader.wgsl`: pipeline `wgpu` (downlevel), uniform dinâmico, integração `egui-wgpu`.
- `vertex.rs`: `Vertex`, `MeshData` e teste de validação do shader.

### `infrastructure/`
- `roads.rs`: `Road`, `RoadNode` (com `level`), `RoadNetwork`, propriedades e edição de nós/alças.
- `cross_section.rs`: seção transversal derivada das propriedades (faixas, ciclofaixas, canteiro, calçadas).
- `intersections.rs`: estruturas de interseção topológica (Fase 3).
- `railways.rs`: reservado (Fase 6).

### `spatial/`
- `index.rs`: consultas por AABB (evolui para R-tree na Fase 7).

### `world/`, `buildings/`, `data/`
- Geografia (rios, lagos, terreno, seed), pegadas/lotes/zoneamento e persistência RON versionada.

---

## Executando

```bash
cargo run --release
TERRAVIAS_BACKEND=gl cargo run --release     # força OpenGL (útil na HD 2500)
TERRAVIAS_VSYNC=0 cargo run --release         # sem vsync (medir desempenho)
RUST_LOG=debug cargo run                      # logs detalhados
```
