# Dependências de compilação, dados incorporados e oráculos

[AET-241](../../../tasks/241-reconstrucao-core.md) · fase 1 sobre 6ba92a7b · [43 arquivos analisados](insumos.tsv). Os três TSV de chaves foram lidos em formato estruturado e comparados campo a campo com uma segunda extração da árvore sintática. Não houve boot, execução da suíte ou recompilação do Aether.

## O que o build anterior permite afirmar

Inspeção de target/release no host local em 28/12. Os arquivos de [dependências do Cargo](https://doc.rust-lang.org/cargo/reference/build-cache.html#dep-info-files) antecedem esta revisão. Normalizar os caminhos, deduplicar e intersectar com [a árvore inicial](base.tsv) produz os números abaixo. Logs run-20261228-124438.b3xsXiB3 e run-20261228-124455.WsaLzOwA. Tratam de caminhos, sem demonstrar equivalência de bytes, perfil público, retenção pelo linker ou alcance em execução.

| Arquivo e prefixo SHA-256 | Caminhos | src | build.rs | tests | gerados em target |
|---|---:|---:|---:|---:|---:|
| aether.d f2f3d0e260cba00b | 550 | 496 | 1 | 48 | 5 |
| libaether.d c35b27880d151cdd | 486 | 462 | 1 | 18 | 5 |

Os 481 caminhos versionados da biblioteca estão entre os 545 do executável. Dos 48 em tests, há três fontes Rust, duas Swift e 43 entradas de dados. A tabela ao fim mostra locais de referência atuais, inclusive leitura em teste unitário. Para reproduzir no host da abertura, executar deps.py e pathcheck.py do diretório privado identificado no [inventário](README.md), com evidence-run e antes de substituir target. Resolver manualmente os quatro concat! de table.rs. Uma repetição sobre outro build deve receber outra identificação.

* [Cargo.toml](../../../Cargo.toml) exclui differential e supervision_bench da seleção automática por test = false. O binário inclui bionic_resources e m03 por caminho em [hosted.rs, linhas 93 e 96](../../../src/hosted.rs#L93). m03 inclui hwui_catalog. O [executável diferencial](../../../tests/differential/main.rs#L24) compartilha adaptadores com outros pontos de entrada. O filtro de sessão exclui quatro DEX de laboratório. O nativo remove APK, DEX, JAR e parte das bibliotecas de três APEX. Um observador compilado sem entrada de despacho pode ficar inalcançável. Avaliar cada papel em hosted.rs:99–178 e a independência dos verificadores antes de mover arquivos. m03 tem leitura parcial neste registro.
* [build.rs](../../../build.rs#L9) retorna cedo sem keystore. Com a feature, invoca Swift para launcher, janela, WebKit e custódia em arm64 macOS 14. counter-audit adiciona counter-clicks e app-script sobre o mesmo presenter com definições diferentes. Os dois fontes Swift no relatório são compatíveis com esse caminho. As diretivas [rerun-if-changed](https://doc.rust-lang.org/cargo/reference/build-scripts.html#rerun-if-changed) bastam para criar dependência de build. Fica pendente provar o conteúdo do produto distribuído por feature. rust-window implica zephyr-core e keystore. A seleção de janela de uma sessão ocorre depois da compilação. Medir compilação limpa, incremental de um único Swift e custo do primeiro uso separadamente.
* [rust-version](https://doc.rust-lang.org/cargo/reference/rust-version.html) em Cargo.toml:5 e README.md:206 indica 1.85. A sintaxe em [inspection.rs:78](../../../src/subsystems/android/package/inspection.rs#L78), [binding.rs:100](../../../src/subsystems/execution/loader/binding.rs#L100) e hosted.rs:165 usa cadeias let estabilizadas na [1.88 para a edição 2024](https://blog.rust-lang.org/2025/06/26/Rust-1.88.0/#let-chains). O rustc local 1.100.1 não valida o mínimo. Antes de escolher entre simplificar a sintaxe e rever a declaração, aferir cada alvo, dependências e ferramenta da CI com a versão candidata.

## O que é compartilhável

1. m03.rs:1186–1209 e 1617–1641 distinguem a ordem da classpath de sua materialização. Há 34 entradas de SystemServer, oito já fornecidas e 26 com digest. O jar de sdkext tem posição antes de tethering. app_snapshot.rs:9–13 e app_worker.rs:1386 reutilizam dados. Um índice comum deve preservar ordem, namespace, seleção por perfil e origem dos bytes. Exigir falha com nome ambíguo, caminho ausente, digest divergente ou marcador prévio sem fornecedor. A seleção linear de 14 caminhos NDK em m03.rs:1475–1507 é candidata a medição de custo e frequência, sem estimativa de ganho.
2. m03.rs:2154–2185 e 3422–3500 encadeiam perfis do JNI ao conjunto de serviços. O ramo de alarme exige server_vibrator e presença de AETHER_TEST_ALARM_SERVICE. AETHER_TEST_SESSION_ALARMS seleciona outro arquivo com o mesmo destino e intervalo 8000–c000, mas digest diferente. A seleção em 3352–3404 contém alternativas de RELRO para libandroid_servers.so. A [análise dos predicados](imagens.md) mostra que o ramo visual está sombreado pelo canônico. Somar formatos semelhantes como duplicação eliminável perderia as variantes. Testar presença, ausência, valor textual 0, hash cruzado e intervalo inconsistente. Rastrear quem controla o ambiente ao entrar no processo.
3. m03.rs:1280–1323, 1530–1550 e 1645 tratam AppSearch, tethering e ICU. Os primeiros têm capturas de statfs distintas. libc++.so pode ter donos diferentes. ICU usa dois espaços como separador. As seis entradas de signed.lock coincidem com as duas primeiras colunas de verified.lock na mesma ordem. Há dois assinantes, em grupos de quatro e dois. Manter provas independentes de conteúdo, identidade, pacote e versão.
4. boot_files.rs:101–206,212–295 monta arquivos privados por perfil. install_properties limita-se a áreas de build. direct inclui gráficos, framework vazio e boot ID. stage inclui IFW, Health, IStats, Keystore e altitude, com gráficos em Preview. compose corta texto de fragmentos fixos. A [estrutura VINTF](https://source.android.com/docs/core/architecture/vintf/objects) distingue os lados do contrato. Publicação do XML não prova serviço disponível, transporte ou autorização. Para /data/system a captura tem byte 06 no deslocamento 80. data_geometry força 07, enquanto mounts anuncia /data rw e o snapshot usa a captura original. Verificar se a distinção diretório versus volume é intencional em cada regime, comparando statfs, mounts e tentativa de escrita permitida e negada. Nunca converter a geometria toda em somente leitura por deduplicação.

## Conferência independente de Settings e AppOps

Fontes de android-15.0.0_r1. [Settings.java](https://android.googlesource.com/platform/frameworks/base/+/refs/tags/android-15.0.0_r1/core/java/android/provider/Settings.java#3915) tem prefixo SHA-256 4820bf3f6e7599bb. [Telephony.java](https://android.googlesource.com/platform/frameworks/base/+/refs/tags/android-15.0.0_r1/core/java/android/provider/Telephony.java#4286) tem 43c71f8dbc7819a0. Ambos correspondem aos cabeçalhos pertinentes. No diretório privado, java Survey.java aosp a partir da raiz, com caminhos absolutos para os dois argumentos, JDK 25 e arquivos Gitiles decodificados. Log run-20261228-125147.FXPe0HTU. A auditoria temporária usou JavacTask.parse sem processadores. Percorreu somente membros diretos String das três classes, verificou modificadores, resolveu literais e referências inclusive SimInfo, leu as anotações, confrontou a união das chaves, acesso e limite. O extrator Python legado não foi executado.

| Classe | Campos e chaves distintas | Sem Readable | Legíveis sem limite | Legíveis com limite | Diferenças |
|---|---:|---:|---:|---:|---:|
| Global | 575 | 59 | 515 | 1 | 0 |
| System | 185 | 84 | 100 | 1 | 0 |
| Secure | 502 | 159 | 336 | 7 | 0 |

Os limites são 32 para data_roaming, 30 para media_button_receiver, 31 para quatro chaves Secure e 33 para três. Não ocorreu colisão interna de valores. Em outra tag, settings_tables.py:145–155 pode apagar limite anterior ao combinar aliases, e a expressão para Readable procura também no texto original. Comparar com reflexão antes de atualizar a origem. A [ramificação Wearable](https://android.googlesource.com/platform/frameworks/base/+/refs/tags/android-15.0.0_r1/core/java/android/provider/Settings.java#17963) depende de FEATURE_WATCH e está fora deste conjunto.

[SettingsProvider.java:2228–2325](https://android.googlesource.com/platform/frameworks/base/+/refs/tags/android-15.0.0_r1/packages/SettingsProvider/src/com/android/providers/settings/SettingsProvider.java#2228) separa identidade Binder, privilégios, test_only, definição da chave e restrições extras. Para MULTI_SIM_DATA_CALL_SUBSCRIPTION a alteração 172670679 é ativada desde S por padrão e demanda READ_PRIVILEGED_PHONE_STATE. Em settings/mod.rs:304–342 a condição local para SDK ≥ 31 devolve pendência de checagem. Uma chave desconhecida não é recusada só por faltar na tabela. Projetar controle por UID, privilégio, SDK no limite e acima, permissão e compatibilidade ativada ou não. Uma comparação de fontes não confirma resposta Binder.

Keys::parse constrói um mapa por tabela sob inicialização tardia em settings/mod.rs:288–294. Store::fresh em table.rs:169–201 percorre o mesmo TSV por tabela na inicialização de volume.rs:55–60. Há 214 valores incluindo vazios, cinco nulos e seis entradas não modeladas. Em ABX instalado, preservar falhas de decodificação e dados não suportados em vez de repor o estado inicial. Controlar custo por autoridade, volume e boot, separadamente das consultas.

[AppOpsManager.java](https://android.googlesource.com/platform/frameworks/base/+/refs/tags/android-15.0.0_r1/core/java/android/app/AppOpsManager.java) coincide com o primeiro hash completo de r1-app-ops.tsv. Faltam conferir proto e xmltree da imagem. app_ops_table.py usa posição, enum, modo inicial, switch e atributos da permissão. Assume aparelho sem low RAM na regra da janela de alerta. As 149 linhas têm 62 indicadores de coleta. Uma permissão perigosa exige cruzamento com o estado concedido e com a operação de controle. Não inferir isso só do modo inicial. Contagens de tabelas e assinantes em run-20261228-124948.OrRfNXSX.

## Caminhos da compilação anterior

| Caminho relativo a tests/ | Também na lib | Referências na árvore local |
|---|---|---|
| [differential/activity-alarm-native.lock](../../../tests/differential/activity-alarm-native.lock) | não | [m03.rs:3457](../../../tests/differential/m03.rs#L3457) |
| [differential/activity-alarm-session.lock](../../../tests/differential/activity-alarm-session.lock) | não | [m03.rs:3455](../../../tests/differential/m03.rs#L3455) |
| [differential/activity-connectivity-fs.txt](../../../tests/differential/activity-connectivity-fs.txt) | não | [m03.rs:1530](../../../tests/differential/m03.rs#L1530) |
| [differential/activity-connectivity-native.lock](../../../tests/differential/activity-connectivity-native.lock) | sim | [app_snapshot.rs:11](../../../src/core/app/activity/app_snapshot.rs#L11), [m03.rs:1536](../../../tests/differential/m03.rs#L1536) |
| [differential/activity-hint-manager-native.lock](../../../tests/differential/activity-hint-manager-native.lock) | não | [m03.rs:3445](../../../tests/differential/m03.rs#L3445) |
| [differential/activity-hwui.lock](../../../tests/differential/activity-hwui.lock) | não | [hwui_catalog.rs:5](../../../tests/differential/hwui_catalog.rs#L5) |
| [differential/activity-icu-zoneinfo.lock](../../../tests/differential/activity-icu-zoneinfo.lock) | não | [m03.rs:1645](../../../tests/differential/m03.rs#L1645) |
| [differential/activity-istats-native.lock](../../../tests/differential/activity-istats-native.lock) | não | [m03.rs:3438](../../../tests/differential/m03.rs#L3438) |
| [differential/activity-mainline.lock](../../../tests/differential/activity-mainline.lock) | não | [m03.rs:231](../../../tests/differential/m03.rs#L231) |
| [differential/activity-memory-pressure-native.lock](../../../tests/differential/activity-memory-pressure-native.lock) | não | [m03.rs:3436](../../../tests/differential/m03.rs#L3436) |
| [differential/activity-memtrack-native.lock](../../../tests/differential/activity-memtrack-native.lock) | não | [m03.rs:3462](../../../tests/differential/m03.rs#L3462) |
| [differential/activity-package-settings-native.lock](../../../tests/differential/activity-package-settings-native.lock) | não | [m03.rs:3441](../../../tests/differential/m03.rs#L3441) |
| [differential/activity-power-init-native.lock](../../../tests/differential/activity-power-init-native.lock) | não | [m03.rs:3432](../../../tests/differential/m03.rs#L3432) |
| [differential/activity-runtime-native.lock](../../../tests/differential/activity-runtime-native.lock) | não | [m03.rs:3422](../../../tests/differential/m03.rs#L3422), [m03.rs:4221](../../../tests/differential/m03.rs#L4221) |
| [differential/activity-system-server-classpath.lock](../../../tests/differential/activity-system-server-classpath.lock) | sim | [app_snapshot.rs:9](../../../src/core/app/activity/app_snapshot.rs#L9), [app_worker.rs:1386](../../../src/core/app/activity/app_worker.rs#L1386), [m03.rs:1186](../../../tests/differential/m03.rs#L1186) |
| [differential/activity-system-server-native.lock](../../../tests/differential/activity-system-server-native.lock) | não | [m03.rs:3515](../../../tests/differential/m03.rs#L3515) |
| [differential/activity-vibrator-native.lock](../../../tests/differential/activity-vibrator-native.lock) | não | [m03.rs:3449](../../../tests/differential/m03.rs#L3449) |
| [differential/app-sdkext.lock](../../../tests/differential/app-sdkext.lock) | não | [m03.rs:1189](../../../tests/differential/m03.rs#L1189) |
| [differential/appsearch-fs.txt](../../../tests/differential/appsearch-fs.txt) | não | [m03.rs:1281](../../../tests/differential/m03.rs#L1281) |
| [differential/appsearch-native.lock](../../../tests/differential/appsearch-native.lock) | não | [m03.rs:1283](../../../tests/differential/m03.rs#L1283), [m03.rs:1323](../../../tests/differential/m03.rs#L1323) |
| [differential/audio-policy-canonical-jni.lock](../../../tests/differential/audio-policy-canonical-jni.lock) | não | [m03.rs:3363](../../../tests/differential/m03.rs#L3363) |
| [differential/bionic-resources.txt](../../../tests/differential/bionic-resources.txt) | não | [bionic_resources.rs:5](../../../tests/differential/bionic_resources.rs#L5) |
| [differential/bionic_resources.rs](../../../tests/differential/bionic_resources.rs) | não | [hosted.rs:93](../../../src/hosted.rs#L93) |
| [differential/eventhub-native.lock](../../../tests/differential/eventhub-native.lock) | não | [m03.rs:4362](../../../tests/differential/m03.rs#L4362) |
| [differential/font-assets.lock](../../../tests/differential/font-assets.lock) | não | [m03.rs:3316](../../../tests/differential/m03.rs#L3316), [m03.rs:3582](../../../tests/differential/m03.rs#L3582) |
| [differential/hwui_catalog.rs](../../../tests/differential/hwui_catalog.rs) | não | [m03.rs:1430](../../../tests/differential/m03.rs#L1430) |
| [differential/keyboard-assets.lock](../../../tests/differential/keyboard-assets.lock) | não | [m03.rs:3312](../../../tests/differential/m03.rs#L3312) |
| [differential/m03.rs](../../../tests/differential/m03.rs) | não | [hosted.rs:96](../../../src/hosted.rs#L96) |
| [differential/media-jni.lock](../../../tests/differential/media-jni.lock) | não | [m03.rs:45](../../../tests/differential/m03.rs#L45) |
| [differential/ndk-libraries.lock](../../../tests/differential/ndk-libraries.lock) | não | [m03.rs:1491](../../../tests/differential/m03.rs#L1491) |
| [differential/visual-jni.lock](../../../tests/differential/visual-jni.lock) | não | [m03.rs:3382](../../../tests/differential/m03.rs#L3382) |
| [differential/window-manager-files.lock](../../../tests/differential/window-manager-files.lock) | não | [hwui_catalog.rs:7](../../../tests/differential/hwui_catalog.rs#L7), [m03.rs:3900](../../../tests/differential/m03.rs#L3900) |
| [fixtures/graphics-buffer/app_script.swift](../../../tests/fixtures/graphics-buffer/app_script.swift) | sim | [build.rs:92](../../../build.rs#L92) |
| [fixtures/graphics-buffer/counter_clicks.swift](../../../tests/fixtures/graphics-buffer/counter_clicks.swift) | sim | [build.rs:88](../../../build.rs#L88) |
| [fixtures/graphics-buffer/manifest.xml](../../../tests/fixtures/graphics-buffer/manifest.xml) | sim | [boot_files.rs:160](../../../src/core/app/activity/boot_files.rs#L160) |
| [fixtures/health/device-manifest.xml](../../../tests/fixtures/health/device-manifest.xml) | sim | [boot_files.rs:287](../../../src/core/app/activity/boot_files.rs#L287) |
| [fixtures/quickcore/r1-app-ops.tsv](../../../tests/fixtures/quickcore/r1-app-ops.tsv) | sim | [app_ops.rs:27](../../../src/subsystems/android/facades/app_ops.rs#L27) |
| [fixtures/quickcore/r1-settings-fresh.tsv](../../../tests/fixtures/quickcore/r1-settings-fresh.tsv) | sim | [table.rs:172](../../../src/subsystems/android/settings/table.rs#L172) |
| [fixtures/quickcore/r1-settings-global.tsv](../../../tests/fixtures/quickcore/r1-settings-global.tsv) | sim | [table.rs:10](../../../src/subsystems/android/settings/table.rs#L10) |
| [fixtures/quickcore/r1-settings-secure.tsv](../../../tests/fixtures/quickcore/r1-settings-secure.tsv) | sim | [table.rs:18](../../../src/subsystems/android/settings/table.rs#L18) |
| [fixtures/quickcore/r1-settings-system.tsv](../../../tests/fixtures/quickcore/r1-settings-system.tsv) | sim | [table.rs:14](../../../src/subsystems/android/settings/table.rs#L14) |
| [fixtures/system-server/altitude-framework-manifest.xml](../../../tests/fixtures/system-server/altitude-framework-manifest.xml) | sim | [boot_files.rs:267](../../../src/core/app/activity/boot_files.rs#L267) |
| [fixtures/system-server/android.system.keystore2-service.xml](../../../tests/fixtures/system-server/android.system.keystore2-service.xml) | sim | [boot_files.rs:255](../../../src/core/app/activity/boot_files.rs#L255) |
| [fixtures/system-server/data-system-statfs.android15](../../../tests/fixtures/system-server/data-system-statfs.android15) | sim | [app_snapshot.rs:13](../../../src/core/app/activity/app_snapshot.rs#L13), [boot_files.rs:171](../../../src/core/app/activity/boot_files.rs#L171), [boot_files.rs:335](../../../src/core/app/activity/boot_files.rs#L335), [hosted.rs:266](../../../src/hosted.rs#L266) |
| [fixtures/system-server/intent-firewall.xml](../../../tests/fixtures/system-server/intent-firewall.xml) | sim | [boot_files.rs:281](../../../src/core/app/activity/boot_files.rs#L281), [m03.rs:2895](../../../tests/differential/m03.rs#L2895) |
| [fixtures/system-server/istats-framework-manifest.xml](../../../tests/fixtures/system-server/istats-framework-manifest.xml) | sim | [boot_files.rs:263](../../../src/core/app/activity/boot_files.rs#L263) |
| [fixtures/visual-probes/signed.lock](../../../tests/fixtures/visual-probes/signed.lock) | sim | [admission.rs:11](../../../src/subsystems/android/admission.rs#L11) |
| [fixtures/visual-probes/verified.lock](../../../tests/fixtures/visual-probes/verified.lock) | sim | [admission.rs:12](../../../src/subsystems/android/admission.rs#L12) |
