# Artificial-Life — Simulador de Ecossistema Evolutivo em Rust

**[Jogar Demo Online (WebAssembly)](https://rafaelmm16.github.io/Artificial-Life/)**

Um simulador 2D de **Vida Artificial** feito em Rust com [`macroquad`](https://macroquad.rs/) e `rand`. Criaturas digitais de múltiplas espécies nascem com genes aleatórios, evoluem conforme se alimentam e através de seleção natural em tempo real.

## Como a evolução funciona

Cada criatura carrega um **genoma** (`src/genome.rs`) com seis traços contínuos herdados com mutação a cada geração:

- **Velocidade (`speed`)**: quão rápido a criatura consegue se mover — maior velocidade consome energia quadraticamente.
- **Campo de visão (`vision_radius`)**: distância em que detecta comida, presas ou predadores — maior visão aumenta o custo metabólico sensorial.
- **Tamanho (`size`)**: aumenta a reserva máxima de energia e a longevidade, mas eleva o gasto basal e de locomoção.
- **Agilidade (`turn_rate`)**: velocidade de curva ao perseguir comida ou fugir de predadores.
- **Limiar de reprodução (`repro_threshold`)**: estratégia evolutiva entre reproduzir cedo com menos energia ou acumular mais reserva para gerar filhos mais fortes.
- **Dieta (`diet`)**: espectro contínuo de herbívoro (`0.0`) a predador (`1.0`). Predadores caçam criaturas menores, enquanto herbívoros fogem ao avistar predadores — criando ciclos naturais de presa-predador.

A **cor** de cada criatura reflete seus genes: tons de verde/ciano indicam herbívoros eficientes, tons amarelados/alaranjados indicam maior velocidade ou onivoria, e tons vermelhos/magenta indicam predadores.

## Controles

| Controle | Ação |
| --- | --- |
| **Clique esquerdo** | Selecionar e inspecionar uma criatura (mostra visão, alvo e genes) |
| **Clique direito (segurar)** | Largar comida manualmente no mapa |
| `Espaço` | Play / Pause |
| `1`, `2`, `3`, `4` | Velocidade da simulação (`1x`, `2x`, `5x`, `10x`) |
| `V` | Mostrar/ocultar todos os raios de visão |
| `P` | Ativar/desativar predação |
| `+` / `-` | Aumentar/diminuir taxa de crescimento de comida |
| `S` | Semear +10 criaturas aleatórias |
| `R` | Resetar ecossistema |
| `H` | Ocultar/mostrar painel lateral (HUD e gráficos) |

## Como executar (Desktop)

1. Instale o Rust (caso ainda não tenha) em [rustup.rs](https://rustup.rs/) (no Windows: `winget install Rustlang.Rustup`).
2. Rode o simulador em modo otimizado:

   ```bash
   cargo run --release
   ```

Para rodar o teste unitário da simulação:

```bash
cargo test
```

## Como compilar para Web (WASM)

1. Adicione o target WebAssembly:

   ```bash
   rustup target add wasm32-unknown-unknown
   ```

2. Compile o binário `.wasm`:

   ```bash
   cargo build --target wasm32-unknown-unknown --release
   ```

3. Copie o `.wasm` gerado para a pasta `web/` e sirva localmente:

   ```bash
   cp target/wasm32-unknown-unknown/release/artificial-life.wasm web/
   cd web
   python -m http.server 8080
   ```

Abra `http://localhost:8080` no navegador.

## Estrutura do projeto

- `src/genome.rs` — Genoma, mutação, custo energético e mapeamento genético para cores.
- `src/creature.rs` — Estado individual, direção/steering, movimento toroidal e reprodução.
- `src/world.rs` — Mundo 2D, crescimento de comida em manchas férteis, percepção, predação e histórico estatístico.
- `src/ui.rs` — Painel lateral, botões, inspetor de criatura e gráficos em tempo real (população e evolução dos genes).
- `src/main.rs` — Loop principal do `macroquad`, entrada de mouse/teclado e renderização.
- `web/index.html` — Página pronta para executar a versão WebAssembly.
