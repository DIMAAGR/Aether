# G12.3 · Metadados do SettingsProvider da imagem

Etapa C, 19/12/2026, sobre `d893002d`, macOS 27 ARM64. Imagem Android 15 r1 de `package_cache::SYSTEM` em target/m05-aosp-profile. APK em system/priv-app/SettingsProvider, SHA-256 `d9fabadd9797bb4f1620375aec7933c2f895fc9dda9bcecf43ffb59e8338473b`. Mesmo arquivo por conteúdo na sessão launch-00 da baseline b55. AAPT2 36.1.0 em `222230.uBF86QAa`. Inspeção local da resposta 30 da captura G9 e das declarações em `222255.Nw1ddgkK`, com dois diagnósticos temporários, sem contá-los como testes de conformidade.

## Origem dos campos

- [Core](../../../src/core/app/activity/system_profile.rs) localiza a entrada única do arquivo no lock existente do produto, abre sob o diretório da imagem com app_snapshot::source e limita a leitura. A [derivação](../../../src/subsystems/android/package/settings_provider.rs) confere o hash dos mesmos bytes antes de abrir o AXML. Só usa o manifesto. Nenhum DEX é carregado e nenhum serviço é iniciado.
- G6 continua recusando sharedUserId para apps de usuário. A imagem exige o pacote do provedor, android.uid.system, processo system, autoridade settings, classe e atributos do perfil. Um segundo provedor ou elementos filhos impedem a resposta. Nome, ícone, label, backup, SDK, ordem inicial e estado de boot direto vêm do manifesto com os padrões de G6.
- O produto verificado fornece o estado de instalação de usuário 0, UID 1000, partição system, privilégio e assinatura de plataforma. A declaração de UID por si só não confere identidade. Política do perfil fixado, sem validação genérica de assinatura. Reavaliar essas premissas antes de trocar a imagem. PackageInfoUtils.java 671–711, 961 e 1003–1008, PackageAbiHelperImpl.java 208–215 e SELinuxMMAC.java 433–464 no r1. A resposta inclui os dois vetores vazios e as flags singleUser e visibleToInstantApps.
- O instante de criação é entrada da composição. No teste é o da própria captura. Todo o ProviderInfo é comparado por igualdade estrutural. O handle do nó e a autorização de quem chama continuam na autoridade de atividades. Falta conectar o modelo à sessão. Em D comparar a resposta Binder, recusas por chamador e ausência de efeito colateral em SystemServer.

## Reprodução local

```sh
export CARGO_INCREMENTAL=0
cargo test --release --features keystore --lib settings_provider_matches_the_captured_holder -- --ignored
cargo test --release --features keystore --lib
cargo clippy --release --all-targets --features keystore -- -D warnings
cargo clippy --release --all-targets -- -D warnings
```

Comparação com a imagem 1/1 (`222630.EKhlK8ZI`). Suíte 571 aprovados e seis ignorados (`222703.Jc1TaHua`), incluindo o teste da imagem executado separadamente. Recusas de digest diferente, APK do Counter, declaração de UID de sistema e atributos ausentes. Clippy `222616.uhMskNLt`, `222624.Zodh1GXG` e rustfmt dos arquivos tocados `222705.WeNrAO8d` com saída zero.

## Aquisição da região por operação (G12.1a)

A autoridade de settings só cria a região de geração no primeiro GET_global autorizado com rastreamento. GenerationRegistry.java r1 150–183 e 208–235, SHA-256 3d37526d27d84fe2. A preparação de coreSettings, a leitura simples e a recusa não criam a região. Falha de criação preserva o valor e permite nova tentativa sem consumir índice. O teste verifica reuso do mesmo descritor somente leitura e liberação da referência local com o dono. Clippy preliminar 000133.pPYJ3Zef passou.

20/12/2026 · Etapa C, evidence-run (hora local). Na ordem rustfmt do recorte, cargo test --release --features keystore --lib (609 passaram e oito ignorados), Clippy release all-targets com e sem keystore (-D warnings). Identificadores 000154.2wtwtnNA, 000154.elDIHNak, 000230.AA3nRv2Q e 000238.fglk9MOV. Saídas zero. Sem boot ou aceite.

Primeira passagem G12.1b em 20/12, rustfmt 000341.tE4oBLwb, biblioteca 000341.iDLWDjs4 (610 passaram, oito ignorados), Clippy com keystore 000420.JsM33cwK. Sem keystore 000428.QCmVvnSn falhou na importação de settings. Os codecs de settings e ABX não exigem keystore. Mantido o recorte do consumidor de flat_record. Rustfmt 000531.LB1jnlGD solicitou ordenar os módulos na fachada Android, corrigido. Biblioteca sem keystore 000616.GpG8qLHy passou 518 com um ignorado, incluindo a projeção de coreSettings.

## Provedor no endpoint de atividades (G12.1b)

O modelo exporta o provedor de configurações por um nó anônimo entregue ao processo ligado na resposta de activity 30. O atendimento pertence à própria SettingsAuthority, sem consulta ao Service Manager ou novo laço. A resposta usa os dois nós locais corretos. As três leituras r1 reproduzem os bytes com a máscara já existente do descritor. Outro UID, outro PID e ausência do vínculo não recebem a região. A política do broker segue em G12.1c.

20/12/2026 · Etapa C, evidence-run (hora local). Na ordem rustfmt do recorte, cargo test --release --features keystore --lib (610 passaram e oito ignorados), Clippy release all-targets com e sem keystore (-D warnings). Identificadores 000543.ltc4a9Ar, 000539.XaSVjLmp, 000531.4ASwekQd e 000519.yXuhgtfB. Saídas zero. Sem boot ou aceite.

## Identidade e região no broker (G12.1c)

O broker confere app admitido, GET_global síncrono e nó 9 para a região de geração hospedada. O supervisor vincula pacote e UID ao papel interno. Controles cobrem outro app, dois donos e referência no mesmo domínio. Mantidas as verificações de arquivos, status e política. Clippy parcial anterior também passou (000746.U9xEmPR3). Falta exercitar a resposta com arquivo no broker e ligar o supervisor.

20/12/2026 · Etapa C, evidence-run (hora local). Na ordem rustfmt do recorte, cargo test --release --features keystore --lib (612 passaram e oito ignorados), Clippy release all-targets com e sem keystore (-D warnings). Identificadores 000837.QrGdwCax, 000838.2Mjytmsq, 000917.erdvEBvV e 000926.Dzp3Rwse. Saídas zero. Sem boot ou aceite.

## Entrega de geração ao leitor (G12.1d)

A primeira consulta GET_global capturada do Counter passa por SettingsAuthority e send_reply no broker local e entrega a região de 16 KiB somente leitura. O avaliador simulado recebeu exatamente duas consultas fd use, uma negada e uma permitida. Status, arquivos proibidos, ausência de settings_read e cancelamento não chegaram à política. A fila ficou vazia após as recusas e o cancelamento. G12.1 implementada na etapa C. Faltam a ativação no supervisor, a política real da sessão e a comparação com Android.

20/12/2026 · Etapa C, evidence-run (hora local). Na ordem rustfmt do recorte, cargo test --release --features keystore --lib (614 passaram e oito ignorados), Clippy release all-targets com e sem keystore (-D warnings). Identificadores 001431.GEJOJUYr, 001431.aFFAiS2l, 001509.Zpp95D7E e 001519.PkeMglci. Saídas zero. Sem boot ou aceite.

## Aquisição explícita do provedor (G12.3b)

O nó anônimo de Settings só atende o processo ligado após a emissão autorizada do holder na operação 30 da autoridade de atividades. A primeira emissão e a repetição entregam as duas referências locais, sem abrir arquivos nem obter região de geração. A região só nasce no GET_global com rastreamento autorizado. Vínculo isolado, PID diferente, outro handle, outro pacote, autoridade diferente ou outro usuário não concedem o uso. O estado pertence à autoridade desta sessão, nunca é compartilhado com o processo seguinte. A emissão na autoridade é distinta da entrega de referências pelo broker.

Correção do encaminhamento anotado na G12.4r. G12.3a exclui acesso a arquivos na chamada Binder. Portanto preparar o ProviderInfo da oferta no host durante a composição visual e adiar a aquisição pelo aplicativo até a operação 30. O primeiro teste, com alterações em cópias locais do pedido capturado, passou em 050111.j6R8IdAs, 050111.dlYqflb6, 050148.qD3zDBjj e 050156.HuuHl0SH (629/8). O controle final usa Writer, verifica cada código de recusa e amplia os casos sem offsets manuais. A comparação integral da conversa G9 permanece separada.

20/12/2026 · Etapa C, evidence-run (hora local). Na ordem rustfmt do recorte, cargo test --release --features keystore --lib (629 passaram e oito ignorados), Clippy release all-targets com e sem keystore (-D warnings). Identificadores 050205.d5Gs50rS, 050205.edMyeZjK, 050240.uNg6uONv e 050247.hJiR5CKe. Saídas zero. Sem boot ou aceite.

## Oferta de Settings na sessão visual (G12.3c)

A preparação da sessão visual instalada reúne a projeção do vínculo, a autoridade da tabela Global e os metadados do provedor fixado na imagem antes de compor a atividade. A identidade comum passa por for_application antes da prova da imagem. O instante do ApplicationInfo do provedor vem de uptime, usando a mesma conversão do app. O adaptador original não participa. A oferta de settings é específica do perfil visual com consumidor observado na captura G9. Sem leitura de APK por operação Binder, serviço global ou aquisição prévia de região.

Controle de imagem local settings_provider_matches_the_captured_holder em 050435.hlgXOJlJ, um aprovado. Primeiro compara todos os campos ao usar o instante capturado. Para a composição com tabelas vazias confere a janela de uptime antes de normalizar apenas esse campo e repetir a igualdade estrutural. A recusa do UID de sistema usa teste sem dependência da imagem. O código da CLI chega à preparação. O executável distribuído permanece no build 61. Faltam a composição do processo e a prova funcional.

20/12/2026 · Etapa C, evidence-run (hora local). Na ordem rustfmt do recorte, cargo test --release --features keystore --lib (630 passaram e oito ignorados), Clippy release all-targets com e sem keystore (-D warnings). Identificadores 050351.O7KGrgfE, 050351.emgy8wRp, 050427.uawrQaVL e 050435.jywnrnnM. Saídas zero. Sem boot ou aceite.
