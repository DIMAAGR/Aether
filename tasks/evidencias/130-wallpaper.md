# M05 · dependência de decoração e prontidão

## Causa da espera de 30 segundos

A composição de teste não oferece ImageWallpaper do SystemUI. Nos logs da sessão com o produto original o WallpaperManagerService tenta ligar esse componente sem sucesso. O APK de plataforma declara config_enableWallpaperService e config_checkWallpaperAtBoot ativos. Em [DisplayContent.java r1](https://android.googlesource.com/platform/frameworks/base/+/android-15.0.0_r1/services/core/java/com/android/server/wm/DisplayContent.java#4860), a ausência de TYPE_WALLPAPER desenhado nessas condições basta para manter a espera, mesmo que a Activity esteja desenhada. [WMS](https://android.googlesource.com/platform/frameworks/base/+/android-15.0.0_r1/services/core/java/com/android/server/wm/WindowManagerService.java#3846) programa o prazo e consulta cada display em performEnableScreen. Ao expirar, força a habilitação. O tempo para iniciar o serviço, por exemplo 13 ms em 222af1c0, não representa o custo causal dessa dependência.

A alternativa do [produto Android](https://source.android.com/docs/setup/create/new-device) aplica uma sobreposição AAPT2 na ligação dos recursos, antes da assinatura pela autoridade local. [SystemServer r1](https://android.googlesource.com/platform/frameworks/base/+/android-15.0.0_r1/services/java/com/android/server/SystemServer.java#2246) deixa de iniciar o serviço sem provedor. O WMS original continua verificando as janelas existentes. Nenhuma alteração em config_checkWallpaperAtBoot, política de keyguard, boot, timers ou APK de referência. A troca de produto não habilita o acesso CE. [Direct Boot](https://developer.android.com/privacy-and-security/direct-boot) permanece obrigatório para componentes que funcionam antes da liberação de CE.

## Reprodução no mesmo Mac

Perfil com assinatura de teste e fontes r1 fixadas na [receita](../../tests/fixtures/aosp-profile/README.md). Build 132015.1iPZxtF0. AAPT2 36.1.0 dump resources, 131933.j2aZKxbH e 132202.CV4ItNAD. O diff completo das tabelas contém uma única troca, true para false em 0x01110183. SHA-256 do framework-res.apk do controle 1facfaf91ee8d4653309139c0f8751b1076232f17123a11faebc842e8f2a16cb e experimental 3e20b77d0299136c6a02f6877f32ff57c4483bc7954abcccf2c1dea006c19a5d. A admissão continua exigindo hash exato, domínio do SystemServer e permissões de leitura. A variável de ensaio AETHER_TEST_NO_WALLPAPER=1 escolhe o produto. Removê-la restaura o controle.

Três tentativas com volumes copiados via cp -cR terminaram em invalid data no M03, antes do marco observado. ead0c202 precedeu a inclusão do novo hash no contrato de exportação, 8c9e0ed8 já o incluía e a9577217 repetiu o erro com o controle. Os clones não são equivalentes a uma reabertura da identidade original. Não atribuir a falha a uma verificação específica sem isolamento. Nenhuma verificação de integridade foi removida. A primeira execução no volume original b5b40630 passou com sete eventos e sem timeout. Não entra nas estatísticas.

A [campanha](../../tests/differential/wallpaper_campaign.py) usa o mesmo volume de instalação existente, reaberto em série. Preserva as gravações legítimas entre sessões e verifica o hash de settings_secure.xml. Cada execução recria processos e concessões. Não confundir esse regime com primeiro provisionamento ou abertura quente em ambiente ativo. Medição com contadores ligados, sem sample, media.metrics desativado. O coletor restaura a máscara do chamador antes de cada comando. Prefixo local run-20261215-. O [relatório](../../tests/differential/wallpaper_report.py) separa a confirmação de identidade, o ciclo e o custo. Exclui das estatísticas de tempo as falhas e divergências de relógio. Verificação adicional entre a criação do diretório de evidência e a gravação do status, tolerância de 1 s. Não usar esse relógio como cronômetro do aplicativo.

```sh
python3 tests/fixtures/aosp-profile/build.py build --no-wallpaper
python3 tests/differential/wallpaper_campaign.py target/bench/qgk/wallpaper.jsonl
python3 tests/differential/wallpaper_report.py target/bench/qgk/wallpaper.jsonl tasks/evidencias/130-wallpaper
```

## Caminho crítico

No primeiro par com janela mínima, do início do comando até Application foram 53,61 s no controle e 22,62 s no produto sem serviço. No segundo lançamento, session.prepare ocorreu aos 1,14 s, managed.spawn aos 5,21 s, shell.spawn aos 14,50 s, home.spawn aos 17,90 s, confirmação do Zygote aos 20,15 s e activity.spawn aos 20,70 s. Esses tempos são acumulados. O evento de Zygote só permite retomar a verificação de identidade. Permanecem a espera legítima pela elegibilidade e o custo de abrir cada ART. A consulta a init.svc.bootanim foi negada pela ausência da área de propriedades na sessão. Repetir com a área imutável autorizada e vazia para comprovar a ausência do serviço independentemente dessa falha.

[Ensaios](130-wallpaper.tsv) · [estatísticas](130-wallpaper-stats.tsv) · [processos](130-wallpaper-workers.tsv) · [intervalos por thread de pelo menos 50 ms](130-wallpaper-spans.tsv). A duração exclusiva desconta a união dos filhos observados na própria thread, inclusive os menores que 50 ms. Pode conter espera ou tempo sem instrumentação. Não somar atividades paralelas. A CPU vem dos contadores Darwin nos limites de observação de cada processo.

## Resultado das 12 execuções intercaladas

Dois pares por HOME funcional, um por controle negativo. A ordem do produto dentro de cada par depende da variante. O cache persistente e a ordem podem afetar diferenças menores. Mediana do comando até o callback Application em segundos, MAD entre parênteses. CPU em segundos e wakeups de interrupção são somas dos processos instrumentados em suas respectivas janelas, sem inferir o pico simultâneo.

| HOME | Serviço declarado | Serviço ausente | Diferença | CPU | Wakeups |
|---|---:|---:|---:|---:|---:|
| Aether com janela | 53,306 (0,304) | 22,341 (0,277) | 30,965 | 18,207 → 16,180 | 23264 → 9034 |
| Original | 64,162 (0,091) | 32,123 (0,172) | 32,039 | 19,331 → 17,004 | 34979,5 → 15626 |

O timeout ocorreu nas quatro aberturas com o serviço declarado e em nenhuma das quatro sem ele. A intervenção elimina o bloqueio de 30 s. A diferença restante entre medianas inclui variação nas demais etapas. As oito execuções receberam sete eventos, preparação CE, desbloqueio e retirada supervisionada. O intervalo de Displayed até FinishBooting da original persistiu entre 9293 e 9637 ms. Na mínima os eventos ficam em threads diferentes, separados por 1 a 2 ms. Não somar esse intervalo ao tempo de serviço.

Os quatro controles negativos, sem HOME e com a transitória, mantiveram o usuário bloqueado e não resolveram o componente. O relatório 133851.nMVHrhjx saiu com 1 por descontinuidade na sétima execução f2ae94ea. O controle funcional passou. A divergência começou antes da janela de espera da shell, daí a verificação adicional do relógio. O TSV conserva a linha e as estatísticas não a usam. Repetir separadamente com --repeat 7 e outro caminho de ledger e prefixo de relatório.

Em 5b5e6f5f os maiores intervalos exclusivos da thread principal do SystemServer foram create package manager (1457 ms), StartAudioService (1098 ms) e InitBeforeStartServices (995 ms). A criação de fontes em outra thread (415 ms) e prepareAppData (260 ms) não são ganhos aditivos. A identidade do pacote e a preparação dos dados continuam obrigatórias. O custo de áudio exige separar a política consumida pelo framework de qualquer dispositivo. Na preparação anterior ao servidor, a prova negativa de propriedade incompleta ocupa um intervalo de 2 s por construção. É um controle do harness. Sobrepor apenas o trabalho independente, mantendo resposta, prazo e validação.

A repetição isolada do controle transitório no mesmo produto passou em 133854.q3cslhrC, conferida em 133956.kA41qxKe sem divergência de relógios. [Linha separada](130-wallpaper-repeat.tsv). A série original mantém sua reprovação temporal.
