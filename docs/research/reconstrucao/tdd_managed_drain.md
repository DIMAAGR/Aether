# AET-248 · Drenagem do SystemServer

[Revisão por método e decisões anteriores ao corte](revisao_managed.md). Plano na base f843702d, managed.rs com SHA-256 a3ad772c1fcaaaba46b6126a7e80db933a37caa50e33cd70bc616cda8e64b05f. Preservar o legado, a sondagem final, a autorização, as marcas de trace e a ordem do protocolo.

- R248-MD1 exercita o corpo de Server::serve e Step com controle Unix, um filho instrumental e arquivos em diretório privado. Red esperado ao fechar o leitor de stderr após criar o pipe e antes do início do supervisor. O diagnóstico de sucesso não pode cancelar o terceiro +. Conferir linha original quando o leitor existe. Exigir falha e ausência de confirmação de S para erro de energia, resíduo, falha de marca ou perda do controlador. Preservar T e coleta. Green limitado à escrita falível do aviso.
- R248-MD2 executa verify_drained e walk com arquivos reais. O adaptador ordena apenas na fixture e conta materializações de caminho para arquivos regulares, excluindo descida de diretório. Red esperado com um caminho por resíduo. Green exige uma materialização total para os achados, zero na árvore limpa, contagem e primeiro caminho preservados, falha tardia prevalecendo. Cobrir profundidade, link e nome não UTF-8. Nenhuma alteração na política de seleção.

Execução individual em série com evidence-run e rustc isolado. Sem Cargo, Android, launcher, produção externa ou suíte.

## Reprodução e evidência

macOS 27.0 arm64, Python 3.11.6, rustc 1.100.1 (20ddd0171 2026-11-25), edição 2024. Cada invocação executa um único método em [managed_drain.py](../../../tests/reconstrucao/managed_drain.py) e cria diretório temporário privado por prova. Logs em `~/.local/share/aether-context-tools/logs/`, prefixo `run-20261228-` seguido do identificador na tabela.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -ec 'umask 022; exec python3 -B -m unittest -v tests.reconstrucao.managed_drain.ManagedDrain.test_shutdown_ack'
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -ec 'umask 022; exec python3 -B -m unittest -v tests.reconstrucao.managed_drain.ManagedDrain.test_first_residue'
```

| Caso | Red, saída 1 | Green, saída 0 | Refactor, saída 0 |
|---|---|---|---|
| R248-MD1 | 201304.V876DNEh | 201318.pNVkorMF | 201331.9a10mYZy |
| R248-MD2 | 201306.nj8DInte | 201320.FeLIptGX | 201334.rLrGKLpG |

Os primeiros ensaios do piloto tiveram saída 1. Em 201227.ZDVIG5Ce, além da quebra com stderr fechado, fechar só a leitura do socket no cenário de perda do controlador deixou o processo aguardando até o limite externo de 8 s. Em 201236.NaxwBFoS, a criação do nome de arquivo com byte inválido falhou com código 92 no volume local. Antes de editar o produto, o piloto passou a fechar o peer inteiro com barreira antes da resposta de S e injetar esse nome no retorno de file_name sobre uma entrada real. 201253.UfWlwoL6 e 201255.FGseWukq reproduziram as falhas esperadas. A mensagem da asserção passou a exibir stderr integral e ambos foram registrados de novo no Red da tabela, com o mesmo piloto até Refactor.

## Resultados e limites

- MD1 exercita Step e Server::serve na íntegra em outra thread, com arquivos reais e UnixStream::pair. O filho instrumental verifica o quadro de seleção 5, identidade sintética e bytes P e S. Os colaboradores substituem lançamento, binding, preparo, espera de marcos, leitura da propriedade, publicação de amostras e término do serviço. Em Red somente broken saiu 1 na versão final do piloto. Após trocar eprintln por writeln com descarte exclusivo do resultado de escrita do aviso, o processo com pipe sem leitor entregou PID, confirmações de V, Q e S e relatório de T. Normal preservou a linha exata. TimedOut da propriedade, resíduo e PermissionDenied da marca voltaram sem + de S. Perda de controle continuou BrokenPipe. A guarda instrumental exigiu uma coleta. O piloto não mede bloqueio por pipe cheio nem comprova coleta de um processo Android.
- MD2 executa verify_drained e walk com ordem controlada no adaptador de diretório. No Red, o contador de chamadas a path em arquivos regulares foi 130 e a expectativa era 1. Em Green foi 1, com total 130 e primeiro a/b/c/first.new. A árvore limpa materializou zero caminhos regulares. O erro tardio PermissionDenied prevaleceu após um achado. O nível 3 conta, o 4 fica de fora, link e .reservecopy ficam de fora. O instrumento mede materializações de caminho, sem inferir RSS, tempo ou custo de enumeração. A ordem de enumeração do produto permaneceu inalterada.
- Refactor substituiu a tupla local por Residues com count e first, documentou a continuidade da caminhada e a independência da confirmação em relação ao aviso. Ambos os logs finais registram um teste e OK cada. Mantidos Step, recovery, Plan::new, Plan::bind, prepare, await_power, wait_for_user e sondagem de controle neste corte. A adaptação posterior de poll pertence a outra unidade.

SHA-256 do piloto final `ee8d4b7e17cfbedf58920b0df96c9b52a9bf4ec580cc9e16f1436798b16be960`. SHA-256 de managed.rs na conclusão dos pilotos `266d7b456a4a3abe4d24bf386029191a5c1906c1512b131394bb881e641418d3`. O conteúdo posterior ao primeiro marcador `#[cfg(test)]` coincide com f843702d, SHA-256 `6f659cd4b5ecde70641d145b9121a709c74e3ea416f20b7f9ea679d2439640ce`. Uso de daily/RTK para estado, busca local dirigida por fonte, leitura exata dos trechos e ctx_execute para conferir falhas, resultados e legado. Sincronização e auditoria de índice centralizadas no lote. Sem estimativa de economia por volume indexado.
