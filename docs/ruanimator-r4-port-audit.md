# ruAnimator v1.1.2r4 → Rustudio upstream: porte mínimo

## Resultado atual

Esta auditoria está na worktree isolada `/home/daytona/workspace/ruanimator-ui-work`, branch `work/ruanimator-r4-gap-fixes`, iniciada em `33d4f90`. A candidata parte do upstream `0ec5072ee7d0b9f737fa32687f634f93d4974015`; a `main` do fork não foi modificada. Foram integrados os 13 commits publicados depois do upstream `5996384`, além dos quatro commits upstream anteriores (`dee8f15`, `3a24510`, `5fafd12`, `5996384`).

O port continua **parcial e não é equivalente ao RuANIMATOR r4 completo**. O Android r4 é um editor integrado; em Rustudio há um host/widget separado sem controles de edição funcionais. O núcleo de avaliação e a extensão de persistência são componentes isolados, não uma experiência completa do editor. A nova correção desta branch inclui ticks de part tracks na sumarização do modelo, permitindo que navegação e snapping genéricos encontrem esses keyframes.

A worktree não foi publicada e não houve alteração da `main`. Alterações locais anteriores preservadas em stash não foram incluídas.

## Upstream incorporado

Base: `rustudio-org/rustudio`, `main`, `0ec5072ee7d0b9f737fa32687f634f93d4974015`.

Treze commits após `59963840669eef0e2145154ef2a9b709d9e9e957`:

- `6ec905d`: serialização completa de datatypes Remote, paridade de tabelas Studio e limites de UnreliableRemoteEvent.
- `4e27293`: `DataModel:BindToClose` e proteções ao encerrar playtest.
- `fe8df7a`: resolução em lote e cache de assets públicos.
- `7a8ab8a`: dicionários separados para strings enviadas/recebidas no Team Create.
- `be4bc61`: disco solar, mistura de nuvens e melhorias locais de luz/PBR/grama/sombras.
- `ba9109f`: roupas em camadas, HSR, composição FACS e texturas.
- `dbc1eaf`: renderização de `TextStroke` legado.
- `ab22a97`: correção de deriva de largura em DPI fracionário.
- `327f8f4`: botão Studio Settings e atalho Alt+S na página inicial.
- `5e4c2dc`: bloqueio persistente de rotação no Android/iOS.
- `531d9d4`: editor NumberSequence e suporte ColorSequence/mobile.
- `0cb0fb8`: ferramenta Weld nativa, fallback de plugins e dicas de ferramentas.
- `0ec5072`: depth clamping por hardware para sombras solares e roughness de Plastic.

## Comparação de escopo: r4 original × port

- Fonte original: `GoyDevv/Rustudio-Android`, release `v1.1.2r4`, commit `664f91174efbf2dfcb475ca4051718faa1a9a05c`, `src/anim_editor.rs`: trata-se do editor Android integrado, não apenas do componente de trilhas externas.
- Rustudio upstream já tem `src/anim_editor/`; trazer o arquivo monolítico substituiria indevidamente arquitetura e UI. O port adaptado atual registra apenas um widget separado.
- **Existe parcialmente:** `part_tracks.rs` modela keyframes externos e interpola Size, Transparency e Color; inclui validação e preview reversível. `model.rs` guarda `AnimationData.part_tracks`; `serialization.rs` persiste extensão JSON validada em `KeyframeSequence`.
- **Corrigido nesta branch:** `AnimationData::get_summary_ticks()` agora inclui ticks externos e deduplica/ordena via `BTreeSet`, atendendo também `get_summary_ticks_in_range`, snapping (`ops.rs`) e skip anterior/próximo (`playback.rs`). Teste de regressão em `part_tracks.rs` valida ordenação, deduplicação e intervalo.
- **Bloqueadores para declarar completo:** `ruanimator_host.rs` ainda não entrega UI funcional; faltam criação/seleção/edição/apagamento de trilhas e keyframes de peça, timeline e comandos integrados, além de captura de undo/redo nas operações dessas trilhas. A sincronização de preview é somente uma função helper, sem prova de acionamento em todo caminho de scrub/playback/fechamento de documento.
- **Paridade ausente:** extensão não tem serialização em `CurveAnimation`; referências a BasePart são rebindadas pelo codec, não constituem um mecanismo robusto de alvo persistente em qualquer fluxo. Recursos laterais Android (câmera/VFX e ferramentas afins) não foram portados. O port não demonstra paridade de UX nem execução em aparelho Android.
- Arquivos reservados neste trabalho (`ui_part_tracks.rs`, `host.rs`, `ui_main.rs`, `mod.rs`) foram deixados para o outro agente. O módulo portado mantém atribuição à implementação Android/GPL-3.0; nenhum arquivo de licença foi alterado.

## Verificações e bloqueios

- `git diff --check`: passou após as alterações.
- Teste Rust novo `part_track_ticks_are_in_summary_for_navigation_and_snapping`: incluído, mas não executado porque `cargo` e `rustc` não estão disponíveis.
- O teste de proxy anterior (`node --test proxy/test/worker.test.mjs`) passou 12/12; ele não cobre este código Rust.
- Sem teste Rust, CI Rust, build Android ou teste em dispositivo, integração permanece **não validada**; não há base para afirmar que o APK r4 está completo.
- A branch não foi publicada e não há APK produzido por esta candidata. O APK experimental do CI antigo (#4, SHA `fc82938`) é de outra candidata e não valida esta branch.

## Próximo passo técnico

Integrar a UI de trilhas e os handlers de host reservados, garantir persistência/undo/redo e ciclo de vida do preview, então instalar Rust toolchain e executar testes/CI e build Android em ambiente com espaço. Manter esta worktree como candidata local até validar em dispositivo; só depois considerar publicar ou gerar APK.
