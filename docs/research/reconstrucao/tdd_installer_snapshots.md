# AET-249 · Trabalho descartado no instalador

Base e índice 6a5059db, cópia local com mudanças prévias em metadados. [Revisão de escopo e hipóteses](revisao_installer_snapshots.md). Aplicar as mesmas intervenções somente em duas cópias privadas depois de Red. Nunca substituir o arquivo local pela versão publicada. Reverter cada intervenção pelo método correspondente caso haja mudança de validação, falha, ordem ou payload.

| ID | Seletor em tests.reconstrucao.installer_snapshots.InstallerSnapshots | Controle |
|---|---|---|
| R249-INS1 | test_slice | Lista vazia, alheia, mista, até 32 sessões, prefixo da resposta, ordem e contador LE sem vetor temporário |
| R249-INS2 | test_status | Extras de status com mensagem, pacote, pré-aprovação, Unicode, ausência, alinhamento e recusa de corpo grande sem Writer adicional |
| R249-INS3 | test_delivery | Sessão desconhecida, sem receptor, sem pacote, com pacote emprestado, falha ao formar o Intent. Mesma entrega sem copiar o nome |
| R249-INS4 | test_question | Sem receptor preservar diagnóstico sem montar a pergunta. Com receptor conservar construção, extras, identificador e envio |
| R249-INS5 | test_staging | Entropia sintética de 12 bytes, grafia minúscula com zeros, recusa de entropia e criação, modo 0700, sem alocação por octeto |

Contar alocações novas sem crescimento de Vec, campos enviados e passagens. Rustc avulso em diretório privado. Nenhuma escrita por sessão real, nenhum APK, serviço, dispositivo ou programa convidado. Pilotos novos e isolados, sem testes congelados.

## Resultados nas cópias privadas

macOS 27.0 Apple Silicon, Python 3.11.6, rustc 1.100.1 edição 2024. Em cada diretório privado espelhar a hierarquia de package_installer.rs, binder/wire.rs e binder/bundle.rs do snapshot com tests/reconstrucao/{selecao,allocations,installer_snapshots}.py. A reprodução de cada seletor segue o comando abaixo com SNAPSHOT definido como a raiz da cópia em avaliação. O primeiro argumento do transformador privado é a origem, o segundo é um destino inexistente. Aplicar apenas às cópias. Green usa a primeira solução e Refactor simplifica o laço de seleção e explicita os motivos da posse. A tabela documenta o preenchimento local anterior à eventual adoção de uma primitiva compartilhada de Writer.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -ec 'umask 022; cd "$SNAPSHOT"; exec nice -n 15 python3 -B -m unittest -v tests.reconstrucao.installer_snapshots.InstallerSnapshots.test_slice'
```

Logs sob `~/.local/share/aether-context-tools/logs/run-20261229-` seguidos dos IDs. Cada Red comportamental saiu com 1, cada Green e Refactor com 0, exatamente um teste por execução.

| Caso | Git Red | Git Green | Git Refactor | Local Red | Local Green | Local Refactor |
|---|---|---|---|---|---|---|
| INS1 | 020122.F5K1IPJm | 020208.khmireEd | 020218.9WhVbkFP | 020132.D2gNuM5w | 020212.sodHO8Aq | 020221.Y6iP1NfP |
| INS2 | 020123.5NJtdGlC | 020210.VxjCngwe | 020219.iq1szUZA | 020133.BoZGNUJP | 020213.XGfr2uCG | 020222.k4uVCFVk |
| INS3 | 020123.kVdVbkei | 020210.91XKYlf8 | 020219.IpGrQ7cq | 020133.b91nEqKV | 020213.bVjF7PhT | 020222.hfJ0BA6F |
| INS4 | 020131.RKEuzt7M | 020211.yBOtmScE | 020220.siQJxgpf | 020134.v7uiiLlc | 020214.9tdTfgas | 020223.gjSV7xLP |
| INS5 | 020124.cEnCEjBE | 020211.gtJd2I08 | 020221.GBJXpCnS | 020134.JsKOeGbC | 020214.MpGOosLV | 020223.kZYOp8qN |

- INS1. Três alocações temporárias nas cinco listas caíram para zero com uma passagem por lista e todos os bytes iguais. O prefixo da resposta já inicia o vetor de destino.
- INS2. Dezesseis alocações adicionais nas 16 combinações caíram para zero. Reader, Writer, envelope, validação e from_body_with_objects usam os trechos reais. O destino simula limite de 1.024 bytes e rejeita os corpos grandes. Nenhum objeto Binder.
- INS3. Duas cópias alocadas do pacote caíram para zero. Entrega e ausência permaneceram distintas, inclusive com preenchimento recusado.
- INS4. Quatro montagens de Bundle caíram para uma, com a mesma quantidade de chamadas observáveis a send_status. Em 020124.VJmRblv5 o dublê inicial aceitava apenas ID 31 embora o caso sem sessão também passe ID 32 pelo código anterior. Corrigida exclusivamente a fixture para verificar que o ID do corpo é o da chamada nos dois cenários. O Red registrado na tabela reproduz o custo depois da correção.
- INS5. A criação simulada tinha 14 alocações novas. A solução ficou no orçamento de até três. Preservados todos os octetos no nome, modo, nó e recusa de entropia ou colisão sem repetição automática. O diretório do cenário é um dublê.

SHA-256 do arquivo transformado no Refactor de Git `debdf1e893263dcfc8382406ca75d9fc67b9ec7045f9ff5b70a22ada725d138d` e local `67e19f4c6363d0410f05689cfc4f999f47e16da8949023941b92db19f1a153f4`. A sequência de linhas acrescentadas e removidas entre as duas versões permaneceu idêntica após a transformação. O bloco desde #[cfg(test)] permaneceu byte a byte idêntico em cada versão. Essas são provas dos extratos nas cópias, sem inferência de compilação do produto inteiro ou instalação confirmada.
## Integração

O coordenador aplicou os cinco recortes comuns e concentrou a contagem e o enquadramento não paginado no [Writer compartilhado](tdd_installed_lists.md). Testes INS1–5 repetidos na árvore ativa com saída 0 em 020346.9b3ojobi, 020346.ailOy9Qj, 020347.bvwTvrZA, 020347.NCw3T9K1 e 020348.Y1RNsuI5. As diferenças entre as duas versões foram comparadas por conteúdo antes e depois do recorte, preservando o trabalho local. Os hashes da etapa privada antecedem a extração de inline_list.
