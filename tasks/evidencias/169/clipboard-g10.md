# G10.2 — clipboard no perfil direto

20/12/2026, etapa C, árvore `c3d5f123` com alterações locais, build de laboratório 89, macOS ARM64, Android 15 r1. Investigação de `SettingsActivity` da Calculator e proposta de recorte autorizada pelo mantenedor. Não houve novo lançamento nem teste diferencial nesta investigação.

## Consumidor e causalidade

- Sessão manual `target/differential/activity-853ac69473837d785663d86f3af6338d`, PID 88469. `authority.stderr:87` mostra `binder-interest` para `clipboard`, código 2, às 5426936 µs. `policy.stderr:44` autoriza `find` para `clipboard_service`. Não há despacho observado a esse nome. `activity-probe.stderr:577–605` mostra o aviso de serviço ausente, seguido da NPE não capturada em `J0.i.<init>`, `J0.y.<init>`, `J0.s1.a`, `J0.a.c`, `J0.a.onAttachedToWindow`, durante `ViewRootImpl.performTraversals`. A execução reprova conforme ADR 084, independentemente da existência de quadros anteriores.
- APK `calculator-10-foss-release.apk`, SHA-256 `7c5443c22d6d62c67dfe80df33ea9161ff0fa440f92590bcb45d7008b57613ed`. SDK `36.1.0` dexdump -d executado pelo evidence-run `run-20261220-222719.FkKywnBW`, saída 0, stdout original de 1200989 linhas. Linhas 247562–247600 mostram `J0.i.<init>`: offset `1386c4` obtém a string `clipboard`, `1386c8` chama `Context.getSystemService`, `1386d4` verifica não nulo, `1386da` faz cast e `1386e4` guarda a instância. O construtor não registra listener, não consulta conteúdo e não escreve. A leitura complementar por JADX em `target/g10-clipboard-sBtslf/calculator/sources/J0/C0278i.java:10–14` e `C0309y.java:342–343` confirma a construção do objeto Compose. JADX saiu 3 com 98 erros de decompilação (`run-20261220-222509.gIm2r5FQ`), portanto a evidência completa do bytecode é o dexdump.
- No mesmo APK existem consumidores por ação, separados do construtor. `J0/C.java` consulta `getPrimaryClipDescription()` para ação de colar com foco e MIME `text/*` (bytecode linha 230745). `K/T.java`, `O/O.java`, `p/C0808u.java` obtêm `getPrimaryClip()` e tratam ausência (linhas 285997, 340232, 341234, 729378). `J0/C0276h.java`, `D5/a.java` e `o5/f.java` copiam/limpam texto e a última rotina exibe uma mensagem de cópia após `setPrimaryClip()` (linhas 111184, 114612, 169103, 247393–247401). Não há chamada direta a `addPrimaryClipChangedListener`, `removePrimaryClipChangedListener`, `hasPrimaryClip` ou `hasClipboardText` encontrada nos invokes do DEX. Isso não exclui consumidores no framework, seleção de texto ou reflexão. Nenhuma das operações do conteúdo foi observada na falha atual.

## Contrato r1 e autoridade

`SystemServiceRegistry.java:428–439` usa CachedServiceFetcher e cria o ClipboardManager com Context e Handler. `ClipboardManager.java:131–136` resolve `IClipboard.Stub.asInterface(ServiceManager.getServiceOrThrow(...))` sem consulta de conteúdo nem registro. `ClipboardService.java:220–229` publica a interface; não se exige executar todo esse serviço para construir o manager.

Fontes fixadas em `android-15.0.0_r1`, fetch original `run-20261220-222554.myeKyo7E` (saída 0), em `target/g10-clipboard-sBtslf` e `target/g10-src-ViSf7O`:

| Arquivo | SHA-256 |
|---|---|
| IClipboard.aidl | `631331c41fba8d7b7a0f1c2815e498068571af9ad0c2677b3cbd0ac9e144b03b` |
| ClipboardManager.java | `701a9ec31cb7873f864dd8a981e93e847578b27321de30ff525ac9803e57ee78` |
| ClipboardService.java | `a6bc5612b944d9c53912fdb61efc82dd71cc70800f522a7a78d84febb0fd94da` |
| ClipData.java | `5e8d03a1f24ddeef7f8106ba2ff89e11e564a9ebf0849552b9209e9cd230ddbe` |
| ClipDescription.java | `9574a0b247fd7acb64c00d64c3c7bce99ec63dc3270ed291aca91f172e65b0f2` |
| IOnPrimaryClipChangedListener.aidl | `fd26aa5ccf0a71ee74550fed93ec969db01b840be72bef52208f94e451961633` |

Todos os métodos IClipboard.aidl:28–56 são síncronos. O manager obtém pacote operacional, atribuição, userId e deviceId do contexto. A leitura r1 `getPrimaryClip` (658–692), `getPrimaryClipDescription` (697–717), `hasPrimaryClip` (721–741) e `hasClipboardText` (796–820) retorna ausência quando não existe clip ou quando foco, AppOps ou estado de bloqueio recusam a leitura. A verificação de dono combina UID Binder, pacote registrado, user/device, foco (ou exceções privilegiadas) e AppOps (1304–1415). A escrita (580–602, 636–653) exige AppOps e rastreia URIs, proprietário e expiração; não exige foco no r1. O registro de listener (744–791) vincula o objeto ao usuário e dispositivo, e a notificação (1052) revalida acesso. A limpeza por usuário e dispositivo (259–281) retira dados e capacidade. Nada disso autoriza projetar o clipboard do host para um app convidado.

## Recorte autorizado na etapa C

Reutilizar o dono `subsystems/android/facades.rs`, publicação do perfil direto e `ActivityAuthority::session_client`, que exige sessão ativa, display ainda válido, PID e UID admitidos. Adicionar a oferta `clipboard`, descriptor `android.content.IClipboard`, nó local após vibrator_manager. Gate IN no interesse existente, sem novo processo, serviço de boot, thread, lock, armazenamento ou registro. `clipboard` já é observado por `binder/first_use.rs`; `bind.rs` não inclui o serviço em COMMON no r1. Autoridade retorna somente o estado invariável de ausência de clip nesta sessão; sem acesso a NSPasteboard, sem conteúdo inicial, sem concessão de leitura de outro app. Gate OUT e Free seguem a retirada da sessão existente. ADR 085 e QGK §18 justificam reaproveitamento da fachada sem nova abstração. O destino de ClipboardService em A9 (NSPasteboard com consentimento) permanece condicionado à concessão explícita, controles de isolamento e prova futura.

| Código IClipboard | Operação | Contrato do recorte |
|---|---|---|
| PING/INTERFACE | identificação Binder | resposta padrão da fachada |
| 4 | getPrimaryClip | pacote próprio do vínculo, atribuição nula, user=0, device=0, SID visual, sem objetos e sem cauda. `writeNoException` e presença de ClipData nula (8 bytes zero). |
| 5 | getPrimaryClipDescription | mesmos controles e `ClipDescription` nula (8 bytes zero). |
| 1–3 | setPrimaryClip, setPrimaryClipAsPackage, clearPrimaryClip | sem implementação, recusa pela resposta de transação desconhecida. Não confirmar cópia/limpeza. |
| 6–12 | hasPrimaryClip, listener add/remove, hasClipboardText, fonte e notificações | fora do recorte inicial, recusa explícita de Binder. |

A resposta vazia vale tanto para foco autorizado com sessão vazia quanto para foco negado ou dispositivo bloqueado. Não há cache ou conteúdo para o qual se possa elevar autorização, nem equivalência alegada dos efeitos de AppOps. Não agregar exceções de IME, janela de sistema, administradores ou dispositivo virtual. Quando houver conteúdo real, este recorte deve ser revisto com decisão de autorização, foco efetivo, AppOps, consentimento, escopo e expiração e testes positivos/negativos. A publicação do binder não concede capacidade de copiar. Negativas: pacote alheio, atribuição não nula, usuário/dispositivo fora do recorte, SID alheio, interface inválida, objetos/cauda ou bytes truncados e métodos não implementados. Nenhum listener é adquirido.

Arquivos previstos: `src/subsystems/android/facades.rs`, `facades/tests.rs`, `activity/authority.rs` (somente passagem do pacote admitido já vinculado). Atualizar validador do perfil direto G11.15 para oferta `clipboard` a partir da próxima candidata, preservando os builds históricos. Não modificar o perfil gerenciado de referência. Matriz D: observar oferta/interesse e distinguir qualquer despacho real por código, confirmar visita Settings/volta e ausência de fatal, comparar leitura quando solicitada contra Android r1 isolado com clipboard vazio, verificar negativas e encerramento; cópia real e uso do host pendentes de autorização e contrato próprio. Reversão em nova sessão pelo perfil anterior. G10.2/3 continuam abertos.

Implementação concluída na árvore local, pendente do lote Rust integrado e da visita visual do build seguinte. `consumidores_g10.py` é preparação da continuação G10, não validada nesta frente. As oito inspeções DEX restantes foram salvas por `run-20261220-222940.uvYqJADL` (saída 0, 21370763 linhas). O primeiro leitor de inventário falhou em MUTF-8 do dexdump (`run-20261220-223100.lDD33g4w`, saída 1); a preparação agora lê texto com substituição de bytes inválidos e precisa de nova execução e conferência dos resultados. Os originais continuam intactos.
