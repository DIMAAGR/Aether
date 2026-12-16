# Campanha Android 15 no Mac · 16/12/2026

[Painel de seleção do Input](painel.md) · [Retomada gráfica, foco e recibos Metal](retomada.md) · [Corpus e decisões de admissão](matrix.md) · [Inventário técnico](inventory.json)

## M06

[Regressão integral de 16/12](lote-m06.md#aprovação-gráfica--16122026) · 43/43. Os resultados abaixo preservam as tentativas anteriores.

Mac Apple Silicon de 8 GB, macOS 27.0, páginas de 16 KiB, Rust 1.100.1 e build release com keystore. Cada caso usa um volume previamente provisionado e um novo processo. A primeira série 217c387e58 confirmou retirada, mas falhou ao capturar as janelas. A série 32741c0967 leu o destino Metal de cada aplicação com um blit compilado apenas no teste. O primeiro e o último drawable confirmado antes de pedir fechamento têm recibo positivo. As imagens abaixo são miniaturas. Não registram o restante do desktop e não substituem a comparação de pixels com a referência. O caminho normal não aloca esses dois buffers de diagnóstico.

| APK próprio | Primeira apresentação observada | Recibos | Evidência inicial | Antes do fechamento |
|---|---:|---:|---|---|
| Hello | 13,460 s | 1 | [Hello, Android!](hello-first.png) | [inalterado](hello-close.png) |
| Counter | 21,557 s | 64 | [0](counter-first.png) | [3 após três cliques](counter-close.png) |
| Input | 20,278 s | 17 | [dois campos](input-first.png) | [Olá copiado ao segundo](input-close.png) |
| Layout, repetição 73ca35920a | 13,474 s | 26 | [linha 1](layout-first.png) | [linhas 8 a 20](layout-close.png) |

Os quatro fecharam com revogação, pausa, parada, destruição e código 0. Layout também passou em 32741c0967 sem arraste. A repetição mudou o conteúdo AppKit de 300 × 667 para 252 × 560 pontos e enviou o arraste pelas coordenadas da nova vista. O produtor manteve 1200 × 2667. A reconfiguração Android ainda não foi comprovada. Os tempos incluem observação por arquivo e compilação, com carga concorrente de inventário. Cada valor é uma amostra diagnóstica e não uma baseline de desempenho.

No par 0099cdc03d, as duas sessões terminaram com código 0, mas a primeira não recebeu o clique após a reativação. O teste recusou o par. A repetição e21c7e1a76 não obteve a primeira apresentação. O drawable foi descartado e o limite de 20 s expirou. O relógio civil do host avançou cerca de 45 minutos entre verificações. Isso não prova a causa da falha.

## Procedência e controle de acesso

O lote 87ae08ab97 gerou 27 inspeções aprovadas e 31 casos bloqueados, incluindo a obtenção de dois módulos ausentes. A ausência de um artefato bloqueia a respectiva avaliação de admissão. Nos outros 27, o diagnóstico estático do doctor terminou indeterminado (7). A validação de assinaturas com SDK 36.1.0 no perfil API 35 é separada. O teste de negativa usa a mesma leitura da instalação via `install --check`, sem criar ambiente. Dezenove arquivos estão fora das fixtures próprias e oito ultrapassam o limite da CLI visual. Nenhuma execução externa foi autorizada. Faltam limites do host, isolamento entre consumidores, política de modos e validação criptográfica integrada. Não há exceção de hash para o corpus.

O AVD local contém substituições Google. A imagem default ARM64 r02 veio do [catálogo Android](https://dl.google.com/android/repository/sys-img/android/sys-img2-3.xml), com hash do ZIP conferido e SHA-256 fixados em compat_sources.py. Foram lidas as partições system, system_ext e product com debugfs em modo de leitura, incluindo os avisos de licença de cada uma. Launcher3 é a variante QuickStep. O índice v2 foi validado pelo entry.jar assinado com a [chave publicada pelo F-Droid](https://f-droid.org/en/docs/Release_Channels_and_Signing_Keys/). O inventário inclui hash, certificados e dependências declaradas. Não redistribuir os APKs. Nenhum emulador foi iniciado.

## Retomada

Executar na raiz provisionada. Os lotes geram eventos do painel, resultados e logs em target/differential/m05-suite-*. O corpus usa cache privado em target/compat e reserva 2 GiB livres. Para repetir um subconjunto, passar apenas os nomes ou IDs após `test corpus`. O snapshot do catálogo está fixado. Uma versão mais recente requer conferir novamente a assinatura e atualizar os hashes.

```sh
target/release/aether test visual m06-hello-ba0a56b8ac m06-counter-ba0a56b8ac m06-input-230977eed0 m06-layout-5a03477127
target/release/aether test visual --pair m06-counter-ba0a56b8ac m06-counter-06653d3d0f
target/release/aether test corpus --resume m05-suite-87ae08ab97
python3 tests/differential/compat_report.py target/differential/m05-suite-87ae08ab97
```

## Regressão, falha de apresentação e limpeza

O lote 8f23058c0e executou os quatro APKs após a alteração do leitor de descritores. Todos receberam descarte do primeiro drawable e falharam sem recibo positivo. CGDisplayIsAsleep retornou 1 durante a bateria. O caso já estava em andamento quando a vinculação de foco foi reforçada, portanto o conjunto não comprova a nova regra. A espera do ensaio agora usa a notificação de despertar do NSWorkspace por até dez horas e verifica CGDisplayIsActive e CGDisplayIsAsleep antes de abrir um ambiente. O teste não acorda a tela nem modifica a política de energia. `sh tests/differential/resume_visual.sh` repete uma vez os quatro controles e os pares Counter/Counter e Counter/Layout. A indisponibilidade não equivale a aprovação.

[Contadores Darwin e limpeza](metrics.jsonl) · A leitura 013800.ExpFpcGY correlacionou os eventos de cada PID e os contadores pelo início observado do processo. Nos quatro casos de 32741c0967, 44/44 workers registrados foram recolhidos em cada sessão sem kill solicitado. Em 8f23058c0e, 38/38 foram recolhidos em cada sessão, 12 por sessão com kill solicitado. Isso comprova a coleta dos filhos registrados, não a ausência de outros processos ou memória residual. O teste de descritores teve escopo próprio.

| APK em 32741c0967 | CPU observada (ms) | Wakeups ociosos observados | Maior footprint individual observado (MiB) |
|---|---:|---:|---:|
| Hello | 8635,85 | 11 | 205,24 |
| Counter | 11180,14 | 17 | 160,44 |
| Input | 9364,72 | 6 | 203,55 |
| Layout | 9854,86 | 1 | 148,88 |

CPU e wakeups somam somente intervalos entre amostras de 10 dos 44 workers. CPU concorrente não mede latência. O maior footprint é de um único processo em um instante amostrado. Não é a soma ou o pico da sessão. Reprodução com `python3 tests/differential/visual_metrics.py target/differential/m05-suite-{32741c0967,73ca35920a,0099cdc03d,8f23058c0e}` em zsh. Não há base para estimar FPS sustentado ou percentis de latência.

## Foco, autorização e descritores

A concessão de foco enviada ao InputFlinger fica na autoridade do display. Exige camada, PID, UID, pacote e os três handles do canal correspondentes. A troca ou retirada do alvo invalida a concessão. A entrega exige cena atual confirmada pelo listener, produtor autorizado e quadro já apresentado. O teste 013448.DcTXaMjs aprovou 39 casos de display, inclusive troca do token de janela com reutilização do número do canal. A validação gráfica integrada dessa mudança ainda aguarda display disponível.

O lote 013339.gumf3201 conferiu IOSurface, textura Metal e 20 transferências locais no mesmo leitor usado pelo AppKit. A fila recusa escritor, PID alheio, frame zero, múltiplos direitos, EOF em cada posição do cabeçalho e um par que deixa o cabeçalho incompleto sem fechar. O prazo de 250 ms só se aplica ao restante do cabeçalho no socket privado após a transferência do descritor. O leitor libera os direitos rejeitados e volta a receber um quadro válido. Saldo zero no controle isolado. O teste não cobre fences de produtor GPU ou morte de um APK com outro no mesmo ambiente.

Lote 3d667315b2, 013627.ngs0Vsr1 · 23/23 em local, sandbox e baseline M00. No sandbox houve 42 processos recolhidos, 5 negativas, 6 verificações de revogação e readiness final falsa.

## Evidência por geração

O lote 87ae08ab97 confrontou as assinaturas e os hashes dos 27 APKs com o adaptador do Aether. O lote 717c4e8f76 reutilizou as 27 inspeções estáticas negativas. Cada reaproveitamento requer correspondência do APK e das ferramentas registradas, inclusive o binário da CLI. A recompilação pode invalidar o cache. O parâmetro de compat_report.py identifica o lote a publicar. A retomada gera outro identificador. A bateria termina com código diferente de zero quando há casos bloqueados.

O controle 014154.FqP2zIKG aplicou Vision localmente às imagens dos quatro drawables da tabela e às referências Android conferidas por SHA-256. Conferiu saudação, mudança do contador, transferência de Olá para o segundo campo e deslocamento das linhas. A leitura rápida confunde zero e a letra O também na referência. A comparação do Counter exige a mesma leitura das imagens rotuladas do Android e a sequência de entrada é verificada à parte. O sufixo CJK do Input continua sem confirmação. O teste 014203.10Bvf8Sa recusou o par 0099cdc03d cujo primeiro contador terminou em 2.

A repetição de logs 014535.pnd655Tu aceitou sete encerramentos normais, recusou quatro saídas com retirada forçada e rejeitou 49 alterações individuais dos critérios de limpeza. A verificação 014716.BOsyI3Db comparou o PID registrado pelo supervisor com entrada e finish em sete sessões. Recusou 21 controles negativos em memória com PID alheio, janela duplicada ou finish ausente. Na próxima execução simultânea, os identificadores de janela, PID e geração devem ser distintos. Reproduzir logs não demonstra isolamento no transporte real nem aprova o par.

A regressão ece9958a1b observou WouldBlock após soltar uma reserva de abertura. Uma duplicação de descritor pode prolongar o flock sem que o log determine a causa original. O guard da CLI agora libera a reserva explicitamente. O teste 014429.PlDSo6j4 manteve uma duplicata viva e verificou exclusão e reaquisição imediata. O lock do supervisor permanece independente. O lote 4521913381 passou nas unidades e no sandbox mas encontrou código sem uso na build sem Keystore. Após condicionar a função ao perfil do chamador, a M00 isolada passou em 8773764fad.

Regressão integrada 014646.rV3EKGKA, lote 78ac1e92af · 23/23 aprovados em local, sandbox e M00. O sandbox recolheu 42 processos com 12 SIGTERM, zero SIGKILL, cinco negativas, seis controles de revogação e prontidão final retirada. O lote não inclui apresentação em tela.

## Revogação durante saturação da entrada

O supervisor interativo escrevia pacotes de 13 bytes no stdin do serviço em modo bloqueante. Se o leitor parasse com o pipe cheio, a thread deixava de observar o kqueue. A escrita agora é atômica e não bloqueante. Ao receber EAGAIN, o supervisor suspende a leitura da origem, preserva o pacote, observa espaço de escrita e mantém a retirada de autoridade prioritária. A fila em Python fica limitada a uma leitura de 4096 bytes e até 12 bytes incompletos. A espera por espaço tem limite de dois segundos mesmo em janelas sem fechamento programado, respeitando o prazo menor já estabelecido. A saída restaura o modo anterior do descritor. O valor de dois segundos é uma política do laboratório sujeita a revisão com o perfil gráfico.

O controle 014934.0QrImjJX passou nos seis métodos de `python3 tests/differential/visual_identity_test.py -v`. Oito cenários no supervisor real com processos descartáveis, sem APK, cobriram prazo externo, saturação sem prazo externo, retomada com rejeição de fechamento duplicado, revogação do armazenamento, morte do produtor, PID alheio, pacote parcial e morte do apresentador. O leitor recuperado recebeu exatamente um pacote após os bytes de preenchimento. O broker permaneceu vivo até a limpeza do caso. Todos os filhos ficaram com status final. O lote 593a5a6512 bloqueou as quatro provas gráficas antes do worker por display em repouso. O controle não prova a sobrevivência de outro APK nem estabelece limites globais de memória, CPU ou descritores.

A regressão a378880d06 registrou ESRCH num filho curto. A hipótese é uma saída concorrente ao registro no kqueue. O Core consulta o Child original, com até três novas tentativas de registro apenas em ESRCH, cada uma limitada a 1 ms de espera dentro do prazo original. O controle 015024.9Z3BPELm passou em cinco testes, incluindo 64 filhos em quatro fluxos concorrentes com códigos e saídas independentes. O teste não garante que o escalonador reproduziu a janela da corrida.

O lote d768683a03 aprovou 5/5 incluindo o par headless. As janelas temporais entre activity.spawn e session.stop.requested se sobrepuseram por 2724,50 ms. Os dois ambientes preservaram a custódia. Em paralelo houve duas falhas de EOF imediato na M00 do lote 8d04e27c14 (390/392). O estresse de criação de filhos compartilhava o processo das unidades de canais. Uma cópia transitória pode atrasar EOF, hipótese ainda sem rastreamento do descritor. O estresse passou a executar em tests/supervisor.rs, em processo separado. Os seis testes de canal passaram em 015206.Lqpd2q8F e os 64 filhos em 015211.mjuMCfU7. As duas verificações de EOF imediato permanecem inalteradas.

A sequência cb9aa97f90 passou 24/25, incluindo o par e a M00 (392/392). No sandbox o cliente ainda estava vivo quando expirou a espera de 12 s pelo componente assinado, antes da solicitação de desbloqueio direto no lote aet-030-window-manager-verified-e6f3196c. A repetição 72494683c9 passou 4/4, incluindo sandbox e M00, sem mudar prazos, política ou APK. A causa da intermitência continua aberta.

Repetição integrada f196e9f9d4, 015509.rcQ22cHD · `target/release/aether test local sandbox pair baseline` aprovou 25/25 com M00 392/392. O par é headless. O lote de retomada gráfica 013613.C8CCrIcR aguarda disponibilidade física do display por até dez horas a partir de 01h36, horário local. Acompanhar stdout.log desse lote para os identificadores das execuções visuais.
