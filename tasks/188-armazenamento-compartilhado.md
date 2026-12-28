# AET-188 — Armazenamento compartilhado

**Marco:** M07 · **Estado:** Concluída em 23/12/2026 · **Depende de:** AET-172, AET-182 · **Destrava:** Markor, Fossify Gallery e File Manager na [AET-154](154-catalogo-de-compatibilidade.md)

## Problema

O Aether diz a todo app que o armazenamento principal foi removido. Markor não acha a pasta de notas, o File Manager não tem o que listar e o Gallery não tem fotos. `mkdir` em `/sdcard` responde `ENOENT`.

## Fatos

| Fato | Fonte |
| --- | --- |
| Os três apps pedem `MANAGE_EXTERNAL_STORAGE` | `aapt2 dump badging` dos APKs em `target/compat` |
| No r1 o volume é `emulated;0`, montado em `/storage/emulated/0`. `/sdcard` leva a `/storage/self/primary` | Emulador de 16 KiB, `dumpsys mount`, 22/12/2026 |
| É FUSE. O modo é fixo, 2770 nas pastas, com grupo `media_rw` e rótulo `u:object_r:fuse:s0`. `chmod` não muda nada | `ls -laZ`, `stat -f` tipo `65735546` |
| `Android/data`, `Android/media` e `Android/obb` têm modo 2771, uma pasta por app | Idem |
| Cada `.aet` tem o próprio volume. O `media/0` dele não é compartilhado, e `prepared_ce` exige que esteja vazio | `installd/layout.rs`, `visual/container.rs` |
| O worker só grava nas pastas privadas do app. O confinamento é fixado na partida | `app_worker.rs`, `profile` |
| O app-op 92 responde sempre `MODE_DEFAULT` | `facades/app_ops.rs` |

## Desenho

Decisão no [ADR 097](../docs/decisions/decisoes.md#adr-097--armazenamento-compartilhado-em-pasta-do-aether).

| Parte | Mudança | Dono |
| --- | --- | --- |
| Pasta | `Aether/Storage/0`, modo 0700, com as pastas padrão do Android. Criada na primeira abertura | `core/app/activity` |
| Volume | Segunda raiz do volume do convidado, com identidade calculada em vez de gravada. Um arquivo posto pelo Finder aparece sem preparo | `linux/descriptors/volume.rs` |
| Caminhos | `/storage/emulated/0`, `/sdcard` e `/storage/self/primary` | Idem |
| Sem o acesso | Só `Android/{data,media,obb}/<pacote>` | Volume e confinamento |
| Com o acesso | A pasta inteira, menos `Android/{data,obb}` de outros apps | Volume e confinamento |
| Acesso especial | `MANAGE_EXTERNAL_STORAGE` como o alarme exato: nunca há aviso, `checkPermission` nega, o app-op 92 responde | `permissions/requests.rs`, `facades/app_ops.rs` |
| Serviço | `getVolumeList` devolve o volume montado e `mkdirs` cria as pastas do próprio app | `activity/authority/storage.rs` |
| Settings e CLI | Interruptor "Todos os arquivos", com o aviso de que vale ao reabrir | AET-182 |

A concessão vale na próxima abertura, porque o sandbox do Mac é fixado na partida do processo. Até lá `isExternalStorageManager` continua falso, então o app não recebe uma promessa que o arquivo nega.

## Fora deste recorte

- `MediaStore` e os acessos `READ_MEDIA_*`. O Gallery precisa deles e a [AET-193](193-provedor-de-midia.md) os atende.
- Criar arquivos em `Download` ou `Documents` sem o acesso. No r1 o provedor de mídia registra o dono de cada arquivo.
- `ACTION_OPEN_DOCUMENT_TREE` e cartão removível.

## Controles negativos

Pasta de outro app, `..`, link simbólico para fora, app sem o acesso, `chmod` sem efeito, escrita com o processo confinado fora da pasta e desinstalação que apaga só `Android/*/<pacote>`.

## Critérios de conclusão

- [x] Volume com identidade calculada, com testes locais dos controles negativos.
- [x] Confinamento do worker por acesso concedido, com teste de leitura e escrita negadas.
- [x] `getVolumeList`, `mkdirs` e o app-op 92 conforme o r1.
- [x] Acesso concedido, negado e redefinido pela CLI, na mesma instalação ([prova](#alternar-o-acesso-na-mesma-instalação)).
- [x] O mesmo pelo Aether Settings, com janela. Em 22/12/2026, "Allow" e "Don't allow" em All Files mudaram `isExternalStorageManager` e a listagem da raiz na abertura seguinte.
- [x] Fixture própria comparada com o Android de referência. As divergências estão na [seção da Storage Probe](#storage-probe-no-android-e-no-aether).
- [x] Desinstalação remove as pastas do app e preserva o resto.
- [x] Markor, Fossify Gallery e File Manager leem e gravam na pasta, com janela. Em 23/12/2026, o Markor abriu o texto editado no File Manager (activity-03cff386) e o File Manager mostrou a foto salva pelo Gallery (activity-45669e90).
- [x] M00 no encerramento do marco. Aprovada em 23/12/2026 ([matriz de encerramento](149-confinamento-hospedado.md#matriz-de-encerramento-do-m07--23122026)).

## Resultado em 22/12/2026

Implementado do volume ao Settings, com os três apps provados em janela. Falta a M00.

| Prova | Resultado |
| --- | --- |
| Volume com identidade calculada, apelidos, `..`, link, pasta alheia, `chmod`, `rename` entre volumes | Testes locais aprovados |
| Processo confinado, com e sem o acesso, lendo e gravando pelo caminho do Mac | `a_confined_worker_reaches_only_its_part_of_the_shared_storage` aprovado. É um teste `ignored`, porque cria cópias confinadas do binário |
| `getVolumeList` | Mesmos campos do Android de referência, capturados com `service call mount 30` |
| Suíte `keystore` | 1183 aprovados, 2 falhas e 19 ignorados (`run-20261222-191617.JHoGug7v`) |

As duas falhas: um teste novo dependia da `umask`, que outro teste muda em paralelo, e foi corrigido. `only_a_complete_matching_receipt_can_advance_the_display` espera o fim de um canal e é da família intermitente conhecida. Repetida depois da correção, a suíte passou inteira: 1185 aprovados, 0 falhas e 19 ignorados (`run-20261222-191916.bRYQXGPT`).

**Passagem sem leitura.** Abrir uma pasta com `O_RDONLY` exigiria deixar o app listar os nomes dela. As pastas de passagem são abertas com `O_SEARCH`, que o sandbox aceita só com a regra de metadados.

**Settings.** "All Files" é uma categoria separada de "Files". Liberar uma não libera a outra.

**Pendente.** Efeito nos apps que hoje recebem o volume removido, porque todos passam a ver o volume montado. Repetir os quatro apps Perfect.

## Primeira abertura dos três apps

Com a tela do Mac bloqueada, a sessão vai até o primeiro quadro e é revogada. Isso não aprova nenhum app, mas mostra o que eles pedem. O armazenamento foi semeado com uma foto, uma nota e um texto, e o acesso a todos os arquivos foi liberado antes de abrir (`app_flow.py --storage --decide allow`).

| App | Observado |
| --- | --- |
| File Manager | Encerrava com NullPointerException: pedia o serviço `storagestats`, que não existia. Com o serviço, segue sem exceção |
| Gallery | Sem exceção |
| Markor | Encerrava ao abrir a pasta: `FileObserver` não tinha JNI registrado no processo do app. Com o registro, segue sem exceção fatal |

**Espaço do armazenamento.** `storagestats` responde total e livre, como o [StorageStatsService](https://android.googlesource.com/platform/frameworks/base/+/android-15.0.0_r1/services/usage/java/com/android/server/usage/StorageStatsService.java) do r1, sem permissão. O total usa o arredondamento de `FileUtils.roundStorageSize`. No Android de referência, `service call storagestats 3` deu 8.000.000.000. Quanto cada app ocupa ainda não é respondido.

**Defeito corrigido.** O `statfs` do volume devolvia os números do emulador em que a imagem foi capturada. Agora devolve o espaço do disco do Mac.

Suíte: 0 falhas (`run-20261222-194226.ZEHgB0Yp`).

## Alternar o acesso na mesma instalação

22/12/2026, QuickCore, Storage Probe em HOME descartável, uma abertura depois de cada escolha.

| `aether permission` | `isExternalStorageManager` | Raiz do armazenamento |
| --- | --- | --- |
| Sem escolha | não | não lista nem grava |
| `allow` | sim | lista e grava |
| `deny` | não | não lista nem grava |
| `allow` | sim | lista e grava |
| `reset` | não | não lista nem grava |

Pacote não instalado e permissão que o app não pede são recusados.

## Mudanças na pasta avisadas ao app

`FileObserver` agora funciona nos arquivos do app e no armazenamento compartilhado.

**Eventos do próprio app.** Criar, abrir, gravar, fechar, renomear, apagar e mudar atributos. A [probe](../tests/fixtures/file-observer/volume.c) rodou só no Android de referência. A [resposta em `/data`](evidencias/188/file-observer-android15.txt) é o esperado do teste local `a_watched_directory_reports_what_linux_reports`, que repete os passos, menos `futimens` e `utimensat`. O teste diferencial é o da Storage Probe, abaixo.

**Mudanças do Finder e de outros apps.** O macOS só diz que a pasta mudou. O runtime compara os nomes com os últimos vistos e informa criação, remoção e renomeação. O próprio leitor do `FileObserver` faz isso enquanto espera, sem thread nova.

**Acesso.** Observar exige o direito de ler. Pasta de passagem e pasta de outro app respondem `EACCES`.

**Limites.**

- Leituras (`ACCESS`) não são informadas.
- Gravação feita no Mac dentro de um arquivo que já existe não é informada. Salvar trocando o arquivo é.
- Mudanças externas valem para as 256 primeiras pastas observadas e para quem espera em `read`, não em `epoll`.
- Em `/sdcard` o Android passa pelo FUSE e repete ou atrasa eventos. O Aether dá a sequência simples de `/data`.

**Registros JNI.** Comparados com o `AndroidRuntime::startReg` do r1, faltavam cerca de 75. Entraram doze, de APIs públicas: `FileObserver`, `MemoryFile`, `Debug`, `StorageManager`, `LocalSocketImpl`, `AndroidCharacter`, `CharsetUtils`, `SurfaceTexture`, `TextureView`, `InputQueue`, `NativeActivity` e `SensorManager`. Registrar não prova que cada API funciona. Chamar o `startReg` inteiro custou de 123 a 136 ms, contra 45 a 49 ms da lista anterior. Com os doze, a abertura do OpenCalculator não mudou: até a primeira janela, mediana de 1523 ms contra 1534 ms, 28 aberturas de cada em ordem alternada.

Suíte: 1192 aprovados, 0 falhas e 19 ignorados (`run-20261222-200437.wHSJqvXK`).

## Storage Probe no Android e no Aether

O mesmo [APK](../tests/fixtures/storage-probe/src/org/example/storage/StorageProbe.java) roda nos dois sistemas, com e sem o acesso a todos os arquivos, e escreve uma linha por contrato. Roda antes da primeira janela, então a tela bloqueada não atrapalha. As respostas estão em [evidencias/188](evidencias/188/).

| Modo | Linhas iguais | Diferentes |
| --- | ---: | ---: |
| Com o acesso | 92 | 11 |
| Sem o acesso | 71 | 32 |

Refeito em 23/12/2026 com uma seção de mídia de 13 linhas, da [AET-193](193-provedor-de-midia.md). Sem o acesso, dez das linhas diferentes são dela, porque o app não consegue criar a foto ([AET-195](195-gravar-em-pastas-publicas.md)).

**Defeito grave corrigido.** Nenhum app real conseguia criar arquivos no armazenamento compartilhado, mesmo com o acesso. A política do Android só deixa criar com o rótulo no nível do processo (`fuse:s0:c9,…`), que é o que o [kernel](https://android.googlesource.com/kernel/common/+/refs/heads/android15-6.6/security/selinux/hooks.c) confere. O Aether conferia `fuse:s0`. Os testes locais não pegavam porque a política de teste liberava tudo. Agora ela nega como a real.

| Também corrigido | Antes |
| --- | --- |
| `File.setLastModified` e `Files.copy` com atributos | Encerravam o app |
| Criar link simbólico | Encerrava o app. Agora é recusado |
| `LocalServerSocket` | Encerrava o app. Agora recebe `IOException` |
| `MappedByteBuffer` em arquivos do app, para ler e gravar | `IOException`. Nunca vira código executável |
| `getStorageVolumes` | `UnsupportedOperationException` |
| `getUuidForPath`, `getAllocatableBytes` e `allocateBytes` | Sem resposta |

**Divergências que ficam.**

| Contrato | Android | Aether |
| --- | --- | --- |
| Link simbólico nos dados privados (2 linhas) | Cria | `EPERM`, como num sistema de arquivos sem links |
| `chmod` em `Android/data/<pacote>` | Muda o modo | Mantém o modo calculado |
| `Debug.getPss` | Maior que zero | Zero: o macOS não informa a divisão das páginas compartilhadas |
| `LocalServerSocket` | Funciona | `IOException` |
| Sem o acesso, listar a raiz e gravar em `Download` (12 linhas) | Permite, pelo provedor de mídia | Nega. Já estava fora deste recorte |

Markor, Gallery e File Manager foram reabertos com a tela bloqueada e não tiveram erro fatal. Isso ainda não os aprova.

Suíte: 1194 aprovados, 0 falhas e 19 ignorados (`run-20261222-202513.dXj9qdnv`).

## Permissão pedida pelo app e pasta sem dono · 23/12/2026

Relatado pelo mantenedor com o File Manager instalado: o OK do pedido de acesso não levou a lugar nenhum, e criar uma pasta sem o acesso derrubou o app.

| Defeito | Causa | Correção |
| --- | --- | --- |
| Criar pasta derrubava o app | Sem o acesso, o app tenta `/pasta`, na raiz. O Aether encerrava em toda mudança de caminho sem dono | `descriptors/unowned.rs` responde o erro do Android: só leitura, acesso negado ou inexistente |
| `Os.getgid` derrubava o app | Chamada sem resposta | O grupo principal é o do app |
| `Os.chown` nos próprios arquivos derrubava o app | Só o SystemServer era atendido | Aceita o dono que o arquivo já tem e nega os outros |
| O app recebia a resposta dos ajustes na hora e desistia | O r1 só responde quando o usuário volta | A resposta espera a janela do app voltar à frente, com `onPause` e `onResume` |
| O acesso só valia ao reabrir | Sandbox fixado na partida | [ADR 102](../docs/decisions/decisoes.md#adr-102--acesso-a-todos-os-arquivos-com-o-app-aberto) |

O clique vale agora 10 s para abrir os ajustes, e a janela registra o motivo quando recusa. A causa exata do OK sem efeito no Mac do mantenedor não ficou registrada: o app instalado não guardava esse log. O clique físico passou no mesmo dia.

**Storage Probe.** Ganhou 31 linhas: 27 caminhos sem dono, com 13 operações cada, e identidade. No Aether, 5 diferem do Android: `/system/build.prop`, que o app não vê, `/storage`, `/storage/emulated`, `/cache` e o diretório corrente, que não é a raiz. Todas respondem erro e o app segue.

**Percurso.** File Manager aberto sem o acesso, OK, acesso permitido pela CLI com o app aberto, volta à janela, pastas na tela e pasta nova criada. Sem permitir, o app fecha sozinho, como o código dele manda. Quinze roteiros de 14 apps repetidos sem erro fatal. Suíte: 1245 aprovados, 0 falhas e 20 ignorados (`run-20261223-110331.omreEf2c`).

**Janela.** Controles do apresentador e 12 roteiros de janela repetidos depois da mudança, todos até o fim. O Installer, o Settings, o Studio e os oito launchers do mantenedor foram refeitos com a build 119, com a lista de apps e os tamanhos dos dados iguais.

- [x] Repetir com o clique físico no app instalado. Em 23/12/2026 o mantenedor abriu os ajustes pelo OK, permitiu o acesso, voltou e criou uma pasta.

## Pedido automático de ajustes na abertura · 24/12/2026 (0.16.2+131)

Investigação do Uptodown preso na tela azul (`activity-480691747797295dc099c81acf0b7e78` e `run-20261224-114406.JQEAQaso`):

- `aether list permissions --json` mostrou `android.permission.MANAGE_EXTERNAL_STORAGE` com `"decision": null`.
- `app_ops.rs` devolve `MODE_DEFAULT` (`3`) e `isExternalStorageManager()` devolve `false`.
- Logo após `presented=26`, a `MainActivity` chamou `startActivity` com `android.settings.MANAGE_APP_ALL_FILES_ACCESS_PERMISSION` sem clique prévio.
- `android_window.swift` recusava com `settings refused without a click` (devolvendo `START_ABORTED = 102` em `handoff.rs`), sem exibir aviso ao usuário nem disparar `settings_left()`.
- **Correção (`0.16.2+131`).** Sem conceder permissão automaticamente e mantendo o modo automação inalterado:
  - Clique recente abre `aether-settings://app/<pacote>` diretamente.
  - Pedido automático sem clique exibe uma folha `NSAlert` (`"Abrir Ajustes"` / `"Agora não"`, `keyEquivalent = ""`, cooldown de 60s após recusa).
  - `"Abrir Ajustes"` abre o Aether Settings e aplica o ADR 102 quando o usuário volta após permitir. `"Agora não"` envia `settingsLeft` (`3`) sem conceder nada.
  - `handoff.rs` registra a ação de sistema do `Destination::Settings` e passa `"all_files"` via `WindowActions::open_settings_for`.
- **Testes.** `cargo test --features keystore --all-targets --no-fail-fast`: 1318 aprovados, 0 falhas, 20 ignorados (`run-20261224-114653.boqIdQjM`). Dashboard: 27 aprovados (`run-20261224-114811.JxA8k8sj`).

## Regravar um arquivo que já existe · 28/12/2026 (0.23.66+224)

Um app sem permissão de gravar na raiz do armazenamento recebia `EPERM` ao abrir com truncamento um arquivo dele que já existia. O arquivo de travas do volume era criado nessa raiz. Agora ele fica na raiz privada do app. O teste `an_app_writes_its_files_again_from_the_start` cobre o caso.
