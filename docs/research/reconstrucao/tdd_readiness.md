# AET-241 · Espera por prontidão

Plano em 96be9ceb antes dos pilotos. Complemento da [revisão de Watch](revisao_perfil_darwin.md). Em src/core/app/activity/readiness.rs, wait 9 decide Contains ou Suffix. resolved 37 exige correspondência exata e prazo de 12 s. installer.rs:43 espera a linha assinada e confirma o filho vivo. unlock em 84–91 reposiciona no fim antes de enviar U e consultar a resolução. Não reposicionar o arquivo no último LF consumido nem transportar o restante de um comando a outro. managed.rs:319 exige três marcos ordenados dentro de observe, só renova prazo após transição e testa o canal de controle mesmo depois do último marco.

wait_for 48 confere PID, marcador e arquivo regular. Prepara a tabela de 256 deslocamentos de trace_match::Marker::new até para Exact e Suffix. found usa janelas até três bytes e depois salta por Horspool. Para Contains o comprimento do registro já descarta linhas curtas. Medir inicializações reais. Conservar busca em bytes opacos, sobreposição e falha de main depois da tentativa de casar o marcador.

observe 75 lê blocos de 65.536 bytes e copia todos os fragmentos em Vec, mesmo se nenhuma linha atravessa o bloco. Emprestar a fatia só durante receive para linhas completas sem prefixo. Linha parcial fica no acumulador até o LF e o limite continua em 1 MiB sem LF. Preservar linhas vazias, erro do callback, posição do arquivo, verificação de tamanho após acordar, fila tardia em EOF e releitura depois de registrar ou detectar saída. Não prometer detectar truncamento e reposição do mesmo tamanho entre duas leituras.

request 134 distingue atributo de arquivo ou pasta de espera com FD regular somente leitura. Revalidar a regularidade em wait_for custa outro metadata para W. Manter a distinção neste corte. O transporte rejeita um descritor inválido antes de consumir os bytes do marcador e fecha o fluxo, enquanto a API de espera devolve falha textual após receber o marcador. Evitar parâmetros de confiança que dispensem verificações em chamadas diretas. serve 180 mantém uma requisição por vez, prazo de leitura de 5 s e resposta de comprimento u16. Os monitores em activity.rs:768 e binder_policy.rs:166 pertencem ao supervisor. Não criar fila para comparar arquivo já disponível. fd_events::new_queue sela o descritor antes de expô-lo. Watch::new registra arquivo, PID e eventual cancelamento de uma vez. producer_exited trata EINTR mantendo o prazo absoluto, erro de filtro, controle e invalidação no lote. Não alterar essa ordem.

## Pilotos isolados

- R241-RDY1 mede construções para exato, sufixo, ocorrência contendo bytes opacos e ausência de linha elegível. Conferir PID, LF, arquivo inválido e main.
- R241-RDY2 mede bytes passados a extend_from_slice, incluindo linhas vazias, marcador partido, sequência de marcos, excesso de comprimento e controle do prazo. Zero para o bloco só de linhas completas, uma linha copiada no caso partido.
- R241-RDY3 usa a fila real do Darwin em processo privado. Registro anterior a escrita e saída, controle legível, prazo, saída com última linha sem LF, posição e descritores antes e depois. Não iniciar Android nem executar casos congelados. Alterações locais reversíveis em wait_for e observe. Nenhuma nova configuração ou alteração de ABI.

## Execução em 28/12

Prefixo run-20261228-. Piloto separado com dependência libc fixada pelo lock do projeto, processo privado e o preparo nativo já usado nos testes do observador de Studio. Inclui as funções reais de criação da fila, Watch do Darwin, busca e observação de linhas. Nenhuma janela, emulador ou lançamento de aplicativo. Os contadores do piloto observam chamadas de preparação da tabela e bytes enviados a extend_from_slice. Não há instrumentação de cada byte no runtime. A própria sonda modificaria a espera, o consumo de memória e o prazo. A transição de estágio do supervisor continua sendo o ponto de registro.

| Caso | Red ou controle | Green | Refactor |
| --- | --- | --- | --- |
| RDY1 | 223604.DgrLSuO2 | 223636.BxtKjSJg | 223659.RIym6cL1 |
| RDY2 | 223623.epYcmKhV | 223640.xEfUSL0H | 223703.eJb9o0ei |
| RDY3 | 223611.NQw2QohK | 223642.dnHm8D11 | 223704.nsyigcmB |

Em RDY2 223609.9UI1U7Zq falhou o tipo dos arrays no próprio piloto. Coerção explícita para slice antes de obter o Red. Em RDY1, [1,1,1,1] passou a [0,0,1,0] para exato, sufixo, busca e prazo vencido. Uma instância sob demanda por espera elegível. Em RDY2 o bloco de linhas prontas passou de oito bytes acumulados a zero. Com 32.767 linhas de um byte, ready partido e end, 32.775 para cinco bytes. O refactor reúne a chamada do consumidor em uma única saída comum. A linha no limite e a recusa após um byte extra foram verificadas. Não se mediu duração.

RDY3 é controle de preservação. Exercita NOTE_WRITE e NOTE_EXIT com filho privado e canal de cancelamento. Recebeu a escrita sem saída, expirou prazo já vencido, recusou o controle legível, recebeu a saída após fechar a entrada do filho e recusou os quatro bytes finais sem LF. A posição foi quatro. O conjunto inicial de descritores na faixa de 0 a 127 foi recuperado. Não se forçou sinal concorrente, PID reciclado, truncamento simultâneo ou encerramento de uma sessão Android.

### Verificações compartilhadas deste corte

Checks offline locked -j1 em 96be9ceb com as mudanças do lote, macOS arm64. CLI com keystore,telemetry,rust-window,alloc-profile 223946.lTtqbeD4, sem defaults 224015.MCTDsmIR, ambos concluídos com avisos. Studio 224018.KLFxNW5J concluído. Após a mudança de Bundle e apresentação dos serviços, WIRE4 224034.h4tiolwE, WIRE5 224037.U2iAJSfz, OR5 224037.RNbi1NQb e END6 224039.MFEphR54 passaram individualmente. Os checks não exercitam a interface, o alocador instalado ou o boot. Os efeitos medidos nos pilotos são locais.

- [Cache](tdd_package_cache.md) conserva os dois lados da publicação e a conferência dos ancestrais. Contar aberturas e cópias no piloto evita um ponto de log por componente de caminho no runtime.
- [Bundle](tdd_bundle.md) e [escolha](revisao_escolha_conta.md) compartilham uma validação do corpo. As entradas podem conter dados privados. Contadores de bytes e ocorrências em dados próprios substituem a emissão por chave. Não materializar nomes para o perfil.
- [Serviços](tdd_titular.md) mede as visitas fora da janela. A apresentação não deve alimentar o diário que observa.
- [Alocações](tdd_darwin_alloc.md) e [VM](tdd_session_usage.md) ficam no domínio da medição. Evitar gerar spans durante registro de alocações e a cada região, por reentrada e distorção da própria contagem. O valor máximo de memória pode incluir os dois ocupantes de um endereço reaproveitado durante a realocação. A resolução do custo físico por operação continua pendente.
