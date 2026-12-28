# AET-243 · Dependência de ABI e trabalho efetivo

Base f6abb593 → 859660e8 com alterações locais preservadas. macOS 27.0 ARM64 26A428, Rust e Cargo 1.100.1, 28/12/2026. Registros em run-20261228 seguido do sufixo indicado, sob evidence-run com umask restaurada. [Testes novos](../../../tests/reconstrucao/cases.tsv) e [arquitetura](../../../tools/architecture/main.rs). [Memória T20](tdd_memoria.md) e [rede](tdd_rede.md).

## O que conta como trabalho

As seis referências originais do Binder e LMKD a PAGE_SIZE são usos de uma constante. A troca por guest_abi não retira nenhuma consulta ao host. A arena reserva até 1 MiB menos duas páginas, portanto 62 páginas de 16 KiB. O LMKD converte os bytes de memória em páginas para aplicar limites do Android. São contratos distintos com a mesma unidade. O outro conjunto de seis referências levava netd a Linux para obter os códigos de erro positivos, a codificação do endereço e a disponibilidade da família direta.

O teste R243-ABI encontrou as seis referências em produção em 162251.GnBNQixm e passou em 162335.zZubo8go. R243-NET encontrou as outras seis em 162309.GtYvxn1z e passou em 162929.wgPC7A4U. Os dois falharam com 101 antes da migração. Após separar os cinco consumidores e exigir cobertura por arquivo, passaram individualmente em 163328.i5Fab61t e 163328.a1FrqbkR. Comando `python3 -B tools/architecture/focused.py ID`. Preservados o caminho público da constante e o reexport de disponibilidade usado no Linux e no legado. Removidos dois aliases restritos à crate sem consumidor. Não é uma conclusão sobre todos os perfis.

## Redução verificável

* **Binder**. Em [receive_parcel](../../../src/subsystems/linux/binder.rs), a reserva e a publicação ocorrem em seções críticas diferentes. Entre elas a espera admite troca de mapeamento. Dentro da publicação, `binder_receiver_at` percorre os intervalos do espaço para conferir página inteira, tipo, identidade do backing e offset. `Receiver::publish` procura uma extensão livre que pode incluir a mesma página. A [validação local](../../../src/subsystems/linux/binder/delivery.rs) reaproveita o resultado de uma única página apenas enquanto a mesma guarda de SPACE e o mesmo receptor estão vivos. Na entrega sintética de uma página, três consultas viraram duas. Rejeitar vizinha ausente, reserva inexistente e mapeamento revogado. Nenhuma informação persiste na próxima mensagem. Nem toda busca de extensão toca a página reservada, portanto a redução é de zero ou uma varredura por publicação.
* **LMKD**. Em [Service::run](../../../src/subsystems/android/lmkd/mod.rs), um prazo já consumido não passa à próxima decisão. Se há intervalo de estabilização ou agendamento anterior, [deadline::next](../../../src/subsystems/android/lmkd/deadline.rs) só consulta pressão quando uma das respostas puder antecipar o prazo. `Registry::footprint` lê o uso dos processos e `level` pode consultar o sistema. Em uma rodada dispensável sai uma consulta agregada, com até N leituras de uso para N registros elegíveis. A prova conta invocações do amostrador, sem atribuir a cada uma um número fixo de syscalls. Nenhuma mudança em `relieve`, revalidação de identidade, seleção, autorização ou encerramento. Mantida a origem temporal após a medição quando ela for necessária.

| Prova | Red, falha esperada observada | Green isolado | Refactor no produto |
|---|---|---|---|
| R243-BINDER | 163128.vswhbUen, três consultas em vez de duas | 163136.hdEROiwt | 163152.pPjr3Zus |
| R243-LMKD | 163237.jMurCRK5, uma consulta em vez de zero | 163247.U98elLOs | 163259.YUSdeaja |

Para Red e Green, `rustc --edition 2024 --test ARQUIVO -o BIN` nos dois módulos folha acima e `BIN --exact MODULO::NOME --nocapture` com os dois últimos componentes do nome registrado. Para Refactor usar o executor por ID em lib com keystore. Em cada Red um caso próprio falhou com 101. Cada Green e Refactor executou um e passou. No LMKD são duas condições de pressão com sete combinações de prazos e registro, incluindo vazio, empate, prazo anterior e 1 ms além do limite. Permanecem 11 avisos de compilação nos focais finais. Não foram medidos tempo de partida, CPU ou throughput.

Os novos módulos de entrega e prazo isolam os predicados que controlam o custo. A extração antecipou somente essa parte da entrega Binder de 249, sem alterar o contrato do protocolo. Reversão conjunta do chamador e predicado em caso de divergência de identidade, prazo, byte ou erro. Nenhuma opção nova na CLI ou Settings.
