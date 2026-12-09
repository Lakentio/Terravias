# Terravias — Roadmap de Desenvolvimento

O desenvolvimento segue etapas incrementais onde cada fase entrega um protótipo executável e testável.

---

## Fase 1 — Motor Cartográfico e Protótipo 1 *(Em andamento)*

**Objetivo:** validar a fundação gráfica, geométrica e interativa no hardware alvo.

- [x] Estrutura inicial do repositório e documentação técnica
- [ ] Aplicação desktop Rust com janela (`winit`) e GPU (`wgpu` + `egui`)
- [ ] Validação de backend gráfico no hardware de referência (Intel HD Graphics 2500)
- [ ] Câmera 2D com coordenadas de mundo (`f64`), pan livre e zoom contínuo no cursor
- [ ] Renderização vetorial tesselada (`lyon`) de polígonos, curvas e vias
- [ ] Ferramenta interativa para desenhar estradas (retas e curvas Bézier)
- [ ] Seleção e edição direta de nós, tangentes e largura das vias
- [ ] Testes automatizados de geometria, câmera e edição viária

---

## Fase 2 — Geometry Engine (Aprofundamento)

- Operações avançadas de offset paralelo (faixas, calçadas, canteiros)
- Interseções geométricas robustas entre curvas e polígonos
- União/recorte de polígonos com `geo`

---

## Fase 3 — Sistema Viário

- Construção híbrida refinada (desenho livre ajustado para curvas suaves + edição precisa por nós)
- Geração automática de interseções topológicas no cruzamento ou conexão de vias
- Primeiras rotatórias paramétricas e controle de conexões

---

## Fase 4 — Mundo Procedural

- Sistema determinístico por seed
- Relevo, rios, lagos e florestas como geometria estruturada
- Restrições geográficas nas ferramentas de construção

---

## Fase 5 — Sistema Urbano

- Zoneamento poligonal livre
- Lotes, quadras e pegadas geométricas de edificações
- Camadas de visualização e LOD automático por zoom

---

## Fase 6 — Infraestrutura Avançada

- Cruzamentos em desnível (viadutos, túneis, trevos, intercâmbios)
- Ferrovias, estações e transporte público

---

## Fase 7 — Persistência e Otimização

- Salvamento/carregamento versionado de mundos
- Índices espaciais, particionamento regional e processamento paralelo (`rayon`)
- Benchmarks e validação em mapas regionais extensos
