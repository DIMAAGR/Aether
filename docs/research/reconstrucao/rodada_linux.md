# AET-241 · Rodada Linux 621–632

## Revisão individual

Frequência estimada pela estrutura das chamadas, sem amostragem de sessão. Nenhuma inferência de tempo de boot, RSS ou ganho por escalonamento.

|Linha|Método|Consumidor e decisão|
|---|---|---|
|621|device_path|grant_shared_memory na concessão do dispositivo. Remover no máximo um LF, validar antes de concatenar. A identidade de boot não exige versão 4.|
|622|pages|Usado na recepção, pin e view. Arredondamento verificado com sentinela zero em overflow. Compartilhar o resultado das duas sondagens gráficas.|
|623|settings_array|Chamado em view, settings_reader e received_settings. Formato comum ao dispositivo. Tamanho exato, versão 4 e variante 8 a b permanecem locais.|
|624|Region::new|Inicializar uma região sem descritores, sem memória até o primeiro mapeamento. Mutex por objeto.|
|625|Region::state|Aquisição do mutex em cada leitura e transição. Preservar tratamento de envenenamento existente, sem novo lock ou evento dentro da seção crítica.|
|626|is_bitmap|Consultar nome e ausência de layout gráfico sob a mesma guarda. A fonte confirmou a chamada indireta em binder/submission.rs, submit_parcel, não resolvida pelo grafo.|
|627|profile|Uma sondagem por tentativa de exportar estatísticas gráficas. Rejeitar sinal e prefixo zero antes do parse decimal, sem materializar uma segunda string ao segurar o mutex.|
|628|received_profile|receive_parcel valida PID local antes do arquivo gravável, mantendo tamanho e máscara originais.|
|629|settings_reader|Entregar cópia fixa do nome e referência ao leitor somente sob máscara de leitura e nome aceito.|
|630|received_settings|Validar o nome recebido antes de alocar o vetor e construir a visão com received.|
|631|font_map|Validar máscara e nome, clonar apenas a referência ao leitor existente.|
|632|received_graphics|receive_parcel valida tamanho e sonda gravador e leitor na ordem original. Publicar apenas após os dois aceites. Não transferir crédito em separado.|

## Indicadores

- Métodos · 12 posições da fila congelada examinadas, sem declarar 12 inéditas.
- Custo · `Q9SYu3DP` mediu uma alocação nova em profile com PID máximo, `pQnB0ITd` mediu zero. O cálculo de páginas da recepção gráfica passa de dois locais a um. Não há prova de ganho de tempo de parede.
- Duplicações · Uma regra de forma UUID em vez de duas. O teste `imvdDYV8` exigiu ainda uma regra comum do dígito minúsculo para digest e UUID.
- Core · `core/foundation/identity.rs` recebe a representação canônica, sem I/O, política do dispositivo ou classificação de permissões.
- QGK · Nenhuma nova decisão de ciclo de vida, transferência ou admissão.
- Consumidores · device_path e settings_array usam uuid_text. O validador delega cada campo a hex_text. A versão, a variante e os requisitos dos canais continuam com os donos. submit_parcel também usa settings_reader, profile e font_map conforme canal e sentido do envio.
- Instrumentação · O piloto conta alocações no reconhecimento do perfil em memória. Evitar relógio e escrita a cada leitura da região sob mutex. A contagem por sessão e o custo do trace em tráfego Binder continuam sem medição.
- Validação · Em `pQnB0ITd` passaram os cinco testes iniciais. O piloto de concessão preservou uma alocação para cada formato aceito e nenhuma para cada um dos cinco recusados. O teste de perfil usa arquivo privado de laboratório. A extração intermediária do predicado de dígito mudou o corpo congelado de hex_text em `BbdpIGkI`. A solução final mantém esse corpo intacto e reusa a regra nos cinco campos. O custo temporal da segmentação permanece sem medição.

O recibo final `7NazaCIu` registrou 29 aprovações em 30 casos. Apenas package_admission.test_data falhou. O valor observado `a433e37b` diverge do esperado `e1f6cfe3`. Os controles isolados com git archive confirmaram o mesmo resultado em `372f016a` (`X49RqxiR`) e `51d083ba` (`cwJuDfks`), anterior à alteração de ashmem. Em `38a23f56` ambas as verificações de pacote passaram (`wTkKYRDe`). As três cópias foram removidas depois de confirmar que continuavam idênticas aos arquivos Git. Mantidas as provas brutas e os hashes congelados. rustfmt aprovado em `PrYUgULB`.

Reprodução com python3 -B -m unittest nos módulos tests.reconstrucao.{boot_identity,linux_memory,identity_text,manifest_cost,container_digest,open_reservation,package_admission,admission_cost,json_reader}, expandidos individualmente. O coordenador integra a prova nativa, a verificação incremental e a atualização dos índices. Pendentes revisão independente, validação integrada e M00.

Investigação pelo Context Mode, grafo GitNexus e comparação de consumidores. A skill externa foi lida por trecho filtrado após recusa de caminho externo pelo Context Mode. Estado Git e estatística por daily. A fila segue na linha 633, graphics_credit.

## Plano · 30/12/2026

Fila original `wave2/linux.queue.tsv`, cabeçalho na linha 1, SHA-256 conferido no arquivo local. O trecho começa em `src/subsystems/linux/ashmem.rs`, de device_path a received_graphics. A revisão parte de `372f016a`, grafo `2f965ade`, com conferência de fonte. Não alterar fila nem creditar revisitas.

- Mover a forma canônica do UUID ASCII minúsculo de device_path e settings_array para core/foundation/identity. Manter no Linux a remoção de um LF no boot, os 4096 bytes e a versão e variante do nome de configurações. O sysctl aceita caixa mista, exige NUL e rejeita zero na conversão binária. Manter seu decodificador especializado.
- Remover a alocação de texto do PID durante profile sob mutex. Preservar a identidade decimal canônica, tamanho 584, máscara e vínculo com a memória. Reutilizar o arredondamento de páginas em received_graphics sem dispensar nenhuma das duas validações de descritor.
- Validar com pilotos de grant, UUID e perfil em tests/reconstrucao/boot_identity.py e controles linux_memory. Exigir zero alocações no reconhecimento do perfil em memória, rejeição de sinais, zero, prefixo zero, excesso, caixa e separadores inválidos. Encaminhar o teste nativo de ashmem ao coordenador. Reverter consumidores e validador juntos em caso de divergência. Sem nova opção ou alteração de contrato Android.
