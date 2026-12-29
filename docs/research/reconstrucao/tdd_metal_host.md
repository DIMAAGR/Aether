# Metal sem dispositivo • R250-MT1 e MT2

Plano prévio em 7beafa17, complementar à [revisão](revisao_metal_host.md). Os seletores `tests.reconstrucao.metal_host.MetalHost.test_view_layout` e `tests.reconstrucao.metal_host.MetalHost.test_slot_addresses` usam selecao.pilot e rustc 2024 em temporário privado, sem Cargo, janela, superfície real ou vínculo a frameworks.

## MT1

Extrair o corpo real de view até antes de criar opções Metal. Contar metadata e devolver row e bytes com arquivo sintético. Verificar zero, limites de 16384 e 32768, acima de cada um, largura extrema que transborda só ao multiplicar e arquivo curto ou inacessível. Para tamanhos fora da capacidade, exigir InvalidInput sem tocar no arquivo. Para válidos, preservar alinhamento por quatro pixels e páginas de 16 KiB, uma única leitura e o erro de I/O. A prioridade de tamanho inválido sobre erro de metadata para dimensões impossíveis é deliberada. A implementação prevista usa uma validação comum com make, sem retirar a checagem central ou alterar a reserva de orçamento. Nenhum mmap a desfazer na recusa antecipada. Reverter separadamente se surgir um consumidor que dependa da precedência anterior.

## MT2

Extrair as etapas reais de seleção, validação, escrita, retenção e emissão de desenhos de submit, incluindo record. Substituir somente a infraestrutura nativa por armazenamento de Record, contadores de endereços e captura de ligações. Zero consultas para vazio, ocluído e recusas iniciais. Para 1 até 256 registros visíveis, uma consulta CPU e uma GPU em cada submissão. Conferir ordem, stride de 80 bytes, troca de pipeline, repetição de textura, slot ocupado, propriedade, retenção anterior após erro tardio e excesso. Erro de geometria depois de um registro pode sujar a memória reutilizável do slot livre, mas nunca chega ao encoder ou altera held.

O slot é escolhido após sinalização sob empréstimo exclusivo do Gpu. Seu MTLBuffer é criado uma vez em slot com StorageModeShared, adicionado à residência em build e não é substituído ao limpar held, resetar o allocator ou abrir o encoder. O ponteiro CPU só serve ao prefixo gravado antes de codificar. O endereço GPU vem do mesmo buffer, separadamente após sucesso do encoder. Não persistir qualquer dos valores entre quadros. Em falha de encoder manter endCommandBuffer e remoção dos novos held. Após commit preservar a retenção até sinalização, inclusive a política de Drop em timeout. Reverter apenas os dois acessos locais se a geração de registros passar a realocar o buffer. Os pilotos não validam o driver, os callbacks, a estabilidade de pixels ou desempenho temporal.

## Resultados de 29/12/2026

macOS 27.0 arm64, Python 3.11.6, rustc 1.100.1. Repetir isoladamente com cada seletor em SELETOR, na raiz da árvore.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' sh "$(umask)" env CARGO_BUILD_JOBS=1 CARGO_NET_OFFLINE=true nice -n 15 python3 -B -m unittest "$SELETOR"
```

| Caso | Red, saída 1 | Green, saída 0 | Refactor, saída 0 |
|---|---|---|---|
| R250-MT1 | run-20261229-002142.APsNed3g | run-20261229-002207.5NAai50V | run-20261229-002231.udMRwXPY |
| R250-MT2 | run-20261229-002148.Ek4GHDzr | run-20261229-002210.hPAmd6Em | run-20261229-002237.dohzedhy |

MT1 reproduziu pânico de multiplicação em 2⁶² na cópia com verificação de overflow. Gpu::validate_size agora atende make e view. Este último verifica a multiplicação e recusa tamanho inválido antes de metadata. No refactor os dois lados compartilham o intervalo.

MT2 reproduziu seis chamadas CPU, cinco GPU e cinco desenhos acumulados até a composição mista. A mesma sequência após o corte produziu três chamadas CPU, duas GPU e cinco desenhos, incluindo uma escrita antes da recusa tardia. Uma submissão subsequente de 256 cores acrescentou exatamente uma consulta de cada endereço e 256 desenhos. Gpu::submit manteve a consulta CPU na primeira escrita e, no refactor, deslocou a consulta GPU para antes do laço de codificação quando count é positivo. Não há ligação de endereço no passe vazio. Não se inferem ganhos em milissegundos.

Os SHA-256 das seções congeladas desde cfg(test) permaneceram iguais, ed6a6ed2629a5e28fec619c5e7f030309b98af77d33e77afa1fd47782e131c5f em mod.rs e 0279cf1fb680942ce340dfbd4d960a6f18462c2518fbd052dd98c78038e3efa9 em screen.rs. O arquivo tests.rs integral permaneceu em 4372f6d1ac7e7507751ed46975e277511ee24dc8c39f0d078b94a392e744f840. Comparação e leitura focal das evidências por Context Mode, estado da árvore via daily. Sem compilação do produto ou execução do legado.
