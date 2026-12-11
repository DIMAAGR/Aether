# AET-125 — Aplicar o ciclo do QGK aos serviços da sessão

**Estado** — Planejada. Começa depois do M06.

**Dependências** — [AET-032](032-superficie-2d-macos.md), [AET-033](033-entrada-e-foco.md), [AET-039](039-identidade-e-isolamento-ipc.md) e [AET-069](069-fixture-visual-probe.md), isto é, o M06 concluído.

**Origem** — Pedidos do mantenedor em 11 dez. 2026, o segundo com o modelo de subgates, as políticas e as medições: os serviços da sessão devem seguir o ciclo Gate In → Couple → Execute → Gate Out, divididos em submódulos acoplados só quando disponíveis e necessários, para manter ativos apenas os componentes essenciais.

## Situação atual

O [QGK](../docs/architecture/qgk.md) aparece hoje como posse, RAII e composição explícita, conforme o [ADR 008](../docs/decisions/decisoes.md#adr-008--aplicar-o-qgk-ao-comportamento-por-posse-tipos-e-composição). O ciclo em execução não existe: `installd`, `lmkd` e HAL de bateria são processos próprios, iniciados juntos no começo da sessão e mantidos até o fim. Os submódulos são divisões do código-fonte e sobem com o serviço.

O ADR 008 prevê revisão quando existir o primeiro serviço com ciclo de vida próprio. Essa condição já foi atingida.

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

O ciclo vale em dois níveis. Um serviço inteiro é um Gate, e cada capacidade ou submódulo dentro dele também pode ser, com o mesmo Gate In → Couple → Execute → Gate Out. **Um Gate pode ficar disponível com seus subgates desacoplados.** O `installd`, por exemplo, pode manter a interface Binder no ar sem preparar antes os recursos de DexOpt, snapshots, cache ou perfis ART. Hoje o `installd` em Rust ainda recusa essas operações, então elas podem nascer já como subgates.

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

Serviços essenciais podem ficar sempre ativos. Nesse caso, sem trabalho, dormem à espera de um evento.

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

- `lmkd` precisa continuar vigiando a memória. Ele pode dormir, mas não sair.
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
