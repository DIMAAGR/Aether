# AET-244 · custo e identidade das realocações

## Plano antes do código

Base `8c853e88`, [revisão de Darwin](revisao_perfil_darwin.md). Escopo restrito à instrumentação Rust opcional. Conforme o [contrato GlobalAlloc::realloc do Rust](https://doc.rust-lang.org/std/alloc/trait.GlobalAlloc.html#method.realloc), retorno nulo preserva posse e conteúdo. Após sucesso até o mesmo endereço pode representar uma nova alocação. Guardar o inteiro antes de chamar System. Nunca tocar no antigo ponteiro após sucesso.

1. **DAR1** verificar off, alloc, alloc_zeroed, dealloc, realloc, limiar e reentrada. Uma obtenção de pthread_self por operação ativa na thread corrente, sem consulta com perfil desativado. Manter verificação de encerramento após adquirir.
2. **DAR2** injetar nulo sem esgotar memória da máquina. Confrontar bytes do chamador, contadores, estado do ID e journal antes de liberar. Simular limite reduzido da tabela na cópia da prova.
3. **DAR3** forçar reuso do endereço antigo antes de retornar ao wrapper e `finish` durante o recálculo. Exigir zero lock mantido ao chamar System, identidade do ocupante novo preservada, decisão estável se a entrada antiga estava ausente e uma única saída final.

Estratégia. Copiar o registro antigo sob a guarda, sem criar vaga na tabela, executar System sem o spinlock e confirmar ambas as fases em uma seção crítica só em sucesso. Remover a entrada prévia se ainda identificada pelo ID copiado. Não inventar free por ID para bloco sem registro. Contadores globais continuam cobrindo o par lógico em sucesso, inclusive abaixo do limiar. A ordem escolhida lineariza a contabilização na volta da chamada. Uma reutilização já registrada pode produzir sobreposição transitória no pico. Se o perfil já fechou, o resumo preserva o estado anterior. Reverter apenas a unidade do alocador em caso de regressão, mantendo as provas.

### Escopo da abertura

`init` aceita caminho por ambiente. O coletor encontrado (`tools/profile/collect.py:794,821–830`) cria subdiretório via mkdtemp e usa arquivo novo, porém também existe uso manual da variável. O_TRUNC com O_NOFOLLOW só no último componente não confirma que o arquivo preexistente seja regular, tenha vínculo único ou permissões privadas. Verificar destino **antes** de truncar exige decisão sobre sobrescrita legítima, proteção do pai e tratamento de falha. Não alterar abertura, esquema, canal ou suporte de CLI nesta unidade.

## Implementação e decisões

[Alocador](../../../src/platforms/macos/alloc_profile.rs), linhas depois do Refactor. `Guard::acquire` 239 recebe o token obtido pelo chamador. Novo `active` 254 testa estado antes de obtê-lo e novamente após entrar. `drop` 265 libera o dono e a trava. PhantomData impede transferência da guarda entre threads. `init` 614 e `finish` 687 fornecem cada qual seu token diretamente para aquisição independentemente do estado ativo. `current_tid` 117 e seu retorno continuam iguais. Nenhum TLS adicional.

`tracked` 373 substitui remove_alloc. O índice e a cópia de AllocEntry ficam locais. A resolução ignora tamanhos abaixo de BT_MIN e não altera a tabela. `record_alloc` 421 e `record_free` 502 exigem a guarda do chamador. A última função compara índice dentro da capacidade, tabela inicializada, endereço numérico e ID antes de marcar a posição removida. O registro de liberação usa a cópia observada. Sem identificação prévia, o débito global em sucesso permanece, sem associar outro bloco por endereço. O modelo usa a unicidade de NEXT_ID já existente no processo. Não foi introduzida garantia de identidade após esgotar u64.

`alloc` 558, `alloc_zeroed` 569 e `dealloc` 580 chamam System preservando a ordem anterior. `realloc` 589 fotografa apenas metadados e solta a guarda antes de System. Sem sucesso o estado permanece intacto. Em sucesso, outra aquisição com o mesmo token confirma que a captura ainda está ativa antes de publicar o par. Os dois registros de sucesso continuam seguindo o formato anterior, inclusive quando o endereço permanece igual. Um registro de reuso que chega antes pode elevar transitoriamente o pico, pois o bloco antigo ainda está na contabilidade. Uma tabela saturada ainda pode recusar outro registro enquanto o resize está em curso. A alternativa de remover antes da chamada arriscava perder o lugar do bloco mesmo em falha. A alternativa de reter o spinlock durante System ampliava a seção crítica de forma imprevisível. Os dois riscos foram evitados. A queda do processo ou perda de E/S ainda pode deixar linha incompleta. Não se promete atomicidade de arquivo.

Mantidos `uptime_ns` 111, `bucket_index` 123, `write_raw` 140, métodos de Buf 162–228, `hash_ptr` 272, `hash_frames` 282, `intern_stack` 292, `insert_alloc` 336, `maybe_sample` 398, `atexit_finish` 608. Evidência nominal e pendências de destino na revisão. Os dois métodos de Watch permanecem intocados.

## Prova e reprodução

macOS 27.0, Python 3.11.6 e rustc 1.100.1, edição 2024, [piloto](../../../tests/reconstrucao/darwin_alloc.py). Em cada execução a partir da raiz substituir MÉTODO por exatamente uma entrada da tabela.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' sh "$(umask)" env CARGO_BUILD_JOBS=1 CARGO_NET_OFFLINE=true nice -n 12 python3 -B -m unittest tests.reconstrucao.darwin_alloc.DarwinAlloc.MÉTODO
```

Prefixo comum `run-20261228-`. Cada Red compilou e falhou em asserção Rust com saída 1 no unittest. Green e Refactor tiveram saída 0 e um teste OK por execução.

|ID|Método|Red|Green|Refactor|
|---|---|---|---|---|
|R244-DAR1|test_thread_token|223201.589MiOuH|223248.FTPd90tc|223321.Hh91X4fL|
|R244-DAR2|test_failed_realloc|223206.t6dWOu6e|223252.Zs7QhEsJ|223325.KFDxhkM8|
|R244-DAR3|test_reuse_and_finish|223208.323zAFvj|223257.vlFitVws|223326.1VZMqYur|

- DAR1 observou duas consultas no primeiro alloc ativo antes da mudança. Ao final, uma por operação ativa inclusive resize e reentrada, nenhuma na dupla alloc/dealloc desativada. Verifica zeroed abaixo do limiar, tamanho idêntico, quatro linhas com token e retorno a zero bytes vivos.
- DAR2 encontrou ID 6 no lugar de 1 após falha. Com quatro posições e cinco alocações, uma sem vaga, ambas as tentativas nulas preservaram os conteúdos, os IDs, o histórico, os totais e a única perda. Ao final quatro liberações com ID e nenhuma alocação viva.
- DAR3 encontrou publicação antes do sucesso. O dublê agora comprova a ordem de reutilização, a preservação do novo ocupante, a passagem de tamanho não rastreado para rastreado, o término entre captura e commit e a emissão final única. O encerramento no meio da chamada preservou o sobrevivente anterior de 32 bytes.

O piloto chama explicitamente os wrappers, sem instalar alocador global. Usa layouts reais, relógio e token controlados, escrita em memória, pilha de teste e tabela reduzida apenas na cópia. O reuso foi imposto de forma síncrona com bloco reservado no dublê. O teste de guarda consulta LOCK na fronteira de resize. Não é uma prova concorrente com escalonamento real. Não executa init, FFI de arquivo ou atexit do processo, nem o build integral ou benchmarks. O ganho verificado é a quantidade de consultas, sem conclusão sobre duração.
