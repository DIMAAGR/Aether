# AET-241 · trabalho por resposta e por amostra

Plano em 1ad2897c antes da edição. [Grafo e decisões](revisao_socket_views.md). Pilotos em tests.reconstrucao.socket_views.SocketViews, com Rust isolado, alocador do piloto allocations.py e contador adicional de realocações. Sem rede, descritor real, endereço coletado ou execução Android.

1. R241-SV1 test_route_dump. Conferir datagramas com oráculo de bytes independente, sequências extremas, atributos IPv4 e IPv6, escopo, alinhamento, família ausente ou filtrada, tamanho mínimo e recusas, consultas por pedido e primeiro IPv4 no ioctl. Exigir até três alocações novas para os três vetores de uma resposta não vazia, além de crescimento amortizado. Entrada preparada fora da contagem.
2. R241-SV2 test_control_padding. Conferir comprimento lógico, cada capacidade entre o comprimento e o próximo alinhamento, padding zerado, ida e volta e recusas do decoder. Exigir zero realocações.
3. R241-SV3 test_proc_lines. Comparar bytes esperados dos campos 1–52 de processo e thread. Dublês mudam o estado, nome não UTF-8 e contagens, simulam saída e pilha ausente. Exigir apenas uma alocação e nenhum crescimento para os casos exercitados.
4. R241-SV4 test_visual_rows. Destino de diagnóstico em memória controla fronteiras de write_all, falha parcial e continuidade. Conferir estágios, silêncio, grupos e digest, até uma nova alocação de formatação por amostra sem contar o hash substituído por dublê.

Reverter o recorte individual em caso de divergência. Nenhum resultado de tempo é inferido. Não alterar legados, limites, ordem de autorização, controle de direitos, medição de LI1 ou formas de acesso.

## Execução e evidências

macOS 27.0 arm64, Python 3.11.6 e rustc 1.100.1 edição 2024, um diretório temporário privado por piloto. Reproduzir com um seletor de cada vez.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' sh "$(umask)" env CARGO_BUILD_JOBS=1 CARGO_NET_OFFLINE=true nice -n 15 python3 -B -m unittest tests.reconstrucao.socket_views.SocketViews.test_NOME
```

Prefixo local `run-20261229-`. Red retornou 1 na asserção de custo após controles funcionais. Green e Refactor retornaram 0 com um teste cada.

| Caso | NOME | Red | Green | Refactor |
|---|---|---|---|---|
| SV1 | route_dump | 013609.7BCtZFaX | 013709.EohoJmFw | 013722.TbBrfN6n |
| SV2 | control_padding | 013613.zVqRtpZU | 013700.0tnQblR9 | 013723.9TJ2w79v |
| SV3 | proc_lines | 013614.fOJACDHf | 013701.gmHs0gDa | 013724.jCBJmxqi |
| SV4 | visual_rows | 013615.ueM1mK5N | 013702.Nscd7WpV | 013724.qrzfi1KP |

- SV1. sockets/netlink.rs all:17, message:28, answer:57, ask:158. Para quatro registros sintéticos e DONE, 18 alocações novas e 32 crescimentos passaram a 3 e 5. No ioctl com IPv6 antes de duas IPv4, uma alocação adicional passou a zero, descontada a preparação da lista e com serialização de sockaddr em array pelo dublê. Não é o custo de obter a lista no host. A primeira tentativa 013658.sJrgmyJj retornou 1 durante compilação por as_octets instável. Usar arrays de octets por empréstimo resolveu sem extensão instável. Conferidos dump vazio, sequências, cabeçalhos mínimo e curto, recusas e tamanho e alinhamento de atributos via struct.pack independente. O refactor documenta comprimento incluindo o padding e a terminação do nome. Após a rodada só se precisou a redação desse comentário. LI1 não foi reexecutado.
- SV2. sockets/rights.rs encode:130. Das 585 combinações de zero a 64 números sintéticos com nove capacidades a partir do comprimento lógico, 256 crescimentos passaram a zero. A faixa exercita o codec em isolamento, sem elevar o limite do transporte ou publicar descritores. Conferidos rejeição de truncamento, cabeçalho inválido e padding excedente.
- SV3. procfs.rs stat:249, task:274 e novo stat_line:285. Uma alocação por linha permaneceu e os cinco crescimentos observados por linha passaram a zero. A reserva usa o tamanho decimal dos campos atuais e permite crescer se o ABI passar a preencher mais campos. Mantidas consultas dinâmicas, inclusive saída após a abertura.
- SV4. scan_io/visual.rs sample:131. Com duas entradas, uma DSO ociosa e um JAR, cinco alocações de linha em observing e seis em destroyed passaram a uma em ambos. Um crescimento passou a zero. O piloto desconta uma cópia por linha no destino e usa digest fictício estático. Falha após cinco bytes da segunda linha preservou as linhas seguintes e o número de chamadas. O caso não simula concorrência real do logcat. String pode crescer para contadores maiores sem limitar os dados.
- RTK via daily em resumos Git. Context Mode no índice, grafo, leituras por função, logs e conferência das fontes. Uma consulta tentou runtime.rs, corrigida para runtime/identity.rs após localização no índice. Conferência do diff sem erro de espaços. Blocos de testes em netlink, procfs e visual idênticos à base, rights sem bloco próprio. Sem compilação do produto, bateria, benchmark, sync próprio ou Git mutável.
