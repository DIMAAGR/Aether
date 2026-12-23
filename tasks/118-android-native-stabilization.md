# AET-118 — Validar e estabilizar aplicações Android nativas antes do Flutter

[Medições de referência](evidencias/043/README.md) · A coorte controlada usa quatro APKs. Os 27 APKs externos inspecionados permanecem bloqueados e dois itens estão ausentes da imagem.

[Campanha de 16/12](evidencias/118/README.md) · [Matriz de admissão](evidencias/118/matrix.md). Critérios ainda abertos.

**Dependências** — M06 aprovado com AET-033, 039 e 069 para fixar os controles próprios. Concluir a campanha de otimização e integrar AET-130 antes de ampliar para outros apps. Terceiros exigem também AET-062.

**[Consolidação dos marcos](../docs/research/consolidacao-pos-m06.md)** — O headless e uma imagem estática não cobrem interação. Fixar primeiro os APKs próprios e seus oráculos de referência. Depois ampliar o corpus somente com admissão válida.

**Aceite e reversão** — Comparar Hello, Counter em duas instâncias, Input e Layout antes e depois de cada troca. Medir primeiro frame, resposta, falhas e interferência. Provar fechamento, morte e retomada isolados. Guardar traços e imagens por geração. Em divergência, restaurar o backend de controle e repetir o caso. Aplicar os controles comuns de segurança, lote e evidência do plano.

**Estado** — Concluída em 23/12/2026, com a M00 e a [matriz de encerramento](149-confinamento-hospedado.md#matriz-de-encerramento-do-m07--23122026).


Na consolidação, usar os [controles de HOME e WindowManager](../docs/research/home-window-manager.md) como referência upstream inicial. Aplicar os mesmos casos ao candidato da AET-119 na validação final. Intercalar janela, foco, rotação e duas instâncias com a implementação upstream. Conferir callbacks, proprietário do token e ordem de revogação quando um processo terminar antes do outro.

## Entrega

Executar a etapa Android Native Compatibility & Stabilization entre M06 e M07. Começar com Hello, Counter, duas instâncias Counter, Input e Layout. Selecionar depois apps Java/Kotlin open source por complexidade progressiva. A seleção compara licenças e proveniência e começa por uma Activity simples, depois inclui UI e persistência e, quando o perfil admitir, rede. A execução no Aether depende do recorte de segurança aprovado.

## Critérios de conclusão

- [x] Fixar versão, origem, licença, SHA-256, dependências, APIs, entrada e estado inicial por app. Registrar a mesma prova no Android de referência e no Aether, com falhas de resolução, linking, syscalls, serviços, framework, renderização, interação e isolamento.
- [x] Classificar cada fluxo como funcional, parcialmente funcional, incompatível, bloqueado por segurança ou não testado. Registrar limites, recursos consumidos e reprodução mínima das divergências observadas. Vincular incompatibilidades relevantes a tarefas.
- [x] Passar três execuções intercaladas com a mesma entrada por cenário obrigatório, incluindo falha independente, isolamento e recuperação do M06. Nos três ciclos, verificar liberação de processos, memória mapeada, superfícies e recursos da sessão. Usar uma janela de tolerância documentada para observações do host que não sejam determinísticas.
- [x] Demonstrar no conjunto de fixtures nativas o recorte necessário ao Flutter release inicial, incluindo linking/JNI, ciclo de vida de Activity, superfície, entrada e encerramento. Corrigir qualquer bloqueio crítico nesse recorte ou manter M07 bloqueado. Preservar M00, oráculos de segurança e limitações classificadas dos demais apps.

[Roadmap](../docs/roadmap/roadmap.md#android-native-compatibility--stabilization) · [Aplicativos reais](070-compatibilidade-apps-reais.md) · [Compatibilidade Flutter](050-flutter-apk-release.md)

## Bateria estática de APKs externos

17/12/2026 · Decisão do mantenedor. Sem alterar o ADR 076 nem a AET-062, um APK externo escolhido pelo mantenedor passa por uma bateria estática ao fim de um build novo e depois a cada três a cinco builds, para acompanhar regressões das otimizações. A lista começa com uma calculadora e cresce aos poucos. A execução continua bloqueada até a consolidação e a admissão. [external_battery.sh](evidencias/118/external_battery.sh) copia o APK para um diretório privado, executa inspect, assinatura, doctor e listagem ZIP, exige recusa de install e run com código 3 sem novo ambiente e resume os contratos contra o perfil atual: SDK alvo acima de 35, launcher por activity-alias, DEX, ABIs, alinhamento de 16 KiB e assinante fora dos pinos. Resultados em tasks/evidencias/118/external/<rótulo>.jsonl.

O primeiro candidato recebido, Downloads/F-Droid.apk, era o F-Droid 2.0.3 (org.fdroid.fdroid, SHA-256 dac55a0d17b1edf7e7286b48cfbd70c7c52fbb32a00af062c68830a437c47959) com o disfarce de calculadora como activity-alias inicial. O mantenedor o substituiu por uma calculadora. O ensaio a seco da bateria com ele aprovou os passos e as duas recusas, e sua saída não foi mantida.

### Calculadora · referência no build 34

[calculator-b34.jsonl](evidencias/118/external/calculator-b34.jsonl) · Fossify Calculator 1.4.0, org.fossify.math, versionCode 10, SHA-256 7c5443c22d6d62c67dfe80df33ea9161ff0fa440f92590bcb45d7008b57613ed, assinante affdb124…f292 fora dos pinos. minSdk 26 e targetSdk 36, acima da referência Android 15 (API 35). Um DEX com 5280 classes. 33 Activities e 19 activity-alias. A Activity inicial é o alias SplashActivity.Grey_black, de troca de ícone. Uma biblioteca arm64, libandroidx.graphics.path.so, com três PT_LOAD compatíveis com páginas de 16 KiB. Inspeção, assinatura v-scheme lida, doctor indeterminado (código 7) e ZIP aprovados. install e run recusados com código 3 antes de qualquer ambiente.

### Calculadora · build 35

[calculator-b35.jsonl](evidencias/118/external/calculator-b35.jsonl) · Mesmos resultados do build 34 em todos os passos, mudando só a versão. O roteiro passou a reaproveitar a cópia privada quando o digest confere. Em 17/12 o mantenedor pediu a execução da calculadora e escolheu isolar primeiro: [AET-149](149-confinamento-hospedado.md) e [ADR 079](../docs/decisions/decisoes.md#adr-079--confinamento-do-worker-hospedado-antes-de-apks-de-terceiros). A bateria continua estática até a prova de isolamento efetivo.

### Calculadora · build 38

[calculator-b38.jsonl](evidencias/118/external/calculator-b38.jsonl) · Mesmos resultados do build 35 nos sete passos e no resumo de contratos, mudando só a versão. A instalação e a execução continuam recusadas com exit 3, sem ambiente novo. O build 38 já executa código nativo de APK no worker confinado ([AET-149](149-confinamento-hospedado.md#resultado-do-build-38)). A calculadora traz uma biblioteca arm64 alinhada a 16 KiB, que passa a ter caminho de admissão. A admissão em si espera os builds 40 e 41.

Lacunas para uma admissão futura, sem execução nesta fase: o catálogo atual recusa launcher por activity-alias, o assinante não é pinado, o SDK alvo excede a referência e a política de capacidades de terceiros ainda depende da AET-062.

### Calculadora · build 44

[calculator-b44.jsonl](evidencias/118/external/calculator-b44.jsonl) · Mesmos resultados das rodadas [b40](evidencias/118/external/calculator-b40.jsonl) e [b41](evidencias/118/external/calculator-b41.jsonl) nos sete passos e no resumo de contratos, mudando só a versão. Desde o build 40, a calculadora tem linha revisada em `admitted-apps.lock` (assinante pinado). Por isso a verificação estática de instalação passa ("perfil visual reconhecido para org.fossify.math, sem concessão de execução"), e a abertura pertence à bateria funcional da [AET-149](149-confinamento-hospedado.md#build-42--roteiro-funcional-genérico). O build 44 ([AET-150](150-camada-linux.md#resultado-do-build-44)) muda só o custo das consultas de memória do convidado. Próxima rodada entre os builds 47 e 49.

### Calculadora · build 47

[calculator-b47.jsonl](evidencias/118/external/calculator-b47.jsonl) · O resultado é igual ao do [b44](evidencias/118/external/calculator-b44.jsonl) nos sete passos e no resumo de contratos. Só a versão mudou. Os builds 45 a 47 ([AET-150](150-camada-linux.md#build-45--outside-por-janela) e [AET-143](143-quadros.md#resultado-do-build-47)) mexem só em consultas de memória do convidado, na fila de quadros e na liberação de buffers, nada que a verificação estática observe. Próxima rodada entre os builds 50 e 52.

## Fechamento dos critérios · 23/12/2026

| Critério | Evidência |
| --- | --- |
| Identidade e mesma prova nos dois sistemas | [Inventário e campanha](070-compatibilidade-apps-reais.md#campanha-contra-o-android-de-referência--23122026) dos 14 apps do M07, mesma entrada no Android 15 e no Aether |
| Classificação por fluxo | [Catálogo](154-catalogo-de-compatibilidade.md): 14 apps funcionais nos percursos do marco. Som, impressão, vídeo, contatos do sistema e WebView têm marco próprio |
| Três execuções intercaladas | 42 de 42 sessões com saída 0, sem falha fatal e sem processo restante. A morte forçada e o fim da família de processos estão em [AET-062](062-admissao-apks-terceiros.md#abertura-pelo-launcher--23122026) |
| Recorte nativo do Flutter | [AET-050](050-flutter-apk-release.md) com fixture própria, Converter NOW e McSweepy na campanha |

O macOS devolve a memória mapeada e as superfícies de um processo quando ele termina. Por isso a liberação é verificada pela ausência de processos, e não por contagem de mapas.
