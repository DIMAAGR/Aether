# AET-249 · Texto, respostas e grupos

Plano sobre 93520ed5. A classe tests.reconstrucao.notifications.Notifications injeta um caso por vez nos módulos integrais de facades, com Wire, Bundle e Kept reais. Processo Rust próprio, sem executar testes embutidos, com doubles de App, identidade, Reply e Parcel. Critério de equivalência de texto, erros, ações, bytes e efeitos antes dos orçamentos. Retorno por reversão conjunta dos métodos afetados, preservando os pilotos.

- R249-NTF1 test_text. Um buffer para o texto limitado com trim posterior a controles e reticências. Cobrir newline, UTF-8, vazio, limites zero e exato.
- R249-NTF2 test_actions. Quatro normalizações para 64 entradas com uma sem sender, uma em branco e três legíveis. Continuar verificando a última e offsets inclusive após preencher a tela. Recusar 65.
- R249-NTF3 test_reply. Zero alocações para respostas que mantêm a ficha, número antigo ignorado, remoção apenas no descarte e toque com AUTO_CANCEL.
- R249-NTF4 test_groups. Bytes de LIST e LIST_GROUPS iguais à montagem independente, incluindo ordem, vazio, exclusão e membros intercalados. Buffer de saída pré-reservado. Aceitar até um vetor auxiliar total além da leitura de pacote para os grupos e nenhum para LIST.
- R249-NTF5 test_toast. Controle de watch, rollback, recibo negativo e positivo, duplicata, morte e prazo. Sem mudança se já passar.

Primeira passagem de 2026-12-28, IDs de evidence-run em ordem NTF1 a 5. 234054.D4yQpcUj duas alocações e nove realocações, 234103.yLFkipdO 64 normalizações, 234106.bMEITriX três cópias alocadas, 234140.gMGMImQb grupos (21,0) e canais (3,4), saídas 1 por asserção após controles. 234144.cfmGfGXk saída 0 no original, preservar toast.rs.

## Contrato de integridade de cancelamento e exclusão

R249-NTF6 test_trailing compara quatro operações com e sem uma palavra extra. Exigir recusa de parcel malformado sem retirada, alteração da ficha, grupo, tombstone ou horário. Para pedidos completos, conferir a retirada precisa e única, serviço preservado e remoção dos canais atingidos. Preservar a precedência da exceção do canal reservado.

Red separado 234249.sBd77P1n, saída 1. CANCEL_ALL e CANCEL_WITH_TAG deixavam uma ficha em vez de duas e já haviam emitido um Withdraw. DELETE e DELETE_GROUP alteravam deleted_time de -1 para horário de execução, com zero canais vivos e, na última operação, zero grupos. Green 234259.7QriFb8D, saída 0. finish passou a preceder a primeira mutação após as verificações específicas. Na refatoração cada um desses caminhos retorna pela mesma conferência de tamanho check_reply sem um segundo finish. A precedência do erro de exclusão do canal reservado com cauda tem controle explícito. Não estender a regra para notificações parciais de ENQUEUE, que têm contrato de leitura diferente.

## Reprodução e passagem final

macOS 27.0, rustc 1.100.1 (20ddd0171 2026-11-25). Em cada chamada substituir o seletor por um método completo da lista acima, em série.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' sh "$(umask)" nice -n 15 python3 -B -m unittest tests.reconstrucao.notifications.Notifications.test_text
```

| ID | Green | Refactor | Resultado da medição final |
|---|---|---|---|
| R249-NTF1 | 234226.9c0LSStL | 234319.9dwIiKH3 | (1,0), texto e reticências preservados |
| R249-NTF2 | 234227.jp9jTsWr | 234320.ntdBzc5j | 4 chamadas, três ações na ordem, erro tardio mantido |
| R249-NTF3 | 234227.68bjq59a | 234321.QWhyVTvb | (0,0) nas respostas sem remoção |
| R249-NTF4 | 234228.PfN7B11q | 234321.J6Iko4CG | grupos (1,0), canais (2,0), bytes idênticos |
| R249-NTF5 | 234144.cfmGfGXk | 234322.4V3Vfxf7 | sem watch repetido ou forget perdido no fluxo examinado |
| R249-NTF6 | 234259.7QriFb8D | 234323.cjIa2z3O | quatro recusas sem efeito e quatro controles válidos |

Todos os Green e Refactor com saída 0. Pares significam alocações e realocações do trecho medido no piloto. A comparação por bytes usa Channel::write real nos dois lados e exercita a estrutura das listas. Não valida todos os campos contra Android. Nenhum ensaio de latência, Binder entre processos, UI do host, bateria ou legado. Nenhuma configuração nova para Settings. O negativo de integridade demanda Parcel cru no diferencial futuro. O cliente tipado de NotificationManager não acrescenta dados após o último argumento. Na integração, preparar app próprio no AVD da tag, criar grupo e canal descartáveis, emitir transação Binder inválida por operação, observar exceção e consultar os canais após a recusa. Para cancelamento a fachada local não expõe fichas completas por APP_ACTIVE, então comparar também eventos de retirada no launcher instrumentado. Não contabilizar como diferencial realizado.
