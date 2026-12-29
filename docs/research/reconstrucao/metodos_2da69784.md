# AET-241 · Contratos públicos, sessão, janelas e pacotes sobre 2da69784

29/12/2026, macOS 27.0 ARM64, Python 3.11.6 e rustc 1.100.1. Recibos sob run-20261229-. O cadastro contém 1.104 IDs e 1.104 identidades de alvo, nome e conjunto de features. A validação integral continua reservada à fase correspondente.

## Decisões consolidadas

* [Controle do alvo manual](tdd_target_catalog.md). A opção explícita preserva a separação da suíte convencional. O catálogo compilado coincidiu com as doze entradas de integração e nenhum ignorado. Controles públicos executados individualmente, sem dados pessoais ou boot. Nenhum caso de referência ou benchmark disparado. Os dois destinos restantes da lista de adições são bench.rs e differential.rs.
* [Composição](tdd_session_transfer.md). Separar preparação, autorização e coleta preserva a ordem entre soltar os extremos do pai e aguardar uma resposta. Na amostra de 200 atrasos o Counter passou de 203 alocações novas a uma. Três pares fixos dispensaram alocação do contêiner na montagem inerte. Não extrapolar para o custo dos sockets ou para o tempo total da sessão.
* [Package](tdd_package_admission.md). A validação da identidade permanece no produtor e o cache recuperável conserva os controles de mudança de arquivo. O movimento de cinco origens não tocou o container local. Dez pilotos e 27 controles afetados passaram.
* [Display](tdd_display_windows.md). A resposta recebida usa até 32 bytes em vez de um buffer geral de 2.472. O dublê diferencia comprimento do pacote e bytes copiados e recusa truncamento. O caminho sem diálogo evitou as duas cópias de strings no ponto de decisão. O controle com diálogo ficou em três alocações. Não medimos transporte real nem quadros. O Red de caminhos de captura justificou manter a fachada de scene_wire na profundidade original. A matriz física conserva os cinco destinos de implementação e a fachada antiga com o bloco congelado.
* Nenhuma capacidade configurável nova. Settings e CLI consomem o mesmo contrato de preferências. A classificação por método não certifica que todos os objetivos de execução já foram alcançados.

## Evidência

A primeira compilação integrada identificou dez caminhos relativos de captura inválidos em 043023.g9X0GeTk. Após DW8 e a correção de endereço, 043220.iI5oPhdD passou. Catálogos de keystore, em 043315.wXbkP2Zh, coincidem com o [lote anterior](metodos_08e473cb.md). Apenas listagem. A verificação `CARGO_INCREMENTAL=0 cargo check --offline --locked -j1 --lib --tests --features counter-audit,telemetry,rust-window,alloc-profile` passou em 043551.DDxg0Vk6 e, após a invariante de tamanho, em 043742.AA3YN8ZJ. Persistem avisos, entre eles a reexportação de assinatura mencionada na rodada anterior. A compilação não executa as provas.

Controles finais de src em 043802.phr6sfUc e 043859.qcM9LGll com onze variantes locais, macros 043815.c5cgO9ZW e legado 043829.E86lMDDY. Em cópia do índice, 043840.Vg9I7pMc e 043859.Lsatu8jM, 6.819 métodos com 1.229 alterações acumuladas, 76.249 pontos de chamada e 4.644 grupos de repetição. Nessa onda, 372 métodos com origem anterior e sete auxiliares novos de sessão. Com Admin, Studio e Settings são 7.760 decisões e 1.434 alteradas. Migração em 043234.POUyHDMg saiu 1 com 68 de 130 redistribuições presentes, oito parciais, 54 ausentes e duas adições ainda em aberto. Nenhum caminho órfão. Todas as 3.642 origens permanecem contabilizadas.

A limpeza de dois builds de teste substituíveis passou em 043422.w4yFiRRd após conferir a presença do metadado local .DS_Store que interrompeu 043412.IBbK6cVu. O binário de catálogo atual foi mantido. Os dois deltas somaram 971.456.512 bytes de espaço disponível, sem atribuir variações posteriores a esta ação.

Próximas unidades independentes no [plano de display](display_fila_2da6.md). A mudança de angle e presenter terá de acompanhar o inventário do Binder e a identidade de suas declarações.
Em paralelo, [Host](host_fila_2da6.md) e [Binder](binder_fila_2da6.md). Reservar a montagem de host_service quando a rodada de Display correspondente estiver estável. Avaliar o compartilhamento do snapshot em volume sem alterar o comportamento do cursor de diretório.
