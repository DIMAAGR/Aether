# AET-243 · endereçamento convidado e disponibilidade direta

Base f6abb593, 28/12/2026, macOS 27.0 arm64 26A428, Rust 1.100.1 e Cargo 1.100.1. Perfil test da biblioteca com keystore. Sem emulador, conexão externa ou mudança de capacidade configurável na CLI ou no Settings. Provas independentes de resolução DNS e transporte de rede. Os cinco arquivos de produção preexistentes deste recorte coincidiam com os SHA-256 de [base.tsv](base.tsv) antes das edições.

Comando interno de evidence-run com umask 022 restaurada. NOME é o identificador completo abaixo e o SHA-256 cobre a função de teste da indentação de fn ao LF após sua chave final.

```sh
cargo test --locked --lib --features keystore -- NOME --exact --nocapture
```

| ID | NOME | SHA-256 da fixture |
|---|---|---|
| R243-N1 | `subsystems::guest_abi::network::reconstrucao_rede::guest_sockaddr_preserves_port_padding_and_scope` | `1cef517eb1ea8d135335273291b584df0b172f6296f0ec202a73093ba33813bd` |
| R243-N2 | `subsystems::guest_abi::network::reconstrucao_rede::direct_profile_allows_only_unix_and_never_grants_ip` | `cd8a875d1b3db7b16db5eb490f72d8ad363acd76e0d273391da5a9e984029a77` |
| R243-N3 | `subsystems::linux::sockets::inet::reconstrucao_rede::guest_reader_rejects_truncated_addresses_and_preserves_full_scope` | `55f16bc4614c4b46e79780e53af55a07b7ca902d70224481e1fca3c0f9a69d27` |

N1 fixa os 16 bytes IPv4 e 28 bytes IPv6, porta em ordem de rede, padding, flowinfo zerado no perfil e escopo em little endian. N2 exige família Unix direta e recusa das famílias IP, demais famílias de controle e identificador estendido. N3 caracteriza os limites no leitor Linux antes e depois da extração. IPv4 abaixo de 16 bytes e IPv6 abaixo de 24 recebem −EINVAL. Entre 24 e 27 bytes o leitor aceita a forma IPv6 sem escopo. Família incompatível recebe −EAFNOSUPPORT.

### Execução focal

Os IDs abaixo completam o prefixo local `~/.local/share/aether-context-tools/logs/run-20261228-`. Uma prova por processo, zero ignorados. N1 e N2 tiveram Red na folha ainda sem consumidores, com saída 101. N3 já passou na abertura e é apenas caracterização. No Green da folha e após a troca dos consumidores o resultado foi 1/1, saída 0.

| ID | Antes | Green da folha | Refatoração de Linux e netd |
|---|---|---|---|
| R243-N1 | 162343.c4RgYquT recebeu vetor vazio em vez de 16 bytes | 162725.eoBclJvs | 163006.cJi4QkUK |
| R243-N2 | 162420.4LLifJ8Z recusou a família 1 | 162843.ebBiC9gw | 163006.4jdUUPo7 |
| R243-N3 | 162509.RghFmSVR conferiu cortes e escopo | não se aplica | 162928.1TozCMtm |

Durante o trabalho paralelo HEAD avançou de f6abb593 a 859660e8. Na etapa final o Cargo compilou N3 com o perfil acima e N1 e N2 usaram diretamente o executável resultante com `"$bin" NOME --exact --nocapture`. O SHA-256 antes e depois dessas duas chamadas foi `0ac1ddbaaf143d3a489b3d14f56a942691228f13cc66436ce5b9f49e978b4e22`. Tempo de compilação reportado em ordem de execução, incluindo esperas do Cargo, 32,48 s, 48,49 s, 1 min 58 s, 1 min 14 s, 27,22 s e 30,80 s. Cada execução de teste marcou 0,00 s na resolução do executor. Não é benchmark.

O codec mantém um vetor por saída, sem cópia adicional no chamador. A leitura e as decisões de conexão mediada ficam em Linux. netd usa o mapeamento de erro positivo e a disponibilidade direta da ABI convidada. O controle arquitetural da AET-243 é independente destes três testes. O compilador avisou sobre os reexports de compatibilidade em linux/mod.rs:34–35 no lote final. Os blocos de testes legados de todos os cinco arquivos conferidos permaneceram idênticos à abertura. Diferenças anteriores de rustfmt nos dois arquivos de sockets foram preservadas. Não houve validação de rede ao vivo nem suíte de legado.
