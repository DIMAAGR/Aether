# AET-245 · Amostras de Binder e ativações

[Plano antes do corte](revisao_perfil_binder.md). Árvore f6f38697. Testes novos de Python com arquivos sintéticos privados. Nada de execução do laboratório, navegador ou benchmark. A consulta de referências no conjunto versionado encontrou service_log_tail apenas em collect.py e build_report.py. Não há afirmação sobre consumidores externos ao repositório.

Plano de contrato. Manter binder_events com os campos de Binder, regime.facade_offers e service_log_tail como lista de strings. Projetar ativações em lista própria sem texto livre, sem concluir estado e sem replicar a máquina de estados do Admin. Metadados por fonte para origem, corte, rejeição e disponibilidade. Preservar a posição do arquivo em cada fonte e não intercalar por relógios diferentes. Ler arquivos opcionais uma vez sob orçamento e verificar identidade antes e depois. Conferir também o consumidor direto e a retirada de raw histórico do HTML inclusive em comparação.

* LAB8 deve revelar o desaparecimento de ativações após um prefixo cheio de Binder.
* LAB9 deve rejeitar leitura integral e linha sem limite, distinguir ausência, caminho indevido e truncamento.
* LAB10 deve reprovar a passagem de dados livres de ativação, manifesto e stderr ao resultado e testar ambas as gerações de snapshot sem interpretar propriedade.
* LAB11 deve reprovar a incorporação de conteúdo legado bruto no HTML e a rotulagem de eventos de outras origens como linhas exatas do broker.

A abertura QuickCore do binário de laboratório imprime o caminho em `src/core/app/activity/regime.rs:471`. A raiz do checkout em modo de desenvolvimento é target/differential canônica e o nome activity seguido de hífen e 32 hexadecimais vem de `src/core/app/activity.rs:198–209,229–234`. Validar essa origem ao consumir o recibo local. A via hospedada por SystemServer em activity.rs:699 é distinta. A autorização de execução permanece no Core.

## Implementação e limites

**Escolhas locais de laboratório.** Tetos de trabalho para este instrumento, sem alterar os esquemas de produtores. O limite por origem retém até 250 registros de Binder e outros 250 de ativação. Cada journal lê no máximo 4 MiB e cada linha admite 4 KiB incluindo LF. O leitor consome os fragmentos de uma linha grande até seu fim ou até o teto e a rejeita uma vez. O prefixo de arquivo não precisa estar inteiro em memória. A leitura do manifesto é de até 64 KiB com retenção das primeiras 250 ofertas. A busca secundária no stderr já decodificado cobre até 262.144 caracteres, retendo 100 categorias em ordem. O regex usa endpos para evitar criar outro texto e uma lista integral de linhas. Nenhum dado de stdout entra nessas categorias.

**Origem por método.** Em collect.py, parse_bench mantém os campos do recibo e aceita um único caminho de evidência ocupando uma linha, inclusive com espaços. bench_record continua a validar o fechamento e os erros. profile_app encaminha a evidence_path apenas o registro instrumentado e remove os caminhos dos dois registros após a seleção. evidence_path exige o registro válido e o padrão de diretório do build de desenvolvimento. Essa correspondência restringe a origem. Não é confirmação criptográfica de que o diretório pertence à tentativa. Um caminho fora da raiz ou ambíguo deixa a fonte sem dados e não tenta ler outro local.

parse_binder_and_qgk abre a pasta sem seguir o elo final e _read_source usa nomes fixos relativos ao descritor, sem seguir links, com abertura não bloqueante. Confere arquivo regular, um vínculo, UID e, depois de ler, identidade, tamanho, ctime e mtime. Uma troca durante a leitura descarta a projeção. Uma pasta já aberta mantém a identidade durante a passagem. Essas verificações independentes não representam uma transação sobre o conjunto. A fonte recebe status read, missing, unavailable, invalid ou oversize, mais bytes ou caracteres, quantidade de registros inválidos, omitidos e indicação de corte. omitted se limita aos válidos encontrados além da cota no trecho lido. Não é estimativa dos registros depois do teto. Um erro ou uma linha inválida não vira declaração de inexistência do serviço.

**Projeção por método.** _journal compartilha a leitura de Binder e ativação. _binder identifica somente os três formatos completos, comprimentos e limites numéricos, preserva os campos anteriores e a unidade em milissegundos. Linhas de diagnóstico alheias à família são ignoradas. _unique rejeita chaves duplicadas. _activation copia somente espécie de um vocabulário curto ou other, monotonic_ns em decimal textual e nome do Gate quando reconhecido em qgk.snapshot. Schema, campos adicionais e resultado da transição não são repassados. O Admin permanece responsável pelo estado e pela validação do protocolo. _offers conserva apenas nomes de formato admitido no manifesto. Nomes de serviços Binder, papéis conhecidos pelo produtor, PIDs, tempo e ofertas continuam visíveis. Os identificadores válidos não foram anonimizados.

**Apresentação.** Em build_report.py, _report_data e _safe_sample projetam a amostra inclusive de arquivos antigos e de --compare antes de incorporá-la. Linhas antigas de ativação raw são omitidas, sem tentar adivinhar estrutura. O construtor insere cada marcador do template uma vez e codifica o sinal menor que no contexto de script. renderTimeline conserva a busca nas linhas Binder e agora apresenta os grupos separadamente, inclusive totais retidos, visíveis, cortes e origem. Nenhuma janela adicional de 180 linhas. A referência temporal tem legenda separada. Falta validar visualmente e tratar a completude das barras de fase em unidade própria.

Esses limites valem para a ingestão secundária, não para stdout e stderr já capturados pelo subprocesso, leitura de todo um bundle pelo construtor, amostras de CPU e memória, fontes de outras abas ou root local de links. A nova projeção não torna o relatório inteiro adequado para divulgação. A confirmação de um marcador fictício ausente cobre o recorte de Binder, ativações, manifesto e categorias de serviço. A troca de conteúdo por categorias preserva o tipo da lista antiga, mas altera seu significado para eventuais consumidores privados fora do repositório. Reverter ingestão e apresentação juntas se uma fonte legítima exigir novo formato. Evitar reativar texto bruto no HTML.

## Evidência focal

macOS 27.0 arm64, Python 3.11, stdlib. Um caso unittest por invocação. Sufixos identificam `~/.local/share/aether-context-tools/logs/run-20261228-<sufixo>` contendo recibos brutos e código de saída. [Fixture sintética](../../../tests/reconstrucao/lab_binder.py) em pasta temporária privada.

| Caso | Red, saída 1 | Green, saída 0 | Refactor, saída 0 |
|---|---|---|---|
| R245-LAB8 test_independent_prefixes | 215238.CuFbx4sf | 215341.dyDEv7TO | 215533.WGvJLAIr |
| R245-LAB9 test_limits_and_source | 215239.1JvnEJ7Y | 215433.cUZ2wJa9 | 215535.IXs30uGb |
| R245-LAB10 test_typed_privacy | 215241.DRybCUD5 | 215342.myugXaZX | 215537.IIvbpm4a |
| R245-LAB11 test_report_provenance | 215242.6pBJCZSq | 215434.FZqoRDsf | 215538.FkfuNuhf |

* LAB8. O Red inicial não entregou amostra independente de ativações. Com 260 Binder, 270 ativações de tempo decrescente e 103 linhas de serviço, ficaram 250, 250 e 100 respectivamente. Omissões 10, 20 e 3. A ordem do arquivo foi preservada inclusive com timestamps invertidos. O teste adicional confirma limite de caracteres.
* LAB9. O Red passou por read_text contra a guarda da fixture. A tentativa 215341.LiKfXpNq avançou até o controle de caminho, mas o tmp do macOS usou o alias de /private. A fixture passou a reproduzir o caminho canônico que o runtime imprime. Nenhuma flexibilização no consumidor. Provas incluem linha longa seguida de oferta válida, UTF-8 inválido, LF ausente, elo simbólico, raiz errada, recibo inválido, diretório com espaços, limite de 128 bytes injetado, manifesto excessivo e substituição de arquivo durante leitura.
* LAB10. Red expôs o marcador privado. O controle atual confirma a retirada de texto livre e mantém marcas declaradas de ambos os Gates, inteiro superior a 2⁶³ sem arredondamento, classificação other, formatos de Binder, rejeições e falha isolada de manifesto. As linhas de Gate são deliberadamente mínimas, sem direito a conclusão de estado.
* LAB11. Red incorporou o marcador legado no HTML. O construtor atual remove o dado nos dois bundles e distingue as fontes no documento. O controle lê o HTML gerado, sem executar o JavaScript ou verificar a aparência.

Reproduzir da raiz, substituindo o método pelo seletor exato da tabela. Não rodar o laboratório.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' sh "$(umask)" nice -n 12 python3 -B -m unittest tests.reconstrucao.lab_binder.LabBinder.test_independent_prefixes
```
