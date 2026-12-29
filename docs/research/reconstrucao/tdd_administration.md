# AET-247 · Consultas de espaço e duração dos objetos pendentes

Plano anterior ao Red em 93520ed5. [Revisão por método](revisao_administration.md). Cada seletor de tests.reconstrucao.administration.Administration compila um trecho isolado em área privada via selecao.pilot. Escopo em visual/administration.rs e visual/pending.rs, sem mudanças na política de acesso.

* AD1 test_borrow_usage_root. Usar part, measure, data e occupied com diretórios temporários reais e um dublê de abertura por componente. Contar duplicações de descritor sem alterar o resultado de try_clone. Exigir zero cópias da raiz, abertura de cada filho, preservação da raiz após consulta, categorias de espaço de dados antigos e atuais, distinção de ausência e recusa e caminho vazio. Não unificar as consultas de cache com as da árvore inteira.
* AD2 test_source_copy_lifetime. Observar descarte das cópias temporárias na instalação. Conservar primeira publicação e comparação antes de adquirir o lease e nova comparação depois do provisionamento. Exigir ausência de cópia anterior nas duas fronteiras e recusa de bytes divergentes em qualquer leitura. Manter ordem de erros e verificação de dispositivo. A fixture substitui leitura e provisionamento, sem alterar o leitor de produção.
* AD3 test_pending_metadata. Projeção em verify_pending_app com estado que conta clones e descritores sentinela. Exigir zero clones do estado do pacote e retenção do código fixado por todo o segundo check_current. Preservar consistência de metadados, rechecagem de Settings, falhas de vínculo e precedência do erro de troca concorrente. Não mover o estado de referência usado pela closure.

Reverter qualquer corte que dispense uma verificação, antecipe a liberação dos FDs de código, altere os modos de publicação ou mude a precedência de erros.

## Evidência de execução

macOS 27 arm64, Python 3.11.6 e rustc 1.100.1. Um comando por vez em cada fase.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -ec 'umask 022; exec nice -n 15 python3 -B -m unittest -v tests.reconstrucao.administration.Administration.test_borrow_usage_root'
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -ec 'umask 022; exec nice -n 15 python3 -B -m unittest -v tests.reconstrucao.administration.Administration.test_source_copy_lifetime'
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -ec 'umask 022; exec nice -n 15 python3 -B -m unittest -v tests.reconstrucao.administration.Administration.test_pending_metadata'
```

| Caso | Red, saída 1 | Green, saída 0 | Refactor, saída 0 |
| --- | --- | --- | --- |
| AD1 | run-20261228-233249.6g7W9YtC | run-20261228-233307.cCIiUkQO | run-20261228-233327.2ZYaks8G |
| AD2 | run-20261228-233252.JKKY3VQS | run-20261228-233309.qwHpkfPw | run-20261228-233330.e5tGxCuC |
| AD3 | run-20261228-233258.1tQCtgIo | run-20261228-233309.bhltj7GG | run-20261228-233331.Ovy4u7O2 |

AD3 teve uma tentativa anterior run-20261228-233253.63SF7yKg com saída 1 porque o extrator não aceitava a declaração pública. O piloto normalizou o prefixo de visibilidade e repetiu o caso antes de editar o produto. O Red válido detectou quatro clones em quatro trajetórias. O Refactor manteve zero clones, código fixado até a revalidação e descarte dos descritores ao retornar. A fixture injeta recusa de metadados, falha de vínculo e perda de titularidade.

AD1 detectou quatro duplicações no primeiro grupo de consultas antes de medir occupied. Depois observou zero nesse grupo e no cálculo de espaço com os dois layouts. A fixture produziu 11 bytes de código, 38 de dados, 19 de cache e 5 de cache externo. O Refactor nomeou a referência ao pai e documentou a independência de offset. A abertura dos filhos no piloto usa o caminho temporário correspondente, sem simular todos os controles APFS.

AD2 detectou um vetor de comparação vivo ao adquirir o lease. Após a mudança observou zero. Divergência na primeira ou na segunda leitura e interrupção na preparação preservaram as recusas e as contagens de leituras. O Refactor conferiu também o titular retornado pelo dublê, removendo o aviso de variável sem uso da extração inicial. Digest, assinatura, gravação durável e consumo de memória real não foram medidos nestes pilotos.

Cada Green e Refactor executou um unittest por comando. A comparação dos blocos cfg(test) com 93520ed5 confirmou igualdade byte a byte nos dois arquivos. Sem Cargo, execução de legado ou acesso a instalações pessoais.
