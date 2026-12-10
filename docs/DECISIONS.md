# Terravias — Registro de Decisões de Arquitetura (ADR)

## ADR-001 — Topologia: nós pertencem à via; o grafo é derivado
**Decisão:** `RoadNode` continua sendo geometria dentro de `Road`. A topologia é um grafo
explícito **derivado** (`topology::detect_junctions`), com `Junction { position, links[(via, segmento, t, nó)] }`.
**Por quê:** edição de nós e undo por via ficam simples; nada é dividido/duplicado ao desenhar;
o grafo pode ser recalculado só para vias tocadas. Alimenta `Intersection` na Fase 3.
**Descartado:** nós globais com vias como arestas (todo drag mexeria em estruturas compartilhadas).

## ADR-002 — Seção transversal derivada, não armazenada
**Decisão:** `RoadProperties::cross_section()` gera faixas/ciclofaixas/canteiro/calçadas a partir de
`lanes`, `width_meters` (= largura da **pista**), flags e sentido. Sem segundo estado a manter em sincronia.
**Consumo:** `CrossSection::offsets()` é a entrada do offset paralelo da Fase 2.

## ADR-003 — Níveis verticais
**Decisão:** `RoadNode::level: i8` (0 solo, >0 elevado, <0 túnel), `#[serde(default)]` (saves v1 continuam
legíveis). Vias só formam junção no mesmo nível. Rampas/transições: Fase 6.

## ADR-004 — Undo/redo por snapshots das vias afetadas
**Decisão:** `edit::History` com `AddRoad / RemoveRoad / ReplaceRoad`. Arraste = mutação direta + um
`commit_replace(antes, depois)` ao soltar. IDs são monotônicos e nunca reutilizados.

## ADR-005 — Cache de malha em espaço local por via
**Decisão:** vértices `f32` relativos à origem `f64` da via; uniform por quadro = `origem - câmera` calculado em `f64`.
LOD discreto (`tol = 0.02·2^lod`). Pan não retessela; edição invalida só a via. `RoadMeshCache<M>` é genérico
(lyon/wgpu ficam do lado do renderer).

## ADR-006 — Tolerâncias geométricas relativas
`segment_intersection` usa seno do ângulo e distâncias em metros (não produtos vetoriais crus),
robusto em coordenadas regionais; trata pontos degenerados e toque em extremidade (`Point`).

## ADR-007 — Renderização: um pipeline, uniform dinâmico, sem MSAA/depth
**Decisão:** `wgpu` com limites `downlevel` (fallback `downlevel_webgl2`), formato de superfície **não-sRGB**
(as cores do projeto já são sRGB normalizado), blending alfa, sem MSAA e sem depth. Um único buffer de uniforms
com offset dinâmico (offset `f64→f32`, escala NDC e *tint* por desenho). Ordem de pintura: água → zonas → grade →
edificações → **todas** as bordas de vias → todos os leitos → eixos → overlay → egui, numa só `RenderPass`.
Redesenho sob demanda (`ControlFlow::Wait`), vsync por padrão (`TERRAVIAS_VSYNC=0` desliga).
**Diagnóstico de hardware:** todos os adaptadores e o backend escolhido são logados e exibidos na UI;
`TERRAVIAS_BACKEND=gl|vulkan|dx12` força o backend (para testar a HD 2500).

## ADR-008 — Editor desacoplado da janela
`application::Editor` contém ferramentas, seleção, arraste, snap e propriedades, sem depender de `winit`/`wgpu`
(testado com 11 testes). `App` só traduz eventos em chamadas ao editor. Edições da UI são agrupadas em um passo
de undo (fecha após 600 ms parado).

## ADR-009 — Largura mínima em pixels derivada do LOD
Vias estreitas ficam com ≥ 2,2 px na tela; a largura mínima em metros sai do degrau de LOD (`tol ≈ 0,35/px_por_m`),
então a malha continua sendo função só de `(via, lod)` e o cache segue válido.
