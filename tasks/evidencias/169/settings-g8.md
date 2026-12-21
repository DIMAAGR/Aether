# AET-169 G8 — dono de `settings` e `content` sem o SystemServer

Investigação da decisão que o [QuickCore, seção 7](../../../docs/architecture/quickcore.md#7-configurações-settings) deixou **dependente de prova**. O G9 (atividades) espera esta decisão. Este documento junta fatos com fonte, fatos medidos e hipóteses, e marca cada um como tal.

## Fatos com fonte (android-15.0.0_r1)

As fontes foram lidas como texto. Na lista, `sha256/16` indica os 16 primeiros dígitos hexadecimais do sha256:

| Arquivo | sha256/16 |
|---|---|
| `packages/SettingsProvider/AndroidManifest.xml` | 24d5770a4eb36916 |
| `SettingsProvider.java` | e4b1b99fd1323a4d |
| `GenerationRegistry.java` | 3d37526d27d84fe2 |
| `core/java/android/content/IContentProvider.java` | cc70ef1e7f86fc5a |
| `ContentProviderNative.java` | 64c211d6fd43dd66 |
| `Settings.java` | 4820bf3f6e7599bb |
| `ContentResolver.java` | 66cdb2db47462215 |

1. **Processo.** O manifesto declara `sharedUserId="android.uid.system"` e `android:process="system"`. O provedor `settings` tem `multiprocess="false"` e `singleUser="true"`. Portanto, ele roda no processo do system_server.
2. **Como o app chega ao provedor.** `ContentResolver` acquire → `IActivityManager.getContentProvider` (código 30, tabela do G4) → um `ContentProviderHolder` com o binder `IContentProvider` do provedor.
3. **`IContentProvider` é escrito à mão** (`ContentProviderNative`), não gerado por AIDL. Os códigos são `FIRST_CALL_TRANSACTION + n`:
   - `query` 1, `getType` 2, `insert` 3, `delete` 4, `update` 10, `bulkInsert` 13;
   - `openFile` 14, `openAssetFile` 15, `applyBatch` 20;
   - **`call` 21**, `getStreamTypes` 22, `openTypedAssetFile` 23, `createCancellationSignal` 24;
   - `canonicalize` 25, `uncanonicalize` 26, `refresh` 27, `checkUriPermission` 28;
   - as variantes assíncronas usam 29 a 32.
4. **Métodos de `call` atendidos pelo SettingsProvider:**
   - `GET_`, `PUT_`, `DELETE_`, `RESET_` e `LIST_` para `system`, `secure`, `global` e `config`;
   - `SET_ALL_CONFIG`;
   - `SET_SYNC_DISABLED_MODE_CONFIG` e `GET_SYNC_DISABLED_MODE_CONFIG`;
   - `REGISTER_MONITOR_CALLBACK_CONFIG` e `UNREGISTER_MONITOR_CALLBACK_CONFIG`.
5. **Geração.** Com a chave `_track_generation`, a resposta traz `_generation_index` e `_generation` e um `MemoryIntArray` compartilhado (GenerationRegistry), que o `NameValueCache` do app consulta antes de repetir o `call`.
6. **Observadores.** Eles passam por `IContentService` (`content`): `unregisterContentObserver` 1, `registerContentObserver` 2 e `notifyChange` 3 (tabela do G4).

## Fatos do Aether (código)

- O broker já reconhece o contrato de leitura. [domain.rs](../../../src/subsystems/android/binder/domain.rs) `settings_read` aceita só `call` (21) com `GET_global`, `GET_secure` e `GET_system` (e `LIST_config` no app visual) e transfere a região `SharedRegion::Settings` da memória de geração (decisão de 14 dez., ADR 038/046).
- [user_settings.rs](../../../src/subsystems/android/user_settings.rs) valida as invariantes do XML persistido. Não atende o contrato.

## Fatos medidos

- Baseline b55: o PID 32831 (system_server) abre `/system/priv-app/SettingsProvider/SettingsProvider.apk`, e o installd cria os dados de `com.android.providers.settings` com UID 1000.
- **Captura do G5 (19/12),** numa abertura do Counter, com `capture_g5.py`:
  - `activity` 30 `getContentProvider("settings")` uma vez; a resposta tem 1252 B e 2 objetos Binder;
  - `IContentProvider` 21 `call` três vezes, todas `GET_global` com o extra `_track_generation`, para `render_shadows_in_compositor`, `force_resizable_activities` e `show_angle_in_use_dialog_box`;
  - as três respostas têm 312 B: um `Bundle` com `value` nulo, `_generation_index` 0, 1 e 2, `_generation` 1 e um `MemoryIntArray` com um `ParcelFileDescriptor`;
  - nenhuma chamada a `IContentService`.

## Decisão (19/12/2026)

A hipótese de leitura se confirmou para o Counter. A decisão é a **autoridade Rust**, restrita a `GET_*` com geração. Escritas, `LIST_*`, `RESET_*`, monitores e observadores são recusados e contados como contrato ausente até haver consumidor. O SettingsProvider num processo ART próprio fica como contingência. A decisão está registrada no [QuickCore, seção 7](../../../docs/architecture/quickcore.md#7-configurações-settings).

## Alternativas, a decidir pela prova

| | Autoridade Rust (`subsystems/android/settings`) | SettingsProvider original num processo ART próprio |
|---|---|---|
| Ordem do ADR 085 | 3, Rust direto | 4, upstream isolado, com vantagem a demonstrar |
| Contrato a implementar | `IContentProvider` 21 (os métodos que a captura mostrar), `Bundle` do `call`, geração por `MemoryIntArray` (a região já existe no broker), `content` 1–3, permissões de escrita e persistência no mesmo XML | Nenhum no provedor. Ele exige `package`, `activity` (publicação do provedor), `content` e `user` prontos, ou seja, o G6 e parte do G9 antes do G8 |
| Custo residente | nenhum processo novo | um processo ART (comparar com o custo do AET-146) |
| Risco | semântica de `RESET_`, `config` e `monitor` | ordem de prontidão, e um UID 1000 fora do system_server com o contexto SELinux do processo do sistema |

**Hipótese a testar primeiro:** os apps do catálogo só leem (`GET_*`, com geração) e registram observadores. Se a captura e a contagem confirmarem isso, a autoridade Rust atende primeiro o subconjunto de leitura e observação, e cada método recebido fora dele é contado como `contrato ausente`. Escritas ficam com o contrato de permissão r1: `SecurityException` sem `WRITE_SECURE_SETTINGS`. Se a hipótese falhar, decidir pela tabela acima com a contagem real.

**Critérios de prova:**

- igualdade dos valores lidos contra a referência para as chaves capturadas;
- igualdade byte a byte do `Bundle` de resposta, com objetos mascarados;
- custo do primeiro `Settings.*.get`;
- observador notificado depois de um `PUT` autorizado;
- escrita sem permissão recusada.

## Resultado do G8.2 e G8.3 (testes unitários, 2026-12-19)

- `src/subsystems/android/settings/`: `SettingsAuthority` (`IContentProvider`), `bundle.rs` (codec de `Bundle` r1) e `table.rs` (tabela de chaves e armazém ABX).
- `captured_requests_get_the_captured_replies`: os três pedidos 21 do Counter recebem as respostas de 324 bytes da referência, iguais byte a byte, exceto o número do descritor no objeto FD do offset 196. Os índices 0, 1 e 2 e a geração 1 coincidem.
- Também cobertos: índices do `GenerationRegistry` (chave pré-definida ou definida tem índice próprio, chave não declarada e nula compartilha `""`), `NULL_SETTING_BUNDLE`, ausência de dados de geração sem região, `enforceSettingReadable` (isenções abaixo do appId 10000, `FLAG_TEST_ONLY`, sistema ou plataforma) e recusas contadas.
- `cargo test --release --features keystore --lib`: 518 aprovados, 5 ignorados. Clippy `--release --features keystore --all-targets -D warnings`: limpo.
- Leitura de código-fonte, não teste diferencial: as regras vêm de `SettingsProvider.java`, `GenerationRegistry.java`, `ContentProviderNative.java` e `DatabaseUtils.java` do android-15.0.0_r1.
- Pendente: G8.4, que exporta a região `MemoryIntArray` criada pelo hospedeiro e mantém os valores de geração nela.
