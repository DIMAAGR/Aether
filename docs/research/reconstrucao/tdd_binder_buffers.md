# AET-243 · Receptor e dispositivo Binder

Em 6ffb8fe2 a autoridade sobre as entregas fica com a descrição aberta do processo. Linhas 64–220 de src/subsystems/android/binder/mod.rs calculam a capacidade por PAGE_SIZE constante e separam páginas, reservas e entregas. Linhas 233–361 mantêm loopers, contexto, fila por TID e mapeamento. A UAPI de Linux é consumidora. No novo src/subsystems/linux/binder/mod.rs:450–474, receive_parcel obtém SPACE e a descrição aberta, verifica full por soma de extensões, chama reserve e confere o backing antes de liberar as travas e entrar no domínio. reserved_address é conferido outra vez na publicação porque o mapa pode mudar durante a espera. Preservar essa segunda observação.

Proposta. Isolar buffers e device, conservar constantes de protocolo, tipos públicos e testes no pai. A ABI de página é importada pelo dono do mapa. Evitar buscar cada índice nas duas árvores e somar páginas antes de uma reserva bem-sucedida. Gerar a disponibilidade de slots no mesmo percurso das páginas sem estado persistente. Consultar full apenas quando a reserva falhar. O limite de 32 não é o número de páginas. A capacidade nominal resulta de 1 MiB menos duas páginas de 16 KiB. O mapa físico ainda é conferido por Linux. Manter uma saída EBUSY para lotação publicada e espera para ocupação transitória.

R243-BUF1. Contar visitas e buscas pontuais no trecho de decisão de receive_parcel com 16 publicações e oito reservas. Exigir uma visita por entrada e nenhuma procura de chave repetida para achar slot. BUF2. Provar erro permanente, espera transitória, reutilização e desvinculação de slot e página numa arena real privada. BUF3. Separação de módulos com bloco inline congelado e dono único do tamanho. Conferir também R243-ABI e BA2–4. Reverter apenas o par de módulos e o local da decisão de lotação se o contrato mudar. Não tocar no protocolo de limpeza ou em saídas do host.
## Provas de 29/12/2026

macOS arm64, rustc 1.100.1 e Python 3.11. `evidence-run nice -n 15 python3 -B -m unittest tests.reconstrucao.binder_buffers.BinderBuffers.test_visits` e cada outro seletor em processo separado. Arquivo temporário real e escrita em posição, sem Binder em execução. A montagem intercepta iterações e buscas contains_key das árvores e extrai a decisão de Linux entre a obtenção do receptor e a verificação de backing. Recibos locais run-20261229-.

| Caso | Antes | Green | Último Refactor |
|---|---|---|---|
| BUF1 | 031833.PNnHcSkx vermelho, 40 visitas e 34 buscas | 031916.tJJFRSKr | 032009.ssuqmlJG |
| BUF2 | 031833.H63AWYCy verde | 031918.LUVLRKGF | 032010.izvsB9a1 |
| BUF3 | 031834.HPN96Ci1 vermelho, sem filhos | 031919.YoJd7CAX | 032010.xttcOO3E |

A consulta de sucesso percorreu 24 entradas e fez zero buscas contains_key. O mapa de 32 bits é transitório e a largura é conferida em compilação. A publicação precisa só das páginas. O callback vazio evita calcular uma máscara que não seria usada. A soma de full permanece no caminho sem vaga para diferenciar a espera de EBUSY. A fixture cobre esgotamento com quatro páginas e também 32 slots, mesmo com páginas livres. Os cinco usos anteriores de PAGE_SIZE no Binder e um no LMKD eram referências a uma constante. Não foram medidos como seis chamadas. A melhoria demonstrada é no percurso em tempo de execução.

BA2 em 031942.zP4B1Xl5 revelou falta de import de io na montagem antiga. Após corrigir só o namespace do dublê, BA2–4 passaram em 032006.EXOlTQhp, 032008.qsCNyFSC e 032009.bhoSIX9s. R243-ABI em 032246.qC6WbIEr exige o consumo em binder/buffers e lmkd/pressure, além de recusar referências à camada Linux nas duas fachadas e nos demais módulos extraídos. A inspeção de blocos congelados é independente da execução. Não executar bateria nesta fase.
