# AET-241 · Origem e vigência dos requisitos

## Piloto de governança

30/12/2026 · Fase 3, AET-242. [Operação](../../../tools/architecture/README.md#incremental-requirements). Base 722fc880, recuperação em f2d5629c, catálogo 339cc232 e alterações locais do piloto. As 79 linhas de relações antes de deduplicar entre consultas vêm do GitNexus em 339cc232 para directory.rs, environment.rs e transaction.rs. A consulta não indicou as três arestas excedentes em produção e a busca qualificada na fonte não encontrou referências diretas. Isso não exclui aliases ou variantes.

A revisão independente distinguiu o preenchimento de complete() de prova e questionou services → domain. O relatório inicial IcRFkfKI detectou permissões para services → domain, services → constants e domain → contracts. Removidas somente essas permissões em policy.tsv. A função allowed de layers.rs incorpora o arquivo na compilação. O teste preserva também duas arestas permitidas. Não mudou o runtime.

| Evidência local de evidence-run | Resultado |
| --- | --- |
| Jn71zz5C, MLSPzXfD, 20De9Wau | Falhas de criação da API, agregação, reabertura de vizinhos e validação de estados. |
| GwYEgZHI e gXXMnAG2 | Política divergente reproduzida em Python e Rust. A contagem inicial também incluía entradas a relocalizar. |
| 3e3tHhy7, V4Ss23dm, IAOqgN0J, BJOTgkyn, Dk5oYm5k | Etapas verdes de 13, 15 e 17 testes Python e três Rust. Segundo piloto com 104 métodos atuais, 21 relocalizações e pendências abertas. |
| TKPCWWCV, LUAk3HvJ, Ot9BXseI, tH7hhtaH | Build offline, 19 Python, três testes de camadas e rustfmt focal aprovados. Casos R242-REQ1 a R242-REQ14. |
| Vz8R6x0o | Terceiro piloto em 20 arquivos, antes de atualizar os textos. Saída 1 intencional. A02a e A06a comprovados no recorte. Nenhuma violação desses dois controles. Demais 32 sem prova automática. Cinco IDs pedem leitura independente. |

A lista de 107 métodos atuais inclui 47 Python e 60 Rust. No cruzamento Rust, 33 pedem nova leitura por mudança de versão e 27 estão pendentes. As 21 posições históricas sem correspondência e os 60 vizinhos do grafo ficam separados. O caso visit_staged registrou sete locais de chamada, quatro em laço. Frequência dinâmica não medida. Não creditar nova cobertura individual, redução de custo, migração de consumidor, reconstrução do Core, consolidação QGK, eliminação de duplicação ou instrumentação por essa enumeração. A validação foi focal. Nenhuma nova capacidade para Settings ou Android.

Revisões anteriores continuam no inventário original. Verificar os vizinhos do grafo anterior, macros, contratos e decisões de revisão sem sobrescrever as oito filas. O classificador é conservador por arquivo. Uma referência válida não resolve a avaliação semântica. Os próximos controles devem consumir provas de clones, perfis e variantes existentes nas fases autorizadas. O recorte não aprova a suíte integral, diferenciais ou M00.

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
