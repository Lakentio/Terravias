# Terravias — Roadmap de Desenvolvimento

O desenvolvimento segue etapas incrementais onde cada fase entrega um protótipo executável e testável.

---

## Fase 1 — Motor Cartográfico e Protótipo 1 *(Em andamento)*

**Objetivo:** validar a fundação gráfica, geométrica e interativa no hardware alvo.

- [x] Estrutura inicial do repositório e documentação técnica
- [x] Aplicação desktop Rust com janela (`winit`) e GPU (`wgpu` + `egui`) — implementada; compila e passa nos testes
- [ ] Validação de backend gráfico no hardware de referência (Intel HD Graphics 2500) — **pendente: executar nas máquinas-alvo**
- [x] Câmera 2D com coordenadas de mundo (`f64`), pan livre e zoom contínuo no cursor
- [x] Renderização vetorial tesselada (`lyon`) de polígonos, curvas e vias (cache por via e LOD)
- [x] Ferramenta interativa para desenhar estradas (retas e curvas Bézier)
- [x] Seleção e edição direta de nós, tangentes e largura das vias
- [x] Undo/redo, snap a nós, inserção/remoção de nós, níveis verticais por nó
- [x] Testes automatizados de geometria, câmera, edição viária, tesselação e shader
- [ ] Medir desempenho no i3-3220 / HD 2500 e registrar backends (DX12/Vulkan/GL) no Windows 10 e Zorin OS 18

---

## Fase 2 — Geometry Engine (Aprofundamento)

- Operações avançadas de offset paralelo (faixas, calçadas, canteiros) a partir de `CrossSection::offsets()`
- Interseções geométricas robustas entre curvas e polígonos
- União/recorte de polígonos com `geo`

---

## Fase 3 — Sistema Viário

- Construção híbrida refinada (desenho livre ajustado para curvas suaves + edição precisa por nós)
- Conversão das junções detectadas (`topology::detect_junctions`) em interseções topológicas (`Intersection`)
- Primeiras rotatórias paramétricas e controle de conexões

---

## Fase 4 — Mundo Procedural

- Sistema determinístico por seed (atenção a `sin`/`cos` entre plataformas)
- Relevo, rios, lagos e florestas como geometria estruturada
- Restrições geográficas nas ferramentas de construção

---

## Fase 5 — Sistema Urbano

- Zoneamento poligonal livre
- Lotes, quadras e pegadas geométricas de edificações
- Camadas de visualização e LOD automático por zoom

---

## Fase 6 — Infraestrutura Avançada

- Cruzamentos em desnível (viadutos, túneis, trevos, intercâmbios) usando `RoadNode::level`
- Ferrovias, estações e transporte público

---

## Fase 7 — Persistência e Otimização

- Salvamento/carregamento versionado de mundos (v2 incluirá `level`; v1 continua legível)
- Índices espaciais (`rstar`), particionamento regional e processamento paralelo (`rayon`)
- Benchmarks e validação em mapas regionais extensos
