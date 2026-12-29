# AET-241 · Seleção explícita do Inspector

Base 0289235d. [Achado de navegação](revisao_suspensao_leitura.md). Em `collect::default` o primeiro starts_with vence o ID completo posterior e a ausência cai em outra sessão viva. A tela e o coletor de Focus repetem essa escolha. `Scope::Session` usa só o ID, também compartilhável entre origens. O retorno de um registro pausado tem o diretório do arquivo ainda disponível.

## Plano antes do corte

Separar a seleção padrão, a consulta abreviada de captura e o destino exato por ID e diretório. Resolver a consulta uma vez depois de publicar a primeira lista não vazia, priorizando ID inteiro único sobre prefixo único. Ausência e ambiguidade ficam indisponíveis até escolha da pessoa. A entrada via registro usa seu próprio diretório mesmo se a sessão tiver desaparecido durante a pausa. Preservar o estado padrão e a semântica das outras páginas. Alinhar Focus e o retorno a Traces com o mesmo destino.

- SEL1 · ID integral depois do mais longo, prefixo único, duplicidade e falta. Manter prioridade da sessão viva padrão.
- SEL2 · Lista inicial vazia seguida de publicação, nova ordem, troca de prefixo, remoção e reuso de ID em diretório distinto, dois registros em origens diferentes. Sem copiar diários.
- SEL3 · Ida e volta de Logs, cache de serviços e escopo de Traces, troca de página, ausência recuperável. Provar fios de decisão separadamente do desenho GPUI.

- SEL4 · Reusar apenas o adaptador de montagem do Inspector com um método novo. Verificar os quatro modos após retirada da sessão e retorno ao automático, sem projeções do diário nem clones. Atualizar no adaptador somente tipos e extração compatíveis com a nova seleção. Não executar métodos antigos.

## Implementação e revisão por chamada

| Método no Studio | Responsabilidade, custo e preservação |
| --- | --- |
| `studio.rs::prepare`, 304, `want`, 369 | O estado de automação gate-session vira uma consulta ainda não resolvida. A escolha normal continua ausente. Uma navegação com origem conhecida já leva o destino inteiro. Outras páginas preservam o texto de preferência com resolução genérica. Não coletar um feed adicional. |
| `pump`, 1208 | A aquisição publica primeiro Feed::Sessions. Somente após aplicar a mudança, com página Qgk e consulta pendente, resolve o prefixo e copia o destino para a aquisição corrente antes de Focus. Um vetor inicial vazio mantém a consulta. Uma nova ordem não reinterpreta uma consulta resolvida. Não reiniciar o coletor para fixar a escolha. |
| `collect.rs::SessionChoice::pin`, 314 | Consulta não vazia precisa de ID integral único, ou, na ausência de integral, prefixo único. Um ID inteiro vence IDs mais longos mesmo se eles vierem antes. Duplicidade integral em origens distintas, abreviação ambígua e falta viram Unavailable após a primeira lista não vazia. A resolução percorre no máximo duas vezes a lista publicada, uma só vez por consulta, sem coletar vetor de correspondências. |
| `SessionChoice::from_session`, `id`, `inspector`, 307–345 | Id e caminho da sessão identificam o destino exato. Correspondência linear por valores emprestados, sem reabrir diretório, copiar eventos ou usar PID. Só ausência de escolha chama default. `id` expõe a preferência original para os consumidores genéricos. |
| `default`, `Collector::art`, `Collector::focus`, 288,681,697 | Mantida a prioridade de sessão viva com pacote, outra viva, sessão com pacote e primeira disponível. Art conserva seleção genérica. Focus usa a mesma resolução do Inspector quando a página o pede. A chave de reaproveitamento inclui diretório, ID e tamanho. Após remoção invalida o resultado anterior, sem recarregar Methods para uma sessão indisponível. A visão de serviços em `pages/services.rs::service_map` compara também o caminho antes da apresentação. |
| `pages/qgk.rs::qgk`, 120, `inspector_picker`, 252 | Sem escolha e sem sessões conserva a apresentação inicial. A ausência explícita oferece escolha da sessão ou retorno a Automatic antes de ler filtros, projetar Gates, percorrer histórico ou pedir o mapa. O menu conserva 24 entradas, aplicativo, ID curto, tempo e regime. Acrescenta origem se presente e guarda ID e caminho de cada opção. Clona somente o Arc da lista no início da renderização. |
| `gate_side`, 778, `Scope::at`, `Collector::logs`, 241,853 | O link Provider log mantém a busca pelo dono do evento, inclusive SuspendBlockers, e vincula o escopo ao caminho. A consulta limitada toma uma única referência, ou nenhuma, sem reunir homônimos. Preserva os escopos genéricos Any, Session e Batch dos demais chamadores. |
| `pages/logs.rs::logs`, 106, `record`, 391 | A lista de sessões para Traces passa o caminho. No sentido inverso a origem é o diretório do próprio arquivo de registro. `interfaces/admin/src/records.rs::session` produz registros de owner no JOURNAL da sessão e `sessions.rs::logs` considera arquivos stdout e stderr diretamente nela. O clique de um registro pausado não consulta a primeira sessão com o mesmo ID. Os recortes de texto de ID nesses dois pontos respeitam caracteres. |
| `pages/runtime.rs`, cartão de sessão em 537–577, `Studio::go` e `logs_of` | Botões de Inspector e Logs recebem a origem do cartão. A troca de página continua desfazendo pausa, preservando a limpeza dos filtros aplicáveis e iniciando a aquisição pela rota existente. Não alterar política de ativação, estado de Gate ou comando de serviço. |

O primeiro Green já vinculou caminho e ID. No refino, o Focus inválido passou a descartar o cache anterior, o carregamento de Methods foi deslocado para depois das saídas sem trabalho, o menu preservou o regime e as legendas de Traces evitaram cortar bytes intermediários de um caractere. Não houve mudança de API em Admin ou configuração para Settings.

## Provas focais

macOS arm64, Python unittest e pilotos rustc edição 2024 em diretórios privados. Prefixo dos registros locais `run-20261228-`. Seletores novos de `tests.reconstrucao.session_selection.SessionSelection`. Não rodei Cargo, suítes ou casos preexistentes. A compilação de integração do Studio é acompanhada separadamente.

| Método | Red, saída 1 | Green, saída 0 | Refactor, saída 0 |
| --- | --- | --- | --- |
| SEL1 · test_prefix | 210108.RKwJhqxt | 210115.eetxkfjk | 210151.It3GJn0n |
| SEL2 · test_removed | 210108.9S3RGUzf | 210116.xmqrfm0S | 210153.DJL54LT9 |
| SEL3 · test_navigation | 205928.Aw9TkncD | 210116.90SgWVoU | 210154.9r8WESuS |
| SEL4 · test_render_route | 210109.dgp0Mh1a | 210116.XALXow5o | 210154.0PDL9sF4 |

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' sh "$(umask)" nice -n 12 python3 -B -m unittest -v tests.reconstrucao.session_selection.SessionSelection.test_prefix
```

1. Red devolveu o caminho one de abcd para a consulta abc mesmo existindo ID igual em two. Green e refino selecionaram two, aceitaram abreviação inequívoca e rejeitaram duplicatas, vazio e ausente. Verificada a seleção automática e mantido o fallback genérico fora do Inspector.
2. Red escolheu other após troca da lista. Depois o vínculo persistiu através da publicação inicial vazia, ficou indisponível com outra origem e reencontrou apenas o destino correspondente no retorno. Mesmo ID em dois diretórios e mesmo diretório com outro ID foram distinguidos.
3. Red estrutural detectou a ausência da seleção própria. As verificações finais conferiram a ligação na fonte entre navegação, coletor e os guardas de apresentação. Esta inspeção não interage com janela GPUI nem prova concorrência real do pump.
4. Red renderizou o mapa de active após a retirada de older. Depois Services, Gates, Timeline e Graph retornaram vazio e o modo automático recuperou active. Zero projeções de árvore e zero clones dos marcadores instrumentados de sessão, evento e Gate. O adaptador de extração em `inspector_cost.py` recebeu apenas montagem do novo tipo, caminho da fixture e os dois retornos vazios em lugar da construção GPUI. As asserções antigas permanecem intactas.

## Limites e reversão

A identidade é do diretório publicado e ID. O conteúdo é o corrente da sessão ao abrir o Inspector, não uma cópia histórica do instante da linha pausada. Uma substituição sob o mesmo caminho e ID ou correção de mesmo tamanho ainda depende da revalidação de arquivos. Renomear um diretório scratch ou sair da lista recente pode deixar um alvo indisponível, com escolha manual explícita para recuperação. Não inferir continuidade só pelo ID ou PID. A prova visual da pausa e da seleção após substituição de arquivo fica para a integração. Reverter em conjunto o tipo, as rotas, o cache e a montagem de teste, evitando desencontro entre a escolha da tela e a origem que o coletor carrega.
