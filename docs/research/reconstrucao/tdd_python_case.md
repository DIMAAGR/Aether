# AET-242 · Adaptador individual Python

Plano em 4dcc1f15 para uso posterior pelo coordenador de AET-254. Reutilizar o [preflight](prontidao_suite_ea1c.md) sem alterar focused.select nem iniciar lote. Nenhum caso de produto ou teste registrado será despachado por este adaptador durante os pilotos. Únicas entradas de teste em diretórios temporários privados com módulos inventados.

1. R242-PYA1 test_selection. Escopo e bytes exatos, processo distinto, helper relativo, nome de método, módulo externo que não deve ser importado, saída bruta inclusive bytes inválidos, troca de origem, ID não Python, repetição de diretório e ausência. Não recorrer a descoberta.
2. R242-PYA2 test_outcomes. Recusar resultado ausente, skip, erro, falha em subteste, expected failure, unexpected success e saída não zero. Não confiar em texto de OK escrito pelo corpo. Conservar subtestes de êxito sob um único método.
3. R242-PYA3 test_fatal. Aplicar focused.FATAL aos dois fluxos. Somente controles declarados antes da criação do adaptador, por ID, fluxo, linha exata e contagem. Rejeitar ocorrência faltante, assinatura adicional, fluxo diverso e saída sem resultado normal.
4. R242-PYA4 test_timeout. Prazo positivo, processo em sessão própria, término e coleta limitados ao grupo criado. Não sinalizar o pai. Preservar bytes parciais e estado de timeout.

## Contrato entregue

O coordenador futuro cria uma instância por checkout estável com `PythonCases(root, expected=controles)` de `tools.architecture.python_case`, onde root é Path. Sem controles, omitir expected. O construtor consome `reconstruction_catalog.inspect` uma vez. Cada `run(id, novo_diretorio, timeout=segundos)` exige um ID Python registrado, prazo finito positivo e pasta nova em pai privado. O chamador deve distinguir ValueError e OSError de sucesso e registrar falha de preparação ou infraestrutura, inclusive diretórios incompletos. Não há descoberta, loop de lote ou seleção de Rust. As exceções diagnósticas de PF ficam fora do despacho.

O pai compara os resumos de cases.tsv, diagnostic_methods.tsv e módulo antes e depois. O filho verifica a origem e compila os mesmos bytes validados. O interpretador atual com `-I -B` mantém site do ambiente virtual, evita bytecode novo e ignora PYTHONPATH e site pessoal. As raízes locais tests e tools são explícitas para evitar homônimos instalados. PYA1 prova importação relativa e um módulo tools.architecture que importa tests.reconstrucao. A compatibilidade de dependências externas do ambiente autorizado, como tree-sitter nas ferramentas de cópia, continua para o preflight de ambiente. Não se usou -S.

O nome estático e o método efetivamente ligado são conferidos, incluindo origem do código e qualname após unwrap. O filho monta somente uma TestSuite de um caso, preservando fixtures de classe e módulo. unittest.json, quando concluído, contém o PID, nome, hash do módulo, contagens e eventos start, stop e success. Uma execução, uma identidade, um sucesso, nenhuma omissão, falha ou erro, código zero, árvore estável nas verificações e diagnóstico admitido são condições para passed. Só esse estado aprova. skipped, failed e timeout permanecem distintos e não aprovam. result.json conserva PID, código assinado, intervalo monotônico de processo e flags. A saída parcial bruta permanece em stdout.log e stderr.log. No prazo expirado o pai encerra o grupo da sessão criada enquanto o líder ainda não foi coletado, depois espera por ele.

Os controles prévios têm forma `{id: ("stderr", b"Fatal signal 11 (fixture)", 1)}`. stdout também é elegível. Cada literal contém uma assinatura de focused.FATAL, sem CR ou LF. O leitor compara a linha em bytes removendo apenas o LF terminal, conta ocorrências e recusa assinatura extra, inclusive no outro fluxo. O controle nunca autoriza interrupção ou saída anormal do executor. A tabela efetiva de exceções, se houver, precisará de vínculo documental pelo coordenador. Aqui só há controles fictícios.

## Evidência focal

macOS 27.0 arm64, Python 3.11.6, diretórios TemporaryDirectory individuais. Comando por seletor, sequencial, substituindo SUFIXO pela coluna abaixo.

```sh
mask=$(umask)
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' focal "$mask" nice -n 15 python3 -B -m unittest "tests.reconstrucao.python_case.PythonAdapter.test_${SUFIXO}"
```

Recibos locais com prefixo `run-20261229-`. Cada Red retornou 1 na API inicial sem despacho, cada Green e Refactor retornou 0 com exatamente um unittest.

| ID | SUFIXO | Red | Green | Refactor |
|---|---|---|---|---|
| R242-PYA1 | selection | 065119.EpXPOlqn | 065213.TsIVb7tk | 065408.2m6vSyQX |
| R242-PYA2 | outcomes | 065120.FBdfrWqr | 065214.srO88vH3 | 065408.8gT9xKZy |
| R242-PYA3 | fatal | 065120.OzOlvgf0 | 065215.jGrC5ncK | 065409.Pg1Y1wLW |
| R242-PYA4 | timeout | 065120.QCb4gsfv | 065216.78xYIa9q | 065410.iJRowZ04 |

Reforço de identidade PYA1 em 065244.oABvceeL, saída 1. TestCase.id() sozinho ainda indicava o nome solicitado depois da substituição por outro método da classe. Após a verificação do corpo ligado e das duas raízes locais, 065253.gOPVHCKn e PYA2 065254.p8Sh1D6E passaram. A refatoração concentrou a espera e coleta em _wait. PYA2 diferencia subteste falho e omitido, OK impresso sem recibo e êxito esperado tratado indevidamente como normal. PYA3 inclui encerramento tardio com status 5 após recibo. PYA4 confirma o grupo separado e preserva bytes parciais. Consulta ao índice compartilhado e inspeção de fontes e recibos via Context Mode local, resumo Git por daily/RTK.

## Limites para AET-254

O processo isolado executa código de teste confiável, com efeitos de importação, setup e teardown. O mecanismo não garante imutabilidade de helpers, ferramentas externas ou artefatos. O coordenador ainda precisa controlar proveniência do checkout, dependências, HOME, retenção, disco e sessões externas. Os logs dos programas chamados e capturados internamente pelo teste não chegam automaticamente aos dois fluxos. Um descendente que muda de sessão ou sobrevive à saída normal pode exigir supervisão própria. O tempo da criação do processo, verificação dos logs e coleta final não constitui prazo rígido. O adaptador lê os arquivos linha a linha com custo proporcional ao volume, sem cotas ou truncamento. Nenhum caso real do catálogo foi executado por esta via. AET-254, integração e regressão permanecem pendentes.
