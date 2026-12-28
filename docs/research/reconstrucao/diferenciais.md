# Histórico diferencial e medições de publicação

[AET-241](../../../tasks/241-reconstrucao-core.md) · Fase 1 em 142f3363 · [34 arquivos](diferenciais.tsv). Análise integral estruturada dos 32 JSON e do TSV de [resultados](../../../tests/differential/resultados/), com leitura do [gerador AET-103](../../../tests/differential/host/publication_benchmark.py). Evidência histórica. Nenhum binário, fixture, caso diferencial, M00 ou benchmark de produto foi executado. Os contadores descrevem o acervo. Não constituem resultados desta versão.

## Contratos e unidade de contagem

Quatorze arquivos registram ARM64 Android API 35 e página 16.384. Em cada um, identificadores são únicos e a classificação corresponde à esperada, inclusive nas divergências. Há 623 registros para 72 IDs, com 509 equivalências, 100 diferenças conhecidas, 12 divergências e duas ocorrências sem execução. Nas versões com indicadores, os totais de equivalência geral, cobertura de execução e conformidade da baseline fecham com os registros. A razão de equivalências sobre 623 não seria uma taxa de compatibilidade do projeto. Os conjuntos têm interseções e mudam de geração.

| Arquivo JSON | Registros | Equivalente | Conhecida | Divergente | Sem execução | Divergente ou sem execução |
|---|---:|---:|---:|---:|---:|---|
| aet-005-android15-16k | 24 | 18 | 4 | 1 | 1 | stack_exec, probe_apk |
| aet-007-android15-16k | 37 | 27 | 8 | 1 | 1 | stack_exec, probe_apk |
| aet-008-android15-16k | 42 | 34 | 7 | 1 | 0 | elf_4k |
| aet-009-android15-16k | 48 | 40 | 7 | 1 | 0 | elf_4k |
| aet-010-android15-16k | 48 | 40 | 7 | 1 | 0 | elf_4k |
| aet-012-android15-16k | 53 | 44 | 8 | 1 | 0 | elf_4k |
| aet-014-android15-16k | 53 | 44 | 8 | 1 | 0 | elf_4k |
| aet-015-android15-16k | 6 | 4 | 2 | 0 | 0 | — |
| aet-016-android15-16k | 62 | 51 | 10 | 1 | 0 | elf_4k |
| aet-068-android15-16k | 2 | 2 | 0 | 0 | 0 | — |
| m02-bootstrap-android15-16k | 71 | 60 | 10 | 1 | 0 | elf_4k |
| m02-contratos-android15-16k | 67 | 55 | 11 | 1 | 0 | elf_4k |
| m03-native-android15-16k | 72 | 61 | 10 | 1 | 0 | elf_4k |
| pre-aet-008 | 38 | 29 | 8 | 1 | 0 | elf_4k |

Doze IDs aparecem com mais de um SHA não vazio. Em um décimo terceiro, probe_apk, a variação inclui ausência de digest. Não inferir troca de artefato desse vazio. Há cinco mudanças de classificação entre arquivos para o mesmo ID, em elf_4k, stack_exec, probe_apk, reloc_abs e entry_bionic. O primeiro ilustra o risco de equiparar vereditos pelo retorno. AET-005 registrava duas rejeições equivalentes. M03 registra recusa de alinhamento no Aether e ausência de tabela de hash no carregador de referência. A entrada não comprova cobertura de ELF de 4 KiB. Em probe_apk, preservar o digest externo do APK e o do ELF efetivamente comparado. Em stack_exec, conservar permissão real da pilha, retorno e contexto da execução antes de concluir se a causa mudou.

Dez arquivos implementation_correctness guardam contadores iguais para planejados, executados e aprovados, entre 85 e 131. Três não incluem plataforma. Como faltam identificadores e motivos individuais, não unir essas contagens nem usá-las como prova de preservação da suíte. O contrato de regressão precisa ligar o caso à revisão, estado local, perfil e identidade da entrada, às condições de execução e à causa detalhada de controles negativos.

## Provas parciais de entrada e ART

* AET-012 separa a observação macOS de 364 instruções, com TCB na pilha e sem executar MSR, da sequência de syscalls e do exit_group 40 de Android. AET-016 mostra a operação pendente 48 no worker, o acesso da referência a urandom e quatro registros de mudança de proteção. O primeiro limite observado não descreve todo o ciclo.
* AET-013 preserva dois provedores homônimos, valores distintos por handle, símbolo oculto e recusa de acesso cruzado. As duas saídas 42 coexistem com diferenças no diagnóstico. No controle Android com falha de socket forçada, 404 bytes em stderr reproduzem o caminho registrado no host.
* AET-014 e o ensaio de thread pointer de M02 distinguem o comportamento original do adaptado. Nos dois registros o original difere do de Android. Nas duas estratégias adaptadas de M02 os dois registros por thread coincidem com Android, incluindo retomada e destruição. Recalculados os cinco pares de medianas de AET-014 e os 14 valores adaptados de M02. Das 160 linhas de custo de M02, cada combinação sequencial conserva sete observações depois de excluir a rodada zero. Em concorrência são 28 por estratégia, quatro threads em cada rodada. Tratar threads da mesma rodada como correlacionadas.
* Dois registros de AET-023 documentam que a reserva alternativa acima do limite de endereço foi liberada sem executar DEX. A variante APEX 0004 registra cinco pares com status e stdout correspondentes, inclusive a exceção prevista. O host usa o coletor SS e interpretação sem JIT, a referência usa CMC. Não promover o primeiro experimento a sucesso pelo segundo.

## Reconferência estatística da AET-103

A carga própria retorna 42 por página de 16 KiB. A matriz cruza sete tamanhos de 16 KiB a 64 MiB, quatro mecanismos e dois modos. O modo individual cobre os três menores tamanhos e exclui Mach-O. A rodada 0 usa processo e mapeamento novos, sem garantir máquina fria. Cada uma das 467 combinações tem uma rodada inicial e 30 subsequentes. Conferidos os 14.477 registros, a unicidade de rodada por grupo, o papel das contagens e os checksums previstos. As 14 colunas presentes no TSV coincidem com o JSON linha a linha. O campo calls omitido é reproduzível para as duas operações repetidas desta fixture pela divisão do checksum por 42. Não fazer essa inferência em um protocolo genérico de desempenho.

O [resumo](../../../tests/differential/host/publication_benchmark.py#L120) calcula mediana, p95 por posto superior, limites, dispersão absoluta mediana e distância p95–p05. A conferência independente refez os cálculos também por chamada quando aplicável e distinguiu CPU em µs, tempo em ns, memória privada e footprint em KiB. O zero de uma fonte ausente não deve contar como leitura física. Em particular, parse_rows injeta zeros para métricas indisponíveis conforme o produtor. A coleta Rust, Android e Mach-O tem contratos diferentes.

| Comparação das séries aquecidas | Esquerda mais rápida | Direita mais rápida | Inconclusiva |
|---|---:|---:|---:|
| Android no emulador × candidato | 52 | 131 | 19 |
| Mach-O assinado × candidato | 36 | 22 | 26 |
| Cópia RW→RX × MAP_JIT | 23 | 16 | 41 |

Os 934 resumos e 366 comparações fecharam em 15.744 verificações de valores e conjuntos. Recalculados ambos os limites dos 366 intervalos de confiança com a semente específica e dez mil reamostragens por comparação, incluindo os quocientes nas direções próprias. O campo unit falta na comparação entre cópia e MAP_JIT, embora a diferença alterne entre tempo total e tempo por chamada. Registrar a unidade na definição de cada medida. Os intervalos exploratórios não corrigem comparações múltiplas. Não escolher um mecanismo global pelo número de vitórias. O Android usou emulador, a imagem Mach-O já estava assinada e o JIT do ART não foi ativado. O teste de publicação não mede o uso de memória de um aplicativo completo.

O registro declara árvore modificada em 7a24816fc8. Três fontes atuais coincidem com os hashes da fixture, incluindo os dois runners C e o benchmark Rust. Para o controlador Python, o conteúdo em 7ebfe41669 coincide e a única diferença para o atual é a migração do caminho de src/platform para src/platforms. Não atribuir uma identidade binária à árvore de trabalho pelo commit. O gerador registra um dispositivo conectado e declara por constante alguns metadados do emulador. Conferir a associação com a instância real antes de aceitar novas medições. Seu diretório de saída padrão é versionado. Preservar históricos e isolar toda nova execução.

## Reprodução da auditoria

No diretório privado registrado no [índice](README.md), evidence-run em 28/12/2026 para results.py 140603.JMTfbSzn, classify.py 140640.twYmmHKD, cases.py 140903.G1DIS5u7 e identity.py 140921.pdP4Rgy1. A primeira conferência estatística procurou MAD em dois agrupamentos que não o fornecem. Após ajustar a leitura aos campos efetivos, pub.py full em 140816.EYe6486W recalculou os resumos e as comparações sem executar o benchmark. tls.py 141007.aSUz5izG conferiu as medianas. diffrows.py 141059.2bxxMjOx alimentou o inventário. Uma consulta preliminar procurou window-manager-link no subdiretório errado. O arquivo está diretamente em tests/differential e não integra o conjunto de resultados.
