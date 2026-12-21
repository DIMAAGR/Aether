# Auditoria transversal de M07 a M16

**21/12/2026 · dez substituições aprovadas e incorporadas.** A [seleção vigente](../../../../docs/roadmap/coortes-pos-m06.md) corresponde ao cenário ampliado. A numeração e os deltas originais usam a [base histórica](base.tsv) da revisão 6c488e91. Os [controles retirados](../../../../docs/roadmap/controles-regressao-coortes.md) não ocupam vagas. Examinei os 100 APKs fixados e 51 alternativas sem instalar nem executar os aplicativos. [Matriz por candidato](matriz-resumo.tsv) · [Rotas dos 100 originais, uma por linha](rotas.txt) · [Propostas](propostas.tsv).

## Fundamentação da decisão

Priorizar cinco substituições e adiantar o Notes. O primeiro cenário acrescenta **67 pares de interface e método Binder** e preserva os 608 originais. Entre os APKs com preflight positivo, o ganho é de 82 pares porque parte dos contratos só aparecia em APKs recusados. O cenário ampliado diversifica os testes e retira outros três bloqueios. Não há ganho adicional na união Binder total.

| Cenário de 100 APKs | Preflight positivo | Operações mapeadas | Operações entre positivos | Sinais de capacidade e biblioteca |
|---|---:|---:|---:|---:|
| Base anterior | 69 | 608 | 534 | 128 |
| Cinco trocas e antecipação do Notes | 71 | 675 | 616 | 129 |
| Dez trocas e antecipação do Notes | 74 | 675 | 618 | 130 |

Os 128 sinais originais continuam representados no cenário ampliado. Isso não preserva necessariamente o backend, a versão de biblioteca ou o comportamento de cada APK. Manter os que saem como controles de regressão, sem exigir 110 execuções por bateria. **O ganho de 11,0% é na diversidade de operações estáticas. Não mede compatibilidade funcional.**

## Primeira rodada

| Vagas | Proposta e versionCode | Novos pares sobre os 100 | Benefício e custo |
|---|---|---:|---|
| M07 #6 e M10 #31 | Unit Converter Ultimate sai. Notes #31 vai à vaga 6. [AnySoftKeyboard](https://f-droid.org/packages/com.menny.android.anysoftkeyboard/) 8175 entra em M10. | 12 | Primeiro edição e retorno com Notes, depois callbacks do provedor IME. Preservar temperatura no Unitto. M07 perde sete pares de novidade líquida, recuperados depois. Não trocar o teclado do macOS. |
| M10 #35 | Notally → [KeePassDX](https://f-droid.org/packages/com.kunzisoft.keepass.libre/) 46200 | 5 | Exercitar provedor de preenchimento, cancelamento e recusa com dados sintéticos. Reordenar listas em Tasks.org. Não usar cofres pessoais. |
| M12 #55 | Tux Paint → [Screenshot Tile](https://f-droid.org/packages/com.github.cvzi.screenshottile/) 150 | 9 | Consentimento, recusa e revogação de captura de superfície de laboratório. Os nove pares incluem acessibilidade e AppSearch, não são nove chamadas de MediaProjection. Preservar pincel no Fossify Paint e Tux Paint como negativo de 16 KiB. O outro SDL, #58, também está bloqueado. |
| M13 #68 | Sensors Sandbox → [Gadgetbridge](https://f-droid.org/packages/nodomain.freeyourgadget.gadgetbridge/) 257 | 24 | BLE, GATT e CompanionDeviceManager. Começar por recusa e desconexão com periférico simulado. Preservar inventário e ausência de sensor em phyphox e Compass. #68 é controle v1 com target 24. |
| M15 #84 | Thunderbird → [Fossify Phone](https://f-droid.org/packages/org.fossify.phone/) 22 | 17 | Papel de discador ausente, Telecom, IInCallAdapter e fim de chamada simulada. Nenhuma chamada real. K-9 conserva rascunho e sincronização. Thunderbird permanece como controle de empacotamento. |

O maior volume de novos pares veio do Gadgetbridge. A maior oportunidade imediata de reutilização é **entrada de texto**. Há sinais de cliente IME em 97 dos 100 APKs e de BLE em oito. Provar primeiro o cliente e a autorização por janela. Introduzir o provedor só depois de demonstrar foco, edição e descarte corretos.

## Segunda rodada aprovada

| Vaga | Troca | O que justificar antes de trocar |
|---|---|---|
| M08 #15 | Phonograph Plus → [TTS Util](https://github.com/Danesprite/tts-util-app) 10 | Síntese, interrupção de fala e ausência do serviço. Cobrir arte e transporte no #11. Manter MIDI como contrato próprio. |
| M09 #30 | Chaka → [Intent Intercept](https://f-droid.org/packages/de.k3b.android.intentintercept/) 408 | Receber VIEW, SEND, OPEN_DOCUMENT e GET_CONTENT sintéticos. Verificar MIME e revogação de URI sem torná-lo padrão. Manter PDF longo no MuPDF #27. |
| M11 #42 | F-Droid Basic → [F-Droid Nearby](https://f-droid.org/en/packages/org.fdroid.nearby/) 2 | Testar descoberta e recusa de troca local. Cliente antigo, target 29. Verificar interoperabilidade antes da promoção. Preservar F-Droid completo e começar pelo Droid-ify. |
| M14 #79 | Transportr → [GPS Cockpit](https://f-droid.org/en/packages/org.woheller69.gpscockpit/) 300 | Callbacks GNSS, pausa e recusa sem mapa remoto. Offi preserva transporte e fuso. Perde-se o backend específico do #79. |
| M16 #93 | FOSS Browser → [CanIWebView](https://github.com/WebView-CG/CanIAndroidWebView) 1100 | Distinguir falha do componente web e falha do navegador. Cobrir histórico e permissões por origem no #94. Se o marco exigir somente produtos finais, usar CanIWebView como instrumento e manter #93. |

F-Droid Nearby e GPS Cockpit acrescentam, juntos, dois pares ao subconjunto positivo após a primeira rodada. Os outros três acrescentam roteiros, sem novos pares globais. A entrada de um candidato não demonstra que a funcionalidade escolhida já funciona.

## Progressão

Δ conta pares ausentes de todos os marcos anteriores, incluindo APKs recusados. A antecipação de um contrato pode reduzir o Δ posterior. A matriz também calcula a novidade por APK e somente entre positivos.

| Marco | OK anterior → aprovado | Δ anterior → aprovado | Ordem de investigação |
|---|---:|---:|---|
| M07 | 10 → 10 | 142 → 135 | Calculator, Notes, Unitto, depois Converter NOW para engine Flutter e McSweepy para toque e superfície. |
| M08 | 7 → 8 | 127 → 133 | Fossify Music introduz 69 pares. Vinyl acrescenta 34. Separar foco, sessão, gravação, síntese e MIDI. |
| M09 | 5 → 5 | 26 → 27 | Arquivos locais #21, URI concedida #23 e PDF #27. Verificar revogação fora da pasta. |
| M10 | 8 → 8 | 26 → 59 | Edição, agenda e contatos antes dos provedores de teclado e preenchimento. Tasks.org liga conta e sincronização. |
| M11 | 6 → 7 | 107 → 100 | Droid-ify, KDE Connect e DAVx⁵. KDE Connect traz 46 pares, 22 exclusivos da carteira atual. |
| M12 | 7 → 8 | 27 → 37 | mpv antes do VLC bloqueado, Aves para Flutter, Unciv para GL, captura por último. |
| M13 | 7 → 8 | 37 → 75 | Open Camera, CameraX e phyphox antes de BLE. Confirmar ausência de callbacks após revogação. |
| M14 | 5 → 6 | 32 → 20 | GNSS sintético antes de mapas. OwnTracks e Trackbook para retomada e exportação. |
| M15 | 8 → 8 | 49 → 60 | K-9 e FairEmail, depois XMPP e Matrix. Telecom com papel ausente e dados sintéticos. |
| M16 | 6 → 6 | 35 → 29 | WebView isolada, navegador e contas. Joplin para React Native. Link externo no host e WebView embutida são contratos diferentes. |

**Prioridade técnica.** No código há 99 APKs com fluxos via ContentResolver, 98 com lançamento de Activity, 94 com clipboard, 90 com CRUD em provedor, 77 com notificações, 77 com SQLite, 65 com alarmes, 64 com vínculo de serviço, 45 com WebView e 33 com foco de áudio. Investigar primeiro janela, entrada, URI e estado local. Confirmar consumidor, gatilho, resultado, recusa, custo e revogação antes de promover um requisito. SQLite local não implica Binder. Não iniciar os serviços listados preventivamente. Preservar QGK, Host Native First, as fronteiras de autoridade e os três regimes sem fallback.

## Redundâncias e riscos

- K-9 e Thunderbird compartilham o [repositório](https://github.com/thunderbird/thunderbird-android) e têm os mesmos 109 pares. Os 89 pares do F-Droid Basic estão entre os 116 do F-Droid completo. Jaccard de 76,7% neste segundo caso.
- Cheogram e Conversations atingem 91,1%. Manter inicialmente como controles de XMPP e notificações. FOSS Browser e Privacy Browser atingem 84,8%. Os dois leitores QR alcançam só 23,8%. Não substituir pela categoria.
- **37 APKs têm Δ Binder zero.** Notes continua valioso por edição e persistência. mpv tem backend nativo distinto do VLC.
- **19 APKs declaram processos adicionais**, 17 com esse motivo isolado. Investigar quando o componente é ativado em F-Droid, VLC e NewPipe. Não criar processos especulativos nem remover controles.
- **114 de 407 ELF ARM64** apresentam risco de alinhamento em oito APKs (#18, 25, 28, 40, 55, 58, 79 e 81). Tux Paint responde por 98. Há ainda PT_INTERP, segmento fora do recorte, limite ZIP em SimpleX e Fennec e assinatura v1 no #68. Os motivos se sobrepõem.
- libflutter.so aparece em #5, 10, 39, 40, 47, 56 e 89. #40 tem risco de 16 KiB e #47 declara processo auxiliar. React Native aparece em #88 e #100. Tuner #70 não tem marca de biblioteca reconhecida pelas regras. Não concluir ausência.
- **Lacunas.** Não encontrei chamadas android.media.midi pelas regras nos 100. O sintetizador #18 não testa portas MIDI. [MIDICtrl](https://github.com/MartiniMoe/MIDICtrl) e CUPS Printing adicionariam três pares cada, mas ambos receberam recusa v1. GPSTest foi recusado pelo namespace e HomeFeed pela falta de launcher. Webview Kiosk oferece 21 pares inéditos, muitos de política de dispositivo. Isso não justifica privilégios adicionais.

## Método e rastreabilidade

1. [Índice F-Droid](https://f-droid.org/en/docs/All_our_APIs/) de 20/12/2026, SHA-256 3305124d046ece4ec8930f3be8530edda66c7990972f9271bf8b7d485a69c3a2. Conferidos pacote e versionCode pelo manifesto e SHA-256 dos 151 APKs. A amostra de 51 alternativas foi dirigida às lacunas, sem pretensão de ótimo global.
2. macOS ARM64, Python 3.11, Java 25, aapt 35.0.0 e dexlib2 3.0.3 do SDK. Classes e instruções de chamada nos [DEX](https://source.android.com/docs/core/runtime/dex-format). [Regras](capacidades.tsv) associam APIs a responsabilidades candidatas. Marcas de classe não provam versão da biblioteca ou uso ativo.
3. Cruzamento de assinatura DEX exata com 26 JARs da AET-030. Localizar proxies que chamam IBinder.transact. Seguir até três arestas no framework, dentro da classe ou em direção a interfaces candidatas. Agrupar por interface e método, sem duplicar sobrecargas. Inclui callbacks. A cadeia é **uma rota possível, não uma transação observada**. [Binder](https://source.android.com/docs/core/architecture/ipc/binder-overview) também pode atender localmente. Reflexão, JNI, ofuscação e código opcional limitam a inferência. A inspeção de PT_LOAD e DT_NEEDED não certifica [compatibilidade integral de páginas](https://developer.android.com/guide/practices/page-sizes).
4. Cada Δ usa diferença em relação à união anterior. Jaccard é interseção dividida por união. Recalcular os cenários com 100 IDs distintos e verificar perdas sobre a carteira inteira. Não somar ganhos isolados sem deduplicação.
5. CLI 0.15.0+106, SHA-256 c7ae70f0f6180c3f2e0cec9d756285c619c5196334788e1debbc4b9080baa1cd. Preflight em série, sem inferir aceitação final. Evidências locais de 21/12, prefixo run-20261221, 203502.xuEgOBki e 203852.aWx4VUD6. Extração consolidada 204017.rgdpecHh. A próxima validação é funcional e diferencial em lote, com eventos por consumidor.

### Reprodução em diretório vazio

Usar os mesmos JARs, CLI e índice. A origem pública pode deixar de servir versões antigas. Prever 4,34 GB de transferência e espaço de trabalho. Preservar saídas com evidence-run. Não redistribuir os APKs.

~~~sh
export AUD="$PWD/tasks/evidencias/154/auditoria"
export SDK="$HOME/Library/Android/sdk"
export CLI="$PWD/target/release/aether"
export JARS="$PWD/target/differential/aet-030-alarm-upstream/assets-clock"
cd "$(mktemp -d)"
curl -fsSL https://f-droid.org/repo/index-v1.jar -o index.jar
python3 "$AUD/index.py"
python3 "$AUD/fetch.py"
bash "$AUD/scan.sh" "$JARS"/framework*.jar "$JARS/telephony-common.jar" "$JARS/updatable-media.jar" *.apk
python3 "$AUD/summarize.py"
python3 "$AUD/preflight.py" "$CLI"
python3 "$AUD/report.py"
python3 "$AUD/verify.py"
node "$AUD/validate.js"
~~~

A pasta entrega contém a seleção aprovada em selecao-aprovada.csv, o painel HTML, matriz CSV, tabela inversa por operação e ZIP com um JSON por APK. A seleção, o catálogo, os marcos e os critérios de aceite permanecem inalterados.
