# Terravias — Arquitetura Modular

Este documento descreve a organização dos módulos em `src/` e as fronteiras de responsabilidade entre os subsistemas do motor.

---

## Visão geral das camadas

```text
+-------------------------------------------------------+
|                   Application Layer                   |
|        (janela, loop de eventos, input, UI egui)      |
+---------------------------+---------------------------+
                            |
            +---------------+---------------+
            v                               v
+-----------------------+       +-----------------------+
|   Rendering Engine    |       | Infrastructure/World/ |
| (câmera, camadas,     |       |   Building Engines    |
|  tesselação GPU, HUD) |       | (dados lógicos/topol.)|
+-----------+-----------+       +-----------+-----------+
            |                               |
            +---------------+---------------+
                            v
            +-------------------------------+
            |   Geometry & Spatial Engines  |
            |  (pontos f64, Bézier, polígonos|
            |   interseções, índices esp.)  |
            +---------------+---------------+
                            |
                            v
            +-------------------------------+
            |          Data Engine          |
            |  (serialização, save/load)    |
            +-------------------------------+
```

---

## Descrição dos módulos (`src/`)

### `application/`
- `app.rs`: ciclo de vida da aplicação, integração `winit` + `egui` + renderizador, ferramentas ativas e estado de edição do protótipo.
- `input.rs`: rastreamento de teclado/mouse, atalhos de câmera (pan/zoom), cliques e arraste de nós.

### `geometry/`
- `point.rs`: `Point2D` em `f64` (coordenadas reais do mundo em metros), operações vetoriais básicas e bounding boxes (`Aabb2D`).
- `curve.rs`: segmentos lineares e curvas cúbicas de Bézier (`CubicBezier2D`), avaliação, derivadas, tangentes, amostragem e comprimento aproximado.
- `polygon.rs`: polígonos vetoriais com contorno externo e furos, cálculo de área e teste de ponto interno.
- `intersection.rs`: interseções segmento-segmento, distância ponto-segmento e projeção em curvas.

### `rendering/`
- `camera.rs`: câmera 2D ortográfica em `f64` com transformação mundo ↔ tela e zoom contínuo centrado no cursor.
- `viewport.rs`: dimensões físicas/lógicas da janela e fator de escala DPI.
- `layers.rs`: modos de visualização e visibilidade das camadas cartográficas.
- `renderer.rs`: pipeline `wgpu` para geometria vetorial 2D (tesselada via `lyon`), seleção automática/segura de adaptador para GPUs antigas e integração com `egui-wgpu`.

### `infrastructure/`
- `roads.rs`: entidades de via (`Road`, `RoadNode`, `RoadCategory`, propriedades configuráveis, edição de nós e handles de Bézier).
- `intersections.rs`: estruturas iniciais para interseções topológicas e conectividade entre vias.
- `railways.rs`: reservado para infraestrutura ferroviária (Fase 6).

### `spatial/`
- `index.rs`: consultas espaciais e indexação por região/AABB (Fase 7 / otimização).

### `world/`
- `generator.rs`, `terrain.rs`, `rivers.rs`, `lakes.rs`: geração procedural determinística por seed e representação geográfica (Fase 4).

### `buildings/`
- `building.rs`, `parcels.rs`, `zoning.rs`: pegadas geométricas de edificações, lotes e zoneamento poligonal livre (Fase 5).

### `data/`
- `serialization.rs`, `world_file.rs`: persistência e versionamento de mundos em RON/JSON (Fase 7).
