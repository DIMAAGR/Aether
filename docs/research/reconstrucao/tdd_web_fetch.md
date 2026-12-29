# AET-249 · Propriedade de uma leitura do WebView

## Plano em e8b1e115

Na página Java, Link.onTransact entrega FETCH depois de soltar seu monitor. Fetch.asked agenda QUESTIONS para o cliente, READERS para a origem ou a próxima peça. A busca por inteiro em next e a substituição em head não distinguem duas vidas do mesmo número. Em Swift, Courier.start envia uma pergunta antes de job.open. drop então remove o trabalho e mantém a pergunta retida por Page.waiting até uma resposta que pode nunca chegar. Um cancelamento entre o início e o cabeçalho não chega ao provedor. end de Page em Swift drena callbacks antes de encerrar Courier. Não acrescentar callback durante essa drenagem.

O [cliente Android](https://developer.android.com/reference/android/webkit/WebViewClient#shouldInterceptRequest(android.webkit.WebView,%20android.webkit.WebResourceRequest)) intercepta fora da UI. [WebViewClient do AOSP](https://android.googlesource.com/platform/frameworks/base/+/refs/heads/main/core/java/android/webkit/WebViewClient.java) também delega ao formato String. Conservar as duas formas. [WebResourceResponse](https://android.googlesource.com/platform/frameworks/base/+/refs/heads/main/core/java/android/webkit/WebResourceResponse.java) entrega o fluxo ao provedor. Não copiar código upstream. Mesmos serviços, APIs, privilégios e protocolo de FETCH. O provedor local é compilado com javac 25, release 11, SDK 35, D8 36.1.0 e admissão por digest único. Medir o DEX antes de alterar e repetir o build independente após a mudança. Reverter produto, digest e produtor de cancelamento em conjunto.

- WF1 cancela durante a interceptação. WF2 encerra com a pergunta retida. WF3 troca a geração durante uma leitura até EOF. WF4 cancela durante a abertura pelo resolver e verifica o caminho normal. Cada prova usa uma JVM própria, barreiras explícitas, contadores de resposta, leituras e fechamento. Sem sleeps de agendamento. Não avançar uma resposta revogada nem fechar outra geração. Preservar respostas de cancelamento com número não nulo.
- WF5 exercita o emissor Swift com pergunta em voo e interrupção dentro de didReceive. Desvincular o callback e cancelar sem criar espera pelo cancelamento. Não abrir mais trabalho após a saída.
- WF6 verifica o DEX em dois diretórios temporários, um de cada vez. Registrar ambos. Não instalar ou executar o APK. Um provedor previamente instalado terá de ser reconstruído para esta revisão, sem lista de exceções.
- A prova do WebView real e o diferencial de compatibilidade ainda dependem da fase de validação. Sem opção nova do Settings. A entrega da barreira visual de Page é separada, pois [a API de desenho](https://developer.android.com/reference/android/webkit/WebView#postVisualStateCallback(long,%20android.webkit.WebView.VisualStateCallback)) pede disponibilidade do conteúdo, distinta da resposta JavaScript.
## Execução em macOS 27 ARM64, 29/12/2026

Python 3.11.6, JDK 25, D8 36.1.0 e Swift do SDK local. Para repetir, executar `python3 -B -m unittest "$(awk -F '\t' '$1=="R249-WF1" {print $3}' tests/reconstrucao/cases.tsv)"` e substituir o número individualmente. Os recibos locais sob run-20261229- usam a entrada exata de unittest. A tentativa 050501.JpEsxxsr de restringir heap por JAVA_TOOL_OPTIONS interferiu na identificação da versão de javac antes do build. A referência 050508.x4YRwlTl com ambiente normal reproduziu o DEX 7dd600b6… já admitido.

| Controle | Red | Green | Após Page |
| --- | --- | --- | --- |
| WF1 | 050504.aqfcVNrm | 050724.jCivV4Nv | 051645.g0ZMZ1vA |
| WF2 | 050514.YT2IaCoL | 050725.4BB1vtVH | 051645.08LpDMeH |
| WF3 | 050514.hHMXSF99 | 050725.ZKYk41UK | 051646.hn0ItyUm |
| WF4 | 050515.OGkHZULJ | 050726.4eTQfifg | 051647.W0UmOex5 |
| WF5 | 050726.cgBFkbxp | 050759.CMWm2wcV | 051647.s0GyjJnQ |
| WF6 | 050728.KmESNGdA | 050800.qRElnnKT | 051315.9WFedRAk → 051329.N4EmFRGR |

Os fluxos revogados ficavam com zero fechamentos em WF1, 2 e 4. Em WF3 o fim da primeira vida fechava a segunda. Agora cada dono termina uma vez. Os executores são os do produto, com endpoints Android controlados. FetchSource resolve a origem sem poder publicar um stream. Fetch captura a identidade antes da fila, reivindica a resposta sob o monitor e chama o cliente ou o transporte fora dele. O lado Swift elimina a espera antes de mandar o cancelamento sem retorno. Respostas já em trânsito ficam sem consumidor. O cancelamento não força um cliente que bloqueia para sempre a retornar. Quando devolve o fluxo, o proprietário revogado o fecha.

Em WF5 o primeiro cenário passou de uma pendência e uma mensagem para zero e duas. Cancelamento dentro de didReceive de cabeçalho e dados terminou com zero pendências e um e dois eventos respectivamente. Em WF6 os builds independentes concordaram em cada versão, incluindo a intermediária 1998f3d1…. Após [Page](tdd_web_page.md) o único digest aceito é `b406e0f5295f2c1b56a9745bc25d092a4f6f729c5446a50c708262b82a18de22`. O APK anterior requer reconstrução. Observados avisos de APIs obsoletas e acesso nativo de apksigner. Nada instalado.
