# Aldeões Lite

Mod independente em **Rust/WASM** sob licença **MIT** para **Horizon Nightly `2026-12-25` (SDK `0342a42`, API `0.2`, Minecraft `26.4.1`)**.

Todo o código Rust, modelos 3D (`gabinete.json` e miniaturas), texturas procedurais, sprite de interface, ícone (`icon.png`), receitas e traduções (`pt_br` e `en_us`) foram criados de forma original neste repositório, sem assets ou código extraídos de mods proprietários.

## Recursos

- **Captura de aldeões (`aldeoes_lite:aldeao`)**: **Shift + clique direito** em qualquer aldeão vivo e acordado (ou tecla **`V`** mirando nele) transforma-o no item 3D pré-tingido com todo o NBT vanilla preservado (`VillagerData`, `Offers`, `Gossips`, `CustomName`, `Age`, `Inventory`, `equipment`). Clique direito no chão ou Ejetor (Dispenser) devolve o aldeão ao mundo.
- **8 gabinetes 3D com interior renderizado ao vivo**:
  - **Balcão de Trocas (`aldeoes_lite:balcao`)**: interface própria em tema ardósia & esmeralda com retrato 3D ao vivo do aldeão, lista rolável de ofertas, barra de XP, botões **Trocar**, **Máx.** e **Trocar Ofertas (`C`)**.
  - **Balcão Automático (`aldeoes_lite:auto_balcao`)**: automação a cada `20` ticks; slots `0..3` protegidos contra funil e excluídos ao quebrar o bloco; entradas `3..7` e saídas `7..11`.
  - **Gabinete de Horta (`aldeoes_lite:horta`)**: cultiva trigo, cenoura, batata (+2% batata venenosa), beterraba, flor-tocha e vagem de jarro; pausa a colheita se a saída estiver cheia.
  - **Gabinete Berçário (`aldeoes_lite:bercario`)**: 2 aldeões adultos + 24 de nutrição geram bebê do bioma real do bloco.
  - **Câmara Purificadora (`aldeoes_lite:purificador`)**: aldeão + Maçã Dourada + Poção de Fraqueza (`60/120/6120/6180` ticks) aplica bônus de cura nas trocas.
  - **Forja de Ferro (`aldeoes_lite:forja_ferro`)**: gera golem em `4600` ticks e colhe ferro/papoulas em `4800` ticks (pausa se saída cheia).
  - **Incubadora (`aldeoes_lite:incubadora`)**: crescimento acelerado em `2×` e ejeção automática após `Age > 20`.
  - **Visor de Inventário (`aldeoes_lite:visor_bau`)**: inventário do aldeão (`0..8`) + armadura (`8..12`, protegida contra funil), sincronizados atomicamente via `HostTransaction` diretamente em `equipment` vanilla.
- **Preservação ao quebrar (`block_drops`)**: mantém aldeões, bancadas, sementes e quaisquer itens reais armazenados (sem vazar slots de prévia do `auto_balcao`).
- **Persistência por mundo e isolamento cross-world**: índice leve salvo em `<save>/horizon-mod-data/aldeoes_lite/maquinas.tsv` via `world_data_files()`, com lazy-load no primeiro `server_tick` ativo, flush em `server_stopping` e limpeza completa em `world_lifecycle`.
- **Comandos**: `/aldeoes_lite info`, `/aldeoes_lite info <pos>`, `/aldeoes_lite list` e `/aldeoes_lite_client`.

## Instalação

1. Copie `dist/aldeoes_lite.hmod` para `%APPDATA%\horizon\horizon-mods\`.
2. Garanta `mod.aldeoes_lite:true` em `%APPDATA%\horizon\horizon-mods.txt`.

## Testes

```bash
cargo test --workspace
```

## Licença

[MIT](./LICENSE) — Copyright (c) 2026 Aldeões Lite Contributors.
