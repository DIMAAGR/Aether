# AET-165 · Posse da asserção de sono por endpoint

Base `f843702d`, [revisão e próxima integração](revisao_gates_android.md). Escopo de produto em `src/subsystems/android/suspend_blocker.rs` apenas. Não há nova instrumentação residente em produção, estado global, autorização, operação de Trim, configuração de Settings ou integração ao broker.

## Plano anterior ao corte

O conjunto de chaves de cada dono mantém uma asserção compartilhada. A liberação comum faz contains e remove para a mesma chave. Para a chave vazia reservada ao autosuspend pode executar dois contains antes de remove. Red específico deve contar buscas por chave separadamente de acessos posicionais. Quando há mais de uma chave, usar o resultado da própria remoção. Com apenas uma, confirmar a igualdade antes de solicitar liberação física e descartar por posição somente se ela tiver sucesso. Nome desconhecido não vazio continua inválido e habilitar autosuspend já habilitado continua permitido. Não deduplicar ou antecipar autorização de aquisição.

- R165-SUSP1 mede as operações no conjunto por liberação, inclusive parcial, última e inexistente, com e sem chave reservada.
- R165-SUSP2 injeta erros de aquisição e de liberação na cópia do piloto. Conferir retenção integral até nova tentativa, ausência de recurso residual, limite de 64, tamanho, NUL, duplicata e idempotência da chave vazia.
- R165-SUSP3 usa o dono e os módulos macOS reais em processo próprio. Separar os passos por barreira de leitura do processo pai, contar apenas a asserção daquele filho pelo tipo e rótulo reais e provar o saldo enquanto o filho ainda vive, inclusive após Drop. Sem consulta ao dispositivo Android ou execução das suítes existentes. Uma divergência de identidade, erro, ordem ou saldo impede aceitar a mudança.

## Fronteiras e referências

O [JNI de PowerManagerService no AOSP, ramo main](https://android.googlesource.com/platform/frameworks/base/+/refs/heads/main/services/core/jni/com_android_server_power_PowerManagerService.cpp) encaminha o nome para aquisição parcial e liberação. A [descrição de SystemSuspend](https://source.android.com/docs/core/power/systemsuspend) explica a mediação das requisições pela autoridade de suspensão. A consulta à tag Android 15 r1 pelo navegador falhou. A referência online ao ramo main é de arquitetura e não demonstra paridade com essa tag. Não foi incorporado código upstream. O conjunto por endpoint, limite de 64 e chave vazia são convenções locais. O mapeamento JNI, EventHub e as autorizações do broker permanecem os descritos na [investigação](revisao_gates_android.md).

O host usa [IOPMAssertionCreateWithName](https://developer.apple.com/documentation/iokit/1557134-iopmassertioncreatewithname) e [IOPMAssertionRelease](https://developer.apple.com/documentation/iokit/1557090-iopmassertionrelease). Em `src/platforms/macos/idle_sleep.rs:21–67` a asserção de tipo PreventUserIdleSystemSleep é mantida pelo identificador de sucesso. A operação nativa de liberação só o limpa após confirmação. Em caso de falha, o dono deve manter o vínculo para repetir a tentativa. Não alterei FFI, o tratamento de Drop nem políticas do sistema.

## Corte implementado

`changed` apenas em `SuspendBlockers::change` a partir da linha 14. Nomes são bytes, incluindo a sequência vazia reservada. A guarda mutável exclusiva cobre a operação. Com zero ou múltiplas chaves, remove informa presença e já retira a entrada existente. Com uma única chave, first compara a chave real sem retirar. Só após release bem-sucedido a asserção é descartada e pop_first consome a chave, sem nova busca por nome. O erro preserva ambas. Nenhum outro chamador modifica o conjunto nessa janela. A chave ausente mantém a regra própria de autosuspend.

O Green distinguiu explicitamente a resposta para ausentes. O refino deixou um único erro para ausência ordinária, condicionou a soltura final à correspondência e documentou a preservação em falha. A aquisição conserva contains antes da capacidade e antes de adquirir o recurso. Inserir diretamente exigiria lidar com duplicata em conjunto cheio, alocação de chave quando já presente e reversão da inserção em caso de falha de IOKit. Não houve alteração desse ramo.

## Provas e reprodução

macOS 27.0 arm64, rustc 1.100.1 edição 2024, Python 3.11.6. Processos focais independentes com diretório temporário privado. Prefixo local `run-20261228-`.

| ID e seletor final | Antes | Green | Refactor |
| --- | --- | --- | --- |
| R165-SUSP1 · test_release_cost | 200639.d5WEBKMN | 200651.3e41ZxSR | 200701.tRt6wNmF |
| R165-SUSP2 · test_failure_ownership | 200639.EOcUJ6kH | 200652.wOQcHy8c | 200703.zfUm4jR3 |
| R165-SUSP3 · test_native_lifetime | 200640.jA04xKLJ | 200652.59ortwG9 | 200704.86q6HbeZ |

**SUSP1.** A cópia temporária delega a uma BTreeSet real instrumentada nos métodos de interesse. Para liberação parcial, ausência com uma chave restante e liberação final, primeiro com nome ordinário seguido de vazio, depois ao contrário, contou as seguintes operações. O Red saiu com 1 e os demais com 0.

| Operação | Antes, buscas por chave | Depois, buscas por chave | Depois, first e pop_first |
| --- | ---: | ---: | --- |
| Saída parcial ordinária | 2 | 1 | 0 e 0 |
| Saída parcial reservada | 3 | 1 | 0 e 0 |
| Nome ordinário ausente, uma chave restante | 1 | 0 | 1 e 0 |
| Saída final ordinária | 2 | 0 | 1 e 1 |
| Saída final reservada | 3 | 0 | 1 e 1 |

Cada first ainda compara a chave pelo slice. A saída final ordinária preserva duas operações de conjunto, dispensando a segunda procura por nome. A contagem não mede comparações internas da árvore, instruções ou tempo.

**SUSP2.** As três execuções saíram com 0. Efeito nativo sintético e falhas de criação e liberação injetadas para nome vazio e 255 bytes. Após Interrupted a mesma chave continuou presente, com uma asserção viva, e a nova tentativa liberou. Verificadas recusa de NUL e 256 bytes, ausência vazia sem efeito, duplicata inclusive no limite, 65ª chave inédita recusada, saídas parciais e Drop final. O teste separa contagens de tentativas, criações bem-sucedidas e saldo vivo.

**SUSP3.** As três execuções saíram com 0, sem skip no Darwin. O filho compilou os arquivos reais de suspend_blocker, idle_sleep e core_foundation. A cada barreira o pai obteve `pmset -g assertions`, reteve apenas o identificador correspondente ao PID do filho, ao rótulo próprio e ao tipo esperado e não registrou a saída geral. A sequência observada foi [0, 1, 1, 1, 1, 1, 1, 0, 1, 0]. A sequência percorreu dono vazio, primeira chave, duplicata, segunda chave, bloqueio reservado, duas liberações ordinárias, habilitação da suspensão, nova aquisição e descarte do dono. Identificador estável enquanto compartilhado. Ambas as comprovações finais de zero precederam a saída do filho. A reativação não depende de receber um identificador diferente.

Executar um seletor por vez conforme a tabela.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' sh "$(umask)" python3 -B -m unittest -v tests.reconstrucao.suspend_owner.SuspendOwner.test_release_cost
```

## Próxima inspeção e limites

Num recorte posterior, observar a instância de endpoint já criada, com geração local somente no caminho observado, leitura inicial antes do primeiro pedido e publicação após transição bem-sucedida. Não incrementar em duplicata, falha ou repetição de habilitação. Trim no dono deve negar com chaves vivas. A liberação após EOF exige testemunha própria, sem anunciar saída antecipada de recurso ao tratar erro nativo. Separar duas conexões no mesmo PID e preservar o leitor de Health. A leitura administrativa não consulta o efeito nativo, nem solicita uma chave ou callback. A medição externa por pmset pertence apenas à prova isolada.

Esta etapa não comprova o broker completo, perda da conexão, morte por sinal, autorização, consumo ou queda de latência. Não houve execução de diferencial, legado ou Cargo. Reverter apenas a lógica de saída ao detectar divergência de ordem, erro ou saldo, mantendo as provas de diagnóstico.
