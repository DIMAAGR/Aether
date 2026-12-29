# Pilotos de carga sem execução de imagens

[Revisão](revisao_elf_loader.md) em f2c73323. Medir EL1 test_stack por alocações novas mantendo bytes, NUL, erro, limite e ordem. EL2 test_guards conta leituras e alocações no trecho de validação, com extremos de permissões e layout. EL3 test_binding conta projeções de rotinas e efeitos na falha de bind e rollback. EL4 test_pages compara contra referência em duas passagens com proteção simulada, conflitos e falhas parciais. Cada caso usa rustc isolado em diretório privado, sem FFI ou execução de imagens. Reverter cada caso pelo método isolado caso o custo ou o contrato divirjam.

## Evidência local

macOS 27.0 Apple Silicon, Python 3.11.6 e rustc 1.100.1 edição 2024. Executar cada seletor isoladamente com o sufixo da tabela. As pastas ficam em `~/.local/share/aether-context-tools/logs/run-20261229-` acrescido do ID.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -ec 'umask 022; exec nice -n 15 python3 -B -m unittest -v tests.reconstrucao.elf_loader.ElfLoader.test_stack'
```

| ID e seletor | Red, saída 1 | Green, saída 0 | Refactor, saída 0 |
|---|---|---|---|
| EL1 test_stack | 014640.kQwezFTw | 014702.2YikI9no | 014718.fIvL9U6N |
| EL2 test_guards | 014640.NjLRO7n4 | 014704.an4uzBEV | 014719.N4Ao2jsZ |
| EL3 test_binding | 014641.z9TrbhAD | 014704.1AtSbSr4 | 014720.rQRFxTxD |
| EL4 test_pages | 014641.4AZ7cVTo | 014705.BnULo0hR | 014720.WqyLZNKg |

- EL1. Quarenta argumentos exigiam 44 alocações novas frente a 5 com um argumento. Após a mudança ambas as cargas têm o mesmo número, sem contar realocações. O teste confere endereços, bytes de π, argumento vazio e ambiente, guardas, alinhamento, retorno cooperativo e entropia simulada. Um NUL após π preserva a posição 2 e todos os bytes seguintes no NulError, sem pedir entropia. Um argumento de uma página ainda pede entropia antes de falhar. A refatoração delegou a construção do erro ao próprio CString sem desembrulhar o erro.
- EL2. Para PIE, intérprete e três regiões da pilha, oito leituras e sete alocações no trecho caíram para cinco leituras e zero alocação. Foram recusadas combinações erradas de bits em cada posição, limites divergentes, listas incompletas, ausência de regiões e W+X do intérprete. O trecho continua lendo as três listas antes de escrever diagnósticos.
- EL3. Em duas falhas do consumidor, com provedor carregado, houve 16 projeções de rotina antes e 8 depois. Restam as do provedor. O dublê observou duas liberações, mensagem de rollback e precedência do erro de liberação. O caso de sucesso exige as duas listas na ordem e os endereços de provedor e consumidor. O caso sem provedor recusa antes da projeção.
- EL4. Nas cinco disposições de RELRO em um mapa com lacuna, 59 acessos a flags acima do orçamento de um por segmento por página caíram a zero excedente. O oráculo enumera blocos de 4 KiB para comparar escritas restantes em páginas de 16 KiB. Cada posição de falha simulada deve produzir exatamente o prefixo de operações esperado e preservar a etapa. O conflito sintético na mesma página aciona deliberadamente a asserção de depuração W^X, capturada por catch_unwind antes de qualquer efeito. O diagnóstico aparece nos logs das três etapas. Em Red houve também a falha não capturada do contador. Em Green e Refactor apenas o controle negativo foi capturado e o unittest encerrou OK. Na refatoração a leitura de flags passou para depois do teste de interseção.

Conferência de fontes e logs por Context Mode, resumos Git por RTK e diff --check sem problemas. Nenhum aviso nas oito execuções verdes. Os blocos a partir de `#[cfg(test)]` permaneceram idênticos onde existentes. Sem Cargo, teste legado, vDSO habilitado, mapeamento, baseline, medição de tempo ou execução de convidado. Os pilotos não atestam comportamento do kernel ou das interfaces FFI.
