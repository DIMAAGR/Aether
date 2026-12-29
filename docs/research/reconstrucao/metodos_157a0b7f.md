# AET-241 · Autoridade, sinais e operações comuns sobre 157a0b7f

Fase 3 em 29/12/2026. macOS 27 ARM64, rustc 1.100.1 e Python 3.11.6. Uma vaga de compilação, prefixo run-20261229-. Cada seletor exato em tests/reconstrucao/cases.tsv tem a reprodução no estudo correspondente. Nenhum controle administrativo novo.

## Contratos e custos

- [Sinais de encerramento](tdd_signal_restore.md). No supervisor macOS, salvar ação, máscara do handler e flags numa chamada sigaction, restaurar o prefixo adquirido em ordem inversa e preservar a posse no segundo sinal. Erro de restauração no Drop impede aquisição futura, sem alterar o resultado de uma sessão já encerrada. Cinco pilotos e controle de rollback simulam Darwin. Sinais reais em processo isolado pendem da fase 4.
- [Usuário de notificação e destinatário da escolha](revisao_grants_74d1.md). Três controles de observador e três de documento. Recusar o usuário divergente antes da retenção e do despacho. Validar o destinatário antes de criar, truncar ou conceder acesso ao documento. Conservar a atualização de escolhas de Settings, inclusive com destinatário retirado. FAC10 requer comprovar vida do conector em outro processo autorizado.
- [Operações comuns](tdd_common_adapters.md). E47 unifica as respostas às duas políticas Binder. E35 compartilha enquadramento de sucesso e exceção dos dois serviços, descartando resposta parcial. De 14 a 12 alocações frescas em seis chamadas sintéticas. E52 compartilha os argumentos de três sondas sem transferir o empréstimo. E57 lê um byte de controle sem consumir o restante.
- [Escolhas revogáveis e sessões](tdd_owner_access.md). Em E34, 90 → 72 leituras na amostra. Em E46, 10 → 9 buscas em nove operações e 1 → 0 cópias do nome do chamador na listagem. Nenhum novo cache. Separadas as duas folhas do instalador, preservadas as diferenças locais inclusive na montagem do parcel. Os seis grupos pendentes da [recontagem](tdd_copy_audit.md) receberam implementação. A recontagem posterior precisa distinguir a repetição do mecanismo e a delegação legítima.

## Inventário

Quinze origens e dezessete arquivos preparados. Conferência de tokens de cada método, com seis movimentações para registry e session. Onze funções novas e 25 corpos anteriores alterados. Varreduras 055755.TYxwDTRK e 055806.33A5Qzev, argumentos de macros em 055800.1lSepQ6U. Revisões 055915.Evq2esWQ e 055915.bC9Kl86B. A variante limpa tem 6.836 métodos em src, 1.284 alterados, 76.286 chamadas, 4.638 grupos, 12.828 ocorrências, 3.428 macros, 9.997 chamadas em laço e 919 esperas. Somadas as interfaces, são 7.777 revisões e 1.489 alterações acumuladas. Onze métodos apenas locais separados, com posições revistas. Integridade do legado verificada em 055804.Ofqlxvg1 e vínculos de entradas congeladas em 060022.j8rfen5o. O patch de 18 caminhos com 52 diferenças está intacto conforme 060023.dEa3zHRA.

O relatório 055755.S8JMNJaW exigiu registrar consumers.py no suplemento. Após o registro, 055913.6ADlS5U5 não apontou origem sem mapeamento. São 128 redistribuições presentes e duas parciais, launcher e microg. Esse resultado parcial continua com código 1. A avaliação deve priorizar um dono de contrato reconhecível sobre uma folha adicional sem utilidade.

## Verificações

Foram inscritos 18 controles novos. Verificação 055710.fWdKrfVw de 1.274 seletores únicos e 1.163 métodos Python em 290 módulos. Compilação `cargo check --offline --locked -j1 --lib --tests --features keystore,counter-audit,telemetry,rust-window,alloc-profile` na cópia limpa 055654.YQycNb9N e na árvore local 055725.poAnLzIF, ambas com avisos. R251-HO4, HO12, R249-FAC2, FAC7, R248-AT1, AT2 e R249-DOW2 passaram em 060010.B3yCS5cy, 060010.jvrsHetd, 060012.DLGl0yEY, 060012.eCsJajU9, 060013.PwXen9EF, 060013.cMT90r1L e 060014.fp3qhDWH. R248-PUB até R251-PUB passaram em 060014.xLGMtoHQ, 060028.t0t7pAM8, 060028.U2GN3ZSR e 060028.ZZDhioZa. Nenhum resultado de compilação substitui os diferenciais, o custo integrado, a suíte nova ou a regressão reservada.
## Uso local

Verificação 055152.ageCR62w de 4.914 fontes após 157a0b7f. A consulta de propriedade foi refeita após sincronizar mudanças em andamento. Conferência direta dos caminhos e das duas versões nas áreas de edição, contagens por ctx_execute sobre o inventário de chamadas e os relatórios de revisão. RTK global registrou 4.456 comandos, 45,6% de economia estimada. ctx_stats registrou 609 chamadas da sessão e zero bytes poupados. A indexação e esses contadores não estabelecem uma porcentagem de leituras pelo MCP.
