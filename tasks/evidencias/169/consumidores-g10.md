# G10.2/3 — consumidores e operações do corpus A6 ampliado

20/12/2026, etapa C, revisão `cf3902cc`, macOS ARM64, Android 15 r1. Inspeção estática de nove APKs com logs DEX preservados, sem execução de convidados, sem nova instalação e sem prova D. Relaciona [A6](contratos-a6.tsv), [B2](matriz-b2.tsv), [publicações da baseline b55](ofertas-g10.tsv), [consumidores internos A4](operacoes-g10.tsv) e [catálogo autenticado](../154/catalogo.md). A lista de responsabilidades de B2 continua sendo a fotografia de 19/12, não muda por causa desta inspeção.

## Instrumento e resultados

[consumidores-g10.tsv](consumidores-g10.tsv) agrega cada combinação de responsabilidade/fachada, APK, descritor completo e assinatura da operação. Informa número de instruções `invoke-*`, um consumidor concreto, DEX, offset, PC e linha da evidência bruta para o exemplo; o número representa sites estáticos, inclusive métodos de bibliotecas possivelmente não executados. Métodos de classes internas como `PowerManager$WakeLock` ou `DropBoxManager$Entry` conservam descritores distintos. Invocar método local de um objeto, adquirir um manager SDK e despachar uma transação Binder são eventos diferentes.

[descobertas-consumidores-g10.tsv](descobertas-consumidores-g10.tsv) identifica o caso conservador `const-string`/`const-class` imediatamente seguido por `invoke-virtual`/`interface`/`super` de `getSystemService`, com o próprio registrador do argumento e PC adjacente. Um valor no DEX sem essa relação permanece apenas uma citação da A6. O leitor não faz análise interprocedural, resolução de branches, moves arbitrários, reflexão, chamadas JNI, bibliotecas carregadas dinamicamente, nem reconstrução completa do grafo de chamadas Java. Um método chamado `getSystemService` em uma subclasse também pode ter semântica própria. O resultado é indício de consulta no cliente, jamais resolução Binder confirmada.

[cobertura-consumidores-g10.tsv](cobertura-consumidores-g10.tsv) contém 101 registros: 12 fachadas ainda em G10.2 e 89 responsabilidades de G10.3. Resolve os descritores do SDK/AIDL pelos imports de `SystemServiceRegistry.java` r1 com hash fixado, usando o pacote do registro para as classes de `android.app` sem import. AIDL indireto confirmado de audio/clipboard entra também, via fontes G10.2d/f. O join associa aliases pelo inventário de ofertas e classes pelo publicador A6, preservando possível ambiguidade, por exemplo `BiometricManager`/`IAuthService` ligados a AuthService e BiometricService. Essa associação de cliente/contrato não é uma atribuição de execução dos dois serviços. Contagens b55 permanecem por nome `oferta/app/outros`, sem soma de aliases.

- 9 APKs, 15 DEX, 210 combinações estáticas de contrato/APK/operação e 61 combinações de consulta adjacente. Sem mudança no runtime.
- Entre as 12 fachadas, 9 têm invokes diretos de classes relacionadas. Font, serial e slice têm citações de nomes no levantamento A6, sem invokes ou consulta adjacente às classes mapeadas neste recorte.
- Entre as 89 responsabilidades, 6 têm invokes diretos (uma associação biométrica ambígua), 39 têm classes identificadas em A6 mas nenhum invoke encontrado e 44 não têm associação de classe por esse join A6. Isso deixa 83 responsabilidades sem comprovação de consumo por SDK nesse recorte. A4 continua necessária para os consumidores internos e dependências locais. Os 92 nomes projetados por G10.3a continuam com zero primeiro despacho do app nas seis aberturas b55.

## Fachadas e candidatos a coleta

| Nome | APKs com invoke / assinaturas distintas | Operações e recorte para prova futura |
|---|---:|---|
| audio | 8 / 20 | `playSoundEffect` nos clientes AppCompat; focus/request/abandon, callbacks e dispositivos em Fossify Music Player; `AudioPreview` no Music.apk. G10.2d cobre feedback visual sem reprodução autorizada. AET-153 trata cadeia de áudio, seleção de insumo próprio, saída e retirada. |
| clipboard | 6 / 5 | `getPrimaryClip`, `getPrimaryClipDescription`, `setPrimaryClip`, `clearPrimaryClip`; F-Droid/Uptodown também `hasPrimaryClip`. G10.2f cobre manager e 4/5 vazios; coletar ação explícita de seleção/colar separadamente. Cópia requer conteúdo local real, política por sessão e negativas; não retornar sucesso sem efeito. |
| font | 0 / 0 | AET-169 G10.3m já projeta fontes verificadas no vínculo. Não promover oferta pela string `font` ou confundir recursos de fonte com IFontManager. |
| location | 6 / 21 | Calculator, Notes, OpenCalc, F-Droid e Player citam `getLastKnownLocation`/`isProviderEnabled` em TwilightManager. Uptodown também invoca callbacks e histórico GNSS. Verificar interesse, permissão e operação durante o modo automático. Sem localização/pedido ao host por causa do SDK. |
| notification | 6 / 24 | Calculator/Notes: `areNotificationsEnabled` no compat de permissão; F-Droid/Player: criação de canal, consulta, notify/cancel; Uptodown: delegação, canal/grupo, interrupção. Distinguir consulta do próprio pacote de efeito externo. |
| power | 7 / 10 | `isPowerSaveMode` nos clientes AppCompat; WakeLock nos players, Notes/F-Droid/Uptodown. O manager também depende da interface térmica. Sem adquirir privilégio de energia nem impedir repouso do host por uma citação. |
| dropbox | 1 / 4 | F-Droid usa `getNextEntry` e lê texto/tempo da entrada. Não expor diagnóstico do host ou de outros apps. Investigar somente com origem e política do diagnóstico definidas. |
| serial | 0 / 0 | Nenhum uso identificado no DEX alvo. Restrições de dispositivo mantidas. |
| uimode | 6 / 5 | `getNightMode` em AppCompat; `getCurrentModeType` em Player/F-Droid/Uptodown; getContrast/listeners em Uptodown. Próximo modo de tema a provar quando houver demanda. |
| search | 2 / 1 | `getSearchableInfo` em Player/Uptodown. Distinguir componente do próprio app de resolução alheia quando houver consumidor. |
| slice | 0 / 0 | Citação de nome sem invoke direto. Não iniciar serviço ou provedores no vínculo. |
| usagestats | 1 / 1 | `queryUsageStats` em Uptodown. Não criar estatísticas globais para satisfazer consulta; acesso depende do contrato e autorização próprios. |

## Despachos medidos e escopo da conclusão

Em [G10.2a–d](operacoes-g10.md#g102a--despacho-de-áudio-durante-interação), nenhuma das 12 fachadas teve primeiro despacho nas seis aberturas b55 sem toque. Três cliques Counter e quatro sessões interativas Calculator produziram primeiros despachos de IAudioService 182 e 51, inclusive sessões reprovadas. A contagem [discover-g10](binder-count-discover-g10.tsv) da abertura/persistência/saída Calculator, [G9](binder-count-capture-g9.tsv) e [controles de contagem](operacoes-g10.md#g102b--integridade-da-contagem) não continham nova chamada das 12 neste recorte. `binder-first` é primeiro despacho aceito pelo transporte de um código/geração, não contagem total, confirmação do efeito ou prova de execução bem sucedida. A leitura de `binder-interest` identifica tentativa de aquisição. `binder-offer` identifica publicação observada, sem provar prontidão.

Registros escolhidos por relação causal, em `target/differential`:

| Sessão | PID app | Oferta / interesse / despacho observados |
|---|---:|---|
| activity-853ac69473837d785663d86f3af6338d (build 89) | 88469 | audio `authority.stderr:79–81`, primeiro 182 e 51; clipboard ausente, interesse código 2 em linha 87, NPE registrada (G10.2f). |
| 20261221-014750-451426d365/about/activity-f417aee7efed7ba0f1a21bb18569b8ed | 1363 | audio/clipboard ofertas 24/28, sem interesse ou despacho dos 12; `results.jsonl` FAILED. |
| 20261221-014901-b3776d4490/about/activity-43e3a03269488fe30c4ff1ce13d30b73 | 1666 | ofertas audio/clipboard 24/28 pelo PID 1654; interesse audio código 2 e first 182/51 em 80–82; interesse clipboard código 2 em 87; sem first clipboard nem observações dos dez restantes. `results.jsonl` FAILED. |

A coleta posterior confirma a resolução de clipboard após a oferta sem evidência de operação de conteúdo. G10.2g tratou separadamente a recusa do observer de Settings. Todos os resultados falhos permanecem falhos pelo ADR 084. Não calcular cobertura funcional a partir de instruções DEX, publicação ou tentativas sem finalização. Nenhum novo contrato segue para boot por esse inventário.

## Responsabilidades sob demanda com consumidores estáticos

- Conta (`AccountManagerService`): `getAccounts` em Calculator/Notes/Player. Calculator `U.d.a` linhas 459509–459511 do dump, rotina que também consulta sincronização. Uptodown inclui ações de autenticação, gestão de contas e tokens. A autoridade de dados é da sessão, sem conta do host nem credenciais; G10.3 requer operação observada e autorização. As ofertas b55 têm 6/0/0.
- AuthService e BiometricService: `BiometricManager` em quatro APKs, relação ambígua entre os publicadores que o registro e B2 associam. `canAuthenticate` é indício de ramo de consulta; nenhuma autenticação física demonstrada. A9 prevê uso nativo condicionado ao consentimento e autorização, não oferta global. Ambos 6/0/0.
- `GrammaticalInflectionService`: leitura/alteração de preferência em Uptodown. G10.3f já trata a projeção da configuração do app e não concede a preferência privada do usuário. 6/0/0.
- `MediaMetricsManagerService`: `createPlaybackSession` do Player (linha 17080494 do dump). AET-153 deve distinguir reprodução, sessão de métricas e liberação; 6/0/0 no b55.
- `TextClassificationManagerService`: `getTextClassifier` em cinco clientes AppCompat e também Compose `createTextClassificationSession` em F-Droid/Uptodown. É o único desses seis sem oferta observada na b55 (0/0/0). O manager de framework é construído localmente (`SystemServiceRegistry` r1 413–418, `TextClassificationManager.java` 60–63). `getTextClassifier` 76–86,183–208 retorna classificador customizado, caminho do sistema ou fallback NO_OP; o servidor ausente é tratado (`ServiceNotFoundException`). Na Calculator `p.O.a` (dump linha 1065799), a ausência de manager também cai em NO_OP. Verificar seleção/edição em Notes/OpenCalc quando admitidos, separar busca de `textclassification`, classificação local e chamada de serviço, evitar expor texto a outros consumidores. A6 tinha zero citação literal desse nome, o método tipado é evidência estática adicional.

## Próximo candidato de operação — tema automático

`uimode` e `power` são consultas condicionais do AppCompat, **não bloqueios observados na abertura**. Calculator `j.z.C(Context,int)` (dump 825736–825740) só entra em getSystemService/uimode e getNightMode no modo local 0 (automático de tempo). A rotina `j.v.h` para Twilight consulta os provedores depois de checar permissões (824761–824779 e seguintes). O modo 3 constrói o gerenciador de economia de energia e chama `isPowerSaveMode` (823358 e `j.v`); os modos explícitos 1/2 dispensam esse caminho. `notification` na Calculator está no ramo de compatibilidade `POST_NOTIFICATIONS` para SDK anterior a 33 (1140116–1140134; API 35 não entra nessa condição). Com isso, o tema automático é candidato melhor para coleta de consulta sob demanda que simular NotificationManager para esse fluxo.

Referência Android 15 r1, fontes recuperadas em `target/g10-consumidores-PpX8kE` pelo evidence-run `225404.u6wc9gpa` e tabela AIDL por `225444.2DKGYVhf` (ambos exit 0). `UiModeManager.java` SHA-256 `01703752f06c81af7265500c52e03537a0361d9489bdc9d5246bcc022795d38e`; `IUiModeManager.aidl` `210eb87e29b12b97417ba76ff182e0557354e025faba229362db3c8edaa53d61`; `UiModeManagerService.java` local `d0b78b957cb8a2e0c7e128d23a77e25804da452546091bfb1e3a2de129597b71`. `PowerManager.java` `35de3ea3d446dd2e24e433e01f5f354da60303dedc816f2e84b04b9ebf99f620`; `IPowerManager.aidl` `07a6dc7e2803554c27bde7f8de8306f03b254de12fd55d3c97ac255d1490a497`; `IThermalService.aidl` `df2241711e849d63d3ae21d2fd3459e8d48d9ecc4cb8edb6601a3b7cf17553c6`; `TextClassificationManager.java` `addf736914960c4b534f1df8d37e33175cbf6e2b987e7677f70ab9e9c0362853`.

O primeiro uso de UiModeManager não se limita ao getter. `UiModeManager.java:527–535` resolve Binder e constrói Globals; em 416–423 registra callback 1 e consulta contraste 27 antes do getNightMode 7 (882–890, 940–946). O código 5 consulta tipo de modo atual. O r1 `UiModeManagerService.java:703–712` conserva RemoteCallbackList por usuário chamador, 810–819 projeta o tipo efetivo, 889–894 retorna política configurada mNightMode (distinta dos bits efetivos de configuração), 1249–1254 e 1366–1380 projetam contraste de `Settings.Secure.CONTRAST_LEVEL` do usuário atual. O Aether já calcula `BindingSettings.night_mode/ui_mode_type` em settings/core_settings.rs:159–174 e aplica configuração em app_worker.rs:250–255. Falta contrato de contraste do dono de Settings e ciclo de vida callback nesse perfil. Um eventual recorte 1/27/7 exigirá retenção/vigilância do handle do único processo, confirmação de leitura da configuração, recusa de UID/PID/SID/usuário alheios, dados inválidos, métodos mutadores e propriedades de cache não autorizadas. Sem valor inventado de contraste nem callback simulado. Reaproveitar a autoridade de sessão e suas regras de liberação, evitar nova autoridade ou serviço residente. Preservar r1 sem UI mode customizado onde esse perfil não for suportado.

`SystemServiceRegistry.java:639–649` exige tanto `power` quanto `thermalservice` para criar PowerManager; `PowerManager.java:1208–1215` guarda ambos, sem chamada térmica inicial. `isPowerSaveMode` 1936–1938 resolve cache local cuja recomputação 1166 é IPowerManager 20. O dono da política não é Battery Saver Android pleno. O perfil já usa `night_mode_power_save` no cálculo visual. Antes de criar a fachada, comprovar que a requisição existe, mapear a política efetiva do modo de energia e a oferta térmica sem inventar temperatura, evitar publicar WakeLock ou dados de outros apps. A transação medida do próprio app define o próximo recorte, não o conjunto de APIs DEX.

Matriz sugerida em D (pendente da aprovação/ordem do lote): em referência gerenciada isolada e QuickCore, usar APK admitido e modo de tema realmente oferecido pelo app, registrar primeira consulta, oferta, códigos e resposta normal da configuração, distinguir 1/27/7 de chamadas do próprio framework e desligar sessão. Se o aplicativo não oferecer o modo automático, usar fixture de tema própria e declarar novo consumidor; não forçar no APK nem antecipar dependência. Negativas de alteração, identidade e vida útil, e recusa do acesso de localização/energia sem capacidade. Compatibilidade do texto e player fica em campanhas separadas. Não há alteração de código de produção neste levantamento.

## Reprodução e integridade

SDK Build Tools 36.1.0. Os arquivos brutos em `~/.local/share/aether-context-tools/logs` foram recolhidos antes desta etapa e permanecem intactos: `run-20261220-222719.FkKywnBW/stdout.log` (Calculator, 1200989 linhas, exit 0) e `run-20261220-222940.uvYqJADL/stdout.log` (oito APKs restantes, 21370763 linhas, exit 0). `argv.nul`, stderr e exit.txt são preservados pelo coletor. O leitor percorre cada linha uma vez, guarda somente contagens e um exemplo, e exige as entradas DEX esperadas. A tentativa inicial de decodificação UTF-8 estrita `223100.lDD33g4w` falhou (MUTF-8 do dexdump), mantida como saída 1. O leitor final representa bytes inválidos com escapes sem mudar os originais, e não usa o conteúdo de strings arbitrárias como evidência de consulta.

| APK | SHA-256 do arquivo local | DEX |
|---|---|---:|
| calculator-10-foss-release.apk | `7c5443c22d6d62c67dfe80df33ea9161ff0fa440f92590bcb45d7008b57613ed` | 1 |
| aosp-music.apk | `2715e73f0b5e0855719c2d084d45483fa7583cf955185db5da1fcf62ebd39085` | 1 |
| desk-clock-1-8.apk | `b73ffd1675ec3333d58e735d32d07ff4ce9e02f59988a38d8f971daf5c0eaf6d` | 1 |
| uptodown-org.fossify.musicplayer.apk | `011000da4fe1d996807214519fcab96ae595c29b967c280e28ea7e5b3e39c965` | 4 |
| F-Droid.apk (`org.fdroid.fdroid.apk` no cache) | `dac55a0d17b1edf7e7286b48cfbd70c7c52fbb32a00af062c68830a437c47959` | 3 |
| org.fossify.musicplayer.apk | `bdc2adc4e75399838eebda71b53906902ab7db2df8674d9f8700bb85b17c7b92` | 2 |
| org.fossify.notes.apk | `5a56e0e39cc488e1f3b947d3801006d3b7450ec73c67f03195c64c5fd3b6bced` | 1 |
| com.darkempire78.opencalculator.apk | `2642613868a8a80f0ce963a4863bc153e7281b97b3bbdf36ca92a99dded7134a` | 1 |
| Music.apk | `1ae9e773f239e56eb26b254228cd1886e070699a42a30baf7ea76c23f7117b7a` | 1 |

Os cinco últimos hashes coincidem com o catálogo AET-154. Os quatro primeiros são os arquivos Downloads usados no levantamento, incluindo variantes de port/loja cuja origem tem limitações registradas na AET-154. SHA do registro r1 `753ccf26115d44914f202f457ef240ea37d987f2a4235af9bdd89399050e2899`. Reprodução na raiz, sem novo dump ou lote diferencial:

```sh
out=$(mktemp -d target/g10-consumidores-XXXXXX)
logs=$HOME/.local/share/aether-context-tools/logs
python3 -B tasks/evidencias/169/consumidores_g10.py \
    --registry target/g10-src-ViSf7O/SystemServiceRegistry.java \
    --out "$out" \
    "$logs/run-20261220-222719.FkKywnBW/stdout.log" \
    "$logs/run-20261220-222940.uvYqJADL/stdout.log"
python3 -B tasks/evidencias/169/consumidores_g10_test.py
```

Execução final `225349.kk1TBERk`, saída 0, umask original restaurada; `225344.kiZSSRJJ`, cinco controles sintéticos aprovados. Exercitam assinatura exata e homônimo recusado, classe aninhada, dois DEX, consulta adjacente com registrador correto e casos negativos, status não zero, DEX ausente/duplicado, início de classe sem consumidor, ausência de método e contagem de aliases preservada. Nenhuma nova prova runtime/GUI ou bateria de desempenho foi iniciada. As tabelas são evidências de investigação, não regras de publicação ou autorização.

## TextClassification · R1 SDK de fallback local (planejamento 21/12)

`TextClassificationManager.java` r1 hash já fixado, linhas 76–86, 174–208, retorna NO_OP quando não resolve serviço ou configuração desabilita classificador do sistema; `setTextClassifier(NO_OP)` é entrada pública de override local e `setTextClassifier(null)` restaura escolha padrão. `createTextClassificationSession:121–129` usa a fábrica local `TextClassificationSession` mesmo sem serviço. A prova própria API35 usa `getSystemService(TextClassificationManager.class)`, vínculo com UID/PID do contexto, observa manager e classe do default sem chamar classificador externo, instala NO_OP somente nesse manager da própria Instrumentation, exercita seleção com offsets íntegros, classificação sem entidades/ações, links vazios, cria sessão com contexto do próprio pacote, consulta enquanto viva, destroy/isDestroyed e recusa pós-destroy, outra sessão sobrevive, restaura default. Sem texto do usuário, sem alteração de propriedade/DeviceConfig, sem chamada privilegiada nem serviço Aether. Fonte do NO_OP e TextClassificationSession r1 conferida antes de escolher oráculo. AVD dedicado, pacote novo próprio removido, parser rejeita fatal e identidade divergente. Este é controle SDK do comportamento do fallback local, ainda não prova de ausência de Binder no regime QuickCore; recorte seguinte depende de consumidor LAB próprio ou catálogo admitido e verificação de que o manager original se degrada sem fachada. Sem nova oferta e sem alterar UI.

**R1 resultado SDK:** fontes r1 `target/g10-textclassification-src-1ahMHu`, TextClassifier.java SHA256 21a282d00800fd8f4e304dc80403fd407caabf3f79260a0abbead17d6703f3d2, TextClassificationSession.java 1e986c4d01747eeffe000f06a0526ad00170687a46841bd91860385c5b4803c8, TextClassificationConstants.java cb2478eb766c438359ac603a9ef257c9df14c1bf13eb43465435b6b97e4e2103. `NO_OP` (184–188), seleção 213–217, classificação 272–276, links 333–338; sessão 127–164 recusa após destroy, delegado permanece local. Controle do parser `034817.nwZwEeRT` falhou por regex fatal ancorada no texto inteiro; por linha `034852.fRxJx9fI` 1/1. AVD `034903.ZEdsnOGd`, lote fixado `20261221-064925-0b7654994a` `034925.RGzAha5X` aprovado 1/1, PID2633 UID10207, defaultNoOp=false; override local verdadeiro, três operações, duas sessões independentes (encerrada recusa, outra sobrevive), restauração confirmada. APK próprio removido e AVD encerrado `034934.KLhsl2We`. Nenhum texto enviado ao classificador externo. Ainda falta executar o fallback pela ausência real no Aether, sem nova fachada.
