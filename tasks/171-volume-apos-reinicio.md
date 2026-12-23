# AET-171 — Instalações que sobrevivem à renumeração do volume do host

**Marco de aceite** · [M07](../docs/roadmap/roadmap.md#provas-incrementais)

**Estado:** concluída em 23/12/2026. Implementada em 19/12/2026, com a abertura comprovada em sessão e o critério de logs fatais (passo 3) reaberto em 21/12, M07 e fechado (robustez estrutural). Encontrada pela [AET-169](169-quickcore-autoridade.md), ao preparar as capturas do G10.2. Implementada no branch `quickcore/aet-169`, porque bloqueia as sessões com janela das AET-169, 170 e 154.

## Fatos medidos (19/12)

- O Mac reiniciou às 17:08. Depois disso, `aether resolve` e `aether run` recusam com `permission denied` todos os apps instalados. Foi o caso do Counter e da calculadora (org.fossify.math).
- Um build de depuração instrumentado localizou a recusa no `catalog::Entry::resolve`. O registro `launcher-v1` da calculadora tem `16777230 214991437` (dispositivo e inode do volume). Hoje o volume está em `dev=16777229`, com o mesmo inode 214991437. Com o Counter, o caso é o mesmo: o inode é igual e o dispositivo mudou de 16777230 para 16777229.
- O `st_dev` de um volume APFS é atribuído na montagem. Ele não é estável entre reinicializações. O número do inode de APFS (id do objeto) é estável e não é reaproveitado.

## Leitura do código

Dois registros persistidos gravam e exigem o `st_dev` (`grep '\.dev()'` em `src/core` e `src/subsystems`):

1. `catalog.rs`, `Entry::record` e `Entry::resolve`: a linha `AET1 owner dev ino digest signer package component 1` precisa ser idêntica à do volume atual.
2. `verity/store.rs`, `IntegrityEnvironment::open`: o `head` do armazém de integridade do volume guarda dispositivo e inode do diretório `objects`.

Os demais usos de `dev` comparam metadados na mesma execução: `Lease`, recibo do installd, `package_cache`, revalidação do APK fixado, `binder_grants` e descritores protegidos. Eles não persistem entre reinicializações.

## Decisão (19/12)

Os dois registros deixam de exigir o dispositivo gravado. Exigem, na execução, que o diretório vinculado esteja no mesmo sistema de arquivos que o diretório que o contém: o volume com o diretório da instalação, e `objects` com `anchor`. O formato em disco não muda. O campo continua escrito, mas não decide nada. Assim, as instalações existentes voltam a abrir sem migração e sem perder dados.

- Precedente: o `core.checkStat=minimal` do Git ignora `st_dev` e `st_ino` porque esses valores mudam entre montagens. O conteúdo continua verificado por hash.
- O que continua verificado: o inode do volume e de `objects`, a identidade aleatória do volume, o digest e o assinante do APK, o componente e o manifesto do armazém por hash. Cada objeto continua verificado por inode e medida.
- Ganho: um volume montado por cima do diretório da instalação passa a ser recusado. Antes, era aceito se tivesse o mesmo número de dispositivo gravado.
- Alternativa avaliada: gravar o UUID do volume (`getattrlist` com `ATTR_VOL_UUID`). É mais forte entre sistemas de arquivos, mas muda os dois formatos e exige migração e FFI nova. Fica adiada sem perda: a exigência de mesmo sistema de arquivos do diretório pai já recusa a troca por outro volume.
- **Condição de revisão:** se surgir um modo de instalação em volume removível ou em imagem montada, gravar o UUID do volume.
- Reversão: um revert do commit. Nenhum dado é reescrito.

## Plano

- [x] 1. `catalog.rs`: comparar o registro campo a campo, sem o dispositivo, e exigir que volume e diretório da instalação estejam no mesmo dispositivo. Testes: registro com outro dispositivo é aceito. Outro inode, digest, assinante, componente ou dono é recusado. Linha com campo a mais ou a menos é recusada.
- [x] 2. `verity/store.rs`: abrir com o inode de `objects` e exigir `objects` e `anchor` no mesmo dispositivo. Teste: um `head` com outro dispositivo abre, e com outro inode não.
  - Feito em 19/12: `same_record` compara os campos, exceto o terceiro, e `resolve` exige o volume no dispositivo do diretório da instalação. O `head` é lido com o dispositivo ignorado, e `objects` precisa estar no dispositivo de `anchor`. Os testes `catalog_entries_are_bound_to_code_volume_environment_and_policy` e `requires_environment_identity_exclusion_and_explicit_creation` passaram a cobrir o dispositivo renumerado e os campos recusados. `catalog_signed_install_reopen_and_retirement` (ignorado por padrão, com os APKs assinados do M06) também passa. Clippy limpo nas duas configurações.
- [x] 3. Validação: testes unitários e clippy. `aether resolve` do Counter e da calculadora volta a responder. Depois, uma sessão de cada: Counter e calculadora com o roteiro 7 + 8 = 15, sem logs fatais (ADR 084).
  - Parcial em 19/12, reaberto em 21/12. `aether resolve` responde `dev.aether.probes.counter/dev.aether.visualprobes.CounterActivity` e `org.fossify.math/org.fossify.math.activities.SplashActivity.Green`, sem reinstalar nada. Lote `20261219-215927-discover-g10` (fixado com `.keep`): calculadora (`discover-00`) e Counter (`counter-00`), os dois com exit 0, 10 quadros, `RGBX=1080x2400`. A varredura de 19/12 não incluía exceções não capturadas. [Releitura de 21/12](evidencias/169/operacoes-g10.md#verificação-da-descoberta-com-roteiro-21122026): 8 na calculadora e 7 no Counter. A abertura dos apps instalados está comprovada, e o critério de logs do ADR 084 não. Repetir quando as causas estiverem tratadas. O roteiro 7 + 8 = 15 exige o build instrumentado (`counter-audit`) e fica para o lote da AET-170.
  - As duas primeiras tentativas, depois da correção, pararam no zygote por causa da [AET-170](170-configuracao-de-compatibilidade.md) (passo 4a), não do volume.
  - Fechado em 22/12 em QuickCore, com os mesmos dois APKs em instalações novas. Calculadora com 7 + 8 = 15 conferido por imagem: activity-d78ad2d938d83da7df15f6cffd08a15d e activity-b81fa79453b22c2d268afd6b06b22b8e. Counter até `Count: 2`: activity-54f085ec4c9a55f2c60c9c62a8ec4f18, activity-e9669b92bdfc0ad03def1c9e766ee2e7 e activity-010d3aec4cbd4b98298150c7ab76cafd. Todas com saída 0 e nenhuma linha fatal ou exceção não capturada. Uma primeira tentativa da calculadora não conta (activity-b6a602701ea6f7fb7d71f4ae944d5f2b): o reconhecimento de texto do instrumento não carregou antes do prazo, com o Mac ocupado, e nenhum toque foi enviado. O regime SystemServer não foi repetido, e uma reinicialização do Mac depois destas instalações também não.
- [x] 4. Registro no diário, no quadro e na continuidade.
- [x] 5. Baseline M00 no encerramento do lote (ADR 075). Aprovada em 23/12/2026 ([matriz de encerramento](149-confinamento-hospedado.md#matriz-de-encerramento-do-m07--23122026)).
