# AET-241 · Plano aprovado para implementação

28/12/2026 · marco/m07.5 · Fase 3 autorizada sobre 0ef394ce. O mantenedor aprovou a reconstrução com TDD pontual e documentação útil no código. As baterias completas, o legado, a regressão integral, a M00 e a retomada funcional permanecem separados. Este documento não anuncia mudança de comportamento.

**Resultado que importa.** Em uma tentativa de abertura, resolver o conjunto estável uma vez sob posse, distribuir os mesmos fatos para a admissão, o regime e os consumidores elegíveis e liberar cada recurso no prazo. Uma troca de geração deve invalidar a decisão. Uma chamada Binder reentrante não pode receber autorização de outra sessão. Um fechamento não pode ser registrado como entregue só porque se tentou escrever. A prova exige controles de falha, ausência de trabalho repetido e custo medido.

## Material de decisão

| Pergunta | Artefato |
|---|---|
| O que existe e onde foi verificado? | [Diagnóstico](diagnostico.md), [cobertura e limites](README.md), [abertura com hashes](base.tsv), [árvore atual](indices/arvore_atual.txt), [arquitetura e grafo observados](dependencias.md) |
| Quem decide e com que evidência? | [QGK e QuickCore](fluxos_core.md), [22 fluxos](fluxos_android.md), [15 fronteiras de segurança](invariantes.md), [revisão de decisões](normas.md) |
| O que muda em cada arquivo? | [Árvore proposta](indices/arvore_proposta.txt), [migração](indices/migracao.tsv), [adições sem origem](indices/novos.tsv), [Core](plano_core.md), [Android](plano_android.md), [Linux, host, ferramentas e governança](plano_host.md) |
| Que trabalho sai ou permanece? | [Catálogo e custos](duplicacoes.md), [locais](indices/grupos.tsv), [decisões por grupo](indices/triagem.tsv), [indicadores de pressão](indices/pressao.tsv) |
| Como validar e voltar? | [Matriz, TDD e reversão](matriz.md), [custos](custos.md), [perfil e critérios de comparação](plano_perfil.md), [riscos](../registro.md), [propostas 122–125](../../decisions/decisoes.md), [tarefas oficiais](../../../tasks/README.md#migração-do-core-e-revisão-do-qgk) |

A árvore compara a população de produto, laboratório e documentação congelada na abertura, com as alterações locais registradas, e sua projeção de implementação. Exclui os próprios relatórios e tarefas produzidos depois da abertura, arquivos ignorados, material pessoal e saídas de compilação. Preservar no mapa significa conservar o contrato e a localização durante a migração. Atualizações editoriais de governança e novas provas locais têm registro próprio. Os itens classificados como legado por caminho são uma salvaguarda adicional. A proteção abrange também os casos inline, scripts, controles e oráculos do [inventário](legado.tsv) e do [suplemento](governanca.md).

Há 3.642 origens. São 130 redistribuições, 150 revisões no local e 3.362 permanências. A projeção tem 4.007 caminhos distintos, incluindo 33 adições sem origem. Cada linha traz origem, destinos separados por vírgula, tarefa coordenadora, responsabilidade, controle e decisão. Os mesmos destinos de configuração, supervisão e apresentação de GApps recebem mais de uma contribuição. Os demais têm origem única ou estão nas adições. A árvore serve para conferir a migração. Cada divisão exige coesão demonstrável, destinatário e custo, sem obrigação de produzir um arquivo para atingir a contagem. Se o corte não sobreviver à prova, manter o dono local e registrar a alteração do plano com a evidência antes de migrar.

## Dependências propostas

```mermaid
flowchart TD
    I[CLI, Settings e launchers] --> A[core/app]
    I --> Q[Leituras puras de inspeção]
    Q --> D[Contratos do convidado]
    A --> S[core/services]
    A --> L[Linux]
    A --> V[Environment]
    A --> B[Android]
    A --> Z[Zephyr]
    A --> E[Execution]
    A --> H[Platforms]
    S --> C[Core domain, contracts e foundation]
    V --> B
    L --> B
    L --> G[Guest ABI]
    B --> G
    B --> Z
    L --> E
    B --> E
    Z --> C
    E --> C
    B --> C
    L --> H
    B --> H
    E --> H
    Z --> H
    H --> U[Shared]
    C --> U
    G --> U
```

Setas expressam dependência permitida, não ordem temporal. O desenho agrupa folhas puras, omite usos diretos de shared e os adaptadores de I/O já existentes da CLI. A inspeção pode consultar fatos sem escrever no runtime. O acesso direto da CLI a plataforma só cobre apresentação e inspeção locais já justificadas. Mutação e escolha de regime entram por app. Nenhum serviço importa app ou um backend do sistema. A composição entrega explicitamente a guarda, o emissor limitado ou os dados já verificados. O host não importa o serviço de telemetria. Nenhum emissor pode adquirir uma autoridade para ativar a si mesmo. O sentido Linux → Android permanece nas operações dependentes do protocolo. A volta por cinco consumidores vai para a folha de ABI. Conferir o grafo efetivo por perfil.

## Responsabilidade e limite da reutilização

| Decisão | Dono e consumidores | O que retirar ou separar |
|---|---|---|
| Identidade, unidades, limites e erros | Foundation conserva classificação comum, domain expressa admissão e regime, contracts entrega resultados a runner, CLI e Zephyr. Cada serviço guarda seu erro específico e a causa. | Remover fallback por texto e duplicação de valores com mesma unidade e semântica. Manter errno, bits do host, ABI e constantes dos oráculos independentes. |
| Configuração | Serviços decodificam preferências tipadas limitadas. App seleciona a origem, versão e escopo. Interfaces solicitam e exibem. | Unificar leitura comum sem unificar defaults, sem expor variáveis de laboratório ao aplicativo. |
| Estado | Pacote instalado, volume e concessão permanecem com suas autoridades. App conduz a tentativa, guarda geração, plano e reservas. | Não duplicar fatos imutáveis por consumidor. Revalidar posse, revogação e geração no efeito. Sem snapshot global mutável. |
| Serviços | Regime em domain e ativação em app. Autoridades Android fornecem identidade, prontidão e resposta. Supervisão recebe o filho, o prazo e os monitores. | Remover decisões repetidas de comando e término. Registro só se existir descoberta dinâmica com consumidor, expiração e critério de ausência. |
| Eventos | A fonte controla inscrição, identidade e retirada. App arbitra a sessão. Janela mantém ordem de entrada. | Agregar notificações substituíveis. Preservar cancelamento por assinatura, resposta única, foco e Close. |
| Mensagens | Cada adaptador mantém framing, validação e destinatário. Dispositivos Binder e endpoints do host mantêm posse. | Unificar validação e transferência idênticas. Não equiparar byte de controle, Parcel, EOF e quiescência. |
| Recursos e desempenho | Guardas de processo nos serviços, mapping, sinais e FDs sob seu dono, coleta no Core, relógio e primitivas no host. | Desfazer aquisição parcial na ordem inversa. Sem IO de exportação no produtor ou lock externo durante callback. |

Aplicar [QGK §18](../../architecture/qgk.md#18-critérios-para-introduzir-abstrações) e ADRs 008, 031, 038, 075 e 092 por corte. A proposta mantém a composição no Core sem delegar a um registro genérico a validação de cada operação. Mantém SystemServer e Hybrid onde é necessário provar escrita, observação, barreira ou autoridade independente. As decisões de regime só mudam com o contrato positivo e negativo demonstrado. A existência de um helper não prova que seus consumidores abandonaram o mecanismo antigo.

## Ordem de execução

A [AET-241](../../../tasks/241-reconstrucao-core.md) coordena a campanha. Cada linha do [quadro](../../../tasks/README.md#migração-do-core-e-revisão-do-qgk) aponta para a tarefa completa. A ordem numérica é uma ordenação válida do grafo. Antecipar somente declarações necessárias ao próprio corte. Por exemplo, AET-244 declara telemetria nas fachadas antes de AET-246 preencher os outros serviços.

```mermaid
flowchart LR
    A242 --> A243 --> A246
    A242 --> A244 --> A245
    A244 --> A246 --> A247 --> A248 --> A249 --> A250
    A246 --> A248
    A243 --> A249
    A247 --> A249
    A248 --> A250
    A243 --> A251
    A248 --> A251 --> A252
    A245 --> A252
    A246 --> A252
    A248 --> A252
    A249 --> A253
    A250 --> A253
    A251 --> A253
    A252 --> A253 --> A254 --> A255 --> A256
```

1. **242–246.** Fixar controles e dependências. Separar ABI. Construir coleta e validação antes dos consumidores de custo. Reservar a ativação de perfil pela mesma decisão nas interfaces. Extrair configuração e contratos comuns.
2. **247–253.** Migrar por unidade de posse com todos os consumidores, sem coexistência silenciosa. Fechar instalação, sessão, Binder, apresentação, recursos e ferramentas. AET-253 verifica cobertura e termina instrumentos e casos novos antes da bateria.
3. **254–255.** Executar a sequência nova completa com orçamento, falhas agrupadas e repetição seletiva. A dependência de 255 significa ter os resultados de 254. Falha independente não interrompe o lote. Aprovação da suíte é condição de entrada em 256.
4. **256.** Legado independente, diferenciais, aplicativos e Perfect, regressão e M00 com autorizações específicas. Só então consolidar decisões, atualizar AGENTS.md e RULES.md, diagramas, grafo, números, matriz, registro de riscos e documentação pública que mudou. Sem merge em main ou publicação automática.

## Alcance da aprovação

Aplicar as decisões de fronteira, migração, TDD e instrumentação para executar 242–253 na branch, com commits incrementais. As metas de medição e os limites operacionais do [perfil](plano_perfil.md) são propostas verificáveis, sem relaxamento implícito. O escopo não inclui funcionalidade adicional de M07.5, mudança de expectativas legadas, novo subsistema de segurança, publicação de instalador ou autorização antecipada de regressão.

28/12/2026 · [AET-165 · inspeção real de Gates](gates.md) integra esta campanha. Incluir R165-01 a R165-09 na validação da instrumentação, do dono e do QGK Inspector.
