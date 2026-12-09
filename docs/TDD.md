# Terravias — Technical Design Document (TDD)

**Versão:** 0.1  
**Linguagem principal:** Rust  
**Plataformas-alvo:** Windows e Linux

---

## 1. Filosofia do motor

Terravias utiliza um motor próprio em Rust especializado em cartografia, geometria vetorial e construção de infraestrutura — não uma engine genérica 3D.

O motor separa estritamente:

- Dados geométricos
- Dados topológicos
- Dados geográficos
- Renderização
- Interface
- Persistência
- Ferramentas de construção

A representação visual de um objeto nunca é confundida com sua estrutura lógica.

---

## 2. Stack tecnológica

| Biblioteca | Responsabilidade |
|---|---|
| Rust | Linguagem principal |
| `wgpu` | Renderização GPU multiplataforma |
| `winit` | Janelas e eventos de entrada |
| `egui` / `egui-wgpu` / `egui-winit` | Interface gráfica imediata integrada à GPU |
| `glam` | Matemática e transformações |
| `lyon` | Tesselação de caminhos, polígonos e curvas Bézier |
| `geo` | Operações geométricas |
| `bytemuck` | Conversão segura de buffers para GPU |
| `pollster` | Execução síncrona de inicialização assíncrona |
| `noise` | Geração procedural (fases futuras) |
| `rayon` | Processamento paralelo (fases futuras) |
| `serde` / `ron` | Serialização e persistência de mundos |
| `tracing` / `tracing-subscriber` | Logs e diagnóstico |

---

## 3. Compatibilidade gráfica e hardware de referência

Hardware de desenvolvimento inicial:

- **CPU:** Intel Core i3-3220
- **RAM:** 8 GB
- **GPU:** Intel HD Graphics 2500 (Ivy Bridge)
- **Sistemas:** Windows 10 e Zorin OS 18

### Requisitos de compatibilidade

- Testar e registrar os backends disponíveis (`DX12`, `Vulkan`, `GLES`/`OpenGL`).
- Evitar recursos avançados desnecessários na GPU (manter requisitos compatíveis com perfis `downlevel` / WebGL2-safe quando aplicável).
- Minimizar alocações de buffers por quadro e controlar consumo de memória.
- Avaliar desempenho e estabilidade diretamente no hardware alvo antes de avançar para os sistemas geográficos e urbanos.

---

## 4. Decisões arquiteturais fundamentais

### 4.1. Separação entre geometria e renderização
Vias e polígonos são armazenados como dados geométricos e topológicos (coordenadas em metros, largura, pontos de controle Bézier, propriedades). O `Rendering Engine` gera vértices e índices tesselados a partir desses dados.

### 4.2. Coordenadas do mundo e precisão numérica
- As coordenadas do mundo são armazenadas em **metros (`f64`)**, independentes da resolução da janela e da escala de DPI.
- A câmera armazena posição central em `f64` e escala (`pixels_por_metro` / fator de zoom contínuo).
- Antes do envio para a GPU (`f32`), as coordenadas são transformadas para o espaço relativo à câmera em `f64`, preservando precisão submilimétrica mesmo em mapas regionais com dezenas ou centenas de quilômetros de extensão.

### 4.3. Topologia viária
Conexões entre vias serão representadas explicitamente como nós e arestas de um grafo topológico, preservando níveis verticais (túneis/viadutos) e permissões de movimento.

### 4.4. Geografia estruturada e processamento regional
Elementos naturais (rios, lagos, declives, áreas de preservação) existirão como geometria consultável pelo `Spatial Engine`. O mundo será particionado internamente em blocos espaciais para carregamento, indexação, LOD e renderização seletiva — nunca como grade obrigatória de construção.

---

## 5. Critérios gerais de qualidade

- **Construção:** sem grades obrigatórias, precisão geométrica, edição posterior, conexões consistentes.
- **Renderização:** legibilidade em múltiplos níveis de zoom, culling/LOD, separação entre visual e dados.
- **Arquitetura:** módulos desacoplados, testes automatizados, documentação contínua, evitar abstrações prematuras.
- **Compatibilidade:** suporte a Windows e Linux, atenção a GPUs antigas e múltiplos backends gráficos.
