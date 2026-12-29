# AET-245 · Falhas do protocolo installd

Plano em `4dcc1f15`, após o [diagnóstico dos erros recuperáveis](tdd_installd_diagnostics.md). Referências relativas a `src/subsystems/android/installd`.

## Contrato e revisão

1. `endpoint.rs:5–9,87–126` usa o mesmo `protocol::answer` ao reabrir ou criar, inclusive sem recibo. A via de abertura não permite consumir o descritor privado por transação Binder. A criação continua usando seu próprio recibo. Não substituir as marcas de registro, layout ou `observe` de invalidateMounts.
2. `protocol.rs:5–50`. `Failure::exception` e `argument` constroem exceções com código auxiliar zero. `service` usa EX_SERVICE_SPECIFIC e errno. `io` traduz erros para códigos Linux e inclui no texto o objeto da operação e erro do host. Isso torna inadequado repetir Debug de Failure em stderr. O Binder deve preservar o texto exato. `write` transmite i32 da exceção, String16, i32 zero da pilha e apenas para EX_SERVICE_SPECIFIC mais um i32. O escritor genérico de recusa de outros serviços não substitui esse contrato.
3. `transaction` consulta a tabela de 52 métodos de `mod.rs:115ss`, a partir de 1. `answer` responde PING e INTERFACE diretamente e já obtém o método com acesso verificado. Reusar este nome estático, com unknown quando ausente. Um pedido inválido pode conter UID, volume e mensagem arbitrária. Em vez de Debug, propor `level=WARN event=installd.failed method=… exception=… status=…` usando apenas tabela, número da exceção e código auxiliar. Escrita não fatal mesmo se stderr perder o leitor. Sem nova busca, nova String ou cópia de Parcel.
4. `dispatch` preserva ordem descriptor, existência do método, UID, argumentos. Só sucesso devolve seu Writer. Nas recusas descarta inclusive o prefixo de sucesso e usa o Writer limpo de answer. Continuam separados os métodos vazios, provas CE, remoção de stage, cleanup, fixup e migração; criação valida usuário individualmente ou no lote completo antes de agir. `create_args` mantém os oito campos e `write_created` registra falha por item dentro do sucesso de transporte. `mod.rs:263` permanece fora do corte, com o risco de exposição indicado na triagem.
5. **Leitor crítico**. `tools/android_session/session.py:2208–2219`, `check_installd_boot`, rejeita caso vivo com `failed` ou `Err(` no serviço ou InstallerException no transcript. Mudar a marca para refused perderia a primeira detecção. Conservar `failed` minúsculo em toda falha de despacho. Não propagar a mesma marca para erros tolerados de limpeza ou reconciliação. A observação de morte e a descoberta de UID usam CreateArgs à parte (:501,2046,2061,2214,2264). Nenhum consumidor exato do Debug identificado pelas buscas em código. Não alterar os controles congelados.

## Proposta de provas

Reusar apenas a montagem de `tests/reconstrucao/installd.py::protocol` em processo privado, com wire e dispatcher da árvore atual, sem chamar testes existentes. R245-IPL1 `test_refusal` verifica exceção de identidade, erro de descriptor, método ausente, falha de serviço e argumento malformado byte a byte, marcadores e ausência de efeito. R245-IPL2 `test_broken_pipe` exige que a mesma sequência com pipe sem leitor entregue a resposta e aceite o controle positivo seguinte. R245-IPL3 `test_boot_marker` verifica o predicado real do consumidor com a marca do produtor e controles independentes, sem iniciar boot, carregar ferramentas do Android ou alterar os scripts. A mudança é restrita ao diagnóstico local e não cria capacidade configurável.

## Evidência focal em 29/12/2026

macOS 27.0, rustc 1.100.1 edição 2024 para IPL1 e IPL2 em temporário privado, IPL3 Python puro. Cada seletor executado individualmente. Substituir MÉTODO pelo nome da linha.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' sh "$(umask)" nice -n 15 python3 -B -m unittest tests.reconstrucao.installd_protocol_log.InstalldProtocolLog.MÉTODO
```

| Caso | Método | Red (1) | Green (0) | Refactor (0) |
|---|---|---|---|---|
| R245-IPL1 | test_refusal | `065901.jH5PyLE6` | `065916.9rOmzXMc` | `065927.7yTVrAL8` |
| R245-IPL2 | test_broken_pipe | `065903.YSiPJ2Wb` | `065918.Xntnf4XL` | `065928.rxmxcNn6` |
| R245-IPL3 | test_boot_marker | `065904.joDrgDHy` | `065919.vzhWw8eM` | `065929.mHLqa8US` |

Red observado com Debug completo, término 101 do filho e ausência da nova marca estruturada respectivamente. Green substituiu exclusivamente a impressão em `answer`. O controle com u32::MAX confirmou que descriptor inválido continua precedendo método desconhecido e que, com descriptor válido, o método desconhecido precede o UID. Ambos resultaram em `method=unknown` com `installd.failed`. O controle conhecido também confirmou o UID recusado, truncamento, usuário inválido e dexopt não implementado. Seis exceções idênticas em bytes ao Writer esperado, incluindo pilha vazia e errno Linux 22 e 38 nos dois casos específicos. Sem efeito do serviço e com sucesso de invalidateMounts após as recusas, inclusive em pipe rompido.

Refactor documentou o leitor e restringiu a interpretação do predicado Python a uma disjunção de testes de pertinência com literais. Nenhum import ou execução de session.py. A marca de erro tolerado de SDK não dispara essa regra, e Err( e InstallerException continuam detectados isoladamente. Não se afirma execução do boot nem da matriz de compatibilidade. Reversão pontual da linha de log reintroduz a exposição e a interrupção por falha de stderr. Nenhum outro escritor, piloto ou oráculo anterior alterado.
