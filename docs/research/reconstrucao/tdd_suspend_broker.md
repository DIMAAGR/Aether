# AET-165 · Observação por participante Binder

## Plano anterior à integração

A [investigação do broker](revisao_broker_suspend.md) e os [pilotos locais](tdd_suspend_inspection.md) definem as fronteiras. Manter a chamada pública Linux com a assinatura anterior e encaminhar para uma entrada interna com argumento facultativo. O mesmo vale para Binder. Nenhuma entrada consulta variáveis de ambiente para decidir observar. Sessão observada independente de Adapter e das marcas de início existentes. A extensão deve aceitar callback Sync emprestado durante o escopo dos workers, sem armazenamento global, monomorfização do loop de transporte ou canal de comando.

Preservar índice em `participants.into_iter().enumerate()` antes de filtrar papéis. Reservar zero e usar ordinal um maior que o índice. O vetor tem elementos de tamanho positivo e capacidade em bytes limitada por isize, portanto essa soma cabe em usize. O índice zero-based de display não muda. As chegadas tardias visuais, compositor e artd não são SystemServer. O handshake de PID continua precedendo a criação do dono. Cada canal serve um único conjunto local e o mantém até depois da revogação do endpoint.

- R165-BRK1. Piloto de encaminhamento com lacunas nos índices, dois SystemServer e mesmo PID, EOF antecipado, PID inválido, outro papel e observação desligada. Sem recurso por inspecionar.
- R165-BRK2. Verificar os opcodes reais por stream, chaves, códigos de resposta, autorização consultada novamente, recusa, sucesso sem efeito e liberação quando a política deixou de responder. Comparar desligado e ligado.
- R165-BRK3. Quebra de resposta e payload truncado, publicação do efeito antes da resposta e encerramento após liberação. Contar saldo no callback e isolar os endpoints.

Os pilotos usam trechos exatos de produção para o caminho alvo e dependências sintéticas para identidade, política e operações de host. São novos, independentes e não executam testes existentes. A prova de composição, FDs, Traces e processo real é separada.

## Integração na árvore ed262133

`src/subsystems/linux/mod.rs:389–503` mantém `supervise_session_with_display` e o contrato de segurança sobre áreas privadas de tamanho fixo e exclusividade do display. Encaminha para `pub(crate) unsafe fn supervise_observed_session` com os sete argumentos originais e `None`. A nova entrada aceita no oitavo argumento `Option<&(dyn Fn(usize, u64, crate::subsystems::android::suspend_blocker::Observation) + Sync)>`. Mantém a validação, propriedade dos FDs e disposição das áreas antes da chamada a Binder. Usar uma função Sync emprestada evita exigir tempo de vida estático ou guardar um callback no objeto global de autoridade.

- `src/subsystems/android/binder/mod.rs:24–26` reexporta a entrada interna. Em `context_transport.rs:803–865`, `supervise` delega para `supervise_observed` com o observador ausente. O novo argumento é independente do controle de lançamento e da política. Sem duplicar o corpo da supervisão.
- `suspend_watch` retorna imediatamente se não há observador. A seleção de SystemServer ocorre para cada participante original ao iniciar o worker. O índice é o mesmo usado para concessão de display em `supervise_observed`, com ordinal um maior para o sink. Nenhuma chegada tardia entra nessa enumeração. O índice não é credencial.
- `serve` mantém a assinatura de canais dinâmicos, compositor e artd e encaminha sem observação. `serve_with_observer` executa o handshake anterior antes de passar o observador a `run_endpoint`. O ramo de publicação de propriedade é exclusivo do ServiceManager inicial validado, preserva `serve_endpoint` sem observação e mantém o encerramento do publicador. EOF antes do handshake não cria uma instância dormente. A elegibilidade respeita o papel atribuído pelo plano e não muda o tratamento de membership facultativa.
- `run_endpoint` possui uma variante local de `Blockers`. No modo simples o único recurso é o conjunto que já existia. A seleção de variante adiciona um despacho por pedido de suspensão e a enumeração pode reservar espaço de pilha para a maior variante. Não há callback, sequência ativa, alocação adicional para trace, relógio ou recurso físico por observar no modo simples. Não alegamos custo de CPU nulo. O loop grande permanece uma função concreta. `Blockers::change` delega uma única vez depois da verificação de política existente.
- Para cada SystemServer observado, a closure de `ObservedBlockers::new` captura apenas o ordinal, o empréstimo e um contador local. A sequência começa em 1 na emissão dormente. O incremento verificado ocorre só no callback, inclusive no fechamento. Depois de u64::MAX nenhuma emissão adicional é encaminhada. Uma duplicata sem mudança, recusa ou erro não consome número. O sink precisa conter falhas próprias, sem pânico ou retorno que altere a resposta. A ordenação é por endpoint. Correlação com o lançamento, identificação da sessão, perdas do journal e leitura administrativa ficam no produtor e no leitor.
- O braço dos opcodes 15 a 18 continua lendo todo o payload antes da autorização. A publicação ocorre dentro de `change`, antes de enviar a resposta. A declaração do dono conserva a posição do conjunto local anterior. A saída do loop revoga leases, slots e exports antes do descarte ao sair da função. A liberação observada por Drop foi verificada no [recorte local](tdd_suspend_inspection.md). Sem inferir liberação em falha nativa terminal.

## Evidências

Pilotos em macOS arm64, rustc edição 2024, Python unittest. Prefixo local `run-20261228-`. Cada invocação executou um único seletor novo com prioridade reduzida. A tentativa preliminar 203536.bSe7SZiE não contou como Red. Falha E0271 no piloto por coerção da closure aplicada ao corpo. A anotação foi transferida para a variável antes dos três Red. Nenhum teste preexistente foi editado ou executado.

| Caso e método | Red, saída 1 | Green, saída 0 | Refactor, saída 0 |
| --- | --- | --- | --- |
| R165-BRK1 · test_eligibility | 203551.m1MFkkF5 | 203629.5jDJ0E61 | 203730.IalQAWYB |
| R165-BRK2 · test_wire_and_policy | 203600.KJ2PasDy | 203700.wlkvihyo | 203740.IhlVHikY |
| R165-BRK3 · test_broken_reply | 203608.ZhVS4L7D | 203705.1gSH3cMb | 203747.k8ToCSJz |

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' sh "$(umask)" nice -n 12 python3 -B -m unittest -v tests.reconstrucao.suspend_broker.SuspendBroker.test_eligibility
```

Os três Red reproduziram os efeitos funcionais já existentes e falharam por histórico vazio. No Green, BRK1 já exercitou o transporte antes de concluir a delegação Linux. O primeiro ajuste automatizado encontrou dois chamadores semelhantes de Binder e a guarda impediu a escrita ambígua em Linux. A seleção passou a distinguir `properties` de `property`. No refino foi removida uma seleção redundante entre os dois ramos do publicador e antecipado o retorno quando o callback é ausente. Os três seletores foram repetidos com a árvore resultante.

1. Nenhuma emissão antes de handshake completo, em cancelamento, em outro papel ou sem observador. Outro papel recebeu código 2 sem chamar política. Dois participantes sequenciais com PID simulado 42 nos índices 4 e 1 resultaram em ordinais 5 e 2, cada um com sequência 1 para dormente e 2 para fechado, zero ativações e zero recursos.
2. Em ambos os modos, códigos [5,5,0,0,2,0,0,5,0,0,0] e cinco consultas de autorização, inclusive duplicatas. A terceira consulta recusou a aquisição. Liberações não consultaram política. Chave reservada e ordinária compartilharam uma assertion. Sete eventos em modo observado, incluindo duas gerações e fechamento ativo, nenhum em modo simples.
3. Desligar as duas direções do cliente após entregar o frame completo permitiu verificar o caminho de desconexão. Em outro canal, um primeiro ACK zero seguido de payload incompleto retornou UnexpectedEof. Em ambos os casos a série foi dormente, ativo com saldo um e encerrado com saldo zero. O piloto não injeta um errno específico na escrita. O saldo é do host simulado.

O piloto compila a função de handshake, trechos de loop de suspensão e resposta, o dono completo e a seleção do ordinal. Exercita streams Unix locais, confere a chamada de seleção no worker por inspeção de fonte e substitui a identidade de processo, política, IOKit e tipos periféricos. Os três avisos de compilação referem-se a parâmetros ou mutabilidade do trecho extraído cujos outros opcodes foram omitidos. Não mede latência, não executa a supervisão completa, o frontend de produção, outras limpezas do final do loop nem a integração com o journal. A compilação do produto, paridade de FDs e prova de dois canais simultâneos no broker real permanecem com a integração. Reversão possível deixando a entrada antiga passar None e retirando o produtor antes de remover a variante observada.
