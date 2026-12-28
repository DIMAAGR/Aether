# AET-243 · T20 · Controles de memória convidada

Base f6abb593 com alterações herdadas preservadas, macOS arm64 27.0, rustc e Cargo 1.100.1. Perfil lib debug com keystore. Em 28/12/2026, para cada linha e passagem, substituir NOME pelo método exato. Os IDs levam o prefixo local `run-20261228-`.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask 022; exec cargo test --locked --lib --features keystore -- subsystems::linux::memory::access::reconstrucao_t20::NOME --exact --nocapture'
```

| Método | Red · saída 101 | Green · saída 0 | Refactor · saída 0 |
|---|---|---|---|
| read_is_integral | 162251.hlFkJEje · 65 s | 162418.1ex1hfQs · 40,29 s | 162508.nZamTShf · 120 s |
| control_page_boundary | 162717.ZfolZ2en · 39,73 s | 162800.DBwMjOQD · 69 s | 162922.5RmP0xwx · 36,89 s |

Tempos do perfil Cargo incluem fila de compilação. Cada passo seleciona só um teste novo. O log conserva avisos de compilação. A regressão do legado, a enumeração por perfil e a integração ficam para a validação do lote.

- `read_is_integral` injeta Pending na validação de quatro bytes que cruzam uma página. O acesso real retorna Ok(false) quando a segunda página não pertence ao convidado. A injeção cobre separadamente a propagação de erro do host. Durante a cópia, outra thread tenta adquirir a guarda, sem sucesso. Simular uma leitura curta com o padrão anterior de ashmem e network_config produziu [1, 1, 165, 165] em vez de [165, 165, 165, 165]. O destino agora só recebe dados após cópia integral. A repetição completa publica [1, 1, 2, 2]. O teste controla exclusão durante a cópia e liberação ao sair, sem inferir estabilidade sob carga.
- `control_page_boundary` usa arquivo temporário anônimo e mapeamento compartilhado Mach de duas páginas de 16 KiB. O Red com escrita ainda indisponível devolveu Ok(false) em vez de Ok(true) depois da admissão da segunda página. A passagem verde e a repetição confirmam leitura vazia em endereço permitido, overflow negado, ausência de escrita com página final excluída, leitura exata até a borda, quatro bytes escritos e lidos após admissão e destino inalterado ao truncar o arquivo. O Drop retira o intervalo de SPACE e libera o mapa. A refatoração alinhou o tipo de backing registrado ao compartilhamento real. Os corpos dos dois casos duraram de 0,00 a 0,01 s segundo libtest.

## Integração e limites

`memory/mod.rs` reexporta a API restrita a Linux. `memory/access.rs` concentra read_control, read_with e write_control. `ashmem.rs` importa read e write, `network_config.rs` importa load e mantém store para converter a recusa em -EFAULT. Cada operação valida sob a mesma guarda da cópia. O retorno Err(Pending) atravessa os dois consumidores. O custo adicional por leitura completa é o temporário local de até 256 bytes e a transferência do trecho efetivo para o destino. Esse limite cobre bpf_attr e os blocos de nome de ashmem. Nenhum heap novo. Não se aplicou o limite a leituras parciais, nem se alteraram W^X, interfaces CLI ou Settings.

O controle prova a preservação do destino de **leitura**. Na escrita, o intervalo inteiro é validado antes de entrar em Mach. Falha posterior do host não tem garantia de rollback. A tradução de errno foi conferida no código e continua dependente de exercício integrado por syscall. Reverter conjuntamente as importações, o adaptador e a fachada se houver regressão, sem remover a guarda nem enfraquecer os controles novos. Consultas indexadas e ctx_execute orientaram limites e consumidores. Uma consulta recusou HEAD desatualizado e foi repetida após a sincronização coordenada. RTK resumiu Git. O evidence-run preservou os resultados dos seis processos sem filtragem.
