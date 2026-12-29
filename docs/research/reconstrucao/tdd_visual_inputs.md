# AET-247 · Insumos da abertura e recuperação de código

Plano em 93520ed5 antes do Red. [Revisão por método](revisao_visual_inputs.md). Pilotos leves em tests.reconstrucao.visual_inputs.VisualInputs, cada caso compila em diretório temporário privado.

* VIN1 test_permission_requests. Em binding_check::permission_equivalence a expansão do mesmo manifesto, target e regras imutáveis pode ser compartilhada quando low_ram é falso. Contar expansões, exigir duas se os perfis diferirem, preservar verificações de definições e UID nas duas autoridades. Controlar erro da expansão, listas vazias e divergência mesmo em negativa comum.
* VIN2 test_directory_bound. Em splits::read manter no máximo base, MAX_SPLITS e uma sentinela de excesso. Depois do excesso ainda consumir o iterador para propagar erros tardios. Não construir outros caminhos nem ordenar uma entrada recusada. Preservar ordenação válida, extensão, leitura avulsa, ausência ou duplicidade de base.
* VIN3 test_bucket_cost. Em update::leave_only comparar bytes de bucket e folha com o caminho registrado, evitando remontá-lo por entrada. Instrumentar concatenação e formatação. Conservar ordem de observação, retirada só de diretórios alheios ao corrente e exclusivos do pacote, manutenção de árvores mistas, nomes não UTF-8 e ausência de registro correspondente.
* VIN4 test_current_directory. Um arquivo ou link com o nome registrado não autoriza descartar o único código real. Observar a identidade da árvore que deve permanecer e reabrir bucket e folha relativamente à raiz antes da primeira exclusão. Verificar troca, falhas de abertura e recusa de links. Preservar as garantias de remove_tree sobre os candidatos obsoletos. Não alegar atomicidade entre a última observação e a exclusão.

Se um corte dispensar autenticação, alterar precedência de erro ou fizer a recuperação remover a árvore vigente, reverter o recorte correspondente. Não alterar o protocolo de publicação ou o código das provas congeladas.

VIN4 inclui base.apk, publicado em package_cache.rs 644 e exigido em visual_request.rs 113 e 248. Verificar metadados sem abrir o objeto, recusar arquivo não regular e alteração de versão. Fazer a conferência adicional somente antes de uma remoção efetiva. A presença de arquivo regular não autentica seu conteúdo.

## Evidência focal

macOS 27 arm64, Python 3.11.6 e rustc 1.100.1. Uma invocação por vez em cada fase.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -ec 'umask 022; exec nice -n 15 python3 -B -m unittest -v tests.reconstrucao.visual_inputs.VisualInputs.test_permission_requests'
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -ec 'umask 022; exec nice -n 15 python3 -B -m unittest -v tests.reconstrucao.visual_inputs.VisualInputs.test_directory_bound'
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -ec 'umask 022; exec nice -n 15 python3 -B -m unittest -v tests.reconstrucao.visual_inputs.VisualInputs.test_bucket_cost'
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -ec 'umask 022; exec nice -n 15 python3 -B -m unittest -v tests.reconstrucao.visual_inputs.VisualInputs.test_current_directory'
```

| Caso | Red, saída 1 | Green, saída 0 | Refactor, saída 0 |
| --- | --- | --- | --- |
| VIN1 | run-20261228-233844.fL38mWsN | run-20261228-233922.qwyP397f | run-20261228-233950.zNTQLXaC |
| VIN2 | run-20261228-233901.R6fUCaN9 | run-20261228-233923.EDk8qedZ | run-20261228-233952.rYsGqXJz |
| VIN3 | run-20261228-233902.YwFCGAi2 | run-20261228-233923.EGsR29W6 | run-20261228-233953.TXXdOAu2 |
| VIN4 | run-20261228-233847.5pV5OaUJ | run-20261228-233924.k1K1cR5C | run-20261228-233954.urjeNs4D |

Antes do Red válido de VIN2, run-20261228-233846.T5QY0HK6 falhou por pub(super) na raiz do piloto. A extração removeu a visibilidade só na cópia temporária. Em VIN3, run-20261228-233847.Id48Bz2W falhou porque APFS recusou criar nome com byte inválido. A fixture agora injeta esse byte na enumeração. Ambos repetidos antes da edição de produto.

* VIN1 caiu em seis expansões para três casos normais. Green e Refactor observaram três, mantendo duas no perfil diferente e as verificações independentes. O último passo nomeou a projeção opcional.
* VIN2 detectou materialização de caminhos em excesso no iterador de mil entradas. Após o corte observou no máximo 66, zero leituras do conjunto recusado e Interrupted no erro final. Refactor documentou a sentinela e incluiu os controles de fronteira para 65 e 66 entradas.
* VIN3 contou 45 reconstruções por concatenação no cenário sintético. Depois observou zero e no máximo uma formatação de prefixo. Confirmou retirada das duas árvores candidatas e preservação das demais. A instrumentação conta os sítios de concat e format do trecho extraído, não todas as alocações do processo.
* VIN4 inicialmente aceitou arquivo comum no lugar da folha. Green e Refactor preservaram o código antigo diante de arquivo, link, ausência de base, base não regular, troca de bucket, folha ou base e erro de reabertura. Houve retirada somente com destino estável. Nenhuma reabertura adicional sem candidatos. O último passo isolou o retorno antecipado e documentou os limites de integridade.

Todas as invocações Green e Refactor executaram um unittest cada. VIN1 e VIN2 usam dublês de autoridades e de enumeração. VIN3 e VIN4 exercitam pastas reais privadas com abertura e remoção simuladas por caminhos, descritores reais e comparadores same_directory e same_version extraídos da plataforma. Não medem a janela de corrida real ou o desempenho de boot. As seções cfg(test) dos três arquivos editados permaneceram idênticas a 93520ed5. Sem Cargo ou execução do legado.
