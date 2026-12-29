# AET-249 e AET-165 · Leitura do pedido observado

Base f6f38697. Fase 3. Decisão anterior ao código. O bloco de Authority::send_call em domain.rs 1245–1270 roda após política, antes de transfer, post e dispatched. Offer::decode só lê registro (3). Para consulta (1, 2), FirstUse::lookup chama interface e string, TransactionCount::call chama descriptor e TransactionCount::lookup repete interface e string. Cada leitura de string passa por nullable_string, vetor UTF-16 e String. Não compartilhar resultados com a autorização nem com outra transação. A resposta em send_reply usa source.lookup para a contagem de ausências, mesmo quando o filtro mais restrito de interesse rejeita a linha.

## Provas antes da alteração

Extrair o bloco real de observação e os módulos de observação com Reader e Writer. Usar papéis e Parcel mínimos. Instrumentar nullable_string, o acesso ao mapa de ofertas e o predicado de retenção dos códigos no extrator. Sem alterar produto para medir.

- R249-OBS1. Com contagem e primeiro uso, duas leituras de string por consulta elegível. Com apenas um, duas. Sem ambos, zero. Comparar interesse, nome para a resposta e contagem.
- R249-OBS2. Código errado, papel diferente, cabeçalho inválido, nome fora da lista, nome inválido, offsets, cauda, tamanho e alias. O contador pode usar o prefixo e reduz certos nomes. Primeiro uso exige a forma exata e nome estático. Sem abrir o filtro. Controlar saturação e contagem incompleta.
- R249-OBS3. O primeiro despacho de um código usa uma consulta à oferta. Uma oferta inédita não pode varrer os códigos. Reoferta invalida só a geração daquele dono e nó, inclusive com PID compartilhado. Manter saída compatível e sem conteúdos do pedido.

Reversão local de domain, first_use e transaction_count no conjunto. Sem mudança de protocolo, modos, Settings ou comportamento do Android. O contrato de códigos é o do produtor hospedado local. [Binder](https://source.android.com/docs/core/architecture/ipc/binder-overview), [IServiceManager de Android 15 r17](https://android.googlesource.com/platform/frameworks/native/+/refs/tags/android-15.0.0_r17/libs/binder/aidl/android/os/IServiceManager.aidl) inclui getService2 e não serve para inferir ordinais locais. [ServiceManager::binderDied](https://android.googlesource.com/platform/frameworks/native/+/master/cmds/servicemanager/ServiceManager.cpp) compara a identidade do objeto. Leitura de referência, sem importar código nem alegar diferencial.

## Fronteira da liberação

Uma oferta registra post bem sucedido, antes da resposta. Não comprova publicação pelo ServiceManager. Membership::drop exclui processo, Authority::revoke encerra a concessão de contexto. Nenhum dos dois atesta a retirada de uma oferta. Endpoint::retire também pode devolver true para nó inexistente. Em context_transport::run_endpoint a retirada de exportações ocorre após notify_dead, em Endpoint::revoke_exports. A janela hospedada pode ser oferecida por outro endpoint em nome do compositor. Exigir vínculo com a instância exportada, sem clonar Arc forte (export e retire leem strong_count), tratar reoferta e corrida com morte. Manter binder-release pendente até existir prova do dono.

## Revisão nominal e evidência

- FirstUse::enabled e new só preparam saída, relógio e índices quando há pedido. emit mantém ordem sob o mutex e conserva a primeira falha de escrita sem convertê-la em falha de IPC. finish extrai a falha ou o arquivo para os totais no fim. A escrita síncrona ainda interfere na duração observada.
- lookup preserva o descarte antecipado por principal, código, tamanho e objetos quando a contagem está desligada. interest recebe a indicação de fim de entrada e o nome saneado quando a contagem está ligada. listed só devolve nomes estáticos. O limite de nome do contador cobre todos os aliases atuais. Uma nova entrada precisa respeitar também service_name para não divergir entre modos.
- dispatched adia o relógio até a emissão, consulta offered uma vez, usa o resultado de insert para distinguir reoferta e só então varre used. Retém o teto original e a política de primeiro uso por remetente, dono, nó e código. Não interpretar silêncio após atingir os tetos de 1.024 ou 8.192 como dormência.
- TransactionCount::enabled permanece opt-in. call avança o leitor uma vez. read_lookup valida principal, código e descritor antes de ler o nome. lookup sobrevive apenas como entrada dos testes existentes. shown move a String aprovada. platform_interface e service_name conservam as restrições distintas. absent e call compartilham increment. A chave existente continua contável na saturação, uma nova torna o relatório incompleto. A resposta ainda recebe a chave quando o contador satura. report rejeita conjunto incompleto antes do marcador final. drop só escreve no canal da fixture que o solicitou. Não promover contagem de tentativa pré-transferência a prova de despacho.
- [Retirada de instância, concorrência e aliases](revisao_retirada_binder.md). Nem revogação, nem duração de vida são inferidas deste piloto.

macOS 27.0 arm64, rustc 1.100.1 e Python 3.11.6. Executar com evidence-run, nice -n 12 python3 -B -m unittest e um seletor de [cases.tsv](../../../tests/reconstrucao/cases.tsv) por vez. Prefixo local run-20261228-.

| Caso | Red | Green | Refactor | Observado |
| --- | --- | --- | --- | --- |
| OBS1 | 214735.N2Ba0dxi | 214826.zjHT054p | 215240.Cl0nt7g6 | Contador sozinho de 3 para 2 decodificações. Só interesse 2, ambos 2, nenhum 0. |
| OBS2 | 214737.3IDuyCdR | 214830.xbyn7IbR | 215242.RYA2O9mF | Ambos de 5 para 2 inclusive após saturação. Prefixos, alias, ocultação e rejeições preservados. Ausências aceitam incremento da chave existente em 4.096, rejeitam a próxima inédita. |
| OBS3 | 214738.lncVg1Ax | 214831.8CRmltHO | 215243.bWf6fWuc | Duas consultas para uma. Uma visita para zero na oferta nova. Reoferta reinicia só o nó certo. Seis leituras de relógio para seis linhas em sete despachos. |

Tentativas 214810.2KFsgoch, 214811.zME8OoTq e 214812.LnnXQdL0 inválidas. A instrumentação do novo let-else exigia parênteses no extrator. DOM1–3 passaram em 215244.otScVQl8, 215245.PE0HBrdV e 215245.703RMKVb. São contagens de operações em trechos extraídos, sem conclusão de latência ou execução Android.
