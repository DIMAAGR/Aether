# AET-246 · Preferências, declaração e admissão

Recorte iniciado sobre 65211e2d, conferido durante a passagem a d2e6c1cf. Em 28/12/2026, macOS 27 arm64, rustc 1.100.1. `tests/reconstrucao/configuracao.rs` compila as implementações reais de admissão, política, serviço, JSON e GraphicsEngine. A fonte de bytes do leitor privado é injetada. O diretório de trabalho é aberto apenas como descritor para a assinatura da chamada. Nenhuma preferência pessoal é consultada. A integração de display é examinada estruturalmente, sem compilar seu adaptador gráfico no piloto.

## Contratos e responsáveis

- `app/display.rs` chama read_preference para forma, motor e zoom. O leitor privado continua limitado a 8, 16 e 8 bytes, respectivamente. Apenas NotFound entrega a ausência ao serviço. O tratamento de diretório ausente permanece no adaptador, inclusive a diferença prévia entre falha ao obter a raiz para zoom e para as demais preferências.
- `services/configuration.rs` decodifica bytes sem arquivo, processo, relógio ou cache. preference distingue excesso de tamanho, UTF-8 inválido e valor rejeitado. Não aplica trim global. WindowShape exige valor exato, GraphicsEngine mantém trim e caixa e zoom usa a lista permitida. O adaptador devolve InvalidData com causa local. A leitura privada mantém erros próprios. A publicação não mudou.
- Com keystore, Declaration verifica o limite de 16 KiB e o JSON estrito e responde consultas exatas de ambiente, ferramenta e signatário. A ausência não concede nada. O adaptador em `app/policy.rs` mantém o nome do arquivo, leitura, diagnóstico e conversão de Denial para PermissionDenied. Uma recusa do leitor conserva o erro original na cadeia local, sem interpolar o caminho na mensagem. O campo disposable fica privado no produto, com acesso no Core exclusivamente em cfg(test) por exigência do teste antigo.
- `domain/admission.rs` recebe Request e conserva a ordem de decisão sem I/O. A fachada original reexporta os tipos e decide. CLI e Settings continuam com os mesmos valores, sem nova opção. Os dois módulos de testes antigos foram comparados integralmente com a revisão inicial e permanecem idênticos.

## Passagens isoladas

Substituir NOME por uma linha, com um único caso por processo. O log local usa o prefixo `run-20261228-`.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -ec 'umask 022; d=$(mktemp -d); trap "rm -rf \"$d\"" EXIT; rustc --edition 2024 --test tests/reconstrucao/configuracao.rs -o "$d/pilot" --cfg "feature=\"keystore\""; "$d/pilot" --exact NOME --nocapture'
```

| Caso | Red · saída 101 | Green · saída 0 | Refactor · saída 0 |
|---|---|---|---|
| display_uses_one_decoder | 165108.PI8fmBuY | 165148.q3htm0Mz | 165247.LpUMBOVp |
| declaration_is_bounded_even_without_a_filesystem | 165109.0SSVHKSt | 165150.EGVjcnSV | 165249.5BnIbPym |
| decision_table_has_no_file_dependency | 165110.6seHrm9i | 165150.cEBPkKDB | 165250.Y4N6jXWH |
| refused_policy_keeps_the_private_reader_cause | 165217.WQq7ooz6 | 165227.mkQ6QoJ1 | 165250.yYuoGUoC |
| core::preferences_reject_corruption_without_changing_grammar | Caracterização sem Red | 165218.CZwxTpkk | 165251.VZ9dhOAw |

A tentativa 165102.zcjsSnYd saiu com 1 antes de selecionar teste. A fixture usava take em um Result sem Default. A troca por replace eliminou o erro de montagem e só então foi observado o Red. As passagens selecionadas duraram de 0,22 a 1,87 s incluindo compilação e coleta. Libtest reportou 0,00 s para cada corpo.

1. Display tinha três conversões independentes. O controle exige uma entrada de serviço e uma chamada física ao leitor em display.rs.
2. O controle injetou declaração válida de 16 KiB e o mesmo JSON com um espaço extra. A fonte artificial excedeu o limite e o parser anterior aceitou o byte a mais. O leitor real já rejeitava esse caso. Também foram conferidos ausência, negação, versão futura, duplicidade, truncamento e ambiente divergente.
3. A matriz independente manteve 124 permissões em 1.296 combinações e precedência da recusa por assinatura inválida. A falha inicial foi estrutural, pois a decisão ainda estava no adaptador.
4. A recusa de leitura antes descartava PermissionDenied. O teste exige preservá-la localmente com mensagem externa e classe InvalidData intactas.
5. A caracterização adicional cobre ausência, entrada vazia, motor incompleto, 16 e 17 bytes, UTF-8 truncado e gramática exata fornecida pelo chamador. Não conta como Red.

A compilação do produto, permissões reais, links, interrupção de escrita e regressão integrada continuam sob a coordenação e a validação em lote. Reverter juntos o serviço, o domínio, as declarações de módulos e os adaptadores se necessário. Não há arquivo novo no perfil do usuário. RTK resumiu Git e Context Mode localizou consumidores, opções de compilação, limites e causas. Os registros originais foram capturados por evidence-run. Nenhum caso legado foi executado.
