# Terravias — Game Design Document (GDD)

**Versão:** 0.1  
**Status:** Concepção e prototipagem inicial  
**Categoria:** Procedural Urban & Infrastructure Builder  
**Plataformas-alvo:** Windows e Linux

---

## 1. Visão geral

### 1.1. O que é o Terravias?

Terravias é um software de construção urbana e infraestrutura com geração procedural de mundos, desenvolvido em Rust e baseado em um motor gráfico e geométrico próprio.

O projeto combina características de jogos como *Cities: Skylines* e *TheoTown*, mas modifica fundamentalmente a maneira como o jogador interage com o espaço. Seu principal diferencial é oferecer **liberdade geométrica de construção**, sem depender de grades, células ou posicionamentos predeterminados.

O jogador recebe uma região geográfica gerada proceduralmente e pode desenvolver cidades, redes viárias, sistemas de transporte e infraestrutura utilizando ferramentas avançadas de desenho e edição.

**Terravias é, acima de tudo, uma ferramenta de construção urbana e engenharia de infraestrutura apresentada como um jogo.**

### 1.2. Referências e inspirações

- **Cities: Skylines:** variedade de infraestrutura, redes viárias complexas, diversidade de edifícios, cidades extensas e flexibilidade de planejamento — sem dependência de apresentação 3D tradicional, limitações geométricas de construção ou gerenciamento econômico/social complexo.
- **TheoTown:** clareza visual, facilidade de leitura da infraestrutura, edificações individuais e perspectiva cartográfica simples — sem limitações de tráfego, variedade reduzida de estradas, restrições de curvas/rotatórias ou dependência de grades.
- **Google Maps e OpenStreetMap:** representação cartográfica 2D vista de cima, ruas e avenidas como superfícies vetoriais, edificações como pegadas geométricas, rios/lagos/parques/terrenos, rótulos cartográficos, zoom contínuo e níveis de detalhamento (LOD).

---

## 2. Filosofia do projeto

1. **Liberdade geométrica:** nenhuma construção deverá depender obrigatoriamente de uma grade.
2. **Precisão:** elementos construídos deverão possuir dimensões, posições e propriedades configuráveis.
3. **Simplicidade visual:** a apresentação deve priorizar a legibilidade cartográfica.
4. **Profundidade técnica:** sistemas internos podem ser extremamente sofisticados, mesmo que sua representação visual seja simples.
5. **Modularidade:** os sistemas deverão ser independentes e evoluir sem exigir reconstruções completas do projeto.

> O jogador não deve precisar adaptar seu planejamento às limitações de uma ferramenta de construção. A ferramenta deve se adaptar às necessidades do jogador.

---

## 3. Escopo e características principais

### 3.1. Escala geográfica

O mundo será dividido em regiões inteiras contendo múltiplas cidades e áreas naturais: cidades, municípios, vilarejos, áreas rurais, florestas, montanhas, rios, lagos, rodovias intermunicipais, ferrovias e regiões costeiras.

### 3.2. Geração procedural

- Geração baseada em sementes (*seeds*).
- Criação aleatória ou determinística via seed informada.
- Distribuição coerente dos elementos geográficos.

### 3.3. Representação visual

- Perspectiva 2D top-down inspirada em aplicativos de GPS.
- Renderização vetorial, zoom contínuo, câmera livre, camadas e identificação cartográfica.
- Edificações representadas por polígonos (*footprints*).

---

## 4. Sistemas planejados

1. **Sistema cartográfico:** câmera 2D, zoom contínuo, pan livre, coordenadas geográficas internas, polígonos, caminhos, textos, camadas e LOD.
2. **Sistema de construção viária:** desenho livre + edição por nós (início, término, intermediários, curvas Bézier, tangentes, raios de curvatura, largura, faixas, sentido, velocidade, calçadas, ciclovias, canteiros). Categorias extensíveis (locais, residenciais, coletoras, avenidas, boulevards, arteriais, rodovias, autoestradas, expressas, corredores de ônibus, ciclovias, vias compartilhadas).
3. **Sistema de interseções:** estruturas topológicas explícitas (cruzamentos simples e complexos, rotatórias, entroncamentos, trevos, interseções direcionais/semaforizadas, controle de conversões e prioridades).
4. **Infraestrutura avançada:** viadutos, túneis, passagens em desnível, ferrovias, estações, pátios, transporte público (ônibus, corredores exclusivos, trilhos urbanos) e mobilidade ativa.
5. **Sistema de edificações:** pegadas geométricas poligonais com posicionamento livre, rotação, redimensionamento, associação a terrenos e níveis de detalhe (Regional, Bairro, Detalhado, Cadastral).
6. **Sistema de zoneamento:** áreas baseadas em polígonos livres (Residencial, Comercial, Industrial, Misto, Institucional, Recreativo, Áreas especiais).
7. **Terreno e geografia:** planícies, colinas, montanhas, vales, rios, afluentes, lagos, oceanos, baías, penínsulas, florestas e vegetação que condicionam a construção.

---

## 5. Camadas de visualização

| Modo | Conteúdo |
|---|---|
| Padrão | Ruas, edifícios, terrenos e parques |
| Tráfego | Informações de circulação |
| Zoneamento | Categorias de utilização do solo |
| Densidade | Distribuição e ocupação construtiva |
| Transporte público | Linhas e estações |
| Infraestrutura | Redes e equipamentos de infraestrutura |
| Geografia | Relevo, rios, lagos e vegetação |
| Cadastral | Terrenos e limites de propriedades |

---

## 6. Explicitamente fora do escopo

Não fazem parte do escopo principal: felicidade, satisfação, impostos, orçamento municipal, economia, emprego, criminalidade, demandas RCI, crescimento populacional e gerenciamento de serviços públicos.

Modificação de relevo (escavação, terraplanagem, aterros, canais artificiais, barragens) e simulação individual de veículos ficam reservadas para expansões futuras após consolidação dos sistemas fundamentais.

---

## 7. Objetivo do primeiro protótipo

Comprovar a viabilidade da fundação técnica com uma aplicação desktop em Rust capaz de:

1. Abrir uma janela.
2. Exibir um mapa 2D.
3. Movimentar a câmera.
4. Aplicar zoom contínuo.
5. Renderizar polígonos.
6. Renderizar curvas.
7. Desenhar estradas.
8. Selecionar e editar nós.
9. Manter precisão independente da resolução da tela.
