# AET-125 — Aplicar o ciclo do QGK aos serviços da sessão

**Estado** — Planejada. Depois do M06 e antes do M07, conforme o [ADR 031](../docs/decisions/decisoes.md#adr-031--ciclo-de-vida-por-ambiente-e-por-consumidor).

**Dependências** — [AET-032](032-superficie-2d-macos.md), [AET-033](033-entrada-e-foco.md), [AET-039](039-identidade-e-isolamento-ipc.md) e [AET-069](069-fixture-visual-probe.md), isto é, o M06 concluído.

**Origem** — Pedidos do mantenedor em 11 dez. 2026, o segundo com o modelo de subgates, as políticas e as medições: os serviços da sessão devem seguir o ciclo Gate In → Couple → Execute → Gate Out, divididos em submódulos acoplados só quando disponíveis e necessários, para manter ativos apenas os componentes essenciais.

## Situação atual

O [QGK](../docs/architecture/qgk.md) aparece hoje como posse, RAII e composição explícita, conforme o [ADR 008](../docs/decisions/decisoes.md#adr-008--aplicar-o-qgk-ao-comportamento-por-posse-tipos-e-composição). A ativação granular ainda é parcial. `installd`, `lmkd` e HAL de bateria são processos próprios, iniciados juntos no começo da sessão e mantidos até o fim. Os submódulos são divisões do código-fonte e sobem com o serviço.

O ADR 008 prevê revisão quando existir o primeiro serviço com ciclo de vida próprio. Essa condição já foi atingida.

### Acoplamentos observados no M05 em b3b9936

- O [supervisor](../src/core/app/supervisor.rs) controla um filho por execução. Na [prova do domínio](../tests/differential/binder-domain.py), o escopo de limpeza de `exercise_readiness` vincula a pilha ao fim da prova. Separar o término de um cliente da posse da sessão antes de admitir dois apps.
- O [domínio Binder](../src/subsystems/android/binder/members.rs) já atende vários processos autenticados. A [política](../src/subsystems/android/binder/policy.rs) e os canais da prova conhecem papéis específicos. Dois clientes de manutenção não demonstram admissão de apps arbitrários. Verificar ingresso tardio e morte individual sem conceder o papel do SystemServer.
- A [cena](../src/subsystems/android/display/scene.rs) verifica o proprietário e o ADR 023 reserva o display ao SystemServer. Preservar esse dono comum. Testar referências por execução inclusive após reutilização de PID. Revogar uma janela não pode retirar o display dos demais clientes.
- O [volume](../src/subsystems/linux/descriptors/volume.rs) atende o SystemServer com identidade específica. O [armazenamento de integridade](../src/subsystems/linux/verity/store.rs) exige exclusividade. Manter um dono por ambiente, validar concessões privadas por app e impedir duas ativações concorrentes de abrirem o mesmo estado para escrita.
- A [AET-030](030-inicializacao-sessao.md#provisionamento-e-reabertura-do-ambiente-art) demonstrou ativação, saída e reativação do artd e reabertura preservando `packages.list`. A prova de ExtShared cobre VDEX, sem AOT. A segunda execução sem artd também ocorre sem artefatos provisionados. Medir seleção efetiva pelo ART e registrar separadamente os sete erros no dalvik-cache.

## Medição inicial

Boot da sessão até a instalação dos provedores, em 11 dez. 2026. Uma execução, com amostras de `ps` separadas por 42 s. O RSS não inclui a memória comprimida pelo macOS.

| Processo | RSS na última amostra | CPU em 42 s |
| --- | ---: | ---: |
| SystemServer (ART e serviços Java) | 44 MB, com pico de 127 MB | 6,19 s |
| Autoridade Binder | 5,0 MB | 0,91 s |
| `servicemanager` original | 6,7 MB | 0,78 s |
| HAL de bateria em Rust | 4,8 MB | 0,15 s |
| `installd` em Rust | 4,2 MB | 0,13 s |
| `lmkd` em Rust | 4,2 MB | 0,01 s |

Os três serviços em Rust somam 13 MB. O `lmkd` dorme até um evento e quase não usa CPU. `installd` e HAL de bateria perguntam à fila Binder de novo a cada 5 ms, mesmo sem trabalho ([parcel.rs](../src/subsystems/android/binder/parcel.rs)). Os números do SystemServer, da autoridade e do `servicemanager` estão inflados: nesse boot, o SystemServer repetia um registro de erro à espera do DropBox.

Duas hipóteses saem daí, ainda sem prova: trocar essa consulta por espera de evento elimina a maior parte da CPU ociosa dos serviços pequenos, e o maior ganho de memória está nos serviços Java que o app não usa.

## Modelo

Dentro da [sessão do ambiente](../docs/architecture/qgk.md#vida-útil-do-ambiente), o ciclo vale em dois níveis. Um serviço inteiro é um Gate, e cada capacidade ou submódulo dentro dele também pode ser, com o mesmo Gate In → Couple → Execute → Gate Out. **Um Gate pode ficar disponível com seus subgates desacoplados.** O `installd`, por exemplo, pode manter a interface Binder no ar sem preparar antes os recursos de DexOpt, snapshots, cache ou perfis ART. Hoje o `installd` em Rust ainda recusa essas operações, então elas podem nascer já como subgates.

### Granularidade

Três níveis de ativação a avaliar, do mais grosso ao mais fino:

| Nível | O que liga e desliga | Exemplo |
| --- | --- | --- |
| Serviço | O processo e sua interface | HAL de bateria enquanto houver cliente |
| Capacidade interna | Um submódulo do serviço | Estatísticas do `lmkd` |
| Recurso | Um descritor, thread, buffer ou observador | Aviso de energia do macOS |

### Três estados diferentes

- **Compilado.** O código está no binário. Páginas nunca usadas podem nem chegar à RAM.
- **Inicializado.** A capacidade criou estado: threads, descritores, tabelas, observadores.
- **Residente.** A memória que ocupa RAM de fato naquele momento.

O alvo são os dois últimos. Carregamento dinâmico só entra se a composição estática com aquisição sob demanda não resolver, o que mantém o [ADR 002](../docs/decisions/decisoes.md#adr-002--módulos-rust-e-núcleo-mínimo).

### Gate Out não é destruição

O Gate Out encerra um acoplamento. Depois dele, a política da capacidade escolhe entre:

- **manter** disponível, para o próximo uso ser imediato;
- **suspender**, guardando o estado e devolvendo o que for caro;
- **liberar** por completo.

Serviços essenciais podem ficar sempre ativos enquanto durar a demanda do ambiente. Nesse caso, sem trabalho, dormem à espera de um evento.

## Políticas a avaliar

- **Permanência.** Quanto tempo uma capacidade continua acoplada depois do último uso.
- **Reutilização.** Um novo pedido aproveita o que já está acoplado, sem repetir a preparação.
- **Suspensão por ociosidade.** Quando suspender, e o que se perde ou se guarda.
- **Pressão de memória.** Quais capacidades soltar primeiro, e em que ordem em relação aos apps que o `lmkd` encerra.
- **Dependências compartilhadas.** Uma capacidade usada por várias só sai depois da última, sem ciclos nem ordem implícita.

## Entrega

1. **Medir** a situação atual com as métricas abaixo.
2. **Dormir de verdade.** Espera por evento na fila Binder, sem consulta periódica.
3. **Gate In.** Iniciar no primeiro pedido. Para serviços inteiros, avaliar antes os serviços sob demanda do Android (`LazyServiceRegistrar` e `servicemanager`).
4. **Couple.** Acoplar cada capacidade só quando ela existir e alguém a pedir.
5. **Execute.** Chamada direta depois do acoplamento, sem intermediário nos caminhos frequentes.
6. **Gate Out.** Encerrar o acoplamento e aplicar a política escolhida.
7. **Serviços Java.** Levantar quais serviços do SystemServer podem ficar fora de uma sessão sem quebrar o contrato observado pelo app.

## Medições

Antes e depois de cada mudança, no mesmo Mac, com a sessão parada e com um app aberto:

| Métrica | O que responde |
| --- | --- |
| Footprint físico | Quanto o processo custa ao Mac, com a memória comprimida |
| Memória privada | Quanto seria devolvido se a capacidade saísse |
| CPU ociosa | Quanto gasta sem fazer nada |
| Threads | Quantas existem, e quantas são necessárias |
| Wakeups | Quantas vezes acorda por segundo sem trabalho |
| Latência do primeiro acesso | O preço de ligar sob demanda |
| Latência dos acessos seguintes | Se o ciclo pesa no uso normal |

As duas latências decidem junto com a memória: uma capacidade que economiza pouco e demora a voltar deve permanecer acoplada.

## Limites

- Enquanto houver processos sob sua proteção, `lmkd` precisa continuar vigiando a memória. Ele pode dormir, mas não sair.
- Um serviço encerrado não pode perder estado que o Android espera encontrar, nem parecer morto para quem observa sua morte.
- Nada de resposta fixa no lugar de um serviço ausente. Um serviço que não existe no aparelho deve aparecer como ausente pelos meios do próprio Android.
- O ciclo não é fronteira de segurança. As permissões continuam verificadas a cada chamada.
- Vale a pena só com ganho medido: reiniciar um serviço custa tempo e CPU.

## Critérios de conclusão

- [ ] Registrar as sete métricas antes e depois, no mesmo Mac e com o mesmo app.
- [ ] Comparar os três níveis de ativação e registrar qual foi escolhido para cada serviço, e por quê.
- [ ] Definir a política de Gate Out de cada capacidade, inclusive das que ficam sempre ativas.
- [ ] Nenhum serviço da sessão acordar periodicamente sem trabalho.
- [ ] Ao menos um Gate passar pelo ciclo completo duas vezes na mesma sessão, com diferencial do comportamento observado.
- [ ] Ao menos um submódulo ser acoplado e solto por demanda, com o serviço disponível o tempo todo e a liberação verificada.
- [ ] Ao menos uma dependência compartilhada por duas capacidades sair só depois da última.
- [ ] Rever o [ADR 008](../docs/decisions/decisoes.md#adr-008--aplicar-o-qgk-ao-comportamento-por-posse-tipos-e-composição) e os [critérios do QGK](../docs/architecture/qgk.md#18-critérios-para-introduzir-abstrações), com a decisão registrada.
- [ ] Verificar a [baseline do M00](../docs/engineering/baseline-m00.md).

### Retenção e ativação a comparar

| Política | Após a última posse | Evento que encerra retenção |
| --- | --- | --- |
| Econômica | Drenar e devolver imediatamente tudo que for dispensável. | Conclusão da limpeza. |
| Inteligente | Estimar por recurso a probabilidade de reutilização a partir dos intervalos observados e do custo medido de reativação. Registrar memória e energia retidas. | Pressão de memória, restrição de energia ou vencimento único quando a economia esperada deixar de justificar o custo. |
| Desempenho | Permitir um orçamento maior de memória e tempo para reduzir a latência, com teto explícito. | Prazo máximo, pressão ou revogação. |

Usar eventos de saída, morte Binder, cancelamento, conclusão, pressão e mudança de energia. Cancelar vencimentos obsoletos ao readquirir. Não consultar periodicamente se ainda há consumidores. Distinguir espera interna de serviço, trabalho agendado legítimo e retenção. Nenhuma política autoriza retenção pesada indefinida.

**Hipótese macOS.** Comparar a CLI que encerra a sessão com um LaunchAgent opcional por usuário. O [launchd da Apple](https://developer.apple.com/library/archive/documentation/MacOSX/Conceptual/BPSystemStartup/Chapters/CreatingLaunchdJobs.html) pode manter um endpoint Mach ou socket e iniciar o processo quando chega um pedido. Avaliar [SMAppService](https://developer.apple.com/documentation/servicemanagement/smappservice) para registro em instalações empacotadas, inclusive recusa ou revogação pelo usuário. Evitar KeepAlive permanente, início no login e temporizadores de sondagem. Autenticar cada conexão antes de selecionar o ambiente. Testar duas chegadas durante a saída, falhas repetidas, logout e indisponibilidade do agente. Preservar CLI headless independente de login gráfico ou pacote .app. Verificar se até o supervisor pode sair. Zero processos próprios residentes é uma hipótese.

### Critérios adicionais do ambiente

- [ ] Exercitar 0 → 1 → 2 → N (N ≥ 3) → 1 → 0 apps. Correlacionar PIDs e instâncias de SystemServer, PackageManager, ActivityManager, domínio Binder e compositor. Exigir uma única composição comum por ambiente mesmo com primeira abertura concorrente.
- [ ] Com APKs iguais e diferentes, verificar processos, identidades, permissões, memória, classloaders e dados privados. Repetir em dois ambientes com UID numérico coincidente. Negar acessos cruzados a arquivos, IPC, entrada e cena, inclusive referências antigas após reativação.
- [ ] Fechar, cancelar e provocar falha em um cliente enquanto o outro segue executando operações verificáveis. Injetar falha na ativação e nova demanda durante Cooling. Conferir limpeza parcial, ausência de dupla publicação, perdas e vazamentos.
- [ ] Fechar a última janela com tarefa legítima em curso. Verificar progresso, conclusão e cancelamento em provas distintas. Conferir que só as dependências necessárias permanecem e que o último término libera a sessão.
- [ ] Em Dormant verificar saída de SystemServer, ART, compositor e auxiliares pesados, liberação de descritores, buffers, recursos GPU e asserções de energia. Medir todos os processos próprios juntos. Metas ainda sem prova de footprint físico total ≤ 16 MiB, CPU indistinguível do repouso dentro da resolução registrada e zero wakeups periódicos dispensáveis.
- [ ] Comparar as três políticas, saída completa e ativação via launchd com mesma carga e estado inicial. Declarar máquina, alimentação, pressão, janelas de observação, repetições e limites antes da coleta. Separar Cooling e Dormant. Registrar as sete métricas, energia, tempo até liberação e latências p50/p95 do pedido até prontidão e primeiro frame. Comparar abertura fria, reutilização e reativação, inclusive custo de ativar o agente.
- [ ] Reabrir duas vezes o mesmo ambiente sem reprovisionar. Comparar dados, configurações, pacotes, permissões e decisões reais de validação do ART sobre VDEX e OAT. Alterar uma entrada relevante e comprovar invalidação e recompilação apenas quando exigidas, preservando os filtros.
- [ ] Repetir os diferenciais funcionais e negativos de segurança do M05 e M06, incluindo AET-039, e registrar regressões, resultados ausentes e limites da prova por política.

### Caminho crítico de abertura do APK

A otimização estrutural continua após o M06 e antes do M07. Preservar desde o M05 os logs brutos, falhas e relógios da [primeira Activity](../docs/engineering/primeira-activity.md). Os cerca de 15 segundos observados em StartServices medem uma fase interna. Não constituem meta, limite de aceitação ou tempo de abertura do APK.

- [ ] Separar provisionamento, instalação ou atualização, partida a frio de ambiente provisionado, reativação, reabertura com serviços ativos e retorno ao processo vivo. Registrar estado inicial de caches, artefatos ART, processos e dados persistentes.
- [ ] Correlacionar o pedido externo com admissão, resolução, criação do processo, attach, bind, primeira execução da Application, onCreate, resume e primeiro frame real no M06. Identificar o caminho crítico por dependências e esperas sem somar tempos sobrepostos. Marcar eventos ausentes e separar falhas das amostras completas.
- [ ] Medir por etapa latência monotônica, CPU, footprint físico, pico de memória, wakeups e I/O de todos os participantes. Registrar resolução, custo de instrumentação, relógio e condições do host. Distinguir tempo de trabalho de espera por Binder, locks, polling, timers, disco ou carregamento de classes e bibliotecas.
- [ ] Demonstrar quais serviços cada APK exige. Avaliar ativação sob demanda e paralelismo somente entre inicializações independentes. Priorizar primitivas macOS, infraestrutura compartilhada, caches e artefatos persistentes validados. Medir leituras e carregamentos redundantes antes e depois de cada alteração.
- [ ] Comparar com o mesmo APK, entradas e contratos upstream. Preservar autorização, integridade, isolamento, invalidação, ordem dos callbacks e M00. Medir também a liberação após o último consumidor, inclusive quando o último trabalho legítimo termina depois da janela.
