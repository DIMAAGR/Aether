# AET-250 · Responsáveis pelo ciclo do quadro em d2642f2a

## Plano prévio

Seguir o [grafo por método](display_fila_2da6.md) com 583, 598, 478, 411, 597, 596 e 604 nessa sequência de seletores R250-DO1–7. Os sete casos Python em display_owners.DisplayOwners verificam separação física, nome único, responsabilidade do filho e existência dos alvos de inclusão e módulos externos. Red de localização separado de comportamento. Preservar texto dos controles congelados e catálogo lógico, as fronteiras de visibilidade, caminhos relativos e as APIs dos dois arquivos locais de apresentação e entrada. O controle estrutural não prova entrega de um quadro ou recebimento pelo cliente.

Para DO8 instrumentar o ponto de escolha de slot em update_overlays com seis vagas, medir o fallback de procura de vaga quando há slot existente e verificar preferência e recusa por lotação. Não mudar a avaliação de leaving.take() em confirm. Para DO9 instrumentar preparação de whole e compose com origem local, remota pendente ou pronta, imagem única e composição necessária. Preservar Image, Mixed e Scene, falhas e reconstrução após materialização. Só mudar produção após Red focal respectivo. Sem GPU, GUI ou convidado. Reverter por origem e por montagem de campanha. Preservar a matriz de [AET-250](../../../tasks/250-apresentacao-controle.md) para os controles integrados.

## Resultado dos cortes

Na árvore em src, as sete fachadas agora são mod.rs. Os blocos de teste externos continuam no local. A comparação com d2642f2a por ctx_execute não encontrou métodos perdidos nas sete distribuições. A única adição nominal foi AppLayers::render. O catálogo compilado e sua identidade pertencem à validação central.

- **583**, subsystems/android/display. geometry reúne finish e os métodos de configuração. session contém os métodos de PrivateDisplay, DisplayRevocation e DisplayView. Tipos e campos continuam sob a fachada que controla a autoridade. Uma janela ou um serviço que mantenha a visão não mantém o único escritor vivo.
- **598**, display/surface_flinger/app_layers/mixer. composition decide a abertura, suspensão e tempo de repouso. gpu mantém mistura e texturas. A construção de teste opened ficou na fachada com o mesmo cfg. Não mudar o momento da chamada de abertura nem reter o último desenho depois da retirada.
- **478**, platforms/macos/window/state. panels trata image e accept_panel, presentation conduz Flight e apresentação ordenada, mod conserva step, prazos e saída. As três montagens usam a mesma origem dos filhos, apenas a de sinais injeta contagem de visitas.
- **411**, platforms/macos/iosurface_hub. publication detém retenção, liberação, resolução e publicação. relay detém o ciclo de porta, registro, espera e saída. Tipos de FFI, criação da superfície, fila de expiração e supervisão de processo continuam comuns. Não estender o prazo ao receber notificação espúria.
- **596**, display/surface_flinger. endpoint preserva o impl Service inteiro, morte, oferta e encaminhamento. submission valida e aplica transações. dispatch seleciona destino e governa retirada. query preserva leitura e resposta. As consultas de autoridade citadas no plano continuam condicionais. A primeira referência não substitui validação de todos os objetos.

### 604 · presentation/panel

write_panel permanece na fachada, com os cinco testes livres. visibility contém pose e dialog, consultadas com a geometria vigente, e holds_dialog, idle_for_switch, uses_base, modal, anchor, accepts_input, accepts_managed_pose, displayed_modal, busy e absent. Esses métodos distinguem conteúdo desejado, publicado, confirmado e pendente. abandon limpa o conjunto encerrado. take_receipt compara a família e sequência antes de consumir o recibo. confirm preserva a retirada de leaving mesmo ao já encontrar um resultado. overlays preserva em update e modal_base a origem do buffer e a ordem dos efeitos de envio.

Só **update_overlays**, overlays.rs 39–50, reduz trabalho. A escolha do slot existente tem precedência sobre procurar uma vaga. Avaliar o segundo operando com or_else evita percorrer o vetor nas repinturas. DO8 recompõe as duas expressões originais sobre seis slots e conta cada visita à busca por vaga. No Red havia uma visita com a primeira posição livre e seis com o vetor cheio para o mesmo ID já presente na posição quatro. No Green houve zero em ambos. Para outro ID há uma visita em vetor vazio, três até a terceira posição livre e seis na recusa por lotação. A busca inicial por ID, a prioridade de remoção, a validação de dimensões e a entrega do recibo não foram suprimidas. No Refactor foi documentada a precedência da repintura e a extração tolera a quebra de linha do formatador.

### 597 · app_layers

- pixels conserva Image::{new, readable, rows, widened, bytes} com validação e conversão por quadro, Item::covers e alone para encaminhar uma única imagem sem leitura. blend, cover, sample, paint e place preservam opacidade, cobertura e recorte. A contagem de palavras dos pilotos de pintura permanece independente da preparação da árvore.
- cache conserva cached, declared_opacity, window_opacity, dirty, touch e waiting. A previsão de uma alteração não substitui check e o vínculo ao produtor. layer, change e enqueue mantêm a posse até evict, remove ou latch. offer, read, displayed e finish tratam créditos e conclusões em etapas diferentes.
- picture mantém picture, items, mix_with, rest_at e rest, além de next_is_picture, refresh e Layer::{latched, upcoming, item}. A previsão upcoming difere do conteúdo latched. A materialização em memória pode substituir uma origem, de modo que os empréstimos anteriores precisam terminar antes de refazer a lista de itens.
- **whole** 182, **compose** 201 e o novo **render** 218. A visibilidade dos dois primeiros continua limitada a surface_flinger. whole usa Some(ready) apenas para mistura pela janela em macOS com zephyr-core. Os demais caminhos continuam chamando compose, que pede exclusivamente imagem com None. O método privado render compartilha a preparação e decide se retorna cena, composição local pendente ou imagem. O caso sem prontidão ainda verifica elegibilidade remota para que Mixed sinalize a abertura posterior. A renderização local não tem caminho que produza Scene ou Mixed. Sem cache entre chamadas, sem atraso na leitura de um novo quadro, sem alteração do protocolo local em presentation.rs.

DO9 inclui os corpos reais desses métodos com a condição Zephyr habilitada no temporário. Camadas, mistura, cena e armazenamento são dublês inertes. As triplas mostram chamadas de refresh, items e alone por invocação. Os controles de memória confirmam uma leitura em cada fallback CPU, nenhuma leitura na via direta, na cena e na GPU, identidade do arquivo no encaminhamento simples e saída sintética nos destinos de CPU e GPU.

| Entrada | Red | Green e Refactor |
|---|---|---|
| Imagem única na janela | 2,2,2 | 1,1,1 |
| Cena pronta | 1,1,1 | 1,1,1 |
| Cena pendente, GPU local | 2,2,2 | 1,1,1 |
| Cena pendente, CPU local | 2,3,2 | 1,2,1 |
| Inelegível para cena, CPU | 2,3,2 | 1,2,1 |
| Fora da janela ou compose direto | 1,1,1 | 1,1,1 |
| Erro de refresh | 1,0,0 | 1,0,0 |

Estes números medem chamadas, sem extrapolação para latência. A contagem de refresh não implica duas leituras de superfície antes da mudança. A memória da base já tinha reutilização condicionada ao buffer, número e opacidade. O piloto não injeta morte real de produtor, falha de textura, callback Binder ou fechamento da janela. O fallback CPU usa uma resposta de GPU ainda indisponível.

## Evidências de 29/12/2026

macOS 27.0, rustc 1.100.1, Python 3.11.6. Cada seletor começa por tests.reconstrucao. IDs abaixo após run-20261229- nos logs privados. Um caso exato por invocação, sem Cargo. Reprodução no diretório do projeto com seletor igual a display_owners.DisplayOwners.test_display por exemplo.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' sh "$(umask)" env CARGO_BUILD_JOBS=1 CARGO_NET_OFFLINE=true nice -n 15 python3 -B -m unittest "tests.reconstrucao.$seletor"
```

| R250 | display_owners.DisplayOwners | Red | Green | Refactor |
|---|---|---|---|---|
| DO1 | test_display | 044434.vzrGhd7T | 044640.JFnR8LeO | 044940.T2bEvZCp |
| DO2 | test_mixing | 044434.p6wKBBkK | 044641.KFAbPF5z | 044940.k6PwNCap |
| DO3 | test_window | 044434.2HZ0cwwu | 044641.WeAumKZa | 044940.mHEYchMW |
| DO4 | test_hub | 044434.4u1YKnkl | 044641.47ITThGz | 044940.KSRVCLUH |
| DO5 | test_layers | 044434.R4RjSakV | 044641.Lu6n9L2X | 044940.VR6oXeZc |
| DO6 | test_endpoint | 044434.7KVYxrNb | 044641.3JaVJULA | 044940.KdPSjaSa |
| DO7 | test_panel | 044435.f6jcObfc | 044641.7IyEkb5d | 044941.bEtHniid |
| DO8 | test_slot | 044740.0JFgT4Kx | 044751.aDNPNLZ8 | 044928.jnY7gG8C |
| DO9 | test_preparation | 044829.byDN8HpV | 044851.aLQD2SwY | 044929.1ft0y1oq |

Os sete primeiros Reds recusaram a origem monolítica esperada. Os dois últimos mostraram as contagens excedentes. No Refactor cada um passou individualmente.

| Controle afetado | Evidência final |
|---|---|
| display_timing.DisplayTiming.test_layout | 044932.M3lsqWIm |
| display_timing.DisplayTiming.test_panel | 044933.n2iJbJym |
| display_inputs.DisplayInputs.test_scaled | 044933.uR5X1fqN |
| display_inputs.DisplayInputs.test_direct | 044934.SW6ZiTzO |
| display_inputs.DisplayInputs.test_picture | 044934.j7IYWw3u |
| display_inputs.DisplayInputs.test_switch | 044935.qShwhFjM |
| zephyr_session.ZephyrSession.test_prepare_error | 044935.9iVg2412 |
| host.Host.test_window_signals | 044936.sUl66MMs |
| window_state.WindowState.test_receipt_allocations | 044936.lIJsm8vM |
| window_state.WindowState.test_revoked_allocations | 044937.d1z92EjJ |
| window_packet.WindowPacket.test_turn_work | 044937.h5UMMl8x |
| iosurface_hub.IosurfaceHub.test_registration_probe | 044938.ucfbNWZN |
| iosurface_hub.IosurfaceHub.test_retirement_work | 044938.MaI35ZY6 |
| posix_cleanup.PosixCleanup.test_drop_requires_live_child | 044939.xk8ymlmu |

A montagem de display_timing.test_panel inicialmente não encontrou write_panel em 044714.eca6xl2a. O temporário voltou a reunir o auxiliar da fachada e os dois trechos de overlays e passou em 044741.zv77TClQ, antes da repetição final. Não foram modificadas as asserções das montagens anteriores. O caso negativo de zephyr_session injeta deliberadamente o panic de preparação em uma thread e exige o erro de join e retorno a Dormant. O log contém essa falha sintética esperada e três avisos de visibilidade dos dublês. Em posix_cleanup há um aviso de constante ESRCH não usada no temporário. Os 23 recibos finais apontam um caso individual e OK. O caminho do hub em posix_watch foi ajustado em coordenação com a migração de process, cuja repetição ficou com o responsável por ela.

Context Mode por busca de origens e processamento de inventários e recibos, conferência direta das linhas de edição e dos cruzamentos, daily/RTK para resumos Git. Índice sincronizado pelo coordenador em d2642f2a, prefixo aether-v1/d96463b6f8f59c6b/. Sem atribuir à cobertura do índice uma taxa de economia. Não executadas baterias, validação diferencial, integração gráfica ou baseline nesta unidade.

## Correção da referência de autorização em submission

O Red integrado 045550.swSszzqz da coordenação revelou E0433 nas linhas 85, 397, 417 e 499 de surface_flinger/submission.rs. Ao transferir os métodos, acrescentei um nível a cada ocorrência de super na cadeia anterior de dois níveis. O novo módulo exigia apenas um nível adicional no conjunto. Os quatro caminhos acabavam em subsystems. O controle de localização anterior provava a existência dos módulos e arquivos, mas não a resolução das chamadas à autoridade.

Ampliei R250-DO6, display_owners.DisplayOwners.test_endpoint. O caso agora exige quatro referências a authorized_producer e calcula o ancestral efetivo de cada uma a partir do módulo lógico submission. O Red de Python 045650.7hAQq4ME mostrou subsystems em vez de android. A correção usa três níveis nos quatro pontos de submit e apply_transaction, sem alterar argumentos, ordem, condições ou permissões. O Green 045656.aQeWLdhw registrou um teste e OK. O controle é específico para referências relativas e não substitui a compilação do produto. Nova compilação e catálogo sob responsabilidade da coordenação.
