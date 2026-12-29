# AET-241 · mapeamentos do Darwin

Plano em 93520ed5 antes de editar o produto. [Revisão](revisao_memory_maps.md). Escopo de custo local sem mudança de autoridade, configuração ou superfície convidada.

| ID e seletor de MemoryMaps | Hipótese e oráculo | Controles |
|---|---|---|
| R241-MAP1 test_rw_once | Em Reservation::load uma proteção RW basta quando também é a final. Medir invocações antes e após a cópia e verificar bytes, permissões lógicas, registro e escrita. | RW com e sem dados, R, RX sem JIT e None, rejeição de overlap, limites, falhas de proteção inicial e final e ausência de invalidação prematura. |
| R241-MAP2 test_placement_page_once | Em anonymous::map_with_placement uma chamada de page_size basta para validar pedido e endereço recebido. | Fixo, dica ignorável, anônimo sem dica, endereço incorreto, retorno desalinhado, MAP_FAILED, comprimentos inválidos, overflow e recusa de RX antes de mmap. |

Usar `selecao.pilot` com extração dos métodos reais e dublês de mprotect, mmap, page_size e invalidação. Não mapear bytes executáveis nem tocar páginas do processo fora do buffer sintético. Manter testes congelados literalmente. Reverter os dois trechos independentemente se houver divergência. Sem benchmark. A verificação mede chamadas, sem equivalência com contagem de traps ou ganho temporal.

O [manual Apple de mprotect](https://developer.apple.com/library/archive/documentation/System/Conceptual/ManPages_iPhoneOS/man2/mprotect.2.html) especifica mudança de acesso e erros. Não fornece um contrato de sincronização de threads ou de publicação de dados por repetição de RW. `load` exige acesso exclusivo e intervalo novo da reserva privada. Os caminhos de produção constroem essa reserva localmente antes da entrega. Entre as chamadas existe apenas a cópia. Não há protocolo permitindo alteração por terceiro nesse período, nem garantia contra uma modificação externa fora de contrato. RX requer a transição ou a publicação JIT e sua própria coerência de instruções. Nenhum desses caminhos deve perder proteção.

## Ciclo focal

macOS 27.0 arm64, Python 3.11.6, rustc 1.100.1 edição 2024. Executar individualmente com SELETOR igual a `tests.reconstrucao.memory_maps.MemoryMaps.test_rw_once` ou `tests.reconstrucao.memory_maps.MemoryMaps.test_placement_page_once`.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' sh "$(umask)" env CARGO_BUILD_JOBS=1 CARGO_NET_OFFLINE=true nice -n 15 python3 -B -m unittest "$SELETOR"
```

| Caso | Red, saída 1 | Green, saída 0 | Refactor, saída 0 |
|---|---|---|---|
| R241-MAP1 | run-20261228-233723.jtMBH3G6 | run-20261228-233736.hp99pO1b | run-20261228-233748.6YDpgruj |
| R241-MAP2 | run-20261228-233726.JZDz0NUa | run-20261228-233738.rTKZ0x7B | run-20261228-233750.7Cc6LrDb |

MAP1. Red reproduziu ([3,3],[3,3]) em vez de ([3],[3]) com carga RW com e sem dados. A classe de proteção do dublê ganhou a visibilidade pública do original para resolver um aviso de interface privada em Red. Oráculos preservados. Em Green só a proteção final diferente da inicial invoca o segundo mprotect. Proteções R, None e RX sem JIT produziram [3,1], [3,0] e [3,5,99], onde 99 identifica a invalidação de instruções. As falhas da primeira chamada ou da transição final não registraram intervalo. O dublê não emula permissões efetivas. A ordem medida é a das chamadas, e os bytes são observados ao retorno.

MAP2. Red mediu [1,1,1,1,1,2,2,1,2,2,1] consultas de tamanho de página, Green e Refactor mediram uma em cada caso. O curto-circuito de endereço fixo incorreto já não fazia a segunda consulta. Dica, flags de mapeamento, contagem de chamadas nativas simuladas e recusa antes de mmap foram preservadas.

Refactor registrou o motivo de reusar page e a exclusividade em load, corrigindo também a descrição da transição RW para RX já admitida por make_executable. Sem avisos nos quatro controles finais. Conferência por Context Mode do conteúdo a partir do primeiro bloco de teste de cada módulo, idêntico à base. SHA-256 de anonymous f2b77d8af5594b0e72fc08612a1b79fc9b6060c5bb3d7761c064e88562497398 e reservation 6418200baeea55b5246c8ad85961474c1620f653062a6d2b92c4e2d880b3e5d6. Nenhum teste legado executado. Verificações de integração, JIT real e W^X no kernel pertencem à validação central.
