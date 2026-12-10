# ruAnimator v1.1.2r4 → Rustudio upstream: porte mínimo

## Resultado atual

A candidata está isolada na branch local `sync/upstream-0ec507-ruanimator`, baseada no upstream `0ec5072ee7d0b9f737fa32687f634f93d4974015`. A `main` do fork continua em `ea8eb6c2f549614092ef33480692a858dc9a078d`; essa revisão é ancestral da candidata. Foram integrados os 13 commits publicados depois do upstream `5996384`, além dos quatro commits upstream anteriores (`dee8f15`, `3a24510`, `5fafd12`, `5996384`).

O port parcial existente foi reaplicado sem conflito textual. Os 13 commits novos do upstream não alteram os mesmos caminhos que o port. Nenhum caminho de licença foi alterado no diff da candidata em relação à `main` do fork. A candidata não foi enviada ao GitHub e a `main` não foi modificada.

O port continua **parcial**. O widget dedicado é separado do Animation Editor upstream, mas ainda não tem controles de edição funcionais. O núcleo de avaliação de propriedades existe, porém não equivale a uma integração funcional completa do ruAnimator r4. Alterações locais anteriores foram preservadas em stash e não foram incluídas.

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

## Fontes e escopo do port

- Android: `GoyDevv/Rustudio-Android`, `v1.1.2r4`, commit `664f91174efbf2dfcb475ca4051718faa1a9a05c`, `src/anim_editor.rs`.
- O upstream já possui `src/anim_editor/`; o port não substitui essa arquitetura pelo arquivo monolítico Android.
- `src/anim_editor/part_tracks.rs` define keyframes/trilhas para propriedades de peças e avalia tamanho, transparência e cor, com easing e validação.
- `src/anim_editor/serialization.rs` contém extensão de metadados para `KeyframeSequence`, com validações contra dados ambíguos ou descarte silencioso; trilhas em `CurveAnimation` continuam sem suporte.
- `src/anim_editor/ruanimator_host.rs` registra o widget separado `ru_animator`; interface e fluxo de edição continuam incompletos.
- A edição visual das trilhas, timeline, undo/redo, playback e ligação da persistência ao fluxo completo não foram demonstrados como integrados. Trilhas de câmera/VFX e ferramentas laterais Android não foram portadas.
- O módulo de trilhas conserva atribuição à implementação Android v1.1.2r4 e referência GPL-3.0. Nenhum arquivo de licença do fork/upstream foi modificado.

## Verificações e bloqueios

- `git diff --check HEAD`: passou.
- Caminhos alterados pelo port e pelos 13 commits upstream: sem sobreposição.
- Teste de proxy `node --test proxy/test/worker.test.mjs`: 12 passaram, 0 falharam.
- `cargo` e `rustc` não estão disponíveis. Não foi possível executar testes Rust, build, CI desta branch ou teste em dispositivo; portanto, a integração ainda não está validada funcionalmente.
- A branch ainda não foi publicada: o acesso Git por HTTPS/SSH não dispõe de credenciais de escrita. Não houve force push.
- Nenhum APK foi produzido. O APK experimental do CI antigo (#4, SHA `fc82938`) pertence a outra candidata baseada em `3a24510` e não valida esta branch.

## Próximo passo técnico

Disponibilizar acesso Git de escrita para publicar esta branch isolada e executar nela os testes Rust/CI completos. Só então revisar os resultados e decidir sobre atualizar a `main` ou gerar APK. Até lá, manter a candidata como trabalho local não validado.
