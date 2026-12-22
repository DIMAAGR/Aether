# Suíte diferencial contra o Android de referência

[AET-169 G11.13e](../../tasks/evidencias/169/hibrido-g11.md) · Com o AVD dedicado conferido, `python3 -B tasks/evidencias/169/append_reference.py` registra o efeito de pwrite e write com O_APPEND em arquivo temporário, sem exigir root. O controle local é `cargo test --release --features keystore --lib volume_append_tracks_file_end`. Comparar conteúdo e posição após cada operação. O limite de tamanho pertence ao host. A correspondência do modelo com a referência não substitui a execução da aplicação em D.

[M06](../../tasks/evidencias/118/lote-m06.md) · Preparar o observador gráfico com `sh tests/fixtures/binder-uapi/build.sh --visual-reader` e o DEX com `sh tests/fixtures/framework-probe/build-direct.sh visual`. `aether test m06 --list` descobre os casos. `aether test m06` usa as instalações e referências locais. `--only v6-counter` seleciona o ramo e as dependências. `--failed` seleciona falhas e bloqueios do último lote concluído que contém casos v6. Sem ocorrências, informa a ausência e sai sem abrir Android. `--list` combina com ambas as opções. Depois do aceite específico repetir o M06 integral, M05 e M00. Consulte `aether dashboard --tab Tests`.

As referências locais do Activity Probe ficam em `target/differential/references/m05/`. O README local identifica o volume CE, a instalação anterior e a captura inicial no Android. Preserve cada árvore privada com seus metadados. Os dois diretórios `activity-installer-{unlock,qgk}-030` continuam na raiz por serem entradas dos scripts.

Os lotes ficam em `target/differential/suites/{m00,m05,m06,aet073,aet074,aet082,aet118,aet142,aet-169}/AAAAMMDD-HHMMSS-id` (UTC). A retenção global mantém os dez lotes concluídos mais recentes entre todos os grupos, além dos incompletos e dos fixados com um arquivo `.keep` na raiz do lote. Ao terminar, os logs de sessões com retirada confirmada ficam no diretório do caso, ao lado de `stdout.log`. Os caminhos brutos do stdout registram a localização no momento da execução. O replay visual procura antes a cópia arquivada. Instalações, credenciais, referências e caches ficam fora da rotação. Para importar resultados antigos com o laboratório parado, executar `python3 tests/support/suite_store.py --migrate`.

[Janelas em QuickCore](../../tasks/142-janelas.md#janelas-em-quickcore--22122026) · `python3 tests/differential/window_campaign.py [scroll|text|pair|burst]` dirige janelas reais de Input e Layout pelo roteiro do apresentador, num HOME descartável. Exige o binário com `counter-audit`, a tela desbloqueada e o Mac parado. Não é comparação com o Android.

Com um Hello instalado, `aether test visual --early-close m06-hello-<geração>` testa dois pedidos de fechar antes da primeira apresentação. Use o identificador local de dez dígitos hexadecimais. O dashboard aceita repetir esse caso isoladamente. O ensaio normal do Layout também verifica a última geometria solicitada antes do primeiro recibo. [Reprodução e resultados](../../tasks/evidencias/118/primeiro-quadro.md)

[M06 · Hello instalado](../../tasks/evidencias/069-hello-host.md) · `aether test visual-install` provisiona os APKs assinados em volumes separados. `aether activity preview <ambiente> <hello.apk>` observa um quadro produzido no Mac. `aether test graphics` valida o host com uma captura da referência.

Executa as mesmas bibliotecas ELF no Aether, no Mac, e no Android de referência, e compara resultado, regiões e proteções efetivas, liberação e encerramento. O Android serve de referência comportamental para o Aether. [AET-004](../../tasks/004-referencia-android-16k.md) · [AET-005](../../tasks/005-suite-diferencial.md) · [Estratégia de testes](../../docs/engineering/engenharia.md#estratégia-de-testes)

A suíte não faz parte de `cargo test`. Ela exige um emulador e roda apenas quando chamada ou quando os critérios de uma tarefa a exigem.

## Como rodar

```sh
tests/differential/reference.sh create   # uma vez por máquina
tests/differential/run.sh                # inicia ou reaproveita o emulador e roda todos os casos
tests/differential/run.sh --hashes       # confere também os arquivos locais da imagem
tests/differential/run.sh --no-start bss # sem iniciar o emulador, só casos cujo id contém "bss"
tests/differential/reference.sh stop     # encerra o emulador quando não for mais usado
```

O `run.sh` faz o seguinte:

- gera as fixtures, se faltarem, e o runner Android;
- reaproveita o emulador do AVD `Aether_API35_16K` se ele estiver no ar, ou o inicia sem janela e espera o boot;
- confere o ambiente contra [reference.lock](reference.lock);
- executa `cargo test --test differential`.

O resultado estruturado fica em `target/differential/resultado.json`, e `--save <arquivo>` guarda uma cópia. A saída é 0 só quando todos os casos coincidem com a classificação esperada em [cases.tsv](cases.tsv).

`art-macos.sh` compara a fronteira do ART original no runner convencional com o DEX interpretado na referência. `art-low4g.sh` compara o pedido isolado de endereço baixo. `art-layout-macos.sh` executa os controles locais do layout de 8 GiB e oferece uma execução separada com provisionamento Apple. Os resultados do ART e do layout são registrados separadamente dos indicadores da suíte de ELF. [AET-023](../../tasks/023-dex-interpretado.md) · [Layout e provisionamento](../../docs/research/art-layout-macos.md)

`art-high-heap.sh` executa a baseline de CPU e memória da arena alta no Mac e guarda `macos.tsv` e `timings.tsv` em `target/differential/art/high-heap`. `art-reference.sh memory` mede memória e GC com o ART original no Android de referência. São provas distintas da suite de compatibilidade ELF e da execução do DEX no Mac. [Baseline da arena alta](../../docs/engineering/baseline-heap-art.md)

`art-reference-component.sh` aplica os patches do ART em fontes pinadas, testa o mesmo ELF de arena e referências no Aether e na referência e arquiva a desmontagem do decoder. O segundo ELF instancia os bitmaps do LOS com `SpaceBitmap` e `MemMap` reais na base da arena, exercita os consumidores do GC e roda nos dois ambientes pelo perfil `art-bitmap`. `art-reference.sh references` produz o oráculo DEX do ART original para campos, arrays, primitivas, CAS e raízes após GC. [AET-023](../../tasks/023-dex-interpretado.md)

`art-high-heap-apex.py` verifica o export Colab, extrai e audita a APEX e prepara um snapshot experimental. Aceita os exports cujos hashes estão registrados. Com `--run`, executa as cinco fixtures com o loader padrão e repete `references`, `barriers` e `memory` com `-Xgc:SS,preverify,postverify`. `--compare` valida DexProbe, a saída gerenciada, as coletas explícitas, a recuperação do LOS e o heap verificado contra `art-reference.sh`. `art-reference.sh barriers` produz o oráculo de barreiras em cinco coletas. `art-high-heap-bench.py` mede CPU, memória e GC no Aether, na mesma variante no emulador com SemiSpace e no ART original com CMC. Registra as métricas sem equivalência direta separadamente. [Resultado](resultados/aet-023-apex-0004.json) `art-procfs.sh` executa o mesmo ELF Bionic nos dois ambientes para comparar ProcFS, TLS e threads. `art-procfs.sh memory` verifica separadamente RSS convidado, pico amostrado, páginas privadas, recuperação e os contratos de descritores usados pelo DEX. [Memória convidada](../../tasks/023-dex-interpretado.md#procfs-de-memória) [Procedimento da AET-023](../../tasks/023-dex-interpretado.md#reproduzir-o-recorte)

`art-clock.sh` correlaciona o `svc` observado no DEX Probe com o mapa do vDSO e compara a consulta de CPU com o fallback do Bionic no Aether. O oráculo exige retorno, `EFAULT`, avanço do relógio, sentinelas e SIGSEGV retomado entre chamadas. Os resultados ficam em `target/differential/aet-019`, separados dos contadores de ELF. [AET-019](../../tasks/019-syscall-direta.md)

`tests/differential/clock-bench.sh` confere o SHA-256 da fixture de relógios nos dois ambientes, mede o mesmo laço de chamadas com um controle sem consultas e verifica os resultados gravados para os relógios Linux 0, 1, 2, 3, 6 e 7. A consulta a identificadores inválidos exige `EINVAL` nos dois ambientes. Uma syscall fora do contrato confirma o diagnóstico do Aether. `--host-only` executa o controle no Aether com o emulador encerrado. Os dados ficam em `target/differential/aet-096`. [AET-096](../../tasks/096-clock-gettime.md)

`python3 tests/differential/art-high-heap-bench.py --rounds 10 --output target/differential/aet-095` intercala o Aether com e sem trace, a variante SemiSpace no Android e o ART original com CMC. `--case throughput --trace off` mede a fixture sustentada sem o trace do Aether. O harness valida os hashes, compara os checksums do bytecode e salva as amostras e as saídas de cada execução. [AET-095](../../tasks/095-trace-configuravel.md) · [AET-097](../../tasks/097-throughput-art.md)

Para uma referência física, passe `--serial SERIAL` ao harness ART ou a `clock-bench.sh`. O modo por serial mede apenas o dispositivo selecionado. O harness ART usa o ART original em um diretório temporário. `host/arm64-bench-android.sh --serial SERIAL` e `host/futex-android.sh --serial SERIAL` executam os controles nativos. `host/art-apex-user-probe.sh --serial SERIAL` é uma prova separada de carregamento em espaço de usuário. [Procedimento e recorte do S21](../../docs/engineering/referencia-fisica-s21.md)

`python3 tests/differential/host/art-runner-diagnostics.py --output target/differential/runner-diagnostics` alterna builds convencionais e diagnósticos em perfis release, usa o snapshot 0004 existente e exige o emulador encerrado. `--case throughput` seleciona as janelas de fase do mesmo DEX. Os controles nativos ficam em `cargo test --release --features runner-diagnostics --lib subsystems::linux::diagnostics::tests -- --ignored --nocapture --test-threads=1`. [Método e resultados](../../docs/engineering/fronteira-mediacao-art.md)

`python3 tests/differential/upstream-provenance.py` confere os pacotes da referência, os avisos empacotados e os `.crate` no cache local do Cargo. Os avisos ficam em `target/differential/provenance`. [AET-063](../../tasks/063-proveniencia-upstream.md)

`tests/differential/host/arm64-bench.sh` compara o mesmo código ARM64 carregado como ELF Android e Mach-O no mesmo Mac. O benchmark roda sem dispositivo Android e grava o relatório em `target/bench/arm64/resultado.json`. [AET-042](../../tasks/042-bench-arm64.md)

`python3 tests/differential/host/runner_profile.py` executa o Native Probe e a fixture de trap em cópias ad hoc da CLI. Compara App Sandbox e Hardened Runtime no host sem usar a referência Android. [AET-037](../../tasks/037-perfil-runner-macos.md)

`python3 tests/differential/host/code_publication.py` publica a página RX do Native Probe por cópia anônima, `MAP_JIT`, alias, memória compartilhada e Mach-O assinado, em nove perfis temporários de assinatura e App Sandbox. Compara os 162 resultados com `host/code_publication.tsv`, repete o Native Probe e o bootstrap Bionic em cópias assinadas da CLI e do driver e mede publicação, primeira execução e footprint. `--observe` imprime a matriz sem comparar. [AET-092](../../tasks/092-publicacao-codigo-hardened-runtime.md)

`python3 tests/differential/host/jit_publication.py` compara o carregador por cópia `RW` → `RX` com a publicação experimental por `MAP_JIT` (recurso `jit-publication`, desligado por padrão). Em duas partes separadas: os contratos funcionais rodam as fixtures ELF e o bootstrap Bionic completo nas duas variantes e vários perfis de assinatura, e só eles definem o status de saída; a investigação de segurança executa os experimentos de janela de escrita por thread de `host/jit_window.c`, repete cada um, classifica como estável ou inconclusivo e nunca afeta o status. O observador LLDB confere a marca `MAP_JIT` por `vmmap`, fora do processo. A validação de segurança é inconclusiva e o recurso não é promovido. [AET-093](../../tasks/093-publicacao-jit-experimental.md)

`python3 tests/differential/host/publication_benchmark.py` compara o caminho real `Reservation::new/load/release`, uma fixture Bionic/Linux e uma seção Mach-O estática assinada em Android 15/16 KiB e macOS ARM64. Mede sete tamanhos entre 16 KiB e 64 MiB, 31 rodadas, lotes e chamadas por página até 256 KiB, checksums, execução sustentada, 1/2/4/8 threads, CPU e memória onde disponível. O JIT do ART não é ativado; Android no AVD/HVF não equivale a bare-metal. O resultado versionado inclui amostras brutas e resumos em `resultados/aet-103-publication.json` e `.tsv`. A reprodução exige o AVD e toolchains fixados e worktree limpa. [AET-103](../../tasks/103-publicacao-codigo-arm64.md)

## Classificações

| Classificação | Significado |
| --- | --- |
| `equivalente` | Mesmo resultado nos dois ambientes e evidências exigidas pelo contrato do caso. Para bibliotecas, inclui regiões, proteções relativas à base e liberação. Para entrada de processo, aplicam-se as condições abaixo. |
| `conhecida` | Resultados diferentes que coincidem exatamente com uma diferença registrada, com referência ao risco ou à decisão que a explica. |
| `divergente` | Qualquer outra diferença. Fica registrada até ser corrigida ou explicada. |
| `nao-executado` | O caso não rodou: dispositivo ausente, ambiente diferente do lock, SHA-256 diferente ou caminho ainda inexistente. Nunca conta como aprovado. |

O classificador exige a etapa e a causa observadas nas rejeições comparáveis. A divergência de `elf_4k` fica visível no relatório. A classificação `evidencia-insuficiente` identifica observações obrigatórias ausentes. O modo padrão confere a baseline e as políticas de segurança. Use `tests/differential/run.sh --strict` para exigir equivalência em todos os casos selecionados.

Nos casos `process`, o resultado funcional do Mac é comparado ao status de saída da mesma fixture após `execve` e `waitpid` no Android. O comparador exige o hash do intérprete, verificação de W^X nas três reservas do Mac e confirmação de liberação. A rejeição por intérprete ausente exige o caminho no Mac e ENOENT no Android, com o PIE já conferido. A observação sob LLDB é separada do indicador diferencial. [Execução do PIE](../../tasks/011-entrada-processo-elf.md) · [Bootstrap Bionic](../../tasks/012-bionic-e-linker.md)

O JSON v3 inclui resultados, regiões, identidade dos artefatos, liberação e os cinco indicadores diferenciais. O manifesto fixa as colunas de oráculo Android, escopo suportado e segurança antes de rodar. Para medir separadamente os testes convencionais, execute `python3 tests/differential/correctness.py`. O resultado em `target/differential/correctness.json` registra aprovados, executados e planejados a partir do inventário Cargo. [Escopo e histórico](../../docs/engineering/consolidacao-pre-aet-008.md)

## Estrutura

| Arquivo | Papel |
| --- | --- |
| [reference.sh](reference.sh) | Cria, inicia, reaproveita, confere e encerra o Android de referência |
| [reference.lock](reference.lock) | Imagem, hashes, fingerprint e tamanho de página esperados |
| [runner/aether_ref.c](runner/aether_ref.c) | Runner Android: `dlopen` num processo filho, proteções por `/proc/self/maps`, retorno, falta com `si_code`, `dlclose` e liberação, no formato da CLI do Aether |
| [cases.tsv](cases.tsv) | Casos, transformações aplicadas a cópias, classificação esperada e diferenças conhecidas |
| [main.rs](main.rs) | Driver: envia o mesmo arquivo aos dois lados, confere o SHA-256, executa, classifica e grava o JSON |
| [resultados/](resultados/) | Resultados registrados como evidência das tarefas |

## Artefatos compartilhados

Fixtures e harnesses criam snapshots, cópias e checkouts pela infraestrutura comum em [tests/support/artifacts.py](../support/artifacts.py), carregada com `runpy`.
- Cada sessão recebe um clone APFS da base: inode próprio, `st_nlink` 1 e escrita isolada por copy-on-write.
- Sem clonagem nativa, a operação vira cópia física com os mesmos bytes e metadados, e o fallback é avisado.
- Os objetos imutáveis ficam em `target/store`, nomeados pelo SHA-256.

Para disponibilizar um checkout AOSP verificado a partir do armazém:

```sh
python3 tests/support/artifacts.py checkout --branch android-15.0.0_r1 \
  --url https://android.googlesource.com/platform/system/core --rev "$revisao" \
  target/differential/aet-029/upstream/system-core
```

Os comandos `measure`, `dedup` e `compress` medem e compactam o armazenamento sem mudar caminhos nem bytes. [Auditoria e execução](../../docs/research/armazenamento/README.md)

## Reproduzir o ambiente em outra máquina

Requer um Mac com Apple Silicon e o Android SDK com `cmdline-tools`, `platform-tools` e `emulator`. A referência foi registrada com o emulador 36.1.9 e o `adb` 36.0.0.

```sh
sdkmanager --install "system-images;android-35;google_apis_ps16k;arm64-v8a" emulator platform-tools
tests/differential/reference.sh create
tests/differential/reference.sh start
tests/differential/reference.sh check --hashes
```

O `check --hashes` confere a revisão da imagem e o SHA-256 do kernel, do ramdisk e das imagens de sistema e de vendor contra o [reference.lock](reference.lock), além de ABI, versão, API, fingerprint e tamanho de página do dispositivo em execução. O AVD usa 2 GiB de RAM, partição de dados de 2 GiB e boot frio, sem snapshots. São necessários cerca de 4 GiB para a imagem e mais 4 GiB livres para iniciar o emulador.

## Importações entre bibliotecas

A coluna opcional 13 do manifesto identifica o provedor irmão ou pede sua ausência. Cada caso de importação tem um diretório próprio nos dois ambientes. O driver confere o SHA-256 do provedor no dispositivo e no buffer lido pelo Aether. No Android, o runner confirma por `dladdr` e `dl_iterate_phdr` que a definição carregada pertence ao arquivo esperado. O JSON v3 guarda o hash, as regiões e a liberação do provedor separadamente. No caso de símbolo ausente, o Aether também precisa confirmar o rollback das duas reservas. [Fixture](../fixtures/elf-import/README.md)

## Prova de ABI

`tests/differential/run.sh abi_` seleciona os casos da assinatura mista. No Mac, o próprio executável diferencial inicia um filho de teste que usa o runner e o loader do Aether. O Android usa o runner de referência compilado pelo NDK. Os modos públicos `call` e `probe` continuam cobertos pelos casos anteriores. A coluna 14 opcional de `cases.tsv` fixa o argumento de 64 bits para o callback. O comparador exige exatamente uma observação com o argumento previsto e o retorno `2 × argumento + 3` módulo 2⁶⁴. Para os casos sem callback previsto, qualquer observação de callback diverge. [Fixture e reprodução](../fixtures/elf-abi/README.md)

`tests/differential/run.sh lifecycle_` seleciona os casos de inicializadores e finalizadores (AET-068). O modo `lifecycle` chama `int64_t f(int64_t (*)(int64_t))` com um callback do host. No Mac, ele roda no filho de teste; no Android, no runner de referência. Os finalizadores do convidado chamam o callback durante a liberação ou o `dlclose`, e cada chamada gera uma linha `ciclo: finalizador N`. O comparador exige a mesma sequência nos dois lados e recusa uma rejeição que relate inicializadores. [Fixture](../fixtures/elf-lifecycle/build.sh)

`tests/differential/run.sh memory_` seleciona os roteiros de memória Linux (AET-015). O caso `resource_entropy_device` prepara a comparação de fstat/fstatat/readlink e leitura urandom/null, com um roteiro novo e `entropy.txt` histórico preservado. Leitura local `cargo test --locked --features keystore,runner-diagnostics --test differential -- linux-memory tests/fixtures/linux-memory/entropy_device.txt`; referência Android ainda pendente. O modo `linux-memory` lê um roteiro de syscalls, executado por syscalls cruas no runner Android e por `aether::linux::syscall` no filho de teste do Mac. Os dois lados executam todos os passos antes de imprimir e não imprimem endereços. O comparador exige as mesmas linhas `memoria:` nos dois lados, com retorno, `errno`, proteção efetiva e conteúdo. Uma diferença registrada só pode estar na última syscall do roteiro. [Roteiros](../fixtures/linux-memory/README.md)

## Resolução DEX, JNI e Activity Probe

Com o snapshot da APEX 0004 preparado e a referência de 16 KiB ativa, execute `python3 tests/differential/managed-probes.py resolution --logs target/differential/resolution-check` e `python3 tests/differential/managed-probes.py jni --logs target/differential/jni-check`. Use diretórios novos para preservar as execuções anteriores. O teste JNI coleta `statfs` real da referência pelo runner auxiliar e compara a carga pelo namespace do class loader, resultado, exceções e status nos dois ambientes. [Resultados](../../tasks/evidencias/023-025-managed.tsv)

`tests/differential/activity-probe.sh` compila o Activity Probe, verifica seu hash, assina com uma chave descartável e compara o log da Activity com o oráculo. Esta prova executa apenas no Android de referência. [AET-027](../../tasks/027-fixture-activity.md)

Para inventariar as chamadas do Activity Probe no Android de 16 KiB, use `tests/differential/activity-probe.sh --trace target/differential/aet-028/check` com um diretório de saída novo. O analisador liga o PID da fixture aos IDs de transação Binder, às threads receptoras e aos marcadores AIDL, preservando o trace original e contabilizando as requisições sem método associado.

`python3 -B tests/differential/managed-probes.py hidden-api --logs <pasta nova>` compara o acesso de um DEX de aplicação às listas de API oculta, com a política e o target SDK em cinco combinações. O caso `target-36` tem divergência conhecida e declarada no Aether. [AET-170](../../tasks/evidencias/170/api-oculta.md)

Para repetir o Binder Probe, use `python3 tests/differential/managed-probes.py binder --trace-android --trace-aether --host-timeout 8 --logs target/differential/managed-probes/binder-check`. `--trace-android` usa o `strace` da imagem de referência. O harness usa o namespace da fixture para expor o SONAME público confirmado no Android e conserva os logs se um processo atingir o timeout.

Depois de preparar os artefatos na referência, `--host-only` permite repetir a prova com o emulador encerrado. Use `--trace-aether` e outro diretório de saída. O harness confere os hashes do DEX e do ELF já preparados. Durante a espera, amostre o PID indicado pelo `nativeloader` com `/usr/bin/sample PID 1 10 -file worker.sample.txt`. Correlacione os PCs da amostra com os mapeamentos `mmap RX` do mesmo trace, o deslocamento no arquivo e o `p_vaddr` do segmento executável obtido com `llvm-readelf -lW`. [Diagnóstico](../../tasks/029-binder-transacao.md#localização-do-timeout)

Com a referência ainda ativa, use `python3 tests/differential/art-assets.py --project-properties target/differential/aet-029/properties-copy` para capturar bytes e posse das áreas de leitura numa cópia separada da APEX 0004. Execute `python3 tests/differential/managed-probes.py properties --android-snapshot target/differential/aet-029/properties-copy --logs target/differential/aet-029/properties-check` para comparar a leitura pelo callback do Bionic. O mesmo `--android-snapshot` também pode ser usado na repetição do Binder. A captura preserva o snapshot original e não inclui o contexto de prontidão do Service Manager.

Para a prova de publicação, prepare `debug.aether.publication=before` no emulador de referência antes da captura e execute o Properties Probe com `--publication`. O harness usa `adb shell setprop` só no caso Android e limpa a chave temporária ao final. No Aether, cria uma cópia privada dos recursos no diretório de evidências, usa o publicador host e exige o despertar da espera da propriedade e da espera global. Para repetições com o emulador desligado, use a mesma base com `--host-only --publication` e um diretório novo de evidências.

```sh
serial=$(tests/differential/reference.sh serial)
"$HOME/Library/Android/sdk/platform-tools/adb" -s "$serial" shell setprop debug.aether.publication before
python3 tests/differential/art-assets.py --project-properties target/differential/aet-029/publication-base
python3 tests/differential/managed-probes.py properties --publication \
  --android-snapshot target/differential/aet-029/publication-base \
  --logs target/differential/aet-029/publication-check
```

Execute `tests/fixtures/binder-uapi/build.sh --surface` e `python3 tests/differential/binder-domain.py --surface-compositor <áreas-de-propriedades> --logs <diretório>` para provar o compositor Binder privado. O mesmo ELF aceita `surface-connection` no Android de referência. No Aether a prova verifica também a atualização real após revogação, o encerramento do listener e a recusa de uma conexão para o papel shell. [AET-030](../../tasks/030-inicializacao-sessao.md#compositor-binder-headless)

O controle do compositor abre dois receptores de VSync, mede o tempo até o pulso, confere a fase e a ordem, cancela um terceiro receptor e verifica o encerramento dos canais ativos por revogação. Para comparar com a referência, execute `sh tests/fixtures/system-server/build-vsync-reference.sh` com os cabeçalhos AOSP da prova do InputManager já preparados. Rode o ELF `target/differential/aet-030-input-upstream/vsync-reference` no AVD de referência. Esse ELF chama o `DisplayEventReceiver` de `libgui` nas duas fontes originais. Os dois ensaios informam latência e CPU da thread que observa os 200 ms sem pedidos. [AET-030](../../tasks/030-inicializacao-sessao.md#vsync-lógico-sob-demanda)

### Par Unix por pacote

`python3 tests/differential/socketpair.py --logs target/differential/socketpair-run` compila a mesma sonda ELF com o NDK r28c, confere seu hash no AVD e executa a sonda nos dois ambientes. Prepare os insumos ART e Bionic da [prova M03](#jni-nativo-do-systemserver) e use um diretório novo de logs. A sonda grava stdout, stderr e código de saída para cada lado e exige o mesmo oráculo. O Aether também precisa negar a transferência do descritor de saída do processo.

Execute `python3 tests/differential/unix-stream.py --logs target/differential/aet-029/unix-check` para comparar o contrato de dados e espera cancelável de um socket Unix de stream com o mesmo ELF de 16 KiB. A prova host usa um servidor nativo e concede um descritor conectado ao worker. Outra thread fecha a ponta de escrita do pipe e o leitor recebe `POLLHUP` numa espera sem prazo. O mesmo ELF confere o estado de um socket desconectado após `shutdown`, os erros de descritor e direção, e o fechamento de escrita de um stream conectado com resposta ainda legível. `--host-only` repete esse cenário com o emulador encerrado. [Resultados](../../tasks/029-binder-transacao.md#espera-cancelável-do-transporte)

Para testar Hello, Counter, Input e Layout, use `python3 tests/differential/visual-probes.py --output target/differential/visual-probes/reference-check`. O harness gera e assina os APKs de teste, guarda imagens e hierarquias da UI e remove os pacotes que instalou. A troca entre tarefas do mesmo Counter na referência Android fornece o oráculo de estado. O isolamento entre workers e janelas no Aether tem uma prova separada no M06. [Evidências](../../tasks/evidencias/069-visual.tsv)

### Bootstrap Binder RPC

Prepare o snapshot de bibliotecas do Android de referência usado pela APEX 0004 e o arquivo `libbase-pin.tar.gz` da receita de ART existente. A prova reutiliza a APEX e não recompila o ART. Em `target/differential/aet-029/upstream`, disponibilize os checkouts AOSP da tag `android-15.0.0_r1` dos projetos `platform/frameworks/native`, `platform/system/core` e `platform/system/logging` nos diretórios `frameworks-native`, `system-core` e `system-logging`, respectivamente. O script confere as revisões e os hashes das bibliotecas de link, compila o ELF com o NDK r28c e imprime seu SHA-256.

```sh
sh tests/fixtures/binder-rpc/build.sh
tests/differential/reference.sh start
tests/differential/reference.sh check
python3 tests/differential/binder-rpc.py --side android --logs target/differential/aet-029/rpc-android
tests/differential/reference.sh stop
python3 tests/differential/binder-rpc.py --side aether --logs target/differential/aet-029/rpc-host
```

Os dois lados conferem a descoberta da raiz, o ping, a resposta da transação, o callback reentrante e a recusa de escrever um handle de uma sessão na outra. Após a chamada one-way e o encerramento remoto, o cliente exige que o `DeathRecipient` upstream seja notificado e que `pingBinder` devolva `DEAD_OBJECT`. A prova host também exige a recusa do PID não admitido no listener. Ambos preservam stdout e stderr brutos de cliente e servidor no diretório de logs. Use um diretório novo a cada execução. [Resultados e limites](../../tasks/029-binder-transacao.md#bootstrap-binder-rpc-entre-dois-workers)

### Bootstrap da UAPI Binder

Com o NDK r28c e o snapshot Bionic do Android de referência já preparados, compile o ELF da prova. O harness usa o mesmo SHA-256 nas duas plataformas, preserva stdout e stderr em diretórios próprios e inclui o controle sem admissão no Aether. O teste não depende da recompilação do ART nem altera o gerenciador de contexto da referência. A prova verifica também consumo parcial, retomada e falha de ponteiro no fluxo de comandos do looper.

```sh
sh tests/fixtures/binder-uapi/build.sh
tests/differential/reference.sh start
tests/differential/reference.sh check
python3 tests/differential/binder-uapi.py --side android --logs target/differential/aet-029/uapi-android
tests/differential/reference.sh stop
python3 tests/differential/binder-uapi.py --side aether --logs target/differential/aet-029/uapi-aether
```

[Resultados e limites](../../tasks/029-binder-transacao.md#bootstrap-da-uapi-binder)

### ProcessState e política Binder

Prepare os checkouts do AOSP descritos no [bootstrap RPC](#bootstrap-binder-rpc). Compile também a prova que exercita a inicialização do `ProcessState` upstream contra a área de recepção experimental. Repita o harness de UAPI com `--process-state` nas duas plataformas e diretórios de logs novos.

```sh
sh tests/fixtures/binder-rpc/build.sh process-state
```

Para a prova de política offline, com o emulador de referência ativo e conferido, capture os dois arquivos nos caminhos abaixo. Use um checkout de `platform/external/selinux` na tag `android-15.0.0_r1`, em `target/differential/aet-029/uapi/source/selinux`. O script confere o pin do código e os hashes dos dois arquivos.

```sh
mkdir -p target/differential/aet-029/uapi/source/policy
serial=$(tests/differential/reference.sh serial)
adb -s "$serial" pull /vendor/etc/selinux/precompiled_sepolicy target/differential/aet-029/uapi/source/policy/
adb -s "$serial" pull /system/etc/selinux/plat_service_contexts target/differential/aet-029/uapi/source/policy/
adb -s "$serial" shell -T 'getenforce; id -Z; service check activity'
tests/differential/reference.sh stop
sh tests/fixtures/binder-uapi/check-policy.sh
python3 tests/differential/binder-policy.py
```

O segundo comando executa o avaliador em dois processos, cada um com seu par de sockets privado. Confere permissão, recusa, entrada inválida, encerramento isolado após quadro acima do limite e limpeza ao fechar o canal.


### Diagnóstico do Service Manager original

Use a imagem Linux Android de 16 KiB conferida por `reference.lock`, o snapshot de bibliotecas existente e um `debugfs` local. O script extrai o binário, o interpretador de bootstrap e dois SONAMEs da imagem local em leitura somente. O diagnóstico roda em um worker separado e preserva o status de saída original. A fase atual encerra na inicialização de SELinux, antes de registrar o gerenciador de contexto ou publicar prontidão.

```sh
sh tests/differential/extract-service-manager.sh
python3 tests/differential/binder-uapi.py --side aether --service-manager --logs target/differential/aet-029/manager-startup
```

### Service Manager com política ativa

Prepare a extração acima, o avaliador pinado e o snapshot de bibliotecas existente. Com a referência ligada e o auxiliar `aether-ref` da suíte diferencial instalado, capture os arquivos da projeção e depois desligue a referência.

```sh
sh tests/differential/capture-binder-selinux.sh
tests/differential/reference.sh stop
sh tests/fixtures/binder-uapi/check-policy.sh
python3 tests/differential/binder-policy.py
python3 tests/differential/binder-policy.py --service-manager --observe-loop target/differential/aet-029/manager-loop
```

A primeira prova passa por `BINDER_SET_CONTEXT_MGR_EXT` com a política ativa, permissões diferentes e revogação. A segunda acompanha o binário original até o primeiro evento do temporizador e preserva os logs brutos no diretório escolhido. O controle exige que o endpoint de propriedades continue ausente. A variante `--events` de `binder-uapi.py` compara os descritores do Looper, e `--context-busy` confere no Android a recusa de registrar outro gerenciador de contexto.

### Contexto Binder compartilhado

Prepare o Service Manager, a projeção SELinux e o avaliador conforme a seção anterior. A prova abre dois domínios concorrentes, com três workers em cada um, e verifica ocupação, revogação por fechamento ou morte abrupta e reaquisição. O emulador pode permanecer desligado.

```sh
sh tests/fixtures/binder-uapi/build.sh
python3 tests/differential/binder-domain.py --logs target/differential/aet-029/shared-context
```

### Transações e referências Binder

Com os pré-requisitos do contexto compartilhado, use um diretório de logs novo para cada execução. Os controles do Aether usam somente workers locais. O controle do Android usa o mesmo ELF no dispositivo de referência de 16 KiB.

```sh
python3 tests/differential/binder-domain.py --manager-lookup --logs target/differential/aet-029/manager-lookup
python3 tests/differential/binder-domain.py --transfer --logs target/differential/aet-029/three-workers
python3 tests/differential/binder-domain.py --parcels --logs target/differential/aet-029/parcel-and-death
python3 tests/differential/binder-domain.py --oneway --logs target/differential/aet-029/oneway
python3 tests/differential/binder-domain.py --callback --logs target/differential/aet-029/callback
python3 tests/differential/binder-domain.py --registered-service --logs target/differential/aet-029/registered-service
python3 tests/differential/binder-domain.py --files --logs target/differential/aet-029/descriptors
python3 tests/differential/binder-uapi.py --side android --manager-lookup --logs target/differential/aet-029/lookup-reference
```

### Prontidão e Binder Probe gerenciado

Prepare a projeção de propriedades Android descrita em [AET-029](../../tasks/029-binder-transacao.md#projeção-das-propriedades-android). O harness usa `target/differential/aet-029/property-snapshot` como base somente leitura. Colete, em arquivos separados, as áreas `/dev/__properties__/u:object_r:servicemanager_prop:s0` e `/dev/__properties__/u:object_r:property_service_version_prop:s0` do emulador de referência. Nomeie os arquivos `servicemanager_prop` e `property_service_version_prop`. O harness confere seus hashes e cria duas áreas mutáveis privadas por execução.

```sh
sh tests/fixtures/binder-uapi/build.sh
python3 tests/differential/managed-probes.py binder --android-only --trace-android --logs target/differential/binder-reference
python3 tests/differential/binder-domain.py --readiness "$AETHER_PROPERTY_AREAS" --logs target/differential/aet-029/readiness
python3 tests/differential/binder-domain.py --managed "$AETHER_PROPERTY_AREAS" --logs target/differential/aet-029/absent-provider
python3 tests/differential/binder-domain.py --managed-with-provider "$AETHER_PROPERTY_AREAS" --logs target/differential/aet-029/managed-provider
```

O oráculo positivo coincide com o Android. O provedor local usa a implementação de ping do Binder upstream, em um processo separado e admitido pela política. O controle negativo executa o mesmo cliente sem registrar o provedor. O emulador pode ficar desligado durante a execução dos domínios Aether.

### Supervisão da sessão Binder

Com os mesmos pré-requisitos da prova de prontidão, execute os controles de sucesso, falha parcial de admissão e prazo excedido.

```sh
python3 tests/differential/binder-domain.py --session-lifecycle "$AETHER_PROPERTY_AREAS" --logs target/differential/aet-030-session
```

Os três controles preservam separadamente as áreas da sessão, stdout e stderr de cada processo. A fixture executada no caminho de sucesso é o Binder Probe gerenciado.

A geometria de um parcel observada em `bindApplication` pode ser reproduzida com `python3 tests/differential/binder-domain.py --wide-parcel --logs target/differential/aet-030-wide-parcel`. A prova usa objetos Binder planos próprios e uma tabela sobreposta de controle.

### Bootstrap do framework Android

Com a referência de 16 KiB ligada, colete os insumos para um diretório novo e depois encerre o emulador. O runner projeta os artefatos com SHA-256 fixado e executa o `app_process64` original com `-Xint`. O trace local documenta o primeiro erro de ligação.

```sh
sh tests/differential/activity-runtime-assets.sh target/differential/activity-runtime-assets
tests/differential/reference.sh stop
driver=$(python3 -c 'import runpy; print(runpy.run_path("tests/differential/art-high-heap-bench.py")["driver"]())')
"$driver" linux-launch activity-bootstrap target/differential/activity-runtime-assets
```

O APK e o oráculo de callbacks permanecem na suíte da Activity. O comando acima mede a inicialização do framework que precede esses callbacks.

### Registro seletivo do framework

O Framework Probe inicializa no ART interpretado e compara a resolução das classes e a criação da fila do Looper. A prova usa as bibliotecas já admitidas da APEX 0004 e o `framework.jar` coletado pelo script de bootstrap. O módulo registra somente `MessageQueue` upstream.

```sh
sh tests/fixtures/framework-probe/build.sh
sh tests/fixtures/framework-probe/build-queue.sh
python3 tests/differential/framework-probe.py --side android --queue --assets "$AETHER_FRAMEWORK_ASSETS" --logs target/differential/framework-reference
tests/differential/reference.sh stop
python3 tests/differential/framework-probe.py --side aether --queue --assets "$AETHER_FRAMEWORK_ASSETS" --logs target/differential/framework-aether
```

A variante sem `--queue` valida apenas a resolução das classes. O APK original permanece no oráculo da Activity.

Os dex do Framework Probe e do caso R8 são compilados pelo [java-toolchain.sh](../fixtures/java-toolchain.sh). O script localiza o JDK 25 por `java_home`, independente do `PATH`, recusa outra versão principal e usa o d8 do build-tools 36.1.0. Os digests fixados `bfc41261…` e `73307f58…` foram reproduzidos assim com o JBR 21 à frente no `PATH`. O fonte anterior também voltou ao `53c7213f…`. O javac 21 do JBR gera outros bytes.

Para o contrato de recursos, compile o Activity Probe da AET-027 e execute `sh tests/fixtures/framework-probe/build-queue.sh assets "$AETHER_FRAMEWORK_ASSETS"`. Em seguida, use `--resources` no harness dos dois lados. A prova confere o APK original sem assinar, decodifica duas strings do pool pelo JNI de `ApkAssets` e exige `IOException` para um caminho ausente. O modo diagnóstico `dex-high-heap framework "$AETHER_FRAMEWORK_ASSETS" assets-original` reproduz o bloqueio da cadeia de dependências original no Aether.

O mesmo caso confirma que o `PathClassLoader` do APK resolve as classes da Activity e da Application. A prova exige que o classloader de boot não consiga resolver a classe da fixture.

Compile também `sh tests/fixtures/framework-probe/build-queue.sh binder "$AETHER_FRAMEWORK_ASSETS"` para executar `--binder` ou `--dispatch` no harness. O primeiro valida o round-trip de um objeto Binder local por `Parcel` e a restauração da identidade. O segundo carrega também o JNI da fila e valida o despacho imediato e agendado no Looper original. Ambos os casos reutilizam a APEX 0004. Use um diretório novo de logs para cada execução.

Após compilar o módulo Binder, execute `sh tests/fixtures/framework-probe/build-queue.sh asset-manager "$AETHER_FRAMEWORK_ASSETS"`. Use `--manifest` nos dois ambientes para conferir a leitura do manifesto AXML original pelo JNI de `XmlBlock`. Para validar `Resources`, use `--asset-manager` no Android e `--asset-manager-hosted` no Aether. O segundo requer o build hospedado descrito abaixo. O controle com `--asset-manager` no Aether preserva o módulo Conscrypt original e reproduz a falha do autoteste. [Evidência e escopo](../../tasks/031-activity-headless.md#recursos-e-propriedades-do-perfil)

### Variantes R8 do system server

Este caso verifica a divergência aceita no [ADR 026](../../docs/decisions/decisoes.md#adr-026--divergência-conhecida-do-r8-do-system-server). O dex próprio carrega as duas variantes de `service-permission` e `service-sdksandbox`: o jar que o build entregou aos APEX e a saída do R8 r1 no contexto de bibliotecas upstream. Cada módulo usa um class loader com o dex do módulo e, depois, os servidores próprios, como as implementações do próprio módulo. Declarações usadas só na compilação resolvem os `Stub` reais em tempo de execução. O `build.sh` confere os hashes das exportações do Colab, empacota só as classes próprias e verifica no dex as formas `invoke-interface` e `invoke-virtual` de `equals`.

```sh
sh tests/fixtures/framework-probe/build.sh
sh tests/fixtures/r8-divergence-probe/build.sh target/differential/aet-030-r8-libraries/colab
python3 tests/differential/framework-probe.py --side android --r8-divergence --capture-oracle --assets "$AETHER_FRAMEWORK_ASSETS" --logs DIRETORIO_NOVO
python3 tests/differential/framework-probe.py --side aether --r8-divergence --assets "$AETHER_FRAMEWORK_ASSETS" --logs DIRETORIO_NOVO
```

O modo usa os módulos Binder e `asset-manager` do Framework Probe, que registram também o JNI de `Trace`. Para os 8 `Stub` alterados, a prova:
- percorre `transact` e o corpo `execTransactInternal` da entrada nativa com `INTERFACE_TRANSACTION`, token errado e código desconhecido;
- executa `complete` de `IAndroidFuture`;
- registra `getTransactionName`, `getTransactionTraceName` e `BinderTransactionNameResolver` em códigos dentro e fora da faixa, e compara cada valor com a regra do `Binder.java` r1;
- lê o tag AIDL antes e depois.

O despacho e os resultados de `equals` de `Broadcast`, `DeduplicationInfo` e `SubDirectories` devem coincidir entre as variantes. Esses resultados cobrem dez implementações de lista e de conjunto e coleções que contam as chamadas da sobrescrita. Em código próprio, `invoke-interface List/Set.equals` e `invoke-virtual Object.equals` devem produzir o mesmo resultado, a mesma exceção e o mesmo número de chamadas.

O Android grava a transcrição `r8:` em `r8-divergence.expected` com `--capture-oracle`. O lado Aether exige igualdade byte a byte com esse oráculo, e sem o arquivo o harness recusa a execução. Os nomes de trace emitidos com o tag AIDL ativo ficam fora do caso: o tag está desligado nos dois ambientes e não é alterado. [Evidência](../../tasks/030-inicializacao-sessao.md#divergência-conhecida-do-r8)

### Conscrypt e integridade do BoringSSL

Monte um diretório de trabalho com `boringssl` no commit AOSP `23a87e389eb925678c6766f7d0fcd189c2f9303c`, `boringssl-upstream` no commit `4d50a595b49a2e7b7017060a4d402c4ee9fe28a2` e o Go 1.26.4 para Darwin ARM64 em `go/bin/go`. O SHA-256 do arquivo oficial do Go é `b62ad2b6d7d2464f12a5bcad7ff47f19d08325773b5efd21610e445a05a9bf53`. O build foi verificado com CMake 4.4.2 e NDK r28c. [AOSP](https://android.googlesource.com/platform/external/boringssl/+/23a87e389eb925678c6766f7d0fcd189c2f9303c) · [BoringSSL](https://boringssl.googlesource.com/boringssl/+/4d50a595b49a2e7b7017060a4d402c4ee9fe28a2) · [Go](https://go.dev/dl/)

```sh
sh tests/fixtures/framework-probe/build-fips.sh "$AETHER_FIPS_WORK"
cp "$AETHER_FIPS_WORK/hosted-libcrypto.so" "$AETHER_FRAMEWORK_ASSETS/"
sh tests/fixtures/framework-probe/build.sh
sh tests/differential/framework-fips.sh "$AETHER_FIPS_WORK" target/differential/fips-native-reference
python3 tests/differential/framework-probe.py --side android --crypto --assets "$AETHER_FRAMEWORK_ASSETS" --logs target/differential/conscrypt-android
python3 tests/differential/framework-probe.py --side aether --crypto --assets "$AETHER_FRAMEWORK_ASSETS" --logs target/differential/conscrypt-aether
```

O teste nativo usa a referência Android ativa e remove os arquivos temporários do convidado. Ele executa os módulos original e reconstruído e exige que o autoteste aborte para uma cópia alterada pela ferramenta upstream. O teste Java usa o Conscrypt original no Android e o módulo reconstruído no Aether. O modo `--asset-manager-hosted` permite repetir no Aether o diagnóstico de `Resources` com a variante reconstruída.

### Entrada do ActivityThread

Compile `sh tests/fixtures/framework-probe/build-queue.sh process` para obter o launcher adaptado do ART e o JNI de nome de processo. Execute `--process-name` no harness dos dois ambientes. O controle compara o nome da tarefa em `/proc/self/stat` depois de chamar `android.os.Process.setArgV0`.

Para observar o `ActivityThread.main` com Service Manager e política ativos, prepare também os JARs capturados por `activity-runtime-assets.sh`, o build hospedado do Conscrypt e as áreas privadas descritas em [supervisão da sessão Binder](#supervisão-da-sessão-binder). O controle exige a resposta de ausência do Service Manager original e a revogação da prontidão ao final.

```sh
python3 tests/differential/binder-domain.py --activity-thread-no-service "$AETHER_PROPERTY_AREAS" \
  --framework-assets "$AETHER_FRAMEWORK_ASSETS" --logs target/differential/activity-thread-no-service
```

### Bootstrap dos serviços Android

Execute `--server-classes` no Framework Probe nos dois ambientes. O controle usa o `services.jar` original, coletado pelo script de bootstrap, e resolve as classes dos serviços em um classloader próprio.

O modo abaixo preserva o controle histórico que entra no `SystemServer.main` com apenas o endpoint de prontidão. O controle mostra a falta do Property Service geral na primeira escrita de `sys.system_server.start_count`. A variante com escrita autorizada está na seção seguinte.

```sh
python3 tests/differential/binder-domain.py --system-server-bootstrap "$AETHER_PROPERTY_AREAS" \
  --framework-assets "$AETHER_FRAMEWORK_ASSETS" --logs target/differential/system-server-bootstrap
```


### Property Service por sessão

A fixture usa Bionic sem modificações. O mesmo ELF exige três códigos do serviço e conferência de seriais entre dois processos Android. Use uma série nova para cada diretório de logs. Ligue a imagem fixada de 16 KiB para a referência e encerre-a antes dos controles locais.

```sh
sh tests/fixtures/session-properties/build.sh
sh tests/differential/reference.sh start
python3 tests/differential/binder-domain.py --reference-properties \
  --logs target/differential/session-properties-android
sh tests/differential/reference.sh stop

python3 tests/differential/binder-domain.py --system-server-bootstrap "$AETHER_PROPERTY_AREAS" \
  --framework-assets "$AETHER_FRAMEWORK_ASSETS" --property-service \
  --logs target/differential/session-properties-aether
```

`activity-runtime-assets.sh` também captura o JNI original de StatsD para esta variante. Ela valida as três escritas de início do SystemServer e o timeout de uma solicitação parcial. O código de saída do SystemServer é registrado separadamente da prova de propriedades. Acrescente `--property-store` com um diretório de userdata exclusivo da sessão para testar a carga e a escrita persistentes. Para testar reabertura, use o mesmo userdata com um diretório de logs novo. Para testar isolamento concorrente, use diretórios de logs e userdata distintos.

O ELF SHA-256 `f2cd267bea5d48c7a91895e9c251e6ddd00aa72110e61db768e77d51f33f1576` foi compilado com NDK r28c para Android 35. Evidências locais de 7 dez. 2026: `run-20261207-193050.NZ27fHwT` (Android 16 KiB), `run-20261207-193257.1Z0q5NC2` (Aether descartável) e `run-20261207-193701.JDzndZil` (duas sessões Aether simultâneas com userdata próprio). Os logs brutos incluem a saída e o erro de cada processo.

### Espera relativa do SystemServer

`sh tests/fixtures/system-server/build-nanosleep.sh` gera o ELF de 16 KiB. Execute-o no Android de referência por ADB e no driver diferencial com `linux-launch nanosleep`. A saída esperada é `nanosleep: relative wait, preserved remainder, EINVAL, EFAULT`. O ELF compartilha o mesmo SHA-256 nos dois ambientes. A prova verifica espera relativa sem interrupção e validação da ABI, com a entrega de sinais durante a espera e a suspensão da máquina em aberto.

O recorte do SystemServer também projeta somente para leitura a área `fingerprint_prop` capturada por `activity-runtime-assets.sh`. O lock da imagem em `reference.lock` continua aplicável.

O perfil de propriedades com SystemServer usa também o launcher seletivo de prioridade. Execute `sh tests/fixtures/framework-probe/build-queue.sh system-server` para construí-lo. O trace confirma a escrita Linux de prioridade e a leitura do valor aplicado pelo Mach. No Android de referência, `ps -p "$(pidof system_server)" -o PID,TID,NI,NAME` mostra o nice da thread principal.

Para o registro Java original do SystemServer, `activity-runtime-assets.sh` captura os JARs adicionais do classpath fixado. O arquivo `activity-system-server-classpath.lock` conserva a ordem dos JARs. Entradas marcadas com `-` usam as verificações já existentes dos perfis ART, framework e Conscrypt. O primeiro erro esperado após o registro Java é relatado separadamente da prova de propriedades.

### JNI nativo do SystemServer

Execute `sh tests/fixtures/system-server/build-native.sh "$AETHER_FRAMEWORK_ASSETS"` depois de preparar os insumos de framework e ART. O controle da captura original usa `--system-server-native stock` junto a `--property-service`; ele verifica o primeiro erro de dependência nativa. O controle `--system-server-native selective` compila e registra a primeira função realmente chamada e verifica o sucesso de carregamento no namespace de plataforma. O processo convidado registra seu próprio resultado do bootstrap.

`sh tests/fixtures/system-server/build-native.sh "$AETHER_FRAMEWORK_ASSETS" hwui-policy` também gera o ELF `target/differential/aet-030/hwui-policy-probe`. Execute-o por ADB na imagem 16 KiB e no driver diferencial com `linux-launch hwui-memory-policy`. O oráculo é `hwui-policy: persistent retention and reversible process policy`. A opção `--system-server-native hwui-policy` registra o setter real e inclui o JAR `service-art.jar` fixado. O controle histórico `--expect-ui-thread-timeout` exige a falha JNI de `android.ui` anterior ao mediador de escalonamento.

### Perfil verificado do WindowManager

Execute `python3 tests/differential/surface-layers.py "$AETHER_PROPERTY_AREAS" --logs target/differential/surface-layers-run` para comparar a cena lógica com o SurfaceFlinger original. A sonda envia o mesmo ELF aos dois ambientes, consulta o display primário de cada um, exige o mesmo token em duas aquisições e uma resposta nula para um ID ausente. Em seguida consulta o descritor Binder da camada e aplica uma transação com geometria, ordem Z e máscara de visibilidade. No AVD, `dumpsys SurfaceFlinger --frontend` confere a hierarquia, a posição e o filho ocultado pelo pai. A comparação exige também o desaparecimento das duas camadas após o fechamento das referências. No Aether, o controle mantém duas sessões sobrepostas, revoga uma e verifica a destruição independente da outra. Cada sessão executa um cliente shell sem autorização.

Use Python 3.11 com o filtro de extração TAR disponível, NDK r28c e o AVD conferido por `reference.sh check`. O [registro de link](window-manager-link.json) identifica o pacote de insumos por SHA-256. Preserve ou importe esse objeto pelo armazém compartilhado com `tests/support/artifacts.py put ARQUIVO --expect SHA256`. Ele contém as fontes, cabeçalhos, objetos já compilados e bibliotecas usados nesse link. O JNI também pode vir diretamente de uma cópia que passe pelo [hash fixado](window-manager-jni.lock).

```sh
python3 tests/differential/link-window-manager.py target/m05-window-manager/jni.so
python3 tests/differential/compose-window-manager.py target/m05-window-manager/profile \
  --jni target/m05-window-manager/jni.so
```

A receita valida o JNI reproduzido e cada imagem puxada da referência. O driver confere também os hashes dos arquivos ao preparar a projeção. O perfil registra as operações lógicas sobre `SurfaceControl` e usa as duas interfaces Binder do SurfaceFlinger real. As transações de geometria têm confirmação de processamento pelo Binder sem esperar por apresentação de frame. Use os insumos do bootstrap descritos nesta suíte, o [perfil AOSP](../fixtures/aosp-profile/README.md) e as três projeções de APEX de papel. Os diretórios do usuário e de logs precisam ser novos.

```sh
python3 tests/differential/binder-domain.py \
  --system-server-bootstrap "$AETHER_PROPERTY_AREAS" --framework-assets "$AETHER_FRAMEWORK_ASSETS" \
  --property-service --system-server-native package-abi --system-server-no-trace \
  --apex-archive "$AETHER_ART_0004_APEX" \
  --process-cpuset --compiler-properties --display-storage --permission-service \
  --role-apex "$PERMISSION_APEX_TREE" "$EXTSERVICES_APEX_TREE" "$ADSERVICES_APEX_TREE" \
  --aosp-profile "$AETHER_AOSP_PROFILE" --package-storage --system-providers \
  --device-config-service --hint-manager-service --vibrator-manager-service \
  --alarm-service --system-clock-service --user-store target/differential/window-manager-user \
  --window-manager-profile target/m05-window-manager/profile \
  --window-manager-boundary 'D SystemServerTiming: UpdatePackagesIfNeeded' \
  --logs target/differential/window-manager-run
```

O harness exige a conclusão de `StartWindowManagerService`, a entrada em `SetWindowManagerService`, a aplicação efetiva da hierarquia no compositor, a fronteira pedida e os controles de revogação. Para exigir a entrada real na etapa seguinte, use o marcador exato `D SystemServerTiming: StartInputManager`. O código de saída do SystemServer permanece nos logs da sessão, separado do resultado do harness.

Para reutilizar a APEX ART 0004, use `AETHER_ART_0004_APEX=target/store/sha256/d0/d07ebc3194d25ab0a88a5b10d5c595dfc1e36120c1c7808baf3e5e59dce7733d` quando o objeto já estiver no CAS. O driver valida o conteúdo. Use uma nova sessão e execute `python3 tests/differential/watchlist-sync.py target/differential/window-manager-run` depois do encerramento. A prova abre o banco hospedado somente para leitura e compara integridade, versão e definição de tabela com o SQLite do AVD. No Android, `strace` exige a sincronização do journal, a abertura, sincronização e fechamento do diretório pai e a sincronização do banco. O controle da etapa de boot encerra o worker deliberadamente. Para investigar a espera de dexopt use a etapa posterior `D SystemServerTiming: StartLockSettingsService`. Sem a concessão de ativação, a espera pelo artd expira.

### Duas sessões com o mesmo ambiente ART

Use o comando do perfil verificado do WindowManager acima como base. Mantenha os mesmos APKs, APEX e o mesmo `--user-store` nas duas execuções. Use o caminho do APEX 0004 no CAS. As opções abaixo pertencem à prova headless.

1. Execute `python3 tests/differential/prepare-artd-verify.py "$AETHER_AOSP_PROFILE" --apex "$AETHER_ART_0004_APEX"`. O script verifica primeiro os objetos do CAS. Se faltarem os ELF, usa debugfs sobre o payload temporário. Se faltar o par de verificação, requer o AVD conferido em execução e chama o dex2oat64 dele uma vez. A projeção de teste é somente leitura e específica de ExtShared.
2. No comando do WindowManager, acrescente `--persistent-data --artd --artd-verify`. Use `--user-store target/differential/ART-user`, `--logs target/differential/ART-first` e substitua a fronteira por `--window-manager-boundary 'D SystemServerTiming: StartLockSettingsService'`. Comece com um ambiente novo.
3. Repita o mesmo comando com `--reopen-users` e troque somente o diretório de logs por `target/differential/ART-second`. A lista de pacotes, os arquivos protegidos e o volume de installd são verificados em cada sessão. A segunda exige o mesmo arquivo de configurações seguras e zero ativações do artd antes da manutenção.
4. Compare os resultados com `python3 tests/differential/compare-artd-sessions.py target/differential/ART-user target/differential/ART-first target/differential/ART-second`. O comparador exige boots distintos, registros no armazém, lista idêntica, seleção de VDEX no caminho global, filtro verify atendido e decisão de recompilar para speed. Ele relata separadamente as falhas de dexopt dos outros pacotes.

`--artd` concede ativação. `--artd-verify` acrescenta a fixture e a consulta explícita de manutenção após a etapa observada. Omita a segunda opção para observar a demanda espontânea do framework. A primeira geração deve sair com código 0 quando os dois clientes da prova liberarem suas referências. Um terceiro cliente exige reativação. O encerramento da sessão revoga o transporte e recolhe o processo restante. A saída do harness se refere ao contrato medido. Confira também o status do worker e cada resultado de dexopt em `managed.stderr`.

### Descoberta do serviço APEX

Prepare os insumos completos do bootstrap e o ELF com o JNI upstream de Service Manager. Use um diretório novo de logs.

```sh
sh tests/fixtures/framework-probe/build-queue.sh binder-system-server "$AETHER_FRAMEWORK_ASSETS"
python3 tests/differential/binder-domain.py --system-server-bootstrap "$AETHER_PROPERTY_AREAS" \
  --framework-assets "$AETHER_FRAMEWORK_ASSETS" --property-service \
  --system-server-native hwui-policy --system-server-no-trace --expect-apex-service-timeout \
  --logs target/differential/system-server-apex-absent
```

O controle exige a conclusão de `StartWatchdog`, a consulta de `ApexManager` e a espera pelo nome exato `apexservice` no cliente original. Verifica as escritas de início do SystemServer e que o leitor Bionic observa a revogação da prontidão depois do recolhimento. A consulta de pacotes ativos permanece em aberto.

Execute `python3 tests/differential/binder-policy.py --apex-service` para verificar registro, descoberta e permissão de chamada Binder na política fixada. No Android de referência, o principal `shell` recebe `Service apexservice: not found` de `service check apexservice`. A leitura do inventário por `pm list packages --apex-only --show-versioncode -f` é um controle separado.

Para provar a consulta do inventário isolado, extraia `com.android.art.apex` da exportação 0004 e indique esse arquivo em `AETHER_ART_0004_APEX`. O harness confere o SHA-256 do contêiner antes do registro e mantém o resultado separado do bootstrap.

```sh
sh tests/fixtures/system-server/build-apex-service.sh
python3 tests/differential/binder-domain.py --apex-service "$AETHER_PROPERTY_AREAS" \
  --apex-archive "$AETHER_ART_0004_APEX" --logs target/differential/apex-inventory-aether
```

O resultado esperado inclui a consulta autorizada pelo cliente `system_server`, a descoberta negada a `shell`, a remoção após a morte do fornecedor e a revogação de prontidão observada por Bionic.

Para publicar também os três APEX de papel, acrescente as projeções de [projection.py](../fixtures/aosp-profile/README.md#projeção-verificada-dos-apex), nesta ordem:

```sh
  --role-apex target/store/apex/RAIZ_PERMISSION target/store/apex/RAIZ_EXTSERVICES target/store/apex/RAIZ_ADSERVICES
```

O compositor confere de novo cada projeção e substitui tudo o que a imagem de base tinha sob `/apex/<módulo>`. O registro fica em `replaced-base-apex.txt`. O driver aceita somente os contêineres com SHA-256 fixado e um inventário igual ao conjunto publicado. O cliente autorizado deve ver os quatro módulos.

Para o SystemServer com o perfil AOSP, use a composição `package-abi --permission-service` com `--apex-archive`, `--role-apex` e `--aosp-profile target/m05-aosp-profile/1326e6aa…`. O PackageManager deve varrer exatamente os 12 pacotes esperados, resolver os papéis obrigatórios e parar ao gravar as próprias configurações, para as quais essa composição não concede armazenamento.

### installd da sessão

O perfil AOSP inicia o [installd em Rust](../../tasks/121-installd-rust.md) como processo do hospedeiro. Antes, gere a biblioteca Binder com as threads do SystemServer:

```sh
sh tests/fixtures/framework-probe/build-queue.sh binder-thread-pool "$AETHER_FRAMEWORK_ASSETS"
```

O mesmo comando do SystemServer confere:
- o registro recusado a um processo com o papel `shell`;
- o serviço visível a `system_server` e oculto a `shell`;
- os dados de cinco pacotes, com dono, modo e rótulo;
- a remoção do serviço após o encerramento.

Acrescente `--installd-death` para matar o `installd` durante a varredura. O PackageManager deve registrar a morte e procurar o serviço de novo. Os rótulos vêm do [seapp_contexts](../fixtures/installd/README.md) da mesma imagem da política.

Acrescente `--apex-archive "$AETHER_ART_0004_APEX"` ao comando de `--system-server-bootstrap` para compor o mesmo fornecedor na sessão do SystemServer. Nesse perfil, a consulta AIDL, o XML e o arquivo exposto ao convidado descrevem o ART 0004. O controle histórico `--expect-feature-flags-timeout`, da revisão `133c857`, registrou a falha anterior à inclusão de `framework-configinfrastructure.jar`.

O coletor de assets de Activity inclui o JAR de configuração da referência. O perfil diagnóstico provisiona `/data/system` privado antes do bootstrap, como faz o Android init. A projeção atual é somente leitura. Operações com armazenamento mutável continuam em aberto.

### Configurações do PackageManager

Com o ambiente do AOSP preparado, extraia os `file_contexts` da imagem e compile o JNI com as funções de SELinux:

```sh
sh tests/differential/package-policy.sh "$AETHER_FRAMEWORK_ASSETS"
sh tests/fixtures/system-server/build-native.sh "$AETHER_FRAMEWORK_ASSETS" package-settings
```

Acrescente `--package-storage` ao comando do perfil AOSP. A opção exige `--display-storage` e `--user-store`. O teste confere:
- os oito registros selados, com modo e reserva;
- o `packages.list`, contra os dados pedidos ao `installd`;
- o fim de `StartPackageManagerService` e o início de `SetSystemProcess`;
- a conexão do ActivityManager ao [lmkd](#lmkd-da-sessão), com o processo do sistema registrado em −900.

Para reabrir a sessão, repita com outro diretório de logs e `--reopen-users`. O PackageManager não pode se tratar como primeiro boot.

### SettingsProvider e DeviceConfig

Ao executar a prova com `--package-storage`, use `--system-providers` e o perfil AOSP local que contém SettingsProvider e Shell. O oráculo confere os 14 pacotes, a inicialização do usuário 0 pelo provedor e a ausência de `DeviceConfigInit$Lifecycle` no controle. A receita dos APKs fica no [perfil AOSP](../fixtures/aosp-profile/README.md#settingsprovider-e-shell).

Para o caso positivo do DeviceConfig, o diretório `--framework-assets` precisa de `service-configinfrastructure.jar` da captura de referência. `activity-runtime-assets.sh` verifica o hash ao capturar o JAR. Repita a prova em uma sessão nova e acrescente `--device-config-service`. O SystemServer deve iniciar o ciclo de vida original do DeviceConfig e chegar ao JNI de HintManager. Os controles de autorização, descoberta e revogação continuam ativos. [Evidências](../../tasks/evidencias/030-binder-system-server.tsv)

O teste de ashmem usa o mesmo ELF no Android e no Mac. Ele compara a visibilidade de uma gravação entre mapeamentos, a vida da região após fechar o descritor e as recusas de redimensionar ou reintroduzir escrita.

```sh
sh tests/differential/ashmem.sh "$AETHER_LOGS"
```

### HintManager no perfil headless

Com os mesmos assets e argumentos do caso DeviceConfig, compile a variante `package-hint`. O coletor `activity-runtime-assets.sh` verifica os hashes dos JARs e também das bibliotecas Power da referência.

```sh
sh tests/fixtures/system-server/build-native.sh "$AETHER_FRAMEWORK_ASSETS" package-hint
```

Acrescente `--hint-manager-service` à prova de boot com `--device-config-service`. O oráculo exige que o código original observe a ausência do HAL no perfil headless, conclua HintManager e RoleManager e chegue à ausência do JNI de VibratorManager. Compare com o controle sem essa opção, que ainda falha no JNI de HintManager. [Evidências](../../tasks/evidencias/030-binder-system-server.tsv)

### VibratorManager no perfil headless

Compile a variante `package-vibrator` a partir dos assets de referência. Use os argumentos do caso HintManager e acrescente `--vibrator-manager-service`. O controle anterior preserva o erro de JNI ausente do VibratorManager. A variante exige o início do serviço e de DynamicSystemService e a falha específica de carregamento de `libalarm_jni.so`.

```sh
sh tests/fixtures/system-server/build-native.sh "$AETHER_FRAMEWORK_ASSETS" package-vibrator
```

[Resultados](../../tasks/evidencias/030-binder-system-server.tsv)

### AlarmManager sem permissão de despertar

O coletor de assets inclui `libalarm_jni.so` da referência. Com a variante `package-vibrator` e os argumentos anteriores acrescente `--alarm-service`. A prova exige a negativa real a `CLOCK_REALTIME_ALARM` e a chegada a SystemClockTime.

```sh
sh tests/differential/wake-alarm.sh "$AETHER_LOGS"
```

O mesmo ELF confere um timer monotônico válido, flags inválidos e os dois relógios de despertar. O caso de referência usa o papel shell mesmo se o ADB estiver como root. [Evidências](../../tasks/evidencias/030-binder-system-server.tsv)

### Diretório privado de dispositivos

`python3 tests/differential/file-observer.py` compila e executa a fixture `device-root.c` no Mac e no Android. Ela usa a máscara `IN_CREATE | IN_DELETE` e confere a identidade de `/dev`. O caso headless também tenta observar `/dev/input` ausente, abrir um arquivo presente apenas na pasta de apoio e abrir `/dev` para escrita. O harness exige recusa da concessão ao papel shell antes de atos do convidado. O mesmo ELF confere o pipe de despertar com `F_SETFL`, `EPOLLIN`, `EAGAIN`, `EBADF` e `EPIPE` com o sinal ignorado. A variante `package-clock` do boot cria seu próprio diretório e mantém o oráculo de chegada ao JNI ausente. [Evidências](../../tasks/evidencias/030-binder-system-server.tsv)

`python3 tests/differential/eventhub-power.py <diretório-novo>` usa o mesmo ELF com a concessão de `CAP_BLOCK_SUSPEND` e `EPOLLWAKEUP`. Quem verifica a asserção é o harness no Mac, pelo PID da autoridade em `pmset`. O oráculo confere os estados armado e ocioso, fila pendente, notificação consumida, próxima espera, remoção, fechamento e revogação na saída do processo ou da autoridade.

### EventHub original

`python3 tests/differential/eventhub-native.py <diretório-novo>` usa as árvores AOSP já preparadas pelo bootstrap e o ELF `target/differential/aet-031-fips/hosted-libcrypto.so`, produzido pela [receita FIPS](#conscrypt-e-integridade-do-boringssl). O harness verifica o inventário `eventhub-native.lock`, captura as bibliotecas de referência ausentes, gera os headers AIDL e compila o mesmo probe ARM64 para os dois ambientes. A prova no AVD usa `su 0` da imagem de desenvolvimento para o `CAP_BLOCK_SUSPEND` que o construtor upstream verifica. Nos dois ambientes, o teste exige a conclusão da varredura com o teclado virtual original, além da construção, notificação e destruição. O Mac também precisa listar somente o teclado virtual e demonstrar a transição de asserções de repouso `0 → 0 → 1 → 0` enquanto o worker permanece vivo.

### SystemClockTime e InputManager

Com os mesmos assets e argumentos do caso AlarmManager, compile a variante `package-clock` e acrescente `--system-clock-service`. O teste exige que o AlarmManager complete o início com a negativa de despertar e que o boot chegue ao JNI ausente de InputManager sem ajuste do relógio.

```sh
sh tests/fixtures/system-server/build-native.sh "$AETHER_FRAMEWORK_ASSETS" package-clock
```

[Resultados](../../tasks/evidencias/030-binder-system-server.tsv)

### lmkd da sessão

O teste compara o [lmkd em Rust](../../tasks/122-lmkd-rust.md) com a transcrição do original em [lmkd.expected](lmkd.expected). Depois confere o isolamento e a política de pressão, que só existem no Aether. Não precisa do emulador nem esgota a memória do Mac.

```sh
python3 tests/differential/lmkd.py --logs "$AETHER_LOGS"
```

Para recapturar a referência, inicie o AVD, rode `adb root` e acrescente `--capture`. O teste inicia uma cópia do `lmkd` original com socket próprio, sem tocar nos processos do sistema. A pressão vem de um grupo de 16 MB. O programa dos dois lados é o [lmkd-probe](../fixtures/lmkd-probe/probe.c). A captura reduz por um instante a propriedade `psi_complete_stall_ms` do AVD e devolve o valor anterior, vazio se não existia.

Com o ActivityManager original, acrescente `--lmkd-death` ao comando de `--package-storage`. O teste mata o `lmkd` depois da conexão e inicia outro. O ActivityManager deve perceber a queda e reconectar.

### HAL de bateria da sessão

O comando de `--package-storage` inicia o [HAL de bateria](../../tasks/124-hal-bateria-rust.md) e confere:
- o registro recusado a um processo com o papel `installd`, que também não enxerga o serviço;
- o aviso recebido pelo `BatteryService` e o fim de `startCoreServices`;
- as 14 respostas do serviço, contra o HAL original em [health.expected](health.expected);
- a retirada do serviço e do callback.

O teste encerra o SystemServer quando ele não encontra o provedor de configurações. Para conferir a referência, inicie o AVD, rode `adb root` e depois:

```sh
sh tests/differential/health-reference.sh
```

### Inicialização de PowerStats

```sh
sh tests/fixtures/system-server/build-native.sh "$AETHER_FRAMEWORK_ASSETS" power-stats
python3 tests/differential/binder-domain.py --system-server-bootstrap "$AETHER_PROPERTY_AREAS" \
  --framework-assets "$AETHER_FRAMEWORK_ASSETS" --property-service \
  --system-server-native power-stats --system-server-no-trace \
  --apex-archive "$AETHER_ART_0004_APEX" --expect-istats-jni-timeout \
  --logs target/differential/power-stats-no-hal
```

O controle verifica a ausência reportada pelo JNI upstream, a conclusão de `StartPowerStatsService` e o próximo bloqueio exato em `startIStatsService()`. Esse perfil não demonstra medições de energia.

Para compor IStats, execute o mesmo build e o controle com o perfil `istats` no lugar de `power-stats`. Use `--expect-memtrack-jni-timeout` para verificar que o registro AIDL passou com o manifesto VINTF e que a próxima entrada ainda ausente é `startMemtrackProxyService()`.

O perfil `memtrack` compõe também o proxy da referência no mesmo bootstrap. Execute o build e o comando com `memtrack` nos dois pontos, sem o controle de timeout de JNI. O trace de referência do Aether inclui os registros de `memtrack.proxy` e `activity_task`. O resultado final do SystemServer continua separado da prova de propriedades e da limpeza da sessão.

### Mediação de perfis de thread

Execute `sh tests/fixtures/system-server/build-scheduler.sh` e `python3 tests/differential/binder-domain.py --scheduler --logs target/differential/thread-scheduling` para testar dois domínios sobrepostos. O oráculo cobre `TOP_APP`, transição de grupo, nice, concorrência, herança e recusas. Os testes Rust de `platforms::macos::thread_policy` conferem o estado nativo, o escopo e a restauração após falha. A opção `--system-server-no-trace` desliga o trace de syscalls somente no worker do SystemServer. Os logs Java, as verificações de propriedades e o resultado do bootstrap seguem separados no harness.

### Transações concorrentes e controle de FileObserver

Com a referência e o Service Manager preparados conforme a seção de Binder, execute o mesmo ELF nos dois ambientes. Use diretórios de saída novos.

```sh
sh tests/fixtures/binder-uapi/build.sh
python3 tests/differential/binder-uapi.py --side android --manager-threads --logs target/differential/threads-android
python3 tests/differential/binder-domain.py --manager-threads --logs target/differential/threads-aether
python3 tests/differential/binder-domain.py --managed-with-provider "$AETHER_PROPERTY_AREAS" --logs target/differential/ndk-owner
```

O controle exige respostas distintas de ping e de interface. O provedor NDK solta a referência forte local antes de consultar o objeto no Service Manager. A prova de sessão também exige a revogação observável da prontidão.

Para o bootstrap, use as variáveis e os pré-requisitos da prova de PowerStats, com os assets de Activity coletados pelo script atualizado. O coletor verifica as bibliotecas de pressão de memória e os quatro arquivos de fuso horário da referência.

```sh
sh tests/fixtures/system-server/build-native.sh "$AETHER_FRAMEWORK_ASSETS" memory-pressure
python3 tests/differential/binder-domain.py --system-server-bootstrap "$AETHER_PROPERTY_AREAS" \
  --framework-assets "$AETHER_FRAMEWORK_ASSETS" --property-service \
  --system-server-native memory-pressure --system-server-no-trace \
  --apex-archive "$AETHER_ART_0004_APEX" --expect-ams-cpuset-jni-timeout --exercise-rule-updates \
  --logs target/differential/system-server-file-observer
tests/verify.sh --android
```

O controle passa se observar o JNI carregado, o tratamento real do HAL de energia ausente, a leitura de uma regra de Activity da fixture por IntentFirewall, a falha JNI em `Process.setThreadGroupAndCpuset` no construtor do Activity Manager e a revogação da prontidão após o supervisor recolher o worker. O modo de atualização exige que o parser registre 1, 0 e 1 regras ao renomear o XML para .tmp e de volta, durante a mesma execução. O APK precisa de uma execução separada para provar lifecycle. Os identificadores dos resultados e os limites de cada prova estão no [manifesto](../../tasks/evidencias/030-binder-system-server.tsv).

Execute `sh tests/differential/intent-firewall-events.sh` para observar os cinco eventos de arquivo consumidos por RuleObserver em um diretório temporário próprio do Android. A prova espera a instalação do watch antes de criar o XML, verifica os nomes após os movimentos e remove a fixture ao terminar.

Com a referência em execução, rode `python3 tests/differential/file-observer.py`. O script executa dois ELFs de 16 KiB nos dois ambientes. O segundo cria, escreve, renomeia, fecha e remove um arquivo, confere sete registros e relaciona os cookies do movimento. O controle da identidade shell verifica a recusa da concessão privada no Aether. Duas sessões mantêm marcas simultâneas no mesmo caminho convidado e verificam filas independentes. Nos dois ambientes uma thread lê IGNORED após a remoção da marca por outra thread. O worker recebe um arquivo regular privado em modo 0600 e um descritor somente leitura. O teste compara os eventos de abertura e fechamento, a remoção da marca, a legibilidade em poll e epoll e a drenagem da fila. A prova do diretório Darwin roda separadamente com `python3 tests/differential/host/file-observer.py`.

Compile o perfil de cpuset com `sh tests/fixtures/framework-probe/build-queue.sh system-server-cpuset` e a fixture com `sh tests/fixtures/system-server/build-scheduler.sh`. Execute `python3 tests/differential/binder-domain.py --scheduler --logs DIRETORIO_NOVO`. O teste compara 54 perfis com `scheduler.expected`. Para conferir esse arquivo com o `libprocessgroup` original, inicie o AVD, rode `adb root` e execute `sh tests/differential/scheduler-reference.sh`. Para verificar o tratamento no AMS, use o comando do bootstrap acima com `--process-cpuset --expect-incremental-jni-timeout` no lugar das opções de diagnóstico do JNI ausente e da recarga. O controle exige que o AMS e o DataLoader terminem a inicialização e que a falha seguinte ocorra no JNI do serviço incremental.

Para alcançar PowerManager, colete também service.incremental.so e build_vendor_prop pelo script de assets. Compile `sh tests/fixtures/system-server/build-native.sh "$AETHER_FRAMEWORK_ASSETS" incremental`. Use `--system-server-native incremental --process-cpuset --expect-suspend-blocker-jni-timeout` no bootstrap com o arquivo APEX. Este perfil carrega o libincfs da imagem e a mesma BoringSSL hospedada com hash de integridade que a prova Conscrypt.

### Bloqueio parcial e repouso do host

Com o avaliador libsepol da imagem preparado para a AET-029, execute `python3 tests/differential/suspend-blocker.py --logs DIRETORIO_NOVO` no macOS. O teste usa duas autoridades de sessão e observa os IDs via pmset. Na referência dedicada em execução, rode `sh tests/differential/suspend-blocker-reference.sh` para instalar a fixture com WAKE_LOCK, acompanhar o estado em dumpsys e remover o pacote. A Activity em primeiro plano mantém a elegibilidade do UID durante a observação.

Para observar a aquisição pelo construtor do PowerManager, compile o JNI com `sh tests/fixtures/system-server/build-native.sh FRAMEWORK_ASSETS suspend-blocker`. Use a receita do perfil incremental com `--system-server-native suspend-blocker --expect-power-init-jni-timeout`. O controle verifica a presença da asserção antes do prazo e a revogação depois da morte do worker. [Resultados](../../tasks/evidencias/030-binder-system-server.tsv)

A receita posterior usa `power-init` com `--expect-auto-suspend-jni-timeout` para isolar a descoberta do controlador. Com `power-bootstrap` e `--expect-surface-control-jni-timeout`, o SystemServer completa a inicialização de energia e atinge DisplayManager. O build requer a biblioteca HIDL de Power 1.0 fixada em `activity-power-init-native.lock`. O teste de posse também cobre o bloqueio interno de autosuspend.

### Display privado por sessão

Rode `python3 tests/differential/private-display.py --logs DIRETORIO_NOVO` para testar a concessão lógica, os limites entre participantes e a revogação. Compile o observador de energia com `sh tests/fixtures/system-server/build-power-query.sh` e o JNI `private-display` com a receita do SystemServer. O controle `--expect-color-space-jni-timeout` observa a geometria no construtor do DisplayManager e exige a revogação da prontidão e da asserção nativa. O observador em outro processo consulta o nome `power` antes e depois da morte do SystemServer. A consulta de registro e a capacidade de receber chamadas são provas distintas.

O perfil `display-color` usa a mesma receita de compilação e o controle `--expect-display-events-jni-timeout`. O teste exige StartDisplayManager, a fase WaitForDisplay e o primeiro JNI ausente no receptor de eventos. Dois pares de processos shell conferem publicação e retirada de `power` e `display`.

Para exercitar a notificação de desconexão, rode `private-display.py`. O perfil `display-events` com `--expect-display-enumeration-jni-timeout` exige que o adaptador original inscreva seu receptor na MessageQueue e chegue à enumeração dos dispositivos. A verificação de posse usa leitores de um pipe do compositor e exige HUP e EOF, inclusive após SIGKILL.

O perfil `display-device` com `--expect-display-charset-jni-timeout` verifica as dimensões, densidade e flags observadas pelo DisplayDeviceRepository e a atribuição do grupo lógico. O dispositivo tem um único modo geométrico com frequência indefinida. O controle também exige o caminho de persistência das dimensões e verifica a retirada dos serviços.

Compile o perfil `display-xml` pela mesma receita. Com `--expect-compiler-settings-timeout`, o teste exige que WaitForDisplay termine e que o PackageManager original rejeite a configuração ausente. Para testar a configuração capturada por `activity-runtime-assets.sh`, troque esse argumento por `--compiler-properties`. O script mostra separadamente o status do processo convidado. A área da referência tem contexto `exported_pm_prop` e requer leitura e mapeamento autorizados pela política da imagem.

Para observar a remoção upstream em execução, acrescente `--revoke-display` ao controle `display-xml --expect-compiler-settings-timeout`. O broker recebe um canal do compositor exclusivo do host. A prova requer a remoção pelo DisplayDeviceRepository antes de encerrar o worker. O teste `private-display.py` também verifica a continuidade da segunda sessão após essa operação.

Acrescente `--display-storage` ao perfil `display-xml` para salvar as dimensões pelo AtomicFile original. O teste confere o modo, o número de links, o conteúdo e os nomes restantes no diretório. O oráculo do conteúdo usa o XML decodificado pelo comando Android `abx2xml ARQUIVO -`. Para conferir separadamente os atributos de integridade da referência, compile `tests/fixtures/system-server/user_file_attributes.c` com o clang do NDK r28c e `--target=aarch64-linux-android35`, e execute o ELF como shell no AVD dedicado.

### Integridade do ambiente e varredura dos pacotes de sistema

A prova de digest usa `tests/differential/verity-digest.sh` com o AVD ativo. O primeiro boot do UserManager usa o perfil JNI `user-verity`, as propriedades do compilador, `--display-storage` e `--user-store DIRETORIO_NOVO`. Para o controle que termina na ausência de RuntimePermissionsPersistence, inclua `--expect-permission-class-timeout`. Repita com outro diretório de logs e `--reopen-users` sobre a mesma autoridade. A fixture observa a medição e o modo dos dois principais e das reservas.

Para o perfil seguinte, prepare as políticas com `tests/differential/package-policy.sh FRAMEWORK_ASSETS` e o serviço de permissões da captura autorizada. Compile `sh tests/fixtures/system-server/build-native.sh FRAMEWORK_ASSETS package-abi`. Na mesma composição, escolha `--system-server-native package-abi --permission-service` e omita o controle de timeout da classe ausente. O PackageManager deve computar os certificados e concluir a varredura de dois pacotes de sistema. O oráculo deste recorte observa a rejeição da ausência do instalador. O modo não concede instalação, remoção ou privilégios a componentes fictícios.

Com o AVD ativo, rode `tests/differential/incfs-signature.sh ACTIVITY_PROBE_ASSINADO APEX_ART_0004` para conferir a decisão da biblioteca original nos arquivos convencionais. O APEX composto pelo Aether é enviado a um diretório temporário do usuário shell na referência.

A prova de [assinatura do perfil AOSP](../fixtures/aosp-profile/README.md) compara os mesmos arquivos experimentais com apksigner e o verificador da referência de 16 KiB. A partir da matriz de certificados ela testa a capacidade PERMISSION nos dois sentidos.

### Horários do registro de manutenção

Com o AVD de referência iniciado, execute `sh tests/differential/utimensat.sh`. A fixture NDK r28c aplica dois horários explícitos num arquivo de teste temporário do shell. Confere os nanossegundos, ENOENT, EINVAL e EFAULT e remove o arquivo. Os testes Rust verificam os mesmos valores no volume e na decodificação, além das recusas locais. São controles separados. O SystemServer original exercita a syscall integrada na [AET-030](../../tasks/030-inicializacao-sessao.md#registro-da-tentativa-de-manutenção).

### IVold do ambiente

Use o par de sessões de verificação ART descrito acima e acrescente `--vold` a ambas. Em cada execução use `--window-manager-boundary 'D SystemServerTiming: StartNetworkManagementService'`. O perfil exige `--persistent-data --artd` para obter a árvore verificada pelo installd e a lista de montagens projetadas. O limite é um ponto de observação. O harness encerra o processo depois de verificar a composição. A ausência do serviço de rede continua reproduzível pedindo StartConnectivityService.

```sh
python3 tests/differential/vold-inventory.py
python3 tests/differential/vold-closure.py target/differential/ART-first/session
tests/differential/reference.sh start
python3 tests/differential/vold-reference.py target/differential/ART-first
python3 tests/differential/vold-reference.py target/differential/ART-second
```

O inventário usa Python 3.11, e2fsprogs, NDK r28c e a imagem travada da AET-004. O controle de referência compara visibilidade do serviço pelo shell e suporte a checkpoint. A observação dos métodos sensíveis, da morte e da revogação é local. Em cada execução use uma pasta de logs nova e preserve o mesmo user-store. Não solicite trim ou alterações em partições do dispositivo.

### Registro INetd

No perfil persistente com `--vold`, acrescente `--netd` e use como fronteira diagnóstica `--window-manager-boundary 'Creating a ClassLoader from /apex/com.android.tethering/javalib/service-connectivity.jar is not allowed'` sem o JAR standalone. Com o AVD iniciado, rode `python3 tests/differential/netd-reference.py DIRETORIO_DE_LOGS`. O teste compara visibilidade pelo shell e consulta a política da imagem. O listener, sua morte e a revogação são observações do domínio local. Essa fronteira identifica a exceção e não aprova o boot.

### Classloader standalone do SystemServer

Use o AVD de referência com o log de inicialização ainda disponível. Refaça o DEX com `sh tests/fixtures/framework-probe/build.sh` e o JNI com `sh tests/fixtures/framework-probe/build-classloader.sh`. O segundo comando usa apenas um subconjunto da entrada do perfil WindowManager já verificada no CAS e requer NDK r28c. O preparo em `activity-runtime-assets.sh` confere os hashes do JAR, da configuração de bibliotecas APEX e das bibliotecas do APEX tethering. A geometria de filesystem em `activity-connectivity-fs.txt` vem de `aether-ref fs-info /apex/com.android.tethering/lib64/libservice-connectivity.so` no AVD.

Compare `framework-probe.py --server-classes` nas duas plataformas. Ao perfil persistente da seção anterior acrescente `--connectivity-service` e use `--window-manager-boundary 'linux: syscall pendente nr=9 '` para reproduzir a falha de ClatCoordinator com o ELF integral. Confirme a configuração e o chamador JNI com `python3 tests/differential/standalone-reference.py DIRETORIO_DE_LOGS`. O número do namespace é local ao processo. O teste exige a mesma configuração e a carga bem-sucedida no mesmo namespace em cada processo. A ausência do registro de boot da referência impede a comparação. O caso sem pré-carga deve continuar falhando na criação tardia do classloader.

### NetworkStats seletivo

Com o material do perfil standalone, execute `python3 tests/fixtures/network-stats/build.py "$AETHER_FRAMEWORK_ASSETS"`. A receita usa NDK r28c, o arquivo de headers do WindowManager e cinco fontes do Android 15 r1 conferidos por hash no CAS. Recompila somente o JNI da prova em target/differential/network-stats. A entrada integral permanece no diretório de assets. A opção `--network-stats` exige `--connectivity-service`. Com `--netd`, os observadores verificam o controle privado e a visibilidade Binder no shell, no SystemServer e após a morte do serviço. O preparo inclui o ELF original libframework-connectivity-tiramisu-jni.so do APEX tethering. Use `--window-manager-boundary 'D SystemServerTiming: StartConnectivityService'` para conferir a inicialização de NetworkStats e NetworkPolicy. O harness exige o registro de netstats, o carregamento do JNI pelo namespace do APEX e o término dos dois estágios. Recusa falhas de abertura em nativeBpfFdGet e erros capturados na inicialização de NetworkPolicy. O marcador delimita a entrada em ConnectivityService. Para reproduzir a exceção posterior use `--window-manager-boundary 'DnsResolverServiceManager.getService()'`. Remover apenas `--network-stats` restaura o controle integral com a fronteira da syscall 9.

Com o mesmo perfil de NetworkStats e `--netd`, acrescente `--dnsresolver` e use `--window-manager-boundary 'No connectivity resource package found'`. O diagnóstico exige que o construtor alcance DeviceConfigUtils sem falha na descoberta do resolvedor. O observador system_server verifica o descritor e isAlive. Shell e o observador após a morte de netd não devem encontrar o nó. Sem `--dnsresolver` mantenha o marcador de falha em getService para o controle negativo.

Com o AVD fixado ativo, execute `python3 tests/differential/netd-reference.py "$logs" --dnsresolver`, indicando em `logs` o diretório da prova positiva. Para o controle negativo, indique o outro diretório e omita o sinalizador. A comparação cobre visibilidade no shell, política fixada e ciclo observado no Aether. Não testa consultas de nomes.

Para comparar os mesmos volumes de payload em duas conexões IPv4 locais, com o AVD fixado já iniciado, rode os comandos abaixo.

```sh
xcrun clang -O2 -Wall -Werror tests/fixtures/network-stats/darwin.c -o target/differential/traffic-darwin
target/differential/traffic-darwin
sh tests/fixtures/network-stats/reference.sh
sh tests/fixtures/network-stats/cookie.sh
```

O probe Darwin mede sockets próprios, lo0 e mensagens do processo, com controle negativo de UDP e de FD fechado. Compara o identificador opaco e os contadores em dup e dup2 e exige EOF após o último fechamento. O script reference.sh consulta TrafficStats no UID shell antes e depois das transferências e do fechamento. O serviço Android pode agregar, excluir loopback ou usar cache. Essa comparação não equipara payload TCP aos bytes IP por UID. Nenhuma interface externa ou concessão IP no Aether é necessária.


O script cookie.sh usa o NDK r28c e o AVD em modo shell. A prova abre sockets UDP de referência sem enviar tráfego, verifica SO_COOKIE e acompanha somente as entradas correspondentes de dumpsys connectivity trafficcontroller. Confere associação, duplicação, reuso de FD, mudança de tag, retirada e fechamento. O perfil hospedado não concede IP. Execute `cargo test --lib netd` para a prova local de duração da atribuição e dos erros de consulta.

### Recursos de conectividade

Com o AVD fixado ativo e o JAR já coletado por activity-runtime-assets.sh, execute na raiz do repositório. A cópia do APK do AVD é temporária e exclusiva do diferencial.

```sh
(
    set -eu
    sh tests/differential/connectivity-resources.sh
    tmp=$(mktemp -d)
    trap 'rm -f "$tmp/avd.apk"; rmdir "$tmp"' EXIT
    adb="${ANDROID_HOME:-$HOME/Library/Android/sdk}/platform-tools/adb"
    serial=$(tests/differential/reference.sh serial)
    apk=$("$adb" -s "$serial" shell pm path com.google.android.connectivity.resources)
    "$adb" -s "$serial" pull "${apk#package:}" "$tmp/avd.apk"
    python3 -I tests/differential/connectivity-resources.py "$tmp/avd.apk" "$AETHER_FRAMEWORK_ASSETS/service-connectivity.jar"
)
```

A sonda em app_process usa o UID shell e o ConnectivityResources do JAR do AVD. Exige o sourceDir de referência e lê três recursos no contexto descoberto. Em separado, PackageManager analisa o arquivo AOSP sem instalá-lo e Resources lê os mesmos IDs. O comparador exige os digests de referência, verifica a assinatura Google, compara os 54 IDs e nomes e as linhas de configuração padrão do aapt2, e inspeciona os três primeiros acessos do construtor no DEX. A prova não cobre todas as traduções, overlays ou entradas de arrays. O teste hospedado de ausência do APEX continua exigindo a falha do PackageManager.

Para a prova hospedada, mantenha as três projeções de `--role-apex` e acrescente `--tethering-apex "$projection"` à composição de NetworkStats com `--dnsresolver`. A [receita](../fixtures/aosp-profile/README.md#apex-seletivo-comandroidtethering-do-m05) identifica a projeção. O módulo exige o APK AOSP assinado e os quatro JARs do perfil. O worker lê os ELFs da árvore verificada com hash, RELRO e permissões do domínio do SystemServer.

Há dois resultados distintos. `--window-manager-boundary 'D SystemServerTiming: StartSecurityStateManagerService'` continua reprovando se ocorrer `nativeBpfFdGet failed` durante a inicialização de rede. Para conferir o fluxo do construtor em um log que chegou ao serviço de segurança, a função `check_connectivity_registration` exige registro pelo ApexManager, recusa de multicast e de monitoração de endereços, as quatro publicações no inicializador e término da seção StartConnectivityService. Ela relata as capacidades de rede indisponíveis. Para verificar os dois listeners e a retirada de INetd e IDnsResolver, use `python3 tests/differential/netd-reference.py "$logs" --resources` com o AVD ativo e uma execução que alcançou o encerramento supervisionado do harness. O perfil anterior conserva o teste de um listener.

A execução de ciclo de vida usa `--window-manager-boundary 'D SystemServerTiming: StartDeviceMonitor'`. O supervisor encerra o worker quando observa esse marcador. O perfil exige o UID de com.android.connectivity.resources em packages.list igual ao preparado por installd, os dados DE e as oito reconciliações diferidas. O resultado dessa execução não substitui a prova estrita de rede.

### Cliente de política de áudio

Parta do [perfil verificado do WindowManager](#perfil-verificado-do-windowmanager) e da composição com tethering. Preserve o JNI anterior como controle. Para gerar o JNI adicional, use os arquivos r1 [android_media_AudioSystem.cpp](https://android.googlesource.com/platform/frameworks/base/+/android-15.0.0_r1/core/jni/android_media_AudioSystem.cpp) e [AudioSystem.h](https://android.googlesource.com/platform/frameworks/av/+/android-15.0.0_r1/media/libaudioclient/include/media/AudioSystem.h) já decodificados em um diretório de insumos. O link confere os dois hashes, a biblioteca e a saída ARM64. O diretório do perfil é o mesmo de `--window-manager-profile`.

```sh
profile=$(cd "$profile" && pwd)
ln -s "$profile/system/lib64/libaudioclient.so" "$inputs/libaudioclient.so"
python3 tests/differential/link-window-manager.py "$profile/libandroid_servers-audio-client.so" --audio-client "$inputs"
```

Adicione `--audio-client` a binder-domain.py com `--tethering-apex` e use `--window-manager-boundary 'AudioSystem: getService: waiting for media.audio_policy'`. A fronteira exige a espera do cliente original na thread principal depois de AudioService$Lifecycle. O supervisor encerra o processo após observar a consulta e verifica a revogação. Esse diagnóstico deixa de ser o alvo quando houver uma autoridade de política. Sem `--audio-client`, a ausência de native_register_routing_callback continua reproduzível.

Com o AVD da suíte ativo, execute `sh tests/differential/audio-policy.sh`. O processo shell usa as classes do framework do Android e compara os digests das duas bibliotecas com os da composição local. Registra callbacks de rota e faixa de volume, lê as estratégias e repete a consulta para verificar o cache Java. Os listeners Java são retirados no encerramento da prova. Não há geração de eventos, reprodução ou captura. A consulta bloqueada no Aether é uma divergência observada.

### Estratégias do audioserver

A receita `python3 tests/fixtures/system-server/audio_strategies.py "$inputs"` imprime o conteúdo de `src/subsystems/android/audio/strategies.rs`. Os arquivos do Android 15 r1 são EngineDefaultConfig.h e EngineConfig.h em frameworks/av/services/audiopolicy/engine/{common/src,config/include}, audio_policy_volumes.xml e audio_policy_configuration.xml em frameworks/av/services/audiopolicy/config, AudioPolicyConfig.h em frameworks/av/services/audiopolicy/common/managerdefinitions/include e audio-hal-enums.h e audio.h em system/media/audio/include/system. O gerador verifica os hashes antes de converter os atributos. Não usa dados do AVD como fonte.

O perfil ampliado usa o registro original de AudioSystem em libandroid_runtime. Passe o diretório de bibliotecas do perfil verificado para conferir os digests do runtime, de libaudioclient e de audioflinger-aidl-cpp. A receita reaproveita o arquivo de insumos do CAS. O perfil anterior com apenas os callbacks continua disponível com `--audio-client`.

```sh
# Antes de religar, preparar os objetos de ProcessList e VINTF descritos ao final.
python3 tests/differential/link-window-manager.py "$profile/libandroid_servers-audio-policy.so" --audio-policy "$profile/system/lib64"
```

Em binder-domain.py, `--audio-client --audio-policy` ativa a política depois da espera no processo principal. O marcador `--window-manager-boundary 'AudioSystem: getService: waiting for media.audio_flinger'` exige a segunda espera e o registro e a morte do cliente da primeira interface. Sem `--audio-policy` permanece o controle anterior. A opção `--audio-parameters` exige o segundo nó no mesmo processo e verifica a retirada dos dois clientes e dos dois serviços. Para esta última opção, use `--window-manager-boundary 'D SystemServerTiming: StartSoundTriggerMiddlewareService'`. A prova exige três erros NO_INIT através do JNI, nenhuma saída de voz concedida e os 24 limites das doze consultas do construtor antes de initStreamVolume. A política do ambiente não dá acesso ao microfone. O perfil integral de registro do AudioSystem usa também android_util_Process.cpp r1 do inventário de framework-probe/upstream para Process.getFreeMemory. Com a referência ativa, executar `sh tests/differential/audio-policy.sh`, `python3 tests/differential/audio-strategies.py "$logs"` e `sh tests/differential/audio-dose.sh "$logs"` sobre o diretório da execução. Conferir separadamente o estado Java e o nativo no AVD, a capacidade de call screening, a memória física do Mac e a política de heap. O valor de memória livre muda entre leituras.

Com a abertura do HwBinder local, o libhidl de referência procura o transporte sem hwservicemanager em lugar de falhar na aquisição do driver. Os controles de PowerStats e HintManager passam a exigir a consulta específica de IPowerStats/default e IPower/default sem provedor. Para HintManager a consulta deve ocorrer entre o início e o fim da etapa e os serviços seguintes devem completar.

Execute `python3 tests/differential/audio-strategies.py "$logs"` com o AVD verificado. O comando compara o Parcel do método 80 com a resposta obtida pelo observador shell no ambiente. Também aceita `--recording ARQUIVO` com a saída bruta de `adb shell service call media.audio_policy 80`. O digest fixado impede substituir a referência por uma resposta diferente. A equivalência cobre a enumeração do perfil padrão e não os métodos de hardware.

Para comparar a fase do serviço e a rota de voz, execute no mesmo AVD após o boot. A consulta 26 inclui o booleano forVolume. O AVD desta prova já tinha índices 1 a 5 e uma saída. Compare com a fase anterior a initStreamVolume no ambiente sem concessões de dispositivos. A comparação não autoriza projetar a saída do AVD no Mac.

```sh
tests/differential/reference.sh check
serial=$(tests/differential/reference.sh serial)
adb="${ANDROID_HOME:-$HOME/Library/Android/sdk}/platform-tools/adb"
for code in 23 24 26; do
    set -- i32 1 i32 24 i32 0 i32 2 i32 -1 i32 2048 i32 0
    if [ "$code" = 26 ]; then set -- "$@" i32 0; fi
    "$adb" -s "$serial" shell service call media.audio_policy "$code" "$@"
done
```

### Serviços após a política de áudio

A receita [session-companions.sh](session-companions.sh) consolida os argumentos, os digests das projeções e os caminhos do perfil local. Requer o ambiente de testes persistente já provisionado por binder-domain.py, as áreas de propriedades da AET-030, o perfil de WindowManager, os ativos de activity-runtime-assets.sh e o DEX de tests/fixtures/framework-probe/build.sh. Reabrir apenas a fixture de teste, que pode receber escritas do framework.

```sh
sh tests/differential/session-companions.sh "$user_store" 'D SystemServerTiming: StartBootPhaseSystemServicesReady'
```

O segundo argumento é uma fronteira de observação. Ao alcançá-la, o supervisor encerra o worker e verifica o ciclo dos serviços. Um marcador isolado não atesta que a fase completou. Os dois hashes impressos de settings_secure.xml delimitam a sessão.

* `--gatekeeper` exige o volume persistente privado. Exige publicação sob gatekeeperd, invisibilidade para shell, descoberta por system_server e retirada após morte. O perfil só admite um diretório de credenciais vazio.
* `--companions` usa os JARs de AdServices e SDK Sandbox já projetados. Os JARs adicionais do AVD são entradas DEX de diagnóstico com tamanho e SHA-256 verificados. Não são novos APEX instalados. Os papéis e a ordem respeitam o subconjunto do classpath do AVD. O teste exige um filho distinto do carregador de serviços para cada JAR standalone e a classe original no filho correto. O ZygoteInit original faz o prefetch. Não há fork ou Zygote persistente.

Antes de usar `--companions`, executar `python3 -I tests/differential/prepare-appsearch.py` e `python3 -I tests/differential/font-assets.py`. O primeiro verifica o contêiner AppSearch, o JAR e as três bibliotecas do mesmo APEX. Reutiliza os objetos imutáveis do armazém. O segundo prepara as fontes. O coletor exige a system.img de reference.lock e debugfs de e2fsprogs. Ele lê apenas as entradas regulares do diretório de fontes do sistema e os dois XML da imagem fixada, sem montar o volume. Os arquivos ficam no CAS local. O worker confere o manifesto compilado e reutiliza o mesmo descritor somente leitura. O perfil não inclui personalizações de produto nem os links legados DroidSans. A distribuição dessas fontes não faz parte da prova.

Com o AVD de referência iniciado, `sh tests/differential/user-serial.sh` compara ENODATA, EEXIST e o valor relido entre um diretório descartável do shell Android e o volume de teste Rust. O ELF também testa ERANGE no AVD. A prova não grava nos diretórios de usuário do dispositivo. A integração com o JNI original exige separadamente acompanhar UserDataPreparer e reabrir o volume.

O perfil atual exige [ModuleMetadata r1](../fixtures/aosp-profile/README.md#modulemetadata-do-produto-aosp). Use `--phase-550` ou `--complete-550` em companions-order.py para comparar respectivamente 19 ou 20 eventos. A conclusão exige no Aether a continuação em StartObservingNativeCrashes e a indisponibilidade do alerta global registrada no netd. Para execução além dessa fronteira, verifique separadamente as chamadas posteriores e a saúde das threads. O comparador de fase não substitui os oráculos dos serviços.

Use `--after-500` em companions-order.py para incluir a saída da fase e exigir continuação em ambos os logs. A gravação filtrada do AVD contém StartActivityManagerReadyPhase, enquanto no Aether o primeiro evento é MakeWindowManagerServiceReady. Apenas os 18 eventos comuns são comparados.

Com logcat de boot ainda disponível no AVD, `python3 -I tests/differential/companions-order.py "$logs"` compara 17 eventos da thread principal e exige que a tarefa assíncrona de fontes termine antes da entrada na fase 500. Para repetir sobre evidência preservada, usar `--recording` com logcat em formato threadtime dos canais system e main, tags SystemServerTiming e SystemServerInitThreadPool. A ordem das etapas é obrigatória. As durações não são comparadas. O teste não afirma conclusão da fase 500.

### Localização na fase 600

O perfil de session-companions.sh também exige [FusedLocation](../fixtures/aosp-profile/README.md#fusedlocation-do-android-15-r1). Para comparar somente a sequência da thread principal, grave no AVD verificado o logcat de SystemServerTiming com os níveis D e V do mesmo boot e use:

```sh
python3 tests/differential/location-phase.py "$LOGCAT" "$LOGS"
```

O fim do trecho medido por TimingsTraceAndSlog também aparece em exceções. Exija a continuação no TimeZoneDetector e em StartNetworkStack. Essa prova não substitui as verificações de áudio, rede e armazenamento nem mede a disponibilidade de localização.

### Consultas de memória de ProcessList e verificação VINTF

O perfil exige três objetos adicionais no CAS. Use os fontes do tag android-15.0.0_r1 em `AOSP` e o AVD verificado. O JNI usa os corpos de nativeSupportsMemoryTagging, nativeSupportsTaggedPointers e mte_supported. Auxv e prctl pertencem ao convidado. Nenhum registrador de fork ou socket do Zygote é ativado.

```sh
python3 -I tests/support/artifacts.py put "$AOSP/bionic/libc/platform/bionic/mte.h" --expect 2a39db03481d559d1ef8629ce713b142252ab61dc12fa3cb32bfeaec29549d29
python3 -I tests/support/artifacts.py put "$AOSP/frameworks/base/core/jni/com_android_internal_os_Zygote.cpp" --expect 9ba3ef6aa4db5c6796fceb1f4ea97e282636c77c35e790edadb5928c165223ba
tests/differential/reference.sh check
serial=$(tests/differential/reference.sh serial)
adb -s "$serial" pull /system/lib64/libvintf_jni.so "$REFERENCE/"
python3 -I tests/support/artifacts.py put "$REFERENCE/libvintf_jni.so" --expect 4b6e0c52043a922b82e45f99fdc4307cec61061b66a85aa6b600df5a080bd6aa
```

Reutilize a libvintf.so da extração da AET-029. O Build.isBuildConsistent consulta a compatibilidade dos manifestos e matrizes da composição exposta ao SystemServer. A resolução do JNI por si só não demonstra compatibilidade.

## Custódia de LockSettings

Com o AVD fixado ativo, executar `sh tests/differential/keystore-import.sh`. A prova usa um alias descartável do shell e verifica a finalidade e a remoção. Para o inventário executar `python3 tests/differential/vold-closure.py DIRETORIO_DA_SESSAO keystore2` com libandroidicu.so da referência no CAS (digest no script). No Mac com Secure Enclave executar `sh tests/differential/keystore-wrapping.sh` para criar e reabrir o envelope em processos distintos e verificar rejeições. A prova separada de Keychain compila com `cc tests/fixtures/system-server/keystore_custody.c -framework Security -framework CoreFoundation -o target/keystore-custody`. O executável só tenta incluir um marcador aleatório e removê-lo. A falha de autorização é preservada como falha. Estes ensaios independentes ainda não são o diferencial Binder da [AET-128](../../tasks/128-keystore-locksettings.md).

Para testar o perfil opcional, executar `cargo test --locked --features keystore --lib keystore` e `python3 tests/differential/keystore-policy.py`. A ferramenta de compilação usa o Swift do SDK macOS. O perfil exige Secure Enclave. Com os demais insumos de session-companions preparados, usar os comandos abaixo num diretório novo e exclusivo de teste. Nunca copiar a âncora para outro inode nem alimentar uma instalação pessoal com esse perfil.

```sh
root=target/differential/aet-030-keystore-$(uuidgen)
sh tests/differential/session-companions.sh "$root" 'D SystemServerTiming: UpdateWatchdogTimeout' provision
sh tests/differential/session-companions.sh "$root" 'D SystemServerTiming: UpdateWatchdogTimeout' reopen
```

A primeira execução inicializa uma identidade própria. O modo reopen verifica os registros existentes. Se uma sessão de teste foi interrompida antes da criação do diretório de chaves, o modo create exige a criação exclusiva desse diretório. Não reexecutar a criação para reparar erros de leitura. Os critérios de settings_secure.xml e áudio permanecem obrigatórios mesmo depois da marca temporal. Em caso de diferença, secure-settings.py informa campos divergentes sem mostrar os valores.

### Instalação do Activity Probe por shell

Com a referência ligada e os insumos da sessão preparados, use uma pasta de saída nova. A primeira execução cria o APK de teste com chave descartável. Passe o SHA impresso como terceiro argumento de `activity-probe.sh` para repetir com os mesmos bytes. O APK e o DEX podem ser preservados separadamente no CAS.

```sh
sh tests/differential/activity-probe.sh --installer "$ACTIVITY_INPUT"
sh tests/differential/wake-alarm.sh "$ALARM_LOGS"
sh tests/fixtures/framework-probe/build-queue.sh process
sh tests/fixtures/framework-probe/build-queue.sh alarm
sh tests/differential/session-companions.sh "$NEW_STORE" 'D SystemServerTiming: UpdateWatchdogTimeout' provision "$ACTIVITY_INPUT" "$SIGNED_SHA256"
```

Depois da instalação, use o mesmo ambiente e o mesmo APK assinado para testar o lançamento sem solicitar reinstalação.

```sh
sh tests/differential/session-companions.sh "$NEW_STORE" 'D SystemServerTiming: UpdateWatchdogTimeout' reopen "$ACTIVITY_INPUT" "$SIGNED_SHA256" launch
```

O supervisor extrai o certificado do APK verificado e passa apenas seu digest ao cliente de lançamento. O cliente usa UID shell, consulta o certificado no PackageManager e exige a Activity exportada no usuário 0. A aceitação do Intent pelo ActivityManager não comprova callbacks. Na referência, a opção `--installer` preserva o oráculo `am start -W` e repete a sequência completa por Binder após recusar um certificado errado.

Use `reopen` apenas para um ambiente já provisionado com keystore. O ambiente antigo sem /data/app permanece legível e não recebe migração implícita. Os dois argumentos finais selecionam a prova com o JNI do ADR 044. Sem eles a prova de AlarmManager preserva o ELF de referência e a negativa a relógios com despertar.

Confira `managed.stderr`, `installer.stdout` e `installer.stderr` no diretório indicado. A criação de sessão precede a gravação e o commit. O cliente exige a confirmação assíncrona do PackageInstaller com o pacote esperado. O ciclo da Activity no AVD é verificado separadamente por `events.expected`. Ainda falta executar esse ciclo no Aether.

Na instalação do Activity Probe o usuário ainda está bloqueado. Confira o pedido de criação DE, ambos os perfis, os rótulos e a ausência do estágio sob /data/app. Na reabertura exija CE e DE, a reconciliação adicional e o mesmo APK publicado. O campo após profileableFromShell em packages.list é longVersionCode (1). O SDK alvo 35 vem de CreateArgs, independente do valor usado pelo SELinuxMMAC.

### Processo da HOME no M05

O perfil de lançamento em sessão reaberta usa o mesmo APK e o cliente Binder da prova de instalação. Para gerar a biblioteca do filho com os insumos da prova de framework e do ART 0004, execute `sh tests/fixtures/framework-probe/build-queue.sh binder-activity target/differential/aet-030-alarm-upstream/assets-clock`. O resultado em `target/differential/framework-probe/libaether_activity_binder_pool.so` inclui o registro original de SharedMemory. O teste em m03 verifica o digest antes da execução. As bibliotecas de SystemServer e do instalador mantêm seus próprios digests.

Recompile o cliente de shell com `sh tests/differential/activity-probe.sh --installer DIRETORIO SHA256_DO_APK` em um diretório de prova que contenha o APK próprio assinado e o AVD verificado em execução. O cliente confere o certificado antes de consultar a Activity. Quando ela depende do desbloqueio, o cliente exige WaitResult da HOME sem timeout e com tempo válido. Consulta o estado do usuário com intervalo crescente até 1 s por até 45 s mais a última consulta e espera, sem renovar o prazo externo de 60 s. O contador e a duração dessa sondagem são custo do teste. A opção de diagnóstico `AETHER_TEST_OBSERVE_LATE_HOME=1` observa a HOME por até 50 s após a falha do cliente e preserva a reprovação.

Acompanhe `authority.stderr`, `managed.stderr` e `android-ui.{stdout,stderr}` no diretório da sessão. Correlacione o PID do pedido do ActivityManager com o processo que recebeu bindApplication. O attach da HOME não atende ao oráculo da Activity Probe. Consulte o [relato da prova](../../docs/engineering/primeira-activity.md).

O perfil binder-activity também chama o registro original de classes do HWUI quando carrega o Binder. Para reproduzir o inventário de dependências da HOME, na raiz do projeto, execute em uma shell com pipefail habilitado

```sh
. tests/fixtures/ndk.sh
python3 tests/fixtures/framework-probe/hwui.py "$ndk_bin/llvm-readelf" \
  target/m05-window-manager/layer-profile \
  target/differential/aet-030-alarm-upstream/assets-clock |
  diff -u tests/differential/activity-hwui.lock -
```

A lista restringe a publicação aos caminhos alcançáveis por DT_NEEDED, além da base já publicada. As bibliotecas continuam nos diretórios de origem. O catálogo de imagens fornece os hashes, a faixa RX e os limites de RELRO. O registro de Canvas configura a versão de compatibilidade antes da criação da Application. A prova de imagem e interação pertence ao M06.

A lista final contém 195 caminhos. A segunda raiz é libandroid.so, aberta dinamicamente pelo HWUI para AHardwareBuffer_fromHardwareBuffer. O vínculo de sistema de libcrypto.so usa a mesma [BoringSSL hospedada com verificação de integridade](#conscrypt-e-integridade-do-boringssl) do SystemServer. A execução 38bbf05f preserva o abort do controle com a biblioteca da imagem. O inventário não substitui a execução dos autotestes.

Para verificar a projeção com os dados de uma execução do perfil de lançamento da HOME com quatro APEX de funções e config_prop, use `python3 tests/differential/activity-home.py DIRETORIO_DA_EXECUCAO`. A prova usa clones APFS em uma pasta privada temporária e não escreve no snapshot original. Compara os sete JARs de framework, seus proprietários, modos e registros de montagem. Exige recusa de entrada ausente e duplicada, permissão adulterada e conteúdo alterado. Para ICU verifica a ausência, o link simbólico e a projeção com arquivo regular. Também verifica o clone isolado da área de configuração gráfica e rejeita alteração de um byte antes de publicar o manifesto. Este teste de composição independe da aprovação do lançamento.

A sonda de `socketpair.py` também duplica a ponta de recepção como em BitTube. Exige FD_CLOEXEC independente, O_NONBLOCK compartilhado entre os dois descritores da mesma ponta e independente na outra ponta. Fecha o original antes das provas de tráfego, transferência e encerramento. O teste do Parcel Binder e do relógio do compositor é separado.

Os dois perfis de `tests/differential/art-procfs.sh` (sem argumento e com `memory`) comparam também a consulta do PID próprio feita pelo ContentProviderHelper. A sonda exige o estado de um processo vivo, os quatro campos de Uid coerentes com getuid em status por PID e por self, e ENOENT para um PID inexistente. O caso com identidade Binder do sistema é exercitado na sessão hospedada.

Para distinguir os lançamentos consecutivos do Activity Probe, cada leitura de logcat começa no horário do aparelho antes da chamada, com fração de segundo. O arquivo both-launches.txt mantém PID, TID e horário das duas execuções para diagnóstico. Cada sequência continua comparada integralmente com events.expected.

Para diagnóstico exclusivo da HOME, execute a composição de lançamento com `AETHER_TEST_OBSERVE_LATE_HOME=1`. Se o WaitResult original já reprovou por timeout, o supervisor observa a saída do processo existente por até 40 segundos adicionais antes da revogação. A exceção original continua sendo propagada. Nenhum evento tardio conta como aprovação. O modo normal encerra a sessão assim que a prova falha.

### Buffers da HOME

Com a referência ligada, `sh tests/differential/graphics-buffer.sh` compila a sonda para API 35 e verifica a cópia pelo SHA-256. A sonda usa a combinação de uso da Surface por CPU com o consumidor BLAST. Exige recusa de conteúdo protegido com CPU, transferência pelo socket, ID estável e persistência dos pixels nos extremos após liberar o produtor. O stride é específico do provedor. Essa etapa cobre somente o Android de referência.

A comparação de `getMaxAcquiredBufferCount` integra `surface-layers.py`. As duas execuções usam o mesmo ELF. A prova compara a resposta do compositor com a referência e mantém as verificações de hierarquia e revogação.

No M3, `sh tests/differential/graphics-buffer-macos.sh` compara IOSurface local com memória compartilhada consumida em outro processo. O teste exige que o mapeamento compartilhado gravável seja recusado ao leitor e que os dois caminhos devolvam os extremos do padrão RGBA na leitura da textura Metal. O teste usa o mesmo padrão da sonda de Android. Não executa libui, HAL ou Binder.

### Observação de abertura no M05

Use `AETHER_TEST_ACTIVATION_TRACE=1` na invocação normal de `session-companions.sh`. O supervisor grava `activation.jsonl` no diretório da execução. Cada linha contém o instante monotônico do host e o fim da amostra. Quando o filho ainda está vivo, os contadores Darwin RUSAGE_INFO_V0 incluem tempos de CPU em ticks Mach, pageins, wakeups de pacote e de interrupção, memória residente e footprint físico em bytes. Para obter nanossegundos, multiplique a diferença dos ticks por `timebase[0] / timebase[1]` para o mesmo PID e start_ticks. Conserve as duas classes de wakeups separadas.

`managed.services.observed` marca a leitura do log pelo supervisor. O intervalo desde `managed.spawn` inclui o preparo do ART e o atraso de observação. `launch.prepare` marca o preparo do cliente de teste em um ambiente que já iniciou os serviços. `home.authorized` pertence à HOME da plataforma. Nenhum desses eventos substitui a execução de Application ou Activity. A coleta é opcional e não sonda periodicamente os processos. O log não contém picos entre amostras, custo agregado do ambiente ou tempos de filhos já encerrados.

A partir de `session.prepare`, o supervisor observa cada filho direto criado por `process` ao iniciar e antes da limpeza. Registra a coleta do código de saída e distingue pedido de término forçado de saída já observada. O início exclui build e validações anteriores do script. Para reproduzir a análise de uma falha, execute `python3 tests/differential/activation-report.py tasks/evidencias/030-activation-840b7276.jsonl`. O relatório recusa pares incompletos e mudanças de identidade ou base de tempo. A duração observada vai até a limpeza do supervisor, que pode ocorrer depois da saída. Uma espera concluída com SIGKILL não prova encerramento normal.

### Mapper de CPU da HOME

Com o AVD de referência ligado, execute `sh tests/differential/graphics-mapper.sh`. Para repetir apenas o lado hospedado use `sh tests/differential/graphics-mapper-host.sh`. A compilação usa NDK r28c API 35 e dois cabeçalhos do Android 15 r1 verificados por hash. Os objetos são carregados diretamente pela sonda, sem trocar o provedor do emulador. A comparação exige o mesmo binário, o mesmo mapper e a mesma saída. Os hashes do runner, do ELF e dos intervalos de memória restringem a execução hospedada.

A prova verifica importações independentes do mesmo recurso, tamanho, proteção, área, fechamento de fence recusada, referências de leitura simultâneas, ID e pixels após liberar o produtor. O ID é criado na alocação da sonda e não confere autorização. A prova do provedor original continua em `graphics-buffer.sh`. O AVD usa HIDL 3.0 de Ranchu. A sonda Stable C não atesta a descoberta de HAL pelo libui nem o transporte Binder de buffers.

A composição de lançamento requer `sh tests/fixtures/graphics-buffer/build-mapper.sh` antes da primeira execução. O modo `launch` projeta o ELF pelo caminho de busca da namespace sphal em /vendor/lib64/hw, acrescenta o fragmento VINTF de graphics-buffer e registra IAllocator com a identidade de sistema da HAL. A carga direta da sonda usa o mesmo arquivo no namespace padrão. Os dois caminhos exigem o mesmo digest e as mesmas faixas RX e RELRO. A composição não concede acesso de gravação ao volume do host.

A partir do [ADR 056](../../docs/decisions/decisoes.md#adr-056--preparação-interna-dos-dados-do-usuário-0), a execução com `launch` exige um ambiente de teste provisionado com o layout CE verificado pelo installd. Use a receita de provisionamento com raiz inédita. Uma cópia comum muda os inodes selados. A sessão anterior fica preservada. O modo de reabertura recusa a falta do layout antes de iniciar a HOME. Em falhas de preparação, conferir os registros do vold e do installd antes de qualquer repetição.

A prova de lançamento usa o PID admitido para o Activity Probe, separado de android:ui. Refaça o DEX do Framework Probe com `sh tests/fixtures/framework-probe/build.sh`. O modo do aplicativo entrega a sequência do Zygote a ActivityThread.main. O APK publicado pelo PackageManager é conferido antes e depois do clone APFS entregue ao worker. Compare `activity-events.txt` com `tests/fixtures/activity-probe/events.expected`. O teste `python3 tests/differential/activity-events-test.py` cobre apenas o leitor. Um START aceito sem os callbacks reprova a sessão.

### Consulta de display do Activity Probe

Para o recorte do [ADR 058](../../docs/decisions/decisoes.md#adr-058--consulta-do-display-egl-pelo-pré-carregamento-da-activity), preparar os dois lados antes de executar a receita de lançamento. Usar o NDK 29.0.14033849 e o ANGLE do SDK com os hashes do script. A compilação do ELF mostra dependências, alinhamento e regiões para comparar com art-images.tsv.

```sh
sh tests/fixtures/egl_probe/build.sh
sh tests/differential/host/angle_display.sh
sh tests/differential/host/angle_display.sh build
python3 tests/differential/host/angle_channel.py
```

A primeira prova do host exige renderer Metal e leitura RGBA 255,0,255,255. O segundo controle verifica fechamento sem cliente, pedido inválido e duas aquisições. Só a sessão integrada pode comprovar consumo por libEGL do Android.

O bootstrap do processo do APK usa a API pública de testes headless do Android. Confira a linha `framework: headless HardwareRenderer output disabled` em activity-probe.stderr. O teste do canal também exige recusa de comandos fora de ordem e a sequência de configuração, contexto ES 2, pbuffer, consulta do driver Metal e destruição. Em angle-display.stderr, D indica consulta do display, I indica inicialização, 0 a 3 selecionam configurações, a a d criam o contexto, p a s criam a superfície da configuração selecionada e M associa o contexto. U, S e X desfazem a associação e destroem a superfície e o contexto. EOF libera recursos residuais no provedor. Compare o estado de saída do provedor em activation.jsonl.

Para recuperar os intervalos do processo da Activity, execute `python3 tests/differential/activation-report.py tasks/evidencias/030-activation-e55ddd43.jsonl --activity`. Cada linha termina em uma observação de log e inclui memória no fim do intervalo, variações de CPU, pageins e wakeups quando disponíveis. Eventos capturados na mesma leitura podem ter amostras muito próximas. Rode `python3 tests/differential/activation-report-test.py` para conferir as rejeições de identidade, base de tempo e contadores. No canal Metal, os pedidos 4 a 7 consultam os atributos da configuração correspondente. A associação M devolve também os limites e as precisões de shader do contexto ES 2.

### GLES do aplicativo instalado

Para o recorte do [ADR 096](../../docs/decisions/decisoes.md#adr-096--egl-e-gles-do-aplicativo-sobre-angle), `sh tests/differential/extract-ndk.sh` copia da imagem as bibliotecas NDK de `ndk-libraries.lock`. `sh tests/differential/host/angle_display.sh stream` executa o driver do convidado contra o provedor, sem Android. Confere pixels de contextos GLES 2 e 3, camadas reaproveitadas, recusas, programas guardados e a morte do provedor. A linha `EGL: provider lost` é o controle dessa morte. A saída esperada termina em `gles stream: ok` e na contagem de programas.

### Encerramento do processo da Activity

Repetir a abertura com `AETHER_TEST_ACTIVATION_TRACE=1` e o argumento final `launch` de session-companions.sh. Usar o ambiente instalado da fixture, uma sessão de cada vez. Para o caso normal omitir AETHER_TEST_ACTIVITY_SHUTDOWN. Para os controles acrescentar `AETHER_TEST_ACTIVITY_SHUTDOWN=partial` ou `AETHER_TEST_ACTIVITY_SHUTDOWN=timeout`. O primeiro interrompe o processo admitido e aguarda a observação pelo ActivityManager. O segundo verifica a expiração real de 1 ms de espera pelo processo. Os controles não aprovam callbacks.

Executar `python3 tests/differential/activity-shutdown.py normal DIRETORIO/activation.jsonl` substituindo normal por partial ou timeout conforme o caso. O verificador confere o PID, a ordem, a retirada de prontidão e os estados dos filhos, inclusive as recusas e a revogação. A comparação das mensagens do APK e o resultado global de session-companions.sh são independentes. Preservar o código de saída de cada comando. [Evidência](../../tasks/evidencias/030-primeiro-processo.md)

### Consulta de codecs do StorageManagerService

Executar `sh tests/differential/extract-media-jni.sh` com a imagem ARM64 de 16 KiB de reference.lock. O script verifica o SHA-256 da imagem, lê a partição system em área temporária e confere os oito arquivos de media-jni.lock com art-images.tsv. Não substitui cópias divergentes. Executar session-companions.sh com `AETHER_TEST_MEDIA_JNI=1` para incluir os ELF apenas no perfil de áudio do SystemServer. Preservar a execução sem a variável como controle de ausência.

Conferir em managed.stderr a carga de libmedia_jni.so pelo nativeloader, a consulta a media.player e o resultado local de OMX e Codec2. Conferir o histórico de IVold e os erros da thread StorageManagerService separadamente. A ausência de provedores de codecs não prova capacidade de decodificação. Os hashes, as janelas RX e RELRO e os controles de execução do convidado continuam obrigatórios.

### Linha do tempo da reabertura

Para alinhar eventos de processos distintos, executar `python3 tests/differential/activation-report.py CAMINHO/activation.jsonl --timeline`. A origem é launch.prepare do supervisor de teste. Valores negativos mostram trabalho anterior à preparação do cliente. O relatório conserva apenas as observações da sessão, inclusive se ela falhar. Exige uma única solicitação e não estima callbacks ausentes. Para CPU, memória, pageins e wakeups utilizar o mesmo arquivo com `--activity`. Para os tempos de vida dos processos, omitir as duas opções. Não somar o tempo de CPU de um processo ao intervalo de relógio de outro.

### Repetição do ciclo completo do M05

Com o ambiente CE e a fixture assinada já provisionados conforme a receita anterior, a [execução 54c71b8c](../../tasks/evidencias/031-54c71b8c.log) usou o comando abaixo. A variável de mídia requer a extração descrita acima. Os caminhos e o digest identificam a instalação de teste local. Substituí-los juntos ao usar outra instalação autorizada.

```sh
AETHER_TEST_MEDIA_JNI=1 AETHER_TEST_ACTIVATION_TRACE=1 \
  sh tests/differential/session-companions.sh \
  target/differential/references/m05/activity_probe_credential_encrypted \
  'D SystemServerTiming: UpdateWatchdogTimeout' reopen \
  target/differential/activity-installer-unlock-030 \
  6b9df64ce8e58022776e63863c0fb9346b14afe7104dad0e6a68c90548a46826 launch
```

Guardar a saída do supervisor mesmo quando falhar. Usar o diretório de logs que ele imprime como `session`. A captura de referência do mesmo pacote e assinatura por am e Binder fica em `reference`. A comparação dos eventos e a retirada dos processos têm resultados independentes.

```sh
reference=target/differential/activity-installer-unlock-030
cmp tests/fixtures/activity-probe/events.expected "$session/activity-events.txt"
cmp "$reference/events.txt" "$session/activity-events.txt"
cmp "$reference/binder-events.txt" "$session/activity-events.txt"
python3 tests/differential/activity-shutdown.py normal "$session/activation.jsonl"
python3 tests/differential/activation-report.py "$session/activation.jsonl" --timeline
python3 tests/differential/activation-report.py "$session/activation.jsonl" --activity
```

### Separar abertura e manutenção no M05

Na instalação própria já reaberta com CE da AET-030, preservar o APK assinado e recompilar apenas o cliente shell com a toolchain da AET-027. Executar um cenário por vez. Substituir o volume e a pasta de referência pelos equivalentes locais verificados. O script gera uma pasta exclusiva e devolve o erro agregado dos serviços.

```sh
set -eu
. tests/fixtures/java-toolchain.sh
out=target/differential/activity-installer-qgk-030
ref=target/differential/activity-installer-unlock-030
mkdir -p "$out"
cp -n "$ref/activity-probe.apk" "$out/"
cmp "$ref/activity-probe.apk" "$out/activity-probe.apk"
"$javac" --release 11 -cp "$android_jar" -d "$out" tests/fixtures/framework-probe/InstallActivityProbe.java
"$d8" --min-api 35 --output "$out" "$out/InstallActivityProbe.class"
shasum -a 256 "$out/classes.dex" "$out/activity-probe.apk"
export AETHER_TEST_MEDIA_JNI=1 AETHER_TEST_ACTIVATION_TRACE=1
sh tests/differential/session-companions.sh target/differential/references/m05/activity_probe_credential_encrypted \
  'D SystemServerTiming: UpdateWatchdogTimeout' reopen "$out" \
  6b9df64ce8e58022776e63863c0fb9346b14afe7104dad0e6a68c90548a46826 launch-app
```

Trocar o último argumento por `observe-locked` para omitir o pedido de HOME. Para interrupção ou prazo, manter `launch-app` com `AETHER_TEST_ACTIVITY_SHUTDOWN=partial` ou `timeout`. O controle antigo usa `"$ref"` e `launch`, incluindo a manutenção. Conferir separadamente o código de saída da sessão e o supervisor.

```sh
python3 tests/differential/activity-shutdown-test.py
python3 tests/differential/activity-shutdown.py normal --app-only "$logs/activation.jsonl"
cmp tests/fixtures/activity-probe/events.expected "$logs/activity-events.txt"
cmp "$ref/events.txt" "$logs/activity-events.txt"
cmp "$ref/binder-events.txt" "$logs/activity-events.txt"
```

Usar a pasta emitida pelo script como `logs`. Substituir `normal` por `locked`, `partial` ou `timeout` nos controles negativos e omitir os três cmp nesses casos. Retirar `--app-only` somente no controle com manutenção. [Resultados](../../tasks/evidencias/030-qgk.md)

### AET-119 · HOME transitória

Usar exclusivamente uma instância descartável do AVD de referência, sem fixtures instaladas e sem outra gravação em curso. A primeira linha roda em terminal separado. Esperar a conclusão natural do boot. A instalação usa assinatura efêmera e mantém o launcher padrão. O APK do aplicativo é o mesmo da prova de sessão.

```sh
"$HOME/Library/Android/sdk/emulator/emulator" -avd Aether_API35_16K -port 5576 -read-only -no-snapshot -no-window -no-audio -no-boot-anim -gpu swiftshader_indirect
out=target/differential/home-119
sh tests/fixtures/home-probe/build.sh "$out"
python3 tests/differential/home-probe.py emulator-5576 "$out/home.apk" \
  target/differential/activity-installer-qgk-030/activity-probe.apk "$out/avd"
python3 tests/differential/home-report.py android "$out/avd/trace.txt"
adb -s emulator-5576 emu kill
```

Usar uma pasta nova a cada rodada. A prova depende do atrace sched am wm, da visibilidade dos candidatos no PackageManager e da presença do processo na amostra posterior ao destroy. A saída antes da amostra impede calcular sua memória. Para o Aether, reproduzir os dois perfis [sem manutenção](#separar-abertura-e-manutenção-no-m05) e passar cada JSONL ao relatório. Os comandos abaixo reavaliam as capturas preservadas.

```sh
python3 tests/differential/home-report.py normal tasks/evidencias/030-activation-badfa1ae.jsonl
python3 tests/differential/home-report.py locked tasks/evidencias/030-activation-297d785d.jsonl
python3 tests/differential/home-report-test.py
```

[Resultados e limitações](../../tasks/evidencias/119-home.md) · [Fontes e contratos](../../docs/research/home-window-manager.md)

### AET-119 · Série hospedada no Mac

Usar o Mac ARM64 de páginas de 16 KiB já preparado para AET-030, Android 15 r1,
a extração de media JNI e as duas capturas Android em activity-installer-unlock-030.
Recompilar FrameworkProbe com tests/fixtures/framework-probe/build.sh.
A HOME usa uma chave de teste efêmera. Fixar o hash assinado por campanha.
O cliente confere também a assinatura e o conteúdo contra o APK não assinado fixado.

```sh
. tests/fixtures/java-toolchain.sh
root=target/differential/home-ab-119
out=$root/client
marker='D SystemServerTiming: UpdateWatchdogTimeout'
probe=6b9df64ce8e58022776e63863c0fb9346b14afe7104dad0e6a68c90548a46826
test ! -e "$root/volume" && test ! -e "$out" || exit 1
mkdir -p "$root"
sh tests/fixtures/home-probe/build.sh "$out"
cp target/differential/activity-installer-unlock-030/activity-probe.apk "$out/"
"$javac" --release 11 -cp "$android_jar" -d "$out" tests/fixtures/framework-probe/InstallActivityProbe.java
"$d8" --min-api 35 --output "$out" "$out/InstallActivityProbe.class"
export AETHER_TEST_MEDIA_JNI=1 AETHER_TEST_ACTIVATION_TRACE=1
sh tests/differential/session-companions.sh "$root/volume" "$marker" provision target/differential/activity-installer-qgk-030 "$probe"
```

Só prosseguir após conferir o commit real do PackageInstaller para o Probe.
Registrar separadamente qualquer erro posterior de áudio. Em seguida instalar
a HOME uma única vez. A instalação usa o mesmo volume e outra identidade.

```sh
export AETHER_TEST_HOME_PROFILE=1
export AETHER_TEST_HOME_SHA256=$(shasum -a 256 "$out/home.apk" | cut -d' ' -f1)
sh tests/differential/session-companions.sh "$root/volume" "$marker" reopen "$out" "$probe" install-home
```

Conferir o commit de dev.aether.home e reabrir até concluir a primeira
gravação das preferências de usuário. Preservar os erros. Para exercitar a
candidata em uma sessão já preparada, executar o primeiro comando abaixo.
Para voltar ao controle, usar launch-app e AETHER_TEST_NO_MEDIA_METRICS=0
em nova sessão. Não alternar a autoridade de janelas durante uma sessão.

```sh
AETHER_TEST_NO_MEDIA_METRICS=1 sh tests/differential/session-companions.sh "$root/volume" "$marker" reopen "$out" "$probe" window
python3 tests/differential/home_campaign.py "$root/series.jsonl"
python3 tests/differential/home_campaign.py "$root/profile.jsonl" --profile
python3 tests/differential/home_results.py "$root/series.jsonl" "$root/results"
python3 tests/differential/home_results.py "$root/profile.jsonl" "$root/profiles"
python3 tests/differential/home_profile.py "$root/profile.jsonl" > "$root/timeline.html"
python3 tests/differential/home_campaign_test.py
```

O coletor grava cada sessão via evidence-run e exige um arquivo de série novo.
Seu exit 0 só indica que recolheu as tentativas. O analisador gera três TSV e
retorna 1 diante de qualquer sessão reprovada. Não encadear a geração da
timeline ao sucesso do Android. A opção --repeat registra em outro arquivo os
cinco estratos repetidos em 15 dez. O perfil pesado exige sample e libproc do
macOS. Não misturar seus tempos com a [série primária](../../tasks/evidencias/119-ab.md).

### Áudio sem dispositivo de saída no M05

No AVD dedicado verificado por reference.sh, rodar `sh tests/differential/audio-policy.sh no-output`. Este modo testa as duas APIs originais com DEVICE_NONE. Não seleciona nenhum dispositivo conectado. O cliente percorre os grupos reais e exige erro Java nas 27 entradas de [audio-none.expected](audio-none.expected). O script verifica no log do PID os 12 e 15 BAD_VALUE do JNI. O modo sem argumento preserva a prova de estratégias e callbacks.

No Mac, a sessão de abertura com parâmetros de áudio compara as mesmas entradas e exige também as repetições observadas na política hospedada. Para cada chamada sem saída, o Parcel deve estar completo, o dispositivo deve ser zero com conexão vazia e a resposta seguinte do nó 1 deve ser EX_ILLEGAL_ARGUMENT. Comparar separadamente os totais de BAD_VALUE dos dois métodos no JNI. Outra negativa, ausência, repetição extra, sucesso indevido ou valor diferente reprova o caso. O número de recusas continua em audio_reject. O código de saída incorpora o resultado do diferencial. Nenhuma execução anterior é reclassificada.

Depois da execução, rodar `python3 tests/differential/audio-none-test.py "$session"` com o diretório do ensaio. O teste altera cópias em memória dos registros e exige a rejeição de nove divergências. Manter a comparação dos sete eventos e o verificador independente de saída.

### Registro da política lógica em paralelo ao display

Usar o volume de teste provisionado da campanha HOME no mesmo Mac, o produto headless verificado e a build release pronta. A campanha reabre o volume em série e preserva as gravações. Cada lançamento usa evidence-run. Escolher um ledger novo a cada série.

```sh
python3 tests/differential/audio_campaign.py target/bench/qgk/audio-run.jsonl
python3 tests/differential/wallpaper_report.py --audio target/bench/qgk/audio-run.jsonl target/bench/qgk/policy-run
python3 tests/differential/storage_overlap.py target/bench/qgk/storage-run.tsv target/bench/qgk/audio-run.jsonl
```

A ordem é controle, concorrente, concorrente, controle. O controle aguarda a consulta ausente. Com AETHER_TEST_PREPARE_AUDIO=1 no perfil de Activity, a primeira consulta deve encontrar os serviços autorizados. Remover a variável restaura o controle. O relatório reprova campanha incompleta, falhas de contrato e lacunas de relógio. Uma recompilação continua na tabela bruta, fora das estatísticas. A análise da thread de armazenamento é independente do veredito funcional.

### Laboratório de abertura da AET-043 e AET-130

No mesmo Mac com o volume de teste provisionado da campanha de HOME e o APK assinado fixado em home_campaign.APK, usar prefixo de saída novo e guardar as execuções pelo evidence-run. O script exige o cliente em target/differential/home-ab-119/client. A seleção do AVD usa exclusivamente reference.sh. Não iniciar se o AVD dedicado estiver em uso. Não habilitar snapshots na referência fixada.

```sh
python3 tests/differential/startup_lab_test.py
python3 tests/differential/startup_lab.py target/bench/avd-run.jsonl --avd --pairs 5
python3 tests/differential/startup_lab.py target/bench/mac-run.jsonl --pairs 2
python3 tests/differential/startup_lab.py target/bench/stats.tsv --summarize target/bench/avd-run.jsonl target/bench/mac-run.jsonl
python3 tests/differential/startup_breakdown.py target/bench/stages target/bench/mac-run.jsonl
```

A série Android instala e remove somente o Probe próprio. O primeiro lançamento do par força o fechamento do processo anterior. O segundo exige o mesmo PID. A série Aether reabre o volume em processos novos e intercala as duas HOMEs em ABBA. As configurações persistentes precisam manter o hash. Não executar simultaneamente sobre o volume. O relatório de estatística é independente do código de saída da campanha. Conferir ambos e guardar os JSONL inclusive em falha. O extrator detalhado requer os diretórios locais referenciados em cada linha. [Resultados e fronteiras](../../tasks/evidencias/130-lab/README.md).

### AET-130 · Abertura direta no volume provisionado

No Mac ARM64 do laboratório usar o volume privado com o Activity Probe já instalado e o cliente verificado da AET-030. Executar em série. O estado persiste entre chamadas. O nome de saída deve ser novo. Para reconstruir as revisões experimentais usar os commits registrados no [laboratório](../../tasks/evidencias/130-lab/README.md). Os DEX e a variante de JNI são artefatos locais com hashes fixados. O segundo comando requer LIEF 0.17.6 no ambiente Python de preparação. A referência não requer LIEF.

```sh
sh tests/fixtures/framework-probe/build-direct.sh
PYTHONPATH=target/bench/stage2/elf-tools python3 tests/fixtures/system-server/local_codecs.py
cargo test --release --locked --features keystore --test differential --no-run
caffeinate -i env AETHER_TEST_FIRST_USE=1 AETHER_TEST_LOCAL_CODECS=1 \
  python3 tests/differential/startup_lab.py target/direct-local.jsonl --pairs 2 \
  --direct target/differential/references/m05/activity_probe_credential_encrypted target/differential/activity-installer-qgk-030
```

Em modo direto cada repetição executa um comando. Para a referência remota retirar AETHER_TEST_LOCAL_CODECS e mudar o nome de saída. Retirar AETHER_TEST_FIRST_USE para medir sem o observador Binder. Conservar os resultados com falha. Uma sessão sem retirada de prontidão não tem intervalo final para startup_breakdown.py. Comparar os controles originais de HOME no volume próprio. Não misturar tempos com instalação, recompilação ou restauração de outro volume.

Após a inclusão de SyncFence no perfil de Activity, reconstruir o filho com
`sh tests/fixtures/framework-probe/build-queue.sh binder-activity target/differential/aet-030-alarm-upstream/assets-clock`.
O SHA-256 esperado é `b575847fa013759248ab77b179deaa6a97f3e4e8b8f79b0d619fe81f173d624e`.
O veredicto direto também exige ausência de falha de entrega da conclusão, morte de android.anim e exceção de layout. [Transações sem buffer](../../tasks/119-substituicao-seletiva-componentes.md#conclusão-sem-buffer).

### Admissão do armazenamento no lançamento protegido

O perfil `direct` exige que o supervisor receba pelo canal privado do IVold a preparação CE do usuário 0 depois de reset e reposição do usuário. Essa confirmação é consumível uma única vez e termina com a geração. O shell verifica o certificado, a inelegibilidade enquanto bloqueado, a resposta do ActivityManager e a resolução normal no PackageManager. A Activity de controle `window` com `AETHER_TEST_WINDOW_BARRIER=1` espera a mesma fila de StorageManagerService antes de abrir, deixando a transição de boot a cargo da própria HOME. Sem essa variável permanece o controle anterior.

Após compilar o DEX direto e o driver release, usar o comando do laboratório acima para o volume provisionado. Para os ensaios individuais, com a mesma instalação descartável e o mesmo cliente da série, executar na raiz do checkout

```sh
export AETHER_TEST_MEDIA_JNI=1 AETHER_TEST_ACTIVATION_TRACE=1 AETHER_TEST_NO_WALLPAPER=1
export AETHER_TEST_PREPARE_AUDIO=1 AETHER_TEST_NO_MEDIA_METRICS=1 AETHER_TEST_LOCAL_CODECS=1
sh tests/differential/session-companions.sh target/differential/m05-close-b \
  'D SystemServerTiming: UpdateWatchdogTimeout' reopen target/differential/activity-installer-qgk-030 \
  6b9df64ce8e58022776e63863c0fb9346b14afe7104dad0e6a68c90548a46826 direct
```

Verificar a trilha com `python3 tests/differential/activity-shutdown.py normal "$logs/activation.jsonl" --app-only --home direct`. Para os controles, repetir com `AETHER_TEST_ACTIVITY_SHUTDOWN=partial` ou `timeout` e usar o nome correspondente no verificador. Para observar a negativa sem disparar boot, usar `observe-locked` no lugar de `direct`, sem a variável de interrupção, e verificar com `locked --app-only` e o caminho da trilha.

Em volume descartável `m05-close-*` apenas, repetir o comando direto com `AETHER_TEST_LATE_RESET=1` para pedir resetUser(0) após destroy e a gravação do usuário. Exigir saída não zero da sessão, recusa IVold de código 4 com exceção -5 e retirada antes da parada do SystemServer. O verificador independente `python3 tests/differential/activity-shutdown.py reset "$logs/activation.jsonl" --app-only --home direct` deve passar e o perfil normal deve recusar essa trilha. Reabrir sem a variável, conferir a custódia, nova preparação, os sete eventos e a retirada normal. O controle não testa montagem de armazenamento emulado.

### Janela interativa das fixtures assinadas

No build com keystore, `aether install <caminho.apk>` copia os bytes reconhecidos por signed.lock para um diretório privado, registra o pacote e prepara o usuário. Uma instalação existente nunca é substituída. Use `aether run counter` ou `aether run dev.aether.probes.counter` para reabrir o mesmo volume. O nome curto aceita maiúsculas. A resolução ignora volumes das baterias diferenciais. Instalação e execução exigem o checkout provisionado.

Com `aether run ./counter.apk`, a mesma cadeia de admissão usa um volume temporário exclusivo. É possível renomear o arquivo. Para caminhos sem extensão que coincidem com um nome curto ou pacote, inclua `./`. O supervisor preserva os logs de diagnóstico fora do volume. Encerramento forçado do supervisor pode deixar resíduos. O comando de baixo nível abaixo continua disponível para volumes explícitos do laboratório.

No laboratório provisionado da [prévia](../../tasks/evidencias/069-hello-host.md), preparar também os registros JNI do perfil visual. O servidor usa a receita do WindowManager com o registro original de VelocityTracker após o carregamento do runtime. O worker tem seus próprios IDs de MotionEvent e KeyEvent. Preservar os artefatos headless.

```sh
libs=target/differential/aet-030-alarm-upstream/assets-clock
sh tests/fixtures/framework-probe/build-queue.sh binder-visual-worker "$libs"
python3 tests/differential/link-window-manager.py target/differential/framework-probe/libandroid_servers-visual.so --audio-policy "$libs" --visual
sh tests/fixtures/framework-probe/build-direct.sh visual
target/release/aether activity run m06-counter-ba0a56b8ac target/differential/visual-probes/ref-m05-close4/counter.apk --hold 20
```

Conferir [origem dos quadros e entrada](../../tasks/evidencias/033-counter-host.md) nos logs de cada sessão. A confirmação de finish e a sobrevivência do WindowAnimator são verificações distintas.

O SystemServer da sessão visual usa os arquivos originais [Virtual.kcm](https://android.googlesource.com/platform/frameworks/base/+/refs/tags/android-15.0.0_r1/data/keyboards/Virtual.kcm) e [Generic.kl](https://android.googlesource.com/platform/frameworks/base/+/refs/tags/android-15.0.0_r1/data/keyboards/Generic.kl) do Android 15 r1. No checkout AOSP, preparar o CAS com `python3 tests/fixtures/framework-probe/keyboard.py "$AOSP/frameworks/base/data/keyboards"` na raiz do Aether. O manifesto fixa hashes e comprimentos. A publicação somente leitura fica restrita ao servidor visual. A resolução de teclas continua em Keyboard.cpp e KeyCharacterMap do Android, com dados Apache-2.0. O mapeamento de leitura sequencial usa MADV_SEQUENTIAL no Darwin dentro das páginas do convidado.

Para o controle de teclado no laboratório, prefixar apenas a execução do Input com `AETHER_LAB_KEY_SEQUENCE=input.apk`. O título identifica a sequência sintética local. O controle envia NSEvent à própria janela e não usa acessibilidade nem envia teclas para outro processo. Conferir quadro, texto, seleção e encerramento separadamente. Uma execução sem a variável deve receber apenas eventos normais do AppKit.

### Diagnóstico visual do M06

- Para mudar os oráculos, rode `python3 tests/differential/visual_replay.py`. Reavalia os registros locais de Hello, Counter, Input, teclado e Layout da última bateria que contém esses cenários. Dois executores, uma compilação por ferramenta, sem abrir janela. Use `--only layout`, `--jobs 1`, `--batch AAAAMMDD-HHMMSS-id` ou `--output caminho-novo` para persistir os diagnósticos em vez de usar temporários. Os arquivos da gravação permanecem intactos. Casos sem aprovação, com sessão ausente ou de outro aplicativo não fornecem uma nova aprovação.
- Para validar a CLI use `./target/release/aether test m06 --only v6-public --only v6-temporary`. O primeiro usa o Counter instalado. O segundo usa o APK assinado pelo caminho, confere instalação, preparação, abertura e retirada. Evite outra abertura temporária simultânea nesse workspace durante o inventário de limpeza. Para reavaliar somente as evidências após a coleta use `verify_temporary((path / "stdout.log").read_text(), path)` em m06_suite.py com a pasta v6-temporary. Esse replay não substitui a confirmação ao vivo da remoção do volume.
- Para cobertura da camada sem Android, use `./target/release/aether test m06 --only v6-resize`. Para interagir com o APK, use `--only v6-layout` ou `--only v6-counter`. Os casos que disputam foco são sequenciais. Os casos de duas instâncias exigem sobreposição e restauram o foco somente depois da saída da segunda janela.
- Uma reanálise não comprova mudanças no runtime. Teste o conjunto das alterações no próximo ponto de consolidação, mantendo M00, M05 e M06 completos.

## Referência de prioridade por thread (AET-169 G10.3ag)

A [referência MediaCodec Vorbis](../../tasks/evidencias/153/extracao-pacotes.md#fronteira-do-decoder-sdk-mediacodec--planejamento-2112) usa `python3 -B tasks/evidencias/153/codec_reference.py` no AVD dedicado API35, após a coleta host fixada. Decodifica os sete Ogg do extrator no codec software, confere EOS/flush e PCM do próprio APK, compara prefixos e comprimentos sem reprodução. Controles `python3 -B tasks/evidencias/153/codec_reference_test.py`. O lado Aether permanece pendente.

O [controle E6 Shell](../../tasks/evidencias/157/power-denial.md) usa `sh tests/fixtures/session-properties/build.sh power-denial` e `python3 -B tasks/evidencias/157/power_denial.py`. O ELF diagnóstico fixado é admitido só no runner-diagnostics; domínio de propriedades próprio e manager original, status0x24, área própria igual e retirada. O probe comum e a referência AVD usam o pin original.

O [controle E6 de interrupção e reabertura](../../tasks/evidencias/157/power-denial.md#e6--interrupção-viva-e-reabertura-planejamento-2112) usa `python3 -B tasks/evidencias/169/services_activity.py hosted --variant denials --shutdown-interrupt-control`. Volume LAB novo, APK R6b fixado, S e marcador AppOps original, SIGKILL somente do managed próprio e ausência de publicação powerctl. Exige exit1 esperado, retirada integral, reabertura do mesmo volume com oito consultas, custódia e drain normal. Parsers `session_shutdown_test.py` e `services_activity_test.py`.

A [prova E4](../../tasks/evidencias/157/power-denial.md#e4--drenagem-com-contador-binder-e-estado-do-app-planejamento-2112) usa `python3 -B tasks/evidencias/157/drain_count.py` com o volume LAB R6b explicitamente fixado e já reaberto. Verifica drain, inventário, app, custódia, retirada, final único de contador Binder e tráfego app/SystemServer nos dois sentidos. Contagem cobre a sessão inteira. Requer os insumos locais fixados. A opção `--denial-wire` executa [R6c](../../tasks/evidencias/169/consumidores-g10.md#r6c--parcel-das-recusas-próprias-planejamento-2112), captura somente os três códigos próprios de Location/DropBox/UsageStats, verifica seis pares de argumentos e respostas, além dos oráculos E4. A opção `--appops-wire` acrescenta as duas consultas próprias G7.5b op43/UID/pacote fixados, modo default3 e packages.list conferido; oito pares. Parser `denials_wire_test.py`.

O [controle de recuperação PM](../../tasks/evidencias/149/recuperacao-pm.md) usa `python3 -B tasks/evidencias/169/services_activity.py hosted --variant denials --recovery-control` com APK/DEX R6b fixados. Cria novo volume LAB próprio, prepara, estágio ignorado restrito ao próprio lote interrompe as restrições seladas pela transição de nomes e relança o SystemServer original. Exige mensagem de recuperação, consultas SDK, commit, custódia e retirada. Teste arquivado `cargo test --features counter-audit --lib archived_counter_recovery_is_authentic_and_admitted -- --ignored --nocapture` é read-only do exemplar Counter preservado e depende de artefatos locais.

A [referência R6](../../tasks/evidencias/169/consumidores-g10.md#r6--fronteiras-de-consultas-sem-permissão-locationdropboxusagestats-planejamento-2112) usa `python3 -B tasks/evidencias/169/denials_reference.py` com AVD dedicado API35. Instrumentation própria sem permissões verifica Location/DropBox recusados e UsageStats vazio com app-op próprio negado em duas rodadas, scanner de fatal e remoção. Parser `denials_reference_test.py`. [R6b](../../tasks/evidencias/169/consumidores-g10.md#r6b--planejamento-de-comparação-histórica-com-o-mesmo-apk-2112) usa o mesmo executor próprio R5 com `--variant denials` em ambos os ambientes e pinos separados. O catálogo/QuickCore permanece pendente.

A [referência R5](../../tasks/evidencias/169/consumidores-g10.md#r5--consumidor-próprio-histórico-de-consultas-sdk-sem-janela-host-planejamento-2112) compara o mesmo ActivityProbe próprio target35 no AVD dedicado e no SystemServer histórico. O build unsigned reproduzível, APK assinado e DEX preflight têm pins independentes. O executor `python3 -B tasks/evidencias/169/services_activity.py reference` exige AVD dedicado ativo. `hosted --query-capture` usa volume próprio novo, preparo, ciclo de Activity, cinco consultas SDK, verificação de custódia/retirada/fatal e capturas restritas ao principal próprio. O parser local `services_activity_test.py` verifica resultado, admissão LAB específica e dez pares de wire sem objetos. Consultar pins/receita na evidência. Sem publicação QuickCore.

A [referência Notification R1](../../tasks/evidencias/169/consumidores-g10.md#notification--r1-consulta-do-próprio-pacote-planejamento-2112) executa `python3 -B tasks/evidencias/169/notification_reference.py` no AVD dedicado API35 conferido. Instala e remove apenas a fixture própria target35, consulta permissão, importância e canais duas vezes com POST_NOTIFICATIONS negada. Sem postar, criar canal ou conceder permissão. Parser local `python3 -B tasks/evidencias/169/notification_reference_test.py`. O lado Aether continua pendente.

O contrato independente [UiMode R1](../../tasks/evidencias/169/uimode-g10.md) usa o AVD dedicado API 35 já conferido e `python3 -B tasks/evidencias/169/uimode_reference.py`. Instala, instrumenta e remove somente a fixture própria. Sem alterar settings, abrir Activity ou utilizar tela. `python3 -B tasks/evidencias/169/uimode_reference_test.py` verifica o relatório offline. Coleta SDK, não captura de Parcel.

Com o AVD dedicado ativo e conferido por `sh tests/differential/reference.sh check --hashes`, executar `python3 -B tasks/evidencias/169/priority_reference.py`. O coletor compila um APK independente sem permissões para API 35. Usa instrumentação do próprio pacote e recusa instalação preexistente. Exige nice 0 → −2 → 0 na mesma HandlerThread e restauração do estado da criadora. Exige também 1, 9, 10, 13, 16 e 19 com volta a 0, 10 → −2 e as prioridades Java 1 a 4, sem mudança de grupo. Na referência G10.3ah a filha Java criada após Process.setThreadPriority conserva prioridade Java 5 e nice 0. Após Thread.setPriority(6) da mesma criadora, a outra filha recebe prioridade 6 e nice −2. O coletor compara os dois pares e registra os cgroups observados. O processo não necessita de root. O caso remove a instalação ao finalizar. O resultado do Android não aprova o escalonamento no Aether. Revalidar o leitor com `python3 -B tasks/evidencias/169/priority_reference_test.py`.

G10.3ai exige também o NDK r28c. O mesmo APK carrega uma biblioteca própria ARM64 de 16 KiB. Após os dois pedidos e a restauração, cria uma pthread Bionic com atributos padrão e a recolhe com pthread_join. Cada filha lê UID, TID, nice e classe antes de qualquer attach ao ART. A hipótese é nice −2, −2 e 0 em SCHED_OTHER, sem herdar uma autorização no host. Qualquer divergência reprova o controle e requer investigação. Preservar o APK alinhado pelo hash de identity.stdout e as observações em priority/probe.stdout. As versões anteriores do APK não produzem essas três linhas.

## Retorno após abertura de Activity opaca (G12.4al)

Com o AVD dedicado ativo e verificado por sh tests/differential/reference.sh check --hashes, executar python3 -B tasks/evidencias/169/lifecycle_reference.py. O APK próprio sem permissões usa apenas duas instâncias na mesma tarefa. O roteiro coleta o primeiro frame submetido de cada uma, pausa, parada, salvamento e retorno à instância anterior. O controle recusa troca de identidade, callbacks fora de ordem e término parcial. Conferir em lifecycle/probe.stdout. O APK é removido ao fim.

## Instalação inativa e bibliotecas Java opcionais (AET-062)

Com o build CLI verificado e artefatos do perfil r1 preparados, execute `python3 -B tasks/evidencias/062/library_cases.py <binário-aether>`. O roteiro gera APKs próprios API 35 assinados, prova a ausência das bibliotecas opcionais solicitadas pelo caso positivo, confere a instalação parada e a identidade com `install --verify`, e registra recusas de obrigatoriedade, biblioteca declarada no produto, propriedade e produtor. As evidências seguem a retenção de `target/differential/aet-169`. O volume próprio instalado permanece disponível para as provas de identidade. O catálogo externo pinado tem a prova seletiva `python3 -B tasks/evidencias/062/catalog_installation.py <binário-aether> opencalc`; uma instalação preexistente é preservada. Nenhum destes controles abre uma sessão ou inicia o APK. A prova de confinamento e a execução diferencial permanecem independentes. [Matriz](../../tasks/evidencias/062/bibliotecas-opcionais-plano.md).

Com o AVD dedicado ativo e exclusivo, compare os mesmos APKs de fixture pelo roteiro `python3 -B tasks/evidencias/062/library_reference.py <aet062-library-fixture-do-lote>`. Registra a referência e o inventário antes de instalar e consulta o estado parado e a resolução Java por `dumpsys package`. O caso obrigatório exige a recusa específica de biblioteca ausente. O caso opcional presente será bloqueado se a referência não tiver a biblioteca e, se a tiver, exige o caminho do JAR resolvido. O roteiro remove ao fim somente os próprios pacotes gerados pelo lote.

Para a regressão seletiva 3D sobre as instalações próprias preservadas nos builds 91–94 e os candidatos inativos Notes/OpenCalc, execute `python3 -B tasks/evidencias/062/stopped_proof_cases.py <binário-aether>`. A prova reabre identidades e diagnósticos, compara o conteúdo dos volumes antes/depois e exige a recusa de diretório `.aet` próprio. Não há alteração de APK/volume nem execução. Exige os volumes específicos da campanha já preservados; a suite gera os próprios APKs novos somente pelos roteiros anteriores.

O [inventário de importação do adaptador](../../tasks/evidencias/157/qualidade-c.md#recorte-c-de-instrumentação--entradas-runtime-na-inicialização-do-adaptador-planejamento-2112) usa `python3 -B tests/support/session_inputs.py hosted`, `python3 -B tests/support/session_inputs.py lab` e `python3 -B tests/support/session_inputs_test.py`. Observa caminhos sob tests durante a inicialização do módulo, sem iniciar boot.

O [oráculo estático AET-156](../../tasks/156-binder-jni-canonico.md#recorte-c-de-2112--oráculo-estático-entre-integrações-do-mesmo-papel) tem controles ELF próprios NDK r28c em `python3 -B tests/differential/single_owner_test.py`. A execução real do oráculo usa o fechamento do build 52, detecta candidatos por nome-base e mantém integrações de outros papéis fora da resolução comum.

A [coleta JNI própria AET-156](../../tasks/156-binder-jni-canonico.md#recorte-c-de-2112--inventário-observado-de-tentativas-registernatives-no-art-próprio) usa `python3 -B tasks/evidencias/156/jni_inventory_test.py` e `python3 -B tasks/evidencias/157/drain_count.py --jni-inventory`. Flag exclusiva do runner diagnóstico da fixture R6b fixada e volume próprio; VLOG original de tentativas, PID/TID, contextos OnLoad e inventário. O resultado não determina endereços de funções ou donos efetivos.

O [controle de redução de registros canônicos AET-156](../../tasks/156-binder-jni-canonico.md#recorte-c-de-2112--retirar-registros-originais-redundantes-no-perfil-canônico-planejamento) usa `python3 -B tasks/evidencias/157/drain_count.py --jni-startreg-control` com o volume próprio existente e baseline fixada. Exige conjuntos idênticos, menos re-registros, ausência dos três OnLoad redundantes, retirada dos onze métodos originais Process/OverlayProperties do contexto servers e preservação dos overrides. Para recursos legados em snapshot atualizado, `framework-probe.py --side aether --asset-manager-hosted --assets DIRETORIO --logs DIRETORIO_NOVO` projeta os pins originais de `src/core/app/activity/framework_properties.lock` num clone próprio quando necessário; fonte compartilhada preservada. Parser/controle `jni_inventory_test.py` e `framework_properties_test.py`. O launcher canônico I4 é reproduzido por `sh tests/fixtures/framework-probe/build-queue.sh system-server-canonical` e `src/subsystems/android/runtime/native/build.sh server`; o controle JNI exige os sete registros originais Process antes do retorno de JNI_OnLoad e os sete hosted depois, no mesmo fio. O recorte Debug compara a leitura própria `getMemInfo` array26 e recusa de array curto, e preserva o resultado boolean de `getMemoryInfo` por PID próprio; false não é PSS medido.

## Ambientes e política

`python3 tests/differential/environment_campaign.py [caso...]` cobre a AET-076, a AET-082 e a AET-083 em HOME temporário, com a State Probe. Abre janelas e espera o Mac ocioso. Sem argumentos, roda todos os casos.

`python3 tests/differential/launch_campaign.py [caso...]` cobre a AET-078 e a AET-079 pelo Launch Services, com bundles temporários de identificador próprio.

`python3 tests/differential/admission_campaign.py` cobre a AET-062: um app próprio fora do registro ataca o Mac por chamadas diretas e por Java, o sandbox do macOS confirma cada negativa e o teto de memória encerra só o app.
