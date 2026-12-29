# AET-249 · Temporários UTF-16 do Binder

Plano anterior ao Red, com base na [revisão do codec](revisao_binder_wire.md). Produto restrito a `src/subsystems/android/binder/wire.rs`. Os três pilotos novos de `tests/reconstrucao/wire_text.py` usam o módulo por caminho, fora de cfg(test), com a constante FD do pai como única dependência local. Nenhuma mudança no protocolo de transporte, nas regras de identidade, em String8, nos objetos ou em Settings.

## Provas individuais

Executar um seletor por vez sob evidence-run com a máscara original, após liberação da janela. Substituir MÉTODO por um único nome da tabela.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' sh "$(umask)" python3 -B -m unittest tests.reconstrucao.wire_text.WireText.MÉTODO
```

| ID proposto | Método | Red esperado | Critério |
|---|---|---|---|
| R249-WIRE1 | test_writer | Vec de unidades mesmo com espaço no destino | Zero alloc e realloc em string com destino reservado. Com e sem reserva, mesmos bytes do token e do texto, sentinela e posição do handle. |
| R249-WIRE2 | test_reader | Coleção de u16 e String para texto não vazio | Uma alocação em ASCII não vazio e nenhuma realocação ASCII. No máximo uma alocação inicial por leitura incluindo pares suplementares. Registrar crescimento de capacidade separadamente. |
| R249-WIRE3 | test_interface | String materializada para comparar | Zero alocações e realocações na comparação, inclusive em texto malformado, com igualdade, recusa, classe de erro e posição preservadas. |

Cada chamada a pilot prepara um diretório temporário e invoca rustc edition 2024 e o executável próprio de uma thread. O adaptador GlobalAlloc delega ao System com o mesmo layout e ponteiro. Contabiliza alloc e alloc_zeroed juntos e realloc em contador distinto. Entrada, saída reservada, comparações e mensagens ficam fora do intervalo contado. Black box conserva o resultado. A medição expressa chamadas ao alocador nesse binário de prova, sem conclusão sobre RSS ou latência em produção.

As unidades de referência são explícitas e independentes de encode_utf16 do escritor. Cobrem vazio, alinhamento par e ímpar, NUL interno, acento, ideograma, U+1F642, mistura e U+FFFD real. O leitor recebe também fatia começando no segundo byte, preenchimento não nulo, sentinela e null. Controles negativos incluem contagem truncada, −2, i32 máximo sem corpo, falta de padding, segundo byte do terminador inválido, substitutos altos e baixos isolados ou invertidos e divergência antes do erro. O cabeçalho incorreto deve encerrar imediatamente com PermissionDenied. Sob cabeçalho correto o texto malformado produz InvalidData mesmo depois de divergência, sem conversão com substituição.

## Ordem e reversão

1. Escrever a contagem por índice após emitir as unidades LE diretamente. Conferir contagem antes do terminador e do alinhamento. Não manter referência ao Vec durante crescimento.
2. Extrair comprimento, limites, alinhamento e terminador em `nullable_utf16`, mantendo a fatia emprestada. Decodificar unidades LE sem conversão de ponteiro e rejeitar erros em decode_utf16. A construção de String continua só para os consumidores de texto próprio.
3. Comparar escalares em interface sem materializar String, validando todo o restante do texto mesmo depois da primeira diferença. Manter descriptor como observação. O responsável pela prova OBS moverá somente seu marcador de visitas para `fn nullable_utf16(&mut self) -> io::Result<Option<&'a [u8]>>`. Preservar os oráculos de quantidade de visitas.

Reverter a comparação antes de remover a extração comum se houver divergência. A escrita é independente. Pilotos preparados, sem execução até a autorização.

## Execução focal de 28/12/2026

macOS 27.0, rustc 1.100.1 (20ddd0171 2026-11-25). Cada ID abaixo recebe o prefixo local `run-20261228-`. As três falhas iniciais foram as asserções de custo após os controles de formato. Cada execução seguinte passou um único caso.

| Caso | Red, saída 1 | Green, saída 0 | Refactor, saída 0 |
|---|---|---|---|
| WIRE1 | 221110.PPukjYcP | 221143.Eic4gwtD | 221201.uQzLXfY5 |
| WIRE2 | 221115.2LtgZDZT | 221145.tcmywge5 | 221204.vTqWVCHp |
| WIRE3 | 221116.MJGUTUwC | 221146.bTLdAkMR | 221205.pPLa5rDh |

Resultados em pares de alocação inicial e realocação, comparando o Red à versão final.

- Writer::string com reserva passou de (1, 0) a (0, 0) no máximo observado. O destino sem reserva ainda pode crescer.
- Reader::nullable_string via string passou de (2, 0) a (1, 0) nos textos ASCII não vazios e de (2, 1) a (1, 1) nos demais não vazios, incluindo o par suplementar. O vazio permaneceu (0, 0). A capacidade começa pelo número de unidades e o UTF-8 final pode crescer.
- Reader::interface passou de (2, 1) a (0, 0) no máximo observado para entradas válidas e de (2, 0) a (0, 0) para as malformadas.

Na revisão final, `Reader::nullable_utf16` (138) centraliza a extensão do campo e `Reader::scalars` (157) decodifica os pares de bytes LE sem construir uma coleção. `nullable_string` (164) produz a saída de propriedade do consumidor. `interface` (287) continua validando após divergências de conteúdo. `Writer::string` (336) usa o índice da palavra de tamanho e calcula o número de unidades antes do terminador. Assinaturas de string, descriptor e interface e os demais formatos permanecem. SHA-256 desde o primeiro `#[cfg(test)]` até o fim do arquivo antes e depois de rustfmt foi `a3b43ec03c82bb3c8a41dedc81cd3d267d3059949326c0a00f18bc6d0781c608`.

Os logs externos ficam fora do escopo de arquivos do servidor Context Mode. Foram conferidos os trechos de saída diretamente após essa recusa, sem modificar permissões. A adaptação e a prova OBS ficam com o responsável pela integração. Sem execução de legado, Cargo, diferencial ou bateria.

### Integração com a observação

A contagem em [OBS](tdd_binder_observation.md) passou de nullable_string para nullable_utf16, a extração comum efetiva. O instrumento antigo em 221253.djH9Z6LU só detectava a construção da String do nome no modo sem contador e perdeu a visita do descritor emprestado. As asserções foram mantidas. OBS2 e OBS3 ainda no marcador antigo passaram em 221256.Js5kSLEv e 221257.zLmHt9sG. OBS1–3 no marcador novo passaram em 221314.BsquvM6g, 221315.me0xcpu2 e 221316.XbAGh4Yq. END1–4 e DOM1–3 também passaram com o codec alterado em 221258.1qlxNIl2, 221259.gsyP35PL, 221300.AAxIryr9, 221301.iQvvKpWw, 221302.JQ4Ib5Jx, 221303.hHyz83bb e 221304.aTs7IzS3.
