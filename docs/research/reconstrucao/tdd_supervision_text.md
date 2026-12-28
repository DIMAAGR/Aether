# AET-248 · R248-VIEW4 · composição de erros após os joins

[Investigação](revisao_presenter.md) e [piloto](../../../tests/reconstrucao/supervision_text.py). A unidade é `supervision_result` em `src/core/app/activity/presenter.rs:864`, após a mudança de espera em curso sobre `d8e5d2d2`. O recorte preserva observe, o controle de saída, os joins e os testes legados. Consumidores diretos são show e attend após promoção para janela. O caminho sem promoção conserva sua própria decisão.

## Execução focal

macOS 27.0 arm64, Python 3.11.6, rustc 1.100.1 (20ddd0171 2026-11-25), umask 022. Uma execução por etapa em série, com registros integrais em `~/.local/share/aether-context-tools/logs/` e os IDs da tabela.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -ec 'umask 022; exec python3 -B -m unittest -v tests.reconstrucao.supervision_text.SupervisionText.test_supervision_formats_once'
```

| Etapa | ID | Saída | SHA-256 de presenter.rs |
|---|---|---:|---|
| Red | run-20261228-193913.YhBhNBiF | 1 | `2f6745df70049dea9c4e46bd466aa18c6bda0a7c52092812d5c2019ad69eacac` |
| Green | run-20261228-193944.PxLBzs9j | 0 | `2e5a7a82f95bda09c0205648573f02a7f5efe009f61a8a5be0dc0e0903322e54` |
| Refactor | run-20261228-194007.HmZoyler | 0 | `9483f2271f440c79e5ffeb7af9e15b76738902fc1b8acbc30621031073ab9bda` |

O piloto manteve SHA-256 `19b269b0abad59db9edc3c9faea1a93dd38ba6b2314cdb651455599c30400ea6`. Ele compila a função real com rustc em temporário privado, extrai log de binder_domain, os textos do worker e da autoridade, GONE, UNCAUGHT e End. Cada io::Error carrega um Display estável instrumentado com contador próprio. Cada unittest exige um único recibo libtest para supervision_formats_once. O contador soma avaliações dos erros de entrada, sem atribuir custo de materialização do arquivo, do resumo ou do erro devolvido a esses contadores.

## Evidência por caminho

| Domínio e janela | Red, domínio e janela | Green e Refactor | Resultado preservado |
|---|---|---|---|
| ambos OK | 0, 0 | 0, 0 | Drained |
| ENDED e GONE | 1, 1 | 1, 1 | Departed |
| CHANGED e fechamento | 2, 1 | 1, 1 | Changed |
| apenas CHANGED | 1, 0 | 1, 0 | Changed |
| duas falhas comuns | 4, 2 | 1, 1 | ambas no log e no erro, kind do domínio |
| apenas ENDED | 3, 0 | 1, 0 | falha do domínio |
| ENDED ou CHANGED com UNCAUGHT | 3, 3 por cenário | 1, 1 | UNCAUGHT prevalece |
| KILLED e UNCAUGHT | 3, 2 | 1, 1 | UNCAUGHT prevalece |
| KILLED e GONE | 4, 2 | 1, 1 | KILLED prevalece |
| somente janela com arquivo preexistente | 0, 2 | 0, 1 | TimedOut e arquivo anterior intacto |

O Red identificou repetição em oito dos onze cenários. Primeiro, cada erro passou a fornecer uma vez o tipo e o texto usado na classificação, na evidência e na mensagem. O Refactor adiou a construção do io::Error final até determinar a causa devolvida, evitando construir um erro genérico para descartá-lo quando um crash prevalece. Os dois ciclos positivos mantiveram exatamente uma avaliação por erro presente. Em cada ciclo, `File exists` é o controle intencional da recusa de sobrescrever supervision.stderr. O piloto verifica o texto e a espécie devolvidos, o conteúdo integral gravado ou a ausência de arquivo nos finais admitidos.

Trata-se de contagem focal no encerramento. Não houve medição de latência, execução de Cargo, sessão Android, teste integrado da janela ou validação geral dos recibos ADR 084.
