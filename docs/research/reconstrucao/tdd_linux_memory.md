# LM1–3 • fronteiras de memória convidada

Plano prévio no recorte de 9d74936e. Os dois arquivos de produto coincidem integralmente com a revisão publicada. Os seletores em `tests.reconstrucao.linux_memory.LinuxMemory` rodam isoladamente via selecao.pilot, sem Cargo. O piloto extrai funções reais, usa buffer sintético e descritores locais, sem mapear memória, mudar permissões ou executar código convidado.

- R241-LM1 `test_set_name`. Medir alocações do ioctl real com System. Exercitar nome vazio, binário, tamanho máximo sem NUL, NUL no fim da página e fronteira de duas páginas, falha parcial, overflow, Pending e região já fixada. Preservar tamanho e ordem de cada leitura, sem tocar a página seguinte após NUL. Meta de uma alocação para a cópia persistente não vazia e zero de staging.
- R241-LM2 `test_get_name`. Conferir comprimento exato, terminador único, padrão dev/ashmem, 255 bytes de dados, destino curto, indisponível e Pending, descritor ou tipo incorreto. Exigir zero alocações transitórias. FILES e o mutex da região devem estar soltos nas leituras e na escrita em nome do convidado. A cópia de controle existente e suas validações por página permanecem.
- R241-LM3 `test_receiver_lookup`. Comparar com varredura de referência sobre intervalos sintéticos ordenados, positivos e negativos de identidade Arc, tipo, origem, soma e offset, fim exato, último byte, lacuna, mudança de fragmento, endereços altos. Contar chamadas de predicado com uma coleção observada. Em 4096 entradas exigir busca logarítmica, sem perder a validação do último byte da página em uma única faixa. Manter ambas as verificações no fluxo Binder, sem cache.

Reversão independente dos blocos SET, GET e do uso de mapping_at. Sem mudanças em T20, ABI ou Settings. Não extrapolar alocação da fixture para latência, cobertura de kernel, entrega real Binder ou resultado diferencial Android.

## Evidência de 29/12/2026

macOS 27.0 arm64, Python 3.11.6 e rustc 1.100.1. SELETOR é o método qualificado em LinuxMemory. Uma compilação isolada por vez.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' sh "$(umask)" env CARGO_BUILD_JOBS=1 CARGO_NET_OFFLINE=true nice -n 15 python3 -B -m unittest "$SELETOR"
```

| Caso | Red, saída 1 | Green, saída 0 | Refactor, saída 0 |
|---|---|---|---|
| LM1 | run-20261229-004915.9gaEZZSF | run-20261229-004946.1OCdJTS4 | run-20261229-005004.FcFUN7v5 |
| LM2 | run-20261229-004917.HSO0AR8G | run-20261229-004947.d6LmWfon | run-20261229-005007.0ftaLcwA |
| LM3 | run-20261229-004918.P46ffCUN | run-20261229-004938.NoUQbzSD | run-20261229-005008.sdggQ2bC |

Em LM1 a primeira tentativa após a mudança (run-20261229-004936.eZjYuC8M, saída 1) contou duas alocações na chamada inicial de nome vazio e uma no nome cheio. Em LM2 (run-20261229-004938.yUvxgiCf, saída 1), uma na chamada inicial e zero nas seguintes. O dublê de descritores e a região são mutexes estáticos. Inicializar ambos com lock e drop antes de zerar o contador eliminou esse custo do primeiro uso em Darwin. Mantidas as exigências de zero para vazio e GET, uma para SET não vazio no limite. Os Reds com nomes já aquecidos tinham cinco alocações para SET de 255 bytes cruzando página e duas para GET de nomes não vazios. Não comparar o primeiro acesso frio com os resultados aquecidos como se medissem a mesma coisa.

No Green, read_name usa espaço local de 255 bytes por operação e GET usa 256 com terminador. As contagens de leitura e escrita, limites e ordem de erros permanecem. LM3 antes visitava 4096 candidatos na última faixa. Agora o limite testado é 16 consultas nessa mesma coleção. O Refactor registrou os invariantes de posse e acrescentou 2048 confrontos determinísticos com busca linear além dos controles específicos de overflow, Arc diferente sobre arquivo duplicado, começo, fim, lacunas e fragmentos adjacentes.

Os SHA-256 das seções desde cfg(test) coincidiram na revisão inicial e após o corte. ashmem.rs manteve bf79ca5718a818dc4db66c2a429e77ba19d86a054b7c8e5dc08506c3fe4e483f e memory/mod.rs manteve a0d464e0fe9f00fedeb857a2fa2e60b89cb4ec260de7960556ae38641a7c8522. Uso de daily para resumo de revisão e Context Mode para consultas e conferência das evidências. Sem bateria ou integração nativa.
