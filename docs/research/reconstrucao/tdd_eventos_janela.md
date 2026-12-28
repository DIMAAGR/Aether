# AET-250 · R250-W1 · Sinais da janela

Base `f97f329e`. Em `src/platforms/macos/window/state.rs` o chamador fornece eventos e tempo e consome ações em ordem. A fila local tem até três posições. A medição conta comparações de número por sinal. Não mede tempo de frame.

| Método | Custo e invariante |
|---|---|
| `image`, `takes_next` | Só admitem números crescentes de imagem. A segunda imagem em voo exige anúncio da anterior. Mantidos limites, tamanho, prioridade de painel e modal. |
| `drawn` | Busca a posição para distinguir a primeira tentativa isolada e decidir se mede repouso. Outro evento pode retirar quadros antes de um sinal. Não guardar posição entre chamadas. |
| `step`, `signal` | Antes, Display procurava o repouso e buscava novamente o recibo. GPU bem-sucedida podia procurar o atributo compartilhado e repetir para o recibo. Agora uma busca por evento, nenhuma fusão de eventos. Número desconhecido ainda falha. |
| `announce` | A validação do atributo compartilhado passa ao chamador. Anúncio exige GPU bem-sucedida, janela aberta, ausência de revogação, quadro anterior, nenhuma reapresentação pendente e avanço do número. Não retira quadros. |
| `learn`, `Receipt::accept` | O repouso continua consumido uma única vez antes da decisão, sem alterar a fila. Preservadas verificações de visibilidade, relógio, sucesso e duplicação. Reutilizar a posição só é válido até a liquidação. |
| `settle`, `presented` | Cada iteração reavalia a cabeça após possíveis efeitos. Um quadro posterior completo espera pelo primeiro. A revogação inibe respostas ao Core e permite concluir desenhos pendentes. |
| `request_size`, `input`, `close`, `ended`, `end` | Mantida a ordem de tamanho, mensagem, interrupção da entrada e pedido de fechamento. Repetições após o fechamento não reabrem a janela. A resposta terminal é única. |

## Evidência

macOS 27.0 26A428 arm64, rustc 1.100.1 (20ddd0171), Python 3.11.6. Um caso novo isolado por execução. Cada linha corresponde ao diretório local de `evidence-run` com stdout, stderr e código.

| Etapa | ID | Comparações Display / GPU na posição 2 | Resultado |
|---|---|---|---|
| Red | run-20261228-172716.do5SHrru | 4 / 4 | 101, falhou somente a contagem esperada de 2 / 2 |
| Green | run-20261228-172730.E3RqfRCI | 2 / 2 | 0, 1 aprovado |
| Refactor | run-20261228-172743.5FYSexfI | 2 / 2 | 0, 1 aprovado após guarda de GPU compartilhada e explicação da validade da posição |

O contador existe somente na cópia em memória e depende da grafia do predicado. O caso usa o estado e a política de pacing reais, sem testes antigos. Exercita a primeira imagem, duas pendentes, sinais invertidos, números desconhecidos, NaN, GPU sem sucesso, repetição de Display, resize, mensagem opaca, Close e revogação antes do recibo. A ação StopInput precede o pedido de fechamento. A liberação física de tecla, fence e geração de slot, janelas reais e modo headless ainda precisam das provas de integração. Não houve alteração de configuração, protocolo Android ou opção de Settings.

## Reprodução

Na raiz do repositório, com a versão da etapa desejada.

Executar via evidence-run `python3 -B -m unittest tests.reconstrucao.host.Host.test_window_signals`. A [fixture isolada](../../../tests/reconstrucao/window.py) compila a máquina real com contadores locais.

Formatação de `state.rs` verificada com `rustfmt --edition 2024 --config skip_children=true --check src/platforms/macos/window/state.rs`, saída 0 em `run-20261228-172840.7srk66I5`.
