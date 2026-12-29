# AET-241 · Package, Studio e verificação de arquitetura sobre 3d393b00

29/12/2026, fase 3, macOS arm64, rustc 1.100.1 e Python 3.11. Prefixo dos recibos locais `run-20261229-`. Os 18 novos seletores elevam o cadastro a 990, sem repetição de chave ou combinação de alvo, método e features. Não foi executada uma bateria.

## Revisão das fronteiras

* [Package](migracao_package.md) e [provas de leitura](tdd_package_split.md). A fachada reexporta os diagnósticos. O leitor e o retrato de GApps preservam a verificação de mudança entre as operações. A consulta repetida de identidade depois de ler os bytes impede tratar como estável um arquivo substituído. PKD usa ZIP Stored. NA1 e NA2 com Cargo passaram em 033013.jLzUuYS6 e 033018.a0Tld9zj.
* [Studio](tdd_performance_split.md). A comparação usa empréstimos. Os callbacks de exportação compartilham a seleção exibida e só serializam o formato pedido. O tempo de vida dos dados vai até o descarte dos callbacks. A prova de chamada usa dublês, sem clique nativo.
* [Identidade dos módulos](tdd_module_identity.md). R248-BD1 a BD4 designam respectivamente routes, declarations, boundaries e aliases. São quatro seletores da etapa estática BD1–2 do [plano de Binder](plano_binder_domain.md). O verificador restringe a projeção de caminho a oito origens, sem mudança do manifesto congelado. A prova sintática não dispensa conferir o catálogo compilado e o comportamento posterior.
* [Relatório manual](tdd_governance.md). A fila interativa continua permitindo triagem. Para aprovação de relatório o consumidor exige decisões completas. A matriz de features agrupa os fechamentos locais iguais. O workflow não dispara em push ou PR. A execução de validação continua pendente. Nenhuma capacidade de runtime configurável nova.

## Compilação e inventário

Cargo em série com `--offline --locked -j1`. Studio com GPUI e Admin em 033022.3YYVoZrR, CLI com keystore,telemetry,rust-window,alloc-profile em 033024.DuwTyqsB e sem defaults em 033034.x52ngjwz, biblioteca com `--lib --tests` em 033039.Ufohjhaq. Passaram com avisos, inclusive importação sem uso. Comandos na [conferência anterior](metodos_6ffb8fe2.md).

| Escopo | Recibo de chamadas | Revisão | Mantidos | Alterados |
|---|---|---|---:|---:|
| src no índice | 033439.H54MTNoN | 033522.FMaf81bo | 5.605 | 1.200 |
| Studio | 033427.lZkQ6YSu | 033457.JwnSP1v3 | 314 | 68 |
| Admin sem alteração | anterior | anterior | 294 | 117 |
| Settings sem alteração | anterior | anterior | 129 | 17 |

7.744 decisões com 1.402 alterações acumuladas. O índice contém 76.210 pontos em src e 15.166 no Studio. No checkout, 033428.F1N1fn9A e 033522.Es9Z6Zt4 contêm 11 métodos adicionais das [variantes locais](indices/variantes_locais.tsv). Argumentos de macro em 033433.HHAtrIa9. Manifesto legado conferido por hash em 033437.2b5mD9rs. A migração física em 033428.T6ppybod saiu com 1. Das 130 redistribuições, 24 têm todos os destinos, 16 são parciais e 90 aguardam. Dos 33 novos endereços, 17 faltam. Nenhum caminho sem classificação. Presença física não comprova o contrato. Sem execução legada, regressão integral, diferencial ou M00.

Para repetir, selecionar individualmente em `tools/architecture/focused.py` os IDs registrados nas notas, usar `evidence-run` e os comandos de [revisão por escopo](../../../tools/architecture/README.md). Não misturar recibos das duas árvores.
