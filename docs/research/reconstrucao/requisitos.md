# AET-241 · Origem e vigência dos requisitos

[Catálogo](../../../tools/architecture/requirements.tsv) · [Plano](plano_core.md) · [Mapa por origem](indices/core.tsv) · [Autoridades QGK](governo.md) · [ADR](../../decisions/decisoes.md)

Os identificadores são estáveis. As seções são as dos documentos do mantenedor. Prefixos SHA-256 identificam os textos locais em UTF-8. As condições no catálogo são cumulativas, inclusive quando o estado ainda é parcial. Não publicar os anexos brutos.

| Fonte | Decisão em vigor |
| --- | --- |
| O · ae9d42db2c · §§1–23 | Campanha integral, 1.042 quebras de linha. As duas cópias coincidem. Preserva a primeira versão be81449520 e amplia TDD, instrumentação e validação nos §§15–23. A sequência textual de R§7 explicita a ordem do diagrama de O§22. |
| R · 3b9884c7ce | Retomada da segunda onda, revisão cruzada inclusive de Claude e Codex, QuickCore, TDD focal, Aether Traces, QGK Inspector e preservação dos checkpoints. |
| C · 58a72e7209 | Recuperação, preservação e investigação incremental das fontes pelo Context Mode. O roteamento posterior de AGENTS exige também RTK e GitNexus. |
| M · 45dc96f8ea §§1–8 e decisões complementares do mantenedor, 30/12 | Revisão individual e reconstrução simultâneas. §6 na restrição de raízes designa as seis divisões reafirmadas na conversa. Indicadores separados. Concorrência conforme necessidade, sem executor universal. |
| G · 7f353f50cd §§1–10 | Governança, histórico, perguntas dirigidas, revisão independente e comprovação incremental. Complementa O§10. |

## Destinos da árvore ilustrativa

A ilustração é uma referência funcional. A determinação expressa de seis raízes substituiu a hipótese de criar raízes para cada tema e a sugestão inicial de `core/concurrency`. Nenhuma exigência funcional foi retirada. [RULES](../../../RULES.md) e ADRs 008, 017, 077, 083, 085 e 122 orientam o destino. Uma divergência requer análise antes da migração.

| Responsabilidade | Destino conforme contrato e dependências |
| --- | --- |
| Bootstrap, composição, orquestração, início e término | app coordena. contracts descreve garantias entre produtor e consumidor. |
| Identidades fundamentais, tipos, coleções, posse, tempo, sincronização, erros | foundation para invariantes sem I/O. shared para utilitários genéricos. Erros específicos ficam no contrato. |
| Unidades, caminhos, limites e padrões | constants apenas para invariantes globais. Configuração e leitura compartilhadas em services. |
| Aplicativos, pacotes, processos, sessões, ambientes, capacidades e estado | domain para valores e transições do produto. A autoridade da operação controla snapshots e persistência. |
| Eventos, mensagens, observadores, políticas e transporte | contracts para garantias comuns, services para mecanismos reutilizados. Subsistemas preservam semântica Android e platforms as primitivas do host. |
| Registro, agendamento, supervisão, recursos, diagnóstico, telemetria e desempenho | services quando houver consumidores. Avaliar services/concurrency para execução compartilhada, respeitando afinidade, ordem, cancelamento, pressão e Traces. Sem nova raiz, diretório vazio ou dependência de Studio. |

O inventário aprovado em c60647e5 registra 76 origens e 134 destinos distintos. Isso mede o plano. As transferências, retiradas, pendências e consumidores da segunda onda ficam no [cruzamento por método](core_onda2.md). A revisão independente apontou a restrição de dependências de services. O confronto com policy.tsv motivou um controle próprio. A existência de uma permissão excedente não demonstra uma chamada real.
